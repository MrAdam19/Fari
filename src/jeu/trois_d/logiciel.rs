//! Rendu logiciel des scènes 3D (fenêtre en rendu logiciel, jeu sans
//! fenêtre) : tampon de profondeur, découpage au plan proche, interpolation
//! correcte en perspective, éclairage identique au nuanceur de la carte
//! graphique ([`eclairer`]), suréchantillonnage 2× jusqu'à 640 × 480.
//!
//! Pour aller vite sur un petit processeur :
//! - les objets opaques passent d'abord sans éclairage : chaque pixel ne
//!   retient que le triangle visible (même test de profondeur, même ordre
//!   qu'en peignant directement, donc le même gagnant), puis l'éclairage
//!   est calculé une seule fois par pixel ;
//! - les triangles sont parcourus ligne par ligne, avec la règle
//!   « haut-gauche » du rastériseur 2D ([`raster::lignes_triangle`]) ;
//! - l'image est découpée en bandes horizontales rendues en parallèle ;
//! - le retour en sRGB lit une table ([`math::srgb_rapide`]).

use std::collections::HashMap;
use std::sync::Arc;

use egui::{Color32, ColorImage, Pos2, Rect, Shape, TextureHandle, TextureOptions};

use super::super::raster::{self, Decoupe};
use super::maillage::Sommet;
use super::math::{self, V3};
use super::{eclairer, Objet3d, Scene};

/// Texture convertie une fois : couleurs linéaires non prémultipliées.
struct TextureLin {
    version: u64,
    l: usize,
    h: usize,
    texels: Vec<[f32; 4]>,
}

#[derive(Default)]
pub struct RenduLogiciel {
    textures: Vec<TextureHandle>,
    indice: usize,
    images: HashMap<u64, Arc<TextureLin>>,
    /// Tampons gardés d'une image à l'autre : couleur linéaire prémultipliée,
    /// profondeur, triangle opaque visible.
    couleur: Vec<[f32; 4]>,
    profondeur: Vec<f32>,
    visible: Vec<u32>,
}

/// Aucun triangle opaque sur ce pixel.
const AUCUN: u32 = u32::MAX;

/// Sommet après transformation : position de découpe, attributs interpolés.
#[derive(Clone, Copy)]
struct Transforme {
    clip: [f32; 4],
    monde: V3,
    normale: V3,
    uv: [f32; 2],
    couleur: [f32; 4],
}

fn interp(a: &Transforme, b: &Transforme, t: f32) -> Transforme {
    let m = |x: f32, y: f32| x + (y - x) * t;
    Transforme {
        clip: [m(a.clip[0], b.clip[0]), m(a.clip[1], b.clip[1]), m(a.clip[2], b.clip[2]), m(a.clip[3], b.clip[3])],
        monde: math::melanger(a.monde, b.monde, t),
        normale: math::melanger(a.normale, b.normale, t),
        uv: [m(a.uv[0], b.uv[0]), m(a.uv[1], b.uv[1])],
        couleur: [m(a.couleur[0], b.couleur[0]), m(a.couleur[1], b.couleur[1]), m(a.couleur[2], b.couleur[2]), m(a.couleur[3], b.couleur[3])],
    }
}

/// Découpe un polygone au plan proche (z ≥ 0 en coordonnées de découpe wgpu).
fn decouper_proche(poly: &[Transforme]) -> Vec<Transforme> {
    let mut r = Vec::with_capacity(poly.len() + 2);
    for i in 0..poly.len() {
        let a = &poly[i];
        let b = &poly[(i + 1) % poly.len()];
        let (da, db) = (a.clip[2], b.clip[2]);
        if da >= 0.0 {
            r.push(*a);
        }
        if (da >= 0.0) != (db >= 0.0) {
            r.push(interp(a, b, da / (da - db)));
        }
    }
    r
}

impl RenduLogiciel {
    pub fn debut_image(&mut self) {
        self.indice = 0;
    }

    fn texture(&mut self, id: u64) -> Option<Arc<TextureLin>> {
        let (version, pixels) = super::super::images::avec_image(id, |i| (i.version, i.pixels.clone()))?;
        if let Some(t) = self.images.get(&id).filter(|t| t.version == version) {
            return Some(t.clone());
        }
        let texels = pixels.pixels.iter().map(|c| {
            let [r, g, b, a] = c.to_srgba_unmultiplied();
            [math::lineaire(r), math::lineaire(g), math::lineaire(b), a as f32 / 255.0]
        }).collect();
        let t = Arc::new(TextureLin { version, l: pixels.size[0], h: pixels.size[1], texels });
        self.images.insert(id, t.clone());
        Some(t)
    }

