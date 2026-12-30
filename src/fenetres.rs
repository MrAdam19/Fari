//! Boucle d'événements partagée par toutes les fenêtres d'un script Fari
//! (boîtes de dialogue `gui_*`, fenêtre `gui_fenetre`, fenêtre de jeu `jeu_*`,
//! y compris celle du rendu logiciel, qui se passe d'eframe : [`pomper_avec`]).
//!
//! winit n'autorise qu'**une** boucle d'événements par processus. eframe en
//! garde une à lui (privée, par thread) pour `run_native` ; or le jeu a besoin
//! de *pomper* la boucle image par image (`in quant jeu_image(): …`), ce que
//! `run_native` ne permet pas. Fari possède donc sa propre boucle, et toutes
//! ses fenêtres passent par elle avec `eframe::create_native` :
//!
//! - fenêtre modale (dialogues) : on pompe en bloquant jusqu'à la fermeture ;
//! - fenêtre de jeu : on pompe un peu à chaque image, puis on rend la main au
//!   script.
//!
//! Deux pièges de winit 0.30, contournés ici :
//! - `run_app_on_demand` laisse la boucle marquée « sortie » en revenant, et
//!   `pump_app_events` ne l'efface jamais : une seule utilisation de
//!   `run_app_on_demand` rendrait toute fenêtre pompée ensuite impossible.
//!   On ne s'en sert donc **jamais** ; tout passe par le pompage, et une
//!   fenêtre fermée est lâchée avant qu'eframe ne demande la sortie.
//! - l'événement `Resumed`, où eframe crée sa fenêtre, n'arrive qu'au tout
//!   premier tour de boucle. Pour la deuxième fenêtre et les suivantes,
//!   [`Enveloppe`] le donne elle-même au premier tour qui suit l'ouverture.
//!
//! X11 est préféré à Wayland quand `DISPLAY` existe (`FARI_WAYLAND=1` pour
//! l'inverse) : sur Chromebook, une fenêtre Wayland ne reçoit jamais le focus
//! (même correctif que `fari --terminal`, voir `src/terminal/mod.rs`).

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use eframe::{EframeWinitApplication, UserEvent};
use winit::application::ApplicationHandler;
use winit::event::{DeviceEvent, DeviceId, StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::platform::pump_events::{EventLoopExtPumpEvents, PumpStatus};
use winit::window::WindowId;

thread_local! {
    static BOUCLE: RefCell<Option<EventLoop<UserEvent>>> = const { RefCell::new(None) };
}

/// X11 plutôt que Wayland ? Oui si `DISPLAY` est défini, sauf `FARI_WAYLAND=1`.
#[cfg(target_os = "linux")]
fn x11_prefere() -> bool {
    let wayland_demande = std::env::var("FARI_WAYLAND").is_ok_and(|v| !v.is_empty() && v != "0");
    !wayland_demande && std::env::var_os("DISPLAY").is_some_and(|d| !d.is_empty())
}

fn creer_boucle() -> Result<EventLoop<UserEvent>, String> {
    let mut constructeur = EventLoop::<UserEvent>::with_user_event();
    #[cfg(target_os = "linux")]
    {
        use winit::platform::x11::EventLoopBuilderExtX11;
        if x11_prefere() {
            EventLoopBuilderExtX11::with_x11(&mut constructeur);
        }
        // Un script peut ouvrir ses fenêtres depuis un `fil(…)`. winit n'accepte
        // toujours qu'une boucle par processus : le premier thread qui ouvre une
        // fenêtre est celui qui les ouvrira toutes.
        EventLoopBuilderExtX11::with_any_thread(&mut constructeur, true);
    }
    constructeur.build().map_err(|e| match e {
        winit::error::EventLoopError::RecreationAttempt =>
            "une seule boucle de fenêtres par programme : ouvrez toutes les fenêtres depuis le même fil".to_string(),
        autre => format!("{autre} (serveur d'affichage absent ou inaccessible ?)"),
    })
}

/// Donne la boucle partagée (créée au premier appel). Erreur propre si on est
/// déjà en train de la pomper (fenêtre ouverte depuis un rappel de fenêtre).
pub fn avec_boucle<R>(f: impl FnOnce(&mut EventLoop<UserEvent>) -> R) -> Result<R, String> {
    BOUCLE.with(|cellule| {
        let mut garde = cellule.try_borrow_mut().map_err(|_| {
            "impossible d'ouvrir une fenêtre depuis un rappel d'une autre fenêtre".to_string()
        })?;
        if garde.is_none() {
            *garde = Some(creer_boucle()?);
        }
        Ok(f(garde.as_mut().expect("boucle créée juste au-dessus")))
    })
}

/// Pompe la boucle partagée pour un gestionnaire winit à soi (fenêtre de jeu
/// en rendu logiciel, sans eframe) : attend au plus `delai` qu'un événement
/// arrive. Faux si la boucle s'est arrêtée.
pub fn pomper_avec<A: ApplicationHandler<UserEvent>>(delai: Option<Duration>, appli: &mut A) -> Result<bool, String> {
    let statut = avec_boucle(|boucle| boucle.pump_app_events(delai, appli))?;
    Ok(matches!(statut, PumpStatus::Continue))
}

/// Fenêtre eframe pompée à la main dans la boucle partagée.
pub struct Fenetre<'a> {
    appli: EframeWinitApplication<'a>,
    /// eframe attend `Resumed` pour créer sa fenêtre : vrai tant qu'il ne l'a
    /// pas reçu.
    a_demarrer: bool,
    fermee: Rc<Cell<bool>>,
}

