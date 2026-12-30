//! Son des jeux : effets, musique, synthé, notes.
//!
//! Tout est mélangé en Rust dans un fil à part, en stéréo 48 kHz flottant,
//! puis envoyé à **PulseAudio / PipeWire** (protocole natif parlé en Rust,
//! `son_pulse.rs`) ou, à défaut, directement à la carte son par **ALSA**
//! (ioctl du noyau, `son_alsa.rs`). Aucune bibliothèque C : sans serveur de
//! son ni carte libre, le jeu tourne en silence (les sons « jouent » quand
//! même, avec leur durée, pour que le jeu se comporte pareil).
//!
//! - `FARI_SON=silencieux` force le silence (tests, CI) ; `FARI_SON=alsa` saute PulseAudio ;
//! - `FARI_SON_ENREGISTRER=chemin.wav` enregistre aussi tout ce qui sort.
//!
//! Les fichiers (wav, mp3, ogg/vorbis, flac) sont décodés par symphonia ;
//! `musique_jouer(chemin)` les lit en flux (pas tout en mémoire).

use crate::value::Verrou as _;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, TryRecvError};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use super::{dict, liste, nombre_ou, options, opt, opt_bool, opt_nombre};
use crate::error::{FariError, FariResult};
use crate::value::Value;

pub const TAUX: u32 = 48_000;
/// Images (paires gauche/droite) mélangées à chaque tour : 10 ms.
const BLOC: usize = 480;

pub const NOMS: &[&str] = &[
    "son_charger", "son_jouer", "son_arreter", "son_pause", "son_reprendre", "son_en_cours",
    "son_volume", "son_vitesse", "son_pan", "son_position", "son_duree", "son_liberer", "son_attendre",
    "son_synthe", "son_note", "son_melodie", "son_sauver", "son_depuis_echantillons", "son_echantillons",
    "son_sortie", "son_couper",
    "musique_jouer", "musique_arreter", "musique_pause", "musique_reprendre", "musique_volume", "musique_en_cours",
    "volume_general",
];

// ─── Sources ─────────────────────────────────────────────────────────────

/// Musique lue en flux : un fil décode et envoie des blocs stéréo 48 kHz.
struct Flux {
    blocs: Receiver<Vec<f32>>,
    tampon: Vec<f32>,
    fini: bool,
    arret: Arc<AtomicBool>,
}

impl Drop for Flux {
    fn drop(&mut self) {
        self.arret.store(true, Ordering::Relaxed);
    }
}

enum Source {
    Clip(Arc<Vec<f32>>),
    Flux(Flux),
    /// Son calculé à la demande dans le fil du son (instruments joués en direct).
    Generateur { g: Box<dyn Generateur>, tampon: Vec<f32>, i: usize, fini: bool },
}

/// Source calculée bloc par bloc dans le fil du son : doit être rapide.
pub(crate) trait Generateur: Send {
    /// Remplit `sortie` (stéréo entrelacé, mis à zéro avant) ; `false` : fini
    /// après ce bloc.
    fn remplir(&mut self, sortie: &mut [f32]) -> bool;
}

struct Voix {
    id: u64,
    clip: u64,
    source: Source,
    /// Position en images (fractionnaire : vitesse ≠ 1).
    pos: f64,
    vitesse: f32,
    volume: f32,
    /// Volume courant (suit `volume`, ou le fondu, sans claquement).
    gain: f32,
    pan: f32,
    boucle: bool,
    pause: bool,
    musique: bool,
    /// Fondu : (volume visé, variation par image, arrêter à la fin).
    fondu: Option<(f32, f32, bool)>,
    /// Arrêtée : le gain descend encore quelques ms, puis la voix est retirée.
    finie: bool,
    retiree: bool,
}

impl Voix {
    /// Échantillon stéréo à la position courante, puis avance. `None` : finie.
    fn suivant(&mut self) -> Option<[f32; 2]> {
        match &mut self.source {
            Source::Clip(c) => {
                let n = c.len() / 2;
                if n == 0 {
                    return None;
                }
                if self.pos >= n as f64 {
                    if !self.boucle {
                        return None;
                    }
                    self.pos %= n as f64;
                }
                let i = self.pos as usize;
                let t = (self.pos - i as f64) as f32;
                let j = if i + 1 < n { i + 1 } else if self.boucle { 0 } else { i };
                let s = [c[2 * i] + (c[2 * j] - c[2 * i]) * t, c[2 * i + 1] + (c[2 * j + 1] - c[2 * i + 1]) * t];
                self.pos += self.vitesse as f64;
                Some(s)
            }
            Source::Flux(f) => {
                // Garder au moins deux images d'avance pour interpoler.
                while f.tampon.len() / 2 < self.pos as usize + 2 && !f.fini {
                    match f.blocs.try_recv() {
                        Ok(b) => f.tampon.extend_from_slice(&b),
                        Err(TryRecvError::Empty) => break,
                        Err(TryRecvError::Disconnected) => f.fini = true,
                    }
                }
                let n = f.tampon.len() / 2;
                let i = self.pos as usize;
                if i + 1 >= n {
                    // Décodeur en retard : un silence plutôt qu'un saut.
                    return if f.fini { None } else { Some([0.0; 2]) };
                }
                let t = (self.pos - i as f64) as f32;
                let b = &f.tampon;
                let s = [b[2 * i] + (b[2 * i + 2] - b[2 * i]) * t, b[2 * i + 1] + (b[2 * i + 3] - b[2 * i + 1]) * t];
                self.pos += self.vitesse as f64;
                // Jeter ce qui est lu (par paquets, pour ne pas tout recopier).
                let lu = self.pos as usize;
                if lu > 4096 {
                    f.tampon.drain(..2 * lu);
                    self.pos -= lu as f64;
                }
                Some(s)
            }
            Source::Generateur { g, tampon, i, fini } => {
                if 2 * *i >= tampon.len() {
                    if *fini {
                        return None;
                    }
                    tampon.clear();
                    tampon.resize(BLOC * 2, 0.0);
                    *fini = !g.remplir(tampon);
                    *i = 0;
                }
                let s = [tampon[2 * *i], tampon[2 * *i + 1]];
                *i += 1;
                Some(s)
            }
        }
    }

    fn duree_restante_bornee(&self) -> bool {
        !self.boucle && !self.musique && matches!(self.source, Source::Clip(_) | Source::Flux(_))
    }
}

// ─── Mélangeur ───────────────────────────────────────────────────────────

struct Melangeur {
    clips: HashMap<u64, Arc<Vec<f32>>>,
    voix: Vec<Voix>,
    prochain: u64,
    volume_general: f32,
    /// Volume général appliqué : suit `volume_general` en douceur.
    general: f32,
    volume_musique: f32,
    sortie: String,
    enregistrement: Option<Vec<f32>>,
    fil_lance: bool,
}

struct Partage {
    m: Mutex<Melangeur>,
    reveil: Condvar,
}

fn partage() -> &'static Partage {
    static P: OnceLock<Partage> = OnceLock::new();
    P.get_or_init(|| Partage {
        m: Mutex::new(Melangeur {
            clips: HashMap::new(),
            voix: Vec::new(),
            prochain: 1,
            volume_general: 1.0,
            general: 1.0,
            volume_musique: 1.0,
            sortie: String::from("aucune (pas encore ouverte)"),
            enregistrement: std::env::var_os("FARI_SON_ENREGISTRER").map(|_| Vec::new()),
            fil_lance: false,
        }),
        reveil: Condvar::new(),
    })
}

