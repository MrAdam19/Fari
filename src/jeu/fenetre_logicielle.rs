//! Fenêtre de jeu en rendu logiciel : une fenêtre winit sans carte
//! graphique. À chaque image, egui prépare les formes (même code que le
//! rendu par carte graphique : [`super::fenetre::peindre`]), Fari les peint
//! sur le processeur ([`super::raster`]) et donne les pixels au serveur
//! d'affichage (`softbuffer` : mémoire partagée sous X11, `wl_shm` sous
//! Wayland). Le clavier et la souris passent par `egui-winit`, comme dans
//! eframe : le jeu reçoit exactement les mêmes événements.
//!
//! La fenêtre est pompée dans la boucle partagée (`crate::fenetres`) ; elle
//! n'existe qu'au premier tour de boucle (winit ne crée de fenêtre que
//! pendant un tour).

use std::cell::RefCell;
use std::num::NonZeroU32;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::UserEvent;
use egui::epaint::ClippedPrimitive;
use egui::{Color32, ColorImage, ViewportBuilder, ViewportCommand, ViewportId, ViewportInfo};
use winit::application::ApplicationHandler;
use winit::event::{DeviceEvent, DeviceId, StartCause, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::window::{Window, WindowId};

use super::dessin::CacheTextures;
use super::fenetre::{journal, peindre, Partage};
use super::raster;
use super::trois_d::logiciel::RenduLogiciel;

/// Côté maximal des textures annoncé à egui : rien ne le limite ici, sauf la mémoire.
const COTE_MAX_TEXTURE: usize = 16384;

/// La fenêtre une fois créée par winit.
struct Vivante {
    fenetre: Rc<Window>,
    surface: softbuffer::Surface<Rc<Window>, Rc<Window>>,
    entree: egui_winit::State,
}

pub struct FenetreLogicielle {
    constructeur: ViewportBuilder,
    vivante: Option<Vivante>,
    creation_tentee: bool,
    fermee: bool,
    erreur: Option<String>,
    ctx: egui::Context,
    info: ViewportInfo,
    textures: raster::Textures,
    cache: CacheTextures,
    rendu3d: RenduLogiciel,
    /// Dernière image préparée, pour `jeu_capture`.
    primitives: Vec<ClippedPrimitive>,
    ppp: f32,
    taille: [usize; 2],
}

impl FenetreLogicielle {
    /// Ouvre la fenêtre et peint une première image (vide) : les polices sont
    /// alors prêtes pour `texte_mesurer`.
    pub fn ouvrir(constructeur: ViewportBuilder, partage: &Rc<RefCell<Partage>>) -> Result<Box<FenetreLogicielle>, String> {
        let ctx = egui::Context::default();
        partage.borrow_mut().ctx = Some(ctx.clone());
        let mut f = Box::new(FenetreLogicielle {
            constructeur,
            vivante: None,
            creation_tentee: false,
            fermee: false,
            erreur: None,
            ctx,
            info: ViewportInfo::default(),
            textures: raster::Textures::default(),
            cache: CacheTextures::default(),
            rendu3d: RenduLogiciel::default(),
            primitives: Vec::new(),
            ppp: 1.0,
            taille: [0, 0],
        });
        let debut = Instant::now();
        while f.vivante.is_none() {
            let continuer = f.pomper(Duration::from_millis(5))?;
            if let Some(e) = f.erreur.take() {
                return Err(e);
            }
            if !continuer || f.fermee {
                return Err("la fenêtre de jeu s'est fermée aussitôt ouverte".into());
            }
            if debut.elapsed() > Duration::from_secs(10) {
                return Err("la fenêtre de jeu n'apparaît pas (serveur d'affichage ?)".into());
            }
        }
        f.image(partage)?;
        Ok(f)
    }

    fn pomper(&mut self, delai: Duration) -> Result<bool, String> {
        crate::fenetres::pomper_avec(Some(delai), self)
    }

    fn creer(&mut self, boucle: &ActiveEventLoop) {
        if self.creation_tentee {
            return;
        }
        self.creation_tentee = true;
        match self.creer_fenetre(boucle) {
            Ok(v) => self.vivante = Some(v),
            Err(e) => self.erreur = Some(e),
        }
    }

    fn creer_fenetre(&mut self, boucle: &ActiveEventLoop) -> Result<Vivante, String> {
        let fenetre = egui_winit::create_window(&self.ctx, boucle, &self.constructeur).map_err(|e| format!("création de la fenêtre : {e}"))?;
        let fenetre = Rc::new(fenetre);
        let contexte = softbuffer::Context::new(fenetre.clone()).map_err(|e| format!("rendu logiciel : {e}"))?;
        let surface = softbuffer::Surface::new(&contexte, fenetre.clone()).map_err(|e| format!("rendu logiciel : {e}"))?;
        let entree = egui_winit::State::new(
            self.ctx.clone(),
            ViewportId::ROOT,
            boucle,
            Some(fenetre.scale_factor() as f32),
            fenetre.theme(),
            Some(COTE_MAX_TEXTURE),
        );
        egui_winit::update_viewport_info(&mut self.info, &self.ctx, &fenetre, true);
        Ok(Vivante { fenetre, surface, entree })
    }

    /// Peint l'image déposée dans `partage` et relève les événements ;
    /// faux si la fenêtre a été fermée.
    pub fn image(&mut self, partage: &Rc<RefCell<Partage>>) -> Result<bool, String> {
        let continuer = self.pomper(Duration::ZERO)?;
        if let Some(e) = self.erreur.take() {
            return Err(e);
        }
        if !continuer || self.fermee {
            return Ok(false);
        }
        let Some(v) = &mut self.vivante else { return Ok(true) };
        let debut = Instant::now();

        // Passe egui : formes de l'image, événements pour le jeu.
        let mut entree = v.entree.take_egui_input(&v.fenetre);
        egui_winit::update_viewport_info(&mut self.info, &self.ctx, &v.fenetre, false);
        entree.viewports.insert(ViewportId::ROOT, self.info.clone());
        self.info.events.clear();
        let (cache, rendu3d) = (&mut self.cache, &mut self.rendu3d);
        rendu3d.debut_image();
        let mut temps3d = Duration::ZERO;
        let sortie = {
            let mut p = partage.borrow_mut();
            self.ctx.run_ui(entree, |ui| {
                let ctx = ui.ctx().clone();
                peindre(&ctx, &mut p, cache, &mut |scene, zone| {
                    let t = Instant::now();
                    let forme = rendu3d.forme(&ctx, scene, zone);
                    temps3d += t.elapsed();
                    forme
                });
            })
        };
        v.entree.handle_platform_output(&v.fenetre, sortie.platform_output);
        if let Some(vo) = sortie.viewport_output.get(&ViewportId::ROOT) {
            if vo.commands.iter().any(|c| matches!(c, ViewportCommand::Close)) {
                self.vivante = None;
                self.fermee = true;
                return Ok(false);
            }
            let mut actions = Vec::new();
            egui_winit::process_viewport_commands(&self.ctx, &mut self.info, vo.commands.iter().cloned(), &v.fenetre, &mut actions);
        }
        self.textures.appliquer(&sortie.textures_delta);
        self.ppp = sortie.pixels_per_point;
        self.primitives = self.ctx.tessellate(sortie.shapes, self.ppp);
        let fin_egui = Instant::now();

        // Pixels, puis présentation (rien à peindre si la fenêtre est réduite).
        let taille = v.fenetre.inner_size();
        self.taille = [taille.width as usize, taille.height as usize];
        let (Some(l), Some(h)) = (NonZeroU32::new(taille.width), NonZeroU32::new(taille.height)) else {
            return Ok(true);
        };
        v.surface.resize(l, h).map_err(|e| format!("rendu logiciel : {e}"))?;
        let mut tampon = v.surface.buffer_mut().map_err(|e| format!("rendu logiciel : {e}"))?;
        raster::peindre(&self.primitives, &self.textures, self.ppp, &mut tampon, self.taille[0], self.taille[1], Color32::BLACK);
        let fin_pixels = Instant::now();
        tampon.present().map_err(|e| format!("rendu logiciel : {e}"))?;
        if journal() {
            let ms = |d: Duration| d.as_secs_f64() * 1000.0;
            if !temps3d.is_zero() {
                eprintln!("[jeu] 3D : {:.1} ms", ms(temps3d));
            }
            eprintln!(
                "[jeu] image : {:.1} ms (egui {:.1}, pixels {:.1}, présentation {:.1}), {} × {}",
                ms(debut.elapsed()),
                ms(fin_egui - debut),
                ms(fin_pixels - fin_egui),
                ms(fin_pixels.elapsed()),
                taille.width,
                taille.height
            );
        }
        Ok(true)
    }

    /// L'image affichée, repeinte à l'identique.
    pub fn capture(&self) -> Result<Arc<ColorImage>, String> {
        let [l, h] = self.taille;
        if l == 0 || h == 0 {
            return Err("la fenêtre est réduite : rien à capturer".into());
        }
        let mut pixels = vec![0u32; l * h];
        raster::peindre(&self.primitives, &self.textures, self.ppp, &mut pixels, l, h, Color32::BLACK);
        Ok(Arc::new(raster::vers_image(&pixels, l, h)))
    }
}

impl ApplicationHandler<UserEvent> for FenetreLogicielle {
    fn new_events(&mut self, boucle: &ActiveEventLoop, _cause: StartCause) {
        self.creer(boucle);
    }

    fn resumed(&mut self, boucle: &ActiveEventLoop) {
        self.creer(boucle);
    }

    fn window_event(&mut self, _boucle: &ActiveEventLoop, id: WindowId, evenement: WindowEvent) {
        let Some(v) = &mut self.vivante else { return };
        if v.fenetre.id() != id {
            return;
        }
        if matches!(evenement, WindowEvent::CloseRequested | WindowEvent::Destroyed) {
            self.vivante = None;
            self.fermee = true;
            return;
        }
        let _ = v.entree.on_window_event(&v.fenetre, &evenement);
    }

    fn device_event(&mut self, _boucle: &ActiveEventLoop, _id: DeviceId, evenement: DeviceEvent) {
        if let (Some(v), DeviceEvent::MouseMotion { delta }) = (&mut self.vivante, evenement) {
            v.entree.on_mouse_motion(delta);
        }
    }
}
