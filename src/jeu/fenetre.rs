//! Fenêtre de jeu, peinte de l'une de deux façons :
//!
//! - **carte graphique** : application eframe (wgpu) pompée image par image ;
//! - **logiciel** ([`super::fenetre_logicielle`]) : Fari peint lui-même
//!   l'image sur le processeur ([`super::raster`]) et la donne telle quelle à
//!   la fenêtre. Sans vraie carte graphique, c'est bien plus léger que de
//!   passer par llvmpipe, qui coûte déjà une quinzaine de millisecondes par
//!   image vide sur un petit processeur.
//!
//! Par défaut le choix est automatique ([`Rendu::Auto`]) : logiciel si la
//! seule « carte graphique » trouvée est elle-même un rendu logiciel
//! (llvmpipe, lavapipe, SwiftShader…) ou s'il n'y en a aucune.
//!
//! Le script et la fenêtre se partagent un [`Partage`] : `jeu_image()` y
//! dépose les commandes de l'image et fait peindre la fenêtre ([`peindre`],
//! le même code pour les deux rendus) ; en retour, la fenêtre y laisse les
//! événements clavier/souris reçus.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use egui::{Color32, ColorImage, Event, LayerId, Modifiers, Rect, Shape, Vec2, ViewportBuilder, ViewportCommand};

use super::dessin::{placer, rendre, CacheTextures, Cmd, ModeEchelle, Placement};
use super::fenetre_logicielle::FenetreLogicielle;
use crate::fenetres::Fenetre;

/// Façon de peindre la fenêtre de jeu (option `rendu` de `jeu_ouvrir`,
/// variable `FARI_JEU_RENDU`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rendu {
    /// Logiciel sans vraie carte graphique, carte graphique sinon.
    Auto,
    CarteGraphique,
    Logiciel,
}

impl Rendu {
    pub fn depuis_nom(nom: &str) -> Option<Rendu> {
        match super::couleur::normaliser_nom(nom).as_str() {
            "auto" | "automatique" => Some(Rendu::Auto),
            "carte_graphique" | "carte" | "gpu" | "materiel" => Some(Rendu::CarteGraphique),
            "logiciel" | "processeur" | "cpu" => Some(Rendu::Logiciel),
            _ => None,
        }
    }

    pub fn nom(self) -> &'static str {
        match self {
            Rendu::Auto => "auto",
            Rendu::CarteGraphique => "carte_graphique",
            Rendu::Logiciel => "logiciel",
        }
    }
}

/// La vraie carte graphique de la machine, cherchée une fois par programme
/// comme eframe la chercherait (mêmes interfaces, `WGPU_BACKEND` respecté).
/// `Ok(nom)` : la première trouvée ; `Err(raison)` : seulement un rendu
/// logiciel (llvmpipe…), ou rien du tout.
pub fn carte_graphique() -> &'static Result<String, String> {
    static CARTE: OnceLock<Result<String, String>> = OnceLock::new();
    CARTE.get_or_init(|| {
        use eframe::wgpu;
        let debut = Instant::now();
        let backends = wgpu::Backends::from_env().unwrap_or(wgpu::Backends::PRIMARY | wgpu::Backends::GL);
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle().with_env();
        desc.backends = backends;
        // Le serveur d'affichage aide à trouver les cartes OpenGL (Wayland, EGL).
        if let Ok(affichage) = crate::fenetres::avec_boucle(|b| b.owned_display_handle()) {
            desc = desc.with_display_handle(Box::new(affichage));
        }
        let instance = wgpu::Instance::new(desc);
        let infos: Vec<wgpu::AdapterInfo> = pollster::block_on(instance.enumerate_adapters(backends)).iter().map(|a| a.get_info()).collect();
        let resultat = match infos.iter().find(|i| i.device_type != wgpu::DeviceType::Cpu) {
            Some(i) => Ok(format!("{} ({:?})", i.name, i.backend)),
            None => match infos.first() {
                Some(i) => Err(format!("{} ({:?}) n'est qu'un rendu logiciel", i.name, i.backend)),
                None => Err("aucune carte graphique trouvée".to_string()),
            },
        };
        if journal() {
            eprintln!("[jeu] recherche de la carte graphique : {:.0} ms, {resultat:?}", debut.elapsed().as_secs_f64() * 1000.0);
        }
        resultat
    })
}

