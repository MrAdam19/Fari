//! Jeu sans fenêtre : même rendu egui, mais peint en mémoire par un petit
//! rastériseur logiciel au lieu du GPU.
//!
//! Sert aux tests (CI sans écran), aux captures `jeu_capture` d'un jeu lancé
//! avec `{"sans_fenetre": vrai}` ou `FARI_JEU_SANS_FENETRE=1`, et à vérifier un
//! jeu image par image. Le temps y avance d'un pas fixe (1 / ips) : un même
//! script donne toujours les mêmes images. La 3D n'y est pas rendue.

use std::collections::HashMap;

use egui::epaint::{ClippedPrimitive, ClippedShape, Primitive};
use egui::{Color32, TextureFilter, ColorImage, ImageData, LayerId, Pos2, RawInput, Rect, TextureId, TextureOptions, Vec2};

use super::dessin::{placer, rendre, CacheTextures, Cmd, ModeEchelle, Placement};

struct Texture {
    taille: [usize; 2],
    pixels: Vec<Color32>,
    options: TextureOptions,
}

pub struct SansFenetre {
    ctx: egui::Context,
    textures: HashMap<TextureId, Texture>,
    formes: Vec<ClippedShape>,
    cache: CacheTextures,
    rendu3d: super::trois_d::logiciel::RenduLogiciel,
    pub placement: Placement,
    taille: Vec2,
    temps: f64,
}

impl SansFenetre {
    pub fn new(taille: Vec2) -> SansFenetre {
        let mut s = SansFenetre {
            ctx: egui::Context::default(),
            textures: HashMap::new(),
            formes: Vec::new(),
            cache: CacheTextures::default(),
            rendu3d: Default::default(),
            placement: placer(Rect::from_min_size(Pos2::ZERO, taille), taille, ModeEchelle::Aucune),
            taille,
            temps: 0.0,
        };
        // Une première passe vide : les polices sont prêtes pour `texte_mesurer`.
        s.image(&[], taille, ModeEchelle::Aucune, Color32::BLACK, 1.0 / 60.0);
        s
    }

    pub fn ctx(&self) -> egui::Context {
        self.ctx.clone()
    }

    /// Prépare une image (sans la rastériser : seulement à la capture).
    pub fn image(&mut self, cmds: &[Cmd], logique: Vec2, mode: ModeEchelle, bandes: Color32, dt: f64) {
        self.temps += dt;
        let ecran = Rect::from_min_size(Pos2::ZERO, self.taille);
        let entree = RawInput { screen_rect: Some(ecran), time: Some(self.temps), predicted_dt: dt as f32, focused: true, ..Default::default() };
        let logique = if mode == ModeEchelle::Aucune { self.taille } else { logique };
        let placement = placer(ecran, logique, mode);
        let cache = &mut self.cache;
        let rendu3d = &mut self.rendu3d;
        rendu3d.debut_image();
        let sortie = self.ctx.run_ui(entree, |ui| {
            let painter = ui.ctx().layer_painter(LayerId::background());
            painter.rect_filled(ecran, 0.0, bandes);
            let decoupe = painter.with_clip_rect(placement.zone);
            let ctx = ui.ctx().clone();
            rendre(&ctx, &decoupe, cmds, placement, cache, &mut |scene, zone| rendu3d.forme(&ctx, scene, zone));
        });
        for (id, delta) in sortie.textures_delta.set {
            let ImageData::Color(image) = delta.image;
            match (delta.pos, self.textures.get_mut(&id)) {
                (Some([x0, y0]), Some(t)) => {
                    for y in 0..image.size[1] {
                        for x in 0..image.size[0] {
                            if x0 + x < t.taille[0] && y0 + y < t.taille[1] {
                                t.pixels[(y0 + y) * t.taille[0] + x0 + x] = image.pixels[y * image.size[0] + x];
                            }
                        }
                    }
                    t.options = delta.options;
                }
                _ => {
                    self.textures.insert(id, Texture { taille: image.size, pixels: image.pixels.clone(), options: delta.options });
                }
            }
        }
        for id in sortie.textures_delta.free {
            self.textures.remove(&id);
        }
        self.formes = sortie.shapes;
        self.placement = placement;
    }

    /// Rastérise la dernière image préparée.
    pub fn capture(&self) -> ColorImage {
        let primitives = self.ctx.tessellate(self.formes.clone(), 1.0);
        rasteriser(&primitives, [self.taille.x.round() as usize, self.taille.y.round() as usize], &self.textures)
    }
}

