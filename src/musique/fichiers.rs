//! Fichiers de musique : enregistrer et charger selon l'extension.

use indexmap::IndexMap;

use super::api::{opt_bool, opt_nombre, option_connue, verifier_options, Noms};
use super::morceau::Morceau;
use super::synthe;
use super::valeur::err;
use crate::error::FariResult;
use crate::value::Value;

pub const FORMATS_ECRITURE: &[&str] = &["mid", "wav", "flac", "ogg", "abc", "ly", "musicxml", "mxl", "svg", "png", "txt"];
pub const FORMATS_LECTURE: &[&str] = &["mid", "abc", "ly", "musicxml", "mxl", "txt", "wav/flac/ogg/mp3 (transcription d'une mélodie)"];

fn extension(chemin: &str) -> String {
    std::path::Path::new(chemin).extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase()
}

fn ecrire_fichier(chemin: &str, octets: &[u8]) -> Result<(), String> {
    if let Some(dossier) = std::path::Path::new(chemin).parent() {
        if !dossier.as_os_str().is_empty() && !dossier.exists() {
            return Err(format!("le dossier « {} » n'existe pas", dossier.display()));
        }
    }
    std::fs::write(chemin, octets).map_err(|e| format!("impossible d'écrire « {chemin} » ({e})"))
}

const AUDIO: Noms = &[&["volume"], &["normaliser"]];

/// Options qui servent à un format d'écriture ; `None` : format inconnu.
fn options_ecriture(ext: &str) -> Option<&'static [Noms]> {
    const BITS: Noms = &[&["bits"]];
    const QUALITE: Noms = &[&["qualite"]];
    Some(match ext {
        "wav" | "wave" => &[BITS, AUDIO],
        "flac" => &[AUDIO],
        "ogg" | "oga" => &[QUALITE, AUDIO],
        "svg" | "png" => &[super::partition::OPTIONS],
        "mid" | "midi" | "smf" | "abc" | "ly" | "lilypond" | "musicxml" | "xml" | "mxl" | "txt" | "notes" | "fari" | "musique" => &[],
        _ => return None,
    })
}

/// Options qui servent à un format de lecture ; `None` : format inconnu.
fn options_lecture(ext: &str) -> Option<&'static [Noms]> {
    const TEMPO: Noms = &[&["tempo"]];
    Some(match ext {
        "wav" | "flac" | "ogg" | "oga" | "mp3" => &[TEMPO],
        "mid" | "midi" | "smf" | "rmi" | "kar" | "abc" | "ly" | "lilypond" | "musicxml" | "xml" | "mxl" | "txt" | "notes" | "fari" | "musique" => &[],
        _ => return None,
    })
}

/// Refuse une option qui n'existe pas, ou qui ne sert pas à ce format : le
/// volume d'un `.mid`, par exemple, serait ignoré.
fn verifier(chemin: &str, o: &IndexMap<String, Value>, quoi: &str, de: fn(&str) -> Option<&'static [Noms]>, formats: &[&str]) -> FariResult<()> {
    let ext = extension(chemin);
    let Some(admises) = de(&ext) else { return Ok(()) };
    if let Some(k) = o.keys().find(|k| !option_connue(k, admises)) {
        let ailleurs: Vec<String> = formats.iter().filter(|f| de(f).is_some_and(|a| option_connue(k, a))).map(|f| format!(".{f}")).collect();
        if !ailleurs.is_empty() {
            return Err(err(format!("{quoi} : l'option « {k} » ne sert pas pour un fichier .{ext} (seulement {})", ailleurs.join(", "))));
        }
    }
    verifier_options(o, quoi, admises)
}

pub fn verifier_ecriture(chemin: &str, o: &IndexMap<String, Value>) -> FariResult<()> {
    verifier(chemin, o, "enregistrer", options_ecriture, FORMATS_ECRITURE)
}

pub fn verifier_lecture(chemin: &str, o: &IndexMap<String, Value>) -> FariResult<()> {
    verifier(chemin, o, "charger_morceau", options_lecture, &["wav", "flac", "ogg", "mp3"])
}

