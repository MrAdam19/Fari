//! Jeux vidéo en Fari : fenêtre, dessin 2D, images, texte, clavier, souris,
//! caméra, collisions, son, manettes, 3D, et les styles d'écriture (boucle,
//! rappels, objets et scènes, déclaratif, entités-composants-systèmes).
//!
//! Le style de base est la boucle :
//!
//! ```text
//! jeu_ouvrir("Mon jeu", 800, 600)
//! quet x <- 400
//! in quant jeu_image():
//!     si touche_enfoncee("droite"): x +<- 300 * jeu_dt()
//!     effacer("noir")
//!     cercle(x, 300, 20, "rouge")
//! ci fine
//! ```
//!
//! `jeu_image()` affiche ce qui a été dessiné depuis l'appel précédent,
//! attend l'image suivante (60 par seconde par défaut), relève le clavier et
//! la souris, et renvoie faux quand la fenêtre est fermée.
//!
//! Coordonnées : pixels logiques (la taille donnée à `jeu_ouvrir`), origine en
//! haut à gauche, y vers le bas ; angles en degrés, sens horaire. La fenêtre
//! peut être agrandie : la zone de jeu suit selon le mode d'échelle.

use crate::value::Verrou as _;
pub mod couleur;
pub mod dessin;
pub mod ecs;
pub mod entrees;
mod fenetre;
mod fenetre_logicielle;
pub mod geometrie;
pub mod images;
pub mod manettes;
pub mod monde;
mod raster;
mod sans_fenetre;
pub mod son;
#[cfg(target_os = "linux")]
pub(crate) mod son_alsa;
// Ailleurs : ALSA n'existe pas (compilé aussi pour les tests).
#[cfg(any(test, not(target_os = "linux")))]
#[cfg_attr(target_os = "linux", allow(dead_code))]
pub(crate) mod son_alsa_absent;
#[cfg(not(target_os = "linux"))]
pub(crate) use son_alsa_absent as son_alsa;
pub(crate) mod son_pulse;
pub mod trois_d;
pub mod ui;

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use egui::{Color32, Pos2, Rect, Vec2, ViewportCommand};
use indexmap::IndexMap;

use crate::error::{FariError, FariResult};
use crate::interpreter::Interpreter;
use crate::value::{FariDict, FariList, Value};
use dessin::{Cmd, ModeEchelle, Style, Trans};
use entrees::Entrees;

// ─── Valeurs ─────────────────────────────────────────────────────────────

pub fn liste(v: Vec<Value>) -> Value {
    Value::List(FariList::nouvelle(v))
}

pub fn dict(paires: Vec<(&str, Value)>) -> Value {
    Value::Dict(FariDict::nouveau(paires.into_iter().map(|(k, v)| (k.to_string(), v)).collect()))
}

pub fn reel(v: &Value) -> f32 {
    v.to_number().unwrap_or(0.0) as f32
}

pub fn nombre(args: &[Value], i: usize, fonction: &str, line: usize) -> FariResult<f64> {
    match args.get(i) {
        Some(v) => v.to_number().filter(|x| x.is_finite()).ok_or_else(|| {
            FariError::at(format!("{fonction} : argument n°{} — nombre attendu, reçu {} ({}).", i + 1, v.type_name(), v.to_display()), line)
        }),
        None => Err(FariError::at(format!("{fonction} : argument n°{} (nombre) manquant.", i + 1), line)),
    }
}

pub fn nombre_ou(args: &[Value], i: usize, defaut: f64) -> f64 {
    args.get(i).and_then(Value::to_number).filter(|x| x.is_finite()).unwrap_or(defaut)
}

/// Opacité : un réel entre 0 et 1 est une fraction (`0.5`), sinon 0–255 (`128`).
pub fn alpha_ou(args: &[Value], i: usize, defaut: u8) -> u8 {
    match args.get(i) {
        Some(Value::Float(f)) if (0.0..=1.0).contains(f) => (f * 255.0).round() as u8,
        _ => nombre_ou(args, i, defaut as f64).clamp(0.0, 255.0).round() as u8,
    }
}

fn texte_arg(args: &[Value], i: usize, fonction: &str, line: usize) -> FariResult<String> {
    match args.get(i) {
        Some(Value::Str(s)) => Ok(s.clone()),
        Some(v) => Ok(v.to_display()),
        None => Err(FariError::at(format!("{fonction} : argument n°{} (texte) manquant.", i + 1), line)),
    }
}

/// Point `[x, y]` ou dict/objet avec `x`, `y`.
pub fn pt(v: &Value, fonction: &str, line: usize) -> FariResult<Pos2> {
    let erreur = || FariError::at(format!("{fonction} : point [x, y] attendu, reçu {}.", v.to_display()), line);
    match v {
        Value::List(l) => {
            // Copie avant tout : `erreur` relit la liste (le verrou doit être rendu).
            let l = l.0.verrou().clone();
            match l.as_slice() {
                [x, y] | [x, y, _] => Ok(Pos2::new(x.to_number().ok_or_else(erreur)? as f32, y.to_number().ok_or_else(erreur)? as f32)),
                _ => Err(erreur()),
            }
        }
        Value::Dict(_) | Value::Instance(_) => {
            let x = geometrie::champ_nombre(v, &["x"]).ok_or_else(erreur)?;
            let y = geometrie::champ_nombre(v, &["y"]).ok_or_else(erreur)?;
            Ok(Pos2::new(x as f32, y as f32))
        }
        _ => Err(erreur()),
    }
}

fn point_val(p: Pos2) -> Value {
    liste(vec![Value::Float(p.x as f64), Value::Float(p.y as f64)])
}

/// Dict d'options en position `i` (absent ou nul : vide).
fn options(args: &[Value], i: usize, fonction: &str, line: usize) -> FariResult<IndexMap<String, Value>> {
    match args.get(i) {
        None | Some(Value::Null) => Ok(IndexMap::new()),
        Some(Value::Dict(d)) => Ok(d.0.verrou().iter().map(|(k, v)| (couleur::normaliser_nom(k), v.clone())).collect()),
        Some(v) => Err(FariError::at(format!("{fonction} : dict d'options attendu, reçu {}.", v.type_name()), line)),
    }
}

fn opt<'a>(o: &'a IndexMap<String, Value>, noms: &[&str]) -> Option<&'a Value> {
    noms.iter().find_map(|n| o.get(*n))
}

fn opt_nombre(o: &IndexMap<String, Value>, noms: &[&str], defaut: f64) -> f64 {
    opt(o, noms).and_then(Value::to_number).unwrap_or(defaut)
}

fn opt_bool(o: &IndexMap<String, Value>, noms: &[&str], defaut: bool) -> bool {
    opt(o, noms).map(Value::is_truthy).unwrap_or(defaut)
}

/// Appelle une fonction du script en ne lui donnant que les arguments qu'elle
/// attend (`savir(e): …` comme `savir(e, dt): …` conviennent pour un rappel).
pub fn appeler_adapte(interp: &mut Interpreter, f: &Value, mut args: Vec<Value>, line: usize) -> FariResult<Value> {
    if let Value::Func(func) = f {
        args.truncate(func.params.len());
    }
    interp.call_value(f.clone(), args, line)
}

// ─── État du jeu ─────────────────────────────────────────────────────────

enum Sortie {
    Fenetre(fenetre::FenetreJeu),
    SansFenetre(Box<sans_fenetre::SansFenetre>),
}

#[derive(Clone, Copy, Debug)]
struct Camera {
    x: f32,
    y: f32,
    zoom: f32,
    rotation: f32,
}

struct Horloge {
    debut: Instant,
    derniere: Instant,
    prochaine: Instant,
    dt: f64,
    images: u64,
    fenetre_ips: (Instant, u64),
    ips_mesure: f64,
    cible: f64,
}

impl Horloge {
    fn new(cible: f64) -> Horloge {
        let maintenant = Instant::now();
        Horloge { debut: maintenant, derniere: maintenant, prochaine: maintenant, dt: 0.0, images: 0, fenetre_ips: (maintenant, 0), ips_mesure: 0.0, cible }
    }
}

