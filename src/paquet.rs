//! Programmes autonomes : `fari --empaqueter script.fari -o programme`.
//!
//! Le programme produit est une copie de l'exécutable `fari` suivie d'un
//! paquet : le script principal, les modules qu'il charge avec `querre` (et
//! ceux que ces modules chargent), sous le chemin que `querre` lit, et les
//! fichiers donnés avec `--avec` (images, sons, données…). Une fin de 24
//! octets termine le fichier : la taille du paquet (u64, petit-boutiste)
//! puis une signature de 16 octets.
//!
//! Au lancement, `fari` regarde si son propre exécutable se termine par un
//! paquet. Si oui, il exécute le script embarqué avec tous les arguments de
//! la ligne de commande (aucune option de `fari` n'est lue), et `querre`
//! prend les modules dans le paquet avant de chercher sur le disque. Les
//! fichiers sont extraits au premier besoin dans le cache de l'utilisateur
//! (`~/.cache/fari/paquets/<empreinte>/`, une seule fois par version du
//! programme) ; `chemin` y renvoie les lectures de Fari (`lire`, images,
//! sons, modèles 3D, CSV…) qui visent un fichier embarqué.
//!
//! Paquet : pour chaque entrée, son genre (u8 : 0 script principal,
//! 1 module, 2 fichier), son chemin (u32 + UTF-8) puis son contenu (u64 +
//! octets) ; la première entrée est le script principal.

use std::borrow::Cow;
use std::collections::HashSet;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::ast::Stmt;

const SIGNATURE: &[u8; 16] = b"\0FARI-PAQUET-v1\0";
const FIN: u64 = 8 + SIGNATURE.len() as u64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Genre {
    Principal,
    Module,
    Fichier,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entree {
    pub genre: Genre,
    /// Chemin relatif, avec des `/`.
    pub nom: String,
    pub contenu: Vec<u8>,
}

/// Script principal, modules et fichiers d'un programme autonome.
pub struct Paquet {
    /// La première entrée est le script principal.
    pub entrees: Vec<Entree>,
    /// Empreinte (SHA-256, en hexadécimal) : nom du dossier d'extraction.
    empreinte: String,
    /// Dossier où les fichiers ont été extraits (au premier besoin).
    extrait: OnceLock<Option<PathBuf>>,
}

impl Paquet {
    fn nouveau(entrees: Vec<Entree>) -> Paquet {
        use sha2::Digest;
        let mut h = sha2::Sha256::new();
        for e in &entrees {
            h.update([e.genre as u8]);
            h.update((e.nom.len() as u64).to_le_bytes());
            h.update(e.nom.as_bytes());
            h.update((e.contenu.len() as u64).to_le_bytes());
            h.update(&e.contenu);
        }
        let empreinte = h.finalize().iter().take(16).map(|o| format!("{o:02x}")).collect();
        Paquet { entrees, empreinte, extrait: OnceLock::new() }
    }

    /// Nom et source du script principal.
    pub fn principal(&self) -> (&str, &str) {
        let e = &self.entrees[0];
        (&e.nom, std::str::from_utf8(&e.contenu).unwrap_or(""))
    }

    fn encoder(&self) -> Vec<u8> {
        let mut o = Vec::new();
        for e in &self.entrees {
            o.push(e.genre as u8);
            o.extend_from_slice(&(e.nom.len() as u32).to_le_bytes());
            o.extend_from_slice(e.nom.as_bytes());
            o.extend_from_slice(&(e.contenu.len() as u64).to_le_bytes());
            o.extend_from_slice(&e.contenu);
        }
        o
    }

    fn decoder(mut o: &[u8]) -> Option<Paquet> {
        fn prendre<'a>(o: &mut &'a [u8], n: usize) -> Option<&'a [u8]> {
            let (a, b) = o.split_at_checked(n)?;
            *o = b;
            Some(a)
        }
        let mut entrees = Vec::new();
        while !o.is_empty() {
            let genre = match prendre(&mut o, 1)?[0] {
                0 => Genre::Principal,
                1 => Genre::Module,
                2 => Genre::Fichier,
                _ => return None,
            };
            let n = u32::from_le_bytes(prendre(&mut o, 4)?.try_into().ok()?) as usize;
            let nom = String::from_utf8(prendre(&mut o, n)?.to_vec()).ok()?;
            let n = usize::try_from(u64::from_le_bytes(prendre(&mut o, 8)?.try_into().ok()?)).ok()?;
            let contenu = prendre(&mut o, n)?.to_vec();
            // Les sources doivent être du texte UTF-8, et seule la première
            // entrée est le script principal.
            if genre != Genre::Fichier && std::str::from_utf8(&contenu).is_err() {
                return None;
            }
            if (genre == Genre::Principal) != entrees.is_empty() {
                return None;
            }
            entrees.push(Entree { genre, nom, contenu });
        }
        (!entrees.is_empty()).then(|| Paquet::nouveau(entrees))
    }

    fn a_des_fichiers(&self) -> bool {
        self.entrees.iter().any(|e| e.genre == Genre::Fichier)
    }

    /// Dossier où sont extraits les fichiers (extraits au premier appel).
    fn dossier_extrait(&self) -> Option<&Path> {
        self.extrait.get_or_init(|| self.extraire().ok()).as_deref()
    }

    /// Extrait les fichiers dans le cache, une fois par empreinte : dans un
    /// dossier provisoire renommé une fois complet (deux lancements
    /// simultanés ne se gênent pas).
    fn extraire(&self) -> std::io::Result<PathBuf> {
        let cache = dossier_cache().ok_or_else(|| std::io::Error::other("dossier de cache introuvable"))?;
        let final_ = cache.join(&self.empreinte);
        if final_.is_dir() {
            return Ok(final_);
        }
        std::fs::create_dir_all(&cache)?;
        let provisoire = cache.join(format!("{}.{}.partiel", self.empreinte, std::process::id()));
        let _ = std::fs::remove_dir_all(&provisoire);
        let ecrire = || -> std::io::Result<()> {
            for e in self.entrees.iter().filter(|e| e.genre == Genre::Fichier) {
                let p = provisoire.join(&e.nom);
                if let Some(d) = p.parent() {
                    std::fs::create_dir_all(d)?;
                }
                std::fs::write(&p, &e.contenu)?;
            }
            Ok(())
        };
        if let Err(e) = ecrire() {
            let _ = std::fs::remove_dir_all(&provisoire);
            return Err(e);
        }
        if std::fs::rename(&provisoire, &final_).is_err() {
            // Un autre lancement l'a extrait entre-temps.
            let _ = std::fs::remove_dir_all(&provisoire);
            if !final_.is_dir() {
                return Err(std::io::Error::other("extraction impossible"));
            }
        }
        Ok(final_)
    }
}