pub struct Partage {
    pub cmds: Vec<Cmd>,
    pub logique: Vec2,
    pub mode: ModeEchelle,
    /// Couleur des bandes autour de la zone de jeu.
    pub bandes: Color32,
    pub evenements: Vec<Event>,
    pub modifs: Modifiers,
    pub placement: Placement,
    pub taille_fenetre: Vec2,
    pub peinte: bool,
    pub commandes: Vec<ViewportCommand>,
    pub capture_demandee: bool,
    pub capture: Option<Arc<ColorImage>>,
    pub ctx: Option<egui::Context>,
}

/// Application eframe du rendu par carte graphique.
pub struct JeuApp {
    partage: Rc<RefCell<Partage>>,
    cache: CacheTextures,
    rendu3d: super::trois_d::Rendu,
    adaptateur_affiche: bool,
}

/// `FARI_JEU_JOURNAL=1` : carte graphique utilisée et temps de chaque image sur la sortie d'erreur.
pub fn journal() -> bool {
    static J: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *J.get_or_init(|| std::env::var("FARI_JEU_JOURNAL").is_ok_and(|v| !v.is_empty() && v != "0"))
}

impl eframe::App for JeuApp {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let debut_ui = Instant::now();
        if journal() && !self.adaptateur_affiche {
            self.adaptateur_affiche = true;
            if let Some(rs) = frame.wgpu_render_state() {
                let i = rs.adapter.get_info();
                eprintln!("[jeu] carte graphique : {} ({:?}, {:?}, pilote {} {})", i.name, i.backend, i.device_type, i.driver, i.driver_info);
            }
        }
        let ctx = ui.ctx().clone();
        let mut p = self.partage.borrow_mut();
        let rendu3d = &mut self.rendu3d;
        rendu3d.debut_image();
        let mut temps3d = std::time::Duration::ZERO;
        peindre(&ctx, &mut p, &mut self.cache, &mut |scene, zone| {
            let debut = Instant::now();
            let f = rendu3d.forme(&ctx, frame, scene, zone);
            temps3d += debut.elapsed();
            f
        });
        if journal() && !temps3d.is_zero() {
            eprintln!("[jeu] 3D : {:.1} ms", temps3d.as_secs_f64() * 1000.0);
        }
        if journal() {
            eprintln!("[jeu] rendu egui : {:.1} ms", debut_ui.elapsed().as_secs_f64() * 1000.0);
        }
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 1.0]
    }
}

/// Peint une image du jeu dans `ctx` et relève les événements reçus : le
/// même code pour les deux rendus.
pub fn peindre(ctx: &egui::Context, p: &mut Partage, cache: &mut CacheTextures, rendu3d: &mut dyn FnMut(&Arc<super::trois_d::Scene>, Rect) -> Option<Shape>) {
    ctx.input(|i| {
        p.evenements.extend(i.events.iter().cloned());
        p.modifs = i.modifiers;
    });
    for c in p.commandes.drain(..) {
        ctx.send_viewport_cmd(c);
    }
    if std::mem::take(&mut p.capture_demandee) {
        ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
    }
    let ecran = ctx.content_rect();
    p.taille_fenetre = ecran.size();
    let logique = if p.mode == ModeEchelle::Aucune { ecran.size() } else { p.logique };
    let placement = placer(ecran, logique, p.mode);
    let painter = ctx.layer_painter(LayerId::background());
    painter.rect_filled(ecran, 0.0, p.bandes);
    let decoupe = painter.with_clip_rect(placement.zone);
    rendre(ctx, &decoupe, &p.cmds, placement, cache, rendu3d);
    p.placement = placement;
    p.peinte = true;
}

