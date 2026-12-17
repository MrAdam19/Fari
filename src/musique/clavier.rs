//! Le clavier de l'ordinateur comme instrument : une fenêtre avec un piano,
//! joué aux touches (par leur place : AZERTY, QWERTY ou QWERTZ), à la
//! souris, ou au clavier MIDI branché. Ce qui est joué est enregistré et
//! rendu en morceau à la fermeture.
//!
//! Rangée du bas (Z S X D C V G B H N J M , L . ; / en QWERTY) : une
//! octave et demie depuis le do de base ; rangée du haut (Q 2 W 3 E R 5 T
//! 6 Y 7 U I 9 O 0 P [ = ]) : l'octave au-dessus.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use egui::{Color32, Key, Pos2, Rect, Vec2};

use super::api::{opt, opt_nombre, options, verifier_options};
use super::direct::Direct;
use super::hauteur::Hauteur;
use super::midi_entree::{self, EntreeMidi};
use super::morceau::Morceau;
use super::synthe::instrument::Instrument;
use super::valeur::*;
use super::volume::{self, CurseurVolume};
use super::{Api, Quand};
use crate::error::FariResult;
use crate::interpreter::Interpreter;
use crate::jeu::dessin::{Cmd, Style};
use crate::value::{Value, Verrou};

pub(crate) const TABLE: &[(&[&str], Api, Quand)] = &[(&["piano", "clavier_piano", "jouer_au_clavier"], piano_f, Quand::Toujours)];

/// Rangée du bas : demi-tons au-dessus du do de base.
const BAS: [Key; 17] = [
    Key::Z, Key::S, Key::X, Key::D, Key::C, Key::V, Key::G, Key::B, Key::H, Key::N, Key::J, Key::M, Key::Comma, Key::L, Key::Period, Key::Semicolon, Key::Slash,
];
/// Rangée du haut : à partir de l'octave au-dessus.
const HAUT: [Key; 20] = [
    Key::Q, Key::Num2, Key::W, Key::Num3, Key::E, Key::R, Key::Num5, Key::T, Key::Num6, Key::Y, Key::Num7, Key::U, Key::I, Key::Num9, Key::O, Key::Num0, Key::P, Key::OpenBracket, Key::Equals, Key::CloseBracket,
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Disposition {
    Qwerty,
    Azerty,
    Qwertz,
}

impl Disposition {
    fn depuis_nom(n: &str) -> Option<Disposition> {
        match n.to_lowercase().as_str() {
            "qwerty" | "us" | "en" => Some(Disposition::Qwerty),
            "azerty" | "fr" | "be" => Some(Disposition::Azerty),
            "qwertz" | "de" | "ch" => Some(Disposition::Qwertz),
            _ => None,
        }
    }

    /// Ce qui est écrit sur la touche à cette place.
    fn etiquette(self, k: Key) -> &'static str {
        use Disposition::*;
        match (self, k) {
            (Azerty, Key::Z) => "W",
            (Azerty, Key::M) => ",",
            (Azerty, Key::Comma) => ";",
            (Azerty, Key::Period) => ":",
            (Azerty, Key::Semicolon) => "M",
            (Azerty, Key::Slash) => "!",
            (Azerty, Key::Q) => "A",
            (Azerty, Key::W) => "Z",
            (Azerty, Key::Num2) => "é",
            (Azerty, Key::Num3) => "\"",
            (Azerty, Key::Num5) => "(",
            (Azerty, Key::Num6) => "-",
            (Azerty, Key::Num7) => "è",
            (Azerty, Key::Num9) => "ç",
            (Azerty, Key::Num0) => "à",
            (Azerty, Key::OpenBracket) => "^",
            (Azerty, Key::CloseBracket) => "$",
            (Qwertz, Key::Z) => "Y",
            (Qwertz, Key::Y) => "Z",
            (Qwertz, Key::Semicolon) => "Ö",
            (Qwertz, Key::Slash) => "-",
            (Qwertz, Key::OpenBracket) => "Ü",
            (Qwertz, Key::Equals) => "´",
            (Qwertz, Key::CloseBracket) => "+",
            (_, Key::Comma) => ",",
            (_, Key::Period) => ".",
            (_, Key::Semicolon) => ";",
            (_, Key::Slash) => "/",
            (_, Key::OpenBracket) => "[",
            (_, Key::Equals) => "=",
            (_, Key::CloseBracket) => "]",
            (_, k) => k.name(),
        }
    }

    /// Devine la disposition d'après une lettre tapée (place → lettre écrite).
    fn devinee(physique: Key, logique: Key) -> Option<Disposition> {
        match (physique, logique) {
            (Key::Q, Key::A) | (Key::A, Key::Q) | (Key::W, Key::Z) | (Key::Z, Key::W) => Some(Disposition::Azerty),
            (Key::Z, Key::Y) | (Key::Y, Key::Z) => Some(Disposition::Qwertz),
            (p, l) if p == l && matches!(p, Key::Q | Key::W | Key::Z | Key::Y | Key::A) => Some(Disposition::Qwerty),
            _ => None,
        }
    }
}