/// `$XDG_CACHE_HOME/fari/paquets`, sinon `~/.cache/fari/paquets`.
fn dossier_cache() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))?;
    Some(base.join("fari").join("paquets"))
}

/// Chemin relatif ramené à sa forme simple (`./a//b` → `a/b`) ; `None`
/// s'il est absolu ou remonte (`..`).
fn normaliser(p: &str) -> Option<String> {
    let mut morceaux = Vec::new();
    for m in p.split(['/', '\\']) {
        match m {
            "" | "." => {}
            ".." => return None,
            m => morceaux.push(m),
        }
    }
    if p.starts_with('/') || morceaux.is_empty() {
        return None;
    }
    Some(morceaux.join("/"))
}

static PAQUET: OnceLock<Option<Paquet>> = OnceLock::new();

/// Le paquet que porte l'exécutable en cours, s'il en porte un (lu une
/// seule fois).
pub fn embarque() -> Option<&'static Paquet> {
    PAQUET.get_or_init(|| std::env::current_exe().ok().and_then(|exe| lire(&exe).ok().flatten())).as_ref()
}

/// Source d'un module embarqué (chemin tel que `querre` le calcule).
pub fn module(chemin: &str) -> Option<&'static str> {
    let e = embarque()?.entrees.iter().find(|e| e.genre == Genre::Module && e.nom == chemin)?;
    std::str::from_utf8(&e.contenu).ok()
}

/// Chemin à lire pour `p` : dans un programme autonome, la copie extraite
/// d'un fichier (ou d'un dossier) embarqué avec `--avec` ; sinon `p` tel
/// quel.
pub fn chemin(p: &str) -> Cow<'_, str> {
    let Some(paquet) = embarque().filter(|q| q.a_des_fichiers()) else { return Cow::Borrowed(p) };
    let Some(n) = normaliser(p) else { return Cow::Borrowed(p) };
    let prefixe = format!("{n}/");
    let vise = paquet.entrees.iter().any(|e| e.genre == Genre::Fichier && (e.nom == n || e.nom.starts_with(&prefixe)));
    match (vise, paquet.dossier_extrait()) {
        (true, Some(d)) => Cow::Owned(d.join(&n).to_string_lossy().into_owned()),
        _ => Cow::Borrowed(p),
    }
}

