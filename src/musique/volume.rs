//! Curseur de volume des fenêtres de musique (piano, partition). Il règle le
//! volume général (`volume_general`) : le réglage vaut d'une fenêtre à
//! l'autre et pour les `jouer` suivants du programme.

use egui::{Color32, PointerButton, Pos2, Rect, Vec2};

use crate::jeu::dessin::{Cmd, Style};
use crate::jeu::son::volume_general;

/// Couleurs du curseur : texte, rail, partie remplie.
pub struct Couleurs {
    pub texte: Color32,
    pub rail: Color32,
    pub plein: Color32,
}

#[derive(Default)]
pub struct CurseurVolume {
    glisse: bool,
}

/// Place du rail, pour un curseur qui finit à `droite` (étiquettes comprises).
pub fn rail(droite: f32, y: f32) -> Rect {
    Rect::from_min_max(Pos2::new(droite - 158.0, y - 3.0), Pos2::new(droite - 48.0, y + 3.0))
}

/// Largeur totale, étiquettes comprises.
pub const LARGEUR: f32 = 216.0;

/// Volume (0 à 1) sous l'abscisse `x` ; les bords et les 5 % s'accrochent.
fn valeur(rail: Rect, x: f32) -> f32 {
    let v = ((x - rail.left()) / rail.width()).clamp(0.0, 1.0);
    (v * 20.0).round() / 20.0
}

/// Monte ou baisse le volume d'un cran (5 %).
pub fn cran(plus: bool) {
    let v = volume_general(None);
    volume_general(Some(((v + if plus { 0.05 } else { -0.05 }) * 20.0).round().clamp(0.0, 20.0) / 20.0));
}

impl CurseurVolume {
    /// Traite un événement ; `true` s'il concernait le curseur.
    pub fn evenement(&mut self, e: &egui::Event, rail: Rect) -> bool {
        match e {
            egui::Event::PointerButton { pos, button: PointerButton::Primary, pressed: true, .. } if rail.expand2(Vec2::new(8.0, 9.0)).contains(*pos) => {
                self.glisse = true;
                volume_general(Some(valeur(rail, pos.x)));
                true
            }
            egui::Event::PointerButton { button: PointerButton::Primary, pressed: false, .. } if self.glisse => {
                self.glisse = false;
                true
            }
            egui::Event::PointerMoved(p) if self.glisse => {
                volume_general(Some(valeur(rail, p.x)));
                true
            }
            egui::Event::PointerGone | egui::Event::WindowFocused(false) => {
                self.glisse = false;
                false
            }
            _ => false,
        }
    }

    pub fn dessiner(&self, cmds: &mut Vec<Cmd>, rail: Rect, c: &Couleurs) {
        let v = volume_general(None);
        let x = rail.left() + rail.width() * v.clamp(0.0, 1.0);
        let y = rail.center().y;
        let mut barre = |r: Rect, couleur| cmds.push(Cmd::Rect { rect: r, arrondi: 3.0, angle: 0.0, style: Style::plein(couleur) });
        barre(rail, c.rail);
        barre(Rect::from_min_max(rail.min, Pos2::new(x, rail.bottom())), c.plein);
        cmds.push(Cmd::Cercle { centre: Pos2::new(x, y), rayon: 7.0, style: Style::plein(c.plein) });
        let mut texte = |x: f32, t: String, ancre: f32| cmds.push(Cmd::Texte { pos: Pos2::new(x, y), texte: t, taille: 13.0, couleur: c.texte, angle: 0.0, ancre: Vec2::new(ancre, 0.5), police: None, largeur_max: None });
        texte(rail.left() - 12.0, "volume".into(), 1.0);
        texte(rail.right() + 48.0, if v <= 0.0 { "muet".into() } else { format!("{} %", (v * 100.0).round()) }, 1.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bouton(pos: Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: egui::Modifiers::default() }
    }

    #[test]
    fn souris_et_crans() {
        let avant = volume_general(None);
        let r = rail(900.0, 40.0);
        let mut c = CurseurVolume::default();
        // Un clic ailleurs ne le concerne pas.
        assert!(!c.evenement(&bouton(Pos2::new(10.0, 200.0), true), r));
        assert!(!c.evenement(&egui::Event::PointerMoved(r.center()), r));
        assert!(c.evenement(&bouton(r.center(), true), r));
        assert_eq!(volume_general(None), 0.5);
        // On glisse au-delà des bords, même hors du rail.
        assert!(c.evenement(&egui::Event::PointerMoved(Pos2::new(0.0, 300.0)), r));
        assert_eq!(volume_general(None), 0.0);
        cran(false);
        assert_eq!(volume_general(None), 0.0);
        assert!(c.evenement(&egui::Event::PointerMoved(Pos2::new(2000.0, 0.0)), r));
        cran(true);
        assert_eq!(volume_general(None), 1.0);
        cran(false);
        assert_eq!(volume_general(None), 0.95);
        assert!(c.evenement(&bouton(Pos2::ZERO, false), r));
        assert!(!c.evenement(&egui::Event::PointerMoved(r.center()), r));
        volume_general(Some(avant));
    }
}
