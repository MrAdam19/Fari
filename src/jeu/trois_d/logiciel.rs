//! Rendu logiciel des scènes 3D (mode sans fenêtre : captures, tests) :
//! tampon de profondeur, découpage au plan proche, interpolation correcte en
//! perspective, éclairage identique au nuanceur GPU, suréchantillonnage 2×.

use std::collections::HashMap;
use std::sync::Arc;

use egui::{Color32, ColorImage, Pos2, Rect, Shape, TextureHandle, TextureOptions};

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
}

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

struct Cible<'a> {
    l: usize,
    h: usize,
    couleur: &'a mut [[f32; 4]],
    profondeur: &'a mut [f32],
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
        // Suréchantillonnage 2× tant que l'image reste raisonnable.
        let k = if l * h <= 640 * 480 { 2 } else { 1 };
        let (gl, gh) = (l * k, h * k);
        let fond = scene.ciel.unwrap_or([0.0; 4]);
        let mut couleur = vec![fond; gl * gh];
        let mut profondeur = vec![1.0f32; gl * gh];
        let textures: Vec<Option<Arc<TextureLin>>> = scene.objets.iter().map(|o| o.texture.as_ref().and_then(|t| self.texture(t.id))).collect();
        {
            let mut cible = Cible { l: gl, h: gh, couleur: &mut couleur, profondeur: &mut profondeur };
            for (i, o) in scene.objets.iter().enumerate() {
                let opaque = i < scene.nb_opaques;
                let tex = textures[i].as_deref();
                let s = &o.maillage.sommets;
                let tr: Vec<Transforme> = s.iter().map(|v| transformer(scene, o, v)).collect();
                for t in o.maillage.indices.as_chunks::<3>().0 {
                    let poly = decouper_proche(&[tr[t[0] as usize], tr[t[1] as usize], tr[t[2] as usize]]);
                    for j in 1..poly.len().saturating_sub(1) {
                        triangle(&mut cible, scene, o, tex, opaque, [&poly[0], &poly[j], &poly[j + 1]]);
                    }
                }
            }
            let teinte = (k as f32).max(1.0);
            for paire in scene.lignes.as_chunks::<2>().0 {
                segment(&mut cible, scene, &paire[0], &paire[1], teinte);
            }
        }
        // Réduction et conversion sRGB (prémultipliée, comme les textures egui).
        let mut pixels = Vec::with_capacity(l * h);
        for y in 0..h {
            for x in 0..l {
                let mut acc = [0.0f32; 4];
                for dy in 0..k {
                    for dx in 0..k {
                        let c = couleur[(y * k + dy) * gl + x * k + dx];
                        for q in 0..4 {
                            acc[q] += c[q];
                        }
                    }
                }
                let n = (k * k) as f32;
                let a = (acc[3] / n).clamp(0.0, 1.0);
                if a <= 0.0 {
                    pixels.push(Color32::TRANSPARENT);
                    continue;
                }
                // Prémultiplié linéaire → sRGB non prémultiplié → Color32 (prémultiplié).
                let un = |v: f32| math::srgb(v / n / a);
                pixels.push(Color32::from_rgba_unmultiplied(un(acc[0]), un(acc[1]), un(acc[2]), (a * 255.0).round() as u8));
            }
        }
        ColorImage::new([l, h], pixels)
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

