//! Micro : enregistrer, mesurer le niveau, reconnaître une note ou un
//! tempo, suivre le jeu en direct, accordeur en fenêtre.
//!
//! La capture parle elle-même à PulseAudio / PipeWire (protocole natif),
//! sinon directement au pilote ALSA. `FARI_MICRO` choisit la source :
//! `pulse`, `alsa`, `aucun`, ou `fichier:chemin.wav` (un enregistrement
//! rejoué au rythme réel, pour essayer sans micro).

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use egui::{Color32, Pos2, Rect, Vec2};

use super::analyse;
use super::api::{opt, opt_bool, opt_nombre, options, verifier_options, Noms};
use super::hauteur::Hauteur;
use super::synthe::TAUX;
use super::valeur::*;
use super::{Api, Quand};
use crate::error::FariResult;
use crate::interpreter::Interpreter;
use crate::jeu::dessin::{Cmd, Style};
use crate::value::{Value, Verrou};

pub(crate) const TABLE: &[(&[&str], Api, Quand)] = &[
    (&["micro_info", "micro_disponible"], micro_info, Quand::Toujours),
    (&["micro_enregistrer", "enregistrer_micro"], micro_enregistrer, Quand::Toujours),
    (&["micro_niveau"], micro_niveau, Quand::Toujours),
    (&["micro_note"], micro_note, Quand::Toujours),
    (&["micro_frequence"], micro_frequence, Quand::Toujours),
    (&["micro_tempo"], micro_tempo, Quand::Toujours),
    (&["micro_transcrire"], micro_transcrire, Quand::Toujours),
    (&["micro_suivre", "ecouter_micro"], micro_suivre, Quand::Toujours),
    (&["accordeur", "accorder"], accordeur_f, Quand::Toujours),
];

// ─── Source ──────────────────────────────────────────────────────────────

enum Source {
    Pulse(crate::jeu::son_pulse::PulseCapture),
    Alsa(crate::jeu::son_alsa::AlsaCapture),
    /// Enregistrement rejoué au rythme réel, puis silence.
    Fichier { x: Vec<f32>, pos: usize, depart: Instant },
}

/// Un micro ouvert : échantillons mono à 48 kHz.
pub struct Micro {
    source: Source,
    pub nom: String,
}

/// 20 ms.
const BLOC_FICHIER: usize = TAUX as usize / 50;

impl Micro {
    pub fn ouvrir() -> Result<Micro, String> {
        let choix = std::env::var("FARI_MICRO").unwrap_or_default();
        let choix = choix.trim();
        if let Some(chemin) = choix.strip_prefix("fichier:") {
            let st = crate::jeu::son::charger_fichier(chemin)?;
            return Ok(Micro { source: Source::Fichier { x: analyse::mono(&st), pos: 0, depart: Instant::now() }, nom: format!("fichier {chemin}") });
        }
        if matches!(choix, "aucun" | "non" | "silencieux") {
            return Err("micro désactivé (FARI_MICRO)".into());
        }
        let mut erreurs = Vec::new();
        if choix != "alsa" {
            match crate::jeu::son_pulse::PulseCapture::ouvrir() {
                Ok(p) => return Ok(Micro { source: Source::Pulse(p), nom: "PulseAudio".into() }),
                Err(e) => erreurs.push(format!("PulseAudio : {e}")),
            }
        }
        if choix != "pulse" {
            match crate::jeu::son_alsa::AlsaCapture::ouvrir() {
                Ok(a) => {
                    let nom = a.nom.clone();
                    return Ok(Micro { source: Source::Alsa(a), nom });
                }
                Err(e) => erreurs.push(format!("ALSA : {e}")),
            }
        }
        Err(format!("pas de micro ({})", erreurs.join(" ; ")))
    }

    /// Ajoute à `sortie` le prochain paquet d'échantillons.
    pub fn lire(&mut self, sortie: &mut Vec<f32>) -> Result<(), String> {
        match &mut self.source {
            Source::Pulse(p) => p.lire(sortie),
            Source::Alsa(a) => a.lire(sortie),
            Source::Fichier { x, pos, depart } => {
                let echeance = *depart + Duration::from_secs_f64((*pos + BLOC_FICHIER) as f64 / TAUX as f64);
                let maintenant = Instant::now();
                if echeance > maintenant {
                    std::thread::sleep(echeance - maintenant);
                }
                let fin = (*pos + BLOC_FICHIER).min(x.len());
                let pris = fin.saturating_sub(*pos);
                if pris > 0 {
                    sortie.extend_from_slice(&x[*pos..fin]);
                }
                sortie.extend(std::iter::repeat_n(0.0, BLOC_FICHIER - pris));
                *pos += BLOC_FICHIER;
                Ok(())
            }
        }
    }
}

/// Comment arrêter un enregistrement avant sa durée.
#[derive(Clone, Copy)]
pub struct Arret {
    /// Ne commence qu'au premier son (les silences d'avant sont jetés).
    pub attendre: bool,
    /// S'arrête après tant de secondes de silence (une fois le son venu).
    pub silence: Option<f64>,
    /// Seuil du silence, en décibels (efficace).
    pub seuil_db: f64,
}

impl Default for Arret {
    fn default() -> Self {
        Arret { attendre: false, silence: None, seuil_db: -45.0 }
    }
}

