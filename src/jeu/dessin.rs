//! Commandes de dessin d'une image de jeu, et leur rendu en formes egui.
//!
//! Les fonctions de dessin du script (`cercle`, `rectangle`, `dessiner_image`…)
//! n'écrivent rien à l'écran : elles ajoutent une [`Cmd`] à la liste de l'image
//! en cours, en coordonnées **logiques** (la résolution donnée à `jeu_ouvrir`),
//! caméra et transformations déjà appliquées. Au moment de peindre, [`rendre`]
//! convertit la liste en formes egui, en plaçant la zone logique dans la
//! fenêtre (mise à l'échelle et bandes noires selon le mode).

use std::collections::HashMap;

use egui::epaint::{CornerRadius, Mesh, PathStroke, RectShape, StrokeKind, TextShape};
use egui::{Color32, FontFamily, FontId, Pos2, Rect, Shape, Stroke, TextureHandle, TextureId, Vec2};

/// Transformation affine du plan : `x' = a·x + c·y + e`, `y' = b·x + d·y + f`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trans {
    pub a: f32,
    pub b: f32,
    pub c: f32,
    pub d: f32,
    pub e: f32,
    pub f: f32,
}

impl Default for Trans {
    fn default() -> Self {
        Trans::IDENTITE
    }
}

impl Trans {
    pub const IDENTITE: Trans = Trans { a: 1.0, b: 0.0, c: 0.0, d: 1.0, e: 0.0, f: 0.0 };

    pub fn translation(x: f32, y: f32) -> Trans {
        Trans { e: x, f: y, ..Trans::IDENTITE }
    }
    /// Rotation de `angle` radians (sens horaire à l'écran, l'axe y descendant).
    pub fn rotation(angle: f32) -> Trans {
        let (s, c) = angle.sin_cos();
        Trans { a: c, b: s, c: -s, d: c, e: 0.0, f: 0.0 }
    }
    pub fn echelle(sx: f32, sy: f32) -> Trans {
        Trans { a: sx, d: sy, ..Trans::IDENTITE }
    }
    /// `self ∘ autre` : applique `autre` d'abord, puis `self`.
    pub fn puis(self, autre: Trans) -> Trans {
        Trans {
            a: self.a * autre.a + self.c * autre.b,
            b: self.b * autre.a + self.d * autre.b,
            c: self.a * autre.c + self.c * autre.d,
            d: self.b * autre.c + self.d * autre.d,
            e: self.a * autre.e + self.c * autre.f + self.e,
            f: self.b * autre.e + self.d * autre.f + self.f,
        }
    }
    pub fn appliquer(&self, p: Pos2) -> Pos2 {
        Pos2::new(self.a * p.x + self.c * p.y + self.e, self.b * p.x + self.d * p.y + self.f)
    }
    /// Applique la partie linéaire seulement (vecteur, sans translation).
    pub fn appliquer_vecteur(&self, v: Vec2) -> Vec2 {
        Vec2::new(self.a * v.x + self.c * v.y, self.b * v.x + self.d * v.y)
    }
    pub fn determinant(&self) -> f32 {
        self.a * self.d - self.b * self.c
    }
    /// Facteur d'échelle moyen (racine du déterminant).
    pub fn facteur(&self) -> f32 {
        self.determinant().abs().sqrt()
    }
    /// Angle de rotation (radians).
    pub fn angle(&self) -> f32 {
        self.b.atan2(self.a)
    }
    /// Rotation + échelle uniforme (+ translation) : les cercles restent des cercles.
    pub fn similitude(&self) -> bool {
        (self.a - self.d).abs() < 1e-4 && (self.b + self.c).abs() < 1e-4
    }
    /// Sans rotation ni miroir : les rectangles restent alignés sur les axes.
    pub fn alignee(&self) -> bool {
        self.b.abs() < 1e-6 && self.c.abs() < 1e-6 && self.a > 0.0 && self.d > 0.0
    }
    pub fn inverse(&self) -> Option<Trans> {
        let det = self.determinant();
        if det.abs() < 1e-12 {
            return None;
        }
        let (a, b, c, d) = (self.d / det, -self.b / det, -self.c / det, self.a / det);
        Some(Trans { a, b, c, d, e: -(a * self.e + c * self.f), f: -(b * self.e + d * self.f) })
    }
}