pub struct OptionsPiano {
    pub instrument: Arc<Instrument>,
    /// Octave (scientifique) du do de la rangée du bas : 3 = do2 français.
    pub octave: i32,
    pub volume: f64,
    pub force: f32,
    pub tempo: f64,
    /// `None` : pas de MIDI ; `Some(None)` : le premier clavier branché.
    pub midi: Option<Option<String>>,
    pub disposition: Option<Disposition>,
    pub anglais: bool,
}

fn piano_f(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let o = options(a, a.iter().position(|v| matches!(v, Value::Dict(_))).unwrap_or(a.len()));
    verifier_options(&o, "piano", &[&[&["instrument"], &["octave"], &["volume"], &["force"], &["tempo"], &["disposition", "clavier"], &["midi"]]])?;
    let instrument = match a.first() {
        Some(Value::Dict(_)) | None => match opt(&o, &["instrument"]) {
            Some(i) => instrument_arg(i, "piano")?,
            None => super::synthe::instrument::defaut(),
        },
        Some(x) => instrument_arg(x, "piano")?,
    };
    let disposition = match opt(&o, &["disposition", "clavier"]) {
        Some(v) => Some(Disposition::depuis_nom(&v.to_display()).ok_or_else(|| err("piano : disposition « azerty », « qwerty » ou « qwertz »"))?),
        None => None,
    };
    let midi = match opt(&o, &["midi"]) {
        Some(Value::Bool(false)) | Some(Value::Null) => None,
        Some(Value::Bool(true)) | None => Some(None),
        Some(v) => Some(Some(v.to_display())),
    };
    let po = OptionsPiano {
        instrument,
        // « octave » à la française : 2 = do2 (scientifique C3).
        octave: opt(&o, &["octave"]).and_then(Value::to_int).map(|x| x as i32 + 1).unwrap_or(3).clamp(0, 7),
        volume: opt_nombre(&o, &["volume"], 1.0).clamp(0.0, 4.0),
        force: opt_nombre(&o, &["force"], 0.75).clamp(0.05, 1.0) as f32,
        tempo: opt_nombre(&o, &["tempo"], 120.0).clamp(1.0, 2000.0),
        midi,
        disposition,
        anglais: super::reglages::anglais(),
    };
    Ok(match piano(po).map_err(|e| err(format!("piano : {e}")))? {
        Some(m) => morceau_v(m),
        None => Value::Null,
    })
}

/// Le clavier MIDI, lu par un fil qui joue directement l'instrument.
struct FilMidi {
    arret: Arc<AtomicBool>,
    fil: Option<std::thread::JoinHandle<()>>,
    etat: Arc<Mutex<String>>,
}

