//! Rastériseur logiciel des images egui : peint sur le processeur ce que la
//! carte graphique peindrait. Il sert à la fenêtre de jeu en rendu
//! « logiciel » (machines sans vraie carte graphique, où llvmpipe coûte bien
//! plus cher) et au jeu sans fenêtre (tests, captures).
//!
//! Il suit les règles du rendu d'egui sur carte graphique (egui-wgpu) :
//! - triangles échantillonnés au centre des pixels, avec la règle
//!   « haut-gauche » : deux triangles qui partagent un côté ne peignent
//!   jamais deux fois le même pixel, ni ne laissent de trou ;
//! - couleurs des sommets interpolées en sRGB prémultiplié (« gamma ») ;
//! - textures en sRGB prémultiplié filtrées telles quelles (format
//!   `Rgba8Unorm` d'egui-wgpu), au plus proche ou en bilinéaire, bords
//!   étirés, répétés ou en miroir ; le filtre de réduction s'applique quand
//!   un texel couvre moins d'un pixel ;
//! - mélange prémultiplié : `dst = src + dst × (1 − α)` ;
//! - découpe arrondie au pixel près, comme le « scissor » d'egui-wgpu.
//!
//! L'image est opaque (fond effacé d'abord, comme la fenêtre d'eframe) et
//! rangée en `0x00RRGGBB`, le format qu'attend `softbuffer`. Une grande
//! image est découpée en bandes horizontales peintes en parallèle : chaque
//! pixel reçoit les mêmes opérations dans le même ordre, le résultat ne
//! dépend pas du nombre de fils.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use egui::epaint::{ClippedPrimitive, Mesh, Primitive, Vertex};
use egui::{Color32, ColorImage, ImageData, TextureFilter, TextureId, TextureOptions, TextureWrapMode, TexturesDelta};

// ─── Textures ────────────────────────────────────────────────────────────

struct Texture {
    image: Arc<ColorImage>,
    options: TextureOptions,
}

/// Textures egui gardées en mémoire, mises à jour à chaque passe.
#[derive(Default)]
pub struct Textures {
    textures: HashMap<TextureId, Texture>,
    /// Libérées par la dernière passe : elles le sont pour de bon à la
    /// suivante, pour qu'une capture puisse encore repeindre la dernière image.
    a_liberer: Vec<TextureId>,
}

impl Textures {
    /// Applique les changements de textures d'une passe egui (avant de la peindre).
    pub fn appliquer(&mut self, delta: &TexturesDelta) {
        for id in self.a_liberer.drain(..) {
            self.textures.remove(&id);
        }
        for (id, d) in &delta.set {
            let ImageData::Color(image) = &d.image;
            match (d.pos, self.textures.get_mut(id)) {
                (Some([x0, y0]), Some(t)) => {
                    let cible = Arc::make_mut(&mut t.image);
                    let [tl, th] = cible.size;
                    let [pl, ph] = image.size;
                    for y in 0..ph.min(th.saturating_sub(y0)) {
                        let n = pl.min(tl.saturating_sub(x0));
                        let debut = (y0 + y) * tl + x0;
                        cible.pixels[debut..debut + n].copy_from_slice(&image.pixels[y * pl..y * pl + n]);
                    }
                    t.options = d.options;
                }
                _ => {
                    self.textures.insert(*id, Texture { image: image.clone(), options: d.options });
                }
            }
        }
        self.a_liberer.extend_from_slice(&delta.free);
    }

    #[cfg(test)]
    fn nombre(&self) -> usize {
        self.textures.len()
    }
}

/// Vue d'une texture pour l'échantillonnage (coordonnées en texels).
struct Tex<'a> {
    px: &'a [Color32],
    l: i32,
    h: i32,
    options: TextureOptions,
}

#[inline]
fn rgba(c: Color32) -> [f32; 4] {
    [c.r() as f32, c.g() as f32, c.b() as f32, c.a() as f32]
}

#[inline]
fn replier(i: i32, n: i32, mode: TextureWrapMode) -> usize {
    (match mode {
        TextureWrapMode::ClampToEdge => i.clamp(0, n - 1),
        TextureWrapMode::Repeat => i.rem_euclid(n),
        TextureWrapMode::MirroredRepeat => {
            let p = i.rem_euclid(2 * n);
            if p < n { p } else { 2 * n - 1 - p }
        }
    }) as usize
}

