//! Traduction du clavier et de la souris en séquences pour le programme qui
//! tourne dans le terminal (conventions xterm).

use alacritty_terminal::term::TermMode;
use egui::{Key, Modifiers};

const ESC: u8 = 0x1b;

/// Paramètre de modificateurs xterm : 1 + Maj + 2×Alt + 4×Ctrl.
fn parametre(m: Modifiers) -> u8 {
    1 + m.shift as u8 + 2 * m.alt as u8 + 4 * m.ctrl as u8
}

/// `ESC [ 1 ; m X` ou, sans modificateur, `ESC [ X` (`ESC O X` en mode
/// curseur applicatif).
fn csi_lettre(lettre: u8, m: Modifiers, applicatif: bool) -> Vec<u8> {
    let p = parametre(m);
    if p > 1 {
        format!("\x1b[1;{p}{}", lettre as char).into_bytes()
    } else if applicatif {
        vec![ESC, b'O', lettre]
    } else {
        vec![ESC, b'[', lettre]
    }
}

/// `ESC [ n ~` ou `ESC [ n ; m ~`.
fn csi_tilde(n: u8, m: Modifiers) -> Vec<u8> {
    let p = parametre(m);
    if p > 1 { format!("\x1b[{n};{p}~").into_bytes() } else { format!("\x1b[{n}~").into_bytes() }
}

/// Octets pour une touche spéciale ou une combinaison avec Ctrl/Alt. `None` :
/// la touche produit du texte (traité par les événements `Text`) ou n'a pas
/// de séquence.
pub fn touche(key: Key, m: Modifiers, mode: TermMode) -> Option<Vec<u8>> {
    let curseur_app = mode.contains(TermMode::APP_CURSOR);
    let alt = |mut v: Vec<u8>| {
        if m.alt { v.insert(0, ESC); }
        v
    };
    let octets = match key {
        Key::ArrowUp => csi_lettre(b'A', m, curseur_app),
        Key::ArrowDown => csi_lettre(b'B', m, curseur_app),
        Key::ArrowRight => csi_lettre(b'C', m, curseur_app),
        Key::ArrowLeft => csi_lettre(b'D', m, curseur_app),
        Key::Home => csi_lettre(b'H', m, curseur_app),
        Key::End => csi_lettre(b'F', m, curseur_app),
        Key::PageUp => csi_tilde(5, m),
        Key::PageDown => csi_tilde(6, m),
        Key::Insert => csi_tilde(2, m),
        Key::Delete => csi_tilde(3, m),
        Key::F1 => csi_lettre(b'P', m, true),
        Key::F2 => csi_lettre(b'Q', m, true),
        Key::F3 => csi_lettre(b'R', m, true),
        Key::F4 => csi_lettre(b'S', m, true),
        Key::F5 => csi_tilde(15, m),
        Key::F6 => csi_tilde(17, m),
        Key::F7 => csi_tilde(18, m),
        Key::F8 => csi_tilde(19, m),
        Key::F9 => csi_tilde(20, m),
        Key::F10 => csi_tilde(21, m),
        Key::F11 => csi_tilde(23, m),
        Key::F12 => csi_tilde(24, m),
        Key::Enter => {
            if mode.contains(TermMode::LINE_FEED_NEW_LINE) { alt(b"\r\n".to_vec()) } else { alt(vec![b'\r']) }
        }
        Key::Tab if m.shift => b"\x1b[Z".to_vec(),
        Key::Tab => alt(vec![b'\t']),
        Key::Backspace if m.ctrl => alt(vec![0x08]),
        Key::Backspace => alt(vec![0x7f]),
        Key::Escape => vec![ESC],
        _ if m.ctrl => alt(vec![controle(key)?]),
        _ => return None,
    };
    Some(octets)
}

