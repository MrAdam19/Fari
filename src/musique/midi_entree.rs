//! Claviers MIDI (USB…) en entrée : Fari lit lui-même les octets MIDI sur
//! `/dev/snd/midiC<carte>D<n>` (ALSA « rawmidi », sans libasound).
//!
//! `FARI_MIDI_ENTREE` choisit l'appareil : un chemin (`/dev/snd/midiC1D0`),
//! `aucun`, ou `fichier:chemin` (des octets MIDI enregistrés, rejoués une
//! fois, pour essayer sans clavier).

use std::fs::{File, OpenOptions};
use std::io::Read;
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::sync::Arc;
use std::time::Instant;

use super::api::{opt, opt_nombre, options, verifier_options};
use super::direct::Direct;
use super::hauteur::Hauteur;
use super::valeur::*;
use super::{Api, Quand};
use crate::error::FariResult;
use crate::interpreter::Interpreter;
use crate::value::Value;

pub(crate) const TABLE: &[(&[&str], Api, Quand)] = &[
    (&["midi_entrees", "claviers_midi"], midi_entrees, Quand::Toujours),
    (&["midi_ecouter", "ecouter_midi"], midi_ecouter, Quand::Toujours),
    (&["clavier_midi", "jouer_clavier_midi"], clavier_midi, Quand::Toujours),
];

// ─── Messages ────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EvMidi {
    /// Canal 0–15, note 0–127, force 1–127.
    Note { canal: u8, note: u8, force: u8 },
    Relache { canal: u8, note: u8, force: u8 },
    /// Pression d'une touche (aftertouch polyphonique).
    PressionNote { canal: u8, note: u8, valeur: u8 },
    Controle { canal: u8, numero: u8, valeur: u8 },
    Programme { canal: u8, numero: u8 },
    /// Pression du canal (aftertouch).
    Pression { canal: u8, valeur: u8 },
    /// Molette de hauteur : −8192 … 8191.
    Hauteur { canal: u8, valeur: i32 },
}

/// Découpe un flot d'octets MIDI en messages (statut courant, messages
/// temps réel intercalés, SysEx sautés).
#[derive(Default)]
pub struct Decoupeur {
    statut: Option<u8>,
    donnees: Vec<u8>,
    sysex: bool,
}

impl Decoupeur {
    pub fn pousser(&mut self, o: u8) -> Option<EvMidi> {
        if o >= 0xF8 {
            // Temps réel (horloge, détection active…) : sans effet sur le reste.
            return None;
        }
        if o == 0xF0 {
            self.sysex = true;
            self.statut = None;
            return None;
        }
        if o == 0xF7 {
            self.sysex = false;
            return None;
        }
        if o >= 0x80 {
            self.sysex = false;
            self.donnees.clear();
            // Messages communs du système : annulent le statut courant.
            self.statut = if o >= 0xF0 { None } else { Some(o) };
            return None;
        }
        if self.sysex {
            return None;
        }
        let statut = self.statut?;
        self.donnees.push(o);
        let besoin = match statut & 0xF0 {
            0xC0 | 0xD0 => 1,
            _ => 2,
        };
        if self.donnees.len() < besoin {
            return None;
        }
        let d = std::mem::take(&mut self.donnees);
        let canal = statut & 0x0F;
        Some(match statut & 0xF0 {
            0x80 => EvMidi::Relache { canal, note: d[0], force: d[1] },
            0x90 if d[1] == 0 => EvMidi::Relache { canal, note: d[0], force: 64 },
            0x90 => EvMidi::Note { canal, note: d[0], force: d[1] },
            0xA0 => EvMidi::PressionNote { canal, note: d[0], valeur: d[1] },
            0xB0 => EvMidi::Controle { canal, numero: d[0], valeur: d[1] },
            0xC0 => EvMidi::Programme { canal, numero: d[0] },
            0xD0 => EvMidi::Pression { canal, valeur: d[0] },
            _ => EvMidi::Hauteur { canal, valeur: (d[0] as i32 | (d[1] as i32) << 7) - 8192 },
        })
    }
}

