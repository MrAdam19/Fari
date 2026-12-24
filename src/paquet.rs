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
//!
//! Pour un autre système (`--cible linux-aarch64`, `windows-x86_64`…), la
//! copie de `fari` est celle de la release de la même version, téléchargée
//! depuis GitHub (empreinte vérifiée) et gardée dans le cache
//! (`~/.cache/fari/bases/<version>/<cible>/`) ; `--base` donne un `fari`
//! déjà là. Le paquet est le même pour tous les systèmes.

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

/// Cache de Fari : `$XDG_CACHE_HOME/fari` (sinon `~/.cache/fari`) ;
/// `%LOCALAPPDATA%\fari` sous Windows, `~/Library/Caches/fari` sous macOS.
pub(crate) fn cache_fari() -> Option<PathBuf> {
    let absolu = |v: &str| std::env::var_os(v).map(PathBuf::from).filter(|p| p.is_absolute());
    let base = match std::env::consts::OS {
        "windows" => absolu("LOCALAPPDATA")?,
        "macos" => absolu("XDG_CACHE_HOME").or_else(|| absolu("HOME").map(|h| h.join("Library").join("Caches")))?,
        _ => absolu("XDG_CACHE_HOME").or_else(|| absolu("HOME").map(|h| h.join(".cache")))?,
    };
    Some(base.join("fari"))
}

