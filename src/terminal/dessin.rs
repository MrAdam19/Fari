//! Caractères dessinés plutôt que tirés de la police : traits de cadre
//! (U+2500–U+257F), blocs (U+2580–U+259F), braille (U+2800–U+28FF) et
//! flèches powerline. Dessinés à la taille exacte de la case, ils se
//! raccordent sans jour d'une case à l'autre, quelle que soit la police.

use egui::epaint::Mesh;
use egui::{pos2, Color32, Painter, Pos2, Rect, Shape, Stroke};

/// Ce qu'il faut pour dessiner dans une case.
pub struct Case<'a> {
    pub rect: Rect,
    pub couleur: Color32,
    /// Fond de la case (pour les ombrages ░▒▓).
    pub fond: Color32,
    /// Points physiques par point egui (alignement sur les pixels).
    pub ppp: f32,
    pub maillage: &'a mut Mesh,
    pub peintre: &'a Painter,
}

impl Case<'_> {
    fn px(&self, v: f32) -> f32 {
        (v * self.ppp).round() / self.ppp
    }

    /// Épaisseur d'un trait fin : un pixel au moins.
    fn fin(&self) -> f32 {
        ((self.rect.width() * self.ppp / 9.0).round().max(1.0)) / self.ppp
    }

    fn rectangle(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, couleur: Color32) {
        let r = Rect::from_min_max(pos2(self.px(x0), self.px(y0)), pos2(self.px(x1), self.px(y1)));
        if r.width() > 0.0 && r.height() > 0.0 {
            self.maillage.add_colored_rect(r, couleur);
        }
    }

    /// Rectangle en fractions de la case (0..1).
    fn fraction(&mut self, fx0: f32, fy0: f32, fx1: f32, fy1: f32) {
        let r = self.rect;
        let c = self.couleur;
        self.rectangle(r.left() + fx0 * r.width(), r.top() + fy0 * r.height(), r.left() + fx1 * r.width(), r.top() + fy1 * r.height(), c);
    }
}

/// Dessine `c` s'il fait partie des caractères pris en charge.
pub fn dessiner(c: char, case: &mut Case) -> bool {
    match c as u32 {
        0x2500..=0x257f => cadre(c as u32, case),
        0x2580..=0x259f => { bloc(c as u32, case); true }
        0x2800..=0x28ff => { braille(c as u32 - 0x2800, case); true }
        0xe0b0..=0xe0b3 => { powerline(c as u32, case); true }
        _ => false,
    }
}

// ─── Blocs ───────────────────────────────────────────────────────────────────

fn bloc(c: u32, case: &mut Case) {
    let h = |n: f32| n / 8.0;
    match c {
        0x2580 => case.fraction(0.0, 0.0, 1.0, 0.5),
        0x2581..=0x2587 => case.fraction(0.0, 1.0 - h((c - 0x2580) as f32), 1.0, 1.0),
        0x2588 => case.fraction(0.0, 0.0, 1.0, 1.0),
        0x2589..=0x258f => case.fraction(0.0, 0.0, h((0x2590 - c) as f32), 1.0),
        0x2590 => case.fraction(0.5, 0.0, 1.0, 1.0),
        0x2591..=0x2593 => {
            let part = (c - 0x2590) as f32 / 4.0;
            let couleur = melanger(case.fond, case.couleur, part);
            let r = case.rect;
            case.rectangle(r.left(), r.top(), r.right(), r.bottom(), couleur);
        }
        0x2594 => case.fraction(0.0, 0.0, 1.0, h(1.0)),
        0x2595 => case.fraction(1.0 - h(1.0), 0.0, 1.0, 1.0),
        _ => {
            // Quadrants : haut-gauche 1, haut-droit 2, bas-gauche 4, bas-droit 8.
            let bits = match c {
                0x2596 => 4, 0x2597 => 8, 0x2598 => 1, 0x2599 => 13, 0x259a => 9,
                0x259b => 7, 0x259c => 11, 0x259d => 2, 0x259e => 6, _ => 14,
            };
            for (b, (x, y)) in [(1, (0.0, 0.0)), (2, (0.5, 0.0)), (4, (0.0, 0.5)), (8, (0.5, 0.5))] {
                if bits & b != 0 { case.fraction(x, y, x + 0.5, y + 0.5); }
            }
        }
    }
}