/// Paquet à la fin du fichier `exe` (`None` s'il n'y en a pas), et la
/// taille de l'exécutable qui le précède.
fn lire_avec_taille(exe: &Path) -> std::io::Result<(Option<Paquet>, u64)> {
    let mut f = std::fs::File::open(exe)?;
    let taille = f.metadata()?.len();
    if taille < FIN {
        return Ok((None, taille));
    }
    f.seek(SeekFrom::End(-(FIN as i64)))?;
    let mut fin = [0u8; FIN as usize];
    f.read_exact(&mut fin)?;
    if fin[8..] != SIGNATURE[..] {
        return Ok((None, taille));
    }
    let n = u64::from_le_bytes(fin[..8].try_into().expect("8 octets"));
    if n > taille - FIN {
        return Ok((None, taille));
    }
    f.seek(SeekFrom::Start(taille - FIN - n))?;
    let mut donnees = vec![0u8; n as usize];
    f.read_exact(&mut donnees)?;
    Ok((Paquet::decoder(&donnees), taille - FIN - n))
}

fn lire(exe: &Path) -> std::io::Result<Option<Paquet>> {
    lire_avec_taille(exe).map(|(p, _)| p)
}

/// Chemin qu'un `querre` lit (comme l'interpréteur : `.fari` ajouté au
/// besoin).
pub fn chemin_module(module: &str) -> String {
    if module.ends_with(".fari") { module.to_string() } else { format!("{module}.fari") }
}

/// Les `querre` d'un programme, blocs imbriqués compris : (chemin, ligne).
fn modules_charges(programme: &[Stmt], out: &mut Vec<(String, usize)>) {
    for s in programme {
        match s {
            Stmt::Import { module, line, .. } => out.push((chemin_module(module), *line)),
            Stmt::If { branches, else_body, .. } => {
                for (_, corps) in branches {
                    modules_charges(corps, out);
                }
                if let Some(corps) = else_body {
                    modules_charges(corps, out);
                }
            }
            Stmt::While { body, .. } | Stmt::ForEach { body, .. } | Stmt::ForRange { body, .. } | Stmt::FuncDef { body, .. } => {
                modules_charges(body, out)
            }
            Stmt::ClassDef { methods, .. } => {
                for m in methods {
                    modules_charges(&m.body, out);
                }
            }
            Stmt::Try { body, handlers, finally_body, .. } => {
                modules_charges(body, out);
                for h in handlers {
                    modules_charges(&h.body, out);
                }
                if let Some(corps) = finally_body {
                    modules_charges(corps, out);
                }
            }
            _ => {}
        }
    }
}

/// Analyse un fichier source : ses modules, ou l'erreur de syntaxe.
fn analyser(source: &str, nom: &str) -> Result<Vec<(String, usize)>, String> {
    let programme = crate::parser::parse(source).map_err(|e| e.with_file_si_absent(nom).to_string())?;
    let mut modules = Vec::new();
    modules_charges(&programme, &mut modules);
    Ok(modules)
}

/// Script principal et modules, lus et vérifiés.
fn rassembler(script: &str) -> Result<Vec<Entree>, String> {
    let source = std::fs::read_to_string(script).map_err(|e| format!("impossible de lire « {script} » ({e})"))?;
    let nom = Path::new(script).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| script.to_string());
    let dossier_du_script = Path::new(script).parent().map(Path::to_path_buf).unwrap_or_default();
    let mut a_voir: Vec<(String, usize, String)> = analyser(&source, script)?.into_iter().rev().map(|(m, l)| (m, l, script.to_string())).collect();
    let mut entrees = vec![Entree { genre: Genre::Principal, nom, contenu: source.into_bytes() }];
    let mut vus = HashSet::new();
    while let Some((module, ligne, depuis)) = a_voir.pop() {
        if !vus.insert(module.clone()) {
            continue;
        }
        // `querre` lit depuis le dossier courant ; à défaut, le dossier du
        // script (empaqueter depuis ailleurs).
        let lieu = [PathBuf::from(&module), dossier_du_script.join(&module)].into_iter().find(|p| p.is_file())
            .ok_or_else(|| format!("module « {module} » introuvable ({depuis}, ligne {ligne})"))?;
        let source = std::fs::read_to_string(&lieu).map_err(|e| format!("impossible de lire « {} » ({e})", lieu.display()))?;
        let lieu_affiche = lieu.to_string_lossy().into_owned();
        for (m, l) in analyser(&source, &lieu_affiche)?.into_iter().rev() {
            a_voir.push((m, l, lieu_affiche.clone()));
        }
        entrees.push(Entree { genre: Genre::Module, nom: module, contenu: source.into_bytes() });
    }
    Ok(entrees)
}