impl Tex<'_> {
    #[inline]
    fn texel(&self, x: i32, y: i32) -> Color32 {
        let mode = self.options.wrap_mode;
        self.px[replier(y, self.h, mode) * self.l as usize + replier(x, self.l, mode)]
    }

    /// Couleur en `(u, v)` (texels), 0–255 prémultipliée.
    #[inline]
    fn echantillon(&self, u: f32, v: f32, filtre: TextureFilter) -> [f32; 4] {
        match filtre {
            TextureFilter::Nearest => rgba(self.texel(u.floor() as i32, v.floor() as i32)),
            TextureFilter::Linear => {
                let (fx, fy) = (u - 0.5, v - 0.5);
                let (x0, y0) = (fx.floor(), fy.floor());
                let (ax, ay) = (fx - x0, fy - y0);
                let (x0, y0) = (x0 as i32, y0 as i32);
                let a = rgba(self.texel(x0, y0));
                let b = rgba(self.texel(x0 + 1, y0));
                let c = rgba(self.texel(x0, y0 + 1));
                let d = rgba(self.texel(x0 + 1, y0 + 1));
                let mut r = [0.0; 4];
                for k in 0..4 {
                    let haut = a[k] + (b[k] - a[k]) * ax;
                    let bas = c[k] + (d[k] - c[k]) * ax;
                    r[k] = haut + (bas - haut) * ay;
                }
                r
            }
        }
    }
}

// ─── Pixels ──────────────────────────────────────────────────────────────

#[inline]
fn emballer(r: u32, g: u32, b: u32) -> u32 {
    (r << 16) | (g << 8) | b
}

#[inline]
fn octet(v: f32) -> u32 {
    // Arrondi au plus proche, comme l'écriture d'un flottant dans un tampon 8 bits.
    ((v + 0.5) as u32).min(255)
}

/// Mélange `src` (0–255, prémultiplié) sur le pixel `d`.
#[inline]
fn melanger(d: u32, src: [f32; 4]) -> u32 {
    let k = 1.0 - src[3] * (1.0 / 255.0);
    let r = ((d >> 16) & 255) as f32;
    let g = ((d >> 8) & 255) as f32;
    let b = (d & 255) as f32;
    emballer(octet(src[0] + r * k), octet(src[1] + g * k), octet(src[2] + b * k))
}

/// Convertit une image `0x00RRGGBB` en image egui (opaque).
pub fn vers_image(pixels: &[u32], l: usize, h: usize) -> ColorImage {
    let px = pixels[..l * h].iter().map(|p| Color32::from_rgb((p >> 16) as u8, (p >> 8) as u8, *p as u8)).collect();
    ColorImage::new([l, h], px)
}

// ─── Peinture ────────────────────────────────────────────────────────────

/// Rectangle de pixels `[x0, x1) × [y0, y1)`.
#[derive(Clone, Copy, Debug)]
pub(super) struct Decoupe {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

/// Bande de lignes `[y0, y1)` de l'image, à peindre par un fil.
struct Bande<'a> {
    px: &'a mut [u32],
    l: usize,
    y0: i32,
    y1: i32,
}

fn fils_disponibles() -> usize {
    static N: OnceLock<usize> = OnceLock::new();
    *N.get_or_init(|| std::thread::available_parallelism().map_or(1, |n| n.get()).min(4))
}

/// Nombre de fils pour une image `l × h` : un seul pour une petite image
/// (lancer un fil coûterait plus qu'il ne rapporte).
fn fils_pour(l: usize, h: usize) -> usize {
    if l * h < 200_000 { 1 } else { fils_disponibles().min(h / 32).max(1) }
}

/// Peint `primitives` (en points ; `ppp` pixels par point) dans `pixels`
/// (`l × h`, `0x00RRGGBB`), effacé d'abord avec `fond`.
pub fn peindre(primitives: &[ClippedPrimitive], textures: &Textures, ppp: f32, pixels: &mut [u32], l: usize, h: usize, fond: Color32) {
    peindre_avec(primitives, textures, ppp, pixels, l, h, fond, fils_pour(l, h));
}