struct Etat {
    sortie: Option<Sortie>,
    logique: Vec2,
    mode: ModeEchelle,
    bandes: Color32,
    cmds: Vec<Cmd>,
    trans: Trans,
    pile: Vec<Trans>,
    camera: Option<Camera>,
    entrees: Entrees,
    horloge: Horloge,
    quitter: bool,
    capture: Option<String>,
    /// `FARI_JEU_IMAGES_MAX` : le jeu s'arrête de lui-même après n images.
    images_max: Option<u64>,
    /// `FARI_JEU_CAPTURE` / `FARI_JEU_CAPTURE_IMAGE` : capture automatique de
    /// ce que dessine le tour de boucle n° k (`jeu_image_numero() == k`).
    capture_auto: Option<(String, u64)>,
}

impl Default for Etat {
    fn default() -> Self {
        Etat {
            sortie: None,
            logique: Vec2::new(800.0, 600.0),
            mode: ModeEchelle::Ajuster,
            bandes: Color32::BLACK,
            cmds: Vec::new(),
            trans: Trans::IDENTITE,
            pile: Vec::new(),
            camera: None,
            entrees: Entrees::default(),
            horloge: Horloge::new(60.0),
            quitter: false,
            capture: None,
            images_max: None,
            capture_auto: None,
        }
    }
}

impl Etat {
    fn ouvert(&self) -> bool {
        self.sortie.is_some()
    }

    fn camera_trans(&self) -> Trans {
        match self.camera {
            None => Trans::IDENTITE,
            Some(c) => Trans::translation(self.logique.x / 2.0, self.logique.y / 2.0)
                .puis(Trans::rotation(-c.rotation.to_radians()))
                .puis(Trans::echelle(c.zoom, c.zoom))
                .puis(Trans::translation(-c.x, -c.y)),
        }
    }

    /// Transformation totale : caméra puis transformations du script.
    fn total(&self) -> Trans {
        self.camera_trans().puis(self.trans)
    }

    fn ctx(&self) -> Option<egui::Context> {
        match &self.sortie {
            Some(Sortie::Fenetre(f)) => f.ctx(),
            Some(Sortie::SansFenetre(s)) => Some(s.ctx()),
            None => None,
        }
    }
}

thread_local! {
    static ETAT: RefCell<Etat> = RefCell::new(Etat::default());
    /// Temps du jeu (secondes), lisible même pendant un emprunt de `ETAT`.
    static TEMPS: Cell<f64> = const { Cell::new(0.0) };
}

fn avec<R>(f: impl FnOnce(&mut Etat) -> R) -> R {
    ETAT.with(|e| f(&mut e.borrow_mut()))
}

/// Temps écoulé depuis `jeu_ouvrir` (secondes).
pub fn temps() -> f64 {
    TEMPS.with(Cell::get)
}

/// Fin du programme : ferme la fenêtre de jeu, laisse finir les bruitages
/// en cours puis coupe le son (avant la destruction des variables de fil).
pub fn fin() {
    fermer_tout();
    son::terminer();
}

/// Ferme la fenêtre de jeu (aussi avant d'en ouvrir une autre).
pub fn fermer_tout() {
    let sortie = ETAT.with(|e| e.try_borrow_mut().ok().and_then(|mut e| e.sortie.take()));
    if let Some(Sortie::Fenetre(f)) = sortie {
        f.fermer();
    }
}

/// Peint `cmds` (coordonnées en pixels) dans une image PNG, sans fenêtre.
pub fn rendre_png(taille: Vec2, fond: Color32, cmds: &[Cmd], chemin: &str) -> Result<(), String> {
    let mut s = sans_fenetre::SansFenetre::new(taille);
    // Deux passes : la première charge les polices et les textures.
    s.image(cmds, taille, ModeEchelle::Aucune, fond, 1.0 / 60.0);
    s.image(cmds, taille, ModeEchelle::Aucune, fond, 1.0 / 60.0);
    images::sauver_png(&s.capture(), chemin)
}

/// Image d'une fenêtre de visualisation selon sa taille et ses événements.
pub type Dessinateur<'a> = dyn FnMut(Vec2, &[egui::Event]) -> Option<Vec<Cmd>> + 'a;

/// Fenêtre de visualisation (courbes…) : `dessiner(taille, événements)`
/// donne l'image en pixels, ou `None` pour fermer ; rend la main quand la
/// fenêtre est fermée.
pub fn visualiser(titre: &str, taille: Vec2, fond: Color32, dessiner: &mut Dessinateur) -> Result<(), String> {
    // Sans fenêtre (essais, CI) : quelques images dessinées pour rien.
    if std::env::var("FARI_JEU_SANS_FENETRE").is_ok_and(|v| !v.is_empty() && v != "0") {
        let n = std::env::var("FARI_JEU_IMAGES_MAX").ok().and_then(|v| v.parse::<u32>().ok()).unwrap_or(3);
        let mut derniere = None;
        for _ in 0..n.max(1) {
            match dessiner(taille, &[]) {
                Some(cmds) => derniere = Some(cmds),
                None => break,
            }
        }
        // FARI_JEU_CAPTURE : la dernière image dessinée, en PNG.
        if let (Some(cmds), Some(chemin)) = (derniere, std::env::var("FARI_JEU_CAPTURE").ok().filter(|c| !c.is_empty())) {
            rendre_png(taille, fond, &cmds, &chemin)?;
        }
        return Ok(());
    }
    fermer_tout();
    let o = fenetre::OptionsFenetre {
        titre: titre.to_string(),
        taille,
        redimensionnable: true,
        plein_ecran: false,
        vsync: true,
        rendu: fenetre::Rendu::Auto,
    };
    let mut f = fenetre::FenetreJeu::ouvrir(&o, taille, ModeEchelle::Aucune, fond)?;
    let mut evenements: Vec<egui::Event> = Vec::new();
    let mut taille_f = taille;
    let mut premiere = true;
    loop {
        if crate::interruption::demandee() { break; }
        let Some(cmds) = dessiner(taille_f, &evenements) else { break };
        let ouverte = f.image(cmds)?;
        if !ouverte { return Ok(()); }
        let (ev, t) = {
            let mut p = f.partage.borrow_mut();
            (std::mem::take(&mut p.evenements), p.taille_fenetre)
        };
        if t.x >= 1.0 && t.y >= 1.0 { taille_f = t; }
        // Rien de neuf : on ménage le processeur.
        if ev.is_empty() && !premiere { std::thread::sleep(std::time::Duration::from_millis(15)); }
        premiere = false;
        evenements = ev;
    }
    f.fermer();
    Ok(())
}

fn exiger_ouvert(e: &Etat, fonction: &str, line: usize) -> FariResult<()> {
    if e.ouvert() {
        Ok(())
    } else {
        Err(FariError::at(format!("{fonction} : aucun jeu ouvert — appelez d'abord jeu_ouvrir(titre, largeur, hauteur)."), line))
    }
}

// ─── Noms ────────────────────────────────────────────────────────────────

pub const NOMS_BASE: &[&str] = &[
    "jeu_ouvrir", "jeu_image", "jeu_fermer", "jeu_quitter", "jeu_ouvert", "jeu_lancer",
    "jeu_dt", "jeu_temps", "jeu_ips", "jeu_ips_cible", "jeu_image_numero",
    "jeu_taille", "jeu_largeur", "jeu_hauteur", "jeu_titre", "jeu_plein_ecran", "jeu_fenetre_taille",
    "jeu_capture", "jeu_focus", "jeu_rendu", "jeu_simuler_touche", "jeu_simuler_souris",
    "effacer", "rectangle", "rectangle_contour", "cercle", "cercle_contour", "ellipse", "ellipse_contour",
    "ligne", "triangle", "triangle_contour", "polygone", "polygone_contour", "polyligne", "arc", "secteur",
    "point", "degrade", "dessiner_rectangle", "dessiner_cercle", "dessiner_ligne", "dessiner_texte", "texte_mesurer", "dessiner_image", "dessiner_carte",
    "couleur", "couleur_tsl", "couleur_melanger", "couleur_transparence",
    "transformer_pousser", "transformer_tirer", "transformer_reinitialiser", "translater", "tourner", "echelle", "agrandir",
    "camera", "camera_aucune", "camera_position", "ecran_vers_monde", "monde_vers_ecran",
    "touche_enfoncee", "touche_appuyee", "touche_relachee", "touche_repetee", "touche_physique",
    "touches_enfoncees", "texte_saisi",
    "souris_x", "souris_y", "souris_position", "souris_monde", "souris_enfoncee", "souris_appuyee",
    "souris_relachee", "souris_molette", "souris_deplacement", "souris_visible", "souris_capturer", "souris_dans_fenetre",
];