impl FilMidi {
    fn lancer(choix: Option<String>, d: Arc<Direct>) -> Option<FilMidi> {
        let mut entree = match EntreeMidi::ouvrir(choix.as_deref()) {
            Ok(e) => e,
            // Pas de clavier : rien à signaler, sauf s'il a été demandé.
            Err(e) => {
                return choix.map(|_| FilMidi { arret: Arc::new(AtomicBool::new(true)), fil: None, etat: Arc::new(Mutex::new(format!("MIDI : {e}"))) });
            }
        };
        let etat = Arc::new(Mutex::new(format!("MIDI : {}", entree.nom)));
        let arret = Arc::new(AtomicBool::new(false));
        let (a, e2) = (arret.clone(), etat.clone());
        let fil = std::thread::Builder::new()
            .name("fari-midi".into())
            .spawn(move || {
                while !a.load(Ordering::Relaxed) {
                    match entree.lire(20) {
                        Ok(evs) => {
                            for e in &evs {
                                midi_entree::appliquer(&d, e, None);
                            }
                        }
                        Err(err) => {
                            *e2.verrou() = format!("MIDI : {err}");
                            break;
                        }
                    }
                }
            })
            .ok();
        Some(FilMidi { arret, fil, etat })
    }
}

impl Drop for FilMidi {
    fn drop(&mut self) {
        self.arret.store(true, Ordering::Relaxed);
        if let Some(f) = self.fil.take() {
            f.join().ok();
        }
    }
}

fn est_noire(midi: i32) -> bool {
    matches!(midi.rem_euclid(12), 1 | 3 | 6 | 8 | 10)
}

/// Géométrie du clavier affiché : touches de `bas` à `haut` (MIDI).
pub struct Clavier {
    bas: i32,
    haut: i32,
    zone: Rect,
}

impl Clavier {
    fn blanches(&self) -> i32 {
        (self.bas..=self.haut).filter(|m| !est_noire(*m)).count() as i32
    }

    fn largeur_blanche(&self) -> f32 {
        self.zone.width() / self.blanches() as f32
    }

    /// Rectangle de la touche.
    fn touche(&self, midi: i32) -> Rect {
        let lb = self.largeur_blanche();
        let rang = (self.bas..midi).filter(|m| !est_noire(*m)).count() as f32;
        if est_noire(midi) {
            let x = self.zone.left() + rang * lb;
            Rect::from_min_size(Pos2::new(x - lb * 0.31, self.zone.top()), Vec2::new(lb * 0.62, self.zone.height() * 0.62))
        } else {
            Rect::from_min_size(Pos2::new(self.zone.left() + rang * lb, self.zone.top()), Vec2::new(lb, self.zone.height()))
        }
    }

    /// La touche sous la souris (les noires d'abord).
    fn sous(&self, p: Pos2) -> Option<i32> {
        if !self.zone.contains(p) {
            return None;
        }
        (self.bas..=self.haut).filter(|m| est_noire(*m)).find(|m| self.touche(*m).contains(p)).or_else(|| (self.bas..=self.haut).filter(|m| !est_noire(*m)).find(|m| self.touche(*m).contains(p)))
    }
}

fn texte(cmds: &mut Vec<Cmd>, pos: Pos2, t: impl Into<String>, taille: f32, couleur: Color32, ancre: Vec2) {
    cmds.push(Cmd::Texte { pos, texte: t.into(), taille, couleur, angle: 0.0, ancre, police: None, largeur_max: None });
}

fn rect(cmds: &mut Vec<Cmd>, r: Rect, arrondi: f32, c: Color32) {
    cmds.push(Cmd::Rect { rect: r, arrondi, angle: 0.0, style: Style::plein(c) });
}

/// Hauteur du curseur de volume dans l'en-tête.
const Y_VOLUME: f32 = 42.0;

/// État de la fenêtre du piano.
pub struct Piano {
    pub o: OptionsPiano,
    direct: Arc<Direct>,
    /// Touche du clavier → note jouée (pour relâcher la bonne).
    tenues: HashMap<Key, i32>,
    souris: Option<i32>,
    bouton: bool,
    pedale: bool,
    disposition: Disposition,
    devinee: bool,
    midi: Option<FilMidi>,
    notes_jouees: usize,
    volume: CurseurVolume,
}

impl Piano {
    pub fn new(o: OptionsPiano) -> Piano {
        let direct = Direct::new(o.instrument.clone(), o.volume);
        let midi = o.midi.clone().and_then(|c| FilMidi::lancer(c, direct.clone()));
        let disposition = o.disposition.unwrap_or(Disposition::Qwerty);
        let devinee = o.disposition.is_some();
        Piano { o, direct, tenues: HashMap::new(), souris: None, bouton: false, pedale: false, disposition, devinee, midi, notes_jouees: 0, volume: CurseurVolume::default() }
    }