fn verrou() -> MutexGuard<'static, Melangeur> {
    partage().m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Melangeur {
    fn nouvel_id(&mut self) -> u64 {
        self.prochain += 1;
        self.prochain - 1
    }

    /// Mélange `BLOC` images dans `sortie` (stéréo entrelacé).
    fn melanger(&mut self, sortie: &mut [f32]) {
        sortie.fill(0.0);
        let musique = self.volume_musique;
        for v in &mut self.voix {
            if v.pause || v.retiree {
                continue;
            }
            // Panoramique « balance » : le centre garde les deux canaux à 1.
            let (pg, pd) = ((1.0 - v.pan).min(1.0), (1.0 + v.pan).min(1.0));
            let base = if v.musique { musique } else { 1.0 };
            for k in 0..sortie.len() / 2 {
                // Le gain suit sa cible en ~5 ms : pas de claquement.
                let cible = match v.fondu {
                    Some((c, pas, arreter)) => {
                        let nv = if (v.volume - c).abs() <= pas.abs() { c } else { v.volume + pas };
                        v.volume = nv;
                        if nv == c {
                            v.fondu = None;
                            if arreter {
                                v.finie = true;
                            }
                        }
                        nv
                    }
                    None => v.volume,
                };
                let cible = if v.finie { 0.0 } else { cible };
                v.gain += (cible - v.gain) * 0.004;
                if v.finie && v.gain.abs() < 1e-3 {
                    v.retiree = true;
                    break;
                }
                match v.suivant() {
                    Some([g, d]) => {
                        let a = v.gain * base;
                        sortie[2 * k] += g * a * pg;
                        sortie[2 * k + 1] += d * a * pd;
                    }
                    None => {
                        v.finie = true;
                        v.retiree = true;
                        break;
                    }
                }
            }
        }
        self.voix.retain(|v| !v.retiree);
        for (k, s) in sortie.iter_mut().enumerate() {
            // Le volume général suit sa cible en ~5 ms : pas de craquement.
            if k % 2 == 0 {
                self.general += (self.volume_general - self.general) * 0.004;
            }
            let x = *s * self.general;
            // Limiteur doux au-delà de 0,8 : plusieurs sons forts ne saturent pas.
            *s = if x.abs() <= 0.8 { x } else { x.signum() * (0.8 + 0.2 * ((x.abs() - 0.8) / 0.2).tanh()) };
        }
        if let Some(e) = &mut self.enregistrement {
            e.extend_from_slice(sortie);
        }
    }
}

// ─── Sorties ──────────────────────────────────────────────────────────────

/// Une sortie audio : reçoit des blocs stéréo 48 kHz et prend le temps de
/// les jouer (c'est elle qui donne la cadence au mélangeur).
pub(super) trait Sortie: Send {
    fn ecrire(&mut self, bloc: &[f32]) -> Result<(), String>;
}

/// Pas de carte son : on attend le temps du bloc pour garder la cadence.
struct Silence {
    prochaine: Instant,
}

impl Sortie for Silence {
    fn ecrire(&mut self, bloc: &[f32]) -> Result<(), String> {
        self.prochaine += Duration::from_secs_f64((bloc.len() / 2) as f64 / TAUX as f64);
        let maintenant = Instant::now();
        if self.prochaine > maintenant {
            std::thread::sleep(self.prochaine - maintenant);
        } else if maintenant - self.prochaine > Duration::from_millis(100) {
            self.prochaine = maintenant;
        }
        Ok(())
    }
}

fn ouvrir_sortie() -> (Box<dyn Sortie>, String) {
    let choix = std::env::var("FARI_SON").unwrap_or_default().to_lowercase();
    if matches!(choix.as_str(), "silencieux" | "silence" | "aucun" | "0" | "non") {
        return (Box::new(Silence { prochaine: Instant::now() }), "silencieuse (FARI_SON)".into());
    }
    let mut erreurs = Vec::new();
    if choix != "alsa" {
        match super::son_pulse::Pulse::ouvrir() {
            Ok(p) => return (Box::new(p), "PulseAudio".into()),
            Err(e) => erreurs.push(format!("PulseAudio : {e}")),
        }
    }
    match super::son_alsa::Alsa::ouvrir() {
        Ok(a) => {
            let nom = a.nom.clone();
            return (Box::new(a), nom);
        }
        Err(e) => erreurs.push(format!("ALSA : {e}")),
    }
    let raison = erreurs.join(" ; ");
    eprintln!("Fari (son) : aucune sortie audio ({raison}) — les sons sont joués en silence.");
    (Box::new(Silence { prochaine: Instant::now() }), format!("silencieuse ({raison})"))
}

/// Fil du mélangeur : ouvre la sortie quand il y a du son, la ferme après
/// 3 s de silence (la carte son reste libre pour les autres programmes).
fn fil_melangeur() {
    let p = partage();
    let mut bloc = vec![0.0f32; BLOC * 2];
    loop {
        {
            let mut m = verrou();
            while m.voix.is_empty() {
                m = p.reveil.wait(m).unwrap_or_else(|e| e.into_inner());
            }
        }
        let (mut sortie, nom) = ouvrir_sortie();
        verrou().sortie = nom;
        let mut inactif_depuis: Option<Instant> = None;
        loop {
            let vide = {
                let mut m = verrou();
                m.melanger(&mut bloc);
                m.voix.iter().all(|v| v.pause)
            };
            if let Err(e) = sortie.ecrire(&bloc) {
                eprintln!("Fari (son) : {e} — passage en silence.");
                sortie = Box::new(Silence { prochaine: Instant::now() });
                verrou().sortie = format!("silencieuse ({e})");
            }
            if vide {
                let debut = *inactif_depuis.get_or_insert_with(Instant::now);
                if debut.elapsed() > Duration::from_secs(3) && verrou().voix.is_empty() {
                    break;
                }
            } else {
                inactif_depuis = None;
            }
        }
        drop(sortie);
    }
}

fn demarrer_fil(m: &mut Melangeur) {
    if !m.fil_lance {
        m.fil_lance = true;
        std::thread::Builder::new().name("fari-son".into()).spawn(fil_melangeur).expect("fil du son");
    }
}

// ─── Décodage et rééchantillonnage ───────────────────────────────────────

/// Rééchantillonneur linéaire stéréo à état (fonctionne par blocs).
pub(super) struct Reech {
    pas: f64,
    pos: f64,
    prec: [f32; 2],
    pret: bool,
}

impl Reech {
    fn new(taux_source: u32) -> Self {
        Reech::entre(taux_source, TAUX)
    }

    /// De la fréquence `de` vers la fréquence `vers`.
    pub(super) fn entre(de: u32, vers: u32) -> Self {
        Reech { pas: de as f64 / vers as f64, pos: 1.0, prec: [0.0; 2], pret: false }
    }

    pub(super) fn traiter(&mut self, entree: &[f32], sortie: &mut Vec<f32>) {
        let n = entree.len() / 2;
        if n == 0 {
            return;
        }
        if (self.pas - 1.0).abs() < 1e-9 {
            sortie.extend_from_slice(entree);
            return;
        }
        if !self.pret {
            self.prec = [entree[0], entree[1]];
            self.pret = true;
        }
        loop {
            let g = self.pos.floor() as isize - 1;
            if g + 1 >= n as isize {
                break;
            }
            let t = (self.pos - self.pos.floor()) as f32;
            let a = if g < 0 { self.prec } else { [entree[2 * g as usize], entree[2 * g as usize + 1]] };
            let j = (g + 1) as usize;
            let b = [entree[2 * j], entree[2 * j + 1]];
            sortie.push(a[0] + (b[0] - a[0]) * t);
            sortie.push(a[1] + (b[1] - a[1]) * t);
            self.pos += self.pas;
        }
        self.prec = [entree[2 * n - 2], entree[2 * n - 1]];
        self.pos -= n as f64;
    }
}