/// Tous les noms de fonctions du module (complétion, `type`, aiguillage).
pub fn noms() -> &'static [&'static str] {
    static NOMS: OnceLock<Vec<&'static str>> = OnceLock::new();
    NOMS.get_or_init(|| {
        let mut v: Vec<&'static str> = Vec::new();
        for l in [NOMS_BASE, geometrie::NOMS, images::NOMS, monde::NOMS, ecs::NOMS, son::NOMS, manettes::NOMS, trois_d::NOMS, ui::NOMS] {
            v.extend_from_slice(l);
        }
        v
    })
}

pub fn est_fonction(nom: &str) -> bool {
    static ENSEMBLE: OnceLock<HashSet<&'static str>> = OnceLock::new();
    ENSEMBLE.get_or_init(|| noms().iter().copied().collect()).contains(nom)
}

// ─── Aiguillage ──────────────────────────────────────────────────────────

/// Fonctions qui dessinent : sans jeu ouvert, elles n'auraient nulle part où aller.
const DESSINS: &[&str] = &[
    "effacer", "rectangle", "rectangle_contour", "cercle", "cercle_contour", "ellipse", "ellipse_contour",
    "ligne", "triangle", "triangle_contour", "polygone", "polygone_contour", "polyligne", "arc", "secteur",
    "point", "degrade", "dessiner_rectangle", "dessiner_cercle", "dessiner_ligne", "dessiner_texte",
    "dessiner_image", "dessiner_carte",
    "cube", "pave", "sphere", "cylindre", "cone", "plan", "tore", "panneau3d", "ligne3d", "grille3d", "axes3d",
    "maillage_dessiner", "ui_bouton", "ui_case", "ui_curseur",
];

pub fn appeler(interp: &mut Interpreter, nom: &str, args: Vec<Value>, line: usize) -> FariResult<Value> {
    if DESSINS.contains(&nom) {
        avec(|e| exiger_ouvert(e, nom, line))?;
    }
    if geometrie::NOMS.contains(&nom) {
        return geometrie::appeler(nom, &args, line);
    }
    if images::NOMS.contains(&nom) {
        return images::appeler(nom, &args, line);
    }
    if son::NOMS.contains(&nom) {
        return son::appeler(nom, &args, line);
    }
    if manettes::NOMS.contains(&nom) {
        return manettes::appeler(nom, &args, line);
    }
    if ui::NOMS.contains(&nom) {
        return ui::appeler(nom, &args, line);
    }
    if trois_d::NOMS.contains(&nom) {
        let logique = avec(|e| e.logique);
        return trois_d::appeler(nom, &args, line, logique);
    }
    if monde::NOMS.contains(&nom) {
        return monde::appeler(interp, nom, &args, line);
    }
    if ecs::NOMS.contains(&nom) {
        return ecs::appeler(interp, nom, &args, line);
    }
    match nom {
        "jeu_ouvrir" => jeu_ouvrir(&args, line),
        "jeu_image" => jeu_image(line).map(Value::Bool),
        "jeu_fermer" => {
            fermer_tout();
            Ok(Value::Null)
        }
        "jeu_lancer" => jeu_lancer(interp, &args, line),
        _ => base(nom, &args, line),
    }
}

fn jeu_ouvrir(args: &[Value], line: usize) -> FariResult<Value> {
    let nom = "jeu_ouvrir";
    let titre = match args.first() {
        Some(Value::Str(s)) => s.clone(),
        None | Some(Value::Null) => "Fari".into(),
        Some(v) => v.to_display(),
    };
    let l = nombre_ou(args, 1, 800.0).clamp(16.0, 16384.0) as f32;
    let h = nombre_ou(args, 2, 600.0).clamp(16.0, 16384.0) as f32;
    let o = options(args, 3, nom, line)?;
    let mode = match opt(&o, &["echelle", "mode"]) {
        Some(Value::Str(s)) => ModeEchelle::depuis_nom(s).ok_or_else(|| FariError::at(format!(
            "{nom} : échelle « {s} » inconnue — \"ajuster\", \"pixel\", \"etirer\" ou \"aucune\"."), line))?,
        _ => ModeEchelle::Ajuster,
    };
    let bandes = match opt(&o, &["bandes", "fond_bandes"]) {
        Some(c) => couleur::couleur(c, nom, line)?,
        None => Color32::BLACK,
    };
    let env_sans = std::env::var("FARI_JEU_SANS_FENETRE").is_ok_and(|v| !v.is_empty() && v != "0");
    let sans = env_sans || opt_bool(&o, &["sans_fenetre", "invisible"], false);
    let ips = opt_nombre(&o, &["ips", "images_par_seconde"], 60.0).clamp(0.0, 1000.0);
    let echelle_fenetre = opt_nombre(&o, &["zoom_fenetre", "taille_fenetre"], 1.0).clamp(0.1, 16.0) as f32;
    let rendus = "\"auto\", \"logiciel\" ou \"carte_graphique\"";
    let mut rendu = match opt(&o, &["rendu"]) {
        Some(Value::Str(s)) => fenetre::Rendu::depuis_nom(s).ok_or_else(|| FariError::at(format!("{nom} : rendu « {s} » inconnu — {rendus}."), line))?,
        None | Some(Value::Null) => fenetre::Rendu::Auto,
        Some(v) => return Err(FariError::at(format!("{nom} : l'option rendu attend un texte ({rendus}), pas {}.", v.to_display()), line)),
    };
    // Le joueur connaît sa machine : la variable d'environnement l'emporte sur le script.
    if let Some(s) = std::env::var("FARI_JEU_RENDU").ok().filter(|s| !s.trim().is_empty()) {
        rendu = fenetre::Rendu::depuis_nom(&s).ok_or_else(|| FariError::at(format!("{nom} : FARI_JEU_RENDU=« {s} » inconnu — {rendus}."), line))?;
    }

    fermer_tout();
    monde::reinitialiser();
    ecs::reinitialiser();
    trois_d::reinitialiser();
    ui::reinitialiser();
    let sortie = if sans {
        Sortie::SansFenetre(Box::new(sans_fenetre::SansFenetre::new(Vec2::new(l, h))))
    } else {
        let of = fenetre::OptionsFenetre {
            titre,
            taille: Vec2::new(l, h) * echelle_fenetre,
            redimensionnable: opt_bool(&o, &["redimensionnable", "redim"], true),
            plein_ecran: opt_bool(&o, &["plein_ecran"], false),
            vsync: opt_bool(&o, &["vsync", "synchro"], true),
            rendu,
        };
        Sortie::Fenetre(fenetre::FenetreJeu::ouvrir(&of, Vec2::new(l, h), mode, bandes).map_err(|e| FariError::at(format!("{nom} : {e}"), line))?)
    };
    let env_nombre = |k: &str| std::env::var(k).ok().and_then(|v| v.trim().parse::<u64>().ok());
    avec(|e| {
        *e = Etat {
            sortie: Some(sortie),
            logique: Vec2::new(l, h),
            mode,
            bandes,
            horloge: Horloge::new(ips),
            images_max: env_nombre("FARI_JEU_IMAGES_MAX"),
            // Par défaut : la dernière image si FARI_JEU_IMAGES_MAX est donné, sinon la première.
            capture_auto: std::env::var("FARI_JEU_CAPTURE").ok().filter(|c| !c.is_empty()).map(|c| {
                let image = env_nombre("FARI_JEU_CAPTURE_IMAGE").or(env_nombre("FARI_JEU_IMAGES_MAX")).unwrap_or(1);
                (c, image.max(1))
            }),
            ..Etat::default()
        };
        if sans {
            e.entrees.focus = true;
        }
    });
    TEMPS.with(|t| t.set(0.0));
    Ok(Value::Null)
}