// ─── Appareils ───────────────────────────────────────────────────────────

/// Entrées MIDI : (chemin, nom).
pub fn entrees() -> Vec<(String, String)> {
    let mut v = Vec::new();
    if let Ok(dossier) = std::fs::read_dir("/dev/snd") {
        for e in dossier.flatten() {
            let nom = e.file_name().to_string_lossy().into_owned();
            let Some(reste) = nom.strip_prefix("midiC") else { continue };
            let Some((c, d)) = reste.split_once('D') else { continue };
            let (Ok(c), Ok(d)) = (c.parse::<u32>(), d.parse::<u32>()) else { continue };
            v.push((c, d, e.path().to_string_lossy().into_owned()));
        }
    }
    v.sort();
    v.into_iter()
        .map(|(c, d, chemin)| {
            // « /proc/asound/card1/midi0 » commence par le nom de l'appareil.
            let nom = std::fs::read_to_string(format!("/proc/asound/card{c}/midi{d}"))
                .ok()
                .and_then(|t| t.lines().next().map(|l| l.trim().to_string()))
                .filter(|n| !n.is_empty())
                .or_else(|| std::fs::read_to_string(format!("/proc/asound/card{c}/id")).ok().map(|t| t.trim().to_string()))
                .unwrap_or_else(|| format!("hw:{c},{d}"));
            (chemin, nom)
        })
        .collect()
}

enum SourceMidi {
    Appareil(File),
    Fichier { octets: Vec<u8>, pos: usize },
}

/// Un clavier MIDI ouvert.
pub struct EntreeMidi {
    source: SourceMidi,
    decoupeur: Decoupeur,
    pub nom: String,
}

impl EntreeMidi {
    /// `choix` : un chemin ou un morceau du nom ; sinon `FARI_MIDI_ENTREE`,
    /// sinon le premier clavier branché.
    pub fn ouvrir(choix: Option<&str>) -> Result<EntreeMidi, String> {
        let env = std::env::var("FARI_MIDI_ENTREE").ok();
        let choix = choix.map(str::to_string).or(env).unwrap_or_default();
        let choix = choix.trim();
        if let Some(chemin) = choix.strip_prefix("fichier:") {
            let octets = std::fs::read(chemin).map_err(|e| format!("{chemin} : {e}"))?;
            return Ok(EntreeMidi { source: SourceMidi::Fichier { octets, pos: 0 }, decoupeur: Decoupeur::default(), nom: format!("fichier {chemin}") });
        }
        if matches!(choix, "aucun" | "non") {
            return Err("entrée MIDI désactivée (FARI_MIDI_ENTREE)".into());
        }
        let liste = entrees();
        let (chemin, nom) = if choix.is_empty() {
            liste.first().cloned().ok_or("aucun clavier MIDI branché (/dev/snd/midi…)")?
        } else if choix.starts_with('/') {
            let nom = liste.iter().find(|(c, _)| c == choix).map(|(_, n)| n.clone()).unwrap_or_else(|| choix.to_string());
            (choix.to_string(), nom)
        } else {
            let bas = choix.to_lowercase();
            liste.iter().find(|(_, n)| n.to_lowercase().contains(&bas)).cloned().ok_or_else(|| format!("pas de clavier MIDI « {choix} »"))?
        };
        let f = OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK).open(&chemin).map_err(|e| match e.raw_os_error() {
            Some(libc::EBUSY) => format!("{nom} : occupé par un autre programme"),
            Some(libc::EACCES) | Some(libc::EPERM) => format!("{nom} : accès refusé (groupe audio ?)"),
            _ => format!("{nom} : {e}"),
        })?;
        Ok(EntreeMidi { source: SourceMidi::Appareil(f), decoupeur: Decoupeur::default(), nom })
    }

    /// Les messages arrivés, en attendant au plus `attente_ms`.
    pub fn lire(&mut self, attente_ms: i32) -> Result<Vec<EvMidi>, String> {
        let mut v = Vec::new();
        match &mut self.source {
            SourceMidi::Fichier { octets, pos } => {
                if *pos >= octets.len() {
                    std::thread::sleep(std::time::Duration::from_millis(attente_ms.max(0) as u64));
                }
                for &o in &octets[*pos..] {
                    if let Some(e) = self.decoupeur.pousser(o) {
                        v.push(e);
                    }
                }
                *pos = octets.len();
            }
            SourceMidi::Appareil(f) => {
                let mut pfd = libc::pollfd { fd: f.as_raw_fd(), events: libc::POLLIN, revents: 0 };
                // SAFETY: un seul pollfd valide.
                let r = unsafe { libc::poll(&mut pfd, 1, attente_ms) };
                if r < 0 {
                    let e = std::io::Error::last_os_error();
                    if e.raw_os_error() != Some(libc::EINTR) {
                        return Err(format!("{} : {e}", self.nom));
                    }
                    return Ok(v);
                }
                if pfd.revents & (libc::POLLERR | libc::POLLHUP) != 0 {
                    return Err(format!("{} : clavier débranché", self.nom));
                }
                let mut tampon = [0u8; 256];
                loop {
                    match f.read(&mut tampon) {
                        Ok(0) => break,
                        Ok(n) => {
                            for &o in &tampon[..n] {
                                if let Some(e) = self.decoupeur.pousser(o) {
                                    v.push(e);
                                }
                            }
                        }
                        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock || e.kind() == std::io::ErrorKind::Interrupted => break,
                        Err(e) if e.raw_os_error() == Some(libc::ENODEV) => return Err(format!("{} : clavier débranché", self.nom)),
                        Err(e) => return Err(format!("{} : {e}", self.nom)),
                    }
                }
            }
        }
        Ok(v)
    }
}