enum Moteur {
    Carte(Fenetre<'static>),
    Logiciel(Box<FenetreLogicielle>),
}

/// Fenêtre de jeu ouverte.
pub struct FenetreJeu {
    moteur: Moteur,
    pub partage: Rc<RefCell<Partage>>,
}

pub struct OptionsFenetre {
    pub titre: String,
    pub taille: Vec2,
    pub redimensionnable: bool,
    pub plein_ecran: bool,
    pub vsync: bool,
    pub rendu: Rendu,
}

impl FenetreJeu {
    pub fn ouvrir(o: &OptionsFenetre, logique: Vec2, mode: ModeEchelle, bandes: Color32) -> Result<FenetreJeu, String> {
        let partage = Rc::new(RefCell::new(Partage {
            cmds: Vec::new(),
            logique,
            mode,
            bandes,
            evenements: Vec::new(),
            modifs: Modifiers::default(),
            placement: placer(egui::Rect::from_min_size(egui::Pos2::ZERO, o.taille), logique, mode),
            taille_fenetre: o.taille,
            peinte: false,
            commandes: Vec::new(),
            capture_demandee: false,
            capture: None,
            ctx: None,
        }));
        let mut viewport = egui::ViewportBuilder::default()
            .with_title(o.titre.clone())
            .with_inner_size(o.taille)
            .with_resizable(o.redimensionnable)
            .with_fullscreen(o.plein_ecran)
            .with_app_id("fari-jeu");
        if !o.redimensionnable {
            viewport = viewport.with_maximize_button(false);
        }
        let logiciel = match o.rendu {
            Rendu::Logiciel => true,
            Rendu::CarteGraphique => false,
            Rendu::Auto => carte_graphique().is_err(),
        };
        if journal() {
            let pourquoi = match o.rendu {
                Rendu::Auto => match carte_graphique() {
                    Ok(c) => format!(" (automatique : {c})"),
                    Err(e) => format!(" (automatique : {e})"),
                },
                _ => " (demandé)".to_string(),
            };
            eprintln!("[jeu] rendu : {}{pourquoi}", if logiciel { "logiciel" } else { "carte graphique" });
        }
        let moteur = if logiciel {
            Moteur::Logiciel(FenetreLogicielle::ouvrir(viewport, &partage)?)
        } else {
            match ouvrir_carte(o, viewport.clone(), &partage) {
                Ok(f) => Moteur::Carte(f),
                // Automatique : la carte graphique a refusé, le rendu logiciel prend le relais.
                Err(e) if o.rendu == Rendu::Auto => {
                    if journal() {
                        eprintln!("[jeu] carte graphique refusée ({e}) : rendu logiciel");
                    }
                    let mut p = partage.borrow_mut();
                    p.peinte = false;
                    p.ctx = None;
                    drop(p);
                    Moteur::Logiciel(FenetreLogicielle::ouvrir(viewport, &partage)?)
                }
                Err(e) => return Err(e),
            }
        };
        Ok(FenetreJeu { moteur, partage })
    }

    /// Le rendu utilisé : [`Rendu::CarteGraphique`] ou [`Rendu::Logiciel`].
    pub fn rendu(&self) -> Rendu {
        match self.moteur {
            Moteur::Carte(_) => Rendu::CarteGraphique,
            Moteur::Logiciel(_) => Rendu::Logiciel,
        }
    }

    pub fn ctx(&self) -> Option<egui::Context> {
        self.partage.borrow().ctx.clone()
    }

    /// Peint `cmds` et pompe les événements ; renvoie faux si la fenêtre a été
    /// fermée. Ne bloque pas plus de 250 ms (fenêtre réduite : le jeu continue).
    pub fn image(&mut self, cmds: Vec<Cmd>) -> Result<bool, String> {
        {
            let mut p = self.partage.borrow_mut();
            p.cmds = cmds;
            p.peinte = false;
            if let (Moteur::Carte(_), Some(ctx)) = (&self.moteur, &p.ctx) {
                ctx.request_repaint();
            }
        }
        let fenetre = match &mut self.moteur {
            Moteur::Logiciel(f) => return f.image(&self.partage),
            Moteur::Carte(f) => f,
        };
        let debut = Instant::now();
        let mut tours = 0;
        loop {
            tours += 1;
            if !fenetre.pomper(Some(Duration::from_millis(1)))? || fenetre.fermee() {
                return Ok(false);
            }
            if self.partage.borrow().peinte || debut.elapsed() > Duration::from_millis(250) {
                if journal() {
                    eprintln!("[jeu] image : {:.1} ms, {tours} tours de boucle", debut.elapsed().as_secs_f64() * 1000.0);
                }
                return Ok(true);
            }
        }
    }