/// Termine l'image en cours et prépare la suivante. Faux : le jeu est fini.
fn jeu_image(line: usize) -> FariResult<bool> {
    let nom = "jeu_image";
    let debut_appel = Instant::now();
    let journal = fenetre::journal();
    if journal {
        avec(|e| eprintln!("[jeu] script entre deux images : {:.1} ms", (debut_appel - e.horloge.derniere).as_secs_f64() * 1000.0));
    }
    let (sortie, cmds, quitter, capture) = ETAT.with(|e| {
        let mut e = e.borrow_mut();
        exiger_ouvert(&e, nom, line)?;
        let n = e.horloge.images + 1;
        let mut capture = e.capture.take();
        // Ce que le tour k a dessiné est présenté par l'appel suivant (n = k + 1).
        if let Some((chemin, image)) = &e.capture_auto {
            if *image + 1 == n {
                capture = Some(chemin.clone());
            }
        }
        let quitter = e.quitter || e.images_max.is_some_and(|m| n > m);
        finir_scene3d(&mut e);
        let cmds = std::mem::take(&mut e.cmds);
        Ok::<_, FariError>((e.sortie.take(), cmds, quitter, capture))
    })?;
    let mut sortie = sortie.expect("vérifié par exiger_ouvert");
    // Une capture demandée sur la dernière image est encore faite avant de fermer.
    if quitter && capture.is_none() {
        if let Sortie::Fenetre(f) = sortie {
            f.fermer();
        }
        avec(|e| e.sortie = None);
        return Ok(false);
    }

    // Peindre l'image et relever les événements.
    let (logique, mode, bandes, dt_fixe) = avec(|e| (e.logique, e.mode, e.bandes, if e.horloge.cible > 0.0 { 1.0 / e.horloge.cible } else { 1.0 / 60.0 }));
    let mut evenements = Vec::new();
    let mut modifs = None;
    let mut placement = None;
    let mut taille_fenetre = None;
    let mut erreur = None;
    let ouverte = match &mut sortie {
        Sortie::Fenetre(f) => match f.image(cmds) {
            Ok(ouverte) => {
                if let (true, Some(chemin)) = (ouverte, &capture) {
                    match f.capture() {
                        Ok(img) => {
                            if let Err(e) = images::sauver_png(&img, chemin) {
                                erreur = Some(e);
                            }
                        }
                        Err(e) => erreur = Some(e),
                    }
                }
                let mut p = f.partage.borrow_mut();
                evenements = std::mem::take(&mut p.evenements);
                modifs = Some(p.modifs);
                placement = Some(p.placement);
                taille_fenetre = Some(p.taille_fenetre);
                ouverte
            }
            Err(e) => {
                erreur = Some(e);
                false
            }
        },
        Sortie::SansFenetre(s) => {
            s.image(&cmds, logique, mode, bandes, dt_fixe);
            if let Some(chemin) = &capture {
                if let Err(e) = images::sauver_png(&s.capture(), chemin) {
                    erreur = Some(e);
                }
            }
            placement = Some(s.placement);
            true
        }
    };
    let sans_fenetre = matches!(sortie, Sortie::SansFenetre(_));
    if !ouverte || quitter {
        if let Sortie::Fenetre(f) = sortie {
            f.fermer();
        }
        avec(|e| e.sortie = None);
        return match erreur {
            Some(e) => Err(FariError::at(format!("{nom} : {e}"), line)),
            None => Ok(false),
        };
    }

    // Cadence : attendre l'échéance de l'image suivante.
    if !sans_fenetre {
        let prochaine = avec(|e| {
            let h = &mut e.horloge;
            if h.cible > 0.0 {
                let pas = Duration::from_secs_f64(1.0 / h.cible);
                h.prochaine += pas;
                let maintenant = Instant::now();
                // En retard de plus d'une image : on repart d'ici, sans rattraper.
                if h.prochaine + pas < maintenant {
                    h.prochaine = maintenant;
                }
                Some(h.prochaine)
            } else {
                None
            }
        });
        if let Some(echeance) = prochaine {
            if journal {
                eprintln!("[jeu] peinture : {:.1} ms, attente : {:.1} ms", debut_appel.elapsed().as_secs_f64() * 1000.0, echeance.saturating_duration_since(Instant::now()).as_secs_f64() * 1000.0);
            }
            attendre_jusqua(echeance);
        }
    }

    avec(|e| {
        e.sortie = Some(sortie);
        if let (Some(t), ModeEchelle::Aucune) = (taille_fenetre, e.mode) {
            e.logique = t;
        }
        let place = placement.unwrap_or_else(|| dessin::placer(Rect::from_min_size(Pos2::ZERO, e.logique), e.logique, e.mode));
        e.entrees.nouvelle_image();
        if let Some(m) = modifs {
            e.entrees.modificateurs(m);
        }
        let vers_logique = |p: Pos2| place.vers_logique(p);
        for ev in &evenements {
            e.entrees.evenement(ev, &vers_logique);
        }
        manettes::mettre_a_jour();
        let h = &mut e.horloge;
        let maintenant = Instant::now();
        h.images += 1;
        h.dt = if sans_fenetre {
            dt_fixe
        } else if h.images == 1 {
            0.0
        } else {
            (maintenant - h.derniere).as_secs_f64().min(0.25)
        };
        h.derniere = maintenant;
        if h.images == 1 {
            h.prochaine = maintenant;
        }
        h.fenetre_ips.1 += 1;
        let ecoule = (maintenant - h.fenetre_ips.0).as_secs_f64();
        if sans_fenetre {
            h.ips_mesure = h.cible;
        } else if ecoule >= 0.5 {
            h.ips_mesure = h.fenetre_ips.1 as f64 / ecoule;
            h.fenetre_ips = (maintenant, 0);
        }
        let t = if sans_fenetre { TEMPS.with(Cell::get) + h.dt } else { (maintenant - h.debut).as_secs_f64() };
        TEMPS.with(|c| c.set(t));
        e.trans = Trans::IDENTITE;
        e.pile.clear();
    });
    match erreur {
        Some(e) => Err(FariError::at(format!("{nom} : {e}"), line)),
        None => Ok(true),
    }
}

/// Attente précise : sommeil, puis quelques cessions du processeur.
fn attendre_jusqua(echeance: Instant) {
    loop {
        let maintenant = Instant::now();
        if maintenant >= echeance {
            return;
        }
        let reste = echeance - maintenant;
        if reste > Duration::from_millis(2) {
            std::thread::sleep(reste - Duration::from_millis(1));
        } else {
            std::thread::yield_now();
        }
    }
}

/// Style rappels : `jeu_lancer(titre, l, h, {"charger": f, "mettre_a_jour": f, "dessiner": f,
/// "touche": f, "touche_relachee": f, "clic": f, "fin": f}, options)`
/// ou `jeu_lancer(titre, l, h, mettre_a_jour, dessiner)`.
fn jeu_lancer(interp: &mut Interpreter, args: &[Value], line: usize) -> FariResult<Value> {
    let nom = "jeu_lancer";
    let mut rappels: IndexMap<String, Value> = IndexMap::new();
    let opts = match args.get(3) {
        Some(Value::Dict(d)) => {
            for (k, v) in d.0.verrou().iter() {
                rappels.insert(couleur::normaliser_nom(k), v.clone());
            }
            args.get(4).cloned().unwrap_or(Value::Null)
        }
        Some(f @ Value::Func(_)) => {
            rappels.insert("mettre_a_jour".into(), f.clone());
            if let Some(d) = args.get(4) {
                rappels.insert("dessiner".into(), d.clone());
            }
            args.get(5).cloned().unwrap_or(Value::Null)
        }
        _ => return Err(FariError::at(format!("{nom}(titre, l, h, rappels) : dict de fonctions {{\"mettre_a_jour\": …, \"dessiner\": …}} ou deux fonctions attendus."), line)),
    };
    const CONNUS: &[&str] = &[
        "charger", "demarrer", "init", "mettre_a_jour", "maj", "update", "dessiner", "dessin", "draw",
        "touche", "touche_appuyee", "touche_relachee", "clic", "souris", "souris_appuyee", "fin", "quitter", "fermer",
    ];
    if let Some(k) = rappels.keys().find(|k| !CONNUS.contains(&k.as_str())) {
        return Err(FariError::at(format!(
            "{nom} : rappel « {k} » inconnu (charger, mettre_a_jour, dessiner, touche, touche_relachee, clic, fin)."), line));
    }
    let ouvrir = vec![args.first().cloned().unwrap_or(Value::Null), args.get(1).cloned().unwrap_or(Value::Int(800)), args.get(2).cloned().unwrap_or(Value::Int(600)), opts];
    jeu_ouvrir(&ouvrir, line)?;
    let rappel = |noms: &[&str]| noms.iter().find_map(|n| rappels.get(*n).cloned());
    let charger = rappel(&["charger", "demarrer", "init"]);
    let maj = rappel(&["mettre_a_jour", "maj", "update"]);
    let dessiner = rappel(&["dessiner", "dessin", "draw"]);
    let touche = rappel(&["touche", "touche_appuyee"]);
    let relachee = rappel(&["touche_relachee"]);
    let clic = rappel(&["clic", "souris", "souris_appuyee"]);
    let fin = rappel(&["fin", "quitter", "fermer"]);
    if let Some(f) = charger {
        appeler_adapte(interp, &f, vec![], line)?;
    }
    while jeu_image(line)? {
        if let Some(f) = &touche {
            let noms: Vec<String> = avec(|e| e.entrees.noms_enfoncees());
            for n in noms {
                let t = entrees::touche(&n);
                if t.is_some_and(|t| avec(|e| e.entrees.appuyee(t))) {
                    appeler_adapte(interp, f, vec![Value::Str(n)], line)?;
                }
            }
        }
        if let Some(f) = &relachee {
            for n in avec(|e| e.entrees.noms_relachees()) {
                appeler_adapte(interp, f, vec![Value::Str(n)], line)?;
            }
        }
        if let Some(f) = &clic {
            // clic(bouton, x, y) pour chaque bouton appuyé à cette image.
            let (p, boutons) = avec(|e| (e.entrees.souris, (0..entrees::NOMS_BOUTONS.len()).filter(|b| e.entrees.bouton_appuye(*b)).collect::<Vec<_>>()));
            for b in boutons {
                let args = vec![Value::Str(entrees::NOMS_BOUTONS[b].into()), Value::Float(p.x as f64), Value::Float(p.y as f64)];
                appeler_adapte(interp, f, args, line)?;
            }
        }
        if let Some(f) = &maj {
            let dt = avec(|e| e.horloge.dt);
            appeler_adapte(interp, f, vec![Value::Float(dt)], line)?;
        }
        if let Some(f) = &dessiner {
            appeler_adapte(interp, f, vec![], line)?;
        }
    }
    if let Some(f) = fin {
        appeler_adapte(interp, &f, vec![], line)?;
    }
    Ok(Value::Null)
}

