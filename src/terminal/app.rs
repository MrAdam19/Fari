//! La fenêtre : onglets, affichage de la grille, clavier, souris, sélection,
//! copier-coller, zoom.

use std::path::PathBuf;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use alacritty_terminal::event::Event as EvTerm;
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Column, Line, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::{viewport_to_point, TermMode};
use alacritty_terminal::vte::ansi::{Color as CouleurVt, CursorShape, NamedColor};
use egui::epaint::Mesh;
use egui::{pos2, vec2, Align2, Color32, CornerRadius, FontFamily, FontId, Key, Modifiers, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Vec2};

use super::clavier::{self, Action, Bouton};
use super::dessin;
use super::session::{taille_fenetre, Commande, Grille, Session};
use super::theme::{self, Theme};

pub const MARGE: f32 = 6.0;
pub const HAUTEUR_ONGLETS: f32 = 30.0;
pub const TAILLE_DEFAUT: f32 = 14.0;
const DOUBLE_CLIC: Duration = Duration::from_millis(400);

const FAMILLE: &str = "fari-terminal";
const FAMILLE_GRAS: &str = "fari-terminal-gras";
const FAMILLE_ITALIQUE: &str = "fari-terminal-italique";
const FAMILLE_GRAS_ITALIQUE: &str = "fari-terminal-gras-italique";

pub struct Reglages {
    pub commande: Commande,
    pub theme: Theme,
    pub taille: f32,
    pub titre: Option<String>,
    /// Arguments à repasser à une nouvelle fenêtre (thème, taille…).
    pub arguments_fenetre: Vec<String>,
}

/// Essai automatique (variables `FARI_TERMINAL_ESSAI_*`) : taper un texte,
/// enregistrer une capture PNG de la fenêtre, puis fermer.
struct Essai {
    taper: Option<String>,
    capture: PathBuf,
    delai: Duration,
    debut: Instant,
    tape: bool,
    demandee: bool,
}

impl Essai {
    fn depuis_env() -> Option<Essai> {
        let capture = std::env::var_os("FARI_TERMINAL_ESSAI_CAPTURE")?;
        let delai = std::env::var("FARI_TERMINAL_ESSAI_DELAI").ok().and_then(|d| d.parse().ok()).unwrap_or(2500);
        let taper = std::env::var("FARI_TERMINAL_ESSAI_TAPER").ok().map(|t| {
            t.replace("\\r", "\r").replace("\\n", "\n").replace("\\e", "\x1b").replace("\\t", "\t")
        });
        Some(Essai { taper, capture: capture.into(), delai: Duration::from_millis(delai), debut: Instant::now(), tape: false, demandee: false })
    }
}

/// Journal de diagnostic (variable `FARI_TERMINAL_JOURNAL=fichier`) : une
/// ligne par image où quelque chose change (événements reçus, taille,
/// échelle, focus), et le nombre d'images dessinées chaque seconde.
struct Journal {
    fichier: std::fs::File,
    debut: Instant,
    images: u64,
    images_seconde: u64,
    seconde: u64,
    etat: String,
}

impl Journal {
    fn depuis_env() -> Option<Journal> {
        let chemin = std::env::var_os("FARI_TERMINAL_JOURNAL")?;
        let fichier = std::fs::File::create(chemin).ok()?;
        Some(Journal { fichier, debut: Instant::now(), images: 0, images_seconde: 0, seconde: 0, etat: String::new() })
    }