fn triangle(c: &mut Cible, scene: &Scene, o: &Objet3d, tex: Option<&TextureLin>, opaque: bool, s: [&Transforme; 3]) {
    let (l, h) = (c.l as f32, c.h as f32);
    let mut ecran = [[0.0f32; 3]; 3];
    let mut inv_w = [0.0f32; 3];
    for (k, v) in s.iter().enumerate() {
        let w = v.clip[3];
        if w <= 1e-7 {
            return;
        }
        inv_w[k] = 1.0 / w;
        ecran[k] = [(v.clip[0] * inv_w[k] + 1.0) * 0.5 * l, (1.0 - v.clip[1] * inv_w[k]) * 0.5 * h, v.clip[2] * inv_w[k]];
    }
    let aire = (ecran[1][0] - ecran[0][0]) * (ecran[2][1] - ecran[0][1]) - (ecran[2][0] - ecran[0][0]) * (ecran[1][1] - ecran[0][1]);
    if aire.abs() < 1e-9 {
        return;
    }
    // L'axe y de l'écran descend : aire négative = sens trigonométrique = face avant.
    let devant = aire < 0.0;
    let min_x = ecran.iter().map(|p| p[0]).fold(f32::INFINITY, f32::min).floor().max(0.0) as usize;
    let max_x = ecran.iter().map(|p| p[0]).fold(f32::NEG_INFINITY, f32::max).ceil().min(l) as usize;
    let min_y = ecran.iter().map(|p| p[1]).fold(f32::INFINITY, f32::min).floor().max(0.0) as usize;
    let max_y = ecran.iter().map(|p| p[1]).fold(f32::NEG_INFINITY, f32::max).ceil().min(h) as usize;
    let decoupe = opaque && o.texture.is_some();
    for y in min_y..max_y {
        for x in min_x..max_x {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let bord = |a: [f32; 3], b: [f32; 3]| (b[0] - a[0]) * (py - a[1]) - (b[1] - a[1]) * (px - a[0]);
            let w0 = bord(ecran[1], ecran[2]) / aire;
            let w1 = bord(ecran[2], ecran[0]) / aire;
            let w2 = bord(ecran[0], ecran[1]) / aire;
            if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                continue;
            }
            let z = w0 * ecran[0][2] + w1 * ecran[1][2] + w2 * ecran[2][2];
            let i = y * c.l + x;
            if !(0.0..=1.0).contains(&z) || z > c.profondeur[i] {
                continue;
            }
            // Interpolation correcte en perspective.
            let (p0, p1, p2) = (w0 * inv_w[0], w1 * inv_w[1], w2 * inv_w[2]);
            let somme = p0 + p1 + p2;
            let (p0, p1, p2) = (p0 / somme, p1 / somme, p2 / somme);
            let mix3 = |a: V3, b: V3, d: V3| [a[0] * p0 + b[0] * p1 + d[0] * p2, a[1] * p0 + b[1] * p1 + d[1] * p2, a[2] * p0 + b[2] * p1 + d[2] * p2];
            let uv = [s[0].uv[0] * p0 + s[1].uv[0] * p1 + s[2].uv[0] * p2, s[0].uv[1] * p0 + s[1].uv[1] * p1 + s[2].uv[1] * p2];
            let mut base = [0.0f32; 4];
            for k in 0..4 {
                base[k] = s[0].couleur[k] * p0 + s[1].couleur[k] * p1 + s[2].couleur[k] * p2;
            }
            if let Some(t) = tex {
                let tc = echantillonner(t, o, uv);
                for k in 0..4 {
                    base[k] *= tc[k];
                }
            }
            if decoupe && base[3] < 0.5 {
                continue;
            }
            let monde = mix3(s[0].monde, s[1].monde, s[2].monde);
            let mut n = mix3(s[0].normale, s[1].normale, s[2].normale);
            if !devant {
                n = math::fois(n, -1.0);
            }
            let rgb = eclairer(scene, o, monde, n, [base[0], base[1], base[2]]);
            let a = base[3];
            let src = [rgb[0] * a, rgb[1] * a, rgb[2] * a, a];
            if opaque {
                c.couleur[i] = src;
                c.profondeur[i] = z;
            } else {
                let d = c.couleur[i];
                c.couleur[i] = [src[0] + d[0] * (1.0 - a), src[1] + d[1] * (1.0 - a), src[2] + d[2] * (1.0 - a), a + d[3] * (1.0 - a)];
            }
        }
    }
}

/// Segment 3D, épaisseur `epaisseur` pixels, testé en profondeur.
fn segment(c: &mut Cible, scene: &Scene, a: &Sommet, b: &Sommet, epaisseur: f32) {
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
    let (l, h) = (c.l as f32, c.h as f32);
    let ecran = |p: [f32; 4]| [(p[0] / p[3] + 1.0) * 0.5 * l, (1.0 - p[1] / p[3]) * 0.5 * h, p[2] / p[3]];
    let (pa, pb) = (ecran(ta), ecran(tb));
    let longueur = ((pb[0] - pa[0]).powi(2) + (pb[1] - pa[1]).powi(2)).sqrt();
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
        let (x0, x1) = ((x - r).round().max(0.0) as usize, ((x + r).round() as usize).min(c.l));
        let (y0, y1) = ((y - r).round().max(0.0) as usize, ((y + r).round() as usize).min(c.h));
        for py in y0..y1 {
            for px in x0..x1 {
                let i = py * c.l + px;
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