/// Style d'une forme : remplissage et/ou contour (épaisseur, couleur).
#[derive(Clone, Copy, Debug)]
pub struct Style {
    pub rempli: Option<Color32>,
    pub contour: Option<(f32, Color32)>,
}

impl Style {
    pub fn plein(c: Color32) -> Style {
        Style { rempli: Some(c), contour: None }
    }
    pub fn trait_(epaisseur: f32, c: Color32) -> Style {
        Style { rempli: None, contour: Some((epaisseur, c)) }
    }
}

/// Une commande de dessin, en coordonnées logiques.
#[derive(Clone, Debug)]
pub enum Cmd {
    /// Remplit toute la zone de jeu.
    Effacer(Color32),
    Cercle { centre: Pos2, rayon: f32, style: Style },
    /// Rectangle tourné de `angle` radians autour de son centre.
    Rect { rect: Rect, arrondi: f32, angle: f32, style: Style },
    /// Polygone quelconque (même concave) ; `ferme` faux : ligne brisée.
    Poly { points: Vec<Pos2>, ferme: bool, style: Style },
    Ligne { a: Pos2, b: Pos2, epaisseur: f32, couleur: Color32 },
    /// Triangles colorés (dégradés).
    Maillage { sommets: Vec<(Pos2, Color32)>, indices: Vec<u32> },
    Texte {
        pos: Pos2,
        texte: String,
        taille: f32,
        couleur: Color32,
        angle: f32,
        /// Point d'ancrage dans la boîte du texte (0,0 = haut gauche, 1,1 = bas droite).
        ancre: Vec2,
        police: Option<String>,
        largeur_max: Option<f32>,
    },
    /// Quadrilatère texturé : coins haut-gauche, haut-droite, bas-droite, bas-gauche.
    Image { id: u64, coins: [Pos2; 4], uv: Rect, teinte: Color32 },
    /// Scène 3D de l'image (rendue sur toute la zone de jeu, à cette place dans l'ordre).
    Scene3d(std::sync::Arc<super::trois_d::Scene>),
}

/// Placement de la zone logique dans la fenêtre : `ecran = origine + echelle · logique`
/// (échelle uniforme, sauf en mode `Etirer`).
#[derive(Clone, Copy, Debug)]
pub struct Placement {
    pub origine: Pos2,
    pub echelle: Vec2,
    pub zone: Rect,
}

impl Placement {
    pub fn vers_ecran(&self, p: Pos2) -> Pos2 {
        self.origine + p.to_vec2() * self.echelle
    }
    pub fn vers_logique(&self, p: Pos2) -> Pos2 {
        ((p - self.origine) / self.echelle).to_pos2()
    }
    /// Échelle des épaisseurs et des rayons.
    pub fn uniforme(&self) -> f32 {
        self.echelle.x.min(self.echelle.y)
    }
    pub fn etire(&self) -> bool {
        (self.echelle.x - self.echelle.y).abs() > 1e-4
    }
}

/// Comment la zone logique remplit la fenêtre.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModeEchelle {
    /// Garde les proportions, bandes noires si besoin (par défaut).
    Ajuster,
    /// Garde les proportions, facteur entier (pixel art net).
    Pixel,
    /// Déforme pour remplir toute la fenêtre.
    Etirer,
    /// La zone logique suit la taille de la fenêtre (1 point = 1 unité).
    Aucune,
}

impl ModeEchelle {
    pub fn depuis_nom(nom: &str) -> Option<ModeEchelle> {
        match super::couleur::normaliser_nom(nom).as_str() {
            "ajuster" | "adapter" | "fit" => Some(ModeEchelle::Ajuster),
            "pixel" | "pixels" | "entier" => Some(ModeEchelle::Pixel),
            "etirer" | "stretch" => Some(ModeEchelle::Etirer),
            "aucune" | "aucun" | "fenetre" | "none" => Some(ModeEchelle::Aucune),
            _ => None,
        }
    }
}

