//! Clavier et souris des jeux : état image par image.
//!
//! Chaque `jeu_image()` vide les événements reçus depuis l'image précédente
//! dans [`Entrees`] : touches enfoncées (maintenues), appuyées (front
//! montant, une seule image), relâchées, répétées (appui + répétition
//! automatique, pour les menus), texte saisi, souris.
//!
//! Noms de touches : français (`"haut"`, `"espace"`, `"entree"`, `"echap"`,
//! `"maj"`…), lettres, chiffres, `"f1"`… ou noms egui anglais (`"ArrowUp"`).
//! `touche_enfoncee("z")` suit la lettre imprimée sur la touche (AZERTY :
//! « z » est en haut à gauche) ; `touche_physique("w")` suit la position
//! QWERTY, pour des commandes qui tombent au même endroit sur tout clavier.

use std::collections::HashSet;

use egui::{Event, Key, Modifiers, PointerButton, Pos2, Vec2};

use super::couleur::normaliser_nom;

/// Une touche demandée par le script.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Touche {
    Cle(Key),
    Maj,
    Ctrl,
    Alt,
    Super,
}

/// Nom de touche (français ou anglais) → touche.
pub fn touche(nom: &str) -> Option<Touche> {
    use Key::*;
    let n = normaliser_nom(nom);
    let cle = match n.as_str() {
        "maj" | "shift" | "majuscule" => return Some(Touche::Maj),
        "ctrl" | "controle" | "control" | "commande" => return Some(Touche::Ctrl),
        "alt" | "option" => return Some(Touche::Alt),
        "super" | "meta" | "logo" | "windows" | "recherche" => return Some(Touche::Super),
        "maj_gauche" => ShiftLeft,
        "maj_droite" => ShiftRight,
        "ctrl_gauche" => ControlLeft,
        "ctrl_droite" => ControlRight,
        "alt_gauche" => AltLeft,
        "alt_droite" | "altgr" | "alt_gr" => AltRight,
        "haut" | "fleche_haut" | "up" => ArrowUp,
        "bas" | "fleche_bas" | "down" => ArrowDown,
        "gauche" | "fleche_gauche" | "left" => ArrowLeft,
        "droite" | "fleche_droite" | "right" => ArrowRight,
        "espace" | "space" | " " => Space,
        "entree" | "enter" | "retour_chariot" | "valider" => Enter,
        "echap" | "echappement" | "escape" | "esc" => Escape,
        "tab" | "tabulation" => Tab,
        "retour" | "retour_arriere" | "effacement" | "backspace" => Backspace,
        "suppr" | "supprimer" | "delete" => Delete,
        "inser" | "inserer" | "insert" => Insert,
        "debut" | "origine" | "home" => Home,
        "fin" | "end" => End,
        "page_haut" | "page_precedente" | "pageup" => PageUp,
        "page_bas" | "page_suivante" | "pagedown" => PageDown,
        "virgule" | "," => Comma,
        "point" | "." => Period,
        "moins" | "tiret" | "-" => Minus,
        "plus" | "+" => Plus,
        "egal" | "=" => Equals,
        "deux_points" | ":" => Colon,
        "point_virgule" | ";" => Semicolon,
        "barre_oblique" | "slash" | "/" => Slash,
        "antislash" | "barre_oblique_inverse" | "\\" => Backslash,
        "apostrophe" | "guillemet" | "'" => Quote,
        "accent_grave" | "`" => Backtick,
        "crochet_ouvrant" | "[" => OpenBracket,
        "crochet_fermant" | "]" => CloseBracket,
        "accolade_ouvrante" | "{" => OpenCurlyBracket,
        "accolade_fermante" | "}" => CloseCurlyBracket,
        "exclamation" | "point_exclamation" | "!" => Exclamationmark,
        "interrogation" | "point_interrogation" | "?" => Questionmark,
        "barre_verticale" | "|" => Pipe,
        _ => {
            // Lettre, chiffre, F1…F35, ou nom egui (« ArrowUp », « A »).
            let mut c = n.chars();
            if let (Some(ch), None) = (c.next(), c.next()) {
                if ch.is_ascii_alphanumeric() {
                    return Key::from_name(&ch.to_ascii_uppercase().to_string()).map(Touche::Cle);
                }
            }
            return Key::from_name(nom.trim())
                .or_else(|| Key::from_name(&n.to_uppercase()))
                .map(Touche::Cle);
        }
    };
    Some(Touche::Cle(cle))
}