/// Entrelacé à `canaux` canaux → stéréo (mono dupliqué, au-delà de 2 : les deux premiers).
fn vers_stereo(e: &[f32], canaux: usize, sortie: &mut Vec<f32>) {
    match canaux {
        0 => {}
        1 => {
            for &x in e {
                sortie.push(x);
                sortie.push(x);
            }
        }
        2 => sortie.extend_from_slice(e),
        c => {
            for f in e.chunks_exact(c) {
                sortie.push(f[0]);
                sortie.push(f[1]);
            }
        }
    }
}

/// Décode un fichier son, bloc par bloc, en stéréo 48 kHz. `rendre` renvoie
/// `false` pour arrêter.
fn decoder(chemin: &str, rendre: &mut dyn FnMut(Vec<f32>) -> bool) -> Result<(), String> {
    use symphonia::core::codecs::audio::AudioDecoderOptions;
    use symphonia::core::errors::Error;
    use symphonia::core::formats::probe::Hint;
    use symphonia::core::formats::{FormatOptions, TrackType};
    use symphonia::core::io::MediaSourceStream;
    use symphonia::core::meta::MetadataOptions;

    let fichier = std::fs::File::open(crate::paquet::chemin(chemin).as_ref()).map_err(|e| format!("impossible d'ouvrir « {chemin} » : {e}"))?;
    let mss = MediaSourceStream::new(Box::new(fichier), Default::default());
    let mut indice = Hint::new();
    if let Some(ext) = std::path::Path::new(chemin).extension().and_then(|e| e.to_str()) {
        indice.with_extension(ext);
    }
    let mut format = symphonia::default::get_probe()
        .probe(&indice, mss, FormatOptions::default(), MetadataOptions::default())
        .map_err(|e| format!("« {chemin} » : format non reconnu ({e}) — formats lus : wav, mp3, ogg (vorbis), flac"))?;
    let piste = format.default_track(TrackType::Audio).ok_or_else(|| format!("« {chemin} » : aucune piste audio"))?;
    let id_piste = piste.id;
    let params = piste.codec_params.as_ref().and_then(|p| p.audio()).ok_or_else(|| format!("« {chemin} » : piste audio illisible"))?;
    let mut dec = symphonia::default::get_codecs()
        .make_audio_decoder(params, &AudioDecoderOptions::default())
        .map_err(|e| format!("« {chemin} » : codec non pris en charge ({e})"))?;
    let mut reech: Option<Reech> = None;
    let mut brut: Vec<f32> = Vec::new();
    let mut stereo: Vec<f32> = Vec::new();
    loop {
        let paquet = match format.next_packet() {
            Ok(Some(p)) => p,
            Ok(None) => break,
            Err(Error::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(e) => return Err(format!("« {chemin} » : lecture interrompue ({e})")),
        };
        if paquet.track_id != id_piste {
            continue;
        }
        let tampon = match dec.decode(&paquet) {
            Ok(t) => t,
            Err(Error::DecodeError(_)) => continue,
            Err(e) => return Err(format!("« {chemin} » : décodage interrompu ({e})")),
        };
        let canaux = tampon.spec().channels().count();
        let taux = tampon.spec().rate();
        brut.resize(tampon.samples_interleaved(), 0.0);
        tampon.copy_to_slice_interleaved(&mut brut);
        stereo.clear();
        vers_stereo(&brut, canaux, &mut stereo);
        let r = reech.get_or_insert_with(|| Reech::new(taux));
        let mut sortie = Vec::with_capacity(stereo.len() + 8);
        r.traiter(&stereo, &mut sortie);
        if !sortie.is_empty() && !rendre(sortie) {
            return Ok(());
        }
    }
    Ok(())
}

fn charger(chemin: &str) -> Result<Vec<f32>, String> {
    let mut tout = Vec::new();
    decoder(chemin, &mut |b| {
        tout.extend_from_slice(&b);
        true
    })?;
    Ok(tout)
}

/// Lance le décodage en flux d'un fichier (en boucle si demandé).
fn flux(chemin: &str, boucle: bool) -> Result<Flux, String> {
    // Vérifie tout de suite que le fichier se lit (erreur claire dans le script).
    decoder(chemin, &mut |_| false)?;
    let (tx, rx) = sync_channel::<Vec<f32>>(64);
    let arret = Arc::new(AtomicBool::new(false));
    let a = arret.clone();
    let chemin = chemin.to_string();
    std::thread::Builder::new()
        .name("fari-musique".into())
        .spawn(move || loop {
            let mut envoye = false;
            let r = decoder(&chemin, &mut |b| {
                envoye = true;
                !a.load(Ordering::Relaxed) && tx.send(b).is_ok()
            });
            if r.is_err() || !boucle || !envoye || a.load(Ordering::Relaxed) {
                break;
            }
        })
        .map_err(|e| e.to_string())?;
    Ok(Flux { blocs: rx, tampon: Vec::new(), fini: false, arret })
}

// ─── Synthé (façon sfxr) ─────────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq, Debug)]
enum Onde {
    Carre,
    Sinus,
    Triangle,
    Scie,
    Bruit,
}

#[derive(Clone, Debug)]
struct Synthe {
    onde: Onde,
    freq: f64,
    freq_fin: f64,
    duree: f64,
    attaque: f64,
    declin: f64,
    volume: f64,
    cycle: f64,
    vibrato: f64,
    vibrato_ampleur: f64,
    arpege: f64,
    arpege_temps: f64,
    filtre: f64,
}

impl Default for Synthe {
    fn default() -> Self {
        Synthe { onde: Onde::Carre, freq: 440.0, freq_fin: 440.0, duree: 0.2, attaque: 0.005, declin: 0.1, volume: 0.5, cycle: 0.5, vibrato: 0.0, vibrato_ampleur: 0.0, arpege: 1.0, arpege_temps: 0.0, filtre: 0.0 }
    }
}

fn preset(nom: &str) -> Option<Synthe> {
    let d = Synthe::default();
    Some(match nom {
        "saut" | "sauter" | "jump" => Synthe { freq: 260.0, freq_fin: 640.0, duree: 0.22, declin: 0.14, volume: 0.45, ..d },
        "piece" | "pieces" | "coin" | "argent" => Synthe { freq: 988.0, freq_fin: 988.0, duree: 0.32, declin: 0.24, arpege: 1.335, arpege_temps: 0.07, volume: 0.4, ..d },
        "explosion" | "boum" => Synthe { onde: Onde::Bruit, freq: 1200.0, freq_fin: 50.0, duree: 0.8, declin: 0.7, volume: 0.7, filtre: 2500.0, ..d },
        "tir" | "laser" | "shoot" => Synthe { onde: Onde::Scie, freq: 1500.0, freq_fin: 160.0, duree: 0.18, declin: 0.14, volume: 0.35, ..d },
        "degat" | "degats" | "touche" | "blessure" | "hit" => Synthe { freq: 240.0, freq_fin: 60.0, duree: 0.25, declin: 0.2, vibrato: 35.0, vibrato_ampleur: 0.35, volume: 0.5, cycle: 0.3, ..d },
        "bonus" | "amelioration" | "powerup" => Synthe { onde: Onde::Triangle, freq: 330.0, freq_fin: 990.0, duree: 0.5, declin: 0.25, vibrato: 14.0, vibrato_ampleur: 0.12, volume: 0.6, ..d },
        "clic" | "click" => Synthe { freq: 1300.0, freq_fin: 1100.0, duree: 0.03, declin: 0.025, volume: 0.35, ..d },
        "bip" | "beep" => Synthe { onde: Onde::Sinus, freq: 880.0, freq_fin: 880.0, duree: 0.12, declin: 0.05, volume: 0.5, ..d },
        "echec" | "perdu" | "defaite" | "game_over" => Synthe { freq: 440.0, freq_fin: 100.0, duree: 0.7, declin: 0.4, vibrato: 7.0, vibrato_ampleur: 0.06, volume: 0.45, ..d },
        "victoire" | "gagne" | "reussite" => Synthe { onde: Onde::Triangle, freq: 523.0, freq_fin: 523.0, duree: 0.6, declin: 0.3, arpege: 1.5, arpege_temps: 0.15, volume: 0.6, ..d },
        "pas" | "step" => Synthe { onde: Onde::Bruit, freq: 400.0, freq_fin: 200.0, duree: 0.07, declin: 0.06, volume: 0.35, filtre: 1800.0, ..d },
        "rebond" | "choc" | "bounce" => Synthe { onde: Onde::Sinus, freq: 220.0, freq_fin: 90.0, duree: 0.14, declin: 0.12, volume: 0.6, ..d },
        "selection" | "menu" | "select" => Synthe { onde: Onde::Carre, freq: 660.0, freq_fin: 660.0, duree: 0.08, declin: 0.05, arpege: 1.5, arpege_temps: 0.035, volume: 0.3, cycle: 0.25, ..d },
        _ => return None,
    })
}

const PRESETS: &str = "saut, piece, explosion, tir, degat, bonus, clic, bip, echec, victoire, pas, rebond, selection";

fn onde(nom: &str) -> Option<Onde> {
    Some(match nom {
        "carre" | "square" | "pulse" | "impulsion" => Onde::Carre,
        "sinus" | "sine" | "sinusoide" => Onde::Sinus,
        "triangle" => Onde::Triangle,
        "scie" | "dent_de_scie" | "saw" | "sawtooth" => Onde::Scie,
        "bruit" | "noise" => Onde::Bruit,
        _ => return None,
    })
}

/// Correction PolyBLEP : adoucit les sauts du carré et de la scie (moins de crissement).
fn polyblep(t: f64, dt: f64) -> f64 {
    if t < dt {
        let x = t / dt;
        x + x - x * x - 1.0
    } else if t > 1.0 - dt {
        let x = (t - 1.0) / dt;
        x * x + x + x + 1.0
    } else {
        0.0
    }
}

struct Hasard(u64);

impl Hasard {
    fn suivant(&mut self) -> f64 {
        // xorshift64* : reproductible avec une graine.
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545F4914F6CDD1D) >> 11) as f64 / (1u64 << 53) as f64
    }
}