    fn noter(&mut self, ctx: &egui::Context, app: String) {
        use std::io::Write;
        self.images += 1;
        self.images_seconde += 1;
        let t = self.debut.elapsed().as_secs_f64();
        if t as u64 > self.seconde {
            let _ = writeln!(self.fichier, "{t:8.3} -- {} image(s) dans la seconde {}", self.images_seconde, self.seconde);
            self.seconde = t as u64;
            self.images_seconde = 0;
        }
        let (evenements, etat) = ctx.input(|i| {
            let v = i.raw.viewport();
            let etat = format!(
                "ppp={:.3} natif={:?} contenu={:?} interieur={:?} focus={:?} cache={:?} reduite={:?} {app}",
                i.pixels_per_point, v.native_pixels_per_point, i.content_rect(), v.inner_rect, v.focused, v.occluded, v.minimized,
            );
            let evenements: Vec<String> = i.events.iter()
                .filter(|e| !matches!(e, egui::Event::PointerMoved(_) | egui::Event::MouseMoved(_)))
                .map(|e| format!("{e:?}"))
                .collect();
            (evenements, etat)
        });
        if etat != self.etat {
            let _ = writeln!(self.fichier, "{t:8.3} image {} ETAT {etat}", self.images);
            self.etat = etat;
        }
        if !evenements.is_empty() {
            let _ = writeln!(self.fichier, "{t:8.3} image {} {}", self.images, evenements.join(" | "));
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Clic {
    quand: Instant,
    ligne: usize,
    colonne: usize,
    nombre: u8,
}

pub struct App {
    reglages: Reglages,
    sessions: Vec<Session>,
    active: usize,
    prochain_id: u64,
    taille: f32,
    /// Taille d'une case (points), décalage vertical du texte dans la case.
    cellule: Vec2,
    decalage_texte: f32,
    mesure_pour: (f32, f32),
    gras_reel: bool,
    italique_reel: bool,
    titre_fenetre: String,
    selection_en_cours: bool,
    dernier_clic: Option<Clic>,
    bouton_souris: Option<Bouton>,
    derniere_case_souris: Option<(usize, usize)>,
    collage_demande: bool,
    focus: bool,
    zone: Rect,
    origine: Pos2,
    demarre: bool,
    code: Arc<AtomicI32>,
    essai: Option<Essai>,
    journal: Option<Journal>,
}

impl App {
    pub fn nouvelle(cc: &eframe::CreationContext<'_>, reglages: Reglages, code: Arc<AtomicI32>) -> App {
        let ctx = &cc.egui_ctx;
        let (gras_reel, italique_reel) = installer_polices(ctx);
        ctx.options_mut(|o| {
            o.zoom_with_keyboard = false;
            o.quit_shortcuts.clear();
        });
        let mut visuels = if reglages.theme.sombre { egui::Visuals::dark() } else { egui::Visuals::light() };
        visuels.panel_fill = reglages.theme.fond;
        visuels.window_fill = reglages.theme.barre;
        visuels.selection.bg_fill = reglages.theme.selection;
        ctx.set_visuals(visuels);
        let taille = reglages.taille;
        App {
            reglages,
            sessions: Vec::new(),
            active: 0,
            prochain_id: 1,
            taille,
            cellule: vec2(8.0, 16.0),
            decalage_texte: 0.0,
            mesure_pour: (0.0, 0.0),
            gras_reel,
            italique_reel,
            titre_fenetre: String::new(),
            selection_en_cours: false,
            dernier_clic: None,
            bouton_souris: None,
            derniere_case_souris: None,
            collage_demande: false,
            focus: true,
            zone: Rect::NOTHING,
            origine: Pos2::ZERO,
            demarre: false,
            code,
            essai: Essai::depuis_env(),
            journal: Journal::depuis_env(),
        }
    }

    fn police(&self, gras: bool, italique: bool) -> FontId {
        let famille = match (gras && self.gras_reel, italique && self.italique_reel) {
            (true, true) => FAMILLE_GRAS_ITALIQUE,
            (true, false) => FAMILLE_GRAS,
            (false, true) => FAMILLE_ITALIQUE,
            (false, false) => FAMILLE,
        };
        FontId::new(self.taille, FontFamily::Name(famille.into()))
    }

    /// Mesure la case (avance d'un caractère, hauteur de ligne), alignée sur
    /// les pixels de l'écran.
    fn mesurer(&mut self, ctx: &egui::Context) {
        let ppp = ctx.pixels_per_point();
        if self.mesure_pour == (self.taille, ppp) { return; }
        let police = self.police(false, false);
        let (avance, hauteur) = ctx.fonts_mut(|f| {
            let g = f.layout_no_wrap("M".repeat(100), police.clone(), Color32::WHITE);
            (g.size().x / 100.0, f.row_height(&police))
        });
        let l = (avance * ppp).round().max(1.0) / ppp;
        let h = (hauteur * ppp).round().max(1.0) / ppp;
        self.cellule = vec2(l, h);
        self.decalage_texte = ((h - hauteur) / 2.0 * ppp).round() / ppp;
        self.mesure_pour = (self.taille, ppp);
    }

    fn cellule_px(&self, ctx: &egui::Context) -> (u16, u16) {
        let ppp = ctx.pixels_per_point();
        ((self.cellule.x * ppp).round() as u16, (self.cellule.y * ppp).round() as u16)
    }

    fn grille_pour(&self, zone: Rect) -> Grille {
        let interieur = zone.shrink(MARGE);
        Grille {
            colonnes: ((interieur.width() / self.cellule.x).floor() as usize).max(2),
            lignes: ((interieur.height() / self.cellule.y).floor() as usize).max(1),
        }
    }

    // ─── Onglets ─────────────────────────────────────────────────────────

    fn ouvrir_onglet(&mut self, ctx: &egui::Context, grille: Grille) -> bool {
        let mut commande = self.reglages.commande.clone();
        // Le nouvel onglet s'ouvre dans le dossier de l'onglet actif.
        if let Some(d) = self.sessions.get(self.active).and_then(|s| s.dossier()) {
            commande.dossier = Some(d);
        }
        let id = self.prochain_id;
        self.prochain_id += 1;
        match Session::nouvelle(id, ctx, &commande, grille, self.cellule_px(ctx)) {
            Ok(s) => {
                self.sessions.push(s);
                self.active = self.sessions.len() - 1;
                true
            }
            Err(e) => {
                eprintln!("fari --terminal : impossible de lancer « {} » : {e}", commande.programme);
                false
            }
        }
    }

    fn fermer_onglet(&mut self, i: usize) {
        if i >= self.sessions.len() { return; }
        self.sessions.remove(i);
        if self.active > i || self.active >= self.sessions.len() {
            self.active = self.active.saturating_sub(1);
        }
    }

    fn changer_onglet(&mut self, delta: isize) {
        let n = self.sessions.len() as isize;
        if n > 0 {
            self.active = ((self.active as isize + delta).rem_euclid(n)) as usize;
        }
    }

    fn nouvelle_fenetre(&self) {
        let Ok(exe) = std::env::current_exe() else { return };
        let mut cmd = std::process::Command::new(exe);
        cmd.arg("--terminal").args(&self.reglages.arguments_fenetre);
        if let Some(d) = self.sessions.get(self.active).and_then(|s| s.dossier()) {
            cmd.current_dir(d);
        }
        if let Err(e) = cmd.spawn() {
            eprintln!("fari --terminal : nouvelle fenêtre impossible : {e}");
        }
    }

    fn barre_onglets(&mut self, ui: &mut egui::Ui) {
        let theme = self.reglages.theme.clone();
        let mut activer = None;
        let mut fermer = None;
        let mut nouveau = false;
        egui::Panel::top("fari-onglets")
            .exact_size(HAUTEUR_ONGLETS)
            .show_separator_line(false)
            .frame(egui::Frame::NONE.fill(theme.barre))
            .show(ui, |ui| {
                let haut = ui.max_rect();
                let n = self.sessions.len().max(1);
                let largeur = ((haut.width() - 48.0) / n as f32).clamp(70.0, 230.0);
                let pointeur = ui.ctx().pointer_hover_pos();
                for (i, s) in self.sessions.iter().enumerate() {
                    let rect = Rect::from_min_size(pos2(haut.left() + 6.0 + i as f32 * (largeur + 2.0), haut.top() + 4.0), vec2(largeur, HAUTEUR_ONGLETS - 4.0));
                    let rep = ui.interact(rect, ui.id().with(("onglet", i)), Sense::CLICK);
                    let actif = i == self.active;
                    let survol = rep.hovered();
                    let fond = if actif { theme.onglet_actif } else if survol { melange(theme.barre, theme.onglet_actif, 0.5) } else { theme.barre };
                    let p = ui.painter();
                    p.rect_filled(rect, CornerRadius { nw: 6, ne: 6, sw: 0, se: 0 }, fond);
                    if actif {
                        p.rect_filled(Rect::from_min_size(rect.left_top() + vec2(6.0, 0.0), vec2(rect.width() - 12.0, 2.0)), 1.0, theme.accent);
                    }
                    let croix = Rect::from_center_size(pos2(rect.right() - 13.0, rect.center().y), vec2(16.0, 16.0));
                    let sur_croix = pointeur.is_some_and(|p| croix.contains(p));
                    let place = ((largeur - 40.0) / 7.0).max(3.0) as usize;
                    let titre = tronquer(&s.titre(), place);
                    let couleur = if actif { theme.barre_texte } else { theme.barre_attenue };
                    p.text(pos2(rect.left() + 12.0, rect.center().y), Align2::LEFT_CENTER, &titre, FontId::proportional(13.0), couleur);
                    if actif || survol {
                        if sur_croix { p.rect_filled(croix, 4.0, melange(fond, theme.barre_attenue, 0.35)); }
                        p.text(croix.center(), Align2::CENTER_CENTER, "×", FontId::proportional(15.0), couleur);
                    }
                    if s.cloche.is_some_and(|t| t.elapsed() < Duration::from_secs(2)) && !actif {
                        p.circle_filled(pos2(rect.left() + 6.0, rect.center().y), 2.5, theme.accent);
                    }
                    if rep.clicked() {
                        if sur_croix { fermer = Some(i) } else { activer = Some(i) }
                    }
                    if rep.middle_clicked() { fermer = Some(i); }
                    rep.on_hover_text(s.titre());
                }
                let x = haut.left() + 6.0 + n as f32 * (largeur + 2.0) + 4.0;
                let plus = Rect::from_min_size(pos2(x, haut.top() + 5.0), vec2(24.0, 22.0));
                let rep = ui.interact(plus, ui.id().with("nouvel-onglet"), Sense::CLICK);
                if rep.hovered() { ui.painter().rect_filled(plus, 4.0, theme.onglet_actif); }
                ui.painter().text(plus.center(), Align2::CENTER_CENTER, "+", FontId::proportional(17.0), theme.barre_attenue);
                if rep.clicked() { nouveau = true; }
                rep.on_hover_text("Nouvel onglet (Ctrl+Maj+T)");
            });
        if let Some(i) = activer { self.active = i; }
        if let Some(i) = fermer { self.fermer_onglet(i); }
        if nouveau {
            let g = self.sessions.get(self.active).map_or(Grille { colonnes: 80, lignes: 24 }, |s| s.grille);
            let ctx = ui.ctx().clone();
            self.ouvrir_onglet(&ctx, g);
        }
    }

    // ─── Événements du terminal ──────────────────────────────────────────

    fn evenements_terminal(&mut self, ctx: &egui::Context) {
        let cellule = self.cellule_px(ctx);
        let theme = self.reglages.theme.clone();
        for s in &mut self.sessions {
            for e in s.evenements() {
                match e {
                    EvTerm::Title(t) => s.titre = Some(t),
                    EvTerm::ResetTitle => s.titre = None,
                    // OSC 52 : le programme dépose du texte dans le presse-papiers.
                    EvTerm::ClipboardStore(_, t) => ctx.copy_text(t),
                    // Lire le presse-papiers sans action de l'utilisateur : refusé.
                    EvTerm::ClipboardLoad(..) => {}
                    EvTerm::ColorRequest(i, f) => {
                        let c = s.term.lock().colors()[i].unwrap_or_else(|| theme::vers_rgb(theme::defaut(i, &theme)));
                        s.ecrire(f(c).into_bytes());
                    }
                    EvTerm::PtyWrite(t) => s.ecrire(t.into_bytes()),
                    EvTerm::TextAreaSizeRequest(f) => s.ecrire(f(taille_fenetre(s.grille, cellule)).into_bytes()),
                    EvTerm::Bell => s.cloche = Some(Instant::now()),
                    EvTerm::ChildExit(_) | EvTerm::Exit => s.fini = true,
                    _ => {}
                }
            }
        }
        let mut i = 0;
        while i < self.sessions.len() {
            if self.sessions[i].fini { self.fermer_onglet(i); } else { i += 1; }
        }
    }

    // ─── Entrées ─────────────────────────────────────────────────────────

    fn session(&self) -> Option<&Session> {
        self.sessions.get(self.active)
    }

    fn mode(&self) -> TermMode {
        self.session().map_or(TermMode::default(), |s| *s.term.lock().mode())
    }

    /// Envoie au programme et ramène la vue en bas de l'historique.
    fn envoyer(&self, octets: Vec<u8>) {
        if let Some(s) = self.session() {
            if octets.is_empty() { return; }
            s.term.lock().scroll_display(Scroll::Bottom);
            s.ecrire(octets);
        }
    }

    fn copier(&self, ctx: &egui::Context) {
        if let Some(t) = self.session().and_then(|s| s.term.lock().selection_to_string()) {
            if !t.is_empty() { ctx.copy_text(t); }
        }
    }

    fn demander_collage(&mut self, ctx: &egui::Context) {
        self.collage_demande = true;
        ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaste);
    }

    fn zoomer(&mut self, taille: f32) {
        self.taille = taille.clamp(6.0, 48.0);
    }

    fn defiler(&self, s: Scroll) {
        if let Some(sess) = self.session() { sess.term.lock().scroll_display(s); }
    }

    fn touche(&mut self, ctx: &egui::Context, key: Key, m: Modifiers) {
        let ctrl_maj = m.ctrl && m.shift;
        let alt_ecran = self.mode().contains(TermMode::ALT_SCREEN);
        match key {
            Key::T if ctrl_maj => {
                let g = self.session().map_or(Grille { colonnes: 80, lignes: 24 }, |s| s.grille);
                self.ouvrir_onglet(ctx, g);
            }
            Key::W if ctrl_maj => self.fermer_onglet(self.active),
            Key::N if ctrl_maj => self.nouvelle_fenetre(),
            Key::C if ctrl_maj => self.copier(ctx),
            Key::V if ctrl_maj => self.demander_collage(ctx),
            Key::Tab if m.ctrl => self.changer_onglet(if m.shift { -1 } else { 1 }),
            Key::PageDown if m.ctrl && !m.shift => self.changer_onglet(1),
            Key::PageUp if m.ctrl && !m.shift => self.changer_onglet(-1),
            Key::PageUp if m.shift && !m.ctrl && !alt_ecran => self.defiler(Scroll::PageUp),
            Key::PageDown if m.shift && !m.ctrl && !alt_ecran => self.defiler(Scroll::PageDown),
            Key::Home if m.shift && !m.ctrl && !alt_ecran => self.defiler(Scroll::Top),
            Key::End if m.shift && !m.ctrl && !alt_ecran => self.defiler(Scroll::Bottom),
            Key::Plus | Key::Equals if m.ctrl => self.zoomer(self.taille + 1.0),
            Key::Minus if m.ctrl => self.zoomer(self.taille - 1.0),
            Key::Num0 if m.ctrl => self.zoomer(self.reglages.taille),
            Key::Insert if m.shift && !m.ctrl => self.demander_collage(ctx),
            _ => {
                if let Some(o) = clavier::touche(key, m, self.mode()) { self.envoyer(o); }
            }
        }
    }

    /// Case (ligne, colonne de l'écran) sous un point, et côté de la case.
    fn case_sous(&self, p: Pos2) -> Option<(usize, usize, Side)> {
        let g = self.session()?.grille;
        let x = (p.x - self.origine.x) / self.cellule.x;
        let y = (p.y - self.origine.y) / self.cellule.y;
        let colonne = (x.max(0.0) as usize).min(g.colonnes - 1);
        let ligne = (y.max(0.0) as usize).min(g.lignes - 1);
        let side = if x - x.floor() > 0.5 && x >= 0.0 { Side::Right } else { Side::Left };
        Some((ligne, colonne, side))
    }

    fn point_grille(&self, ligne: usize, colonne: usize) -> Option<Point> {
        let s = self.session()?;
        let decalage = s.term.lock().grid().display_offset();
        Some(viewport_to_point(decalage, Point::new(ligne, Column(colonne))))
    }

    fn rapport_souris(&self, m: Modifiers) -> bool {
        self.mode().intersects(TermMode::MOUSE_MODE) && !m.shift
    }

    fn bouton(&mut self, ctx: &egui::Context, pos: Pos2, bouton: egui::PointerButton, appui: bool, m: Modifiers) {
        let dans = self.zone.contains(pos);
        if appui && !dans { return; }
        let Some((ligne, colonne, side)) = self.case_sous(pos) else { return };
        let b = match bouton {
            egui::PointerButton::Primary => Bouton::Gauche,
            egui::PointerButton::Middle => Bouton::Milieu,
            egui::PointerButton::Secondary => Bouton::Droit,
            _ => return,
        };
        if self.rapport_souris(m) && (appui || self.bouton_souris.is_some()) {
            let action = if appui { Action::Appui } else { Action::Relache };
            if let Some(o) = clavier::souris(b, action, colonne, ligne, m, self.mode()) {
                if let Some(s) = self.session() { s.ecrire(o); }
            }
            self.bouton_souris = if appui { Some(b) } else { None };
            self.derniere_case_souris = Some((ligne, colonne));
            return;
        }
        match (b, appui) {
            (Bouton::Gauche, true) => {
                if m.ctrl {
                    if let Some(lien) = self.lien_sous(ligne, colonne) { ouvrir_lien(&lien); }
                    return;
                }
                let maintenant = Instant::now();
                let nombre = match self.dernier_clic {
                    Some(c) if c.ligne == ligne && c.colonne == colonne && maintenant - c.quand < DOUBLE_CLIC => c.nombre % 3 + 1,
                    _ => 1,
                };
                self.dernier_clic = Some(Clic { quand: maintenant, ligne, colonne, nombre });
                let genre = match nombre { 1 => SelectionType::Simple, 2 => SelectionType::Semantic, _ => SelectionType::Lines };
                let Some(point) = self.point_grille(ligne, colonne) else { return };
                if let Some(s) = self.session() {
                    let mut term = s.term.lock();
                    match (&mut term.selection, m.shift && nombre == 1) {
                        (Some(sel), true) => sel.update(point, side),
                        _ => term.selection = Some(Selection::new(genre, point, side)),
                    }
                }
                self.selection_en_cours = true;
            }
            (Bouton::Gauche, false) => {
                self.selection_en_cours = false;
                if let Some(s) = self.session() {
                    let mut term = s.term.lock();
                    if term.selection.as_ref().is_some_and(|sel| sel.is_empty()) { term.selection = None; }
                }
            }
            (Bouton::Milieu, true) => self.demander_collage(ctx),
            _ => {}
        }
    }

    fn mouvement(&mut self, pos: Pos2, m: Modifiers) {
        let Some((ligne, colonne, side)) = self.case_sous(pos) else { return };
        if self.rapport_souris(m) {
            let mode = self.mode();
            let suivre = mode.contains(TermMode::MOUSE_MOTION) || (mode.contains(TermMode::MOUSE_DRAG) && self.bouton_souris.is_some());
            if suivre && self.zone.contains(pos) && self.derniere_case_souris != Some((ligne, colonne)) {
                self.derniere_case_souris = Some((ligne, colonne));
                let b = self.bouton_souris.unwrap_or(Bouton::Aucun);
                if let Some(o) = clavier::souris(b, Action::Mouvement, colonne, ligne, m, mode) {
                    if let Some(s) = self.session() { s.ecrire(o); }
                }
            }
            return;
        }
        if !self.selection_en_cours { return; }
        // Glisser au-delà du bord fait défiler l'historique.
        if pos.y < self.zone.top() { self.defiler(Scroll::Delta(1)); }
        if pos.y > self.zone.bottom() { self.defiler(Scroll::Delta(-1)); }
        let Some(point) = self.point_grille(ligne, colonne) else { return };
        if let Some(s) = self.session() {
            if let Some(sel) = s.term.lock().selection.as_mut() { sel.update(point, side); }
        }
    }

    fn molette(&mut self, unite: egui::MouseWheelUnit, delta: Vec2, m: Modifiers) {
        let lignes_ecran = self.session().map_or(24, |s| s.grille.lignes) as f32;
        let lignes = match unite {
            egui::MouseWheelUnit::Line => delta.y,
            egui::MouseWheelUnit::Point => delta.y / self.cellule.y,
            egui::MouseWheelUnit::Page => delta.y * lignes_ecran,
        };
        let Some(s) = self.sessions.get_mut(self.active) else { return };
        s.defilement += lignes;
        let n = s.defilement.trunc() as i32;
        if n == 0 { return; }
        s.defilement -= n as f32;
        let mode = *s.term.lock().mode();
        if mode.intersects(TermMode::MOUSE_MODE) && !m.shift {
            let b = if n > 0 { Bouton::MoletteHaut } else { Bouton::MoletteBas };
            let (ligne, colonne) = self.derniere_case_souris.unwrap_or((0, 0));
            if let Some(o) = clavier::souris(b, Action::Appui, colonne, ligne, Modifiers::NONE, mode) {
                let s = &self.sessions[self.active];
                for _ in 0..n.unsigned_abs().min(10) { s.ecrire(o.clone()); }
            }
        } else if mode.contains(TermMode::ALT_SCREEN | TermMode::ALTERNATE_SCROLL) && !m.shift {
            // Écran alternatif (less, vim…) : la molette envoie des flèches.
            let touche = if n > 0 { Key::ArrowUp } else { Key::ArrowDown };
            if let Some(o) = clavier::touche(touche, Modifiers::NONE, mode) {
                let tout: Vec<u8> = o.repeat(n.unsigned_abs().min(10) as usize);
                s.ecrire(tout);
            }
        } else {
            s.term.lock().scroll_display(Scroll::Delta(n * 3));
        }
    }

    /// Lien sous la case : lien OSC 8 ou adresse écrite en clair.
    fn lien_sous(&self, ligne: usize, colonne: usize) -> Option<String> {
        let s = self.session()?;
        let term = s.term.lock();
        let point = viewport_to_point(term.grid().display_offset(), Point::new(ligne, Column(colonne)));
        if let Some(h) = term.grid()[point].hyperlink() {
            return Some(h.uri().to_string());
        }
        let rang = &term.grid()[point.line];
        let texte: Vec<char> = (0..term.columns()).map(|c| rang[Column(c)].c).collect();
        adresse_autour(&texte, colonne)
    }

    fn entrees(&mut self, ctx: &egui::Context) {
        let (evenements, modificateurs, deposes) = ctx.input(|i| (i.events.clone(), i.modifiers, i.raw.dropped_files.clone()));
        for ev in evenements {
            match ev {
                egui::Event::Key { key, pressed: true, modifiers, .. } => self.touche(ctx, key, modifiers),
                egui::Event::Text(t) => self.envoyer(clavier::texte(&t, modificateurs)),
                egui::Event::Ime(egui::ImeEvent::Commit(t)) => self.envoyer(t.into_bytes()),
                egui::Event::Copy => {
                    if modificateurs.shift { self.copier(ctx) } else { self.envoyer(vec![0x03]) }
                }
                egui::Event::Cut => {
                    if !modificateurs.shift { self.envoyer(vec![0x18]) }
                }
                egui::Event::Paste(t) => {
                    if modificateurs.shift || self.collage_demande {
                        let mode = self.mode();
                        self.envoyer(clavier::collage(&t, mode));
                    } else {
                        // Ctrl+V seul : le caractère de contrôle (comme xterm).
                        self.envoyer(vec![0x16]);
                    }
                    self.collage_demande = false;
                }
                egui::Event::PointerButton { pos, button, pressed, modifiers } => self.bouton(ctx, pos, button, pressed, modifiers),
                egui::Event::PointerMoved(pos) => self.mouvement(pos, modificateurs),
                egui::Event::MouseWheel { unit, delta, modifiers, .. } => {
                    if ctx.pointer_hover_pos().is_some_and(|p| self.zone.contains(p)) {
                        self.molette(unit, delta, modifiers);
                    }
                }
                egui::Event::WindowFocused(f) => {
                    self.focus = f;
                    if let Some(s) = self.session() {
                        s.term.lock().is_focused = f;
                        if s.term.lock().mode().contains(TermMode::FOCUS_IN_OUT) {
                            s.ecrire(if f { b"\x1b[I".to_vec() } else { b"\x1b[O".to_vec() });
                        }
                    }
                }
                _ => {}
            }
        }
        // Fichiers déposés : leurs chemins, protégés pour le shell.
        let chemins: Vec<String> = deposes.iter().filter_map(|f| f.path.as_ref()).map(|p| proteger(&p.to_string_lossy())).collect();
        if !chemins.is_empty() {
            self.envoyer(format!("{} ", chemins.join(" ")).into_bytes());
        }
    }

    fn menu(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let selection = self.session().is_some_and(|s| s.term.lock().selection.is_some());
        if ui.add_enabled(selection, egui::Button::new("Copier").shortcut_text("Ctrl+Maj+C")).clicked() {
            self.copier(&ctx);
            ui.close();
        }
        if ui.add(egui::Button::new("Coller").shortcut_text("Ctrl+Maj+V")).clicked() {
            self.demander_collage(&ctx);
            ui.close();
        }
        if ui.button("Tout sélectionner").clicked() {
            if let Some(s) = self.session() {
                let mut term = s.term.lock();
                let haut = Point::new(Line(-(term.grid().history_size() as i32)), Column(0));
                let bas = Point::new(Line(term.screen_lines() as i32 - 1), Column(term.columns() - 1));
                let mut sel = Selection::new(SelectionType::Lines, haut, Side::Left);
                sel.update(bas, Side::Right);
                term.selection = Some(sel);
            }
            ui.close();
        }
        if ui.button("Effacer l'historique").clicked() {
            if let Some(s) = self.session() {
                let mut term = s.term.lock();
                term.grid_mut().clear_history();
                term.selection = None;
            }
            ui.close();
        }
        ui.separator();
        if ui.add(egui::Button::new("Nouvel onglet").shortcut_text("Ctrl+Maj+T")).clicked() {
            let g = self.session().map_or(Grille { colonnes: 80, lignes: 24 }, |s| s.grille);
            self.ouvrir_onglet(&ctx, g);
            ui.close();
        }
        if ui.add(egui::Button::new("Nouvelle fenêtre").shortcut_text("Ctrl+Maj+N")).clicked() {
            self.nouvelle_fenetre();
            ui.close();
        }
        ui.separator();
        if ui.add(egui::Button::new("Agrandir le texte").shortcut_text("Ctrl++")).clicked() { self.zoomer(self.taille + 1.0); }
        if ui.add(egui::Button::new("Réduire le texte").shortcut_text("Ctrl+-")).clicked() { self.zoomer(self.taille - 1.0); }
        if ui.add(egui::Button::new("Taille normale").shortcut_text("Ctrl+0")).clicked() {
            self.zoomer(self.reglages.taille);
            ui.close();
        }
        ui.separator();
        if ui.add(egui::Button::new("Fermer l'onglet").shortcut_text("Ctrl+Maj+W")).clicked() {
            self.fermer_onglet(self.active);
            ui.close();
        }
    }

    // ─── Affichage ───────────────────────────────────────────────────────

    fn peindre(&self, ctx: &egui::Context, peintre: &egui::Painter) {
        let Some(s) = self.session() else { return };
        let theme = &self.reglages.theme;
        let ppp = ctx.pixels_per_point();
        let (cw, ch) = (self.cellule.x, self.cellule.y);
        let px = |v: f32| (v * ppp).round() / ppp;
        let fin = ((ch * ppp / 16.0).round().max(1.0)) / ppp;

        let term = s.term.lock();
        let contenu = term.renderable_content();
        let decalage = contenu.display_offset;
        let couleurs = contenu.colors;
        let selection = contenu.selection;
        let fond_defaut = theme::resoudre(CouleurVt::Named(NamedColor::Background), couleurs, theme);
        let couleur_curseur = couleurs[NamedColor::Cursor].map_or(theme.curseur, |c| Color32::from_rgb(c.r, c.g, c.b));
        peintre.rect_filled(self.zone, 0.0, fond_defaut);

        // Curseur (en coordonnées de l'écran).
        let curseur = contenu.cursor;
        let mut forme = curseur.shape;
        if !self.focus && forme != CursorShape::Hidden { forme = CursorShape::HollowBlock; }
        let ligne_curseur = curseur.point.line.0 + decalage as i32;
        let case_curseur = (ligne_curseur >= 0 && (ligne_curseur as usize) < s.grille.lignes && forme != CursorShape::Hidden)
            .then_some((ligne_curseur as usize, curseur.point.column.0));
        let mut largeur_curseur = 1.0;

        let mut fonds = Mesh::default();
        let mut decor = Mesh::default();
        // (position, texte, police, couleur, gras simulé)
        let mut textes: Vec<(Pos2, String, FontId, Color32, bool)> = Vec::new();

        for ind in contenu.display_iter {
            let cell = ind.cell;
            let flags = cell.flags;
            if flags.contains(Flags::WIDE_CHAR_SPACER) { continue; }
            let ligne = (ind.point.line.0 + decalage as i32) as usize;
            let colonne = ind.point.column.0;
            let largeur = if flags.contains(Flags::WIDE_CHAR) { 2.0 } else { 1.0 };
            let rect = Rect::from_min_size(
                pos2(self.origine.x + colonne as f32 * cw, self.origine.y + ligne as f32 * ch),
                vec2(cw * largeur, ch),
            );

            let mut fg_vt = cell.fg;
            if flags.contains(Flags::DIM) {
                if let CouleurVt::Named(n) = fg_vt { fg_vt = CouleurVt::Named(n.to_dim()); }
            }
            let mut fg = theme::resoudre(fg_vt, couleurs, theme);
            if flags.contains(Flags::DIM) && !matches!(cell.fg, CouleurVt::Named(_)) { fg = theme::attenuer(fg); }
            let mut bg = theme::resoudre(cell.bg, couleurs, theme);
            if flags.contains(Flags::INVERSE) { std::mem::swap(&mut fg, &mut bg); }
            if selection.as_ref().is_some_and(|r| r.contains(ind.point)) {
                bg = theme.selection;
                if fg == bg { fg = theme.texte; }
            }
            if flags.contains(Flags::HIDDEN) { fg = bg; }
            if case_curseur == Some((ligne, colonne)) {
                largeur_curseur = largeur;
                if forme == CursorShape::Block {
                    bg = couleur_curseur;
                    fg = fond_defaut;
                }
            }
            if bg != fond_defaut {
                fonds.add_colored_rect(Rect::from_min_max(pos2(px(rect.left()), px(rect.top())), pos2(px(rect.right()), px(rect.bottom()))), bg);
            }

            let c = cell.c;
            let accents = cell.zerowidth();
            if (c != ' ' && c != '\t') || accents.is_some() {
                let mut case = dessin::Case { rect, couleur: fg, fond: bg, ppp, maillage: &mut decor, peintre };
                if accents.is_some() || !dessin::dessiner(c, &mut case) {
                    let mut t = String::new();
                    t.push(c);
                    if let Some(z) = accents { t.extend(z.iter()); }
                    let gras = flags.contains(Flags::BOLD);
                    let italique = flags.contains(Flags::ITALIC);
                    textes.push((rect.left_top(), t, self.police(gras, italique), fg, gras && !self.gras_reel));
                }
            }

            // Soulignements et texte barré.
            if flags.intersects(Flags::ALL_UNDERLINES) {
                let couleur = cell.underline_color().map_or(fg, |u| theme::resoudre(u, couleurs, theme));
                let y = px(rect.top() + ch * 0.88);
                let rect_ligne = |y: f32| Rect::from_min_max(pos2(px(rect.left()), y), pos2(px(rect.right()), y + fin));
                if flags.contains(Flags::DOUBLE_UNDERLINE) {
                    decor.add_colored_rect(rect_ligne(y - 2.0 * fin), couleur);
                    decor.add_colored_rect(rect_ligne(y), couleur);
                } else if flags.contains(Flags::UNDERCURL) {
                    let n = (rect.width() / 3.0).ceil().max(2.0) as usize;
                    let points: Vec<Pos2> = (0..=n)
                        .map(|i| pos2(rect.left() + rect.width() * i as f32 / n as f32, y + if i % 2 == 0 { -fin } else { fin }))
                        .collect();
                    peintre.add(Shape::line(points, Stroke::new(fin, couleur)));
                } else if flags.contains(Flags::DOTTED_UNDERLINE) || flags.contains(Flags::DASHED_UNDERLINE) {
                    let pas = if flags.contains(Flags::DOTTED_UNDERLINE) { fin * 2.0 } else { cw / 2.0 };
                    let mut x = rect.left();
                    while x < rect.right() {
                        decor.add_colored_rect(Rect::from_min_max(pos2(px(x), y), pos2(px((x + pas / 2.0).min(rect.right())), y + fin)), couleur);
                        x += pas;
                    }
                } else {
                    decor.add_colored_rect(rect_ligne(y), couleur);
                }
            }
            if flags.contains(Flags::STRIKEOUT) {
                let y = px(rect.top() + ch * 0.52);
                decor.add_colored_rect(Rect::from_min_max(pos2(px(rect.left()), y), pos2(px(rect.right()), y + fin)), fg);
            }
        }

        let historique = term.grid().history_size();
        drop(term);

        peintre.add(Shape::mesh(fonds));
        peintre.add(Shape::mesh(decor));
        let galeres: Vec<_> = ctx.fonts_mut(|f| {
            textes.into_iter().map(|(pos, t, police, couleur, gras)| (pos, f.layout_no_wrap(t, police, couleur), couleur, gras)).collect()
        });
        for (pos, g, couleur, gras) in galeres {
            // Centré dans sa case (une ou deux colonnes) : les glyphes de
            // secours plus larges ou plus étroits restent alignés.
            let largeur_case = if g.size().x > cw * 1.5 { cw * 2.0 } else { cw };
            let x = px(pos.x + (largeur_case - g.size().x) / 2.0);
            let p = pos2(x, px(pos.y + self.decalage_texte));
            if gras { peintre.galley(p + vec2(1.0 / ppp, 0.0), g.clone(), couleur); }
            peintre.galley(p, g, couleur);
        }

        // Curseur autre qu'un bloc plein.
        if let Some((l, c)) = case_curseur {
            let rect = Rect::from_min_size(
                pos2(px(self.origine.x + c as f32 * cw), px(self.origine.y + l as f32 * ch)),
                vec2(cw * largeur_curseur, ch),
            );
            match forme {
                CursorShape::HollowBlock => { peintre.rect_stroke(rect.shrink(fin / 2.0), 0.0, Stroke::new(fin, couleur_curseur), StrokeKind::Inside); }
                CursorShape::Beam => { peintre.rect_filled(Rect::from_min_size(rect.min, vec2(px((cw * 0.12).max(fin * 1.5)), ch)), 0.0, couleur_curseur); }
                CursorShape::Underline => { peintre.rect_filled(Rect::from_min_max(pos2(rect.left(), rect.bottom() - 2.0 * fin), rect.max), 0.0, couleur_curseur); }
                _ => {}
            }
        }

        // Barre de défilement quand on remonte dans l'historique.
        if decalage > 0 && historique > 0 {
            let total = (historique + s.grille.lignes) as f32;
            let hauteur = (self.zone.height() * s.grille.lignes as f32 / total).max(24.0);
            let haut = self.zone.top() + (self.zone.height() - hauteur) * (historique - decalage) as f32 / historique as f32;
            let r = Rect::from_min_size(pos2(self.zone.right() - 6.0, haut), vec2(4.0, hauteur));
            peintre.rect_filled(r, 2.0, theme.barre_attenue.gamma_multiply(0.8));
        }

        // Cloche visuelle.
        if let Some(t) = s.cloche {
            let ecoule = t.elapsed();
            if ecoule < Duration::from_millis(150) {
                peintre.rect_filled(self.zone, 0.0, theme.texte.gamma_multiply(0.07));
                ctx.request_repaint_after(Duration::from_millis(150) - ecoule);
            }
        }
    }

    fn essai(&mut self, ctx: &egui::Context) {
        let Some(e) = self.essai.as_mut() else { return };
        if !e.tape && e.debut.elapsed() > Duration::from_millis(1200) {
            e.tape = true;
            if let Some(t) = e.taper.clone() {
                if let Some(s) = self.sessions.get(self.active) { s.ecrire(t.into_bytes()); }
            }
        }
        if !e.demandee && e.debut.elapsed() > e.delai {
            e.demandee = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
        }
        let capture = ctx.input(|i| i.events.iter().find_map(|ev| match ev {
            egui::Event::Screenshot { image, .. } => Some(image.clone()),
            _ => None,
        }));
        if let Some(image) = capture {
            let octets: Vec<u8> = image.pixels.iter().flat_map(|c| c.to_array()).collect();
            let [l, h] = image.size;
            if let Err(err) = image::save_buffer(&e.capture, &octets, l as u32, h as u32, image::ColorType::Rgba8) {
                eprintln!("fari --terminal : capture impossible : {err}");
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        ctx.request_repaint_after(Duration::from_millis(100));
    }
}

impl eframe::App for App {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        self.reglages.theme.fond.to_normalized_gamma_f32()
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if self.journal.is_some() {
            let app = format!(
                "onglets={} actif={} grille={:?}",
                self.sessions.len(), self.active, self.session().map(|s| (s.grille.colonnes, s.grille.lignes)),
            );
            if let Some(j) = self.journal.as_mut() { j.noter(&ctx, app); }
        }
        self.mesurer(&ctx);

        if !self.demarre {
            self.demarre = true;
            let mut zone = ui.max_rect();
            zone.min.y += HAUTEUR_ONGLETS;
            let g = self.grille_pour(zone);
            if !self.ouvrir_onglet(&ctx, g) {
                self.code.store(1, Ordering::SeqCst);
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
        }

        self.evenements_terminal(&ctx);
        if self.sessions.is_empty() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }

        self.barre_onglets(ui);
        if self.sessions.is_empty() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }

        let fond = self.reglages.theme.fond;
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(fond)).show(ui, |ui| {
            let zone = ui.max_rect();
            self.zone = zone;
            let id = ui.id().with("fari-terminal-grille");
            let rep = ui.interact(zone, id, Sense::click_and_drag());
            ctx.memory_mut(|m| {
                m.request_focus(id);
                m.set_focus_lock_filter(id, egui::EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: true });
            });
            let interieur = zone.shrink(MARGE);
            let ppp = ctx.pixels_per_point();
            self.origine = pos2((interieur.min.x * ppp).round() / ppp, (interieur.min.y * ppp).round() / ppp);
            let grille = self.grille_pour(zone);
            let cellule = self.cellule_px(&ctx);
            if let Some(s) = self.sessions.get_mut(self.active) { s.redimensionner(grille, cellule); }

            self.entrees(&ctx);

            let survol_lien = ctx.input(|i| i.modifiers.ctrl)
                && rep.hover_pos().and_then(|p| self.case_sous(p)).is_some_and(|(l, c, _)| self.lien_sous(l, c).is_some());
            if survol_lien {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            } else if rep.hovered() && !self.rapport_souris(ctx.input(|i| i.modifiers)) {
                ctx.set_cursor_icon(egui::CursorIcon::Text);
            }

            self.peindre(&ctx, ui.painter());

            if !self.rapport_souris(ctx.input(|i| i.modifiers)) {
                rep.context_menu(|ui| self.menu(ui));
            }
        });

        // Titre de la fenêtre : celui de l'onglet actif.
        let titre = match (&self.reglages.titre, self.session()) {
            (Some(t), _) => t.clone(),
            (None, Some(s)) => s.titre(),
            (None, None) => "Fari".to_string(),
        };
        if titre != self.titre_fenetre {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(titre.clone()));
            self.titre_fenetre = titre;
        }