    fn base(&self) -> i32 {
        12 * (self.o.octave + 1)
    }

    fn note_de(&self, k: Key) -> Option<i32> {
        BAS.iter().position(|x| *x == k).map(|i| i as i32).or_else(|| HAUT.iter().position(|x| *x == k).map(|i| i as i32 + 12)).map(|d| self.base() + d)
    }

    fn appuyer(&mut self, midi: i32) {
        if (0..=127).contains(&midi) {
            self.direct.appuyer(Hauteur::depuis_midi_usuel(midi), self.o.force);
            self.notes_jouees += 1;
        }
    }

    fn relacher(&mut self, midi: i32) {
        if (0..=127).contains(&midi) {
            self.direct.relacher(Hauteur::depuis_midi_usuel(midi));
        }
    }

    /// Traite les événements ; `false` pour fermer.
    pub fn evenements(&mut self, evenements: &[egui::Event], clavier: &Clavier) -> bool {
        let rail = volume::rail(clavier.zone.right(), Y_VOLUME);
        for e in evenements {
            if self.volume.evenement(e, rail) {
                continue;
            }
            match e {
                egui::Event::MouseWheel { delta, .. } if delta.y != 0.0 => volume::cran(delta.y > 0.0),
                egui::Event::Key { key, physical_key, pressed, repeat, modifiers } => {
                    let place = physical_key.unwrap_or(*key);
                    if !self.devinee {
                        if let Some(d) = Disposition::devinee(place, *key) {
                            self.disposition = d;
                            self.devinee = true;
                        }
                    }
                    if *repeat || modifiers.ctrl || modifiers.command || modifiers.alt {
                        continue;
                    }
                    if *pressed {
                        match place {
                            Key::Escape => return false,
                            Key::ArrowLeft => self.o.octave = (self.o.octave - 1).max(0),
                            Key::ArrowRight => self.o.octave = (self.o.octave + 1).min(7),
                            Key::ArrowUp => self.o.force = (self.o.force + 0.1).min(1.0),
                            Key::ArrowDown => self.o.force = (self.o.force - 0.1).max(0.1),
                            Key::Space => {
                                self.pedale = true;
                                self.direct.pedale(true);
                            }
                            Key::Enter => {
                                self.direct.tout_relacher();
                                self.direct.effacer();
                                self.notes_jouees = 0;
                            }
                            k => {
                                if let Some(m) = self.note_de(k) {
                                    if let Some(ancienne) = self.tenues.insert(k, m) {
                                        self.relacher(ancienne);
                                    }
                                    self.appuyer(m);
                                }
                            }
                        }
                    } else if place == Key::Space {
                        self.pedale = false;
                        self.direct.pedale(false);
                    } else if let Some(m) = self.tenues.remove(&place) {
                        self.relacher(m);
                    }
                }
                egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, .. } => {
                    if *pressed {
                        self.bouton = true;
                        if let Some(m) = clavier.sous(*pos) {
                            self.souris = Some(m);
                            self.appuyer(m);
                        }
                    } else {
                        self.bouton = false;
                        if let Some(m) = self.souris.take() {
                            self.relacher(m);
                        }
                    }
                }
                egui::Event::PointerMoved(p) if self.bouton => {
                    let m = clavier.sous(*p);
                    if m != self.souris {
                        if let Some(a) = self.souris.take() {
                            self.relacher(a);
                        }
                        if let Some(n) = m {
                            self.appuyer(n);
                        }
                        self.souris = m;
                    }
                }
                egui::Event::PointerGone if self.bouton => {
                    self.bouton = false;
                    if let Some(m) = self.souris.take() {
                        self.relacher(m);
                    }
                }
                egui::Event::WindowFocused(false) => {
                    // Les touches relâchées hors de la fenêtre ne nous parviennent pas.
                    for (_, m) in std::mem::take(&mut self.tenues) {
                        self.relacher(m);
                    }
                    if let Some(m) = self.souris.take() {
                        self.relacher(m);
                    }
                    self.bouton = false;
                    if self.pedale {
                        self.pedale = false;
                        self.direct.pedale(false);
                    }
                }
                _ => {}
            }
        }
        true
    }

    /// Le clavier affiché pour une fenêtre de cette taille.
    fn clavier(&self, taille: Vec2) -> Clavier {
        let bas = self.base();
        let haut = self.base() + 36;
        Clavier { bas, haut, zone: Rect::from_min_max(Pos2::new(16.0, 96.0), Pos2::new(taille.x - 16.0, (taille.y - 40.0).max(160.0))) }
    }

    pub fn dessiner(&self, taille: Vec2) -> Vec<Cmd> {
        let fond = Color32::from_rgb(28, 30, 36);
        let mut cmds = vec![Cmd::Effacer(fond)];
        let gris = Color32::from_gray(150);
        let clair = Color32::from_gray(230);
        let w = taille.x;
        let enfoncees: Vec<i32> = self.direct.enfoncees().iter().map(|h| h.midi()).collect();
        let jouee = |m: i32| enfoncees.contains(&m) || self.souris == Some(m);
        // En-tête.
        let o = &self.o;
        let nom_do = |m: i32| Hauteur::depuis_midi_usuel(m).nom(o.anglais);
        texte(&mut cmds, Pos2::new(16.0, 18.0), o.instrument.nom.clone(), 18.0, clair, Vec2::new(0.0, 0.5));
        let infos = format!(
            "notes : {} à {} (flèches gauche/droite)   ·   force {} % (flèches haut/bas)   ·   pédale : {}",
            nom_do(self.base()),
            nom_do(self.base() + 31),
            (o.force * 100.0).round(),
            if self.pedale { "enfoncée" } else { "Espace" }
        );
        texte(&mut cmds, Pos2::new(16.0, 42.0), infos, 13.0, gris, Vec2::new(0.0, 0.5));
        let midi = self.midi.as_ref().map(|m| m.etat.verrou().clone()).unwrap_or_else(|| "pas de clavier MIDI".into());
        texte(&mut cmds, Pos2::new(w - 16.0, 18.0), midi, 13.0, gris, Vec2::new(1.0, 0.5));
        let couleurs = volume::Couleurs { texte: gris, rail: Color32::from_gray(70), plein: Color32::from_rgb(110, 170, 255) };
        self.volume.dessiner(&mut cmds, volume::rail(w - 16.0, Y_VOLUME), &couleurs);
        // Bande des 88 touches : où est le clavier affiché.
        let c = self.clavier(taille);
        let bande = Rect::from_min_max(Pos2::new(16.0, 62.0), Pos2::new(w - 16.0, 80.0));
        let tout = Clavier { bas: 21, haut: 108, zone: bande };
        for m in (21..=108).filter(|m| !est_noire(*m)) {
            let r = tout.touche(m);
            let dans = m >= c.bas && m <= c.haut;
            rect(&mut cmds, r.shrink(0.5), 1.0, if jouee(m) { Color32::from_rgb(110, 170, 255) } else if dans { Color32::from_gray(225) } else { Color32::from_gray(120) });
        }
        for m in (21..=108).filter(|m| est_noire(*m)) {
            let r = tout.touche(m);
            rect(&mut cmds, r, 1.0, if jouee(m) { Color32::from_rgb(60, 120, 230) } else { Color32::from_gray(20) });
        }
        // Le piano.
        let dispo = self.disposition;
        let etiquettes = |m: i32| -> Vec<&'static str> {
            let d = m - self.base();
            let mut v = Vec::new();
            if (12..32).contains(&d) {
                v.push(dispo.etiquette(HAUT[(d - 12) as usize]));
            }
            if (0..17).contains(&d) {
                v.push(dispo.etiquette(BAS[d as usize]));
            }
            v
        };
        let lb = c.largeur_blanche();
        for m in (c.bas..=c.haut).filter(|m| !est_noire(*m)) {
            let r = c.touche(m).shrink2(Vec2::new(1.0, 0.0));
            rect(&mut cmds, r, 4.0, if jouee(m) { Color32::from_rgb(120, 180, 255) } else { Color32::from_rgb(250, 249, 244) });
            let mut y = r.bottom() - 12.0;
            for e in etiquettes(m) {
                texte(&mut cmds, Pos2::new(r.center().x, y), e, (lb * 0.38).clamp(9.0, 15.0), Color32::from_gray(90), Vec2::new(0.5, 0.5));
                y -= (lb * 0.42).clamp(11.0, 17.0);
            }
            if m.rem_euclid(12) == 0 {
                texte(&mut cmds, Pos2::new(r.center().x, y - 4.0), nom_do(m), (lb * 0.34).clamp(8.0, 13.0), Color32::from_rgb(70, 110, 190), Vec2::new(0.5, 0.5));
            }
        }
        for m in (c.bas..=c.haut).filter(|m| est_noire(*m)) {
            let r = c.touche(m);
            rect(&mut cmds, r, 3.0, if jouee(m) { Color32::from_rgb(60, 120, 230) } else { Color32::from_rgb(24, 24, 28) });
            let mut y = r.bottom() - 10.0;
            for e in etiquettes(m) {
                texte(&mut cmds, Pos2::new(r.center().x, y), e, (lb * 0.32).clamp(8.0, 13.0), Color32::from_gray(200), Vec2::new(0.5, 0.5));
                y -= (lb * 0.36).clamp(10.0, 15.0);
            }
        }
        // Notes du clavier MIDI hors de la vue : une flèche au bord.
        if enfoncees.iter().any(|m| *m < c.bas) {
            texte(&mut cmds, Pos2::new(6.0, c.zone.center().y), "<", 18.0, Color32::from_rgb(110, 170, 255), Vec2::new(0.0, 0.5));
        }
        if enfoncees.iter().any(|m| *m > c.haut) {
            texte(&mut cmds, Pos2::new(w - 6.0, c.zone.center().y), ">", 18.0, Color32::from_rgb(110, 170, 255), Vec2::new(1.0, 0.5));
        }
        // Pied.
        let h = taille.y;
        let pied = if self.notes_jouees > 0 {
            format!("{} note{} enregistrée{}   ·   Entrée : recommencer   ·   Échap : terminer", self.notes_jouees, if self.notes_jouees > 1 { "s" } else { "" }, if self.notes_jouees > 1 { "s" } else { "" })
        } else {
            "Jouez avec les deux rangées de lettres, la souris ou un clavier MIDI   ·   Échap : terminer".to_string()
        };
        let x_pied = if self.notes_jouees > 0 {
            cmds.push(Cmd::Cercle { centre: Pos2::new(22.0, h - 18.0), rayon: 5.0, style: Style::plein(Color32::from_rgb(235, 80, 70)) });
            34.0
        } else {
            16.0
        };
        texte(&mut cmds, Pos2::new(x_pied, h - 18.0), pied, 13.0, if self.notes_jouees > 0 { Color32::from_rgb(235, 110, 100) } else { gris }, Vec2::new(0.0, 0.5));
        cmds
    }

    /// Ce qui a été joué, ou `None`.
    pub fn finir(self) -> Option<Morceau> {
        self.direct.tout_relacher();
        drop(self.midi);
        let m = self.direct.enregistrement(self.o.tempo);
        self.direct.fermer();
        (self.notes_jouees > 0 && m.pistes.iter().any(|p| !p.evenements.is_empty())).then_some(m)
    }
}