// ─── Fonctions de base (dessin, entrées, fenêtre) ─────────────────────────

fn touche_arg(args: &[Value], fonction: &str, line: usize) -> FariResult<entrees::Touche> {
    let n = texte_arg(args, 0, fonction, line)?;
    entrees::touche(&n).ok_or_else(|| FariError::at(format!(
        "{fonction} : touche « {n} » inconnue (ex. \"haut\", \"espace\", \"entree\", \"echap\", \"maj\", \"a\", \"5\", \"f1\")."), line))
}

fn bouton_arg(args: &[Value], fonction: &str, line: usize) -> FariResult<usize> {
    match args.first() {
        None => Ok(0),
        Some(v) => {
            let n = v.to_display();
            entrees::bouton(&n).ok_or_else(|| FariError::at(format!("{fonction} : bouton « {n} » inconnu (\"gauche\", \"droite\", \"milieu\")."), line))
        }
    }
}

fn ajouter(e: &mut Etat, c: Cmd) {
    finir_scene3d(e);
    e.cmds.push(c);
}

/// La 3D dessinée jusqu'ici devient une scène, placée avant la 2D qui suit.
fn finir_scene3d(e: &mut Etat) {
    if let Some(s) = trois_d::prendre(e.logique) {
        e.cmds.push(Cmd::Scene3d(Arc::new(s)));
    }
}

/// Forme pleine ou contour selon la variante appelée (`…_contour`).
fn style_de(args: &[Value], i: usize, contour: bool, fonction: &str, line: usize) -> FariResult<Style> {
    let c = couleur::couleur_ou(args, i, Color32::WHITE, fonction, line)?;
    Ok(if contour { Style::trait_(nombre_ou(args, i + 1, 1.0) as f32, c) } else { Style::plein(c) })
}

/// Ajoute un polygone en coordonnées locales (transformé ici).
fn poly_local(e: &mut Etat, pts: Vec<Pos2>, ferme: bool, style: Style) {
    let t = e.total();
    let k = t.facteur();
    let style = Style { contour: style.contour.map(|(ep, c)| (ep * k, c)), ..style };
    ajouter(e, Cmd::Poly { points: pts.into_iter().map(|p| t.appliquer(p)).collect(), ferme, style });
}