        self.essai(&ctx);
    }
}

// ─── Utilitaires ─────────────────────────────────────────────────────────────

/// Charge DejaVu Sans Mono (régulière, grasse, oblique) si elle est
/// installée, sinon la police à chasse fixe d'egui ; une police CJK du
/// système sert de secours. Renvoie (gras disponible, italique disponible).
fn installer_polices(ctx: &egui::Context) -> (bool, bool) {
    use egui::{FontData, FontDefinitions};
    let mut defs = FontDefinitions::default();
    let mut charger = |nom: &str, chemins: &[&str]| -> bool {
        for c in chemins {
            if let Ok(octets) = std::fs::read(c) {
                defs.font_data.insert(nom.to_string(), Arc::new(FontData::from_owned(octets)));
                return true;
            }
        }
        false
    };
    let dossiers = ["/usr/share/fonts/truetype/dejavu", "/usr/share/fonts/TTF", "/usr/share/fonts/dejavu", "/usr/share/fonts/dejavu-sans-mono-fonts"];
    let chemins = |fichier: &str| -> Vec<String> { dossiers.iter().map(|d| format!("{d}/{fichier}")).collect() };
    fn en_refs(v: &[String]) -> Vec<&str> { v.iter().map(String::as_str).collect() }
    let (r, g, i, gi) = (chemins("DejaVuSansMono.ttf"), chemins("DejaVuSansMono-Bold.ttf"), chemins("DejaVuSansMono-Oblique.ttf"), chemins("DejaVuSansMono-BoldOblique.ttf"));
    let regulier = charger("mono", &en_refs(&r));
    let gras = regulier && charger("mono-gras", &en_refs(&g));
    let italique = regulier && charger("mono-italique", &en_refs(&i));
    let gras_italique = gras && italique && charger("mono-gras-italique", &en_refs(&gi));
    let cjk = charger("cjk", &[
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/google-noto-cjk/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf",
        "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
        "/usr/share/fonts/wenquanyi/wqy-microhei/wqy-microhei.ttc",
    ]);
    let secours: Vec<String> = defs.families.get(&FontFamily::Monospace).cloned().unwrap_or_default();
    let famille = |principale: Option<&str>| -> Vec<String> {
        let mut v: Vec<String> = Vec::new();
        if let Some(p) = principale { v.push(p.to_string()); }
        if regulier && principale != Some("mono") { v.push("mono".to_string()); }
        v.extend(secours.iter().cloned());
        if cjk { v.push("cjk".to_string()); }
        v
    };
    let base = regulier.then_some("mono");
    defs.families.insert(FontFamily::Name(FAMILLE.into()), famille(base));
    defs.families.insert(FontFamily::Name(FAMILLE_GRAS.into()), famille(if gras { Some("mono-gras") } else { base }));
    defs.families.insert(FontFamily::Name(FAMILLE_ITALIQUE.into()), famille(if italique { Some("mono-italique") } else { base }));
    defs.families.insert(FontFamily::Name(FAMILLE_GRAS_ITALIQUE.into()), famille(if gras_italique { Some("mono-gras-italique") } else if gras { Some("mono-gras") } else { base }));
    ctx.set_fonts(defs);
    (gras, italique)
}