fn synthetiser(s: &Synthe, graine: u64) -> Vec<f32> {
    let taux = TAUX as f64;
    let n = (s.duree.max(0.001) * taux) as usize;
    let mut sortie = Vec::with_capacity(n * 2);
    let mut phase = 0.0f64;
    let mut hasard = Hasard(graine.max(1));
    let mut bruit = hasard.suivant() * 2.0 - 1.0;
    let mut filtre = 0.0f64;
    let k_filtre = if s.filtre > 0.0 { 1.0 - (-2.0 * std::f64::consts::PI * s.filtre / taux).exp() } else { 1.0 };
    let declin = s.declin.clamp(0.0, s.duree);
    let attaque = s.attaque.clamp(0.0, s.duree - declin);
    for k in 0..n {
        let t = k as f64 / taux;
        let mut f = if s.freq_fin > 0.0 && s.freq > 0.0 { s.freq * (s.freq_fin / s.freq).powf(t / s.duree) } else { s.freq };
        if s.arpege_temps > 0.0 && t >= s.arpege_temps {
            f *= s.arpege;
        }
        if s.vibrato > 0.0 {
            f *= 1.0 + s.vibrato_ampleur * (2.0 * std::f64::consts::PI * s.vibrato * t).sin();
        }
        let dt = (f / taux).min(0.5);
        let ancienne = phase;
        phase = (phase + dt).fract();
        let x = match s.onde {
            Onde::Sinus => (2.0 * std::f64::consts::PI * phase).sin(),
            Onde::Triangle => 1.0 - 4.0 * (phase - 0.5).abs(),
            Onde::Scie => 2.0 * phase - 1.0 - polyblep(phase, dt),
            Onde::Carre => {
                let c = s.cycle.clamp(0.05, 0.95);
                let mut v = if phase < c { 1.0 } else { -1.0 };
                v += polyblep(phase, dt);
                v -= polyblep((phase - c).rem_euclid(1.0), dt);
                v
            }
            Onde::Bruit => {
                // Bruit « accordé » : nouvelle valeur à chaque période.
                if phase < ancienne {
                    bruit = hasard.suivant() * 2.0 - 1.0;
                }
                bruit
            }
        };
        filtre += (x - filtre) * k_filtre;
        let env = if t < attaque {
            t / attaque.max(1e-6)
        } else if t > s.duree - declin {
            let u = ((s.duree - t) / declin.max(1e-6)).clamp(0.0, 1.0);
            u * u
        } else {
            1.0
        };
        let v = (filtre * env * s.volume) as f32;
        sortie.push(v);
        sortie.push(v);
    }
    sortie
}

/// Fréquence d'une note : nombre (Hz), « la3 »/« do#4 »/« sib2 » (noms
/// français, la3 = 440 Hz) ou « A4 »/« C#5 » (notation anglaise, A4 = 440 Hz).
fn frequence_note(v: &Value) -> Option<f64> {
    if let Some(x) = v.to_number() {
        return Some(x);
    }
    let brut = v.to_display();
    let s = super::couleur::normaliser_nom(&brut);
    let s = s.trim();
    let noms_fr = [("do", 0), ("re", 2), ("mi", 4), ("fa", 5), ("sol", 7), ("la", 9), ("si", 11)];
    let noms_en = [("c", 0), ("d", 2), ("e", 4), ("f", 5), ("g", 7), ("a", 9), ("b", 11)];
    let (base, reste, francais) = if let Some((n, d)) = noms_fr.iter().find(|(n, _)| s.starts_with(n)) {
        (*d, &s[n.len()..], true)
    } else if let Some((n, d)) = noms_en.iter().find(|(n, _)| s.starts_with(n)) {
        (*d, &s[n.len()..], false)
    } else {
        return None;
    };
    let mut demi = base;
    let mut r = reste;
    loop {
        if let Some(x) = r.strip_prefix('#').or_else(|| r.strip_prefix("diese")).or_else(|| r.strip_prefix('♯')) {
            demi += 1;
            r = x;
        } else if let Some(x) = r.strip_prefix("bemol").or_else(|| r.strip_prefix('b')).or_else(|| r.strip_prefix('♭')) {
            demi -= 1;
            r = x;
        } else {
            break;
        }
    }
    let r = r.trim_start_matches('_');
    let octave: i32 = if r.is_empty() { if francais { 3 } else { 4 } } else { r.parse().ok()? };
    // MIDI : A4 (anglais) = la3 (français) = 69.
    let midi = 12 * (octave + if francais { 2 } else { 1 }) + demi;
    Some(440.0 * 2f64.powf((midi - 69) as f64 / 12.0))
}

