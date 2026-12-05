//! Couleurs du terminal graphique : thèmes et palette 256 couleurs.

use alacritty_terminal::term::color::Colors;
use alacritty_terminal::vte::ansi::{Color, NamedColor, Rgb};
use egui::Color32;

#[derive(Clone, Debug)]
pub struct Theme {
    #[cfg_attr(not(test), allow(dead_code))]
    pub nom: &'static str,
    pub sombre: bool,
    pub fond: Color32,
    pub texte: Color32,
    pub curseur: Color32,
    pub selection: Color32,
    /// Couleurs 0 à 15 (normales puis vives).
    pub ansi: [Color32; 16],
    /// Barre des onglets : fond, onglet actif, texte, texte atténué.
    pub barre: Color32,
    pub onglet_actif: Color32,
    pub barre_texte: Color32,
    pub barre_attenue: Color32,
    pub accent: Color32,
}

const fn hex(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

pub fn sombre() -> Theme {
    Theme {
        nom: "sombre",
        sombre: true,
        fond: hex(0x1a1b26),
        texte: hex(0xc0caf5),
        curseur: hex(0xc0caf5),
        selection: hex(0x364a82),
        ansi: [
            hex(0x15161e), hex(0xf7768e), hex(0x9ece6a), hex(0xe0af68),
            hex(0x7aa2f7), hex(0xbb9af7), hex(0x7dcfff), hex(0xa9b1d6),
            hex(0x565f89), hex(0xff8fa6), hex(0xb5e68a), hex(0xf2c68c),
            hex(0x9bb8ff), hex(0xcfb6ff), hex(0xa4dcff), hex(0xe3e8ff),
        ],
        barre: hex(0x13141c),
        onglet_actif: hex(0x1a1b26),
        barre_texte: hex(0xc0caf5),
        barre_attenue: hex(0x6b7194),
        accent: hex(0xbb9af7),
    }
}

pub fn clair() -> Theme {
    Theme {
        nom: "clair",
        sombre: false,
        fond: hex(0xfafafa),
        texte: hex(0x383a42),
        curseur: hex(0x526eff),
        selection: hex(0xc9d5f6),
        ansi: [
            hex(0x383a42), hex(0xd8473c), hex(0x3f9a3c), hex(0xb07a00),
            hex(0x3f6fe0), hex(0xa626a4), hex(0x0184bc), hex(0xa0a1a7),
            hex(0x696c77), hex(0xf0564a), hex(0x52b34e), hex(0xc99000),
            hex(0x5a86f5), hex(0xc03ec0), hex(0x1aa0d6), hex(0x202227),
        ],
        barre: hex(0xe8e8ec),
        onglet_actif: hex(0xfafafa),
        barre_texte: hex(0x383a42),
        barre_attenue: hex(0x8a8c96),
        accent: hex(0xa626a4),
    }
}

pub fn par_nom(nom: &str) -> Option<Theme> {
    match nom {
        "sombre" | "dark" => Some(sombre()),
        "clair" | "light" => Some(clair()),
        _ => None,
    }
}

/// Couleur `i` de la palette xterm 256 couleurs (16 à 255 : cube 6×6×6 puis
/// gris).
pub fn couleur_256(i: u8, theme: &Theme) -> Color32 {
    match i {
        0..=15 => theme.ansi[i as usize],
        16..=231 => {
            let n = i - 16;
            let niveau = |v: u8| if v == 0 { 0 } else { 55 + v * 40 };
            Color32::from_rgb(niveau(n / 36), niveau((n / 6) % 6), niveau(n % 6))
        }
        _ => {
            let g = 8 + (i - 232) * 10;
            Color32::from_rgb(g, g, g)
        }
    }
}

pub fn attenuer(c: Color32) -> Color32 {
    let f = |v: u8| (v as f32 * 0.66).round() as u8;
    Color32::from_rgb(f(c.r()), f(c.g()), f(c.b()))
}

fn rgb(c: Rgb) -> Color32 {
    Color32::from_rgb(c.r, c.g, c.b)
}

pub fn vers_rgb(c: Color32) -> Rgb {
    Rgb { r: c.r(), g: c.g(), b: c.b() }
}

/// Couleur par défaut d'une entrée de la palette du terminal (index
/// `NamedColor` ou 0-255), avant les changements faits par OSC 4/10/11/12.
pub fn defaut(index: usize, theme: &Theme) -> Color32 {
    const PREMIER_ATTENUE: usize = NamedColor::DimBlack as usize;
    match index {
        0..=255 => couleur_256(index as u8, theme),
        i if i == NamedColor::Foreground as usize => theme.texte,
        i if i == NamedColor::Background as usize => theme.fond,
        i if i == NamedColor::Cursor as usize => theme.curseur,
        i if (PREMIER_ATTENUE..PREMIER_ATTENUE + 8).contains(&i) => attenuer(theme.ansi[i - PREMIER_ATTENUE]),
        i if i == NamedColor::BrightForeground as usize => theme.ansi[15],
        i if i == NamedColor::DimForeground as usize => attenuer(theme.texte),
        _ => theme.texte,
    }
}

/// Couleur effective : celle fixée par le programme (OSC), sinon le thème.
pub fn resoudre(c: Color, couleurs: &Colors, theme: &Theme) -> Color32 {
    match c {
        Color::Spec(v) => rgb(v),
        Color::Indexed(i) => couleurs[i as usize].map_or_else(|| defaut(i as usize, theme), rgb),
        Color::Named(n) => couleurs[n].map_or_else(|| defaut(n as usize, theme), rgb),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_xterm() {
        let t = sombre();
        assert_eq!(couleur_256(16, &t), Color32::from_rgb(0, 0, 0));
        assert_eq!(couleur_256(196, &t), Color32::from_rgb(255, 0, 0));
        assert_eq!(couleur_256(231, &t), Color32::from_rgb(255, 255, 255));
        assert_eq!(couleur_256(232, &t), Color32::from_rgb(8, 8, 8));
        assert_eq!(couleur_256(255, &t), Color32::from_rgb(238, 238, 238));
        assert_eq!(couleur_256(1, &t), t.ansi[1]);
    }

    #[test]
    fn couleurs_nommees() {
        let t = clair();
        let c = Colors::default();
        assert_eq!(resoudre(Color::Named(NamedColor::Background), &c, &t), t.fond);
        assert_eq!(resoudre(Color::Named(NamedColor::DimRed), &c, &t), attenuer(t.ansi[1]));
        assert_eq!(resoudre(Color::Spec(Rgb { r: 1, g: 2, b: 3 }), &c, &t), Color32::from_rgb(1, 2, 3));
    }
}