/// Place une zone logique `logique` dans l'écran `ecran` selon `mode`.
pub fn placer(ecran: Rect, logique: Vec2, mode: ModeEchelle) -> Placement {
    let (lx, ly) = (logique.x.max(1.0), logique.y.max(1.0));
    let ex = ecran.width() / lx;
    let ey = ecran.height() / ly;
    let s = match mode {
        ModeEchelle::Ajuster => ex.min(ey),
        ModeEchelle::Pixel => {
            let s = ex.min(ey);
            if s >= 1.0 { s.floor() } else { s }
        }
        ModeEchelle::Etirer => ex,
        ModeEchelle::Aucune => 1.0,
    };
    let (sx, sy) = if mode == ModeEchelle::Etirer { (ex, ey) } else { (s, s) };
    let taille = Vec2::new(lx * sx, ly * sy);
    let origine = match mode {
        ModeEchelle::Aucune | ModeEchelle::Etirer => ecran.min,
        _ => (ecran.center() - taille / 2.0).round(),
    };
    Placement { origine, echelle: Vec2::new(sx, sy), zone: Rect::from_min_size(origine, taille) }
}

/// Textures egui des images du script, par contexte egui (fenêtre ou rendu
/// sans fenêtre) : chargées à la première utilisation, rechargées quand
/// l'image a changé (`image_definir_pixel`…).
#[derive(Default)]
pub struct CacheTextures {
    textures: HashMap<u64, (u64, TextureHandle)>,
    polices_version: u64,
}

impl CacheTextures {
    fn texture(&mut self, ctx: &egui::Context, id: u64) -> Option<TextureId> {
        super::images::avec_image(id, |img| {
            match self.textures.get_mut(&id) {
                Some((version, poignee)) if *version == img.version => Some(poignee.id()),
                Some((version, poignee)) => {
                    poignee.set(img.pixels.clone(), img.options());
                    *version = img.version;
                    Some(poignee.id())
                }
                None => {
                    let poignee = ctx.load_texture(format!("fari_image_{id}"), img.pixels.clone(), img.options());
                    let tid = poignee.id();
                    self.textures.insert(id, (img.version, poignee));
                    Some(tid)
                }
            }
        })
        .flatten()
    }

    /// Libère les textures des images supprimées par le script.
    fn nettoyer(&mut self) {
        self.textures.retain(|id, _| super::images::existe(*id));
    }

    /// Installe les polices chargées par le script si elles ont changé.
    pub fn polices(&mut self, ctx: &egui::Context) {
        let version = super::images::polices_version();
        if version != self.polices_version {
            self.polices_version = version;
            ctx.set_fonts(super::images::definitions_polices());
        }
    }
}

/// Famille de police d'un texte : nom chargé par `police_charger`, ou
/// `"mono"` / `"normale"`.
fn famille(ctx: &egui::Context, police: &Option<String>) -> FontFamily {
    match police.as_deref() {
        None | Some("normale") | Some("proportionnelle") => FontFamily::Proportional,
        Some("mono") | Some("monospace") | Some("chasse_fixe") => FontFamily::Monospace,
        // Une police chargée n'est connue d'egui qu'à la passe suivante :
        // d'ici là, la police normale (egui paniquerait sur un nom inconnu).
        Some(nom) if super::images::police_existe(nom) => {
            let f = FontFamily::Name(nom.into());
            if ctx.fonts(|fo| fo.families().contains(&f)) { f } else { FontFamily::Proportional }
        }
        Some(_) => FontFamily::Proportional,
    }
}

/// Taille (logique) d'un texte, pour `texte_mesurer`.
pub fn mesurer_texte(ctx: &egui::Context, texte: &str, taille: f32, police: &Option<String>, largeur_max: Option<f32>) -> Vec2 {
    let fid = FontId::new(taille.max(1.0), famille(ctx, police));
    let galley = ctx.fonts_mut(|f| f.layout(texte.to_string(), fid, Color32::WHITE, largeur_max.unwrap_or(f32::INFINITY)));
    galley.size()
}