    /// Rend la scène et renvoie l'image à peindre dans `rect` (points).
    pub fn forme(&mut self, ctx: &egui::Context, scene: &Scene, rect: Rect) -> Option<Shape> {
        let ppp = ctx.pixels_per_point();
        let l = ((rect.width() * ppp).round() as usize).clamp(1, 4096);
        let h = ((rect.height() * ppp).round() as usize).clamp(1, 4096);
        let image = self.rendre(scene, l, h);
        let indice = self.indice;
        self.indice += 1;
        let opts = TextureOptions::LINEAR;
        if indice < self.textures.len() {
            self.textures[indice].set(image, opts);
        } else {
            self.textures.push(ctx.load_texture(format!("fari-3d-{indice}"), image, opts));
        }
        let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
        Some(Shape::image(self.textures[indice].id(), rect, uv, Color32::WHITE))
    }

    pub fn rendre(&mut self, scene: &Scene, l: usize, h: usize) -> ColorImage {
        self.rendre_avec(scene, l, h, None)
    }

    /// `fils` : nombre de bandes parallèles imposé (tests), sinon selon la taille.
    fn rendre_avec(&mut self, scene: &Scene, l: usize, h: usize, fils: Option<usize>) -> ColorImage {
        // Suréchantillonnage 2× tant que l'image reste raisonnable.
        let k = if l * h <= 640 * 480 { 2 } else { 1 };
        let (gl, gh) = (l * k, h * k);
        let textures: Vec<Option<Arc<TextureLin>>> = scene.objets.iter().map(|o| o.texture.as_ref().and_then(|t| self.texture(t.id))).collect();
        let tris = preparer(scene, &textures, gl, gh);
        self.couleur.resize(gl * gh, [0.0; 4]);
        self.profondeur.resize(gl * gh, 1.0);
        self.visible.resize(gl * gh, AUCUN);
        let mut pixels = vec![Color32::TRANSPARENT; l * h];

        let fils = fils.unwrap_or_else(|| {
            let n = std::thread::available_parallelism().map_or(1, |n| n.get()).min(4);
            if gl * gh < 60_000 { 1 } else { n }
        });
        let lignes = h.div_ceil(fils.clamp(1, h.max(1)));
        let contexte = Contexte { scene, tris: &tris, k, gl, gh, l };
        let mut bandes: Vec<Bande> = self.couleur[..gl * gh]
            .chunks_mut(lignes * k * gl)
            .zip(self.profondeur[..gl * gh].chunks_mut(lignes * k * gl))
            .zip(self.visible[..gl * gh].chunks_mut(lignes * k * gl))
            .zip(pixels.chunks_mut(lignes * l))
            .enumerate()
            .map(|(i, (((couleur, profondeur), visible), sortie))| Bande { y0: i * lignes * k, y1: i * lignes * k + couleur.len() / gl, couleur, profondeur, visible, sortie })
            .collect();
        let derniere = bandes.pop();
        std::thread::scope(|s| {
            for b in bandes {
                let c = &contexte;
                s.spawn(move || c.rendre_bande(b));
            }
            if let Some(b) = derniere {
                contexte.rendre_bande(b);
            }
        });
        ColorImage::new([l, h], pixels)
    }
}

/// Triangle prêt à peindre : sommets après découpe, position à l'écran
/// (pixels de l'image suréchantillonnée, profondeur 0–1).
struct Tri<'a> {
    o: &'a Objet3d,
    tex: Option<&'a TextureLin>,
    opaque: bool,
    s: [Transforme; 3],
    ecran: [[f32; 3]; 3],
    inv_w: [f32; 3],
    inv_aire: f32,
    /// Face avant (sens trigonométrique à l'écran) ; sinon la normale est retournée.
    devant: bool,
}