fn synthe_depuis(args: &[Value], fonction: &str, line: usize) -> FariResult<(Synthe, u64)> {
    let (mut s, o) = match args.first() {
        Some(Value::Str(nom)) => {
            let n = super::couleur::normaliser_nom(nom);
            let s = preset(&n).ok_or_else(|| FariError::at(format!("{fonction} : effet « {nom} » inconnu — effets : {PRESETS} (ou un dict de réglages)."), line))?;
            (s, options(args, 1, fonction, line)?)
        }
        Some(Value::Dict(_)) => (Synthe::default(), options(args, 0, fonction, line)?),
        None | Some(Value::Null) => (Synthe::default(), options(args, 1, fonction, line)?),
        Some(v) => return Err(FariError::at(format!("{fonction} : nom d'effet ou dict de réglages attendu, reçu {}.", v.type_name()), line)),
    };
    if let Some(v) = opt(&o, &["onde", "forme"]) {
        let n = super::couleur::normaliser_nom(&v.to_display());
        s.onde = onde(&n).ok_or_else(|| FariError::at(format!("{fonction} : onde « {} » inconnue — carre, sinus, triangle, scie, bruit.", v.to_display()), line))?;
    }
    if let Some(v) = opt(&o, &["frequence", "note", "freq"]) {
        let f = frequence_note(v).ok_or_else(|| FariError::at(format!("{fonction} : note « {} » illisible.", v.to_display()), line))?;
        // Une fréquence de départ seule donne une note tenue.
        let rapport = s.freq_fin / s.freq;
        s.freq = f;
        s.freq_fin = if opt(&o, &["frequence_fin", "fin", "freq_fin"]).is_none() && args.first().is_some_and(|a| matches!(a, Value::Str(_))) { f * rapport } else { f };
    }
    if let Some(v) = opt(&o, &["frequence_fin", "fin", "freq_fin"]) {
        s.freq_fin = frequence_note(v).ok_or_else(|| FariError::at(format!("{fonction} : note de fin « {} » illisible.", v.to_display()), line))?;
    }
    s.duree = opt_nombre(&o, &["duree"], s.duree).clamp(0.001, 60.0);
    s.attaque = opt_nombre(&o, &["attaque"], s.attaque).max(0.0);
    s.declin = opt_nombre(&o, &["declin", "relachement", "fin_douce"], s.declin.min(s.duree)).max(0.0);
    s.volume = opt_nombre(&o, &["volume"], s.volume).clamp(0.0, 4.0);
    s.cycle = opt_nombre(&o, &["cycle", "rapport_cyclique"], s.cycle);
    s.vibrato = opt_nombre(&o, &["vibrato"], s.vibrato).max(0.0);
    s.vibrato_ampleur = opt_nombre(&o, &["vibrato_ampleur", "ampleur_vibrato"], if s.vibrato > 0.0 && s.vibrato_ampleur == 0.0 { 0.05 } else { s.vibrato_ampleur });
    s.arpege = opt_nombre(&o, &["arpege"], s.arpege);
    s.arpege_temps = opt_nombre(&o, &["arpege_temps", "temps_arpege"], if s.arpege != 1.0 && s.arpege_temps == 0.0 { s.duree / 3.0 } else { s.arpege_temps });
    s.filtre = opt_nombre(&o, &["filtre", "coupure"], s.filtre).max(0.0);
    let graine = opt_nombre(&o, &["graine"], 0.0) as u64;
    // `variation` (0–1) : chaque appel donne un son un peu différent.
    let variation = opt_nombre(&o, &["variation", "hasard"], 0.0).clamp(0.0, 1.0);
    let graine = if graine == 0 {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1)
    } else {
        graine
    };
    if variation > 0.0 {
        let mut h = Hasard(graine.wrapping_mul(0x9E3779B97F4A7C15).max(1));
        let mut v = |x: f64| x * (1.0 + variation * (h.suivant() * 2.0 - 1.0) * 0.5);
        s.freq = v(s.freq);
        s.freq_fin = v(s.freq_fin);
        s.duree = v(s.duree);
    }
    Ok((s, graine))
}

// ─── Sons rangés, voix, valeurs Fari ─────────────────────────────────────

// ─── Pour la musique (morceaux, instruments en direct) ───────────────────

/// Joue un son produit au fur et à mesure par `produire` (qui remplit un
/// bloc stéréo et rend `false` à la fin), calculé dans un fil à part avec
/// environ une seconde d'avance. Rend l'identifiant de la voix.
/// Remplit un bloc stéréo ; `false` : c'était le dernier.
pub(crate) type Producteur = Box<dyn FnMut(&mut Vec<f32>) -> bool + Send>;

pub(crate) fn jouer_produit(mut produire: Producteur, volume: f64, pan: f64) -> Result<u64, String> {
    UTILISE.store(true, Ordering::Relaxed);
    const TAILLE: usize = 1024;
    let (tx, rx) = sync_channel::<Vec<f32>>(48);
    let arret = Arc::new(AtomicBool::new(false));
    // Un peu d'avance avant de commencer : pas de trou au départ.
    let mut fini = false;
    for _ in 0..12 {
        let mut b = vec![0.0f32; TAILLE * 2];
        fini = !produire(&mut b);
        let _ = tx.send(b);
        if fini {
            break;
        }
    }
    if !fini {
        let a = arret.clone();
        std::thread::Builder::new()
            .name("fari-morceau".into())
            .spawn(move || loop {
                if a.load(Ordering::Relaxed) {
                    break;
                }
                let mut b = vec![0.0f32; TAILLE * 2];
                let encore = produire(&mut b);
                if tx.send(b).is_err() || !encore {
                    break;
                }
            })
            .map_err(|e| e.to_string())?;
    } else {
        drop(tx);
    }
    let mut o = indexmap::IndexMap::new();
    o.insert("volume".to_string(), Value::Float(volume));
    o.insert("pan".to_string(), Value::Float(pan));
    o.insert("boucle".to_string(), Value::Bool(false));
    let mut m = verrou();
    Ok(jouer(&mut m, 0, Source::Flux(Flux { blocs: rx, tampon: Vec::new(), fini: false, arret }), &o, false))
}

/// Joue un générateur (calculé dans le fil du son) ; rend l'identifiant.
pub(crate) fn jouer_generateur(g: Box<dyn Generateur>, volume: f64) -> u64 {
    UTILISE.store(true, Ordering::Relaxed);
    let mut o = indexmap::IndexMap::new();
    o.insert("volume".to_string(), Value::Float(volume));
    o.insert("boucle".to_string(), Value::Bool(false));
    let mut m = verrou();
    jouer(&mut m, 0, Source::Generateur { g, tampon: Vec::new(), i: 0, fini: false }, &o, false)
}

/// Volume général (0 à 4), après réglage s'il est donné.
pub(crate) fn volume_general(nouveau: Option<f32>) -> f32 {
    let mut m = verrou();
    if let Some(v) = nouveau {
        m.volume_general = v.clamp(0.0, 4.0);
    }
    m.volume_general
}

/// La voix `id` joue-t-elle encore ?
pub(crate) fn voix_en_cours(id: u64) -> bool {
    let m = verrou();
    m.voix.iter().any(|v| v.id == id && !v.finie && !v.retiree && !matches!(v.fondu, Some((_, _, true))))
}

/// Arrête la voix `id` (fondu en secondes).
pub(crate) fn arreter_voix(id: u64, fondu: f64) {
    let mut m = verrou();
    let v: Vec<usize> = (0..m.voix.len()).filter(|i| m.voix[*i].id == id).collect();
    arreter(&mut m, &v, fondu);
}

/// Range des échantillons (stéréo 48 kHz) comme un son de `son_charger`.
pub(crate) fn ranger_son(echantillons: Vec<f32>) -> Value {
    UTILISE.store(true, Ordering::Relaxed);
    ranger(echantillons)
}

/// Échantillons d'un son (dict « son ») : stéréo 48 kHz.
pub(crate) fn echantillons_son(v: &Value) -> Option<Arc<Vec<f32>>> {
    let id = id_son(v)?;
    verrou().clips.get(&id).cloned()
}

/// Décode un fichier audio en stéréo 48 kHz.
pub(crate) fn charger_fichier(chemin: &str) -> Result<Vec<f32>, String> {
    charger(chemin)
}