fn rasteriser(primitives: &[ClippedPrimitive], taille: [usize; 2], textures: &HashMap<TextureId, Texture>) -> ColorImage {
    let [l, h] = taille;
    let mut tampon = vec![[0.0f32; 4]; l * h];
    for prim in primitives {
        let Primitive::Mesh(m) = &prim.primitive else { continue };
        let Some(tex) = textures.get(&m.texture_id) else { continue };
        let clip = prim.clip_rect.intersect(Rect::from_min_size(Pos2::ZERO, Vec2::new(l as f32, h as f32)));
        if clip.width() <= 0.0 || clip.height() <= 0.0 {
            continue;
        }
        for tri in m.indices.as_chunks::<3>().0 {
            let [a, b, c] = [tri[0], tri[1], tri[2]].map(|i| m.vertices[i as usize]);
            triangle(&mut tampon, l, clip, [a, b, c], tex);
        }
    }
    let pixels = tampon
        .iter()
        .map(|p| {
            let o = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
            Color32::from_rgba_premultiplied(o(p[0]), o(p[1]), o(p[2]), o(p[3]))
        })
        .collect();
    ColorImage::new(taille, pixels)
}

fn triangle(tampon: &mut [[f32; 4]], l: usize, clip: Rect, v: [egui::epaint::Vertex; 3], tex: &Texture) {
    let (p0, p1, p2) = (v[0].pos, v[1].pos, v[2].pos);
    let aire = (p1.x - p0.x) * (p2.y - p0.y) - (p1.y - p0.y) * (p2.x - p0.x);
    if aire.abs() < 1e-9 {
        return;
    }
    let x0 = p0.x.min(p1.x).min(p2.x).max(clip.min.x).floor() as i64;
    let x1 = p0.x.max(p1.x).max(p2.x).min(clip.max.x).ceil() as i64;
    let y0 = p0.y.min(p1.y).min(p2.y).max(clip.min.y).floor() as i64;
    let y1 = p0.y.max(p1.y).max(p2.y).min(clip.max.y).ceil() as i64;
    let couleur = |c: Color32| [c.r() as f32 / 255.0, c.g() as f32 / 255.0, c.b() as f32 / 255.0, c.a() as f32 / 255.0];
    let cs = [couleur(v[0].color), couleur(v[1].color), couleur(v[2].color)];
    let lisse = tex.options.magnification == TextureFilter::Linear;
    for y in y0.max(0)..y1 {
        for x in x0.max(0)..x1 {
            let p = Pos2::new(x as f32 + 0.5, y as f32 + 0.5);
            if !clip.contains(p) {
                continue;
            }
            let w0 = ((p1.x - p.x) * (p2.y - p.y) - (p1.y - p.y) * (p2.x - p.x)) / aire;
            let w1 = ((p2.x - p.x) * (p0.y - p.y) - (p2.y - p.y) * (p0.x - p.x)) / aire;
            let w2 = 1.0 - w0 - w1;
            if w0 < -1e-6 || w1 < -1e-6 || w2 < -1e-6 {
                continue;
            }
            let uv = v[0].uv.to_vec2() * w0 + v[1].uv.to_vec2() * w1 + v[2].uv.to_vec2() * w2;
            let t = echantillon(tex, uv, lisse);
            let mut src = [0.0f32; 4];
            for k in 0..4 {
                src[k] = (cs[0][k] * w0 + cs[1][k] * w1 + cs[2][k] * w2) * t[k];
            }
            let d = &mut tampon[y as usize * l + x as usize];
            for k in 0..4 {
                d[k] = src[k] + d[k] * (1.0 - src[3]);
            }
        }
    }
}

fn echantillon(tex: &Texture, uv: Vec2, lisse: bool) -> [f32; 4] {
    let [tl, th] = tex.taille;
    if tl == 0 || th == 0 {
        return [1.0; 4];
    }
    let lire = |x: i64, y: i64| {
        let c = tex.pixels[y.clamp(0, th as i64 - 1) as usize * tl + x.clamp(0, tl as i64 - 1) as usize];
        [c.r() as f32 / 255.0, c.g() as f32 / 255.0, c.b() as f32 / 255.0, c.a() as f32 / 255.0]
    };
    let (fx, fy) = (uv.x * tl as f32, uv.y * th as f32);
    if !lisse {
        return lire(fx.floor() as i64, fy.floor() as i64);
    }
    let (gx, gy) = (fx - 0.5, fy - 0.5);
    let (ix, iy) = (gx.floor(), gy.floor());
    let (tx, ty) = (gx - ix, gy - iy);
    let (ix, iy) = (ix as i64, iy as i64);
    let (a, b, c, d) = (lire(ix, iy), lire(ix + 1, iy), lire(ix, iy + 1), lire(ix + 1, iy + 1));
    let mut r = [0.0; 4];
    for k in 0..4 {
        r[k] = (a[k] * (1.0 - tx) + b[k] * tx) * (1.0 - ty) + (c[k] * (1.0 - tx) + d[k] * tx) * ty;
    }
    r
}