/// Ouvre la fenêtre du piano ; rend ce qui a été joué.
pub fn piano(o: OptionsPiano) -> Result<Option<Morceau>, String> {
    let titre = format!("Fari — {}", o.instrument.nom);
    let mut p = Piano::new(o);
    let fond = Color32::from_rgb(28, 30, 36);
    let mut ouvert = true;
    let r = crate::jeu::visualiser(&titre, Vec2::new(980.0, 340.0), fond, &mut |taille, evenements| {
        let clavier = p.clavier(taille);
        if !ouvert || !p.evenements(evenements, &clavier) {
            ouvert = false;
            return None;
        }
        Some(p.dessiner(taille))
    });
    let m = p.finir();
    r.map(|_| m)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options() -> OptionsPiano {
        OptionsPiano { instrument: super::super::synthe::instrument::defaut(), octave: 3, volume: 0.0, force: 0.7, tempo: 120.0, midi: None, disposition: None, anglais: false }
    }

    fn touche(k: Key, physique: Key, appuye: bool) -> egui::Event {
        egui::Event::Key { key: k, physical_key: Some(physique), pressed: appuye, repeat: false, modifiers: egui::Modifiers::default() }
    }

    #[test]
    fn touches_notes_et_disposition() {
        let mut p = Piano::new(options());
        let c = p.clavier(Vec2::new(980.0, 340.0));
        assert_eq!(p.disposition, Disposition::Qwerty);
        // AZERTY : la touche marquée A est à la place du Q → do3 (MIDI 60).
        assert!(p.evenements(&[touche(Key::A, Key::Q, true)], &c));
        assert_eq!(p.disposition, Disposition::Azerty);
        assert_eq!(p.direct.enfoncees().iter().map(|h| h.midi()).collect::<Vec<_>>(), vec![60]);
        // L'octave change pendant que la touche est tenue : on relâche quand même le bon do.
        p.evenements(&[touche(Key::ArrowRight, Key::ArrowRight, true), touche(Key::A, Key::Q, false)], &c);
        assert!(p.direct.enfoncees().is_empty());
        p.evenements(&[touche(Key::W, Key::Z, true), touche(Key::W, Key::Z, false)], &c);
        assert_eq!(p.notes_jouees, 2);
        assert_eq!(Disposition::Azerty.etiquette(Key::Q), "A");
        assert_eq!(Disposition::Azerty.etiquette(Key::Num2), "é");
        // Souris : glisser d'une touche à l'autre.
        let c = p.clavier(Vec2::new(980.0, 340.0));
        let do4 = c.touche(60).center() + Vec2::new(0.0, c.zone.height() * 0.4);
        let re4 = c.touche(62).center() + Vec2::new(0.0, c.zone.height() * 0.4);
        p.evenements(&[egui::Event::PointerButton { pos: do4, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::default() }], &c);
        assert_eq!(p.souris, Some(60));
        p.evenements(&[egui::Event::PointerMoved(re4)], &c);
        assert_eq!(p.souris, Some(62));
        p.evenements(&[egui::Event::PointerButton { pos: re4, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::default() }], &c);
        assert_eq!(p.souris, None);
        let m = p.finir().expect("enregistrement");
        // (Joués dans la même milliseconde : l'ordre n'est pas garanti.)
        let mut notes: Vec<i32> = m.pistes[0].evenements.iter().map(|e| e.note.midi()).collect();
        notes.sort();
        assert_eq!(notes, vec![60, 60, 60, 62]);
    }

    #[test]
    fn geometrie_du_clavier() {
        let c = Clavier { bas: 48, haut: 84, zone: Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(220.0, 100.0)) };
        assert_eq!(c.blanches(), 22);
        assert_eq!(c.sous(Pos2::new(5.0, 90.0)), Some(48));
        // Le haut d'une noire l'emporte sur les blanches voisines.
        let dod = c.touche(49).center();
        assert_eq!(c.sous(dod), Some(49));
        assert_eq!(c.sous(Pos2::new(5.0, 120.0)), None);
    }

    #[test]
    fn image_du_piano() {
        let mut p = Piano::new(OptionsPiano { disposition: Some(Disposition::Azerty), ..options() });
        let c = p.clavier(Vec2::new(980.0, 340.0));
        p.evenements(&[touche(Key::A, Key::Q, true), touche(Key::E, Key::E, true), touche(Key::T, Key::T, true)], &c);
        let cmds = p.dessiner(Vec2::new(980.0, 340.0));
        let chemin = std::env::var("FARI_IMAGE_PIANO").map(std::path::PathBuf::from).unwrap_or_else(|_| std::env::temp_dir().join(format!("fari_piano_{}.png", std::process::id())));
        crate::jeu::rendre_png(Vec2::new(980.0, 340.0), Color32::from_rgb(28, 30, 36), &cmds, chemin.to_str().unwrap()).unwrap();
        assert!(std::fs::metadata(&chemin).unwrap().len() > 1000);
        if std::env::var("FARI_IMAGE_PIANO").is_err() {
            std::fs::remove_file(&chemin).ok();
        }
        p.finir();
    }
}