fn ranger(echantillons: Vec<f32>) -> Value {
    let duree = (echantillons.len() / 2) as f64 / TAUX as f64;
    let mut m = verrou();
    let id = m.nouvel_id();
    m.clips.insert(id, Arc::new(echantillons));
    dict(vec![("type", Value::Str("son".into())), ("id", Value::Int(id as i64)), ("duree", Value::Float(duree))])
}

fn id_son(v: &Value) -> Option<u64> {
    match v {
        Value::Dict(d) => {
            let d = d.0.verrou();
            if matches!(d.get("type"), Some(Value::Str(t)) if t == "son") {
                d.get("id").and_then(Value::to_number).map(|x| x as u64)
            } else {
                None
            }
        }
        _ => None,
    }
}

fn clip(v: &Value, fonction: &str, line: usize) -> FariResult<(u64, Arc<Vec<f32>>)> {
    let id = id_son(v).ok_or_else(|| FariError::at(format!("{fonction} : son attendu (résultat de son_charger ou son_synthe), reçu {}.", v.type_name()), line))?;
    let c = verrou().clips.get(&id).cloned().ok_or_else(|| FariError::at(format!("{fonction} : ce son a été libéré."), line))?;
    Ok((id, c))
}

/// Les voix visées : un numéro de voix, un son (toutes ses voix), ou rien (toutes).
fn viser(m: &mut Melangeur, v: Option<&Value>) -> Vec<usize> {
    match v {
        None | Some(Value::Null) => (0..m.voix.len()).filter(|i| !m.voix[*i].musique).collect(),
        Some(v) => {
            if let Some(s) = id_son(v) {
                (0..m.voix.len()).filter(|i| m.voix[*i].clip == s).collect()
            } else if let Some(n) = v.to_number() {
                (0..m.voix.len()).filter(|i| m.voix[*i].id == n as u64).collect()
            } else {
                Vec::new()
            }
        }
    }
}

fn jouer(m: &mut Melangeur, clip: u64, source: Source, o: &indexmap::IndexMap<String, Value>, musique: bool) -> u64 {
    let id = m.nouvel_id();
    let volume = opt_nombre(o, &["volume"], 1.0).clamp(0.0, 4.0) as f32;
    let fondu = opt_nombre(o, &["fondu", "fondu_entree"], 0.0);
    let debut = opt_nombre(o, &["debut", "position"], 0.0).max(0.0);
    let (gain, fondu) = if fondu > 0.0 { (0.0, Some((volume, volume / (fondu * TAUX as f64) as f32, false))) } else { (volume, None) };
    m.voix.push(Voix {
        id,
        clip,
        pos: if matches!(source, Source::Clip(_)) { debut * TAUX as f64 } else { 0.0 },
        source,
        vitesse: opt_nombre(o, &["vitesse", "hauteur"], 1.0).clamp(0.01, 16.0) as f32,
        volume: if fondu.is_some() { 0.0 } else { volume },
        gain,
        pan: opt_nombre(o, &["pan", "panoramique", "balance"], 0.0).clamp(-1.0, 1.0) as f32,
        boucle: opt_bool(o, &["boucle", "en_boucle"], musique),
        pause: false,
        musique,
        fondu,
        finie: false,
        retiree: false,
    });
    demarrer_fil(m);
    partage().reveil.notify_all();
    id
}

/// Arrête des voix, avec un fondu de `fondu` secondes (0 : quelques ms).
fn arreter(m: &mut Melangeur, indices: &[usize], fondu: f64) {
    for &i in indices {
        let v = &mut m.voix[i];
        let pas = -(v.volume.max(1e-3)) / ((fondu.max(0.005)) * TAUX as f64) as f32;
        v.fondu = Some((0.0, pas, true));
        v.pause = false;
    }
}

