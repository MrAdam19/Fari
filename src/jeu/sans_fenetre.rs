//! Jeu sans fenêtre : même rendu egui, peint en mémoire par le rastériseur
//! logiciel (`raster.rs`, celui du rendu « logiciel » des fenêtres).
//!
//! Sert aux tests (CI sans écran), aux captures `jeu_capture` d'un jeu lancé
//! avec `{"sans_fenetre": vrai}` ou `FARI_JEU_SANS_FENETRE=1`, et à vérifier un
//! jeu image par image. Le temps y avance d'un pas fixe (1 / ips) : un même
//! script donne toujours les mêmes images. La 3D y passe par le rendu
//! logiciel (`trois_d/logiciel.rs`).

use egui::epaint::ClippedShape;
use egui::{Color32, ColorImage, LayerId, Pos2, RawInput, Rect, Vec2};

use super::dessin::{placer, rendre, CacheTextures, Cmd, ModeEchelle, Placement};
use super::raster;

pub struct SansFenetre {
    ctx: egui::Context,
    textures: raster::Textures,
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
            textures: raster::Textures::default(),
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
        self.textures.appliquer(&sortie.textures_delta);
        self.formes = sortie.shapes;
        self.placement = placement;
    }

    /// Rastérise la dernière image préparée.
    pub fn capture(&self) -> ColorImage {
        let primitives = self.ctx.tessellate(self.formes.clone(), 1.0);
        let [l, h] = [self.taille.x.round() as usize, self.taille.y.round() as usize];
        let mut pixels = vec![0u32; l * h];
        raster::peindre(&primitives, &self.textures, 1.0, &mut pixels, l, h, Color32::BLACK);
        raster::vers_image(&pixels, l, h)
    }
}