/// Enregistre au plus `secondes` (Ctrl+C arrête et garde ce qui est pris).
pub fn enregistrer(micro: &mut Micro, secondes: f64, arret: Arret) -> Result<Vec<f32>, String> {
    let max = (secondes.max(0.0) * TAUX as f64) as usize;
    let seuil = 10f64.powf(arret.seuil_db / 20.0);
    let bloc = TAUX as usize / 50;
    let mut x: Vec<f32> = Vec::with_capacity(max.min(TAUX as usize * 600));
    let mut paquet = Vec::new();
    let mut entendu = !arret.attendre;
    // Échantillons silencieux à la fin de `x`.
    let mut silence_fin = 0usize;
    let mut analyse_jusqua = 0usize;
    // Pour `attendre` : 100 ms gardées avant le premier son.
    let pre = TAUX as usize / 10;
    let mut a_entendu_un_son = false;
    while x.len() < max {
        if crate::interruption::demandee() {
            break;
        }
        paquet.clear();
        micro.lire(&mut paquet)?;
        x.extend_from_slice(&paquet);
        while analyse_jusqua + bloc <= x.len() {
            let fort = analyse::niveau(&x[analyse_jusqua..analyse_jusqua + bloc]).0 > seuil;
            analyse_jusqua += bloc;
            if fort {
                a_entendu_un_son = true;
                silence_fin = 0;
                if !entendu {
                    entendu = true;
                    let debut = analyse_jusqua.saturating_sub(bloc + pre);
                    x.drain(..debut);
                    analyse_jusqua -= debut;
                }
            } else {
                silence_fin += bloc;
            }
        }
        if !entendu {
            // On ne garde que le pré-roulement.
            let trop = x.len().saturating_sub(pre + bloc);
            let trop = trop - trop % bloc;
            if trop > 0 {
                x.drain(..trop);
                analyse_jusqua -= trop;
            }
            continue;
        }
        if let Some(s) = arret.silence {
            if a_entendu_un_son && silence_fin as f64 >= s * TAUX as f64 {
                // Garder 200 ms de queue.
                let garder = x.len() - silence_fin + (TAUX as usize / 5).min(silence_fin);
                x.truncate(garder);
                return Ok(x);
            }
        }
    }
    x.truncate(max);
    Ok(x)
}

// ─── Écoute en tâche de fond ─────────────────────────────────────────────

struct Partage {
    tampon: VecDeque<f32>,
    recu: u64,
    erreur: Option<String>,
}

/// Le micro lu en continu par un fil : on prend les derniers échantillons
/// quand on veut, sans retard qui s'accumule.
pub struct Ecoute {
    partage: Arc<Mutex<Partage>>,
    arret: Arc<AtomicBool>,
    fil: Option<std::thread::JoinHandle<()>>,
    pub nom: String,
    /// Enregistrement rejoué (`FARI_MICRO=fichier:…`) : le temps qui compte
    /// est celui du fichier, pas celui de l'horloge.
    pub rejoue: bool,
}

/// Six secondes gardées.
const GARDE: usize = TAUX as usize * 6;

impl Ecoute {
    pub fn demarrer() -> Result<Ecoute, String> {
        let mut micro = Micro::ouvrir()?;
        let nom = micro.nom.clone();
        let rejoue = matches!(micro.source, Source::Fichier { .. });
        let partage = Arc::new(Mutex::new(Partage { tampon: VecDeque::with_capacity(GARDE), recu: 0, erreur: None }));
        let arret = Arc::new(AtomicBool::new(false));
        let (p, a) = (partage.clone(), arret.clone());
        let fil = std::thread::Builder::new()
            .name("fari-micro".into())
            .spawn(move || {
                let mut paquet = Vec::new();
                while !a.load(Ordering::Relaxed) {
                    paquet.clear();
                    match micro.lire(&mut paquet) {
                        Ok(()) => {
                            let mut s = p.verrou();
                            s.tampon.extend(paquet.iter().copied());
                            s.recu += paquet.len() as u64;
                            let trop = s.tampon.len().saturating_sub(GARDE);
                            s.tampon.drain(..trop);
                        }
                        Err(e) => {
                            p.verrou().erreur = Some(e);
                            break;
                        }
                    }
                }
            })
            .map_err(|e| format!("micro : {e}"))?;
        Ok(Ecoute { partage, arret, fil: Some(fil), nom, rejoue })
    }