impl<'a> Tri<'a> {
    fn nouveau(o: &'a Objet3d, tex: Option<&'a TextureLin>, opaque: bool, s: [Transforme; 3], l: f32, h: f32) -> Option<Tri<'a>> {
        let mut ecran = [[0.0f32; 3]; 3];
        let mut inv_w = [0.0f32; 3];
        for (k, v) in s.iter().enumerate() {
            let w = v.clip[3];
            if w <= 1e-7 {
                return None;
            }
            inv_w[k] = 1.0 / w;
            ecran[k] = [(v.clip[0] * inv_w[k] + 1.0) * 0.5 * l, (1.0 - v.clip[1] * inv_w[k]) * 0.5 * h, v.clip[2] * inv_w[k]];
        }
        let aire = (ecran[1][0] - ecran[0][0]) * (ecran[2][1] - ecran[0][1]) - (ecran[2][0] - ecran[0][0]) * (ecran[1][1] - ecran[0][1]);
        // Aussi NaN (sommet dégénéré) : rien à dessiner.
        if !matches!(aire.abs().partial_cmp(&1e-9), Some(std::cmp::Ordering::Greater | std::cmp::Ordering::Equal)) {
            return None;
        }
        // L'axe y de l'écran descend : aire négative = sens trigonométrique = face avant.
        Some(Tri { o, tex, opaque, s, ecran, inv_w, inv_aire: 1.0 / aire, devant: aire < 0.0 })
    }

    fn points(&self) -> [(f32, f32); 3] {
        self.ecran.map(|p| (p[0], p[1]))
    }

    /// Coordonnées barycentriques (à l'écran) du point `(px, py)`.
    #[inline]
    fn poids(&self, px: f32, py: f32) -> [f32; 3] {
        let e = &self.ecran;
        let bord = |a: [f32; 3], b: [f32; 3]| (b[0] - a[0]) * (py - a[1]) - (b[1] - a[1]) * (px - a[0]);
        [bord(e[1], e[2]) * self.inv_aire, bord(e[2], e[0]) * self.inv_aire, bord(e[0], e[1]) * self.inv_aire]
    }

    #[inline]
    fn profondeur(&self, w: [f32; 3]) -> f32 {
        w[0] * self.ecran[0][2] + w[1] * self.ecran[1][2] + w[2] * self.ecran[2][2]
    }

    /// Poids corrigés en perspective (pour les attributs).
    #[inline]
    fn perspective(&self, w: [f32; 3]) -> [f32; 3] {
        let p = [w[0] * self.inv_w[0], w[1] * self.inv_w[1], w[2] * self.inv_w[2]];
        let somme = p[0] + p[1] + p[2];
        [p[0] / somme, p[1] / somme, p[2] / somme]
    }

    /// Couleur des sommets × texture (linéaire, non prémultipliée).
    #[inline]
    fn base(&self, p: [f32; 3]) -> [f32; 4] {
        let s = &self.s;
        let mut base = [0.0f32; 4];
        for k in 0..4 {
            base[k] = s[0].couleur[k] * p[0] + s[1].couleur[k] * p[1] + s[2].couleur[k] * p[2];
        }
        if let Some(t) = self.tex {
            let uv = [s[0].uv[0] * p[0] + s[1].uv[0] * p[1] + s[2].uv[0] * p[2], s[0].uv[1] * p[0] + s[1].uv[1] * p[1] + s[2].uv[1] * p[2]];
            let tc = echantillonner(t, self.o, uv);
            for k in 0..4 {
                base[k] *= tc[k];
            }
        }
        base
    }

    /// Couleur éclairée, linéaire prémultipliée.
    #[inline]
    fn eclairee(&self, scene: &Scene, p: [f32; 3], base: [f32; 4]) -> [f32; 4] {
        let s = &self.s;
        let mix3 = |a: V3, b: V3, d: V3| [a[0] * p[0] + b[0] * p[1] + d[0] * p[2], a[1] * p[0] + b[1] * p[1] + d[1] * p[2], a[2] * p[0] + b[2] * p[1] + d[2] * p[2]];
        let monde = mix3(s[0].monde, s[1].monde, s[2].monde);
        let mut n = mix3(s[0].normale, s[1].normale, s[2].normale);
        if !self.devant {
            n = math::fois(n, -1.0);
        }
        let rgb = eclairer(scene, self.o, monde, n, [base[0], base[1], base[2]]);
        let a = base[3];
        [rgb[0] * a, rgb[1] * a, rgb[2] * a, a]
    }
}

