//! Terminal graphique : `fari --terminal`.
//!
//! Une fenêtre (egui) avec des onglets ; chaque onglet fait tourner un
//! programme — par défaut le shell Fari — dans un pseudo-terminal, émulé par
//! `alacritty_terminal` : couleurs 16/256/vraies couleurs, attributs (gras,
//! italique, soulignés, barré), écran alternatif, souris (X10/SGR), collage
//! encadré, titres OSC, liens OSC 8, presse-papiers OSC 52 (écriture seule),
//! historique de 10 000 lignes, sélection (simple, mot, ligne), zoom.

mod app;
mod clavier;
mod dessin;
mod session;
mod theme;

use std::path::PathBuf;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::Arc;

use session::Commande;

use crate::error::linux_seulement;

pub const AIDE: &str = "\
fari --terminal [options] [-e programme [arguments…]]

Ouvre le terminal graphique de Fari. Chaque onglet lance le shell Fari
(fari --shell), ou le programme donné après -e.

Options :
  -e, --exec PROG ARGS…   lancer PROG au lieu du shell Fari (le reste de la
                          ligne lui est passé)
  -d, --dossier DOSSIER   dossier de départ
      --theme NOM         sombre (par défaut) ou clair
      --police TAILLE     taille du texte en points (14 par défaut)
      --titre TITRE       titre fixe de la fenêtre
      --wayland           fenêtre Wayland même quand X11 est disponible
                          (aussi : FARI_TERMINAL_WAYLAND=1)
  -h, --help              cette aide

Sous Linux, la fenêtre passe par X11 quand il est disponible (DISPLAY),
même dans une session Wayland : sur certains compositeurs (Chromebook),
une fenêtre Wayland ne reçoit ni le clavier ni les clics.

Raccourcis :
  Ctrl+Maj+C / Ctrl+Maj+V   copier / coller (aussi Maj+Inser, clic du milieu)
  Ctrl+Maj+T / Ctrl+Maj+W   nouvel onglet / fermer l'onglet
  Ctrl+Tab, Ctrl+PgSuiv     onglet suivant (Ctrl+Maj+Tab, Ctrl+PgPréc : précédent)
  Ctrl+Maj+N                nouvelle fenêtre
  Ctrl++ / Ctrl+- / Ctrl+0  agrandir / réduire / taille normale
  Maj+PgPréc / Maj+PgSuiv   remonter / redescendre dans l'historique
  Ctrl+clic                 ouvrir un lien
  Double / triple clic      sélectionner un mot / une ligne (Maj+clic : étendre)
  Clic droit                menu ; avec Maj, même quand le programme suit la souris
";

#[derive(Debug)]
struct Options {
    commande: Commande,
    theme: theme::Theme,
    taille: f32,
    titre: Option<String>,
    arguments_fenetre: Vec<String>,
    wayland: bool,
}

fn analyser(args: &[String]) -> Result<Option<Options>, String> {
    let exe = std::env::current_exe().map_err(|e| format!("chemin de fari introuvable : {e}"))?;
    let mut commande = Commande { programme: exe.to_string_lossy().into_owned(), arguments: vec!["--shell".into()], dossier: None };
    let mut theme = theme::sombre();
    let mut taille = app::TAILLE_DEFAUT;
    let mut titre = None;
    let mut arguments_fenetre = Vec::new();
    let mut wayland = std::env::var("FARI_TERMINAL_WAYLAND").is_ok_and(|v| !v.is_empty() && v != "0");
    let mut i = 0;
    let valeur = |i: usize, nom: &str| args.get(i + 1).cloned().ok_or_else(|| format!("{nom} attend une valeur."));
    while i < args.len() {
        let a = args[i].as_str();
        match a {
            "-h" | "--help" | "--aide" => return Ok(None),
            "-e" | "--exec" | "--" => {
                let reste = &args[i + 1..];
                let Some(prog) = reste.first() else { return Err(format!("{a} attend un programme.")) };
                commande.programme = prog.clone();
                commande.arguments = reste[1..].to_vec();
                break;
            }
            "-d" | "--dossier" => {
                let d = PathBuf::from(valeur(i, a)?);
                if !d.is_dir() { return Err(format!("{} n'est pas un dossier.", d.display())); }
                commande.dossier = Some(d);
                i += 1;
            }
            "--theme" => {
                let v = valeur(i, a)?;
                theme = theme::par_nom(&v).ok_or_else(|| format!("thème « {v} » inconnu (sombre, clair)."))?;
                arguments_fenetre.extend(["--theme".to_string(), v]);
                i += 1;
            }
            "--police" => {
                let v = valeur(i, a)?;
                taille = v.parse::<f32>().ok().filter(|t| (6.0..=48.0).contains(t))
                    .ok_or_else(|| format!("taille de police « {v} » invalide (6 à 48)."))?;
                arguments_fenetre.extend(["--police".to_string(), v]);
                i += 1;
            }
            "--titre" => {
                titre = Some(valeur(i, a)?);
                i += 1;
            }
            "--wayland" => {
                linux_seulement().map_err(|e| format!("--wayland : {e}."))?;
                wayland = true;
                arguments_fenetre.push(a.to_string());
            }
            _ if a.starts_with('-') => return Err(format!("option inconnue : {a} (voir fari --terminal --help).")),
            _ => {
                // `fari --terminal htop` : comme -e.
                commande.programme = a.to_string();
                commande.arguments = args[i + 1..].to_vec();
                break;
            }
        }
        i += 1;
    }
    if commande.programme.contains('/') {
        if !std::path::Path::new(&commande.programme).is_file() {
            return Err(format!("{} : fichier introuvable.", commande.programme));
        }
    } else if !dans_path(&commande.programme) {
        return Err(format!("{} : commande introuvable.", commande.programme));
    }
    Ok(Some(Options { commande, theme, taille, titre, arguments_fenetre, wayland }))
}