/// Fichiers donnés avec `--avec` (un dossier : tout son contenu), sous le
/// chemin relatif par lequel le script les lit.
fn fichiers_avec(chemins: &[String]) -> Result<Vec<Entree>, String> {
    fn parcourir(disque: &Path, nom: &str, out: &mut Vec<Entree>) -> Result<(), String> {
        let meta = std::fs::metadata(disque).map_err(|e| format!("« {nom} » introuvable ({e})"))?;
        if meta.is_dir() {
            let mut enfants: Vec<_> = std::fs::read_dir(disque).map_err(|e| format!("« {nom} » illisible ({e})"))?
                .filter_map(Result::ok).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
            enfants.sort();
            for enfant in enfants {
                parcourir(&disque.join(&enfant), &format!("{nom}/{enfant}"), out)?;
            }
        } else if meta.is_file() {
            let contenu = std::fs::read(disque).map_err(|e| format!("« {nom} » illisible ({e})"))?;
            out.push(Entree { genre: Genre::Fichier, nom: nom.to_string(), contenu });
        }
        Ok(())
    }
    let mut out = Vec::new();
    for c in chemins {
        let nom = normaliser(c).ok_or_else(|| format!("--avec « {c} » : donner un chemin relatif au dossier courant, sans « .. » (celui que le script lit)"))?;
        parcourir(Path::new(&nom), &nom, &mut out)?;
    }
    let mut vus = HashSet::new();
    out.retain(|e| vus.insert(e.nom.clone()));
    Ok(out)
}

/// `fari --empaqueter script.fari [-o programme] [--avec chemin]…`.
pub fn empaqueter(args: &[String]) -> i32 {
    const USAGE: &str = "Usage : fari --empaqueter script.fari [-o programme] [--avec fichier_ou_dossier]…";
    let mut script = None;
    let mut sortie = None;
    let mut avec = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            o @ ("-o" | "--sortie" | "--avec" | "-a") => match args.get(i + 1) {
                Some(s) if o == "--avec" || o == "-a" => {
                    avec.push(s.clone());
                    i += 1;
                }
                Some(s) => {
                    sortie = Some(s.clone());
                    i += 1;
                }
                None => {
                    eprintln!("fari --empaqueter : {o} attend un chemin\n{USAGE}");
                    return 2;
                }
            },
            "-h" | "--help" | "--aide" => {
                println!("{USAGE}");
                println!();
                println!("Fait de script.fari un programme qui se lance seul, sans Fari installé :");
                println!("une copie de ce fari avec le script, les modules qu'il charge (querre) et");
                println!("les fichiers donnés avec --avec (images, sons, données ; un dossier entier).");
                println!("Le script lit ces fichiers sous le même chemin qu'avant (« images/heros.png »).");
                println!("Le programme marche sur le même système (et le même processeur) que ce fari.");
                println!("Par défaut, il porte le nom du script sans « .fari ».");
                return 0;
            }
            a if a.starts_with('-') && a.len() > 1 => {
                eprintln!("fari --empaqueter : option inconnue « {a} »\n{USAGE}");
                return 2;
            }
            a if script.is_none() => script = Some(a.to_string()),
            a => {
                eprintln!("fari --empaqueter : un seul script à la fois (« {a} » en trop ; un fichier à embarquer se donne avec --avec)\n{USAGE}");
                return 2;
            }
        }
        i += 1;
    }
    let Some(script) = script else {
        eprintln!("{USAGE}");
        return 2;
    };
    let sortie = sortie.unwrap_or_else(|| {
        let p = Path::new(&script);
        match p.extension() {
            Some(e) if e == "fari" => p.with_extension("").to_string_lossy().into_owned(),
            _ => format!("{script}.programme"),
        }
    });
    match produire(&script, &sortie, &avec) {
        Ok((modules, fichiers, taille)) => {
            let compte = |n: usize, un: &str, plusieurs: &str| match n {
                0 => String::new(),
                1 => format!(", 1 {un}"),
                n => format!(", {n} {plusieurs}"),
            };
            println!("✦ {sortie} : programme autonome ({script}{}{}, {:.1} Mo)",
                compte(modules, "module", "modules"), compte(fichiers, "fichier", "fichiers"), taille as f64 / 1e6);
            0
        }
        Err(e) => {
            eprintln!("✦ fari --empaqueter : {e}");
            1
        }
    }
}