/// Triangles de la scène, dans l'ordre des objets (opaques d'abord).
fn preparer<'a>(scene: &'a Scene, textures: &'a [Option<Arc<TextureLin>>], l: usize, h: usize) -> Vec<Tri<'a>> {
    let (l, h) = (l as f32, h as f32);
    let mut tris = Vec::new();
    for (i, o) in scene.objets.iter().enumerate() {
        let opaque = i < scene.nb_opaques;
        let tex = textures[i].as_deref();
        let tr: Vec<Transforme> = o.maillage.sommets.iter().map(|v| transformer(scene, o, v)).collect();
        for t in o.maillage.indices.as_chunks::<3>().0 {
            let (Some(a), Some(b), Some(c)) = (tr.get(t[0] as usize), tr.get(t[1] as usize), tr.get(t[2] as usize)) else { continue };
            let poly = decouper_proche(&[*a, *b, *c]);
            for j in 1..poly.len().saturating_sub(1) {
                if let Some(tri) = Tri::nouveau(o, tex, opaque, [poly[0], poly[j], poly[j + 1]], l, h) {
                    tris.push(tri);
                }
            }
        }
    }
    tris
}

/// Ce que partagent les bandes d'une même image.
struct Contexte<'a> {
    scene: &'a Scene,
    tris: &'a [Tri<'a>],
    /// Facteur de suréchantillonnage.
    k: usize,
    /// Taille suréchantillonnée.
    gl: usize,
    gh: usize,
    /// Largeur de l'image finale.
    l: usize,
}

/// Lignes `[y0, y1)` de l'image suréchantillonnée et lignes correspondantes
/// de l'image finale.
struct Bande<'a> {
    y0: usize,
    y1: usize,
    couleur: &'a mut [[f32; 4]],
    profondeur: &'a mut [f32],
    visible: &'a mut [u32],
    sortie: &'a mut [Color32],
}

impl Contexte<'_> {
    fn rendre_bande(&self, b: Bande) {
        let Bande { y0, y1, couleur, profondeur, visible, sortie } = b;
        let (gl, scene) = (self.gl, self.scene);
        couleur.fill(scene.ciel.unwrap_or([0.0; 4]));
        profondeur.fill(1.0);
        visible.fill(AUCUN);
        let d = Decoupe { x0: 0, y0: y0 as i32, x1: gl as i32, y1: y1 as i32 };

        // 1. Opaques : le triangle visible de chaque pixel, sans éclairage.
        for (n, t) in self.tris.iter().enumerate().filter(|(_, t)| t.opaque) {
            // Texture opaque : les texels presque transparents sont découpés.
            let decoupe = t.o.texture.is_some();
            raster::lignes_triangle(t.points(), d, |y, xa, xb| {
                let py = y as f32 + 0.5;
                let ligne = (y as usize - y0) * gl;
                for x in xa..xb {
                    let w = t.poids(x as f32 + 0.5, py);
                    let z = t.profondeur(w);
                    let i = ligne + x as usize;
                    if !(0.0..=1.0).contains(&z) || z > profondeur[i] {
                        continue;
                    }
                    if decoupe && t.base(t.perspective(w))[3] < 0.5 {
                        continue;
                    }
                    profondeur[i] = z;
                    visible[i] = n as u32;
                }
            });
        }

        // 2. Éclairage, une fois par pixel couvert.
        for (r, y) in (y0..y1).enumerate() {
            let py = y as f32 + 0.5;
            for x in 0..gl {
                let i = r * gl + x;
                let Some(t) = self.tris.get(visible[i] as usize) else { continue };
                let p = t.perspective(t.poids(x as f32 + 0.5, py));
                couleur[i] = t.eclairee(scene, p, t.base(p));
            }
        }

        // 3. Transparents, du plus loin au plus proche, sans écrire la profondeur.
        for t in self.tris.iter().filter(|t| !t.opaque) {
            raster::lignes_triangle(t.points(), d, |y, xa, xb| {
                let py = y as f32 + 0.5;
                let ligne = (y as usize - y0) * gl;
                for x in xa..xb {
                    let w = t.poids(x as f32 + 0.5, py);
                    let z = t.profondeur(w);
                    let i = ligne + x as usize;
                    if !(0.0..=1.0).contains(&z) || z > profondeur[i] {
                        continue;
                    }
                    let p = t.perspective(w);
                    let src = t.eclairee(scene, p, t.base(p));
                    let a = src[3];
                    let dst = couleur[i];
                    couleur[i] = [src[0] + dst[0] * (1.0 - a), src[1] + dst[1] * (1.0 - a), src[2] + dst[2] * (1.0 - a), a + dst[3] * (1.0 - a)];
                }
            });
        }

        // 4. Segments.
        let epaisseur = (self.k as f32).max(1.0);
        let mut cible = Cible { l: gl, y0, y1, couleur, profondeur };
        for paire in scene.lignes.as_chunks::<2>().0 {
            segment(&mut cible, scene, &paire[0], &paire[1], epaisseur, self.gh);
        }

        // 5. Réduction et conversion sRGB (prémultipliée, comme les textures egui).
        let k = self.k;
        let n = (k * k) as f32;
        for (oy, ligne) in sortie.chunks_mut(self.l).enumerate() {
            for (x, px) in ligne.iter_mut().enumerate() {
                let mut acc = [0.0f32; 4];
                for dy in 0..k {
                    for dx in 0..k {
                        let c = cible.couleur[(oy * k + dy) * gl + x * k + dx];
                        for q in 0..4 {
                            acc[q] += c[q];
                        }
                    }
                }
                let a = (acc[3] / n).clamp(0.0, 1.0);
                if a <= 0.0 {
                    *px = Color32::TRANSPARENT;
                    continue;
                }
                // Prémultiplié linéaire → sRGB non prémultiplié → Color32 (prémultiplié).
                let un = |v: f32| math::srgb_rapide(v / n / a);
                *px = Color32::from_rgba_unmultiplied(un(acc[0]), un(acc[1]), un(acc[2]), (a * 255.0).round() as u8);
            }
        }
    }
}