/// Joue un message sur un instrument en direct (notes, pédale, « tout
/// relâcher »). `canal` : seulement ce canal (0–15), sinon tous.
pub fn appliquer(d: &Direct, e: &EvMidi, canal: Option<u8>) {
    let du_canal = |c: u8| canal.is_none_or(|k| k == c);
    match *e {
        EvMidi::Note { canal: c, note, force } if du_canal(c) => d.appuyer(Hauteur::depuis_midi_usuel(note as i32), force as f32 / 127.0),
        EvMidi::Relache { canal: c, note, .. } if du_canal(c) => d.relacher(Hauteur::depuis_midi_usuel(note as i32)),
        EvMidi::Controle { canal: c, numero: 64, valeur } if du_canal(c) => d.pedale(valeur >= 64),
        // « All sound off », « all notes off ».
        EvMidi::Controle { canal: c, numero: 120 | 123, .. } if du_canal(c) => d.tout_relacher(),
        _ => {}
    }
}

// ─── Fonctions Fari ──────────────────────────────────────────────────────

fn midi_entrees(_: &mut Interpreter, _: &[Value]) -> FariResult<Value> {
    Ok(liste(entrees().into_iter().map(|(chemin, nom)| dict(vec![("chemin", Value::Str(chemin)), ("nom", Value::Str(nom))])).collect()))
}

