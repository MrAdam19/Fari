//! `fari --mettre-a-jour` : remplace ce programme par la dernière version
//! publiée sur GitHub.
//!
//! À chaque release, `.github/workflows/release.yml` compile Fari pour Linux
//! et joint à la release `fari-linux-<arch>.tar.gz` et son empreinte
//! `fari-linux-<arch>.tar.gz.sha256`. La mise à jour lit la dernière release,
//! télécharge l'archive de cette machine, vérifie l'empreinte, s'assure que
//! le nouveau programme se lance et donne la bonne version, puis prend la
//! place de l'ancien d'un seul coup (renommage) : jamais de programme à
//! moitié écrit.
//!
//! Fari ne contacte GitHub que lorsque l'on tape cette commande.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use sha2::{Digest, Sha256};

const DERNIERE: &str = "https://api.github.com/repos/MrAdam19/Fari/releases/latest";
/// Une archive de Fari fait une vingtaine de Mo ; au-delà, c'est une erreur.
const TAILLE_MAX: u64 = 512 * 1024 * 1024;

/// Systèmes (« système-processeur ») pour lesquels une release joint un
/// programme prêt.
pub const CIBLES: &[&str] = &["linux-x86_64", "linux-aarch64", "windows-x86_64", "macos-aarch64", "macos-x86_64"];

/// Le système de cette machine, écrit comme dans `CIBLES`.
pub fn cible_ici() -> String {
    format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH)
}

/// Archive d'une release pour `cible` : `.zip` pour Windows, `.tar.gz`
/// ailleurs.
pub fn nom_archive_pour(cible: &str) -> String {
    if cible.starts_with("windows") { format!("fari-{cible}.zip") } else { format!("fari-{cible}.tar.gz") }
}

/// Nom du programme dans l'archive.
pub fn nom_programme(cible: &str) -> &'static str {
    if cible.starts_with("windows") { "fari.exe" } else { "fari" }
}

/// Fichier joint aux releases pour cette machine, s'il y en a un.
pub fn nom_archive() -> Option<String> {
    let ici = cible_ici();
    CIBLES.contains(&ici.as_str()).then(|| nom_archive_pour(&ici))
}

/// « 2.30.2 » ou « v2.30.2 » → [2, 30, 2] ; `None` pour une préversion.
fn numeros(v: &str) -> Option<Vec<u64>> {
    v.trim().trim_start_matches('v').split('.').map(|x| x.parse().ok()).collect()
}

/// `fari --mettre-a-jour [args]` ; rend le code de sortie.
pub fn lancer(args: &[String]) -> i32 {
    if let Some(a) = args.first() {
        if a == "--help" || a == "-h" {
            println!("fari --mettre-a-jour : installe la dernière version de Fari publiée sur GitHub.");
            println!("Le programme est vérifié (empreinte SHA-256, version) avant de remplacer celui-ci.");
            return 0;
        }
        eprintln!("fari --mettre-a-jour : argument inconnu « {a} »");
        return 2;
    }
    match mettre_a_jour() {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("✦ Mise à jour impossible — {e}");
            1
        }
    }
}

fn mettre_a_jour() -> Result<(), String> {
    // Pour les tests : une autre adresse que GitHub, une autre version actuelle.
    let source = std::env::var("FARI_MISE_A_JOUR_SOURCE").unwrap_or_else(|_| DERNIERE.to_string());
    let actuelle = std::env::var("FARI_MISE_A_JOUR_VERSION").unwrap_or_else(|_| env!("CARGO_PKG_VERSION").to_string());

    let programme = std::env::current_exe().and_then(|p| p.canonicalize()).map_err(|e| format!("emplacement de ce programme introuvable ({e})"))?;
    if let Some(code) = dossier_de_code(&programme) {
        return Err(format!(
            "ce Fari a été compilé depuis son code ({}).\n  Pour le mettre à jour : cd {} && git pull && cargo build --release",
            programme.display(),
            code.display()
        ));
    }
    let nom = nom_archive().ok_or_else(|| {
        format!(
            "pas de programme prêt pour {} {} : compilez Fari depuis son code (voir le README)",
            std::env::consts::OS,
            std::env::consts::ARCH
        )
    })?;

    println!("Recherche de la dernière version de Fari…");
    let release = lire_json(&source)?;
    let tag = release["tag_name"].as_str().ok_or("réponse de GitHub sans numéro de version")?;
    let nouvelle = tag.trim_start_matches('v');
    match (numeros(nouvelle), numeros(&actuelle)) {
        (Some(n), Some(a)) if n <= a => {
            println!("Fari {actuelle} est à jour.");
            return Ok(());
        }
        (Some(_), Some(_)) => {}
        _ => return Err(format!("versions impossibles à comparer (« {actuelle} » et « {tag} »)")),
    }

    let fichier = |n: &str| -> Option<(String, u64)> {
        release["assets"].as_array()?.iter().find(|a| a["name"] == n).and_then(|a| Some((a["browser_download_url"].as_str()?.to_string(), a["size"].as_u64().unwrap_or(0))))
    };
    let pas_pret = || format!("Fari {nouvelle} est publié, mais son programme pour cette machine ({nom}) n'est pas encore prêt : réessayez dans une demi-heure");
    let (url, taille) = fichier(&nom).ok_or_else(pas_pret)?;
    let (url_empreinte, _) = fichier(&format!("{nom}.sha256")).ok_or_else(pas_pret)?;

    println!("Nouvelle version : {nouvelle} (vous avez {actuelle}).");
    println!("Téléchargement de {nom} ({:.1} Mo)…", taille as f64 / 1e6);
    let archive = telecharger(&url)?;
    let attendue = String::from_utf8_lossy(&telecharger(&url_empreinte)?).split_whitespace().next().unwrap_or("").to_lowercase();
    let obtenue: String = Sha256::digest(&archive).iter().map(|o| format!("{o:02x}")).collect();
    if attendue.len() != 64 || attendue != obtenue {
        return Err("l'archive téléchargée ne correspond pas à son empreinte SHA-256 : rien n'a été changé".into());
    }
    println!("Empreinte vérifiée.");
    let binaire = extraire_programme(&archive, &nom, nom_programme(&cible_ici()))?;
    installer(&programme, &binaire, nouvelle)?;
    println!("Fari {nouvelle} est installé : {}", programme.display());
    if let Some(page) = release["html_url"].as_str() {
        println!("Nouveautés : {page}");
    }
    Ok(())
}