/// Convertit les commandes en formes egui, dans `painter` (déjà découpé sur la
/// zone de jeu).
pub fn rendre(
    ctx: &egui::Context,
    painter: &egui::Painter,
    cmds: &[Cmd],
    placement: Placement,
    cache: &mut CacheTextures,
    rendu3d: &mut dyn FnMut(&std::sync::Arc<super::trois_d::Scene>, Rect) -> Option<Shape>,
) {
    cache.polices(ctx);
    let s = placement.uniforme();
    let etire = placement.etire();
    let ecran = |p: Pos2| placement.vers_ecran(p);
    let epaisseur = |e: f32| (e * s).max(0.0);
    let mut formes: Vec<Shape> = Vec::with_capacity(cmds.len());

    for cmd in cmds {
        match cmd {
            Cmd::Effacer(c) => formes.push(Shape::rect_filled(placement.zone, 0.0, *c)),
            Cmd::Cercle { centre, rayon, style } if !etire => {
                let (c, r) = (ecran(*centre), rayon * s);
                if let Some(f) = style.rempli {
                    formes.push(Shape::circle_filled(c, r, f));
                }
                if let Some((e, col)) = style.contour {
                    formes.push(Shape::circle_stroke(c, r, Stroke::new(epaisseur(e), col)));
                }
            }
            Cmd::Cercle { centre, rayon, style } => {
                let pts = super::geometrie::points_ellipse(*centre, Vec2::splat(*rayon), 0.0, *rayon * placement.echelle.max_elem());
                poly(&mut formes, pts.into_iter().map(ecran).collect(), true, *style, s);
            }
            Cmd::Rect { rect, arrondi, angle, style } if !etire => {
                let r = Rect::from_min_max(ecran(rect.min), ecran(rect.max));
                let rayon = CornerRadius::from((arrondi * s).clamp(0.0, 255.0));
                let contour = style.contour.map(|(e, c)| Stroke::new(epaisseur(e), c)).unwrap_or(Stroke::NONE);
                let mut forme = RectShape::new(r, rayon, style.rempli.unwrap_or(Color32::TRANSPARENT), contour, StrokeKind::Middle);
                forme.angle = *angle;
                formes.push(Shape::Rect(forme));
            }
            Cmd::Rect { rect, angle, style, .. } => {
                let centre = rect.center();
                let rot = Trans::translation(centre.x, centre.y).puis(Trans::rotation(*angle)).puis(Trans::translation(-centre.x, -centre.y));
                let pts = [rect.left_top(), rect.right_top(), rect.right_bottom(), rect.left_bottom()]
                    .map(|p| ecran(rot.appliquer(p)))
                    .to_vec();
                poly(&mut formes, pts, true, *style, s);
            }
            Cmd::Poly { points, ferme, style } => {
                poly(&mut formes, points.iter().map(|p| ecran(*p)).collect(), *ferme, *style, s);
            }
            Cmd::Ligne { a, b, epaisseur: e, couleur } => {
                formes.push(Shape::line_segment([ecran(*a), ecran(*b)], Stroke::new(epaisseur(*e), *couleur)));
            }
            Cmd::Maillage { sommets, indices } => {
                let mut m = Mesh::default();
                for (p, c) in sommets {
                    m.colored_vertex(ecran(*p), *c);
                }
                m.indices.extend_from_slice(indices);
                formes.push(Shape::mesh(m));
            }
            Cmd::Texte { pos, texte, taille, couleur, angle, ancre, police, largeur_max } => {
                let fid = FontId::new((taille * s).max(1.0), famille(ctx, police));
                let largeur = largeur_max.map(|l| l * s).unwrap_or(f32::INFINITY);
                let galley = ctx.fonts_mut(|f| f.layout(texte.clone(), fid, *couleur, largeur));
                // Décalage de l'ancre, tourné avec le texte.
                let decalage = -(galley.size() * *ancre);
                let rot = Trans::rotation(*angle).appliquer_vecteur(decalage);
                let coin = ecran(*pos) + rot;
                formes.push(Shape::Text(TextShape::new(coin, galley, *couleur).with_angle(*angle)));
            }
            Cmd::Image { id, coins, uv, teinte } => {
                if let Some(tid) = cache.texture(ctx, *id) {
                    let mut m = Mesh::with_texture(tid);
                    let uvs = [uv.left_top(), uv.right_top(), uv.right_bottom(), uv.left_bottom()];
                    for (p, t) in coins.iter().zip(uvs) {
                        m.vertices.push(egui::epaint::Vertex { pos: ecran(*p), uv: t, color: *teinte });
                    }
                    m.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
                    formes.push(Shape::mesh(m));
                }
            }
            Cmd::Scene3d(scene) => {
                let zone = Rect::from_min_max(placement.vers_ecran(scene.zone.min), placement.vers_ecran(scene.zone.max));
                if let Some(forme) = rendu3d(scene, zone) {
                    formes.push(forme);
                }
            }
        }
    }
    painter.extend(formes);
    cache.nettoyer();
}