fn transformer(scene: &Scene, o: &Objet3d, v: &Sommet) -> Transforme {
    let monde = o.modele.point(v.pos);
    Transforme {
        clip: scene.vue_proj.point4(monde),
        monde,
        normale: o.normales.vecteur(v.normale),
        uv: v.uv,
        couleur: [v.couleur[0] * o.couleur[0], v.couleur[1] * o.couleur[1], v.couleur[2] * o.couleur[2], v.couleur[3] * o.couleur[3]],
    }
}

fn echantillonner(t: &TextureLin, o: &Objet3d, uv: [f32; 2]) -> [f32; 4] {
    let Some(tx) = &o.texture else { return [1.0; 4] };
    let u = tx.uv[0] + (uv[0] * tx.repetition[0]).rem_euclid(1.0) * tx.uv[2];
    let v = tx.uv[1] + (uv[1] * tx.repetition[1]).rem_euclid(1.0) * tx.uv[3];
    let lire = |x: i64, y: i64| t.texels[(y.clamp(0, t.h as i64 - 1) as usize) * t.l + x.clamp(0, t.l as i64 - 1) as usize];
    let (fx, fy) = (u * t.l as f32 - 0.5, v * t.h as f32 - 0.5);
    if !tx.lisse {
        return lire((fx + 0.5).floor() as i64, (fy + 0.5).floor() as i64);
    }
    let (x0, y0) = (fx.floor(), fy.floor());
    let (ax, ay) = (fx - x0, fy - y0);
    let (x0, y0) = (x0 as i64, y0 as i64);
    let (a, b, c, d) = (lire(x0, y0), lire(x0 + 1, y0), lire(x0, y0 + 1), lire(x0 + 1, y0 + 1));
    let mut r = [0.0; 4];
    for k in 0..4 {
        let haut = a[k] + (b[k] - a[k]) * ax;
        let bas = c[k] + (d[k] - c[k]) * ax;
        r[k] = haut + (bas - haut) * ay;
    }
    r
}

/// Lignes `[y0, y1)` d'une bande, pour les segments.
struct Cible<'a> {
    l: usize,
    y0: usize,
    y1: usize,
    couleur: &'a mut [[f32; 4]],
    profondeur: &'a mut [f32],
}