fn melange(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

fn tronquer(t: &str, n: usize) -> String {
    if t.chars().count() <= n { return t.to_string(); }
    let mut s: String = t.chars().take(n.saturating_sub(1)).collect();
    s.push('…');
    s
}

/// Adresse (http, https, file, ftp, mailto) qui contient la colonne `col`.
pub fn adresse_autour(ligne: &[char], col: usize) -> Option<String> {
    let separateur = |c: char| c.is_whitespace() || "\"'<>`|{}".contains(c) || c == '\0';
    if col >= ligne.len() || separateur(ligne[col]) { return None; }
    let mut debut = col;
    while debut > 0 && !separateur(ligne[debut - 1]) { debut -= 1; }
    let mut fin = col + 1;
    while fin < ligne.len() && !separateur(ligne[fin]) { fin += 1; }
    let mot: String = ligne[debut..fin].iter().collect();
    let depart = ["https://", "http://", "file://", "ftp://", "mailto:"].iter().filter_map(|p| mot.find(p)).min()?;
    // Le début ne doit pas être après la colonne cliquée.
    if debut + mot[..depart].chars().count() > col { return None; }
    let mut adresse = mot[depart..].to_string();
    // Ponctuation de fin de phrase, parenthèse fermante sans ouvrante.
    while let Some(c) = adresse.chars().last() {
        let ouvrantes = adresse.matches('(').count();
        let fermantes = adresse.matches(')').count();
        if ".,;:!?".contains(c) || (c == ')' && fermantes > ouvrantes) || (c == ']' && !adresse.contains('[')) {
            adresse.pop();
        } else {
            break;
        }
    }
    (adresse.len() > 8).then_some(adresse)
}

fn ouvrir_lien(lien: &str) {
    let _ = std::process::Command::new("xdg-open")
        .arg(lien)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
}

/// Chemin protégé pour le shell (entre apostrophes s'il le faut).
fn proteger(p: &str) -> String {
    if !p.is_empty() && p.chars().all(|c| c.is_alphanumeric() || "/._-+,:@%".contains(c)) {
        p.to_string()
    } else {
        format!("'{}'", p.replace('\'', "'\\''"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chars(s: &str) -> Vec<char> { s.chars().collect() }

    #[test]
    fn adresses() {
        let l = chars("voir https://fari.dev/doc?a=1. ou (https://x.org/a_(b)) fin");
        assert_eq!(adresse_autour(&l, 10).as_deref(), Some("https://fari.dev/doc?a=1"));
        assert_eq!(adresse_autour(&l, 40).as_deref(), Some("https://x.org/a_(b)"));
        assert_eq!(adresse_autour(&l, 0), None);
        assert_eq!(adresse_autour(&l, 4), None);
        let l = chars("lien:https://a.fr/x");
        assert_eq!(adresse_autour(&l, 0), None);
        assert_eq!(adresse_autour(&l, 8).as_deref(), Some("https://a.fr/x"));
    }

    #[test]
    fn chemins_proteges() {
        assert_eq!(proteger("/home/a/f.txt"), "/home/a/f.txt");
        assert_eq!(proteger("/tmp/mon dossier/l'été.png"), "'/tmp/mon dossier/l'\\''été.png'");
    }

    #[test]
    fn titres_tronques() {
        assert_eq!(tronquer("Fari", 10), "Fari");
        assert_eq!(tronquer("abcdefghij", 5), "abcd…");
    }
}