#[allow(clippy::too_many_arguments)]
fn peindre_avec(primitives: &[ClippedPrimitive], textures: &Textures, ppp: f32, pixels: &mut [u32], l: usize, h: usize, fond: Color32, fils: usize) {
    let pixels = &mut pixels[..l * h];
    pixels.fill(emballer(fond.r() as u32, fond.g() as u32, fond.b() as u32));
    if l == 0 || h == 0 {
        return;
    }
    let lots = preparer(primitives, textures, ppp, l, h);
    if lots.is_empty() {
        return;
    }
    if fils <= 1 {
        peindre_bande(&lots, ppp, &mut Bande { px: pixels, l, y0: 0, y1: h as i32 });
        return;
    }
    let par_bande = h.div_ceil(fils);
    std::thread::scope(|s| {
        let mut bandes: Vec<Bande> = pixels
            .chunks_mut(par_bande * l)
            .enumerate()
            .map(|(i, px)| {
                let y0 = (i * par_bande) as i32;
                Bande { y1: y0 + (px.len() / l) as i32, px, l, y0 }
            })
            .collect();
        let derniere = bandes.pop();
        for mut b in bandes {
            let lots = &lots;
            s.spawn(move || peindre_bande(lots, ppp, &mut b));
        }
        if let Some(mut b) = derniere {
            peindre_bande(&lots, ppp, &mut b);
        }
    });
}

/// Un maillage à peindre, avec sa découpe en pixels et sa texture.
struct Lot<'a> {
    mesh: &'a Mesh,
    decoupe: Decoupe,
    tex: Option<Tex<'a>>,
}

fn preparer<'a>(primitives: &'a [ClippedPrimitive], textures: &'a Textures, ppp: f32, l: usize, h: usize) -> Vec<Lot<'a>> {
    let mut lots = Vec::with_capacity(primitives.len());
    for p in primitives {
        // Les rappels de peinture (carte graphique) n'existent pas ici.
        let Primitive::Mesh(mesh) = &p.primitive else { continue };
        if mesh.indices.is_empty() {
            continue;
        }
        // Comme le « scissor » d'egui-wgpu : arrondi au pixel, puis borné à l'image.
        let arrondi = |v: f32, max: usize| ((v * ppp).round().max(0.0) as i64).min(max as i64) as i32;
        let x0 = arrondi(p.clip_rect.min.x, l);
        let y0 = arrondi(p.clip_rect.min.y, h);
        let decoupe = Decoupe { x0, y0, x1: arrondi(p.clip_rect.max.x, l).max(x0), y1: arrondi(p.clip_rect.max.y, h).max(y0) };
        if decoupe.x0 >= decoupe.x1 || decoupe.y0 >= decoupe.y1 {
            continue;
        }
        let tex = textures.textures.get(&mesh.texture_id).and_then(|t| {
            let [tl, th] = t.image.size;
            (tl > 0 && th > 0).then(|| Tex { px: &t.image.pixels, l: tl as i32, h: th as i32, options: t.options })
        });
        lots.push(Lot { mesh, decoupe, tex });
    }
    lots
}

fn peindre_bande(lots: &[Lot], ppp: f32, b: &mut Bande) {
    for lot in lots {
        let d = Decoupe { y0: lot.decoupe.y0.max(b.y0), y1: lot.decoupe.y1.min(b.y1), ..lot.decoupe };
        if d.y0 >= d.y1 {
            continue;
        }
        let m = lot.mesh;
        for t in m.indices.as_chunks::<3>().0 {
            let (Some(a), Some(bb), Some(c)) = (m.vertices.get(t[0] as usize), m.vertices.get(t[1] as usize), m.vertices.get(t[2] as usize)) else {
                continue;
            };
            triangle(b, d, lot.tex.as_ref(), [a, bb, c], ppp);
        }
    }
}

/// Gradients `(d/dx, d/dy)` d'un attribut valant `a` aux trois sommets.
#[derive(Clone, Copy)]
struct Plan {
    x0: f32,
    y0: f32,
    dy1: f32,
    dy2: f32,
    dx1: f32,
    dx2: f32,
    inv: f32,
}

impl Plan {
    #[inline]
    fn gradient(&self, a: [f32; 3]) -> (f32, f32) {
        let (d1, d2) = (a[1] - a[0], a[2] - a[0]);
        ((d1 * self.dy2 - d2 * self.dy1) * self.inv, (d2 * self.dx1 - d1 * self.dx2) * self.inv)
    }
}

/// Attribut interpolé : valeur au premier sommet et gradients.
#[derive(Clone, Copy)]
struct Attr {
    a0: f32,
    dx: f32,
    dy: f32,
}