/// Dossier du code source si ce programme est celui de `cargo build`
/// (`…/target/release/fari`) : le remplacer mélangerait les deux.
fn dossier_de_code(programme: &Path) -> Option<PathBuf> {
    programme.ancestors().find(|d| d.file_name().is_some_and(|n| n == "target")).and_then(Path::parent).filter(|code| code.join("Cargo.toml").is_file()).map(Path::to_path_buf)
}

fn erreur_reseau(url: &str, e: ureq::Error) -> String {
    match e {
        ureq::Error::StatusCode(403) | ureq::Error::StatusCode(429) => "GitHub limite le nombre de demandes : réessayez dans une heure".into(),
        ureq::Error::StatusCode(404) => format!("aucune release trouvée ({url})"),
        e => format!("impossible de joindre {url} ({e})"),
    }
}

fn lire_json(url: &str) -> Result<serde_json::Value, String> {
    let r = crate::web::delai(crate::web::get(url).header("Accept", "application/vnd.github+json"), Duration::from_secs(30)).call().map_err(|e| erreur_reseau(url, e))?;
    crate::web::json(r).map_err(|e| format!("réponse illisible de {url} ({e})"))
}

pub(crate) fn telecharger(url: &str) -> Result<Vec<u8>, String> {
    let r = crate::web::delai(crate::web::get(url), Duration::from_secs(30 * 60)).call().map_err(|e| erreur_reseau(url, e))?;
    r.into_body().with_config().limit(TAILLE_MAX).read_to_vec().map_err(|e| format!("téléchargement interrompu ({e})"))
}

/// Télécharge l'archive `url` et son empreinte `url.sha256`, vérifie
/// l'empreinte et rend l'archive.
pub(crate) fn telecharger_verifie(url: &str) -> Result<Vec<u8>, String> {
    let archive = telecharger(url)?;
    let attendue = String::from_utf8_lossy(&telecharger(&format!("{url}.sha256"))?).split_whitespace().next().unwrap_or("").to_lowercase();
    let obtenue: String = Sha256::digest(&archive).iter().map(|o| format!("{o:02x}")).collect();
    if attendue.len() != 64 || attendue != obtenue {
        return Err(format!("l'archive téléchargée ({url}) ne correspond pas à son empreinte SHA-256"));
    }
    Ok(archive)
}

/// Le programme `nom` d'une archive de release (`.zip` ou `.tar.gz`).
pub(crate) fn extraire_programme(archive: &[u8], nom_archive: &str, nom: &str) -> Result<Vec<u8>, String> {
    if !nom_archive.ends_with(".zip") {
        return extraire(archive, nom);
    }
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(archive)).map_err(|e| format!("archive illisible ({e})"))?;
    let mut f = zip.by_name(nom).map_err(|_| format!("l'archive ne contient pas « {nom} »"))?;
    let mut o = Vec::new();
    (&mut f).take(TAILLE_MAX).read_to_end(&mut o).map_err(|e| format!("archive illisible ({e})"))?;
    Ok(o)
}