    /// Les `n` échantillons qui finissent au `fin`-ième reçu depuis le début
    /// (moins au début), une fois celui-ci arrivé ; `None` si la capture
    /// s'arrête sur une erreur ou si l'interruption est demandée.
    pub fn jusqua(&self, fin: u64, n: usize) -> Option<Vec<f32>> {
        loop {
            {
                let s = self.partage.verrou();
                if s.erreur.is_some() {
                    return None;
                }
                if s.recu >= fin {
                    // Rang (depuis le début) du plus ancien échantillon gardé.
                    let premier = s.recu - s.tampon.len() as u64;
                    let a = fin.saturating_sub(n as u64).saturating_sub(premier) as usize;
                    let b = fin.saturating_sub(premier) as usize;
                    return Some(if a < b { s.tampon.range(a..b).copied().collect() } else { Vec::new() });
                }
            }
            if crate::interruption::demandee() {
                return None;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// Les `n` derniers échantillons (moins au début) et le total reçu.
    pub fn derniers(&self, n: usize) -> (Vec<f32>, u64) {
        let s = self.partage.verrou();
        let debut = s.tampon.len().saturating_sub(n);
        (s.tampon.range(debut..).copied().collect(), s.recu)
    }

    pub fn erreur(&self) -> Option<String> {
        self.partage.verrou().erreur.clone()
    }
}

impl Drop for Ecoute {
    fn drop(&mut self) {
        self.arret.store(true, Ordering::Relaxed);
        if let Some(f) = self.fil.take() {
            f.join().ok();
        }
    }
}

// ─── Mesures ─────────────────────────────────────────────────────────────

/// Fenêtre d'analyse de la hauteur : 85 ms (jusqu'à ~30 Hz).
pub const FENETRE: usize = 4096;

#[derive(Clone, Copy, Debug, Default)]
pub struct Mesure {
    pub rms: f64,
    pub crete: f64,
    pub frequence: Option<f64>,
    pub clarte: f64,
}

/// Niveau et hauteur d'une fenêtre de son.
pub fn mesurer(x: &[f32]) -> Mesure {
    let (rms, crete) = analyse::niveau(x);
    let mut m = Mesure { rms, crete, frequence: None, clarte: 0.0 };
    if rms > 0.002 && x.len() >= 2048 {
        if let Some((f, c)) = analyse::hauteur_yin(x, TAUX as f64, 30.0, 4200.0) {
            if c >= 0.75 {
                m.frequence = Some(f);
                m.clarte = c;
            }
        }
    }
    m
}

fn decibels(rms: f64) -> f64 {
    if rms > 0.0 { (20.0 * rms.log10() * 10.0).round() / 10.0 } else { f64::NEG_INFINITY }
}

/// Note la plus proche (tempérament égal, `la` en Hz) et écart en cents.
pub fn note_proche(f: f64, la: f64) -> (Hauteur, f64) {
    let m = 69.0 + 12.0 * (f / la).log2();
    let p = m.round();
    (Hauteur::depuis_midi_usuel(p as i32), (m - p) * 100.0)
}

fn arrondi(x: f64, k: f64) -> f64 {
    (x * k).round() / k
}

// ─── Fonctions Fari ──────────────────────────────────────────────────────

fn ouvrir(quoi: &str) -> FariResult<Micro> {
    Micro::ouvrir().map_err(|e| err(format!("{quoi} : {e}")))
}

fn duree_arg(a: &[Value], defaut: f64, quoi: &str) -> FariResult<f64> {
    match a.first() {
        None | Some(Value::Null) | Some(Value::Dict(_)) => Ok(defaut),
        Some(v) => v.to_number().filter(|d| d.is_finite() && *d > 0.0 && *d <= 3600.0).ok_or_else(|| err(format!("{quoi} : durée en secondes attendue (0 à 3600)"))),
    }
}

/// Options d'enregistrement, lues par `arret_depuis`.
const ARRET: Noms = &[&["attendre", "attendre_son"], &["silence", "arret_silence"], &["seuil", "seuil_db"]];

fn arret_depuis(o: &indexmap::IndexMap<String, Value>, attendre: bool, silence: Option<f64>) -> Arret {
    Arret {
        attendre: opt_bool(o, &["attendre", "attendre_son"], attendre),
        silence: match opt(o, &["silence", "arret_silence"]) {
            Some(Value::Bool(false)) => None,
            Some(v) => v.to_number().filter(|s| *s > 0.0).or(silence),
            None => silence,
        },
        seuil_db: opt_nombre(o, &["seuil", "seuil_db"], -45.0),
    }
}

fn premier_dict(a: &[Value]) -> usize {
    a.iter().position(|v| matches!(v, Value::Dict(_))).unwrap_or(a.len())
}

fn micro_info(_: &mut Interpreter, _: &[Value]) -> FariResult<Value> {
    Ok(match Micro::ouvrir() {
        Ok(m) => dict(vec![("disponible", Value::Bool(true)), ("source", Value::Str(m.nom)), ("erreur", Value::Null)]),
        Err(e) => dict(vec![("disponible", Value::Bool(false)), ("source", Value::Null), ("erreur", Value::Str(e))]),
    })
}

/// `micro_enregistrer(secondes, {attendre, silence, seuil})` → son.
fn micro_enregistrer(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let secondes = duree_arg(a, 5.0, "micro_enregistrer")?;
    let o = options(a, premier_dict(a));
    verifier_options(&o, "micro_enregistrer", &[ARRET])?;
    let mut m = ouvrir("micro_enregistrer")?;
    let x = enregistrer(&mut m, secondes, arret_depuis(&o, false, None)).map_err(|e| err(format!("micro_enregistrer : {e}")))?;
    let stereo: Vec<f32> = x.iter().flat_map(|v| [*v, *v]).collect();
    Ok(crate::jeu::son::ranger_son(stereo))
}

fn prendre(a: &[Value], defaut: f64, quoi: &str) -> FariResult<Vec<f32>> {
    let secondes = duree_arg(a, defaut, quoi)?;
    let o = options(a, premier_dict(a));
    verifier_options(&o, quoi, &[ARRET])?;
    let mut m = ouvrir(quoi)?;
    enregistrer(&mut m, secondes, arret_depuis(&o, false, None)).map_err(|e| err(format!("{quoi} : {e}")))
}

fn micro_niveau(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let x = prendre(a, 0.2, "micro_niveau")?;
    let (rms, crete) = analyse::niveau(&x);
    Ok(dict(vec![
        ("niveau", Value::Float(arrondi(rms, 10000.0))),
        ("crete", Value::Float(arrondi(crete, 10000.0))),
        ("decibels", Value::Float(decibels(rms))),
    ]))
}

/// La note entendue (la plus proche, sans les cents) ou `nul`.
fn micro_note(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let x = prendre(a, 0.5, "micro_note")?;
    Ok(match super::api_audio::hauteur_globale(&x, TAUX as f64) {
        Some((f, _)) => note_v(note_proche(f, super::reglages::diapason()).0),
        None => Value::Null,
    })
}

fn micro_frequence(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let x = prendre(a, 0.5, "micro_frequence")?;
    Ok(super::api_audio::hauteur_globale(&x, TAUX as f64).map(|(f, _)| Value::Float(arrondi(f, 100.0))).unwrap_or(Value::Null))
}

fn micro_tempo(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let x = prendre(a, 8.0, "micro_tempo")?;
    Ok(analyse::tempo(&x, TAUX as f64).map(|t| Value::Float(arrondi(t, 10.0))).unwrap_or(Value::Null))
}

/// Enregistre (en attendant le premier son, jusqu'à 2 s de silence) puis
/// transcrit en morceau.
fn micro_transcrire(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let secondes = duree_arg(a, 30.0, "micro_transcrire")?;
    let o = options(a, premier_dict(a));
    verifier_options(&o, "micro_transcrire", &[&[&["tempo"], &["instrument"]], ARRET])?;
    let mut m = ouvrir("micro_transcrire")?;
    let x = enregistrer(&mut m, secondes, arret_depuis(&o, true, Some(2.0))).map_err(|e| err(format!("micro_transcrire : {e}")))?;
    let tempo = opt(&o, &["tempo"]).and_then(Value::to_number);
    let mut morceau = analyse::transcrire(&x, TAUX as f64, tempo);
    if let Some(i) = opt(&o, &["instrument"]) {
        let i = instrument_arg(i, "micro_transcrire")?;
        for p in &mut morceau.pistes {
            p.instrument = i.clone();
        }
    }
    Ok(morceau_v(morceau))
}

/// Ce que `micro_suivre` donne à chaque pas.
fn info_v(m: &Mesure, temps: f64, (attaque, nouvelle): (bool, bool), seuil: f64, la: f64) -> Value {
    let (note, cents) = match m.frequence {
        Some(f) => {
            let (h, c) = note_proche(f, la);
            (note_v(h), Value::Float(arrondi(c, 10.0)))
        }
        None => (Value::Null, Value::Null),
    };
    dict(vec![
        ("temps", Value::Float(arrondi(temps, 1000.0))),
        ("niveau", Value::Float(arrondi(m.rms, 10000.0))),
        ("crete", Value::Float(arrondi(m.crete, 10000.0))),
        ("decibels", Value::Float(decibels(m.rms))),
        ("son", Value::Bool(m.rms > seuil)),
        ("attaque", Value::Bool(attaque)),
        ("nouvelle_note", Value::Bool(nouvelle)),
        ("note", note),
        ("cents", cents),
        ("frequence", m.frequence.map(|f| Value::Float(arrondi(f, 100.0))).unwrap_or(Value::Null)),
        ("clarte", Value::Float(arrondi(m.clarte, 1000.0))),
    ])
}

/// `micro_suivre(fonction, {duree, intervalle, diapason, seuil})` : appelle
/// `fonction(info)` toutes les `intervalle` secondes (50 ms) ; s'arrête si
/// elle rend `faux`, après `duree`, ou sur Ctrl+C. Rend le nombre d'appels.
/// Suivi des notes au fil des mesures : une note est « nouvelle » quand
/// une hauteur se stabilise (entendue `stable` fois de suite) et qu'elle
/// diffère de la note en cours — ou qu'une attaque l'a rejouée.
#[derive(Default)]
pub struct SuiviNotes {
    courante: Option<i32>,
    candidat: Option<i32>,
    vu: u32,
    attaque: bool,
}

impl SuiviNotes {
    pub fn pas(&mut self, attaque: bool, note: Option<i32>, stable: u32) -> bool {
        if attaque {
            // La fenêtre contient encore l'ancienne note : on réécoute.
            self.attaque = true;
            self.candidat = None;
            self.vu = 0;
        }
        if note.is_some() && note == self.candidat {
            self.vu += 1;
        } else {
            self.candidat = note;
            self.vu = u32::from(note.is_some() && !attaque);
        }
        if note.is_none() && !attaque {
            // Silence (ou bruit sans hauteur) : plus de note en cours.
            if self.vu == 0 && self.candidat.is_none() {
                self.courante = None;
            }
            return false;
        }
        if self.vu >= stable && (self.candidat != self.courante || self.attaque) {
            self.courante = self.candidat;
            self.attaque = false;
            return true;
        }
        false
    }
}

fn micro_suivre(interp: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let f = match a.first() {
        Some(f @ (Value::Func(_) | Value::Instance(_))) => f.clone(),
        _ => return Err(err("micro_suivre : fonction attendue, appelée avec les mesures à chaque pas")),
    };
    let o = options(a, 1);
    verifier_options(&o, "micro_suivre", &[&[&["duree"], &["intervalle", "pas"], &["seuil", "seuil_db"], &["diapason", "la"]]])?;
    let intervalle = opt_nombre(&o, &["intervalle", "pas"], 0.05).clamp(0.01, 5.0);
    let duree = opt(&o, &["duree"]).and_then(Value::to_number).filter(|d| *d > 0.0);
    let la = opt_nombre(&o, &["diapason", "la"], super::reglages::diapason());
    let seuil = 10f64.powf(opt_nombre(&o, &["seuil", "seuil_db"], -45.0) / 20.0);
    let ecoute = Ecoute::demarrer().map_err(|e| err(format!("micro_suivre : {e}")))?;
    let depart = Instant::now();
    let pas = Duration::from_secs_f64(intervalle);
    let mut prochain = depart;
    let mut appels = 0i64;
    let mut db_prec = [f64::NEG_INFINITY; 2];
    let court = ((intervalle * TAUX as f64) as usize).clamp(256, FENETRE);
    // Note en cours, et note candidate (entendue n fois de suite).
    let mut suivi = SuiviNotes::default();
    // Un enregistrement rejoué est mesuré à son propre temps : le pas k
    // analyse les échantillons jusqu'à k × intervalle, même si le programme
    // a pris du retard (le résultat ne dépend pas de la charge de la machine).
    let mut k = 0u64;
    let temps = |k: u64| if ecoute.rejoue { k as f64 * intervalle } else { depart.elapsed().as_secs_f64() };
    loop {
        if crate::interruption::demandee() {
            break;
        }
        if duree.is_some_and(|d| temps(k) >= d) {
            break;
        }
        k += 1;
        let x = if ecoute.rejoue {
            match ecoute.jusqua((k as f64 * intervalle * TAUX as f64).round() as u64, FENETRE) {
                Some(x) => x,
                None => match ecoute.erreur() {
                    Some(e) => return Err(err(format!("micro_suivre : {e}"))),
                    None => break,
                },
            }
        } else {
            prochain += pas;
            let maintenant = Instant::now();
            if prochain > maintenant {
                std::thread::sleep(prochain - maintenant);
            } else {
                prochain = maintenant;
            }
            if let Some(e) = ecoute.erreur() {
                return Err(err(format!("micro_suivre : {e}")));
            }
            ecoute.derniers(FENETRE).0
        };
        if x.len() < 2048 {
            continue;
        }
        let m = mesurer(&x);
        // Attaque : le niveau récent bondit de 6 dB au-dessus du seuil.
        let db = 20.0 * analyse::niveau(&x[x.len() - court.min(x.len())..]).0.max(1e-9).log10();
        let attaque = db > 20.0 * seuil.log10() && db - db_prec[0].min(db_prec[1]) > 6.0;
        db_prec = [db_prec[1], db];
        let note = m.frequence.filter(|_| m.rms > seuil).map(|f| note_proche(f, la).0.midi());
        let nouvelle = suivi.pas(attaque, note, (0.09 / intervalle).ceil().max(1.0) as u32);
        let info = info_v(&m, temps(k), (attaque, nouvelle), seuil, la);
        appels += 1;
        let r = interp.call_value(f.clone(), vec![info], 0)?;
        if matches!(r, Value::Bool(false)) {
            break;
        }
    }
    Ok(Value::Int(appels))
}

// ─── Accordeur ───────────────────────────────────────────────────────────

/// Cordes à vide (octaves scientifiques).
fn cordes_de(nom: &str) -> Option<Vec<Hauteur>> {
    let n = |l: u8, alt: i8, o: i32| Hauteur::new(l, alt, Some(o));
    let (do_, re, mi, sol, la, si) = (0u8, 1u8, 2u8, 4u8, 5u8, 6u8);
    let nom = nom.to_lowercase().replace(['é', 'è'], "e");
    Some(match nom.trim() {
        "guitare" | "guitar" => vec![n(mi, 0, 2), n(la, 0, 2), n(re, 0, 3), n(sol, 0, 3), n(si, 0, 3), n(mi, 0, 4)],
        "basse" | "guitare_basse" | "bass" => vec![n(mi, 0, 1), n(la, 0, 1), n(re, 0, 2), n(sol, 0, 2)],
        "basse5" | "basse_5" => vec![n(si, 0, 0), n(mi, 0, 1), n(la, 0, 1), n(re, 0, 2), n(sol, 0, 2)],
        "ukulele" => vec![n(sol, 0, 4), n(do_, 0, 4), n(mi, 0, 4), n(la, 0, 4)],
        "violon" | "violin" | "mandoline" => vec![n(sol, 0, 3), n(re, 0, 4), n(la, 0, 4), n(mi, 0, 5)],
        "alto" | "viola" => vec![n(do_, 0, 3), n(sol, 0, 3), n(re, 0, 4), n(la, 0, 4)],
        "violoncelle" | "cello" => vec![n(do_, 0, 2), n(sol, 0, 2), n(re, 0, 3), n(la, 0, 3)],
        "contrebasse" | "double_bass" => vec![n(mi, 0, 1), n(la, 0, 1), n(re, 0, 2), n(sol, 0, 2)],
        "banjo" => vec![n(sol, 0, 4), n(re, 0, 3), n(sol, 0, 3), n(si, 0, 3), n(re, 0, 4)],
        "chromatique" | "" => return Some(Vec::new()),
        _ => return None,
    })
}

pub struct OptionsAccordeur {
    pub la: f64,
    pub cordes: Vec<Hauteur>,
    pub instrument: Option<String>,
    pub anglais: bool,
}

fn accordeur_f(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let o = options(a, premier_dict(a));
    verifier_options(&o, "accordeur", &[&[&["instrument"], &["cordes", "notes"], &["diapason", "la"]]])?;
    let mut oa = OptionsAccordeur { la: opt_nombre(&o, &["diapason", "la"], super::reglages::diapason()), cordes: Vec::new(), instrument: None, anglais: super::reglages::anglais() };
    if !(300.0..=600.0).contains(&oa.la) {
        return Err(err("accordeur : diapason entre 300 et 600 Hz"));
    }
    let instrument = match a.first() {
        Some(Value::Str(s)) => Some(s.clone()),
        _ => opt(&o, &["instrument"]).map(|v| v.to_display()),
    };
    if let Some(i) = instrument {
        oa.cordes = cordes_de(&i).ok_or_else(|| err(format!("accordeur : instrument inconnu « {i} » (guitare, basse, basse5, ukulele, violon, alto, violoncelle, contrebasse, mandoline, banjo, chromatique)")))?;
        if !oa.cordes.is_empty() {
            oa.instrument = Some(i);
        }
    }
    if let Some(Value::List(l)) = opt(&o, &["cordes", "notes"]) {
        let l = l.0.verrou().clone();
        let mut c = Vec::new();
        for (k, v) in l.iter().enumerate() {
            let h = note_arg(std::slice::from_ref(v), 0, "accordeur")?;
            if h.octave.is_none() {
                return Err(err(format!("accordeur : la corde {} doit avoir une octave (mi2, la2…)", k + 1)));
            }
            c.push(h);
        }
        oa.cordes = c;
        oa.instrument.get_or_insert_with(|| "cordes".into());
    }
    oa.cordes.sort_by_key(|h| h.midi());
    accordeur(oa).map_err(|e| err(format!("accordeur : {e}")))?;
    Ok(Value::Null)
}

/// Couleur de justesse : vert (±5 cents), jaune, orange, rouge.
fn couleur_justesse(c: f64) -> Color32 {
    let c = c.abs();
    if c <= 5.0 {
        Color32::from_rgb(70, 210, 120)
    } else if c <= 15.0 {
        Color32::from_rgb(230, 200, 70)
    } else if c <= 30.0 {
        Color32::from_rgb(240, 140, 60)
    } else {
        Color32::from_rgb(235, 80, 70)
    }
}

fn texte(cmds: &mut Vec<Cmd>, pos: Pos2, t: impl Into<String>, taille: f32, couleur: Color32, ancre: Vec2) {
    cmds.push(Cmd::Texte { pos, texte: t.into(), taille, couleur, angle: 0.0, ancre, police: None, largeur_max: None });
}

fn nom_note(h: &Hauteur, anglais: bool) -> String {
    h.nom(anglais)
}

/// L'accordeur : ce qu'il a entendu et comment il l'affiche.
pub struct Accordeur {
    pub o: OptionsAccordeur,
    /// Dernière note : (note visée, cents, fréquence, quand).
    derniere: Option<(Hauteur, f64, f64, Instant)>,
    recentes: VecDeque<f64>,
    aiguille: f64,
    niveau_db: f64,
    /// Trace : (instant, cents, note visée).
    trace: VecDeque<(Instant, f64, i32)>,
}

const DUREE_TRACE: f32 = 4.0;

impl Accordeur {
    pub fn new(o: OptionsAccordeur) -> Self {
        Accordeur { o, derniere: None, recentes: VecDeque::new(), aiguille: 0.0, niveau_db: -90.0, trace: VecDeque::new() }
    }

    /// Analyse la dernière fenêtre du micro.
    pub fn entendre(&mut self, x: &[f32]) {
        let m = mesurer(x);
        let db = 20.0 * m.rms.max(1e-9).log10();
        self.niveau_db = if db > self.niveau_db { db } else { self.niveau_db + (db - self.niveau_db) * 0.3 };
        let Some(f) = m.frequence else {
            self.recentes.clear();
            return;
        };
        // Médiane des trois dernières estimations (si elles s'accordent).
        if self.recentes.back().is_some_and(|p| (1200.0 * (f / p).log2()).abs() > 60.0) {
            self.recentes.clear();
        }
        self.recentes.push_back(f);
        if self.recentes.len() > 3 {
            self.recentes.pop_front();
        }
        let mut v: Vec<f64> = self.recentes.iter().copied().collect();
        v.sort_by(f64::total_cmp);
        let f = v[v.len() / 2];
        let midi_f = 69.0 + 12.0 * (f / self.o.la).log2();
        let (vise, cents) = if self.o.cordes.is_empty() {
            note_proche(f, self.o.la)
        } else {
            let c = self.o.cordes.iter().min_by(|a, b| (a.midi() as f64 - midi_f).abs().total_cmp(&(b.midi() as f64 - midi_f).abs())).copied().expect("cordes");
            (c, (midi_f - c.midi() as f64) * 100.0)
        };
        self.derniere = Some((vise, cents, f, Instant::now()));
        self.trace.push_back((Instant::now(), cents, vise.midi()));
    }

    /// Une image de l'accordeur à la taille donnée.
    pub fn dessiner(&mut self, taille: Vec2, nom_micro: &str, fond: Color32) -> Vec<Cmd> {
        while self.trace.front().is_some_and(|t| t.0.elapsed().as_secs_f32() > DUREE_TRACE) {
            self.trace.pop_front();
        }
        let o = &self.o;
        let (w, h) = (taille.x, taille.y);
        let mut cmds = vec![Cmd::Effacer(fond)];
        let gris = Color32::from_gray(140);
        let clair = Color32::from_gray(235);
        // En-tête.
        texte(&mut cmds, Pos2::new(14.0, 16.0), format!("micro : {nom_micro}"), 13.0, gris, Vec2::new(0.0, 0.5));
        let la_txt = if o.anglais { "A4" } else { "la3" };
        texte(&mut cmds, Pos2::new(w - 14.0, 16.0), format!("{la_txt} = {} Hz", super::fmt_nombre(o.la)), 13.0, gris, Vec2::new(1.0, 0.5));
        // Note fraîche (< 0,25 s), tenue grisée (< 2 s), ou rien.
        let age = self.derniere.map(|d| d.3.elapsed().as_secs_f32()).unwrap_or(f32::INFINITY);
        let frais = age < 0.25;
        let cible = if frais { self.derniere.map(|d| d.1).unwrap_or(0.0) } else { self.aiguille };
        self.aiguille += (cible.clamp(-60.0, 60.0) - self.aiguille) * 0.35;
        let aiguille = self.aiguille;
        // Cordes.
        let mut y_note = h * 0.27;
        if !o.cordes.is_empty() {
            let n = o.cordes.len() as f32;
            let lc = (w * 0.8 / n).min(86.0);
            let x0 = w / 2.0 - lc * n / 2.0;
            for (k, c) in o.cordes.iter().enumerate() {
                let r = Rect::from_min_size(Pos2::new(x0 + lc * k as f32 + 4.0, 36.0), Vec2::new(lc - 8.0, 30.0));
                let visee = age < 2.0 && self.derniere.is_some_and(|d| d.0.midi() == c.midi());
                let (rempli, encre) = if visee {
                    let col = couleur_justesse(self.derniere.map(|d| d.1).unwrap_or(99.0));
                    (col.gamma_multiply(if frais { 1.0 } else { 0.5 }), Color32::from_gray(20))
                } else {
                    (Color32::from_gray(48), Color32::from_gray(200))
                };
                cmds.push(Cmd::Rect { rect: r, arrondi: 6.0, angle: 0.0, style: Style::plein(rempli) });
                texte(&mut cmds, r.center(), nom_note(c, o.anglais), 15.0, encre, Vec2::new(0.5, 0.5));
            }
            y_note = h * 0.31;
        }
        // Note et écart.
        let taille_note = (h * 0.2).clamp(40.0, 120.0);
        match self.derniere.filter(|_| age < 2.0) {
            Some((vise, cents, f, _)) => {
                let col = if frais { clair } else { Color32::from_gray(110) };
                texte(&mut cmds, Pos2::new(w / 2.0, y_note), nom_note(&vise, o.anglais), taille_note, col, Vec2::new(0.5, 0.5));
                let hz = super::fmt_nombre(arrondi(f, 10.0));
                let detail = if !o.cordes.is_empty() && cents.abs() > 50.0 {
                    let dt = cents / 100.0;
                    format!("{hz} Hz   {} de {} demi-ton{}", if dt < 0.0 { "trop bas" } else { "trop haut" }, super::fmt_nombre(arrondi(dt.abs(), 10.0)), if dt.abs() >= 2.0 { "s" } else { "" })
                } else {
                    format!("{hz} Hz   {}{} cents", if cents >= 0.0 { "+" } else { "−" }, super::fmt_nombre(arrondi(cents.abs(), 10.0)))
                };
                texte(&mut cmds, Pos2::new(w / 2.0, y_note + taille_note * 0.62), detail, 18.0, if frais { couleur_justesse(cents) } else { Color32::from_gray(100) }, Vec2::new(0.5, 0.5));
            }
            None => {
                texte(&mut cmds, Pos2::new(w / 2.0, y_note), "—", taille_note, Color32::from_gray(80), Vec2::new(0.5, 0.5));
                texte(&mut cmds, Pos2::new(w / 2.0, y_note + taille_note * 0.62), "jouez une note", 18.0, Color32::from_gray(100), Vec2::new(0.5, 0.5));
            }
        }
        // Échelle −50…+50 cents.
        let y_ech = h * 0.62;
        let (xg, xd) = (w * 0.1, w * 0.9);
        let xc = |c: f64| -> f32 { (w / 2.0) + (c.clamp(-50.0, 50.0) as f32 / 50.0) * (xd - xg) / 2.0 };
        cmds.push(Cmd::Rect { rect: Rect::from_min_max(Pos2::new(xc(-5.0), y_ech - 16.0), Pos2::new(xc(5.0), y_ech + 16.0)), arrondi: 3.0, angle: 0.0, style: Style::plein(Color32::from_rgba_unmultiplied(70, 210, 120, 40)) });
        cmds.push(Cmd::Ligne { a: Pos2::new(xg, y_ech), b: Pos2::new(xd, y_ech), epaisseur: 2.0, couleur: Color32::from_gray(90) });
        for k in -10i32..=10 {
            let c = k as f64 * 5.0;
            let haut = if k == 0 { 18.0 } else if k % 2 == 0 { 10.0 } else { 5.0 };
            cmds.push(Cmd::Ligne { a: Pos2::new(xc(c), y_ech - haut), b: Pos2::new(xc(c), y_ech + haut), epaisseur: if k == 0 { 2.5 } else { 1.5 }, couleur: Color32::from_gray(if k == 0 { 200 } else { 110 }) });
            if k % 4 == 0 && k != 0 {
                texte(&mut cmds, Pos2::new(xc(c), y_ech + 26.0), format!("{}{}", if k > 0 { "+" } else { "−" }, k.abs() * 5), 12.0, gris, Vec2::new(0.5, 0.5));
            }
        }
        texte(&mut cmds, Pos2::new(xg - 8.0, y_ech), "bas", 13.0, gris, Vec2::new(1.0, 0.5));
        texte(&mut cmds, Pos2::new(xd + 8.0, y_ech), "haut", 13.0, gris, Vec2::new(0.0, 0.5));
        // Trace : le chemin du curseur descend avec le temps.
        let y_trace = y_ech + 40.0;
        let h_trace = (h - 70.0 - y_trace).max(20.0);
        let maintenant = Instant::now();
        let mut morceau: Vec<Pos2> = Vec::new();
        let mut prec: Option<(Instant, i32)> = None;
        let trait_trace = Style::trait_(2.0, Color32::from_rgba_unmultiplied(120, 170, 255, 150));
        for (t, c, n) in self.trace.iter().rev() {
            let age = maintenant.duration_since(*t).as_secs_f32();
            let p = Pos2::new(xc(*c), y_trace + age / DUREE_TRACE * h_trace);
            if prec.is_some_and(|(tp, np)| np != *n || tp.duration_since(*t).as_secs_f32() > 0.15) {
                if morceau.len() >= 2 {
                    cmds.push(Cmd::Poly { points: std::mem::take(&mut morceau), ferme: false, style: trait_trace });
                }
                morceau.clear();
            }
            morceau.push(p);
            prec = Some((*t, *n));
        }
        if morceau.len() >= 2 {
            cmds.push(Cmd::Poly { points: morceau, ferme: false, style: trait_trace });
        }
        // Curseur.
        if age < 2.0 {
            let col = if frais { couleur_justesse(aiguille) } else { Color32::from_gray(90) };
            let x = xc(aiguille);
            cmds.push(Cmd::Rect { rect: Rect::from_center_size(Pos2::new(x, y_ech), Vec2::new(8.0, 40.0)), arrondi: 4.0, angle: 0.0, style: Style::plein(col) });
            if aiguille.abs() > 50.0 {
                let d = if aiguille > 0.0 { 1.0 } else { -1.0 };
                let pointe = Pos2::new(x + d * 18.0, y_ech);
                cmds.push(Cmd::Poly { points: vec![pointe, Pos2::new(x + d * 6.0, y_ech - 9.0), Pos2::new(x + d * 6.0, y_ech + 9.0)], ferme: true, style: Style::plein(col) });
            }
        }
        // Niveau.
        let y_niv = h - 44.0;
        let frac = ((self.niveau_db + 60.0) / 60.0).clamp(0.0, 1.0) as f32;
        cmds.push(Cmd::Rect { rect: Rect::from_min_max(Pos2::new(xg, y_niv - 3.0), Pos2::new(xd, y_niv + 3.0)), arrondi: 3.0, angle: 0.0, style: Style::plein(Color32::from_gray(45)) });
        let col_niv = if self.niveau_db > -3.0 { Color32::from_rgb(235, 80, 70) } else { Color32::from_rgb(90, 150, 230) };
        if frac > 0.0 {
            cmds.push(Cmd::Rect { rect: Rect::from_min_max(Pos2::new(xg, y_niv - 3.0), Pos2::new(xg + (xd - xg) * frac, y_niv + 3.0)), arrondi: 3.0, angle: 0.0, style: Style::plein(col_niv) });
        }
        texte(&mut cmds, Pos2::new(xg - 8.0, y_niv), "niveau", 11.0, gris, Vec2::new(1.0, 0.5));
        // Aide.
        cmds.push(Cmd::Rect { rect: Rect::from_min_max(Pos2::new(0.0, h - 24.0), Pos2::new(w, h)), arrondi: 0.0, angle: 0.0, style: Style::plein(Color32::from_gray(34)) });
        texte(&mut cmds, Pos2::new(10.0, h - 12.0), "flèches gauche/droite : diapason ±1 Hz · 0 : 440 Hz · Échap : fermer", 13.0, gris, Vec2::new(0.0, 0.5));
        cmds
    }
}

/// Fenêtre d'accordeur : note entendue, écart en cents, trace des
/// dernières secondes ; avec des cordes, la corde visée.
pub fn accordeur(o: OptionsAccordeur) -> Result<(), String> {
    let ecoute = Ecoute::demarrer()?;
    let titre = match &o.instrument {
        Some(i) => format!("Fari — accordeur ({i})"),
        None => "Fari — accordeur".to_string(),
    };
    let fond = Color32::from_rgb(22, 24, 29);
    let mut acc = Accordeur::new(o);
    let mut fermer = false;
    let mut erreur: Option<String> = None;
    let mut recu_analyse = 0u64;
    let r = crate::jeu::visualiser(&titre, Vec2::new(640.0, 480.0), fond, &mut |taille, evenements| {
        if fermer || erreur.is_some() {
            return None;
        }
        for e in evenements {
            if let egui::Event::Key { key, pressed: true, .. } = e {
                match key {
                    egui::Key::Escape | egui::Key::Q => fermer = true,
                    egui::Key::ArrowLeft | egui::Key::Minus => acc.o.la = (acc.o.la - 1.0).max(300.0),
                    egui::Key::ArrowRight | egui::Key::Plus | egui::Key::Equals => acc.o.la = (acc.o.la + 1.0).min(600.0),
                    egui::Key::Num0 => acc.o.la = 440.0,
                    _ => {}
                }
            }
        }
        if fermer {
            return None;
        }
        if let Some(e) = ecoute.erreur() {
            erreur = Some(e);
            return None;
        }
        // Analyse quand ~20 ms de neuf sont arrivées.
        let (x, recu) = ecoute.derniers(FENETRE);
        if recu >= recu_analyse + 960 && x.len() >= 2048 {
            recu_analyse = recu;
            acc.entendre(&x);
        }
        Some(acc.dessiner(taille, &ecoute.nom, fond))
    });
    drop(ecoute);
    if let Some(e) = erreur {
        return Err(e);
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sinus(f: f64, secondes: f64, amp: f32) -> Vec<f32> {
        (0..(secondes * TAUX as f64) as usize).map(|i| amp * (2.0 * std::f64::consts::PI * f * i as f64 / TAUX as f64).sin() as f32).collect()
    }

    #[test]
    fn suivi_des_notes() {
        let mut s = SuiviNotes::default();
        // (attaque, note) à chaque pas → nouvelle note ?
        let pas: [(bool, Option<i32>, bool); 12] = [
            (false, None, false),
            (true, Some(60), false), // attaque : on réécoute
            (false, Some(60), false),
            (false, Some(60), true), // do stable
            (false, Some(60), false),
            (false, Some(62), false), // passage lié à ré
            (false, Some(62), true),
            (true, Some(62), false), // ré rejoué
            (false, Some(62), false),
            (false, Some(62), true),
            (false, None, false), // silence
            (false, Some(62), false),
        ];
        for (k, (attaque, note, attendu)) in pas.iter().enumerate() {
            assert_eq!(s.pas(*attaque, *note, 2), *attendu, "pas {k}");
        }
        assert!(s.pas(false, Some(62), 2), "ré après un silence : nouvelle note");
    }

    #[test]
    fn mesure_et_note_proche() {
        let x = sinus(446.0, 0.1, 0.5);
        let m = mesurer(&x[..FENETRE]);
        let f = m.frequence.expect("hauteur");
        assert!((f - 446.0).abs() < 0.5, "{f}");
        let (h, c) = note_proche(f, 440.0);
        assert_eq!(h.midi(), 69);
        assert!((c - 23.4).abs() < 2.0, "{c}");
        assert!(mesurer(&vec![0.0; FENETRE]).frequence.is_none());
        let (h, c) = note_proche(82.41, 440.0);
        assert_eq!((h.midi(), c.round() as i32), (40, 0));
    }

    #[test]
    fn cordes_connues() {
        let g = cordes_de("Guitare").unwrap();
        assert_eq!(g.iter().map(|h| h.midi()).collect::<Vec<_>>(), vec![40, 45, 50, 55, 59, 64]);
        assert_eq!(cordes_de("violoncelle").unwrap()[0].midi(), 36);
        assert!(cordes_de("chromatique").unwrap().is_empty());
        assert!(cordes_de("kazoo").is_none());
    }

    #[test]
    fn image_de_l_accordeur() {
        let o = OptionsAccordeur { la: 440.0, cordes: cordes_de("guitare").unwrap(), instrument: Some("guitare".into()), anglais: false };
        let mut a = Accordeur::new(o);
        // Corde de la un peu basse : 108 Hz (la2 = 110 Hz).
        let x = sinus(108.0, 0.1, 0.3);
        for _ in 0..4 {
            a.entendre(&x[..FENETRE]);
        }
        let (vise, cents, _, _) = a.derniere.expect("note");
        assert_eq!(vise.midi(), 45);
        assert!((cents + 31.8).abs() < 2.0, "{cents}");
        let fond = Color32::from_rgb(22, 24, 29);
        let cmds = a.dessiner(Vec2::new(640.0, 480.0), "essai", fond);
        let chemin = std::env::var("FARI_IMAGE_ACCORDEUR").map(std::path::PathBuf::from).unwrap_or_else(|_| std::env::temp_dir().join(format!("fari_accordeur_{}.png", std::process::id())));
        crate::jeu::rendre_png(Vec2::new(640.0, 480.0), fond, &cmds, chemin.to_str().unwrap()).unwrap();
        assert!(std::fs::metadata(&chemin).unwrap().len() > 1000);
        if std::env::var("FARI_IMAGE_ACCORDEUR").is_err() {
            std::fs::remove_file(&chemin).ok();
        }
    }

    #[test]
    fn enregistrement_qui_attend_et_s_arrete_au_silence() {
        // Silence 0,5 s, son 0,4 s, silence 1 s : on garde ~0,1 + 0,4 + 0,2 s.
        let mut x = vec![0.0f32; TAUX as usize / 2];
        x.extend(sinus(220.0, 0.4, 0.3));
        x.extend(vec![0.0f32; TAUX as usize]);
        let mut m = Micro { source: Source::Fichier { x, pos: 0, depart: Instant::now() - Duration::from_secs(100) }, nom: "essai".into() };
        let r = enregistrer(&mut m, 10.0, Arret { attendre: true, silence: Some(0.5), seuil_db: -40.0 }).unwrap();
        let s = r.len() as f64 / TAUX as f64;
        assert!((0.6..0.8).contains(&s), "{s}");
        // Le son commence ~0,1 s après le début.
        let premier = r.iter().position(|v| v.abs() > 0.01).unwrap() as f64 / TAUX as f64;
        assert!((0.06..0.14).contains(&premier), "{premier}");
    }
}