/// Ctrl + touche → caractère de contrôle (Ctrl+A = 1 … Ctrl+Z = 26).
fn controle(key: Key) -> Option<u8> {
    let lettre = key.name();
    if lettre.len() == 1 {
        let c = lettre.as_bytes()[0].to_ascii_lowercase();
        if c.is_ascii_lowercase() { return Some(c - b'a' + 1); }
    }
    Some(match key {
        Key::Space | Key::Num2 => 0,
        Key::OpenBracket | Key::Num3 => ESC,
        Key::Backslash | Key::Num4 => 0x1c,
        Key::CloseBracket | Key::Num5 => 0x1d,
        Key::Num6 => 0x1e,
        Key::Slash | Key::Minus | Key::Num7 => 0x1f,
        Key::Num8 => 0x7f,
        _ => return None,
    })
}

/// Texte tapé. Avec Alt, une lettre, un chiffre ou un point est précédé
/// d'Échap (raccourcis « méta » de readline) ; les autres caractères (AltGr
/// sur un clavier français : `~ # { [ | …`) passent tels quels.
pub fn texte(t: &str, m: Modifiers) -> Vec<u8> {
    let mut chars = t.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        if m.alt && !m.ctrl && (c.is_ascii_alphanumeric() || c == '.') {
            return vec![ESC, c as u8];
        }
    }
    t.as_bytes().to_vec()
}