/// Contenu du fichier `nom` d'une archive .tar.gz.
fn extraire(archive: &[u8], nom: &str) -> Result<Vec<u8>, String> {
    let mut tar = Vec::new();
    flate2::read::GzDecoder::new(archive).take(TAILLE_MAX).read_to_end(&mut tar).map_err(|e| format!("archive illisible ({e})"))?;
    let mut i = 0;
    while i + 512 <= tar.len() {
        let entete = &tar[i..i + 512];
        if entete.iter().all(|o| *o == 0) {
            break;
        }
        let texte = |a: usize, b: usize| String::from_utf8_lossy(&entete[a..b]).trim_matches(|c: char| c == '\0' || c == ' ').to_string();
        let taille = usize::from_str_radix(&texte(124, 136), 8).map_err(|_| "archive illisible (taille d'un fichier)".to_string())?;
        let debut = i + 512;
        let fin = debut.checked_add(taille).filter(|f| *f <= tar.len()).ok_or("archive tronquée")?;
        let type_ = entete[156];
        if (type_ == b'0' || type_ == 0) && texte(0, 100).trim_start_matches("./") == nom {
            return Ok(tar[debut..fin].to_vec());
        }
        i = debut + taille.div_ceil(512) * 512;
    }
    Err(format!("l'archive ne contient pas « {nom} »"))
}

/// Écrit le nouveau programme à côté de l'ancien, vérifie qu'il se lance et
/// donne `version`, puis le met à sa place.
fn installer(programme: &Path, binaire: &[u8], version: &str) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let dossier = programme.parent().ok_or("dossier du programme introuvable")?;
    let provisoire = dossier.join(format!(".fari-nouveau-{}", std::process::id()));
    let refus = |e: std::io::Error| {
        if e.kind() == std::io::ErrorKind::PermissionDenied {
            format!("pas le droit d'écrire dans {} : relancez avec sudo fari --mettre-a-jour", dossier.display())
        } else {
            format!("écriture impossible dans {} ({e})", dossier.display())
        }
    };
    std::fs::write(&provisoire, binaire).map_err(refus)?;
    let essai = (|| -> Result<(), String> {
        std::fs::set_permissions(&provisoire, std::fs::Permissions::from_mode(0o755)).map_err(|e| format!("droits du programme ({e})"))?;
        let sortie = std::process::Command::new(&provisoire).arg("--version").output().map_err(|e| format!("le nouveau programme ne se lance pas sur cette machine ({e})"))?;
        let dit = String::from_utf8_lossy(&sortie.stdout).trim().to_string();
        if !sortie.status.success() || dit != format!("fari {version}") {
            return Err(format!("le nouveau programme ne donne pas la version attendue ({version}) mais « {dit} » : rien n'a été changé"));
        }
        std::fs::rename(&provisoire, programme).map_err(refus)
    })();
    if essai.is_err() {
        let _ = std::fs::remove_file(&provisoire);
    }
    essai
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert!(numeros("v2.30.2") > numeros("2.30.1"));
        assert!(numeros("2.31.0") > numeros("2.30.12"));
        assert!(numeros("10.0.0") > numeros("9.99.99"));
        assert_eq!(numeros("2.30.2"), numeros("v2.30.2"));
        assert_eq!(numeros("2.31.0-beta"), None);
    }

    #[test]
    fn dossier_de_code_reconnu() {
        let code = std::env::temp_dir().join(format!("fari_maj_{}", std::process::id()));
        std::fs::create_dir_all(code.join("target/release")).unwrap();
        std::fs::write(code.join("Cargo.toml"), "").unwrap();
        assert_eq!(dossier_de_code(&code.join("target/release/fari")), Some(code.clone()));
        assert_eq!(dossier_de_code(&code.join("bin/fari")), None);
        let _ = std::fs::remove_dir_all(&code);
    }

    #[test]
    fn archive_lue() {
        // Une archive tar.gz faite à la main : un fichier « LISEZMOI », puis « fari ».
        let mut tar = Vec::new();
        for (nom, contenu) in [("LISEZMOI", &b"bonjour"[..]), ("./fari", &b"#!/bin/sh\n"[..])] {
            let mut h = [0u8; 512];
            h[..nom.len()].copy_from_slice(nom.as_bytes());
            let taille = format!("{:011o}\0", contenu.len());
            h[124..136].copy_from_slice(taille.as_bytes());
            h[156] = b'0';
            tar.extend_from_slice(&h);
            tar.extend_from_slice(contenu);
            tar.resize(tar.len().div_ceil(512) * 512, 0);
        }
        tar.extend_from_slice(&[0u8; 1024]);
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        std::io::Write::write_all(&mut gz, &tar).unwrap();
        let archive = gz.finish().unwrap();
        assert_eq!(extraire(&archive, "fari").unwrap(), b"#!/bin/sh\n");
        assert!(extraire(&archive, "autre").is_err());
        assert!(extraire(b"pas une archive", "fari").is_err());
    }
}
