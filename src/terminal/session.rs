//! Une session : un programme dans un pseudo-terminal, émulé par
//! `alacritty_terminal` (analyse VT, grille, historique, sélection) dans son
//! propre fil de lecture.

use std::borrow::Cow;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use alacritty_terminal::event::{Event, EventListener, Notify, OnResize, WindowSize};
use alacritty_terminal::event_loop::{EventLoop, Msg, Notifier};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::{Config, Term};
use alacritty_terminal::tty;

/// Reçoit les événements du terminal (titre, cloche, fin du programme…) et
/// réveille l'interface.
#[derive(Clone)]
pub struct Relais {
    evenements: Arc<Mutex<Vec<Event>>>,
    ctx: egui::Context,
}

impl EventListener for Relais {
    fn send_event(&self, e: Event) {
        self.evenements.lock().unwrap_or_else(|e| e.into_inner()).push(e);
        self.ctx.request_repaint();
    }
}

/// Taille de la grille, en cases.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Grille {
    pub colonnes: usize,
    pub lignes: usize,
}

impl Dimensions for Grille {
    fn total_lines(&self) -> usize { self.lignes }
    fn screen_lines(&self) -> usize { self.lignes }
    fn columns(&self) -> usize { self.colonnes }
}

/// Le programme à lancer dans chaque onglet.
#[derive(Clone, Debug)]
pub struct Commande {
    pub programme: String,
    pub arguments: Vec<String>,
    pub dossier: Option<PathBuf>,
}

impl Commande {
    /// Nom court pour le titre de l'onglet.
    pub fn nom(&self) -> String {
        if self.arguments.first().is_some_and(|a| a == "--shell") {
            return "Fari".to_string();
        }
        std::path::Path::new(&self.programme)
            .file_name()
            .map_or_else(|| self.programme.clone(), |n| n.to_string_lossy().into_owned())
    }
}

pub struct Session {
    pub term: Arc<FairMutex<Term<Relais>>>,
    canal: Notifier,
    evenements: Arc<Mutex<Vec<Event>>>,
    pub grille: Grille,
    /// Titre fixé par le programme (OSC 0/2).
    pub titre: Option<String>,
    pub nom: String,
    pub fini: bool,
    pub cloche: Option<Instant>,
    /// Défilement de molette pas encore appliqué (fraction de ligne).
    pub defilement: f32,
    /// Processus lancé dans le pseudo-terminal.
    pid: u32,
}

impl Session {
    pub fn nouvelle(id: u64, ctx: &egui::Context, commande: &Commande, grille: Grille, cellule: (u16, u16)) -> std::io::Result<Session> {
        let evenements = Arc::new(Mutex::new(Vec::new()));
        let relais = Relais { evenements: evenements.clone(), ctx: ctx.clone() };
        let config = Config { scrolling_history: 10_000, ..Config::default() };
        let term = Arc::new(FairMutex::new(Term::new(config, &grille, relais.clone())));

        let mut env = HashMap::new();
        env.insert("TERM".to_string(), "xterm-256color".to_string());
        env.insert("COLORTERM".to_string(), "truecolor".to_string());
        env.insert("TERM_PROGRAM".to_string(), "fari".to_string());
        env.insert("TERM_PROGRAM_VERSION".to_string(), env!("CARGO_PKG_VERSION").to_string());
        env.insert("FARI_TERMINAL".to_string(), "1".to_string());
        let options = tty::Options {
            shell: Some(tty::Shell::new(commande.programme.clone(), commande.arguments.clone())),
            working_directory: commande.dossier.clone(),
            drain_on_exit: true,
            env,
        };
        let pty = tty::new(&options, taille_fenetre(grille, cellule), id)?;
        let pid = pty.child().id();
        let boucle = EventLoop::new(term.clone(), relais, pty, true, false)?;
        let canal = Notifier(boucle.channel());
        // Le fil s'arrête à la fin du programme ou sur `Msg::Shutdown` ; il
        // libère alors le pseudo-terminal (SIGHUP au programme s'il tourne
        // encore).
        let _ = boucle.spawn();
        Ok(Session {
            term,
            canal,
            evenements,
            grille,
            titre: None,
            nom: commande.nom(),
            fini: false,
            cloche: None,
            defilement: 0.0,
            pid,
        })
    }

    pub fn ecrire(&self, octets: impl Into<Cow<'static, [u8]>>) {
        self.canal.notify(octets);
    }

    pub fn redimensionner(&mut self, grille: Grille, cellule: (u16, u16)) {
        if grille == self.grille { return; }
        self.grille = grille;
        self.term.lock().resize(grille);
        self.canal.on_resize(taille_fenetre(grille, cellule));
    }

    /// Événements arrivés depuis le dernier appel.
    pub fn evenements(&self) -> Vec<Event> {
        std::mem::take(&mut *self.evenements.lock().unwrap_or_else(|e| e.into_inner()))
    }

    /// Dossier courant du programme (pour ouvrir un onglet au même endroit).
    pub fn dossier(&self) -> Option<PathBuf> {
        std::fs::read_link(format!("/proc/{}/cwd", self.pid)).ok()
    }

    pub fn titre(&self) -> String {
        match &self.titre {
            Some(t) if !t.trim().is_empty() => t.clone(),
            _ => self.nom.clone(),
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.canal.0.send(Msg::Shutdown);
    }
}

pub fn taille_fenetre(g: Grille, (l, h): (u16, u16)) -> WindowSize {
    WindowSize { num_lines: g.lignes as u16, num_cols: g.colonnes as u16, cell_width: l, cell_height: h }
}