/// Segment 3D, épaisseur `epaisseur` pixels, testé en profondeur (`h` :
/// hauteur de toute l'image ; seules les lignes de la bande sont peintes).
fn segment(c: &mut Cible, scene: &Scene, a: &Sommet, b: &Sommet, epaisseur: f32, h: usize) {
    let ta = scene.vue_proj.point4(a.pos);
    let tb = scene.vue_proj.point4(b.pos);
    // Découpe au plan proche.
    let (mut ta, mut tb) = (ta, tb);
    if ta[2] < 0.0 && tb[2] < 0.0 {
        return;
    }
    let lerp = |p: [f32; 4], q: [f32; 4], t: f32| [p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t, p[2] + (q[2] - p[2]) * t, p[3] + (q[3] - p[3]) * t];
    if ta[2] < 0.0 {
        ta = lerp(ta, tb, ta[2] / (ta[2] - tb[2]));
    } else if tb[2] < 0.0 {
        tb = lerp(tb, ta, tb[2] / (tb[2] - ta[2]));
    }
    let (lf, hf) = (c.l as f32, h as f32);
    let ecran = |p: [f32; 4]| [(p[0] / p[3] + 1.0) * 0.5 * lf, (1.0 - p[1] / p[3]) * 0.5 * hf, p[2] / p[3]];
    let (pa, pb) = (ecran(ta), ecran(tb));
    let longueur = ((pb[0] - pa[0]).powi(2) + (pb[1] - pa[1]).powi(2)).sqrt();
    if !longueur.is_finite() {
        return;
    }
    let pas = longueur.ceil().max(1.0) as usize;
    let col = a.couleur;
    let src = [col[0] * col[3], col[1] * col[3], col[2] * col[3], col[3]];
    let r = (epaisseur / 2.0).max(0.5);
    for k in 0..=pas {
        let t = k as f32 / pas as f32;
        let (x, y, z) = (pa[0] + (pb[0] - pa[0]) * t, pa[1] + (pb[1] - pa[1]) * t, pa[2] + (pb[2] - pa[2]) * t);
        if !(0.0..=1.0).contains(&z) {
            continue;
        }
        let (x0, x1) = ((x - r).round().max(0.0) as usize, ((x + r).round().max(0.0) as usize).min(c.l));
        let (y0, y1) = (((y - r).round().max(0.0) as usize).max(c.y0), ((y + r).round().max(0.0) as usize).min(h).min(c.y1));
        for py in y0..y1 {
            for px in x0..x1 {
                let i = (py - c.y0) * c.l + px;
                if z <= c.profondeur[i] + 1e-6 {
                    let d = c.couleur[i];
                    let a = src[3];
                    c.couleur[i] = [src[0] + d[0] * (1.0 - a), src[1] + d[1] * (1.0 - a), src[2] + d[2] * (1.0 - a), a + d[3] * (1.0 - a)];
                    c.profondeur[i] = z;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jeu::{dict, liste};
    use crate::value::Value;
    use egui::Vec2;

    fn point(x: f64, y: f64, z: f64) -> Value {
        liste(vec![Value::Float(x), Value::Float(y), Value::Float(z)])
    }

    /// Scène avec du sol, un cube, une sphère transparente, une lumière et un segment.
    fn scene(logique: Vec2) -> Scene {
        let texte = |t: &str| Value::Str(t.into());
        let f = Value::Float;
        let appels: Vec<(&str, Vec<Value>)> = vec![
            ("camera3d", vec![point(3.0, 4.0, 6.0), point(0.0, 0.0, 0.0)]),
            ("lumiere_point", vec![point(2.0, 3.0, 2.0), texte("blanc"), f(2.0), f(20.0)]),
            ("brouillard", vec![texte("gris"), f(5.0), f(15.0)]),
            ("plan", vec![point(0.0, -1.0, 0.0), f(10.0), texte("vert")]),
            ("cube", vec![point(0.0, 0.0, 0.0), f(1.5), texte("rouge")]),
            ("sphere", vec![point(2.5, 0.0, -1.5), f(0.8), texte("bleu"), dict(vec![("opacite", f(0.5))])]),
            ("ligne3d", vec![point(-2.0, 0.0, 1.0), point(2.0, 0.5, 1.0), texte("jaune")]),
        ];
        super::super::reinitialiser();
        for (nom, args) in appels {
            super::super::appeler(nom, &args, 0, logique).unwrap_or_else(|e| panic!("{nom} : {e:?}"));
        }
        super::super::prendre(logique).expect("scène")
    }

    #[test]
    fn bandes_paralleles_identiques() {
        for (l, h) in [(160, 100), (700, 460)] {
            let logique = Vec2::new(l as f32, h as f32);
            let s = scene(logique);
            let mut r = RenduLogiciel::default();
            let un = r.rendre_avec(&s, l, h, Some(1));
            for fils in [2, 3, 4] {
                assert!(r.rendre_avec(&s, l, h, Some(fils)).pixels == un.pixels, "{l} × {h}, {fils} fils");
            }
            // Le cube rouge est au centre, le sol vert dessous.
            let px = |x: usize, y: usize| un.pixels[y * l + x];
            let centre = px(l / 2, h / 2);
            assert!(centre.r() > 2 * centre.g() && centre.r() > 2 * centre.b(), "centre {centre:?}");
            let bas = px(l / 2, h - 2);
            assert!(bas.g() > bas.r() && bas.g() > bas.b(), "sol {bas:?}");
        }
    }
}