fn base(nom: &str, args: &[Value], line: usize) -> FariResult<Value> {
    let n = |i: usize| nombre(args, i, nom, line).map(|x| x as f32);
    match nom {
        // ── Fenêtre et temps ──
        "jeu_quitter" => {
            avec(|e| e.quitter = true);
            Ok(Value::Null)
        }
        "jeu_ouvert" => Ok(Value::Bool(avec(|e| e.ouvert()))),
        "jeu_dt" => Ok(Value::Float(avec(|e| e.horloge.dt))),
        "jeu_temps" => Ok(Value::Float(temps())),
        "jeu_ips" => Ok(Value::Float(avec(|e| (e.horloge.ips_mesure * 10.0).round() / 10.0))),
        "jeu_ips_cible" => {
            let ips = nombre(args, 0, nom, line)?.clamp(0.0, 1000.0);
            avec(|e| {
                e.horloge.cible = ips;
                e.horloge.prochaine = Instant::now();
            });
            Ok(Value::Null)
        }
        "jeu_image_numero" => Ok(Value::Int(avec(|e| e.horloge.images) as i64)),
        "jeu_taille" => Ok(avec(|e| liste(vec![Value::Float(e.logique.x as f64), Value::Float(e.logique.y as f64)]))),
        "jeu_largeur" => Ok(Value::Float(avec(|e| e.logique.x) as f64)),
        "jeu_hauteur" => Ok(Value::Float(avec(|e| e.logique.y) as f64)),
        "jeu_titre" | "jeu_plein_ecran" | "jeu_fenetre_taille" | "souris_visible" | "souris_capturer" => {
            let cmd = match nom {
                "jeu_titre" => ViewportCommand::Title(texte_arg(args, 0, nom, line)?),
                "jeu_plein_ecran" => ViewportCommand::Fullscreen(args.first().is_none_or(Value::is_truthy)),
                "jeu_fenetre_taille" => ViewportCommand::InnerSize(Vec2::new(n(0)?.max(16.0), n(1)?.max(16.0))),
                "souris_visible" => ViewportCommand::CursorVisible(args.first().is_none_or(Value::is_truthy)),
                _ => ViewportCommand::CursorGrab(if args.first().is_none_or(Value::is_truthy) { egui::CursorGrab::Locked } else { egui::CursorGrab::None }),
            };
            avec(|e| {
                exiger_ouvert(e, nom, line)?;
                if let Some(Sortie::Fenetre(f)) = &e.sortie {
                    f.partage.borrow_mut().commandes.push(cmd);
                }
                Ok(Value::Null)
            })
        }
        "jeu_capture" => {
            let chemin = texte_arg(args, 0, nom, line)?;
            avec(|e| {
                exiger_ouvert(e, nom, line)?;
                e.capture = Some(chemin);
                Ok(Value::Null)
            })
        }
        "jeu_focus" => Ok(Value::Bool(avec(|e| e.entrees.focus))),
        "jeu_rendu" => Ok(avec(|e| match &e.sortie {
            Some(Sortie::Fenetre(f)) => Value::Str(f.rendu().nom().into()),
            Some(Sortie::SansFenetre(_)) => Value::Str("sans_fenetre".into()),
            None => Value::Null,
        })),
        "jeu_simuler_touche" => {
            let t = touche_arg(args, nom, line)?;
            let appuye = args.get(1).is_none_or(Value::is_truthy);
            avec(|e| e.entrees.simuler(t, appuye));
            Ok(Value::Null)
        }
        "jeu_simuler_souris" => {
            let p = Pos2::new(n(0)?, n(1)?);
            // jeu_simuler_souris(x, y) ; (x, y, vrai|faux) pour le bouton gauche ;
            // (x, y, "droite", vrai|faux) pour un autre bouton.
            let (b, appuye) = match args.get(2) {
                Some(Value::Bool(a)) => (Some(0), *a),
                Some(Value::Null) | None => (None, true),
                Some(v) => (
                    Some(entrees::bouton(&v.to_display()).ok_or_else(|| FariError::at(format!("{nom} : bouton « {} » inconnu (\"gauche\", \"droite\", \"milieu\").", v.to_display()), line))?),
                    args.get(3).is_none_or(Value::is_truthy),
                ),
            };
            avec(|e| {
                e.entrees.souris = p;
                e.entrees.souris_dans = true;
                if let Some(b) = b {
                    e.entrees.simuler_souris(b, appuye);
                }
            });
            Ok(Value::Null)
        }

        // ── Couleurs ──
        "couleur" => {
            // couleur("rouge"), couleur("#ff8800"), couleur([r, v, b]) → liste [r, v, b, a].
            if let Some(v @ (Value::Str(_) | Value::List(_))) = args.first() {
                let c = couleur::couleur(v, nom, line)?;
                if args.len() < 2 {
                    return Ok(couleur::vers_valeur(c));
                }
                let [r, g, b, _] = c.to_srgba_unmultiplied();
                return Ok(couleur::vers_valeur(Color32::from_rgba_unmultiplied(r, g, b, alpha_ou(args, 1, 255))));
            }
            let a = alpha_ou(args, 3, 255);
            let c = Color32::from_rgba_unmultiplied(n(0)?.clamp(0.0, 255.0) as u8, n(1)?.clamp(0.0, 255.0) as u8, n(2)?.clamp(0.0, 255.0) as u8, a);
            Ok(couleur::vers_valeur(c))
        }
        "couleur_tsl" => Ok(couleur::vers_valeur(couleur::depuis_tsl(n(0)? as f64, n(1)? as f64, n(2)? as f64, alpha_ou(args, 3, 255)))),
        "couleur_melanger" => {
            let a = couleur::couleur(args.first().unwrap_or(&Value::Null), nom, line)?;
            let b = couleur::couleur(args.get(1).unwrap_or(&Value::Null), nom, line)?;
            Ok(couleur::vers_valeur(couleur::melanger(a, b, nombre_ou(args, 2, 0.5) as f32)))
        }
        "couleur_transparence" => {
            let c = couleur::couleur(args.first().unwrap_or(&Value::Null), nom, line)?;
            let [r, g, b, _] = c.to_srgba_unmultiplied();
            nombre(args, 1, nom, line)?;
            Ok(couleur::vers_valeur(Color32::from_rgba_unmultiplied(r, g, b, alpha_ou(args, 1, 255))))
        }

        // ── Transformations et caméra ──
        "transformer_pousser" => {
            avec(|e| {
                let t = e.trans;
                e.pile.push(t);
            });
            Ok(Value::Null)
        }
        "transformer_tirer" => avec(|e| match e.pile.pop() {
            Some(t) => {
                e.trans = t;
                Ok(Value::Null)
            }
            None => Err(FariError::at(format!("{nom} : aucune transformation à retirer (transformer_pousser manquant)."), line)),
        }),
        "transformer_reinitialiser" => {
            avec(|e| {
                e.trans = Trans::IDENTITE;
                e.pile.clear();
            });
            Ok(Value::Null)
        }
        "translater" => {
            let (dx, dy) = (n(0)?, n(1)?);
            avec(|e| e.trans = e.trans.puis(Trans::translation(dx, dy)));
            Ok(Value::Null)
        }
        "tourner" => {
            let a = n(0)?.to_radians();
            avec(|e| e.trans = e.trans.puis(Trans::rotation(a)));
            Ok(Value::Null)
        }
        "echelle" | "agrandir" => {
            let sx = n(0)?;
            let sy = nombre_ou(args, 1, sx as f64) as f32;
            avec(|e| e.trans = e.trans.puis(Trans::echelle(sx, sy)));
            Ok(Value::Null)
        }
        "camera" => {
            let c = Camera { x: n(0)?, y: n(1)?, zoom: nombre_ou(args, 2, 1.0).max(1e-4) as f32, rotation: nombre_ou(args, 3, 0.0) as f32 };
            avec(|e| e.camera = Some(c));
            Ok(Value::Null)
        }
        "camera_aucune" => {
            avec(|e| e.camera = None);
            Ok(Value::Null)
        }
        "camera_position" => Ok(avec(|e| match e.camera {
            Some(c) => liste(vec![Value::Float(c.x as f64), Value::Float(c.y as f64), Value::Float(c.zoom as f64), Value::Float(c.rotation as f64)]),
            None => Value::Null,
        })),
        "ecran_vers_monde" | "monde_vers_ecran" => {
            let p = match args.first() {
                Some(v @ (Value::List(_) | Value::Dict(_) | Value::Instance(_))) => pt(v, nom, line)?,
                _ => Pos2::new(n(0)?, n(1)?),
            };
            let cam = avec(|e| e.camera_trans());
            let q = if nom == "monde_vers_ecran" { cam.appliquer(p) } else { cam.inverse().unwrap_or(Trans::IDENTITE).appliquer(p) };
            Ok(point_val(q))
        }

        // ── Dessin ──
        "effacer" => {
            let c = couleur::couleur_ou(args, 0, Color32::BLACK, nom, line)?;
            avec(|e| {
                e.cmds.clear();
                ajouter(e, Cmd::Effacer(c));
            });
            Ok(Value::Null)
        }
        "dessiner_rectangle" => base("rectangle", args, line),
        "dessiner_cercle" => base("cercle", args, line),
        "dessiner_ligne" => base("ligne", args, line),
        "rectangle" | "rectangle_contour" => {
            let (x, y, l, h) = (n(0)?, n(1)?, n(2)?, n(3)?);
            let contour = nom.ends_with("_contour");
            let style = style_de(args, 4, contour, nom, line)?;
            let arrondi = nombre_ou(args, if contour { 6 } else { 5 }, 0.0) as f32;
            let r = Rect::from_min_size(Pos2::new(x, y), Vec2::new(l, h));
            let r = Rect::from_min_max(r.min.min(r.max), r.max.max(r.min));
            avec(|e| {
                let t = e.total();
                let k = t.facteur();
                let style_k = Style { contour: style.contour.map(|(ep, c)| (ep * k, c)), ..style };
                if t.similitude() {
                    ajouter(e, Cmd::Rect { rect: Rect::from_center_size(t.appliquer(r.center()), r.size() * k), arrondi: arrondi * k, angle: t.angle(), style: style_k });
                } else {
                    poly_local(e, vec![r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()], true, style);
                }
            });
            Ok(Value::Null)
        }
        "cercle" | "cercle_contour" => {
            let (x, y, r) = (n(0)?, n(1)?, n(2)?.abs());
            let style = style_de(args, 3, nom.ends_with("_contour"), nom, line)?;
            avec(|e| {
                let t = e.total();
                if t.similitude() {
                    let k = t.facteur();
                    let style = Style { contour: style.contour.map(|(ep, c)| (ep * k, c)), ..style };
                    ajouter(e, Cmd::Cercle { centre: t.appliquer(Pos2::new(x, y)), rayon: r * k, style });
                } else {
                    let pts = geometrie::points_ellipse(Pos2::new(x, y), Vec2::splat(r), 0.0, r * t.facteur());
                    poly_local(e, pts, true, style);
                }
            });
            Ok(Value::Null)
        }
        "ellipse" | "ellipse_contour" => {
            let (x, y, rx, ry) = (n(0)?, n(1)?, n(2)?.abs(), n(3)?.abs());
            let style = style_de(args, 4, nom.ends_with("_contour"), nom, line)?;
            avec(|e| {
                let k = e.total().facteur();
                let pts = geometrie::points_ellipse(Pos2::new(x, y), Vec2::new(rx, ry), 0.0, rx.max(ry) * k);
                poly_local(e, pts, true, style);
            });
            Ok(Value::Null)
        }
        "ligne" => {
            let (a, b) = (Pos2::new(n(0)?, n(1)?), Pos2::new(n(2)?, n(3)?));
            let c = couleur::couleur_ou(args, 4, Color32::WHITE, nom, line)?;
            let ep = nombre_ou(args, 5, 1.0) as f32;
            avec(|e| {
                let t = e.total();
                ajouter(e, Cmd::Ligne { a: t.appliquer(a), b: t.appliquer(b), epaisseur: ep * t.facteur(), couleur: c });
            });
            Ok(Value::Null)
        }
        "triangle" | "triangle_contour" => {
            let pts = vec![Pos2::new(n(0)?, n(1)?), Pos2::new(n(2)?, n(3)?), Pos2::new(n(4)?, n(5)?)];
            let style = style_de(args, 6, nom.ends_with("_contour"), nom, line)?;
            avec(|e| poly_local(e, pts, true, style));
            Ok(Value::Null)
        }
        "polygone" | "polygone_contour" | "polyligne" => {
            let pts = geometrie::points(args.first().unwrap_or(&Value::Null), nom, line)?;
            let style = style_de(args, 1, nom != "polygone", nom, line)?;
            avec(|e| poly_local(e, pts, nom != "polyligne", style));
            Ok(Value::Null)
        }
        "arc" | "secteur" => {
            let (x, y, r) = (n(0)?, n(1)?, n(2)?.abs());
            let (debut, fin) = (n(3)?.to_radians(), n(4)?.to_radians());
            let c = couleur::couleur_ou(args, 5, Color32::WHITE, nom, line)?;
            avec(|e| {
                let k = e.total().facteur();
                let mut pts = geometrie::arc(Pos2::new(x, y), Vec2::splat(r), 0.0, debut, fin, r * k, true);
                if nom == "secteur" {
                    pts.insert(0, Pos2::new(x, y));
                    poly_local(e, pts, true, Style::plein(c));
                } else {
                    poly_local(e, pts, false, Style::trait_(nombre_ou(args, 6, 1.0) as f32, c));
                }
            });
            Ok(Value::Null)
        }
        "point" => {
            let p = Pos2::new(n(0)?, n(1)?);
            let c = couleur::couleur_ou(args, 2, Color32::WHITE, nom, line)?;
            let taille = nombre_ou(args, 3, 1.0) as f32;
            avec(|e| {
                let t = e.total();
                let k = t.facteur();
                ajouter(e, Cmd::Rect { rect: Rect::from_center_size(t.appliquer(p), Vec2::splat(taille * k)), arrondi: 0.0, angle: t.angle(), style: Style::plein(c) });
            });
            Ok(Value::Null)
        }
        "degrade" => {
            let (x, y, l, h) = (n(0)?, n(1)?, n(2)?, n(3)?);
            let c1 = couleur::couleur_ou(args, 4, Color32::BLACK, nom, line)?;
            let c2 = couleur::couleur_ou(args, 5, Color32::WHITE, nom, line)?;
            let horizontal = matches!(args.get(6), Some(Value::Str(s)) if couleur::normaliser_nom(s).starts_with("horizontal"));
            let (ca, cb, cc, cd) = if horizontal { (c1, c2, c2, c1) } else { (c1, c1, c2, c2) };
            avec(|e| {
                let t = e.total();
                let coins = [Pos2::new(x, y), Pos2::new(x + l, y), Pos2::new(x + l, y + h), Pos2::new(x, y + h)].map(|p| t.appliquer(p));
                ajouter(e, Cmd::Maillage { sommets: vec![(coins[0], ca), (coins[1], cb), (coins[2], cc), (coins[3], cd)], indices: vec![0, 1, 2, 0, 2, 3] });
            });
            Ok(Value::Null)
        }
        "dessiner_texte" => {
            let texte = texte_arg(args, 0, nom, line)?;
            let p = Pos2::new(n(1)?, n(2)?);
            let taille = nombre_ou(args, 3, 20.0).max(1.0) as f32;
            let c = couleur::couleur_ou(args, 4, Color32::WHITE, nom, line)?;
            let o = options(args, 5, nom, line)?;
            let ancre = ancre(opt(&o, &["ancre", "alignement"]), nom, line)?;
            let police = opt(&o, &["police"]).map(Value::to_display);
            let largeur_max = opt(&o, &["largeur_max", "largeur"]).and_then(Value::to_number).map(|x| x as f32);
            let rotation = opt_nombre(&o, &["rotation", "angle"], 0.0) as f32;
            avec(|e| {
                let t = e.total();
                let k = t.facteur();
                ajouter(e, Cmd::Texte {
                    pos: t.appliquer(p),
                    texte,
                    taille: taille * k,
                    couleur: c,
                    angle: t.angle() + rotation.to_radians(),
                    ancre,
                    police,
                    largeur_max: largeur_max.map(|l| l * k),
                });
            });
            Ok(Value::Null)
        }
        "texte_mesurer" => {
            let texte = texte_arg(args, 0, nom, line)?;
            let taille = nombre_ou(args, 1, 20.0).max(1.0) as f32;
            let o = options(args, 2, nom, line)?;
            let police = opt(&o, &["police"]).map(Value::to_display);
            let largeur_max = opt(&o, &["largeur_max", "largeur"]).and_then(Value::to_number).map(|x| x as f32);
            let ctx = avec(|e| e.ctx()).ok_or_else(|| FariError::at(format!("{nom} : aucun jeu ouvert."), line))?;
            // Polices installées une fois par version (pas à chaque mesure).
            thread_local! {
                static MESURE: std::cell::RefCell<dessin::CacheTextures> = std::cell::RefCell::new(dessin::CacheTextures::default());
            }
            MESURE.with(|c| c.borrow_mut().polices(&ctx));
            let t = dessin::mesurer_texte(&ctx, &texte, taille, &police, largeur_max);
            Ok(liste(vec![Value::Float(t.x as f64), Value::Float(t.y as f64)]))
        }
        "dessiner_image" => {
            let vue = images::vue(args.first().unwrap_or(&Value::Null), nom, line)?;
            let p = Pos2::new(n(1)?, n(2)?);
            let o = match args.get(3) {
                Some(v @ (Value::Int(_) | Value::Float(_))) => {
                    let mut m = IndexMap::new();
                    m.insert("echelle".to_string(), v.clone());
                    if let Some(r) = args.get(4) {
                        m.insert("rotation".to_string(), r.clone());
                    }
                    m
                }
                _ => options(args, 3, nom, line)?,
            };
            let (coins, uv, teinte) = quad_image(&vue, p, &o, nom, line)?;
            avec(|e| {
                let t = e.total();
                ajouter(e, Cmd::Image { id: vue.id, coins: coins.map(|c| t.appliquer(c)), uv, teinte });
            });
            Ok(Value::Null)
        }
        "dessiner_carte" => dessiner_carte(args, line),

        // ── Clavier ──
        "touche_enfoncee" | "touche_appuyee" | "touche_relachee" | "touche_repetee" | "touche_physique" => {
            let t = touche_arg(args, nom, line)?;
            Ok(Value::Bool(avec(|e| match nom {
                "touche_enfoncee" => e.entrees.enfoncee(t),
                "touche_appuyee" => e.entrees.appuyee(t),
                "touche_relachee" => e.entrees.relachee(t),
                "touche_repetee" => e.entrees.repetee(t),
                _ => {
                    let quoi = match args.get(1).map(|v| couleur::normaliser_nom(&v.to_display())) {
                        Some(q) if q.starts_with("appuy") => 1,
                        Some(q) if q.starts_with("relach") => 2,
                        _ => 0,
                    };
                    e.entrees.physique(t, quoi)
                }
            })))
        }
        "touches_enfoncees" => Ok(liste(avec(|e| e.entrees.noms_enfoncees()).into_iter().map(Value::Str).collect())),
        "texte_saisi" => Ok(Value::Str(avec(|e| e.entrees.texte.clone()))),

        // ── Souris ──
        "souris_x" => Ok(Value::Float(avec(|e| e.entrees.souris.x) as f64)),
        "souris_y" => Ok(Value::Float(avec(|e| e.entrees.souris.y) as f64)),
        "souris_position" => Ok(point_val(avec(|e| e.entrees.souris))),
        "souris_monde" => Ok(point_val(avec(|e| e.camera_trans().inverse().unwrap_or(Trans::IDENTITE).appliquer(e.entrees.souris)))),
        "souris_enfoncee" | "souris_appuyee" | "souris_relachee" => {
            let b = bouton_arg(args, nom, line)?;
            Ok(Value::Bool(avec(|e| match nom {
                "souris_enfoncee" => e.entrees.bouton_enfonce(b),
                "souris_appuyee" => e.entrees.bouton_appuye(b),
                _ => e.entrees.bouton_relache(b),
            })))
        }
        "souris_molette" => Ok(Value::Float(avec(|e| e.entrees.molette.y) as f64)),
        "souris_deplacement" => Ok(avec(|e| liste(vec![Value::Float(e.entrees.deplacement.x as f64), Value::Float(e.entrees.deplacement.y as f64)]))),
        "souris_dans_fenetre" => Ok(Value::Bool(avec(|e| e.entrees.souris_dans))),
        _ => Err(FariError::at(format!("Fonction '{nom}' inconnue."), line)),
    }
}