/// Écrit un WAV 16 bits stéréo 48 kHz.
pub fn ecrire_wav(chemin: &str, e: &[f32]) -> Result<(), String> {
    let mut o = Vec::with_capacity(44 + e.len() * 2);
    let donnees = (e.len() * 2) as u32;
    o.extend_from_slice(b"RIFF");
    o.extend_from_slice(&(36 + donnees).to_le_bytes());
    o.extend_from_slice(b"WAVEfmt ");
    o.extend_from_slice(&16u32.to_le_bytes());
    o.extend_from_slice(&1u16.to_le_bytes());
    o.extend_from_slice(&2u16.to_le_bytes());
    o.extend_from_slice(&TAUX.to_le_bytes());
    o.extend_from_slice(&(TAUX * 4).to_le_bytes());
    o.extend_from_slice(&4u16.to_le_bytes());
    o.extend_from_slice(&16u16.to_le_bytes());
    o.extend_from_slice(b"data");
    o.extend_from_slice(&donnees.to_le_bytes());
    for x in e {
        o.extend_from_slice(&((x.clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes());
    }
    std::fs::write(chemin, o).map_err(|err| format!("impossible d'écrire « {chemin} » : {err}"))
}

/// Fin du programme : laisse finir les bruitages en cours (5 s au plus),
/// puis écrit l'enregistrement demandé par `FARI_SON_ENREGISTRER`.
pub fn terminer() {
    if !UTILISE.load(Ordering::Relaxed) {
        return;
    }
    let p = partage();
    let debut = Instant::now();
    while debut.elapsed() < Duration::from_secs(5) {
        let reste = p.m.lock().map(|m| m.voix.iter().any(|v| !v.pause && !v.finie && v.duree_restante_bornee())).unwrap_or(false);
        if !reste {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let mut m = p.m.lock().unwrap_or_else(|e| e.into_inner());
    m.voix.clear();
    if let (Some(e), Ok(chemin)) = (m.enregistrement.take(), std::env::var("FARI_SON_ENREGISTRER")) {
        if let Err(err) = ecrire_wav(&chemin, &e) {
            eprintln!("Fari (son) : {err}");
        }
    }
}

/// Le script s'est-il servi du son ? (sinon, rien à faire en fin de programme)
static UTILISE: AtomicBool = AtomicBool::new(false);

pub fn appeler(nom: &str, args: &[Value], line: usize) -> FariResult<Value> {
    UTILISE.store(true, Ordering::Relaxed);
    let err = |m: String| FariError::at(format!("{nom} : {m}"), line);
    match nom {
        "son_charger" => {
            let chemin = super::texte_arg(args, 0, nom, line)?;
            Ok(ranger(charger(&chemin).map_err(err)?))
        }
        "son_synthe" => {
            let (s, graine) = synthe_depuis(args, nom, line)?;
            Ok(ranger(synthetiser(&s, graine)))
        }
        "son_note" => {
            // son_note(note, duree=0.3, onde="triangle" | options)
            let f = args.first().and_then(frequence_note).ok_or_else(|| err("note attendue : fréquence (440), « la3 », « do#4 » ou « A4 ».".into()))?;
            let duree = nombre_ou(args, 1, 0.3);
            let mut s = Synthe { onde: Onde::Triangle, freq: f, freq_fin: f, duree, attaque: 0.01, declin: (duree * 0.6).min(0.25), volume: 0.5, ..Synthe::default() };
            match args.get(2) {
                Some(Value::Str(o)) => s.onde = onde(&super::couleur::normaliser_nom(o)).ok_or_else(|| err(format!("onde « {o} » inconnue — carre, sinus, triangle, scie, bruit.")))?,
                Some(Value::Dict(_)) => {
                    let mut a = vec![Value::Null];
                    let mut d = options(args, 2, nom, line)?;
                    d.entry("frequence".into()).or_insert(Value::Float(f));
                    d.entry("duree".into()).or_insert(Value::Float(duree));
                    d.entry("onde".into()).or_insert(Value::Str("triangle".into()));
                    a.push(Value::Dict(crate::value::FariDict::nouveau(d)));
                    let (s2, g) = synthe_depuis(&a, nom, line)?;
                    return Ok(ranger(synthetiser(&s2, g)));
                }
                _ => {}
            }
            Ok(ranger(synthetiser(&s, 1)))
        }
        "son_melodie" => {
            // son_melodie(["do3", "mi3", "sol3:2", "-"], tempo=120, onde="carre" | options)
            let notes = match args.first() {
                Some(Value::List(l)) => l.0.verrou().clone(),
                Some(Value::Str(s)) => s.split_whitespace().map(|x| Value::Str(x.into())).collect(),
                _ => return Err(err("liste de notes attendue, ex. [\"do3\", \"mi3\", \"sol3:2\", \"-\"] ou \"do3 mi3 sol3:2 -\".".into())),
            };
            let tempo = nombre_ou(args, 1, 120.0).clamp(10.0, 1000.0);
            let noire = 60.0 / tempo;
            let o = match args.get(2) {
                Some(Value::Str(s)) => {
                    let mut m = indexmap::IndexMap::new();
                    m.insert("onde".to_string(), Value::Str(s.clone()));
                    m
                }
                _ => options(args, 2, nom, line)?,
            };
            let ond = match opt(&o, &["onde"]) {
                Some(v) => onde(&super::couleur::normaliser_nom(&v.to_display())).ok_or_else(|| err(format!("onde « {} » inconnue.", v.to_display())))?,
                None => Onde::Carre,
            };
            let volume = opt_nombre(&o, &["volume"], 0.4);
            let legato = opt_nombre(&o, &["legato", "liaison"], 0.9).clamp(0.05, 1.0);
            let mut tout: Vec<f32> = Vec::new();
            for n in &notes {
                let (note, longueur) = match n {
                    Value::Str(s) => match s.split_once(':') {
                        Some((a, b)) => (Value::Str(a.into()), b.trim().parse::<f64>().map_err(|_| err(format!("durée « {b} » illisible dans « {s} ».")))?),
                        None => (n.clone(), 1.0),
                    },
                    Value::List(l) => {
                        let l = l.0.verrou();
                        (l.first().cloned().unwrap_or(Value::Null), l.get(1).and_then(Value::to_number).unwrap_or(1.0))
                    }
                    v => (v.clone(), 1.0),
                };
                let duree = noire * longueur;
                let n_ech = (duree * TAUX as f64) as usize;
                let silence = matches!(&note, Value::Null) || matches!(&note, Value::Str(s) if s.trim().is_empty() || s.trim() == "-" || s.trim() == "_" || s.trim() == "silence");
                if silence {
                    tout.resize(tout.len() + n_ech * 2, 0.0);
                    continue;
                }
                let f = frequence_note(&note).ok_or_else(|| err(format!("note « {} » illisible.", note.to_display())))?;
                let joue = duree * legato;
                let s = Synthe { onde: ond, freq: f, freq_fin: f, duree: joue, attaque: 0.008, declin: (joue * 0.5).min(0.12), volume, cycle: 0.5, ..Synthe::default() };
                let mut e = synthetiser(&s, 7);
                e.resize(n_ech * 2, 0.0);
                tout.extend_from_slice(&e);
            }
            Ok(ranger(tout))
        }
        "son_depuis_echantillons" => {
            // son_depuis_echantillons(liste de -1..1, taux=48000) ; [g, d] pour la stéréo.
            let l = match args.first() {
                Some(Value::List(l)) => l.0.verrou().clone(),
                _ => return Err(err("liste d'échantillons (nombres entre -1 et 1) attendue.".into())),
            };
            let taux = nombre_ou(args, 1, TAUX as f64).clamp(1000.0, 384_000.0) as u32;
            let mut stereo = Vec::with_capacity(l.len() * 2);
            for x in &l {
                match x {
                    Value::List(p) => {
                        let p = p.0.verrou();
                        stereo.push(p.first().and_then(Value::to_number).unwrap_or(0.0) as f32);
                        stereo.push(p.get(1).and_then(Value::to_number).unwrap_or(0.0) as f32);
                    }
                    v => {
                        let a = v.to_number().unwrap_or(0.0) as f32;
                        stereo.push(a);
                        stereo.push(a);
                    }
                }
            }
            let mut r = Reech::new(taux);
            let mut sortie = Vec::new();
            r.traiter(&stereo, &mut sortie);
            Ok(ranger(sortie))
        }
        "son_echantillons" => {
            // Moyenne des deux canaux, à 48 000 échantillons par seconde.
            let (_, c) = clip(&args.first().cloned().unwrap_or(Value::Null), nom, line)?;
            Ok(liste(c.as_chunks::<2>().0.iter().map(|p| Value::Float(((p[0] + p[1]) * 0.5) as f64)).collect()))
        }
        "son_sauver" => {
            let (_, c) = clip(&args.first().cloned().unwrap_or(Value::Null), nom, line)?;
            let chemin = super::texte_arg(args, 1, nom, line)?;
            ecrire_wav(&chemin, &c).map_err(err)?;
            Ok(Value::Null)
        }
        "son_duree" => {
            let (_, c) = clip(&args.first().cloned().unwrap_or(Value::Null), nom, line)?;
            Ok(Value::Float((c.len() / 2) as f64 / TAUX as f64))
        }
        "son_liberer" => {
            if let Some(id) = args.first().and_then(id_son) {
                let mut m = verrou();
                m.clips.remove(&id);
                let v = viser(&mut m, args.first());
                arreter(&mut m, &v, 0.0);
            }
            Ok(Value::Null)
        }
        "son_jouer" => {
            let (id, c) = clip(&args.first().cloned().unwrap_or(Value::Null), nom, line)?;
            let o = match args.get(1) {
                // son_jouer(son, volume)
                Some(v) if v.to_number().is_some() => {
                    let mut m = indexmap::IndexMap::new();
                    m.insert("volume".to_string(), v.clone());
                    m
                }
                _ => options(args, 1, nom, line)?,
            };
            let mut m = verrou();
            let voix = jouer(&mut m, id, Source::Clip(c), &o, false);
            Ok(Value::Int(voix as i64))
        }
        "son_arreter" => {
            let fondu = nombre_ou(args, 1, 0.0);
            let mut m = verrou();
            let v = viser(&mut m, args.first());
            arreter(&mut m, &v, fondu);
            Ok(Value::Null)
        }
        "son_couper" => {
            // Tout, musique comprise, immédiatement.
            let mut m = verrou();
            let v: Vec<usize> = (0..m.voix.len()).collect();
            arreter(&mut m, &v, 0.0);
            Ok(Value::Null)
        }
        "son_pause" | "son_reprendre" => {
            let mut m = verrou();
            for i in viser(&mut m, args.first()) {
                m.voix[i].pause = nom == "son_pause";
            }
            partage().reveil.notify_all();
            Ok(Value::Null)
        }
        "son_en_cours" => {
            let mut m = verrou();
            let v = viser(&mut m, args.first());
            // Une voix dont l'arrêt est demandé (fondu de sortie) n'est plus « en cours ».
            Ok(Value::Bool(v.iter().any(|i| {
                let x = &m.voix[*i];
                !x.finie && !x.retiree && !matches!(x.fondu, Some((_, _, true)))
            })))
        }
        "son_volume" | "son_vitesse" | "son_pan" => {
            let x = super::nombre(args, 1, nom, line)?;
            let fondu = nombre_ou(args, 2, 0.0);
            let mut m = verrou();
            for i in viser(&mut m, args.first()) {
                let v = &mut m.voix[i];
                match nom {
                    "son_volume" => {
                        let c = x.clamp(0.0, 4.0) as f32;
                        if fondu > 0.0 {
                            v.fondu = Some((c, (c - v.volume) / (fondu * TAUX as f64) as f32, false));
                        } else {
                            v.volume = c;
                            v.fondu = None;
                        }
                    }
                    "son_vitesse" => v.vitesse = x.clamp(0.01, 16.0) as f32,
                    _ => v.pan = x.clamp(-1.0, 1.0) as f32,
                }
            }
            Ok(Value::Null)
        }
        "son_position" => {
            // son_position(voix) : secondes jouées ; son_position(voix, s) : y aller.
            let mut m = verrou();
            let v = viser(&mut m, args.first());
            let Some(&i) = v.first() else { return Ok(Value::Null) };
            if let Some(s) = args.get(1).and_then(Value::to_number) {
                if matches!(m.voix[i].source, Source::Clip(_)) {
                    m.voix[i].pos = s.max(0.0) * TAUX as f64;
                }
                return Ok(Value::Null);
            }
            Ok(Value::Float(m.voix[i].pos / TAUX as f64))
        }
        "son_attendre" => {
            // Bloque jusqu'à la fin des voix visées (pas les boucles), 60 s au plus.
            let debut = Instant::now();
            loop {
                let encore = {
                    let mut m = verrou();
                    // Sans argument : tout ce qui finira, musique comprise.
                    let v = match args.first() {
                        None | Some(Value::Null) => (0..m.voix.len()).collect(),
                        a => viser(&mut m, a),
                    };
                    v.iter().any(|i| !m.voix[*i].finie && !m.voix[*i].boucle && !m.voix[*i].pause)
                };
                if !encore || debut.elapsed() > Duration::from_secs(60) {
                    return Ok(Value::Null);
                }
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        "son_sortie" => {
            // Le fil du son ouvre la sortie au premier son : on lui laisse le temps.
            let debut = Instant::now();
            loop {
                let (nom, en_attente) = {
                    let m = verrou();
                    (m.sortie.clone(), m.fil_lance && !m.voix.is_empty() && m.sortie.starts_with("aucune"))
                };
                if !en_attente || debut.elapsed() > Duration::from_secs(2) {
                    return Ok(Value::Str(nom));
                }
                std::thread::sleep(Duration::from_millis(2));
            }
        }
        "volume_general" => {
            Ok(Value::Float(volume_general(args.first().and_then(Value::to_number).map(|v| v as f32)) as f64))
        }
        "musique_jouer" => {
            // musique_jouer(chemin | son, options {volume, boucle=vrai, fondu, fondu_croise})
            let o = options(args, 1, nom, line)?;
            let boucle = opt_bool(&o, &["boucle", "en_boucle"], true);
            let (clip_id, source) = match args.first() {
                Some(v) if id_son(v).is_some() => {
                    let (id, c) = clip(v, nom, line)?;
                    (id, Source::Clip(c))
                }
                Some(Value::Str(chemin)) => (0, Source::Flux(flux(chemin, boucle).map_err(err)?)),
                _ => return Err(err("chemin de fichier son ou son attendu.".into())),
            };
            let croise = opt_nombre(&o, &["fondu_croise", "fondu"], 0.0);
            let mut m = verrou();
            let anciennes: Vec<usize> = (0..m.voix.len()).filter(|i| m.voix[*i].musique).collect();
            arreter(&mut m, &anciennes, croise);
            let id = jouer(&mut m, clip_id, source, &o, true);
            Ok(Value::Int(id as i64))
        }
        "musique_arreter" | "musique_pause" | "musique_reprendre" | "musique_volume" | "musique_en_cours" => {
            let mut m = verrou();
            let v: Vec<usize> = (0..m.voix.len()).filter(|i| m.voix[*i].musique && !m.voix[*i].finie && m.voix[*i].fondu.is_none_or(|f| !f.2)).collect();
            match nom {
                "musique_arreter" => arreter(&mut m, &v, nombre_ou(args, 0, 0.0)),
                "musique_pause" | "musique_reprendre" => {
                    for i in v {
                        m.voix[i].pause = nom == "musique_pause";
                    }
                    partage().reveil.notify_all();
                }
                "musique_volume" => {
                    if let Some(x) = args.first().and_then(Value::to_number) {
                        m.volume_musique = x.clamp(0.0, 4.0) as f32;
                    }
                    return Ok(Value::Float(m.volume_musique as f64));
                }
                _ => return Ok(Value::Bool(v.iter().any(|i| !m.voix[*i].pause))),
            }
            Ok(Value::Null)
        }
        _ => Err(FariError::at(format!("Fonction '{nom}' inconnue."), line)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ailleurs que sous Linux : pas d'ALSA, et le message le dit.
    #[test]
    fn alsa_ailleurs_que_sous_linux() {
        use super::super::son_alsa_absent::{Alsa, AlsaCapture};
        for e in [Alsa::ouvrir().err().unwrap(), AlsaCapture::ouvrir().err().unwrap()] {
            assert!(e.starts_with("pas disponible sur ce système ("), "{e}");
        }
    }

    #[test]
    fn notes_francaises_et_anglaises() {
        let f = |s: &str| frequence_note(&Value::Str(s.into())).unwrap();
        assert!((f("la3") - 440.0).abs() < 1e-9);
        assert!((f("A4") - 440.0).abs() < 1e-9);
        assert!((f("do3") - 261.6256).abs() < 1e-3);
        assert!((f("C4") - 261.6256).abs() < 1e-3);
        assert!((f("do#3") - f("reb3")).abs() < 1e-9);
        assert!((f("sib2") - 233.0819).abs() < 1e-3);
        assert!((f("la4") - 880.0).abs() < 1e-9);
        assert!(frequence_note(&Value::Str("zz".into())).is_none());
    }

    #[test]
    fn reechantillonnage_conserve_la_duree() {
        // 1 s à 44,1 kHz → ~1 s à 48 kHz, par blocs irréguliers.
        let entree: Vec<f32> = (0..44_100).flat_map(|i| { let x = (i as f32 * 0.01).sin(); [x, x] }).collect();
        let mut r = Reech::new(44_100);
        let mut sortie = Vec::new();
        for bloc in entree.chunks(2 * 777) {
            r.traiter(bloc, &mut sortie);
        }
        let n = sortie.len() / 2;
        assert!((n as i64 - 48_000).abs() <= 2, "{n} images");
    }

    #[test]
    fn synthe_duree_et_amplitude() {
        for nom in PRESETS.split(", ") {
            let s = preset(nom).unwrap();
            let e = synthetiser(&s, 3);
            assert_eq!(e.len() / 2, (s.duree * TAUX as f64) as usize, "{nom}");
            assert!(e.iter().all(|x| x.abs() <= 1.5), "{nom} sature");
            assert!(e.iter().any(|x| x.abs() > 0.05), "{nom} muet");
        }
    }

    #[test]
    fn melange_fondu_et_fin() {
        let mut m = Melangeur { clips: HashMap::new(), voix: Vec::new(), prochain: 1, volume_general: 1.0, general: 1.0, volume_musique: 1.0, sortie: String::new(), enregistrement: None, fil_lance: true };
        let c = Arc::new(vec![0.5f32; BLOC * 2 * 3]);
        let o = indexmap::IndexMap::new();
        jouer(&mut m, 1, Source::Clip(c), &o, false);
        let mut b = vec![0.0; BLOC * 2];
        m.melanger(&mut b);
        assert!(b[BLOC * 2 - 1] > 0.45, "le gain rejoint le volume");
        m.melanger(&mut b);
        m.melanger(&mut b);
        m.melanger(&mut b);
        assert!(m.voix.is_empty(), "voix finie retirée");
    }
}