fn melanger(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

// ─── Braille ─────────────────────────────────────────────────────────────────

fn braille(bits: u32, case: &mut Case) {
    // Points 1-2-3-7 à gauche, 4-5-6-8 à droite.
    const POSITIONS: [(u32, f32, f32); 8] = [
        (0x01, 0.0, 0.0), (0x02, 0.0, 1.0), (0x04, 0.0, 2.0), (0x40, 0.0, 3.0),
        (0x08, 1.0, 0.0), (0x10, 1.0, 1.0), (0x20, 1.0, 2.0), (0x80, 1.0, 3.0),
    ];
    let r = case.rect;
    let pas_x = r.width() / 2.0;
    let pas_y = r.height() / 4.0;
    let cote = (pas_x.min(pas_y) * 0.55).max(1.0 / case.ppp);
    for (bit, cx, cy) in POSITIONS {
        if bits & bit != 0 {
            let x = r.left() + pas_x * (cx + 0.5) - cote / 2.0;
            let y = r.top() + pas_y * (cy + 0.5) - cote / 2.0;
            let c = case.couleur;
            case.rectangle(x, y, x + cote, y + cote, c);
        }
    }
}

// ─── Powerline ───────────────────────────────────────────────────────────────

fn powerline(c: u32, case: &mut Case) {
    let r = case.rect;
    let (g, d, m) = (r.left(), r.right(), r.center().y);
    let (h, b) = (r.top(), r.bottom());
    match c {
        0xe0b0 => { case.peintre.add(Shape::convex_polygon(vec![pos2(g, h), pos2(d, m), pos2(g, b)], case.couleur, Stroke::NONE)); }
        0xe0b2 => { case.peintre.add(Shape::convex_polygon(vec![pos2(d, h), pos2(d, b), pos2(g, m)], case.couleur, Stroke::NONE)); }
        0xe0b1 => { case.peintre.add(Shape::line(vec![pos2(g, h), pos2(d, m), pos2(g, b)], Stroke::new(case.fin(), case.couleur))); }
        _ => { case.peintre.add(Shape::line(vec![pos2(d, h), pos2(g, m), pos2(d, b)], Stroke::new(case.fin(), case.couleur))); }
    }
}

// ─── Traits de cadre ─────────────────────────────────────────────────────────

/// Bras (haut, droite, bas, gauche) de U+2500 à U+257F : 0 aucun, 1 fin,
/// 2 épais, 3 double. `----` : dessiné à part (pointillés, arrondis,
/// diagonales).
const BRAS: [&str; 128] = [
    // 2500
    "0101", "0202", "1010", "2020", "----", "----", "----", "----",
    "----", "----", "----", "----", "0110", "0210", "0120", "0220",
    // 2510
    "0011", "0012", "0021", "0022", "1100", "1200", "2100", "2200",
    "1001", "1002", "2001", "2002", "1110", "1210", "2110", "1120",
    // 2520
    "2120", "2210", "1220", "2220", "1011", "1012", "2011", "1021",
    "2021", "2012", "1022", "2022", "0111", "0112", "0211", "0212",
    // 2530
    "0121", "0122", "0221", "0222", "1101", "1102", "1201", "1202",
    "2101", "2102", "2201", "2202", "1111", "1112", "1211", "1212",
    // 2540
    "2111", "1121", "2121", "2112", "2211", "1122", "1221", "2212",
    "1222", "2122", "2221", "2222", "----", "----", "----", "----",
    // 2550
    "0303", "3030", "0310", "0130", "0330", "0013", "0031", "0033",
    "1300", "3100", "3300", "1003", "3001", "3003", "1310", "3130",
    // 2560
    "3330", "1013", "3031", "3033", "0313", "0131", "0333", "1303",
    "3101", "3303", "1313", "3131", "3333", "----", "----", "----",
    // 2570
    "----", "----", "----", "----", "0001", "1000", "0100", "0010",
    "0002", "2000", "0200", "0020", "0201", "1020", "0102", "2010",
];

pub fn bras(c: u32) -> Option<[u8; 4]> {
    let code = BRAS.get((c.checked_sub(0x2500)?) as usize)?;
    if code.starts_with('-') { return None; }
    let b = code.as_bytes();
    Some([b[0] - b'0', b[1] - b'0', b[2] - b'0', b[3] - b'0'])
}

fn cadre(c: u32, case: &mut Case) -> bool {
    if let Some(b) = bras(c) {
        traits(b, case);
        return true;
    }
    let fin = case.fin();
    let r = case.rect;
    let couleur = case.couleur;
    match c {
        // Pointillés : horizontaux puis verticaux, fins puis épais.
        0x2504 | 0x2505 | 0x2508 | 0x2509 | 0x254c | 0x254d => {
            let n = match c { 0x2504 | 0x2505 => 3, 0x2508 | 0x2509 => 4, _ => 2 };
            let t = if c % 2 == 1 { fin * 2.0 } else { fin };
            let y = case.px(r.center().y - t / 2.0);
            let pas = r.width() / n as f32;
            for i in 0..n {
                let x = r.left() + pas * i as f32;
                case.rectangle(x + pas * 0.2, y, x + pas * 0.8, y + t, couleur);
            }
        }
        0x2506 | 0x2507 | 0x250a | 0x250b | 0x254e | 0x254f => {
            let n = match c { 0x2506 | 0x2507 => 3, 0x250a | 0x250b => 4, _ => 2 };
            let t = if c % 2 == 1 { fin * 2.0 } else { fin };
            let x = case.px(r.center().x - t / 2.0);
            let pas = r.height() / n as f32;
            for i in 0..n {
                let y = r.top() + pas * i as f32;
                case.rectangle(x, y + pas * 0.2, x + t, y + pas * 0.8, couleur);
            }
        }
        // Coins arrondis ╭ ╮ ╯ ╰.
        0x256d..=0x2570 => {
            let (cx, cy) = (r.center().x, r.center().y);
            let rayon = (r.width() / 2.0).min(r.height() / 2.0);
            // Direction verticale (bas ou haut) et horizontale (droite ou gauche).
            let (sy, sx) = match c { 0x256d => (1.0, 1.0), 0x256e => (1.0, -1.0), 0x256f => (-1.0, -1.0), _ => (-1.0, 1.0) };
            let centre = Pos2::new(cx + sx * rayon, cy + sy * rayon);
            let mut points = vec![pos2(cx, if sy > 0.0 { r.bottom() } else { r.top() })];
            for i in 0..=12 {
                let a = std::f32::consts::FRAC_PI_2 * i as f32 / 12.0;
                points.push(pos2(centre.x - sx * rayon * a.cos(), centre.y - sy * rayon * a.sin()));
            }
            points.push(pos2(if sx > 0.0 { r.right() } else { r.left() }, cy));
            case.peintre.add(Shape::line(points, Stroke::new(fin, couleur)));
        }
        0x2571..=0x2573 => {
            let trait_ = Stroke::new(fin, couleur);
            if c != 0x2572 { case.peintre.line_segment([r.left_bottom(), r.right_top()], trait_); }
            if c != 0x2571 { case.peintre.line_segment([r.left_top(), r.right_bottom()], trait_); }
        }
        _ => return false,
    }
    true
}

/// Dessine les bras (haut, droite, bas, gauche) : fins, épais ou doubles,
/// raccordés au centre.
fn traits(b: [u8; 4], case: &mut Case) {
    let [haut, droite, bas, gauche] = b;
    let r = case.rect;
    let fin = case.fin();
    let epaisseur = |w: u8| if w == 2 { fin * 2.0 } else { fin };
    // Écart des traits doubles par rapport au centre.
    let g = case.px(fin * 1.5).max(fin + 1.0 / case.ppp);
    let cx = case.px(r.center().x);
    let cy = case.px(r.center().y);
    let couleur = case.couleur;
    let double_h = droite == 3 || gauche == 3;
    let double_v = haut == 3 || bas == 3;
    // Demi-épaisseur maximale des bras perpendiculaires.
    let e_h = [gauche, droite].iter().filter(|&&w| w == 1 || w == 2).map(|&w| epaisseur(w)).fold(0.0f32, f32::max) / 2.0;
    let e_v = [haut, bas].iter().filter(|&&w| w == 1 || w == 2).map(|&w| epaisseur(w)).fold(0.0f32, f32::max) / 2.0;
    // Position d'un trait double voisin : `loin` pour la ligne au-delà du centre.
    let decalage = |w: u8, signe: f32| if w == 3 { signe * g } else { 0.0 };

    // Bras simples (fins ou épais).
    for (dir, w) in [(0, haut), (1, droite), (2, bas), (3, gauche)] {
        if w != 1 && w != 2 { continue; }
        let t = epaisseur(w);
        let vertical = dir == 0 || dir == 2;
        // Jusqu'où aller vers le centre.
        let (perp_double, traversant, oppose) = if vertical {
            (double_h, gauche == 3 && droite == 3, if dir == 0 { bas } else { haut })
        } else {
            (double_v, haut == 3 && bas == 3, if dir == 1 { gauche } else { droite })
        };
        let portee = if perp_double {
            if traversant && oppose == 0 { -g } else { g + fin / 2.0 }
        } else {
            (if vertical { e_h } else { e_v }).max(t / 2.0)
        };
        match dir {
            0 => case.rectangle(cx - t / 2.0, r.top(), cx + t / 2.0, cy + portee, couleur),
            2 => case.rectangle(cx - t / 2.0, cy - portee, cx + t / 2.0, r.bottom(), couleur),
            1 => case.rectangle(cx - portee, cy - t / 2.0, r.right(), cy + t / 2.0, couleur),
            _ => case.rectangle(r.left(), cy - t / 2.0, cx + portee, cy + t / 2.0, couleur),
        }
    }

    // Bras doubles : deux traits à ±g, raccordés selon les bras voisins.
    let demi = fin / 2.0;
    // Pour un bras horizontal : abscisse où commence (côté centre) la ligne du
    // haut (`signe` = -1) ou du bas (+1).
    let depart_h = |signe: f32, cote: f32| -> f32 {
        // `cote` : +1 pour le bras droit, -1 pour le gauche.
        let (meme, autre) = if signe < 0.0 { (haut, bas) } else { (bas, haut) };
        let oppose = if cote > 0.0 { gauche } else { droite };
        if meme != 0 {
            cx + cote * (decalage(meme, 1.0) - demi)
        } else if oppose != 0 {
            cx - cote * demi
        } else if autre != 0 {
            cx - cote * (decalage(autre, 1.0) + demi)
        } else {
            cx - cote * demi
        }
    };
    let depart_v = |signe: f32, cote: f32| -> f32 {
        // `signe` : -1 ligne de gauche, +1 de droite ; `cote` : +1 bras du bas, -1 du haut.
        let (meme, autre) = if signe < 0.0 { (gauche, droite) } else { (droite, gauche) };
        let oppose = if cote > 0.0 { haut } else { bas };
        if meme != 0 {
            cy + cote * (decalage(meme, 1.0) - demi)
        } else if oppose != 0 {
            cy - cote * demi
        } else if autre != 0 {
            cy - cote * (decalage(autre, 1.0) + demi)
        } else {
            cy - cote * demi
        }
    };
    if droite == 3 {
        for signe in [-1.0, 1.0] {
            let y = cy + signe * g;
            case.rectangle(depart_h(signe, 1.0), y - demi, r.right(), y + demi, couleur);
        }
    }
    if gauche == 3 {
        for signe in [-1.0, 1.0] {
            let y = cy + signe * g;
            case.rectangle(r.left(), y - demi, depart_h(signe, -1.0), y + demi, couleur);
        }
    }
    if bas == 3 {
        for signe in [-1.0, 1.0] {
            let x = cx + signe * g;
            case.rectangle(x - demi, depart_v(signe, 1.0), x + demi, r.bottom(), couleur);
        }
    }
    if haut == 3 {
        for signe in [-1.0, 1.0] {
            let x = cx + signe * g;
            case.rectangle(x - demi, r.top(), x + demi, depart_v(signe, -1.0), couleur);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_des_bras() {
        assert_eq!(bras('─' as u32), Some([0, 1, 0, 1]));
        assert_eq!(bras('┏' as u32), Some([0, 2, 2, 0]));
        assert_eq!(bras('╋' as u32), Some([2, 2, 2, 2]));
        assert_eq!(bras('╔' as u32), Some([0, 3, 3, 0]));
        assert_eq!(bras('╟' as u32), Some([3, 1, 3, 0]));
        assert_eq!(bras('╪' as u32), Some([1, 3, 1, 3]));
        assert_eq!(bras('╼' as u32), Some([0, 2, 0, 1]));
        assert_eq!(bras('╭' as u32), None);
        assert_eq!(bras('┄' as u32), None);
        // Chaque bras simple de la table a son symétrique cohérent.
        for c in 0x2500..=0x257f {
            if let Some(b) = bras(c) {
                assert!(b.iter().any(|&w| w > 0), "{c:x}");
                assert!(b.iter().all(|&w| w <= 3), "{c:x}");
            }
        }
    }

    /// Rendu dans un maillage de test : les rectangles produits doivent
    /// rester dans la case.
    #[test]
    fn dessins_dans_la_case() {
        let ctx = egui::Context::default();
        let peintre = Painter::new(ctx, egui::LayerId::background(), Rect::EVERYTHING);
        let rect = Rect::from_min_size(pos2(10.0, 20.0), egui::vec2(9.0, 18.0));
        for c in (0x2500..=0x259f).chain(0x2800..=0x28ff) {
            let mut maillage = Mesh::default();
            let mut case = Case { rect, couleur: Color32::WHITE, fond: Color32::BLACK, ppp: 1.0, maillage: &mut maillage, peintre: &peintre };
            assert!(dessiner(char::from_u32(c).unwrap(), &mut case), "{c:x}");
            for v in &maillage.vertices {
                assert!(rect.expand(0.51).contains(v.pos), "{c:x} : {:?} hors de {rect:?}", v.pos);
            }
        }
    }
}