/// Ancre d'un texte ou d'une image : nom (`"centre"`, `"haut_gauche"`…) ou [ax, ay] (0–1).
fn ancre(v: Option<&Value>, fonction: &str, line: usize) -> FariResult<Vec2> {
    match v {
        None => Ok(Vec2::ZERO),
        Some(Value::List(_)) => Ok(pt(v.unwrap(), fonction, line)?.to_vec2()),
        Some(v) => {
            let n = couleur::normaliser_nom(&v.to_display());
            let (x, y) = match n.as_str() {
                "haut_gauche" | "gauche_haut" => (0.0, 0.0),
                "haut" | "haut_centre" => (0.5, 0.0),
                "haut_droite" | "droite_haut" => (1.0, 0.0),
                "gauche" | "centre_gauche" => (0.0, 0.5),
                "centre" | "milieu" => (0.5, 0.5),
                "droite" | "centre_droite" => (1.0, 0.5),
                "bas_gauche" | "gauche_bas" => (0.0, 1.0),
                "bas" | "bas_centre" => (0.5, 1.0),
                "bas_droite" | "droite_bas" => (1.0, 1.0),
                _ => return Err(FariError::at(format!("{fonction} : ancre « {n} » inconnue (\"centre\", \"haut_gauche\", \"bas\"…)."), line)),
            };
            Ok(Vec2::new(x, y))
        }
    }
}