/// Nom français d'une touche (pour `touches_enfoncees()`).
pub fn nom_de(k: Key) -> String {
    use Key::*;
    let nom = match k {
        ArrowUp => "haut",
        ArrowDown => "bas",
        ArrowLeft => "gauche",
        ArrowRight => "droite",
        Space => "espace",
        Enter => "entree",
        Escape => "echap",
        Tab => "tab",
        Backspace => "retour",
        Delete => "suppr",
        Insert => "inser",
        Home => "debut",
        End => "fin",
        PageUp => "page_haut",
        PageDown => "page_bas",
        Comma => "virgule",
        Period => "point",
        Minus => "moins",
        Plus => "plus",
        Equals => "egal",
        ShiftLeft => "maj_gauche",
        ShiftRight => "maj_droite",
        ControlLeft => "ctrl_gauche",
        ControlRight => "ctrl_droite",
        AltLeft => "alt_gauche",
        AltRight => "alt_droite",
        _ => return k.name().to_lowercase(),
    };
    nom.to_string()
}

/// Bouton de souris par nom.
/// Noms des boutons de souris, dans l'ordre des indices de [`bouton`].
pub const NOMS_BOUTONS: [&str; 5] = ["gauche", "droite", "milieu", "precedent", "suivant"];

pub fn bouton(nom: &str) -> Option<usize> {
    match normaliser_nom(nom).as_str() {
        "gauche" | "left" | "1" | "principal" => Some(0),
        "droite" | "droit" | "right" | "2" | "secondaire" => Some(1),
        "milieu" | "molette" | "middle" | "3" => Some(2),
        "precedent" | "arriere" | "back" | "4" => Some(3),
        "suivant" | "avant" | "forward" | "5" => Some(4),
        _ => None,
    }
}

fn indice_bouton(b: PointerButton) -> usize {
    match b {
        PointerButton::Primary => 0,
        PointerButton::Secondary => 1,
        PointerButton::Middle => 2,
        PointerButton::Extra1 => 3,
        PointerButton::Extra2 => 4,
    }
}

#[derive(Default, Clone, Copy)]
struct Fronts {
    enfoncee: bool,
    appuyee: bool,
    relachee: bool,
}

/// Entrée simulée, appliquée au début de l'image suivante comme une vraie.
#[derive(Clone, Copy)]
enum Simulee {
    Touche(Touche, bool),
    Bouton(usize, bool),
}

#[derive(Default)]
pub struct Entrees {
    simulees: Vec<Simulee>,
    enfoncees: HashSet<Key>,
    appuyees: HashSet<Key>,
    relachees: HashSet<Key>,
    repetees: HashSet<Key>,
    phys_enfoncees: HashSet<Key>,
    phys_appuyees: HashSet<Key>,
    phys_relachees: HashSet<Key>,
    modifs: Modifiers,
    modifs_avant: Modifiers,
    pub texte: String,
    /// Position de la souris en coordonnées logiques (écran de jeu).
    pub souris: Pos2,
    pub souris_dans: bool,
    boutons: [Fronts; 5],
    pub molette: Vec2,
    pub deplacement: Vec2,
    pub focus: bool,
}