pub fn enregistrer(m: &Morceau, chemin: &str, o: &IndexMap<String, Value>) -> Result<(), String> {
    let rendu = || synthe::rendre_volume(m, opt_bool(o, &["normaliser"], true), opt_nombre(o, &["volume"], 1.0));
    match extension(chemin).as_str() {
        "mid" | "midi" | "smf" => ecrire_fichier(chemin, &super::midi::ecrire(m)),
        "wav" | "wave" => super::audio::ecrire_wav(chemin, &rendu(), opt_nombre(o, &["bits"], 16.0) as u16),
        "flac" => ecrire_fichier(chemin, &super::audio::encoder_flac(&rendu())?),
        "ogg" | "oga" => ecrire_fichier(chemin, &super::audio::encoder_ogg(&rendu(), opt_nombre(o, &["qualite"], 0.6) as f32)?),
        "abc" => ecrire_fichier(chemin, super::formats::abc::ecrire(m).as_bytes()),
        "ly" | "lilypond" => ecrire_fichier(chemin, super::formats::lilypond::ecrire(m).as_bytes()),
        "musicxml" | "xml" => ecrire_fichier(chemin, super::formats::musicxml::ecrire(m).as_bytes()),
        "mxl" => ecrire_fichier(chemin, &super::formats::musicxml::ecrire_mxl(m)?),
        "svg" => ecrire_fichier(chemin, super::partition::svg(m, &super::partition::Options::depuis(o)).as_bytes()),
        "png" => super::partition::png(m, &super::partition::Options::depuis(o), chemin),
        "txt" | "notes" | "fari" | "musique" => ecrire_fichier(chemin, super::notation::ecrire(m).as_bytes()),
        "" => Err("ajoutez une extension (.mid, .wav, .flac, .ogg, .abc, .ly, .musicxml, .mxl, .svg, .png, .txt)".into()),
        e => Err(format!("format « .{e} » inconnu — {}", FORMATS_ECRITURE.join(", "))),
    }
}

pub fn charger(chemin: &str, o: &IndexMap<String, Value>) -> Result<Morceau, String> {
    let reel = crate::paquet::chemin(chemin);
    let lire = || std::fs::read(reel.as_ref()).map_err(|e| format!("impossible de lire « {chemin} » ({e})"));
    let lire_texte = || std::fs::read_to_string(reel.as_ref()).map_err(|e| format!("impossible de lire « {chemin} » ({e})"));
    let mut m = match extension(chemin).as_str() {
        "mid" | "midi" | "smf" | "rmi" | "kar" => super::midi::lire(&lire()?)?,
        "abc" => super::formats::abc::lire(&lire_texte()?)?,
        "ly" | "lilypond" => super::formats::lilypond::lire(&lire_texte()?)?,
        "musicxml" | "xml" => super::formats::musicxml::lire(&lire_texte()?)?,
        "mxl" => super::formats::musicxml::lire_mxl(&lire()?)?,
        "txt" | "notes" | "fari" | "musique" => {
            let t = lire_texte()?;
            let p = super::notation::lire(&t, &Default::default())?;
            let instr = match &p.instrument {
                Some(n) => synthe::instrument::par_nom(n).ok_or_else(|| format!("instrument « {n} » inconnu"))?,
                None => synthe::instrument::defaut(),
            };
            let mut m = Morceau::default();
            let mut piste = super::morceau::Piste::new(&instr.nom.clone(), instr);
            piste.evenements = p.evenements.clone();
            piste.accords = p.accords.clone();
            m.pistes.push(piste);
            p.regler_morceau(&mut m);
            m
        }
        "wav" | "flac" | "ogg" | "mp3" | "oga" => {
            let e = crate::jeu::son::charger_fichier(chemin)?;
            let tempo = super::api::opt(o, &["tempo"]).and_then(Value::to_number);
            super::analyse::transcrire(&super::analyse::mono(&e), synthe::TAUX as f64, tempo)
        }
        "" => return Err("extension absente (.mid, .abc, .ly, .musicxml, .mxl, .txt)".into()),
        e => return Err(format!("format « .{e} » inconnu — {}", FORMATS_LECTURE.join(", "))),
    };
    if m.titre.is_none() {
        m.titre = std::path::Path::new(chemin).file_stem().and_then(|s| s.to_str()).map(|s| s.replace('_', " "));
    }
    Ok(m)
}