/// Dossier où les programmes autonomes extraient leurs fichiers.
fn dossier_cache() -> Option<PathBuf> {
    cache_fari().map(|c| c.join("paquets"))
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

/// Nom de fichier d'un module (`.fari` ajouté au besoin).
pub fn chemin_module(module: &str) -> String {
    if module.ends_with(".fari") { module.to_string() } else { format!("{module}.fari") }
}

/// Chemin que lit `querre "module"` écrit dans le fichier `importeur` : à
/// côté de lui (dans le dossier courant sans importeur, en mode interactif).
/// Toujours joint par « / », pour donner le même nom sur tous les systèmes
/// (clés des programmes autonomes, messages d'erreur).
pub fn chemin_depuis(importeur: Option<&str>, module: &str) -> String {
    let m = chemin_module(module);
    if Path::new(&m).is_absolute() || m.starts_with('/') {
        return m;
    }
    let dossier = importeur.and_then(|f| f.rfind(['/', '\\']).map(|i| &f[..i]));
    match dossier {
        Some(d) if !d.is_empty() => format!("{d}/{m}"),
        Some(_) => format!("/{m}"),
        None => m,
    }
}

/// Message d'un import circulaire (`chaine` : du premier module rechargé à
/// lui-même).
pub fn message_circulaire(chaine: &[&str]) -> String {
    format!("'querre': import circulaire ({}).", chaine.join(" → "))
}

/// Les `querre` d'un programme, blocs imbriqués compris : (module, ligne).
fn modules_charges(programme: &[Stmt], out: &mut Vec<(String, usize)>) {
    for s in programme {
        match s {
            Stmt::Import { module, line, .. } => out.push((module.clone(), *line)),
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

/// Script principal et modules, lus et vérifiés. Un module est rangé sous
/// le chemin que l'interpréteur calculera dans le programme autonome (à
/// côté du fichier qui l'importe, le script s'appelant de son seul nom).
fn rassembler(script: &str) -> Result<Vec<Entree>, String> {
    let source = std::fs::read_to_string(script).map_err(|e| format!("impossible de lire « {script} » ({e})"))?;
    let nom = Path::new(script).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| script.to_string());
    let dossier_du_script = Path::new(script).parent().map(Path::to_path_buf).unwrap_or_default();
    // (module, ligne, fichier qui l'importe : nom dans le paquet, chemin affiché)
    let mut a_voir: Vec<(String, usize, String, String)> = analyser(&source, script)?.into_iter().rev()
        .map(|(m, l)| (m, l, nom.clone(), script.to_string())).collect();
    let mut entrees = vec![Entree { genre: Genre::Principal, nom, contenu: source.into_bytes() }];
    let mut vus = HashSet::new();
    while let Some((module, ligne, importeur, depuis)) = a_voir.pop() {
        let cle = chemin_depuis(Some(&importeur), &module);
        if !vus.insert(cle.clone()) {
            continue;
        }
        let lieu = if Path::new(&cle).is_absolute() { PathBuf::from(&cle) } else { dossier_du_script.join(&cle) };
        if !lieu.is_file() {
            return Err(format!("module « {cle} » introuvable ({depuis}, ligne {ligne})"));
        }
        let source = std::fs::read_to_string(&lieu).map_err(|e| format!("impossible de lire « {} » ({e})", lieu.display()))?;
        let lieu_affiche = lieu.to_string_lossy().into_owned();
        for (m, l) in analyser(&source, &lieu_affiche)?.into_iter().rev() {
            a_voir.push((m, l, cle.clone(), lieu_affiche.clone()));
        }
        entrees.push(Entree { genre: Genre::Module, nom: cle, contenu: source.into_bytes() });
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

/// Système d'un exécutable d'après son en-tête (ELF, PE ou Mach-O), écrit
/// comme `mise_a_jour::CIBLES` ; `None` si ce n'en est pas un connu.
pub(crate) fn cible_de(o: &[u8]) -> Option<&'static str> {
    let u16le = |i: usize| o.get(i..i + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let u32le = |i: usize| o.get(i..i + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    if o.starts_with(b"\x7fELF") {
        return match (*o.get(5)?, u16le(18)?) {
            (1, 0x3E) => Some("linux-x86_64"),
            (1, 0xB7) => Some("linux-aarch64"),
            _ => None,
        };
    }
    if o.starts_with(b"MZ") {
        let pe = u32le(0x3C)? as usize;
        return match (o.get(pe..pe + 4)?, u16le(pe + 4)?) {
            (b"PE\0\0", 0x8664) => Some("windows-x86_64"),
            _ => None,
        };
    }
    match (u32le(0)?, u32le(4)?) {
        (0xFEED_FACF, 0x0100_0007) => Some("macos-x86_64"),
        (0xFEED_FACF, 0x0100_000C) => Some("macos-aarch64"),
        _ => None,
    }
}

/// Vérifie qu'un exécutable donné comme base est un `fari` pour `cible`
/// qui sait porter un paquet.
fn verifier_base(o: &[u8], cible: &str, nom: &str) -> Result<(), String> {
    match cible_de(o) {
        None => Err(format!("« {nom} » n'est pas un programme pour l'un des systèmes connus ({})", crate::mise_a_jour::CIBLES.join(", "))),
        Some(c) if c != cible => Err(format!("« {nom} » est un programme pour {c}, pas pour {cible}")),
        Some(_) if !o.windows(SIGNATURE.len()).any(|w| w == SIGNATURE) => {
            Err(format!("« {nom} » n'est pas un fari qui sait porter un programme (Fari 2.31.1 ou plus récent)"))
        }
        Some(_) => Ok(()),
    }
}

/// Le `fari` de la release de cette version pour `cible` : pris dans le
/// cache, sinon téléchargé (empreinte vérifiée) puis gardé.
fn base_telechargee(cible: &str) -> Result<PathBuf, String> {
    use crate::mise_a_jour as maj;
    let version = env!("CARGO_PKG_VERSION");
    let programme = maj::nom_programme(cible);
    let dossier = cache_fari().ok_or("dossier de cache introuvable")?.join("bases").join(version).join(cible);
    let chemin = dossier.join(programme);
    if let Ok(o) = std::fs::read(&chemin) {
        if verifier_base(&o, cible, &chemin.to_string_lossy()).is_ok() {
            return Ok(chemin);
        }
    }
    // Pour les tests : une autre adresse que les releases de GitHub.
    let source = std::env::var("FARI_EMPAQUETER_SOURCE").unwrap_or_else(|_| "https://github.com/MrAdam19/Fari/releases/download".into());
    let archive = maj::nom_archive_pour(cible);
    let url = format!("{}/v{version}/{archive}", source.trim_end_matches('/'));
    println!("Téléchargement de Fari {version} pour {cible} ({archive})…");
    let conseil = format!("\n  Sans réseau, ou si cette version n'est pas publiée : --base chemin/vers/un/fari/pour/{cible}");
    let octets = maj::telecharger_verifie(&url).map_err(|e| format!("pas de Fari {version} prêt pour {cible} : {e}{conseil}"))?;
    let o = maj::extraire_programme(&octets, &archive, programme)?;
    verifier_base(&o, cible, &url)?;
    std::fs::create_dir_all(&dossier).map_err(|e| format!("cache {} ({e})", dossier.display()))?;
    let partiel = dossier.join(format!("{programme}.{}.partiel", std::process::id()));
    std::fs::write(&partiel, &o).and_then(|()| std::fs::rename(&partiel, &chemin)).map_err(|e| {
        let _ = std::fs::remove_file(&partiel);
        format!("cache {} ({e})", dossier.display())
    })?;
    Ok(chemin)
}

/// Début d'un fichier (pour lire son en-tête).
fn debut(chemin: &str) -> Result<Vec<u8>, String> {
    let mut o = Vec::new();
    std::fs::File::open(chemin).and_then(|f| f.take(4096).read_to_end(&mut o)).map_err(|e| format!("impossible de lire « {chemin} » ({e})"))?;
    Ok(o)
}

/// `fari --empaqueter script.fari [-o programme] [--avec chemin]…
/// [--cible système] [--base fari]`.
pub fn empaqueter(args: &[String]) -> i32 {
    const USAGE: &str = "Usage : fari --empaqueter script.fari [-o programme] [--avec fichier_ou_dossier]… [--cible système] [--base fari]";
    let mut script = None;
    let mut sortie = None;
    let mut avec = Vec::new();
    let mut cible = None;
    let mut base = None;
    let ici = crate::mise_a_jour::cible_ici();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            o @ ("-o" | "--sortie" | "--avec" | "-a" | "--cible" | "-c" | "--base") => match args.get(i + 1) {
                Some(s) => {
                    match o {
                        "--avec" | "-a" => avec.push(s.clone()),
                        "--cible" | "-c" => cible = Some(s.clone()),
                        "--base" => base = Some(s.clone()),
                        _ => sortie = Some(s.clone()),
                    }
                    i += 1;
                }
                None => {
                    eprintln!("fari --empaqueter : {o} attend une valeur\n{USAGE}");
                    return 2;
                }
            },
            "-h" | "--help" | "--aide" => {
                println!("{USAGE}");
                println!();
                println!("Fait de script.fari un programme qui se lance seul, sans Fari installé :");
                println!("une copie de fari avec le script, les modules qu'il charge (querre) et");
                println!("les fichiers donnés avec --avec (images, sons, données ; un dossier entier).");
                println!("Le script lit ces fichiers sous le même chemin qu'avant (« images/heros.png »).");
                println!("Par défaut, il porte le nom du script sans « .fari » (« .exe » pour Windows).");
                println!();
                println!("Le programme marche sur un système : celui de ce fari ({ici}), ou celui de");
                println!("--cible ({}) : le fari de ce", crate::mise_a_jour::CIBLES.join(", "));
                println!("système est alors téléchargé depuis la release de Fari {} (une fois,", env!("CARGO_PKG_VERSION"));
                println!("empreinte vérifiée). --base prend un fari déjà là à la place.");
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
    if let Some(c) = &cible {
        if *c != ici && !crate::mise_a_jour::CIBLES.contains(&c.as_str()) {
            eprintln!("fari --empaqueter : système inconnu « {c} » (connus : {})", crate::mise_a_jour::CIBLES.join(", "));
            return 2;
        }
    }
    // Le système visé : celui de --base, sinon --cible, sinon celui-ci.
    let cible = match &base {
        Some(b) => match debut(b).map(|o| cible_de(&o)) {
            Ok(Some(c)) if cible.as_deref().is_none_or(|v| v == c) => c.to_string(),
            Ok(Some(c)) => {
                eprintln!("✦ fari --empaqueter : « {b} » est un programme pour {c}, pas pour {}", cible.unwrap_or_default());
                return 1;
            }
            Ok(None) => {
                eprintln!("✦ fari --empaqueter : « {b} » n'est pas un programme pour l'un des systèmes connus ({})", crate::mise_a_jour::CIBLES.join(", "));
                return 1;
            }
            Err(e) => {
                eprintln!("✦ fari --empaqueter : {e}");
                return 1;
            }
        },
        None => cible.unwrap_or_else(|| ici.clone()),
    };
    let sortie = sortie.unwrap_or_else(|| {
        let p = Path::new(&script);
        let nom = match p.extension() {
            Some(e) if e == "fari" => p.with_extension("").to_string_lossy().into_owned(),
            _ => format!("{script}.programme"),
        };
        if cible.starts_with("windows") { format!("{nom}.exe") } else { nom }
    });
    match produire(&script, &sortie, &avec, &cible, base.as_deref()) {
        Ok((modules, fichiers, taille)) => {
            let compte = |n: usize, un: &str, plusieurs: &str| match n {
                0 => String::new(),
                1 => format!(", 1 {un}"),
                n => format!(", {n} {plusieurs}"),
            };
            let pour = if cible == ici { String::new() } else { format!(" pour {cible}") };
            println!("✦ {sortie} : programme autonome{pour} ({script}{}{}, {:.1} Mo)",
                compte(modules, "module", "modules"), compte(fichiers, "fichier", "fichiers"), taille as f64 / 1e6);
            0
        }
        Err(e) => {
            eprintln!("✦ fari --empaqueter : {e}");
            1
        }
    }
}

/// Écrit le programme pour `cible` ; rend le nombre de modules, de
/// fichiers et la taille.
fn produire(script: &str, sortie: &str, avec: &[String], cible: &str, base: Option<&str>) -> Result<(usize, usize, u64), String> {
    // Tout est vérifié avant de télécharger quoi que ce soit.
    let mut entrees = rassembler(script)?;
    let modules = entrees.len() - 1;
    let fichiers = fichiers_avec(avec)?;
    let nb_fichiers = fichiers.len();
    entrees.extend(fichiers);
    let paquet = Paquet::nouveau(entrees);
    let ce_fari = std::env::current_exe().map_err(|e| format!("emplacement de fari introuvable ({e})"))?;
    let meme = |a: &Path, b: &Path| matches!((a.canonicalize(), b.canonicalize()), (Ok(x), Ok(y)) if x == y);
    for (autre, quoi) in [(Some(ce_fari.as_path()), "fari lui-même"), (base.map(Path::new), "la base (--base)"), (Some(Path::new(script)), "le script lui-même")] {
        if autre.is_some_and(|a| meme(Path::new(sortie), a)) {
            return Err(format!("« {sortie} » est {quoi} : choisir un autre nom avec -o"));
        }
    }
    let exe = match base {
        Some(b) => {
            let o = std::fs::read(b).map_err(|e| format!("impossible de lire « {b} » ({e})"))?;
            verifier_base(&o, cible, b)?;
            PathBuf::from(b)
        }
        None if cible == crate::mise_a_jour::cible_ici() => ce_fari,
        None => base_telechargee(cible)?,
    };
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
    fn systemes_reconnus() {
        let mut elf = vec![0u8; 64];
        elf[..4].copy_from_slice(b"\x7fELF");
        elf[5] = 1;
        elf[18] = 0xB7;
        assert_eq!(cible_de(&elf), Some("linux-aarch64"));
        elf[18] = 0x3E;
        assert_eq!(cible_de(&elf), Some("linux-x86_64"));
        let mut pe = vec![0u8; 256];
        pe[..2].copy_from_slice(b"MZ");
        pe[0x3C] = 0x80;
        pe[0x80..0x84].copy_from_slice(b"PE\0\0");
        pe[0x84..0x86].copy_from_slice(&0x8664u16.to_le_bytes());
        assert_eq!(cible_de(&pe), Some("windows-x86_64"));
        let mut macho = 0xFEED_FACFu32.to_le_bytes().to_vec();
        macho.extend_from_slice(&0x0100_000Cu32.to_le_bytes());
        assert_eq!(cible_de(&macho), Some("macos-aarch64"));
        assert_eq!(cible_de(b"#!/bin/sh\n"), None);
        assert_eq!(cible_de(b"MZ"), None);
        // Le fari en cours est reconnu, pour ce système.
        let ici = std::fs::read(std::env::current_exe().unwrap()).unwrap();
        assert_eq!(cible_de(&ici), Some(crate::mise_a_jour::cible_ici().as_str()).filter(|c| crate::mise_a_jour::CIBLES.contains(c)));
        assert!(verifier_base(&elf, "linux-x86_64", "x").unwrap_err().contains("sait porter"));
        assert!(verifier_base(&elf, "linux-aarch64", "x").unwrap_err().contains("pas pour linux-aarch64"));
    }

    #[test]
    fn modules_imbriques() {
        let src = "querre \"a\"\nsi vrai:\n    querre \"b.fari\" comme B\nci fine\nsavir f():\n    querre x de \"c\"\nci fine\n";
        let m: Vec<String> = analyser(src, "t.fari").expect("analyse").into_iter().map(|(m, _)| m).collect();
        assert_eq!(m, ["a", "b.fari", "c"]);
    }

    #[test]
    fn chemin_d_un_module() {
        assert_eq!(chemin_depuis(None, "m"), "m.fari");
        assert_eq!(chemin_depuis(Some("prog.fari"), "m"), "m.fari");
        assert_eq!(chemin_depuis(Some("sous/prog.fari"), "m.fari"), "sous/m.fari");
        assert_eq!(chemin_depuis(Some("sous/prog.fari"), "outils/aide"), "sous/outils/aide.fari");
        assert_eq!(chemin_depuis(Some("a\\b.fari"), "m"), "a/m.fari");
        assert_eq!(chemin_depuis(Some("/prog.fari"), "m"), "/m.fari");
        assert_eq!(chemin_depuis(Some("sous/prog.fari"), "/abs/m"), "/abs/m.fari");
        assert_eq!(message_circulaire(&["a.fari", "b.fari", "a.fari"]), "'querre': import circulaire (a.fari → b.fari → a.fari).");
    }
}