impl Entrees {
    /// Début d'une nouvelle image : efface les fronts de l'image précédente.
    pub fn nouvelle_image(&mut self) {
        self.appuyees.clear();
        self.relachees.clear();
        self.repetees.clear();
        self.phys_appuyees.clear();
        self.phys_relachees.clear();
        self.texte.clear();
        self.molette = Vec2::ZERO;
        self.deplacement = Vec2::ZERO;
        self.modifs_avant = self.modifs;
        for b in &mut self.boutons {
            b.appuyee = false;
            b.relachee = false;
        }
        for s in std::mem::take(&mut self.simulees) {
            match s {
                Simulee::Touche(t, appuye) => self.appliquer_touche(t, appuye),
                Simulee::Bouton(b, appuye) => self.simuler_bouton(b, appuye),
            }
        }
    }

    fn cle(&mut self, key: Key, physique: Option<Key>, appuye: bool, repetition: bool) {
        if appuye {
            if !repetition && self.enfoncees.insert(key) {
                self.appuyees.insert(key);
            }
            self.repetees.insert(key);
            if let Some(p) = physique {
                if self.phys_enfoncees.insert(p) {
                    self.phys_appuyees.insert(p);
                }
            }
        } else {
            if self.enfoncees.remove(&key) {
                self.relachees.insert(key);
            }
            if let Some(p) = physique {
                if self.phys_enfoncees.remove(&p) {
                    self.phys_relachees.insert(p);
                }
            }
        }
    }

    /// Simule une touche : prise en compte à l'image suivante, comme une vraie
    /// (les rappels de `jeu_lancer`, des scènes et des objets la voient aussi).
    pub fn simuler(&mut self, t: Touche, appuye: bool) {
        self.simulees.push(Simulee::Touche(t, appuye));
    }

    /// Simule un bouton de souris, à l'image suivante comme [`Entrees::simuler`].
    pub fn simuler_souris(&mut self, b: usize, appuye: bool) {
        self.simulees.push(Simulee::Bouton(b, appuye));
    }

    fn appliquer_touche(&mut self, t: Touche, appuye: bool) {
        match t {
            Touche::Cle(k) => self.cle(k, Some(k), appuye, false),
            Touche::Maj => self.modifs.shift = appuye,
            Touche::Ctrl => self.modifs.ctrl = appuye,
            Touche::Alt => self.modifs.alt = appuye,
            Touche::Super => self.modifs.mac_cmd = appuye,
        }
    }

    pub fn simuler_bouton(&mut self, b: usize, appuye: bool) {
        let f = &mut self.boutons[b];
        if appuye && !f.enfoncee {
            f.appuyee = true;
        }
        if !appuye && f.enfoncee {
            f.relachee = true;
        }
        f.enfoncee = appuye;
    }

    /// Traite un événement egui ; `vers_logique` place la souris dans la zone de jeu.
    pub fn evenement(&mut self, ev: &Event, vers_logique: &dyn Fn(Pos2) -> Pos2) {
        match ev {
            Event::Key { key, physical_key, pressed, repeat, .. } => self.cle(*key, *physical_key, *pressed, *repeat),
            // egui-winit transforme Ctrl+C/X/V en Copy/Cut/Paste : on les rend au jeu.
            Event::Copy => self.tape(Key::C),
            Event::Cut => self.tape(Key::X),
            Event::Paste(_) => self.tape(Key::V),
            Event::Text(t) => self.texte.push_str(t),
            Event::PointerMoved(p) => {
                self.souris = vers_logique(*p);
                self.souris_dans = true;
            }
            Event::PointerGone => self.souris_dans = false,
            Event::MouseMoved(d) => self.deplacement += *d,
            Event::PointerButton { pos, button, pressed, .. } => {
                self.souris = vers_logique(*pos);
                self.simuler_bouton(indice_bouton(*button), *pressed);
            }
            Event::MouseWheel { unit, delta, .. } => {
                let k = match unit {
                    egui::MouseWheelUnit::Point => 1.0 / 40.0,
                    egui::MouseWheelUnit::Line => 1.0,
                    egui::MouseWheelUnit::Page => 10.0,
                };
                self.molette += *delta * k;
            }
            Event::WindowFocused(f) => {
                self.focus = *f;
                if !f {
                    self.tout_relacher();
                }
            }
            _ => {}
        }
    }