/// X11 plutôt que Wayland ? Oui dès qu'un serveur X est annoncé (`DISPLAY`),
/// sauf demande contraire : sous ChromeOS (sommelier), une fenêtre Wayland
/// d'egui ne reçoit jamais le focus (ni clavier ni clics) et se redessine
/// mal au survol, alors que la même fenêtre passée par X11 marche.
#[cfg(target_os = "linux")]
fn x11_force(wayland_demande: bool, display: Option<std::ffi::OsString>) -> bool {
    !wayland_demande && display.is_some_and(|d| !d.is_empty())
}

/// Réglage de la fenêtre avant son ouverture : X11 si [`x11_force`].
#[cfg(target_os = "linux")]
fn preparer_fenetre(wayland_demande: bool) -> Option<eframe::EventLoopBuilderHook> {
    x11_force(wayland_demande, std::env::var_os("DISPLAY")).then(|| -> eframe::EventLoopBuilderHook {
        Box::new(|b| {
            use winit::platform::x11::EventLoopBuilderExtX11;
            b.with_x11();
        })
    })
}

/// X11 et Wayland n'existent que sous Linux : ailleurs, la fenêtre du système.
#[cfg(not(target_os = "linux"))]
fn preparer_fenetre(_wayland_demande: bool) -> Option<eframe::EventLoopBuilderHook> {
    None
}

fn dans_path(nom: &str) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::env::var_os("PATH").is_some_and(|p| {
        std::env::split_paths(&p).any(|d| {
            std::fs::metadata(d.join(nom)).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        })
    })
}

/// `fari --terminal …` : ouvre la fenêtre, rend le code de sortie.
pub fn lancer(args: &[String]) -> i32 {
    let options = match analyser(args) {
        Ok(Some(o)) => o,
        Ok(None) => {
            print!("{AIDE}");
            return 0;
        }
        Err(m) => {
            eprintln!("fari --terminal : {m}");
            return 2;
        }
    };
    let t = options.taille;
    let taille_fenetre = [100.0 * 0.602 * t + 2.0 * app::MARGE, 30.0 * 1.17 * t + 2.0 * app::MARGE + app::HAUTEUR_ONGLETS];
    let titre = options.titre.clone().unwrap_or_else(|| "Fari".to_string());
    let natif = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(&titre)
            .with_app_id("fari-terminal")
            .with_inner_size(taille_fenetre)
            .with_min_inner_size([240.0, 140.0]),
        event_loop_builder: preparer_fenetre(options.wayland),
        ..Default::default()
    };
    let code = Arc::new(AtomicI32::new(0));
    let code_app = code.clone();
    let reglages = app::Reglages {
        commande: options.commande,
        theme: options.theme,
        taille: options.taille,
        titre: options.titre,
        arguments_fenetre: options.arguments_fenetre,
    };
    let resultat = eframe::run_native(&titre, natif, Box::new(move |cc| Ok(Box::new(app::App::nouvelle(cc, reglages, code_app)))));
    if let Err(e) = resultat {
        eprintln!("fari --terminal : fenêtre impossible : {e} (serveur d'affichage absent ou inaccessible ?)");
        return 1;
    }
    code.load(Ordering::SeqCst)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(v: &[&str]) -> Vec<String> { v.iter().map(|s| s.to_string()).collect() }

    #[test]
    fn options() {
        let o = analyser(&a(&[])).unwrap().unwrap();
        assert_eq!(o.commande.arguments, ["--shell"]);
        assert_eq!(o.theme.nom, "sombre");
        let o = analyser(&a(&["--theme", "clair", "--police", "16", "-e", "sh", "-c", "echo hi"])).unwrap().unwrap();
        assert_eq!((o.commande.programme.as_str(), o.commande.arguments.clone()), ("sh", a(&["-c", "echo hi"])));
        assert_eq!(o.theme.nom, "clair");
        assert_eq!(o.taille, 16.0);
        assert_eq!(o.arguments_fenetre, a(&["--theme", "clair", "--police", "16"]));
        let o = analyser(&a(&["sh", "-x"])).unwrap().unwrap();
        assert_eq!(o.commande.arguments, ["-x"]);
        assert!(analyser(&a(&["--help"])).unwrap().is_none());
        assert!(analyser(&a(&["--theme", "rose"])).unwrap_err().contains("rose"));
        assert!(analyser(&a(&["--police", "200"])).is_err());
        assert!(analyser(&a(&["--bidule"])).unwrap_err().contains("option inconnue"));
        assert!(analyser(&a(&["-e", "programme_qui_n_existe_pas_xyz"])).unwrap_err().contains("introuvable"));
        assert!(analyser(&a(&["-e"])).is_err());
        if cfg!(target_os = "linux") {
            let o = analyser(&a(&["--wayland"])).unwrap().unwrap();
            assert!(o.wayland);
            assert_eq!(o.arguments_fenetre, a(&["--wayland"]));
        } else {
            assert!(analyser(&a(&["--wayland"])).unwrap_err().contains("seulement sous Linux"));
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn choix_x11() {
        assert!(x11_force(false, Some(":0".into())));
        assert!(!x11_force(true, Some(":0".into())));
        assert!(!x11_force(false, None));
        assert!(!x11_force(false, Some("".into())));
    }
}