/// Polygone (rempli et/ou contour), déjà en coordonnées écran.
fn poly(formes: &mut Vec<Shape>, pts: Vec<Pos2>, ferme: bool, style: Style, s: f32) {
    if pts.len() < 2 {
        return;
    }
    if let (Some(c), true) = (style.rempli, ferme && pts.len() >= 3) {
        if super::geometrie::convexe(&pts) {
            formes.push(Shape::convex_polygon(pts.clone(), c, Stroke::NONE));
        } else {
            let mut m = Mesh::default();
            for p in &pts {
                m.colored_vertex(*p, c);
            }
            m.indices = super::geometrie::trianguler(&pts);
            formes.push(Shape::mesh(m));
        }
    }
    if let Some((e, c)) = style.contour {
        let trait_ = PathStroke::new((e * s).max(0.0), c);
        formes.push(if ferme { Shape::closed_line(pts, trait_) } else { Shape::line(pts, trait_) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn proche(a: Pos2, b: Pos2) -> bool {
        (a - b).length() < 1e-4
    }

    #[test]
    fn composition_et_inverse() {
        let t = Trans::translation(10.0, 5.0).puis(Trans::rotation(std::f32::consts::FRAC_PI_2)).puis(Trans::echelle(2.0, 2.0));
        // (1, 0) → échelle (2, 0) → rotation 90° (0, 2) → translation (10, 7)
        assert!(proche(t.appliquer(Pos2::new(1.0, 0.0)), Pos2::new(10.0, 7.0)));
        let inv = t.inverse().unwrap();
        assert!(proche(inv.appliquer(Pos2::new(10.0, 7.0)), Pos2::new(1.0, 0.0)));
        assert!(t.similitude());
        assert!(!t.alignee());
        assert!((t.facteur() - 2.0).abs() < 1e-4);
        assert!((t.angle() - std::f32::consts::FRAC_PI_2).abs() < 1e-4);
        assert!(!Trans::echelle(2.0, 1.0).similitude());
        assert!(Trans::echelle(0.0, 1.0).inverse().is_none());
    }

    #[test]
    fn placement_modes() {
        let ecran = Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 500.0));
        let p = placer(ecran, Vec2::new(400.0, 300.0), ModeEchelle::Ajuster);
        assert!((p.uniforme() - 500.0 / 300.0).abs() < 1e-4);
        assert!((p.zone.center().x - 500.0).abs() < 1.0);
        let p = placer(ecran, Vec2::new(400.0, 200.0), ModeEchelle::Pixel);
        assert_eq!(p.uniforme(), 2.0);
        assert!(proche(p.vers_logique(p.vers_ecran(Pos2::new(3.0, 4.0))), Pos2::new(3.0, 4.0)));
        let p = placer(ecran, Vec2::new(500.0, 100.0), ModeEchelle::Etirer);
        assert_eq!(p.echelle, Vec2::new(2.0, 5.0));
        assert!(proche(p.vers_logique(p.vers_ecran(Pos2::new(3.0, 4.0))), Pos2::new(3.0, 4.0)));
        let p = placer(ecran, Vec2::new(10.0, 10.0), ModeEchelle::Aucune);
        assert_eq!(p.uniforme(), 1.0);
        assert_eq!(ModeEchelle::depuis_nom("Étirer"), Some(ModeEchelle::Etirer));
    }
}