/// Coins (locaux, avant transformation), coordonnées de texture et teinte
/// d'une image dessinée en `p` avec ses options.
fn quad_image(vue: &images::Vue, p: Pos2, o: &IndexMap<String, Value>, fonction: &str, line: usize) -> FariResult<([Pos2; 4], Rect, Color32)> {
    let taille = vue.source.size();
    let mut echelle = match opt(o, &["echelle", "zoom"]) {
        Some(v @ Value::List(_)) => pt(v, fonction, line)?.to_vec2(),
        Some(v) => Vec2::splat(v.to_number().unwrap_or(1.0) as f32),
        None => Vec2::splat(1.0),
    };
    let largeur = opt(o, &["largeur", "l"]).and_then(Value::to_number).map(|x| x as f32);
    let hauteur = opt(o, &["hauteur", "h"]).and_then(Value::to_number).map(|x| x as f32);
    match (largeur, hauteur) {
        (Some(l), Some(h)) => echelle = Vec2::new(l / taille.x, h / taille.y),
        (Some(l), None) => echelle = Vec2::splat(l / taille.x),
        (None, Some(h)) => echelle = Vec2::splat(h / taille.y),
        _ => {}
    }
    // Origine : point de l'image placé en `p` et centre de rotation.
    let origine = match opt(o, &["origine", "pivot", "ancre"]) {
        None => Vec2::ZERO,
        Some(v @ Value::List(_)) => pt(v, fonction, line)?.to_vec2(),
        Some(v) => ancre(Some(v), fonction, line)? * taille,
    };
    let rotation = opt_nombre(o, &["rotation", "angle"], 0.0) as f32;
    let mut teinte = match opt(o, &["teinte", "couleur"]) {
        Some(c) => couleur::couleur(c, fonction, line)?,
        None => Color32::WHITE,
    };
    let opacite = opt_nombre(o, &["opacite", "alpha"], 1.0) as f32;
    teinte = couleur::avec_opacite(teinte, opacite);
    let local = Trans::translation(p.x, p.y).puis(Trans::rotation(rotation.to_radians())).puis(Trans::echelle(echelle.x, echelle.y));
    let coins = [Pos2::new(0.0, 0.0), Pos2::new(taille.x, 0.0), Pos2::new(taille.x, taille.y), Pos2::new(0.0, taille.y)]
        .map(|c| local.appliquer(c - origine));
    let mut uv = vue.uv();
    if opt_bool(o, &["miroir_x", "miroir", "retourner_x"], false) {
        uv = Rect::from_min_max(Pos2::new(uv.max.x, uv.min.y), Pos2::new(uv.min.x, uv.max.y));
    }
    if opt_bool(o, &["miroir_y", "retourner_y"], false) {
        uv = Rect::from_min_max(Pos2::new(uv.min.x, uv.max.y), Pos2::new(uv.max.x, uv.min.y));
    }
    Ok((coins, uv, teinte))
}

/// `dessiner_carte(tuiles, carte, x=0, y=0, options)` : carte de tuiles.
/// `carte` est une liste de lignes d'indices dans `tuiles` (1 = première
/// tuile, 0 ou nul = case vide). Seules les cases visibles sont dessinées.
fn dessiner_carte(args: &[Value], line: usize) -> FariResult<Value> {
    let nom = "dessiner_carte";
    let tuiles = match args.first() {
        Some(Value::List(l)) => l.0.verrou().iter().map(|t| images::vue(t, nom, line)).collect::<FariResult<Vec<_>>>()?,
        _ => return Err(FariError::at(format!("{nom}(tuiles, carte, x, y) : liste d'images (image_decouper) attendue."), line)),
    };
    let lignes: Vec<Vec<i64>> = match args.get(1) {
        Some(Value::List(l)) => l.0.verrou().iter().map(|ligne| match ligne {
            Value::List(c) => c.0.verrou().iter().map(|v| v.to_int().unwrap_or(0)).collect(),
            Value::Str(s) => s.chars().map(|ch| ch.to_digit(36).map(|d| d as i64).unwrap_or(0)).collect(),
            _ => Vec::new(),
        }).collect(),
        _ => return Err(FariError::at(format!("{nom} : carte (liste de lignes d'indices) attendue."), line)),
    };
    let origine = Pos2::new(nombre_ou(args, 2, 0.0) as f32, nombre_ou(args, 3, 0.0) as f32);
    let o = options(args, 4, nom, line)?;
    let Some(premiere) = tuiles.first() else { return Ok(Value::Null) };
    let k = opt_nombre(&o, &["echelle", "zoom"], 1.0) as f32;
    let case = match opt(&o, &["taille_case", "case"]) {
        Some(v @ Value::List(_)) => pt(v, nom, line)?.to_vec2(),
        Some(v) => Vec2::splat(v.to_number().unwrap_or(1.0) as f32),
        None => premiere.source.size() * k,
    };
    avec(|e| {
        let t = e.total();
        // Cases visibles : la zone de jeu ramenée dans le repère de la carte.
        let visibles = t.inverse().map(|inv| {
            let ecran = Rect::from_min_size(Pos2::ZERO, e.logique);
            let pts = [ecran.left_top(), ecran.right_top(), ecran.right_bottom(), ecran.left_bottom()].map(|p| inv.appliquer(p));
            let mut r = Rect::NOTHING;
            for p in pts {
                r.extend_with(p);
            }
            r
        });
        for (j, ligne) in lignes.iter().enumerate() {
            let y = origine.y + j as f32 * case.y;
            if let Some(v) = visibles {
                if y + case.y < v.min.y || y > v.max.y {
                    continue;
                }
            }
            for (i, &indice) in ligne.iter().enumerate() {
                if indice <= 0 {
                    continue;
                }
                let Some(tuile) = tuiles.get(indice as usize - 1) else { continue };
                let x = origine.x + i as f32 * case.x;
                if let Some(v) = visibles {
                    if x + case.x < v.min.x || x > v.max.x {
                        continue;
                    }
                }
                // Recouvrement d'un quart de pixel : pas de joints entre les tuiles.
                let r = Rect::from_min_size(Pos2::new(x, y), case).expand(0.125);
                let coins = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()].map(|p| t.appliquer(p));
                ajouter(e, Cmd::Image { id: tuile.id, coins, uv: tuile.uv(), teinte: Color32::WHITE });
            }
        }
    });
    Ok(Value::Null)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noms_uniques_et_dessins_connus() {
        let tous = noms();
        let mut vus = HashSet::new();
        for n in tous {
            assert!(vus.insert(*n), "nom en double : {n}");
        }
        for d in DESSINS {
            assert!(est_fonction(d), "DESSINS contient un nom inconnu : {d}");
        }
    }
}