impl<'a> Fenetre<'a> {
    /// Ouvre une fenêtre (elle n'apparaît qu'au premier [`Fenetre::pomper`]).
    pub fn ouvrir<A: eframe::App + 'a>(
        titre: &str,
        options: eframe::NativeOptions,
        creer: impl FnOnce(&eframe::CreationContext<'_>) -> Result<A, String> + 'a,
    ) -> Result<Self, String> {
        let fermee = Rc::new(Cell::new(false));
        let signal = fermee.clone();
        let createur: eframe::AppCreator<'a> = Box::new(move |cc| {
            let appli = creer(cc).map_err(|e| -> Box<dyn std::error::Error + Send + Sync> { e.into() })?;
            Ok(Box::new(Garde { appli, fermee: signal }))
        });
        let titre = titre.to_string();
        let appli = avec_boucle(move |boucle| eframe::create_native(&titre, options, createur, boucle))?;
        Ok(Fenetre { appli, a_demarrer: true, fermee })
    }

    /// La fenêtre a-t-elle été détruite (fermée par l'utilisateur ou le script) ?
    pub fn fermee(&self) -> bool {
        self.fermee.get()
    }

    /// Distribue les événements en attente : attend au plus `delai` qu'il en
    /// arrive (`None` : attend le prochain). Faux si la boucle s'est arrêtée.
    pub fn pomper(&mut self, delai: Option<Duration>) -> Result<bool, String> {
        // Tant que la fenêtre n'existe pas, aucun événement ne viendrait la
        // réveiller : le premier tour ne doit pas attendre.
        let delai = if self.a_demarrer { Some(Duration::ZERO) } else { delai };
        let mut env = Enveloppe { appli: &mut self.appli, a_demarrer: &mut self.a_demarrer, fermee: &self.fermee };
        let statut = avec_boucle(|boucle| boucle.pump_app_events(delai, &mut env))?;
        Ok(matches!(statut, PumpStatus::Continue))
    }

    /// Pompe jusqu'à la fermeture de la fenêtre (fenêtre modale).
    pub fn executer(mut self) -> Result<(), String> {
        while !self.fermee() {
            if !self.pomper(None)? {
                break;
            }
        }
        drop(self);
        vider();
        Ok(())
    }
}

/// Après la destruction d'une fenêtre : un tour de boucle à vide, pour que le
/// serveur d'affichage la retire de l'écran tout de suite (sinon elle resterait
/// figée jusqu'à la fenêtre suivante) et pour jeter ses derniers événements.
pub fn vider() {
    struct Vide;
    impl ApplicationHandler<UserEvent> for Vide {
        fn resumed(&mut self, _: &ActiveEventLoop) {}
        fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, _: WindowEvent) {}
    }
    let _ = avec_boucle(|boucle| boucle.pump_app_events(Some(Duration::ZERO), &mut Vide));
}

/// Application eframe qui signale sa destruction (`on_exit`, appelé par eframe
/// quand il détruit la fenêtre).
struct Garde<A> {
    appli: A,
    fermee: Rc<Cell<bool>>,
}

impl<A: eframe::App> eframe::App for Garde<A> {
    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.appli.logic(ctx, frame);
    }
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.appli.ui(ui, frame);
    }
    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        self.appli.clear_color(visuals)
    }
    fn on_exit(&mut self) {
        self.appli.on_exit();
        self.fermee.set(true);
    }
}

/// Transmet tout à eframe, et lui donne `Resumed` au premier tour qui suit
/// l'ouverture si la boucle tournait déjà (voir l'en-tête du module).
///
/// Une fois la fenêtre détruite, plus rien n'est transmis : eframe, recevant
/// encore un événement sans fenêtre, demanderait la sortie de la boucle — ce
/// qui la bloquerait pour toutes les fenêtres suivantes.
struct Enveloppe<'b, 'a> {
    appli: &'b mut EframeWinitApplication<'a>,
    a_demarrer: &'b mut bool,
    fermee: &'b Rc<Cell<bool>>,
}

impl ApplicationHandler<UserEvent> for Enveloppe<'_, '_> {
    fn new_events(&mut self, boucle: &ActiveEventLoop, cause: StartCause) {
        if self.fermee.get() { return; }
        self.appli.new_events(boucle, cause);
        if *self.a_demarrer && cause != StartCause::Init {
            *self.a_demarrer = false;
            self.appli.resumed(boucle);
        }
    }
    fn resumed(&mut self, boucle: &ActiveEventLoop) {
        if self.fermee.get() { return; }
        *self.a_demarrer = false;
        self.appli.resumed(boucle);
    }
    fn user_event(&mut self, boucle: &ActiveEventLoop, evenement: UserEvent) {
        if self.fermee.get() { return; }
        self.appli.user_event(boucle, evenement);
    }
    fn window_event(&mut self, boucle: &ActiveEventLoop, id: WindowId, evenement: WindowEvent) {
        if self.fermee.get() { return; }
        self.appli.window_event(boucle, id, evenement);
    }
    fn device_event(&mut self, boucle: &ActiveEventLoop, id: DeviceId, evenement: DeviceEvent) {
        if self.fermee.get() { return; }
        self.appli.device_event(boucle, id, evenement);
    }
    fn about_to_wait(&mut self, boucle: &ActiveEventLoop) {
        if self.fermee.get() { return; }
        self.appli.about_to_wait(boucle);
    }
    fn suspended(&mut self, boucle: &ActiveEventLoop) {
        if self.fermee.get() { return; }
        self.appli.suspended(boucle);
    }
    fn exiting(&mut self, boucle: &ActiveEventLoop) {
        if self.fermee.get() { return; }
        self.appli.exiting(boucle);
    }
    fn memory_warning(&mut self, boucle: &ActiveEventLoop) {
        if self.fermee.get() { return; }
        self.appli.memory_warning(boucle);
    }
}