    /// Capture de l'image affichée (carte graphique : attend qu'egui la
    /// renvoie, au plus 3 s ; logiciel : repeint la dernière image).
    pub fn capture(&mut self) -> Result<Arc<ColorImage>, String> {
        let fenetre = match &mut self.moteur {
            Moteur::Logiciel(f) => return f.capture(),
            Moteur::Carte(f) => f,
        };
        self.partage.borrow_mut().capture = None;
        self.partage.borrow_mut().capture_demandee = true;
        let debut = Instant::now();
        while debut.elapsed() < Duration::from_secs(3) {
            if let Some(ctx) = self.partage.borrow().ctx.clone() {
                ctx.request_repaint();
            }
            if !fenetre.pomper(Some(Duration::from_millis(5)))? || fenetre.fermee() {
                return Err("fenêtre fermée pendant la capture".into());
            }
            let mut p = self.partage.borrow_mut();
            let mut trouvee = None;
            p.evenements.retain(|e| match e {
                Event::Screenshot { image, .. } => {
                    trouvee = Some(image.clone());
                    false
                }
                _ => true,
            });
            if let Some(image) = trouvee {
                return Ok(image);
            }
        }
        Err("la capture d'écran n'est pas arrivée".into())
    }

    /// Ferme la fenêtre proprement (détruite, puis la boucle est vidée).
    pub fn fermer(self) {
        let FenetreJeu { moteur, partage } = self;
        match moteur {
            Moteur::Logiciel(f) => drop(f),
            Moteur::Carte(mut fenetre) => {
                partage.borrow_mut().commandes.push(ViewportCommand::Close);
                let debut = Instant::now();
                while !fenetre.fermee() && debut.elapsed() < Duration::from_secs(2) {
                    if let Some(ctx) = partage.borrow().ctx.clone() {
                        ctx.request_repaint();
                    }
                    if !matches!(fenetre.pomper(Some(Duration::from_millis(5))), Ok(true)) {
                        break;
                    }
                }
                drop(fenetre);
            }
        }
        drop(partage);
        crate::fenetres::vider();
    }
}

/// Ouvre la fenêtre eframe (carte graphique) et attend sa première image.
fn ouvrir_carte(o: &OptionsFenetre, viewport: ViewportBuilder, partage: &Rc<RefCell<Partage>>) -> Result<Fenetre<'static>, String> {
    let mut wgpu_options = eframe::egui_wgpu::WgpuConfiguration::default();
    wgpu_options.surface.present_mode = if o.vsync { eframe::wgpu::PresentMode::AutoVsync } else { eframe::wgpu::PresentMode::AutoNoVsync };
    let options = eframe::NativeOptions {
        viewport,
        wgpu_options,
        // Pour la 3D : tampon de profondeur dans la passe de rendu d'egui.
        depth_buffer: 24,
        ..Default::default()
    };
    let pour_app = partage.clone();
    let mut fenetre = Fenetre::ouvrir(&o.titre, options, move |cc| {
        pour_app.borrow_mut().ctx = Some(cc.egui_ctx.clone());
        Ok(JeuApp { partage: pour_app, cache: CacheTextures::default(), rendu3d: super::trois_d::Rendu::default(), adaptateur_affiche: false })
    })?;
    // Attendre que la fenêtre existe et ait peint une première image.
    let debut = Instant::now();
    while !partage.borrow().peinte {
        if fenetre.fermee() || !fenetre.pomper(Some(Duration::from_millis(5)))? {
            return Err("la fenêtre de jeu s'est fermée aussitôt ouverte".into());
        }
        if debut.elapsed() > Duration::from_secs(10) {
            return Err("la fenêtre de jeu n'apparaît pas (serveur d'affichage ?)".into());
        }
    }
    Ok(fenetre)
}
