//! Fenêtre de jeu : application eframe pompée image par image.
//!
//! Le script et la fenêtre se partagent un [`Partage`] : `jeu_image()` y
//! dépose les commandes de l'image, demande un rendu et pompe la boucle
//! d'événements (`crate::fenetres`) jusqu'à ce que [`JeuApp`] l'ait peinte ;
//! en retour, la fenêtre y laisse les événements clavier/souris reçus.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use egui::{Color32, ColorImage, Event, LayerId, Modifiers, Vec2, ViewportCommand};

use super::dessin::{placer, rendre, CacheTextures, Cmd, ModeEchelle, Placement};
use crate::fenetres::Fenetre;

pub struct Partage {
    pub cmds: Vec<Cmd>,
    pub logique: Vec2,
    pub mode: ModeEchelle,
    /// Couleur des bandes autour de la zone de jeu.
    pub bandes: Color32,
    pub evenements: Vec<Event>,
    pub modifs: Modifiers,
    pub placement: Placement,
    pub taille_fenetre: Vec2,
    pub peinte: bool,
    pub commandes: Vec<ViewportCommand>,
    pub capture_demandee: bool,
    pub capture: Option<Arc<ColorImage>>,
    pub ctx: Option<egui::Context>,
}

pub struct JeuApp {
    partage: Rc<RefCell<Partage>>,
    cache: CacheTextures,
    rendu3d: super::trois_d::Rendu,
    adaptateur_affiche: bool,
}

/// `FARI_JEU_JOURNAL=1` : carte graphique utilisée et temps de chaque image sur la sortie d'erreur.
pub fn journal() -> bool {
    static J: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *J.get_or_init(|| std::env::var("FARI_JEU_JOURNAL").is_ok_and(|v| !v.is_empty() && v != "0"))
}

impl eframe::App for JeuApp {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let debut_ui = Instant::now();
        if journal() && !self.adaptateur_affiche {
            self.adaptateur_affiche = true;
            if let Some(rs) = frame.wgpu_render_state() {
                let i = rs.adapter.get_info();
                eprintln!("[jeu] carte graphique : {} ({:?}, {:?}, pilote {} {})", i.name, i.backend, i.device_type, i.driver, i.driver_info);
            }
        }
        let ctx = ui.ctx().clone();
        let mut p = self.partage.borrow_mut();
        let p = &mut *p;
        ctx.input(|i| {
            p.evenements.extend(i.events.iter().cloned());
            p.modifs = i.modifiers;
        });
        for c in p.commandes.drain(..) {
            ctx.send_viewport_cmd(c);
        }
        if std::mem::take(&mut p.capture_demandee) {
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
        }
        let ecran = ctx.content_rect();
        p.taille_fenetre = ecran.size();
        let logique = if p.mode == ModeEchelle::Aucune { ecran.size() } else { p.logique };
        let placement = placer(ecran, logique, p.mode);
        let painter = ctx.layer_painter(LayerId::background());
        painter.rect_filled(ecran, 0.0, p.bandes);
        let decoupe = painter.with_clip_rect(placement.zone);
        let rendu3d = &mut self.rendu3d;
        rendu3d.debut_image();
        let mut temps3d = std::time::Duration::ZERO;
        rendre(&ctx, &decoupe, &p.cmds, placement, &mut self.cache, &mut |scene, zone| {
            let debut = Instant::now();
            let f = rendu3d.forme(&ctx, frame, scene, zone);
            temps3d += debut.elapsed();
            f
        });
        if journal() && !temps3d.is_zero() {
            eprintln!("[jeu] 3D : {:.1} ms", temps3d.as_secs_f64() * 1000.0);
        }
        p.placement = placement;
        p.peinte = true;
        if journal() {
            eprintln!("[jeu] rendu egui : {:.1} ms", debut_ui.elapsed().as_secs_f64() * 1000.0);
        }
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 1.0]
    }
}

/// Fenêtre de jeu ouverte.
pub struct FenetreJeu {
    fenetre: Fenetre<'static>,
    pub partage: Rc<RefCell<Partage>>,
}

pub struct OptionsFenetre {
    pub titre: String,
    pub taille: Vec2,
    pub redimensionnable: bool,
    pub plein_ecran: bool,
    pub vsync: bool,
}