/// Texte collé : entre `ESC[200~` et `ESC[201~` si le programme l'a demandé
/// (et sans Échap à l'intérieur, pour qu'il ne puisse pas fermer le bloc),
/// sinon fins de ligne en `\r`.
pub fn collage(t: &str, mode: TermMode) -> Vec<u8> {
    if mode.contains(TermMode::BRACKETED_PASTE) {
        let propre: String = t.chars().filter(|&c| c != '\x1b').collect();
        format!("\x1b[200~{propre}\x1b[201~").into_bytes()
    } else {
        t.replace("\r\n", "\r").replace('\n', "\r").into_bytes()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bouton {
    Gauche,
    Milieu,
    Droit,
    MoletteHaut,
    MoletteBas,
    /// Déplacement sans bouton.
    Aucun,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Appui,
    Relache,
    Mouvement,
}

/// Rapport de souris (colonne et ligne à partir de 0), au format SGR si le
/// programme l'a demandé, sinon au format X10 (limité à 223 colonnes).
pub fn souris(bouton: Bouton, action: Action, colonne: usize, ligne: usize, m: Modifiers, mode: TermMode) -> Option<Vec<u8>> {
    let mut code: u32 = match bouton {
        Bouton::Gauche => 0,
        Bouton::Milieu => 1,
        Bouton::Droit => 2,
        Bouton::Aucun => 3,
        Bouton::MoletteHaut => 64,
        Bouton::MoletteBas => 65,
    };
    if action == Action::Mouvement { code += 32; }
    if m.shift { code += 4; }
    if m.alt { code += 8; }
    if m.ctrl { code += 16; }
    let (x, y) = (colonne + 1, ligne + 1);
    if mode.contains(TermMode::SGR_MOUSE) {
        let fin = if action == Action::Relache { 'm' } else { 'M' };
        Some(format!("\x1b[<{code};{x};{y}{fin}").into_bytes())
    } else {
        if action == Action::Relache { code = (code & !3) | 3; }
        if x + 32 > 255 || y + 32 > 255 { return None; }
        Some(vec![ESC, b'[', b'M', 32 + code as u8, 32 + x as u8, 32 + y as u8])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AUCUN: Modifiers = Modifiers::NONE;

    fn ctrl() -> Modifiers { Modifiers { ctrl: true, command: true, ..Default::default() } }

    #[test]
    fn fleches_et_fonctions() {
        let normal = TermMode::default();
        assert_eq!(touche(Key::ArrowUp, AUCUN, normal).unwrap(), b"\x1b[A");
        assert_eq!(touche(Key::ArrowUp, AUCUN, TermMode::APP_CURSOR).unwrap(), b"\x1bOA");
        assert_eq!(touche(Key::ArrowLeft, ctrl(), normal).unwrap(), b"\x1b[1;5D");
        assert_eq!(touche(Key::ArrowRight, Modifiers::SHIFT, normal).unwrap(), b"\x1b[1;2C");
        assert_eq!(touche(Key::Delete, AUCUN, normal).unwrap(), b"\x1b[3~");
        assert_eq!(touche(Key::PageUp, ctrl(), normal).unwrap(), b"\x1b[5;5~");
        assert_eq!(touche(Key::F1, AUCUN, normal).unwrap(), b"\x1bOP");
        assert_eq!(touche(Key::F5, AUCUN, normal).unwrap(), b"\x1b[15~");
        assert_eq!(touche(Key::F12, Modifiers::SHIFT, normal).unwrap(), b"\x1b[24;2~");
        assert_eq!(touche(Key::Tab, Modifiers::SHIFT, normal).unwrap(), b"\x1b[Z");
        assert_eq!(touche(Key::Backspace, AUCUN, normal).unwrap(), b"\x7f");
        assert_eq!(touche(Key::Backspace, Modifiers::ALT, normal).unwrap(), b"\x1b\x7f");
        assert_eq!(touche(Key::Enter, AUCUN, normal).unwrap(), b"\r");
        assert_eq!(touche(Key::A, AUCUN, normal), None);
    }

    #[test]
    fn controle_et_alt() {
        let normal = TermMode::default();
        assert_eq!(touche(Key::D, ctrl(), normal).unwrap(), [4]);
        assert_eq!(touche(Key::Z, ctrl(), normal).unwrap(), [26]);
        assert_eq!(touche(Key::Space, ctrl(), normal).unwrap(), [0]);
        assert_eq!(touche(Key::OpenBracket, ctrl(), normal).unwrap(), [0x1b]);
        assert_eq!(touche(Key::R, Modifiers { alt: true, ..ctrl() }, normal).unwrap(), [0x1b, 18]);
        assert_eq!(texte("b", Modifiers::ALT), b"\x1bb");
        assert_eq!(texte("~", Modifiers::ALT), b"~");
        assert_eq!(texte("é", AUCUN), "é".as_bytes());
    }

    #[test]
    fn coller() {
        assert_eq!(collage("a\nb", TermMode::default()), b"a\rb");
        assert_eq!(collage("a\x1b[201~b\n", TermMode::BRACKETED_PASTE), b"\x1b[200~a[201~b\n\x1b[201~");
    }

    #[test]
    fn rapports_souris() {
        let sgr = TermMode::SGR_MOUSE;
        assert_eq!(souris(Bouton::Gauche, Action::Appui, 0, 0, AUCUN, sgr).unwrap(), b"\x1b[<0;1;1M");
        assert_eq!(souris(Bouton::Gauche, Action::Relache, 4, 2, AUCUN, sgr).unwrap(), b"\x1b[<0;5;3m");
        assert_eq!(souris(Bouton::Gauche, Action::Mouvement, 1, 1, ctrl(), sgr).unwrap(), b"\x1b[<48;2;2M");
        assert_eq!(souris(Bouton::MoletteBas, Action::Appui, 9, 9, AUCUN, sgr).unwrap(), b"\x1b[<65;10;10M");
        let x10 = TermMode::default();
        assert_eq!(souris(Bouton::Droit, Action::Appui, 0, 0, AUCUN, x10).unwrap(), [0x1b, b'[', b'M', 34, 33, 33]);
        assert_eq!(souris(Bouton::Droit, Action::Relache, 0, 0, AUCUN, x10).unwrap(), [0x1b, b'[', b'M', 35, 33, 33]);
        assert_eq!(souris(Bouton::Gauche, Action::Appui, 300, 0, AUCUN, x10), None);
    }
}