fn ev_v(e: &EvMidi, temps: f64) -> Value {
    let t = ("temps", Value::Float((temps * 1000.0).round() / 1000.0));
    let c = |canal: u8| ("canal", Value::Int(canal as i64 + 1));
    let note = |n: u8| ("note", note_v(Hauteur::depuis_midi_usuel(n as i32)));
    let force = |f: u8| ("force", Value::Float((f as f64 / 127.0 * 1000.0).round() / 1000.0));
    let ty = |s: &str| ("type", Value::Str(s.into()));
    match *e {
        EvMidi::Note { canal, note: n, force: f } => dict(vec![ty("note"), note(n), ("midi", Value::Int(n as i64)), force(f), c(canal), t]),
        EvMidi::Relache { canal, note: n, force: f } => dict(vec![ty("relache"), note(n), ("midi", Value::Int(n as i64)), force(f), c(canal), t]),
        EvMidi::PressionNote { canal, note: n, valeur } => dict(vec![ty("pression_note"), note(n), ("midi", Value::Int(n as i64)), ("valeur", Value::Int(valeur as i64)), c(canal), t]),
        EvMidi::Controle { canal, numero, valeur } => dict(vec![ty("controle"), ("numero", Value::Int(numero as i64)), ("valeur", Value::Int(valeur as i64)), c(canal), t]),
        EvMidi::Programme { canal, numero } => dict(vec![ty("programme"), ("numero", Value::Int(numero as i64)), c(canal), t]),
        EvMidi::Pression { canal, valeur } => dict(vec![ty("pression"), ("valeur", Value::Int(valeur as i64)), c(canal), t]),
        EvMidi::Hauteur { canal, valeur } => dict(vec![ty("hauteur"), ("valeur", Value::Int(valeur as i64)), c(canal), t]),
    }
}

const APPAREIL: &[&str] = &["appareil", "clavier", "entree"];

fn appareil_opt(o: &indexmap::IndexMap<String, Value>) -> Option<String> {
    opt(o, APPAREIL).map(|v| v.to_display())
}

/// `midi_ecouter(fonction, {appareil, duree})` : appelle `fonction(message)`
/// à chaque message ; s'arrête si elle rend `faux`, après `duree` secondes
/// ou sur Ctrl+C. Rend le nombre de messages.
fn midi_ecouter(interp: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let f = match a.first() {
        Some(f @ (Value::Func(_) | Value::Instance(_))) => f.clone(),
        _ => return Err(err("midi_ecouter : fonction attendue, appelée à chaque message MIDI")),
    };
    let o = options(a, 1);
    verifier_options(&o, "midi_ecouter", &[&[APPAREIL, &["duree"]]])?;
    let duree = opt(&o, &["duree"]).and_then(Value::to_number).filter(|d| *d > 0.0);
    let mut entree = EntreeMidi::ouvrir(appareil_opt(&o).as_deref()).map_err(|e| err(format!("midi_ecouter : {e}")))?;
    let depart = Instant::now();
    let mut n = 0i64;
    loop {
        if crate::interruption::demandee() || duree.is_some_and(|d| depart.elapsed().as_secs_f64() >= d) {
            break;
        }
        let evs = entree.lire(20).map_err(|e| err(format!("midi_ecouter : {e}")))?;
        for e in evs {
            n += 1;
            let r = interp.call_value(f.clone(), vec![ev_v(&e, depart.elapsed().as_secs_f64())], 0)?;
            if matches!(r, Value::Bool(false)) {
                return Ok(Value::Int(n));
            }
        }
    }
    Ok(Value::Int(n))
}