    /// Appui bref (événements Copy/Cut/Paste d'egui).
    fn tape(&mut self, k: Key) {
        self.cle(k, Some(k), true, false);
        self.relachees.insert(k);
        self.enfoncees.remove(&k);
        self.phys_enfoncees.remove(&k);
    }

    /// Fenêtre quittée : plus aucune touche ne reste coincée.
    pub fn tout_relacher(&mut self) {
        for k in std::mem::take(&mut self.enfoncees) {
            self.relachees.insert(k);
        }
        for k in std::mem::take(&mut self.phys_enfoncees) {
            self.phys_relachees.insert(k);
        }
        for b in 0..self.boutons.len() {
            self.simuler_bouton(b, false);
        }
        self.modifs = Modifiers::default();
    }

    pub fn modificateurs(&mut self, m: Modifiers) {
        self.modifs = m;
    }

    fn modif(m: &Modifiers, t: Touche) -> bool {
        match t {
            Touche::Maj => m.shift,
            Touche::Ctrl => m.ctrl || m.command && !m.mac_cmd,
            Touche::Alt => m.alt,
            Touche::Super => m.mac_cmd,
            Touche::Cle(_) => false,
        }
    }

    pub fn enfoncee(&self, t: Touche) -> bool {
        match t {
            Touche::Cle(k) => self.enfoncees.contains(&k),
            m => Self::modif(&self.modifs, m),
        }
    }
    pub fn appuyee(&self, t: Touche) -> bool {
        match t {
            Touche::Cle(k) => self.appuyees.contains(&k),
            m => Self::modif(&self.modifs, m) && !Self::modif(&self.modifs_avant, m),
        }
    }
    pub fn relachee(&self, t: Touche) -> bool {
        match t {
            Touche::Cle(k) => self.relachees.contains(&k),
            m => !Self::modif(&self.modifs, m) && Self::modif(&self.modifs_avant, m),
        }
    }
    pub fn repetee(&self, t: Touche) -> bool {
        match t {
            Touche::Cle(k) => self.repetees.contains(&k),
            m => self.appuyee(m),
        }
    }
    pub fn physique(&self, t: Touche, quoi: u8) -> bool {
        match t {
            Touche::Cle(k) => match quoi {
                0 => self.phys_enfoncees.contains(&k),
                1 => self.phys_appuyees.contains(&k),
                _ => self.phys_relachees.contains(&k),
            },
            m => match quoi {
                0 => self.enfoncee(m),
                1 => self.appuyee(m),
                _ => self.relachee(m),
            },
        }
    }
    pub fn noms_enfoncees(&self) -> Vec<String> {
        let mut noms: Vec<String> = self.enfoncees.iter().map(|k| nom_de(*k)).collect();
        for (m, nom) in [(Touche::Maj, "maj"), (Touche::Ctrl, "ctrl"), (Touche::Alt, "alt"), (Touche::Super, "super")] {
            if self.enfoncee(m) {
                noms.push(nom.into());
            }
        }
        noms.sort();
        noms.dedup();
        noms
    }
    pub fn noms_relachees(&self) -> Vec<String> {
        let mut noms: Vec<String> = self.relachees.iter().map(|k| nom_de(*k)).collect();
        for (m, nom) in [(Touche::Maj, "maj"), (Touche::Ctrl, "ctrl"), (Touche::Alt, "alt"), (Touche::Super, "super")] {
            if self.relachee(m) {
                noms.push(nom.into());
            }
        }
        noms.sort();
        noms.dedup();
        noms
    }
    pub fn bouton_enfonce(&self, b: usize) -> bool {
        self.boutons[b].enfoncee
    }
    pub fn bouton_appuye(&self, b: usize) -> bool {
        self.boutons[b].appuyee
    }
    pub fn bouton_relache(&self, b: usize) -> bool {
        self.boutons[b].relachee
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(key: Key, pressed: bool, repeat: bool) -> Event {
        Event::Key { key, physical_key: Some(key), pressed, repeat, modifiers: Modifiers::default() }
    }

    #[test]
    fn noms_de_touches() {
        assert_eq!(touche("haut"), Some(Touche::Cle(Key::ArrowUp)));
        assert_eq!(touche("Entrée"), Some(Touche::Cle(Key::Enter)));
        assert_eq!(touche("z"), Some(Touche::Cle(Key::Z)));
        assert_eq!(touche("Z"), Some(Touche::Cle(Key::Z)));
        assert_eq!(touche("7"), Some(Touche::Cle(Key::Num7)));
        assert_eq!(touche("f5"), Some(Touche::Cle(Key::F5)));
        assert_eq!(touche("ArrowLeft"), Some(Touche::Cle(Key::ArrowLeft)));
        assert_eq!(touche("maj"), Some(Touche::Maj));
        assert_eq!(touche("échap"), Some(Touche::Cle(Key::Escape)));
        assert_eq!(touche("plop"), None);
        assert_eq!(bouton("droit"), Some(1));
    }

    #[test]
    fn fronts_de_touches() {
        let id = |p: Pos2| p;
        let mut e = Entrees::default();
        let z = Touche::Cle(Key::Z);
        e.evenement(&ev(Key::Z, true, false), &id);
        assert!(e.enfoncee(z) && e.appuyee(z) && e.repetee(z));
        e.nouvelle_image();
        assert!(e.enfoncee(z) && !e.appuyee(z));
        e.evenement(&ev(Key::Z, true, true), &id);
        assert!(!e.appuyee(z) && e.repetee(z), "répétition automatique");
        e.nouvelle_image();
        e.evenement(&ev(Key::Z, false, false), &id);
        assert!(!e.enfoncee(z) && e.relachee(z));
        // Appui et relâchement dans la même image : l'appui n'est pas perdu.
        e.nouvelle_image();
        e.evenement(&ev(Key::Z, true, false), &id);
        e.evenement(&ev(Key::Z, false, false), &id);
        assert!(e.appuyee(z) && e.relachee(z) && !e.enfoncee(z));
    }

    #[test]
    fn souris_et_focus() {
        let demi = |p: Pos2| Pos2::new(p.x / 2.0, p.y / 2.0);
        let mut e = Entrees::default();
        e.evenement(&Event::PointerButton { pos: Pos2::new(100.0, 50.0), button: PointerButton::Primary, pressed: true, modifiers: Modifiers::default() }, &demi);
        assert_eq!(e.souris, Pos2::new(50.0, 25.0));
        assert!(e.bouton_enfonce(0) && e.bouton_appuye(0));
        e.evenement(&ev(Key::A, true, false), &demi);
        e.nouvelle_image();
        e.evenement(&Event::WindowFocused(false), &demi);
        assert!(!e.enfoncee(Touche::Cle(Key::A)) && e.relachee(Touche::Cle(Key::A)));
        assert!(!e.bouton_enfonce(0) && e.bouton_relache(0));
    }

    #[test]
    fn simulation_a_l_image_suivante() {
        let mut e = Entrees::default();
        let z = Touche::Cle(Key::Z);
        e.simuler(z, true);
        e.simuler_souris(1, true);
        assert!(!e.enfoncee(z) && !e.bouton_enfonce(1), "pas avant l'image suivante");
        e.nouvelle_image();
        assert!(e.appuyee(z) && e.bouton_appuye(1));
        e.simuler(z, false);
        e.nouvelle_image();
        assert!(e.relachee(z) && !e.enfoncee(z) && e.bouton_enfonce(1));
        e.nouvelle_image();
        assert!(!e.relachee(z));
    }
}