impl FenetreJeu {
    pub fn ouvrir(o: &OptionsFenetre, logique: Vec2, mode: ModeEchelle, bandes: Color32) -> Result<FenetreJeu, String> {
        let partage = Rc::new(RefCell::new(Partage {
            cmds: Vec::new(),
            logique,
            mode,
            bandes,
            evenements: Vec::new(),
            modifs: Modifiers::default(),
            placement: placer(egui::Rect::from_min_size(egui::Pos2::ZERO, o.taille), logique, mode),
            taille_fenetre: o.taille,
            peinte: false,
            commandes: Vec::new(),
            capture_demandee: false,
            capture: None,
            ctx: None,
        }));
        let mut viewport = egui::ViewportBuilder::default()
            .with_title(o.titre.clone())
            .with_inner_size(o.taille)
            .with_resizable(o.redimensionnable)
            .with_fullscreen(o.plein_ecran)
            .with_app_id("fari-jeu");
        if !o.redimensionnable {
            viewport = viewport.with_maximize_button(false);
        }
        let mut wgpu_options = eframe::egui_wgpu::WgpuConfiguration::default();
        wgpu_options.surface.present_mode = if o.vsync { eframe::wgpu::PresentMode::AutoVsync } else { eframe::wgpu::PresentMode::AutoNoVsync };
        let options = eframe::NativeOptions {
            viewport,
            wgpu_options,
            // Pour la 3D : tampon de profondeur dans la passe de rendu d'egui.
            depth_buffer: 24,
            ..Default::default()
        };
        let pour_app = partage.clone();
        let fenetre = Fenetre::ouvrir(&o.titre, options, move |cc| {
            pour_app.borrow_mut().ctx = Some(cc.egui_ctx.clone());
            Ok(JeuApp { partage: pour_app, cache: CacheTextures::default(), rendu3d: super::trois_d::Rendu::default(), adaptateur_affiche: false })
        })?;
        let mut f = FenetreJeu { fenetre, partage };
        // Attendre que la fenêtre existe et ait peint une première image.
        let debut = Instant::now();
        while !f.partage.borrow().peinte {
            if f.fenetre.fermee() || !f.fenetre.pomper(Some(Duration::from_millis(5)))? {
                return Err("la fenêtre de jeu s'est fermée aussitôt ouverte".into());
            }
            if debut.elapsed() > Duration::from_secs(10) {
                return Err("la fenêtre de jeu n'apparaît pas (serveur d'affichage ?)".into());
            }
        }
        Ok(f)
    }

    pub fn ctx(&self) -> Option<egui::Context> {
        self.partage.borrow().ctx.clone()
    }

    /// Peint `cmds` et pompe les événements ; renvoie faux si la fenêtre a été
    /// fermée. Ne bloque pas plus de 250 ms (fenêtre réduite : le jeu continue).
    pub fn image(&mut self, cmds: Vec<Cmd>) -> Result<bool, String> {
        {
            let mut p = self.partage.borrow_mut();
            p.cmds = cmds;
            p.peinte = false;
            if let Some(ctx) = &p.ctx {
                ctx.request_repaint();
            }
        }
        let debut = Instant::now();
        let mut tours = 0;
        loop {
            tours += 1;
            if !self.fenetre.pomper(Some(Duration::from_millis(1)))? || self.fenetre.fermee() {
                return Ok(false);
            }
            if self.partage.borrow().peinte || debut.elapsed() > Duration::from_millis(250) {
                if journal() {
                    eprintln!("[jeu] image : {:.1} ms, {tours} tours de boucle", debut.elapsed().as_secs_f64() * 1000.0);
                }
                return Ok(true);
            }
        }
    }

    /// Capture de l'image affichée (attend qu'egui la renvoie, au plus 3 s).
    pub fn capture(&mut self) -> Result<Arc<ColorImage>, String> {
        self.partage.borrow_mut().capture = None;
        self.partage.borrow_mut().capture_demandee = true;
        let debut = Instant::now();
        while debut.elapsed() < Duration::from_secs(3) {
            if let Some(ctx) = self.ctx() {
                ctx.request_repaint();
            }
            if !self.fenetre.pomper(Some(Duration::from_millis(5)))? || self.fenetre.fermee() {
                return Err("fenêtre fermée pendant la capture".into());
            }
            let mut p = self.partage.borrow_mut();
            let mut trouvee = None;
            p.evenements.retain(|e| match e {
                Event::Screenshot { image, .. } => {
                    trouvee = Some(image.clone());
                    false
                }
                _ => true,
            });
            if let Some(image) = trouvee {
                return Ok(image);
            }
        }
        Err("la capture d'écran n'est pas arrivée".into())
    }

    /// Ferme la fenêtre proprement (eframe la détruit, puis la boucle est vidée).
    pub fn fermer(mut self) {
        self.partage.borrow_mut().commandes.push(ViewportCommand::Close);
        let debut = Instant::now();
        while !self.fenetre.fermee() && debut.elapsed() < Duration::from_secs(2) {
            if let Some(ctx) = self.ctx() {
                ctx.request_repaint();
            }
            if !matches!(self.fenetre.pomper(Some(Duration::from_millis(5))), Ok(true)) {
                break;
            }
        }
        drop(self);
        crate::fenetres::vider();
    }
}