impl Attr {
    fn new(plan: &Plan, a: [f32; 3]) -> Attr {
        let (dx, dy) = plan.gradient(a);
        Attr { a0: a[0], dx, dy }
    }
    #[inline]
    fn en(&self, plan: &Plan, x: f32, y: f32) -> f32 {
        self.a0 + self.dx * (x - plan.x0) + self.dy * (y - plan.y0)
    }
}

/// Abscisse du côté `a → b` (a au-dessus de b) à l'ordonnée `y`. Calculée
/// toujours de la même façon pour un même côté : les deux triangles qui le
/// partagent trouvent exactement la même valeur.
#[inline]
fn cote(a: (f32, f32), b: (f32, f32), y: f32) -> f32 {
    a.0 + (y - a.1) * ((b.0 - a.0) / (b.1 - a.1))
}

/// Parcourt les pixels d'un triangle (sommets en pixels), ligne par ligne,
/// dans la découpe `d` : `ligne(y, xa, xb)` pour les pixels `xa..xb` de la
/// ligne `y`. Un pixel est dedans si son centre l'est ; un centre pile sur
/// un côté appartient au triangle de gauche ou du dessous (règle
/// « haut-gauche »), jamais aux deux, jamais à aucun.
pub(super) fn lignes_triangle(p: [(f32, f32); 3], d: Decoupe, mut ligne: impl FnMut(i32, i32, i32)) {
    let ymin = p[0].1.min(p[1].1).min(p[2].1);
    let ymax = p[0].1.max(p[1].1).max(p[2].1);
    if !(ymin.is_finite() && ymax.is_finite()) {
        return;
    }
    let ya = ((ymin - 0.5).ceil().max(-1.0e9) as i32).max(d.y0);
    let yb = ((ymax - 0.5).ceil().min(1.0e9) as i32).min(d.y1);
    // Côtés, sommets triés de haut en bas.
    let mut s = p;
    s.sort_by(|a, b| a.1.total_cmp(&b.1));
    let [haut, milieu, bas] = s;
    for y in ya..yb {
        let yc = y as f32 + 0.5;
        let x_long = cote(haut, bas, yc);
        let x_court = if yc < milieu.1 { cote(haut, milieu, yc) } else { cote(milieu, bas, yc) };
        let (xg, xd) = if x_long <= x_court { (x_long, x_court) } else { (x_court, x_long) };
        // Pixels dont le centre est dans [xg, xd) : bord gauche compris, droit exclu.
        let xa = ((xg - 0.5).ceil().max(-1.0e9) as i32).max(d.x0);
        let xb = ((xd - 0.5).ceil().min(1.0e9) as i32).min(d.x1);
        if xa < xb {
            ligne(y, xa, xb);
        }
    }
}