/// `clavier_midi(instrument, {appareil, duree, canal, volume, tempo})` :
/// le clavier MIDI joue un instrument de Fari jusqu'à Ctrl+C (ou `duree`) ;
/// rend ce qui a été joué (morceau) ou `nul`.
fn clavier_midi(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let o = options(a, a.iter().position(|v| matches!(v, Value::Dict(_))).unwrap_or(a.len()));
    verifier_options(&o, "clavier_midi", &[&[&["instrument"], APPAREIL, &["duree"], &["canal"], &["volume"], &["tempo"]]])?;
    let instrument = match a.first() {
        Some(Value::Dict(_)) | None => match opt(&o, &["instrument"]) {
            Some(i) => instrument_arg(i, "clavier_midi")?,
            None => super::synthe::instrument::defaut(),
        },
        Some(x) => instrument_arg(x, "clavier_midi")?,
    };
    let duree = opt(&o, &["duree"]).and_then(Value::to_number).filter(|d| *d > 0.0);
    let canal = opt(&o, &["canal"]).and_then(Value::to_int).filter(|c| (1..=16).contains(c)).map(|c| (c - 1) as u8);
    let volume = opt_nombre(&o, &["volume"], 1.0).clamp(0.0, 4.0);
    let tempo = opt_nombre(&o, &["tempo"], 120.0).clamp(1.0, 2000.0);
    let mut entree = EntreeMidi::ouvrir(appareil_opt(&o).as_deref()).map_err(|e| err(format!("clavier_midi : {e}")))?;
    let d: Arc<Direct> = Direct::new(instrument.clone(), volume);
    eprintln!("Fari : {} joue {} — Ctrl+C pour finir.", entree.nom, instrument.nom);
    let depart = Instant::now();
    let mut joue = false;
    let resultat = loop {
        if crate::interruption::demandee() || duree.is_some_and(|x| depart.elapsed().as_secs_f64() >= x) {
            break Ok(());
        }
        match entree.lire(10) {
            Ok(evs) => {
                for e in &evs {
                    joue |= matches!(e, EvMidi::Note { .. });
                    appliquer(&d, e, canal);
                }
            }
            Err(e) => break Err(e),
        }
    };
    d.tout_relacher();
    let m = d.enregistrement(tempo);
    d.fermer();
    resultat.map_err(|e| err(format!("clavier_midi : {e}")))?;
    Ok(if joue { morceau_v(m) } else { Value::Null })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decoupage_des_messages() {
        let mut d = Decoupeur::default();
        let octets = [
            0x90, 60, 100, // note
            64, 90, // statut courant : une autre note
            0xF8, // horloge intercalée
            0x80, 60, 0, // relâche
            0x90, 64, 0, // note à force 0 = relâche
            0xF0, 0x7E, 0x01, 0xF7, // SysEx sauté
            0xB3, 64, 127, // pédale, canal 4
            0xC0, 5, // programme
            0xE0, 0x00, 0x40, // molette au centre
            0xE0, 0x7F, 0x7F, // molette en haut
            0xD1, 33,
        ];
        let v: Vec<EvMidi> = octets.iter().filter_map(|o| d.pousser(*o)).collect();
        assert_eq!(
            v,
            vec![
                EvMidi::Note { canal: 0, note: 60, force: 100 },
                EvMidi::Note { canal: 0, note: 64, force: 90 },
                EvMidi::Relache { canal: 0, note: 60, force: 0 },
                EvMidi::Relache { canal: 0, note: 64, force: 64 },
                EvMidi::Controle { canal: 3, numero: 64, valeur: 127 },
                EvMidi::Programme { canal: 0, numero: 5 },
                EvMidi::Hauteur { canal: 0, valeur: 0 },
                EvMidi::Hauteur { canal: 0, valeur: 8191 },
                EvMidi::Pression { canal: 1, valeur: 33 },
            ]
        );
        // Octets de données sans statut : ignorés.
        let mut d = Decoupeur::default();
        assert_eq!(d.pousser(60), None);
        assert_eq!(d.pousser(100), None);
    }

    #[test]
    fn entree_depuis_un_fichier() {
        let chemin = std::env::temp_dir().join(format!("fari_midi_{}.bin", std::process::id()));
        std::fs::write(&chemin, [0x91u8, 69, 127, 0x81, 69, 0]).unwrap();
        let mut e = EntreeMidi::ouvrir(Some(&format!("fichier:{}", chemin.display()))).unwrap();
        let v = e.lire(0).unwrap();
        assert_eq!(v.len(), 2);
        assert!(matches!(v[0], EvMidi::Note { canal: 1, note: 69, force: 127 }));
        assert!(e.lire(0).unwrap().is_empty());
        std::fs::remove_file(chemin).ok();
    }
}