/// Écrit le programme ; rend le nombre de modules, de fichiers et la taille.
fn produire(script: &str, sortie: &str, avec: &[String]) -> Result<(usize, usize, u64), String> {
    let mut entrees = rassembler(script)?;
    let modules = entrees.len() - 1;
    let fichiers = fichiers_avec(avec)?;
    let nb_fichiers = fichiers.len();
    entrees.extend(fichiers);
    let paquet = Paquet::nouveau(entrees);
    let exe = std::env::current_exe().map_err(|e| format!("emplacement de fari introuvable ({e})"))?;
    let meme = |a: &Path, b: &Path| matches!((a.canonicalize(), b.canonicalize()), (Ok(x), Ok(y)) if x == y);
    if meme(Path::new(sortie), &exe) {
        return Err(format!("« {sortie} » est fari lui-même : choisir un autre nom avec -o"));
    }
    if meme(Path::new(sortie), Path::new(script)) {
        return Err(format!("« {sortie} » est le script lui-même : choisir un autre nom avec -o"));
    }
    // Un fari lui-même empaqueté ne garde que son exécutable.
    let (_, taille_exe) = lire_avec_taille(&exe).map_err(|e| format!("lecture de {} impossible ({e})", exe.display()))?;
    let donnees = paquet.encoder();
    let partiel = format!("{sortie}.partiel");
    let ecrire = || -> std::io::Result<u64> {
        let mut source = std::fs::File::open(&exe)?.take(taille_exe);
        let mut f = std::fs::File::create(&partiel)?;
        let mut n = std::io::copy(&mut source, &mut f)?;
        f.write_all(&donnees)?;
        f.write_all(&(donnees.len() as u64).to_le_bytes())?;
        f.write_all(SIGNATURE)?;
        n += donnees.len() as u64 + FIN;
        f.sync_all()?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            f.set_permissions(std::fs::Permissions::from_mode(0o755))?;
        }
        drop(f);
        std::fs::rename(&partiel, sortie)?;
        Ok(n)
    };
    let taille = ecrire().map_err(|e| {
        let _ = std::fs::remove_file(&partiel);
        format!("impossible d'écrire « {sortie} » ({e})")
    })?;
    Ok((modules, nb_fichiers, taille))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entree(genre: Genre, nom: &str, contenu: &[u8]) -> Entree {
        Entree { genre, nom: nom.into(), contenu: contenu.to_vec() }
    }

    #[test]
    fn aller_retour() {
        let p = Paquet::nouveau(vec![
            entree(Genre::Principal, "jeu.fari", b"dist 1\n"),
            entree(Genre::Module, "outils/a.fari", "é€\n".as_bytes()),
            entree(Genre::Fichier, "images/x.png", &[0x89, b'P', 0xff, 0]),
        ]);
        let q = Paquet::decoder(&p.encoder()).expect("paquet");
        assert_eq!(q.entrees, p.entrees);
        assert_eq!(q.empreinte, p.empreinte);
        assert_eq!(q.principal(), ("jeu.fari", "dist 1\n"));
        assert!(Paquet::decoder(&p.encoder()[..10]).is_none());
        assert!(Paquet::decoder(&[]).is_none());
        // Un module qui n'est pas de l'UTF-8, ou un script principal ailleurs
        // qu'en tête, est refusé.
        let mauvais = Paquet::nouveau(vec![entree(Genre::Principal, "a", b"x"), entree(Genre::Module, "m", &[0xff])]);
        assert!(Paquet::decoder(&mauvais.encoder()).is_none());
        let mauvais = Paquet::nouveau(vec![entree(Genre::Module, "m", b"x")]);
        assert!(Paquet::decoder(&mauvais.encoder()).is_none());
    }

    #[test]
    fn chemins_normalises() {
        assert_eq!(normaliser("./images//a.png").as_deref(), Some("images/a.png"));
        assert_eq!(normaliser("images/").as_deref(), Some("images"));
        assert_eq!(normaliser("/etc/passwd"), None);
        assert_eq!(normaliser("../a"), None);
        assert_eq!(normaliser("a/../b"), None);
        assert_eq!(normaliser("."), None);
    }

    #[test]
    fn modules_imbriques() {
        let src = "querre \"a\"\nsi vrai:\n    querre \"b.fari\" comme B\nci fine\nsavir f():\n    querre x de \"c\"\nci fine\n";
        let m: Vec<String> = analyser(src, "t.fari").expect("analyse").into_iter().map(|(m, _)| m).collect();
        assert_eq!(m, ["a.fari", "b.fari", "c.fari"]);
    }
}