fn triangle(b: &mut Bande, d: Decoupe, tex: Option<&Tex>, v: [&Vertex; 3], ppp: f32) {
    let p = v.map(|s| (s.pos.x * ppp, s.pos.y * ppp));
    let [(x0, y0), (x1, y1), (x2, y2)] = p;
    let aire = (x1 - x0) * (y2 - y0) - (x2 - x0) * (y1 - y0);
    if !aire.is_finite() || aire == 0.0 {
        return;
    }
    let ymin = y0.min(y1).min(y2);
    let ymax = y0.max(y1).max(y2);
    let ya = ((ymin - 0.5).ceil().max(-1.0e9) as i32).max(d.y0);
    let yb = ((ymax - 0.5).ceil().min(1.0e9) as i32).min(d.y1);
    if ya >= yb {
        return;
    }
    let xmin = x0.min(x1).min(x2);
    let xmax = x0.max(x1).max(x2);
    if (xmax - 0.5).ceil() <= d.x0 as f32 || (xmin - 0.5).ceil() >= d.x1 as f32 {
        return;
    }

    let plan = Plan { x0, y0, dy1: y1 - y0, dy2: y2 - y0, dx1: x1 - x0, dx2: x2 - x0, inv: 1.0 / aire };

    // Couleur : constante ou interpolée.
    let couleur_cst = v[0].color == v[1].color && v[1].color == v[2].color;
    let cs = v.map(|s| rgba(s.color));
    let attrs_c: [Attr; 4] = std::array::from_fn(|k| Attr::new(&plan, [cs[0][k], cs[1][k], cs[2][k]]));

    // Texture : texel constant (formes unies : le texel blanc de l'atlas) ou échantillonné.
    enum Texture<'t> {
        Blanc,
        Constant([f32; 4]),
        /// `identite` : un texel par pixel, sans rotation (image affichée
        /// telle quelle, comme celle d'une scène 3D).
        Variable { t: &'t Tex<'t>, u: Attr, v: Attr, filtre: TextureFilter, identite: bool },
    }
    let texture = match tex {
        None => Texture::Blanc,
        Some(t) => {
            let uv = v.map(|s| (s.uv.x * t.l as f32, s.uv.y * t.h as f32));
            if v[0].uv == v[1].uv && v[1].uv == v[2].uv {
                let c = t.echantillon(uv[0].0, uv[0].1, t.options.magnification);
                if c == [255.0; 4] { Texture::Blanc } else { Texture::Constant(c) }
            } else {
                let u = Attr::new(&plan, [uv[0].0, uv[1].0, uv[2].0]);
                let vv = Attr::new(&plan, [uv[0].1, uv[1].1, uv[2].1]);
                // Réduction quand un pixel couvre plus d'un texel (niveau de détail > 0).
                let rho = (u.dx * u.dx + vv.dx * vv.dx).max(u.dy * u.dy + vv.dy * vv.dy);
                let filtre = if rho > 1.0 { t.options.minification } else { t.options.magnification };
                let identite = (u.dx - 1.0).abs() < 1e-5 && u.dy.abs() < 1e-5 && vv.dx.abs() < 1e-5 && (vv.dy - 1.0).abs() < 1e-5;
                Texture::Variable { t, u, v: vv, filtre, identite }
            }
        }
    };

    // Couleur source constante sur tout le triangle : remplissage rapide.
    let src_cst = match (&texture, couleur_cst) {
        (Texture::Blanc, true) => Some(cs[0]),
        (Texture::Constant(t), true) => Some(std::array::from_fn(|k| cs[0][k] * t[k] * (1.0 / 255.0))),
        _ => None,
    };

    lignes_triangle(p, d, |y, xa, xb| {
        let yc = y as f32 + 0.5;
        let debut = (y - b.y0) as usize * b.l;
        let ligne = &mut b.px[debut + xa as usize..debut + xb as usize];

        if let Some(src) = src_cst {
            if src[3] >= 254.5 {
                ligne.fill(emballer(octet(src[0]), octet(src[1]), octet(src[2])));
            } else if src[3] > 0.0 || src[0] > 0.0 || src[1] > 0.0 || src[2] > 0.0 {
                for px in ligne.iter_mut() {
                    *px = melanger(*px, src);
                }
            }
            return;
        }

        let xc = xa as f32 + 0.5;
        let mut c: [f32; 4] = std::array::from_fn(|k| attrs_c[k].en(&plan, xc, yc));
        let dc: [f32; 4] = std::array::from_fn(|k| attrs_c[k].dx);
        match &texture {
            Texture::Variable { t, u, v: vv, filtre, identite } => {
                let (mut uu, mut vvv) = (u.en(&plan, xc, yc), vv.en(&plan, xc, yc));
                // Un texel par pixel, centres alignés : le filtre rend le texel
                // lui-même, inutile de l'interpoler.
                let (u0, v0) = (uu - 0.5, vvv - 0.5);
                if *identite && (u0 - u0.round()).abs() < 1e-3 && (v0 - v0.round()).abs() < 1e-3 {
                    let (iu, iv) = (u0.round() as i32, v0.round() as i32);
                    for (k, px) in ligne.iter_mut().enumerate() {
                        let tx = rgba(t.texel(iu + k as i32, iv));
                        let src: [f32; 4] = if couleur_cst {
                            std::array::from_fn(|q| cs[0][q] * tx[q] * (1.0 / 255.0))
                        } else {
                            std::array::from_fn(|q| (c[q] + dc[q] * k as f32).clamp(0.0, 255.0) * tx[q] * (1.0 / 255.0))
                        };
                        *px = melanger(*px, src);
                    }
                    return;
                }
                for px in ligne.iter_mut() {
                    let tx = t.echantillon(uu, vvv, *filtre);
                    let src: [f32; 4] = if couleur_cst {
                        std::array::from_fn(|k| cs[0][k] * tx[k] * (1.0 / 255.0))
                    } else {
                        std::array::from_fn(|k| c[k].clamp(0.0, 255.0) * tx[k] * (1.0 / 255.0))
                    };
                    *px = melanger(*px, src);
                    uu += u.dx;
                    vvv += vv.dx;
                    if !couleur_cst {
                        for k in 0..4 {
                            c[k] += dc[k];
                        }
                    }
                }
            }
            Texture::Blanc | Texture::Constant(_) => {
                let t = if let Texture::Constant(t) = &texture { Some(*t) } else { None };
                for px in ligne.iter_mut() {
                    let mut src: [f32; 4] = std::array::from_fn(|k| c[k].clamp(0.0, 255.0));
                    if let Some(t) = t {
                        for k in 0..4 {
                            src[k] *= t[k] * (1.0 / 255.0);
                        }
                    }
                    *px = melanger(*px, src);
                    for k in 0..4 {
                        c[k] += dc[k];
                    }
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::epaint::{ImageDelta, WHITE_UV};
    use egui::{Pos2, Rect, Vec2};

    const BLANC: TextureId = TextureId::Managed(0);

    fn textures_blanches() -> Textures {
        let mut t = Textures::default();
        let mut delta = TexturesDelta::default();
        delta.set.push((BLANC, ImageDelta::full(ColorImage::new([1, 1], vec![Color32::WHITE]), TextureOptions::LINEAR)));
        t.appliquer(&delta);
        t
    }

    fn prim(clip: Rect, mesh: Mesh) -> ClippedPrimitive {
        ClippedPrimitive { clip_rect: clip, primitive: Primitive::Mesh(mesh) }
    }

    fn rect_uni(r: Rect, c: Color32) -> Mesh {
        let mut m = Mesh::with_texture(BLANC);
        m.add_colored_rect(r, c);
        m
    }

    fn tout() -> Rect {
        Rect::from_min_size(Pos2::ZERO, Vec2::splat(10_000.0))
    }

    fn peint(prims: &[ClippedPrimitive], t: &Textures, l: usize, h: usize, ppp: f32) -> Vec<u32> {
        let mut px = vec![0u32; l * h];
        peindre_avec(prims, t, ppp, &mut px, l, h, Color32::BLACK, 1);
        px
    }

    #[test]
    fn rectangle_opaque_couvre_exactement_ses_pixels() {
        let t = textures_blanches();
        let r = Rect::from_min_max(Pos2::new(2.0, 3.0), Pos2::new(5.0, 7.0));
        let px = peint(&[prim(tout(), rect_uni(r, Color32::RED))], &t, 8, 9, 1.0);
        for y in 0..9 {
            for x in 0..8 {
                let dedans = (2..5).contains(&x) && (3..7).contains(&y);
                assert_eq!(px[y * 8 + x], if dedans { 0xff0000 } else { 0 }, "pixel ({x}, {y})");
            }
        }
    }

    #[test]
    fn cote_partage_ni_double_ni_trou() {
        // Deux triangles d'un quadrilatère quelconque, en transparence : chaque
        // pixel dont le centre est dedans est mélangé exactement une fois.
        let t = textures_blanches();
        let c = Color32::from_rgba_premultiplied(0, 100, 0, 100);
        let coins = [Pos2::new(1.3, 0.7), Pos2::new(17.9, 2.2), Pos2::new(15.1, 13.6), Pos2::new(0.4, 11.8)];
        let mut m = Mesh::with_texture(BLANC);
        for p in coins {
            m.colored_vertex(p, c);
        }
        m.add_triangle(0, 1, 2);
        m.add_triangle(0, 2, 3);
        let px = peint(&[prim(tout(), m)], &t, 20, 16, 1.0);
        let dedans = |p: Pos2| (0..4).all(|i| {
            let (a, b) = (coins[i], coins[(i + 1) % 4]);
            (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x) > 0.0
        });
        let mut n = 0;
        for y in 0..16 {
            for x in 0..20 {
                let attendu = if dedans(Pos2::new(x as f32 + 0.5, y as f32 + 0.5)) { 0x006400 } else { 0 };
                assert_eq!(px[y * 20 + x], attendu, "pixel ({x}, {y})");
                n += (attendu != 0) as usize;
            }
        }
        assert!(n > 150);
    }

    #[test]
    fn melange_premultiplie_comme_la_carte_graphique() {
        let t = textures_blanches();
        let r = Rect::from_min_max(Pos2::ZERO, Pos2::new(2.0, 2.0));
        let demi_blanc = Color32::from_rgba_premultiplied(128, 128, 128, 128);
        let px = peint(&[prim(tout(), rect_uni(r, Color32::from_rgb(0, 0, 200))), prim(tout(), rect_uni(r, demi_blanc))], &t, 2, 2, 1.0);
        // 128 + 200 × (1 − 128/255) = 227,6 → 228 ; 128 + 0 → 128.
        assert_eq!(px[0], emballer(128, 128, 228));
    }

    #[test]
    fn decoupe_arrondie_au_pixel() {
        let t = textures_blanches();
        let r = Rect::from_min_max(Pos2::ZERO, Pos2::new(10.0, 10.0));
        let clip = Rect::from_min_max(Pos2::new(2.4, 3.6), Pos2::new(6.5, 8.2));
        let px = peint(&[prim(clip, rect_uni(r, Color32::WHITE))], &t, 10, 10, 1.0);
        for y in 0..10 {
            for x in 0..10 {
                let dedans = (2..7).contains(&x) && (4..8).contains(&y);
                assert_eq!(px[y * 10 + x] != 0, dedans, "pixel ({x}, {y})");
            }
        }
    }

    #[test]
    fn points_par_pixel() {
        let t = textures_blanches();
        let r = Rect::from_min_max(Pos2::new(1.0, 1.0), Pos2::new(2.0, 2.0));
        let px = peint(&[prim(tout(), rect_uni(r, Color32::WHITE))], &t, 6, 6, 2.0);
        let blancs: Vec<usize> = (0..36).filter(|&i| px[i] != 0).collect();
        assert_eq!(blancs, vec![2 * 6 + 2, 2 * 6 + 3, 3 * 6 + 2, 3 * 6 + 3]);
    }

    #[test]
    fn degrade_des_sommets() {
        let t = textures_blanches();
        let mut m = Mesh::with_texture(BLANC);
        let (noir, blanc) = (Color32::BLACK, Color32::WHITE);
        for (p, c) in [((0.0, 0.0), noir), ((8.0, 0.0), blanc), ((8.0, 1.0), blanc), ((0.0, 1.0), noir)] {
            m.vertices.push(Vertex { pos: Pos2::new(p.0, p.1), uv: WHITE_UV, color: c });
        }
        m.add_triangle(0, 1, 2);
        m.add_triangle(0, 2, 3);
        let px = peint(&[prim(tout(), m)], &t, 8, 1, 1.0);
        // Centre du pixel x : (x + 0,5) / 8 × 255.
        for (x, p) in px.iter().enumerate().take(8) {
            let attendu = octet((x as f32 + 0.5) / 8.0 * 255.0);
            assert_eq!(p & 255, attendu, "pixel {x}");
        }
    }

    fn texture_2x2(options: TextureOptions) -> Textures {
        let mut t = textures_blanches();
        let mut delta = TexturesDelta::default();
        let px = vec![Color32::RED, Color32::GREEN, Color32::BLUE, Color32::WHITE];
        delta.set.push((TextureId::User(7), ImageDelta::full(ColorImage::new([2, 2], px), options)));
        t.appliquer(&delta);
        t
    }

    fn quad_texture(r: Rect, uv: Rect) -> Mesh {
        let mut m = Mesh::with_texture(TextureId::User(7));
        m.add_rect_with_uv(r, uv, Color32::WHITE);
        m
    }

    #[test]
    fn texture_au_plus_proche_et_repetee() {
        let t = texture_2x2(TextureOptions { wrap_mode: TextureWrapMode::Repeat, ..TextureOptions::NEAREST });
        let r = Rect::from_min_max(Pos2::ZERO, Pos2::new(4.0, 4.0));
        let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(2.0, 2.0));
        let px = peint(&[prim(tout(), quad_texture(r, uv))], &t, 4, 4, 1.0);
        let attendu = [0xff0000, 0x00ff00, 0xff0000, 0x00ff00];
        assert_eq!(&px[0..4], &attendu);
        assert_eq!(px[3 * 4], 0x0000ff);
        assert_eq!(px[3 * 4 + 1], 0xffffff);
    }

    #[test]
    fn texture_bilineaire_en_srgb() {
        // Rouge et vert côte à côte, agrandis : au milieu, moitié de chaque
        // (filtrage sur les valeurs sRGB, comme egui-wgpu).
        let t = texture_2x2(TextureOptions::LINEAR);
        let r = Rect::from_min_max(Pos2::ZERO, Pos2::new(4.0, 1.0));
        let uv = Rect::from_min_max(Pos2::new(0.25, 0.25), Pos2::new(0.75, 0.25));
        let px = peint(&[prim(tout(), quad_texture(r, uv))], &t, 4, 1, 1.0);
        // u (texels) aux centres : 0,5 + (x + 0,5) / 4 → poids du vert (x + 0,5) / 4.
        for (x, p) in px.iter().enumerate().take(4) {
            let w = (x as f32 + 0.5) / 4.0;
            assert_eq!(*p, emballer(octet(255.0 * (1.0 - w)), octet(255.0 * w), 0), "pixel {x}");
        }
    }

    #[test]
    fn texture_un_texel_par_pixel_identique_au_filtre() {
        // Le raccourci « un texel par pixel » donne exactement ce que donnerait
        // le filtre bilinéaire, décalé d'un nombre entier de pixels.
        let t = texture_2x2(TextureOptions::LINEAR);
        let r = Rect::from_min_max(Pos2::new(3.0, 1.0), Pos2::new(5.0, 3.0));
        let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
        let px = peint(&[prim(tout(), quad_texture(r, uv))], &t, 6, 4, 1.0);
        assert_eq!(&px[6 + 3..6 + 5], &[0xff0000, 0x00ff00]);
        assert_eq!(&px[2 * 6 + 3..2 * 6 + 5], &[0x0000ff, 0xffffff]);
        assert_eq!(px[6 + 2], 0);
    }

    #[test]
    fn mise_a_jour_partielle_et_liberation_differee() {
        let mut t = texture_2x2(TextureOptions::NEAREST);
        let mut delta = TexturesDelta::default();
        delta.set.push((TextureId::User(7), ImageDelta::partial([1, 1], ColorImage::new([1, 1], vec![Color32::BLACK]), TextureOptions::NEAREST)));
        delta.free.push(TextureId::User(7));
        t.appliquer(&delta);
        let r = Rect::from_min_max(Pos2::ZERO, Pos2::new(2.0, 2.0));
        let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
        let px = peint(&[prim(tout(), quad_texture(r, uv))], &t, 2, 2, 1.0);
        assert_eq!(px, vec![0xff0000, 0x00ff00, 0x0000ff, 0x000000]);
        // Libérée pour de bon à la passe suivante.
        t.appliquer(&TexturesDelta::default());
        assert_eq!(t.nombre(), 1);
    }

    #[test]
    fn bandes_paralleles_identiques() {
        let t = texture_2x2(TextureOptions::LINEAR);
        let mut prims = Vec::new();
        for i in 0..40 {
            let f = i as f32;
            let r = Rect::from_min_size(Pos2::new(f * 7.3 % 300.0, f * 11.1 % 200.0), Vec2::new(40.0 + f, 25.0 + f / 2.0));
            let c = Color32::from_rgba_unmultiplied((i * 37 % 256) as u8, (i * 91 % 256) as u8, 200, (60 + i * 5) as u8);
            prims.push(prim(tout(), rect_uni(r, c)));
            if i % 3 == 0 {
                prims.push(prim(tout(), quad_texture(r.shrink(3.0), Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)))));
            }
        }
        let (l, h) = (320, 240);
        let un = peint(&prims, &t, l, h, 1.0);
        for fils in [2, 3, 4] {
            let mut px = vec![0u32; l * h];
            peindre_avec(&prims, &t, 1.0, &mut px, l, h, Color32::BLACK, fils);
            assert!(px == un, "résultat différent avec {fils} fils");
        }
    }

    #[test]
    fn triangles_degeneres_et_hors_image_ignores() {
        let t = textures_blanches();
        let mut m = Mesh::with_texture(BLANC);
        for p in [(0.0, 0.0), (5.0, 5.0), (10.0, 10.0), (-50.0, -50.0), (-40.0, -50.0), (-45.0, -40.0), (f32::NAN, 0.0)] {
            m.colored_vertex(Pos2::new(p.0, p.1), Color32::WHITE);
        }
        m.add_triangle(0, 1, 2); // aligné
        m.add_triangle(3, 4, 5); // hors de l'image
        m.add_triangle(6, 1, 2); // NaN
        m.indices.extend_from_slice(&[0, 1, 99]); // indice invalide
        let px = peint(&[prim(tout(), m)], &t, 12, 12, 1.0);
        assert!(px.iter().all(|&p| p == 0));
    }
}
