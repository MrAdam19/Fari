//! Partition : gravure en notation classique — portées, clés (sol, fa, ut,
//! percussions, octaviées), armures, chiffrages, têtes de notes, hampes,
//! crochets et ligatures, points, altérations (avec la règle de la mesure),
//! lignes supplémentaires, silences, liaisons de prolongation, nolets,
//! accords, voix multiples, batterie, articulations, points d'orgue, nuances,
//! paroles, symboles d'accords, tempo, numéros de mesure, piano sur deux
//! portées (accolade), coupe en systèmes justifiés.
//!
//! Sorties : fenêtre (défilement, zoom, écoute avec curseur), PNG, SVG.

use std::collections::{BTreeSet, HashMap};
use std::fmt::Write as _;
use std::sync::OnceLock;

use egui::{Color32, Pos2, Vec2};
use indexmap::IndexMap;
use num_traits::Zero;

use super::api::{opt, opt_bool, opt_nombre, options, premier_musical_ou_texte, verifier_options, Noms};
use super::ecriture::{self, Alterations, Element, Mesure, TeteBatterie};
use super::gamme::Gamme;
use super::hauteur::Hauteur;
use super::morceau::{self, Morceau, Piste, Temps};
use super::valeur::err;
use super::volume::{self, CurseurVolume};
use super::{Api, Quand};
use crate::error::FariResult;
use crate::interpreter::Interpreter;
use crate::jeu::dessin::{Cmd, Style};
use crate::value::{Value, Verrou};

pub(crate) const TABLE: &[(&[&str], Api, Quand)] = &[
    (&["partition", "afficher_partition", "voir_partition"], partition_f, Quand::Si(premier_musical_ou_texte)),
    (&["partition_svg"], partition_svg_f, Quand::Toujours),
];

// ─── Options ─────────────────────────────────────────────────────────────

#[derive(Clone, Debug)]
pub enum Choix {
    /// Numéro de la piste, à partir de 1 (comme `regler_piste`).
    Numero(usize),
    Nom(String),
}

#[derive(Clone, Debug)]
pub struct Options {
    /// Largeur de la page (pixels).
    pub largeur: f32,
    /// Écart entre deux lignes de la portée (pixels).
    pub interligne: f32,
    /// Agrandissement des images PNG (netteté).
    pub echelle: f32,
    /// `Some("")` : sans titre ; `None` : celui du morceau.
    pub titre: Option<String>,
    pub compositeur: Option<String>,
    pub pistes: Vec<Choix>,
    pub de: Option<usize>,
    pub jusqua: Option<usize>,
    pub numeros: bool,
    pub accords: bool,
    pub paroles: bool,
    pub nuances: bool,
    pub noms: Option<bool>,
    pub anglais: bool,
    pub couleur: Color32,
    pub fond: Color32,
    /// Piano sur deux portées : `None` = selon la tessiture.
    pub piano: Option<bool>,
    /// Hauteur d'une page (pixels) pour découper en pages ; `None` : une seule image.
    pub page: Option<f32>,
    /// Espacement horizontal (1 = normal).
    pub espacement: f32,
    /// Pièce d'une seule ligne : l'image s'arrête à la dernière barre
    /// (quand la largeur n'est pas imposée).
    pub ajuster: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            largeur: 1200.0,
            interligne: 10.0,
            echelle: 2.0,
            titre: None,
            compositeur: None,
            pistes: Vec::new(),
            de: None,
            jusqua: None,
            numeros: true,
            accords: true,
            paroles: true,
            nuances: true,
            noms: None,
            anglais: false,
            couleur: Color32::from_rgb(20, 20, 20),
            fond: Color32::WHITE,
            piano: None,
            page: None,
            espacement: 1.0,
            ajuster: true,
        }
    }
}

/// Options de gravure, lues par `Options::depuis`.
pub(crate) const OPTIONS: Noms = &[
    &["titre"], &["compositeur", "auteur"], &["pistes", "piste"], &["mesures"], &["de", "depuis"], &["jusqua", "fin"],
    &["largeur", "width"], &["echelle", "zoom"], &["espacement"], &["interligne", "taille"], &["piano", "deux_portees"],
    &["accords", "grille"], &["paroles"], &["nuances"], &["numeros", "numeros_mesures"], &["noms", "noms_pistes"],
    &["anglais", "notation_anglaise"], &["couleur"], &["fond"], &["page", "pages"],
];

impl Options {
    pub fn depuis(o: &IndexMap<String, Value>) -> Options {
        let mut r = Options::default();
        r.largeur = opt_nombre(o, &["largeur", "width"], r.largeur as f64).clamp(200.0, 16000.0) as f32;
        r.ajuster = opt(o, &["largeur", "width", "page"]).is_none();
        r.interligne = opt_nombre(o, &["interligne", "taille"], r.interligne as f64).clamp(3.0, 80.0) as f32;
        r.echelle = opt_nombre(o, &["echelle", "zoom"], r.echelle as f64).clamp(0.25, 8.0) as f32;
        r.espacement = opt_nombre(o, &["espacement"], 1.0).clamp(0.3, 5.0) as f32;
        match opt(o, &["titre"]) {
            Some(Value::Bool(false)) | Some(Value::Null) => r.titre = Some(String::new()),
            Some(Value::Str(s)) => r.titre = Some(s.clone()),
            _ => {}
        }
        match opt(o, &["compositeur", "auteur"]) {
            Some(Value::Bool(false)) => r.compositeur = Some(String::new()),
            Some(Value::Str(s)) => r.compositeur = Some(s.clone()),
            _ => {}
        }
        let choix = |v: &Value| -> Option<Choix> {
            match v {
                Value::Str(s) => Some(Choix::Nom(s.clone())),
                autre => autre.to_int().filter(|i| *i >= 0).map(|i| Choix::Numero(i as usize)),
            }
        };
        match opt(o, &["pistes", "piste"]) {
            Some(Value::List(l)) => r.pistes = l.0.verrou().iter().filter_map(choix).collect(),
            Some(v) => r.pistes = choix(v).into_iter().collect(),
            None => {}
        }
        match opt(o, &["mesures"]) {
            Some(Value::List(l)) => {
                let l = l.0.verrou();
                r.de = l.first().and_then(Value::to_int).map(|x| x.max(0) as usize);
                r.jusqua = l.get(1).and_then(Value::to_int).map(|x| x.max(0) as usize);
            }
            Some(v) => {
                if let Some(x) = v.to_int() {
                    r.de = Some(x.max(0) as usize);
                    r.jusqua = r.de;
                }
            }
            None => {}
        }
        if let Some(x) = opt(o, &["de", "depuis"]).and_then(Value::to_int) {
            r.de = Some(x.max(0) as usize);
        }
        if let Some(x) = opt(o, &["jusqua", "fin"]).and_then(Value::to_int) {
            r.jusqua = Some(x.max(0) as usize);
        }
        r.numeros = opt_bool(o, &["numeros", "numeros_mesures"], true);
        r.accords = opt_bool(o, &["accords", "grille"], true);
        r.paroles = opt_bool(o, &["paroles"], true);
        r.nuances = opt_bool(o, &["nuances"], true);
        r.anglais = opt_bool(o, &["anglais", "notation_anglaise"], false);
        if let Some(v) = opt(o, &["noms", "noms_pistes"]) {
            r.noms = Some(v.is_truthy());
        }
        if let Some(v) = opt(o, &["piano", "deux_portees"]) {
            r.piano = Some(v.is_truthy());
        }
        if let Some(c) = opt(o, &["couleur"]).and_then(|v| crate::jeu::couleur::couleur(v, "partition", 0).ok()) {
            r.couleur = c;
        }
        if let Some(c) = opt(o, &["fond"]).and_then(|v| crate::jeu::couleur::couleur(v, "partition", 0).ok()) {
            r.fond = c;
        }
        match opt(o, &["page", "pages"]) {
            Some(Value::Bool(true)) => r.page = Some(r.largeur * std::f32::consts::SQRT_2),
            Some(Value::Str(s)) => {
                let s = s.to_lowercase();
                r.page = Some(r.largeur * if s.contains("lettre") || s.contains("letter") { 1.294 } else { std::f32::consts::SQRT_2 });
            }
            Some(v) => r.page = v.to_number().filter(|x| *x > 100.0).map(|x| x as f32),
            None => {}
        }
        r
    }
}

// ─── Primitives de dessin ────────────────────────────────────────────────

#[derive(Clone, Debug)]
pub enum Prim {
    /// Surface pleine : contours (règle « non nul » en SVG) et triangles.
    Forme { contours: Vec<Vec<Pos2>>, triangles: Vec<Pos2>, couleur: Color32 },
    Ligne { a: Pos2, b: Pos2, ep: f32, couleur: Color32 },
    Texte { p: Pos2, texte: String, taille: f32, couleur: Color32, ancre: Vec2, gras: bool, italique: bool },
}

impl Prim {
    fn decaler(&mut self, d: Vec2) {
        match self {
            Prim::Forme { contours, triangles, .. } => {
                for c in contours.iter_mut() {
                    for p in c.iter_mut() {
                        *p += d;
                    }
                }
                for p in triangles.iter_mut() {
                    *p += d;
                }
            }
            Prim::Ligne { a, b, .. } => {
                *a += d;
                *b += d;
            }
            Prim::Texte { p, .. } => *p += d,
        }
    }

    fn etendue_y(&self) -> (f32, f32) {
        match self {
            Prim::Forme { contours, .. } => {
                let mut a = f32::INFINITY;
                let mut b = f32::NEG_INFINITY;
                for p in contours.iter().flatten() {
                    a = a.min(p.y);
                    b = b.max(p.y);
                }
                (a, b)
            }
            Prim::Ligne { a, b, ep, .. } => (a.y.min(b.y) - ep / 2.0, a.y.max(b.y) + ep / 2.0),
            Prim::Texte { p, taille, ancre, .. } => {
                let h = taille * 1.1;
                (p.y - ancre.y * h, p.y + (1.0 - ancre.y) * h)
            }
        }
    }
}

/// Point d'un tracé à épaisseur variable : (x, y, demi-épaisseur), en interlignes.
type P3 = (f32, f32, f32);

#[derive(Clone, Debug)]
struct Trace(Vec<P3>);

impl Trace {
    fn de(x: f32, y: f32, w: f32) -> Trace {
        Trace(vec![(x, y, w)])
    }
    /// Courbe de Bézier cubique jusqu'à `p` ; l'épaisseur varie en douceur.
    fn c(mut self, c1: (f32, f32), c2: (f32, f32), p: P3) -> Trace {
        let p0 = *self.0.last().expect("tracé");
        let n = 16;
        for i in 1..=n {
            let t = i as f32 / n as f32;
            let u = 1.0 - t;
            let x = u * u * u * p0.0 + 3.0 * u * u * t * c1.0 + 3.0 * u * t * t * c2.0 + t * t * t * p.0;
            let y = u * u * u * p0.1 + 3.0 * u * u * t * c1.1 + 3.0 * u * t * t * c2.1 + t * t * t * p.1;
            let s = t * t * (3.0 - 2.0 * t);
            self.0.push((x, y, p0.2 + (p.2 - p0.2) * s));
        }
        self
    }
    /// Segment droit jusqu'à `p`.
    fn l(mut self, p: P3) -> Trace {
        let p0 = *self.0.last().expect("tracé");
        for i in 1..=4 {
            let t = i as f32 / 4.0;
            self.0.push((p0.0 + (p.0 - p0.0) * t, p0.1 + (p.1 - p0.1) * t, p0.2 + (p.2 - p0.2) * t));
        }
        self
    }
}

/// Glyphe : tracés, disques (x, y, rayon) et polygones convexes, en interlignes.
#[derive(Clone, Debug, Default)]
struct Glyphe {
    traces: Vec<Trace>,
    disques: Vec<(f32, f32, f32)>,
    polys: Vec<Vec<(f32, f32)>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum G {
    CleSol,
    CleFa,
    CleUt,
    ClePercussion,
    Diese,
    Bemol,
    Becarre,
    DoubleDiese,
    Crochet,
    SoupirNoire,
    PointOrgue,
    Accent,
}

fn rect_g(x0: f32, y0: f32, x1: f32, y1: f32) -> Vec<(f32, f32)> {
    vec![(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
}

fn construire(g: G) -> Glyphe {
    let mut r = Glyphe::default();
    match g {
        G::CleSol => {
            // Origine : centre de la spirale, sur la ligne de sol.
            r.traces.push(
                Trace::de(0.30, -0.02, 0.025)
                    .c((0.36, -0.42), (0.12, -0.62), (-0.10, -0.60, 0.06))
                    .c((-0.42, -0.58), (-0.72, -0.30), (-0.72, 0.10, 0.15))
                    .c((-0.72, 0.58), (-0.36, 0.96), (0.08, 0.96, 0.07))
                    .c((0.55, 0.96), (0.92, 0.58), (0.92, 0.04, 0.14))
                    .c((0.92, -0.52), (0.62, -0.95), (0.25, -1.30, 0.11))
                    .c((-0.15, -1.68), (-0.48, -2.05), (-0.48, -2.75, 0.13))
                    .c((-0.48, -3.55), (0.05, -4.20), (0.42, -4.50, 0.05))
                    .c((0.62, -4.62), (0.78, -4.35), (0.74, -3.95, 0.06))
                    .c((0.70, -3.45), (0.28, -3.05), (0.02, -2.55, 0.10))
                    .c((-0.12, -2.25), (0.05, -1.20), (0.16, -0.20, 0.10))
                    .c((0.28, 0.90), (0.42, 1.85), (0.40, 2.30, 0.08))
                    .c((0.38, 2.75), (0.05, 2.95), (-0.25, 2.85, 0.05))
                    .c((-0.48, 2.78), (-0.58, 2.55), (-0.52, 2.35, 0.04)),
            );
            r.disques.push((-0.24, 2.36, 0.33));
        }
        G::CleFa => {
            // Origine : à gauche, sur la ligne de fa.
            r.disques.push((0.36, 0.05, 0.36));
            r.traces.push(
                Trace::de(0.06, -0.05, 0.06)
                    .c((0.02, -0.70), (0.45, -1.05), (1.0, -1.05, 0.07))
                    .c((1.62, -1.05), (2.05, -0.62), (2.05, 0.02, 0.27))
                    .c((2.05, 1.15), (1.20, 2.15), (0.12, 2.75, 0.02)),
            );
            r.disques.push((2.62, -0.5, 0.17));
            r.disques.push((2.62, 0.5, 0.17));
        }
        G::CleUt => {
            // Origine : à gauche, sur la ligne d'ut.
            r.polys.push(rect_g(0.0, -2.0, 0.52, 2.0));
            r.polys.push(rect_g(0.72, -2.0, 0.86, 2.0));
            for s in [-1.0f32, 1.0] {
                r.traces.push(
                    Trace::de(0.86, 0.0, 0.03)
                        .l((1.18, -0.62 * s, 0.05))
                        .c((1.75, -0.55 * s), (2.08, -s), (2.08, -1.42 * s, 0.17))
                        .c((2.08, -1.92 * s), (1.65, -2.05 * s), (1.32, -1.88 * s, 0.05)),
                );
                r.disques.push((1.45, -1.62 * s, 0.27));
            }
        }
        G::ClePercussion => {
            r.polys.push(rect_g(0.0, -1.0, 0.36, 1.0));
            r.polys.push(rect_g(0.8, -1.0, 1.16, 1.0));
        }
        G::Diese => {
            r.polys.push(rect_g(-0.27, -1.22, -0.17, 1.48));
            r.polys.push(rect_g(0.17, -1.48, 0.27, 1.22));
            for y in [-0.42f32, 0.42] {
                r.polys.push(vec![(-0.52, y + 0.07), (0.52, y - 0.17), (0.52, y + 0.07), (-0.52, y + 0.31)]);
            }
        }
        G::Bemol => {
            r.polys.push(rect_g(-0.38, -1.78, -0.27, 0.58));
            r.traces.push(
                Trace::de(-0.31, 0.12, 0.035)
                    .c((-0.05, -0.38), (0.48, -0.55), (0.50, -0.12, 0.10))
                    .c((0.52, 0.12), (0.30, 0.30), (0.08, 0.42, 0.10))
                    .c((-0.08, 0.50), (-0.20, 0.55), (-0.31, 0.58, 0.035)),
            );
        }
        G::Becarre => {
            r.polys.push(rect_g(-0.32, -1.40, -0.21, 0.62));
            r.polys.push(rect_g(0.21, -0.62, 0.32, 1.40));
            for y in [-0.42f32, 0.30] {
                r.polys.push(vec![(-0.32, y + 0.02), (0.32, y - 0.16), (0.32, y + 0.12), (-0.32, y + 0.30)]);
            }
        }
        G::DoubleDiese => {
            r.traces.push(Trace::de(-0.38, -0.38, 0.08).l((0.38, 0.38, 0.08)));
            r.traces.push(Trace::de(-0.38, 0.38, 0.08).l((0.38, -0.38, 0.08)));
            for (x, y) in [(-0.38f32, -0.38f32), (0.38, 0.38), (-0.38, 0.38), (0.38, -0.38)] {
                r.polys.push(rect_g(x - 0.13, y - 0.13, x + 0.13, y + 0.13));
            }
        }
        G::Crochet => {
            // Hampe vers le haut ; origine : bout de la hampe (bord gauche).
            r.traces.push(
                Trace::de(0.10, 0.12, 0.12)
                    .c((0.16, 0.85), (1.22, 1.10), (1.04, 2.30, 0.09))
                    .c((0.98, 2.70), (0.86, 2.95), (0.68, 3.15, 0.02)),
            );
        }
        G::SoupirNoire => {
            // Soupir ; origine : ligne du milieu.
            r.traces.push(
                Trace::de(-0.12, -1.50, 0.04)
                    .l((0.36, -0.92, 0.07))
                    .c((0.20, -0.70), (0.02, -0.52), (0.02, -0.52, 0.24))
                    .c((-0.10, -0.38), (-0.28, -0.22), (-0.24, -0.12, 0.07))
                    .l((0.30, 0.46, 0.06))
                    .c((-0.10, 0.30), (-0.42, 0.52), (-0.16, 0.98, 0.13))
                    .c((-0.06, 1.14), (0.04, 1.26), (0.10, 1.32, 0.03)),
            );
        }
        G::PointOrgue => {
            // Origine : base de l'arc (au milieu).
            r.traces.push(
                Trace::de(-0.98, 0.0, 0.03)
                    .c((-0.98, -0.52), (-0.55, -0.92), (0.0, -0.92, 0.13))
                    .c((0.55, -0.92), (0.98, -0.52), (0.98, 0.0, 0.03)),
            );
            r.disques.push((0.0, -0.18, 0.17));
        }
        G::Accent => {
            r.traces.push(Trace::de(-0.6, -0.34, 0.055).l((0.6, 0.0, 0.07)));
            r.traces.push(Trace::de(0.6, 0.0, 0.07).l((-0.6, 0.34, 0.055)));
        }
    }
    r
}

fn glyphe(g: G) -> &'static Glyphe {
    static TOUS: OnceLock<Vec<(G, Glyphe)>> = OnceLock::new();
    let tous = TOUS.get_or_init(|| {
        [G::CleSol, G::CleFa, G::CleUt, G::ClePercussion, G::Diese, G::Bemol, G::Becarre, G::DoubleDiese, G::Crochet, G::SoupirNoire, G::PointOrgue, G::Accent]
            .into_iter()
            .map(|g| (g, construire(g)))
            .collect()
    });
    &tous.iter().find(|(x, _)| *x == g).expect("glyphe").1
}

/// Silence à crochets (1 : demi-soupir, 2 : quart de soupir…) ; origine : ligne du milieu.
fn silence_crochets(n: u8) -> Glyphe {
    let mut r = Glyphe::default();
    let n = n.clamp(1, 5) as f32;
    // Hampe oblique, du haut (droite) vers le bas (gauche).
    let haut = (0.42 + 0.12 * (n - 1.0), -0.80 - 0.5 * (n - 1.0) + 0.5 * (n - 1.0).min(1.0));
    let dir = (-0.26f32, 1.0f32);
    let long = 1.85 + (n - 1.0) * 0.95;
    r.traces.push(Trace::de(haut.0, haut.1, 0.055).l((haut.0 + dir.0 * long, haut.1 + dir.1 * long, 0.06)));
    for i in 0..n as usize {
        let k = i as f32 * 0.98;
        let a = (haut.0 + dir.0 * k, haut.1 + dir.1 * k);
        let boule = (a.0 - 0.78, a.1 + 0.12);
        r.disques.push((boule.0, boule.1, 0.2));
        r.traces.push(Trace::de(boule.0, boule.1 + 0.05, 0.06).c((boule.0 + 0.25, boule.1 + 0.32), (a.0 - 0.25, a.1 + 0.22), (a.0, a.1, 0.05)));
    }
    r
}

// ─── Graveur ─────────────────────────────────────────────────────────────

struct Graveur {
    sp: f32,
    c: Color32,
    prims: Vec<Prim>,
    haut: f32,
    bas: f32,
}

fn ellipse_pts(c: Pos2, rx: f32, ry: f32, angle: f32, n: usize) -> Vec<Pos2> {
    // Échantillonnage par angle polaire (anneaux bien appariés).
    let (s, co) = angle.sin_cos();
    (0..n)
        .map(|i| {
            let a = std::f32::consts::TAU * i as f32 / n as f32;
            let (sa, ca) = (a - angle).sin_cos();
            let r = 1.0 / ((ca / rx).powi(2) + (sa / ry).powi(2)).sqrt();
            let (x, y) = (r * ca, r * sa);
            Pos2::new(c.x + x * co - y * s, c.y + x * s + y * co)
        })
        .collect()
}

impl Graveur {
    fn new(sp: f32, c: Color32) -> Graveur {
        Graveur { sp, c, prims: Vec::new(), haut: f32::INFINITY, bas: f32::NEG_INFINITY }
    }

    fn pousser(&mut self, p: Prim) {
        let (a, b) = p.etendue_y();
        if a.is_finite() && b.is_finite() {
            self.haut = self.haut.min(a);
            self.bas = self.bas.max(b);
        }
        self.prims.push(p);
    }

    fn absorber(&mut self, autre: Graveur, d: Vec2) {
        for mut p in autre.prims {
            p.decaler(d);
            self.pousser(p);
        }
    }

    /// Trait d'épaisseur `ep` (en interlignes).
    fn ligne(&mut self, a: Pos2, b: Pos2, ep: f32) {
        self.pousser(Prim::Ligne { a, b, ep: ep * self.sp, couleur: self.c });
    }

    fn convexe(&mut self, pts: Vec<Pos2>) {
        if pts.len() < 3 {
            return;
        }
        let mut tri = Vec::with_capacity((pts.len() - 2) * 3);
        for i in 1..pts.len() - 1 {
            tri.extend([pts[0], pts[i], pts[i + 1]]);
        }
        self.pousser(Prim::Forme { contours: vec![pts], triangles: tri, couleur: self.c });
    }

    fn rect(&mut self, x0: f32, y0: f32, x1: f32, y1: f32) {
        self.convexe(vec![Pos2::new(x0, y0), Pos2::new(x1, y0), Pos2::new(x1, y1), Pos2::new(x0, y1)]);
    }

    fn disque(&mut self, c: Pos2, r: f32) {
        self.convexe(ellipse_pts(c, r, r, 0.0, 20));
    }

    /// Ellipse pleine, ou anneau si `trou` (rx, ry, angle).
    fn ellipse(&mut self, c: Pos2, rx: f32, ry: f32, angle: f32, trou: Option<(f32, f32, f32)>) {
        let n = 28;
        let ext = ellipse_pts(c, rx, ry, angle, n);
        match trou {
            None => self.convexe(ext),
            Some((ix, iy, ia)) => {
                let int = ellipse_pts(c, ix, iy, ia, n);
                let mut tri = Vec::with_capacity(n * 6);
                for i in 0..n {
                    let j = (i + 1) % n;
                    tri.extend([ext[i], ext[j], int[j], ext[i], int[j], int[i]]);
                }
                let mut inv = int.clone();
                inv.reverse();
                self.pousser(Prim::Forme { contours: vec![ext, inv], triangles: tri, couleur: self.c });
            }
        }
    }

    /// Tracé à épaisseur variable, en pixels (x, y, demi-épaisseur).
    fn tracer_px(&mut self, pts: &[(Pos2, f32)]) {
        let n = pts.len();
        if n < 2 {
            return;
        }
        let mut gauche = Vec::with_capacity(n);
        let mut droite = Vec::with_capacity(n);
        let mut normale_prec = Vec2::new(0.0, -1.0);
        for i in 0..n {
            let a = pts[i.saturating_sub(1)].0;
            let b = pts[(i + 1).min(n - 1)].0;
            let t = b - a;
            let normale = if t.length() > 1e-6 { Vec2::new(-t.y, t.x) / t.length() } else { normale_prec };
            normale_prec = normale;
            let (p, w) = pts[i];
            gauche.push(p + normale * w);
            droite.push(p - normale * w);
        }
        let mut tri = Vec::with_capacity((n - 1) * 6);
        for i in 0..n - 1 {
            tri.extend([gauche[i], droite[i], gauche[i + 1], droite[i], droite[i + 1], gauche[i + 1]]);
        }
        let mut contour = gauche;
        contour.extend(droite.into_iter().rev());
        self.pousser(Prim::Forme { contours: vec![contour], triangles: tri, couleur: self.c });
    }

    /// Dessine un glyphe à `o`, agrandi de `k`, retourné verticalement si `miroir`.
    fn glyphe_de(&mut self, g: &Glyphe, o: Pos2, k: f32, miroir: bool) {
        let s = self.sp * k;
        let sy = if miroir { -s } else { s };
        for t in &g.traces {
            let pts: Vec<(Pos2, f32)> = t.0.iter().map(|&(x, y, w)| (Pos2::new(o.x + x * s, o.y + y * sy), w * s)).collect();
            self.tracer_px(&pts);
        }
        for &(x, y, r) in &g.disques {
            self.disque(Pos2::new(o.x + x * s, o.y + y * sy), r * s);
        }
        for p in &g.polys {
            let mut pts: Vec<Pos2> = p.iter().map(|&(x, y)| Pos2::new(o.x + x * s, o.y + y * sy)).collect();
            if miroir {
                pts.reverse();
            }
            self.convexe(pts);
        }
    }

    fn glyphe(&mut self, g: G, o: Pos2, k: f32, miroir: bool) {
        self.glyphe_de(glyphe(g), o, k, miroir);
    }

    #[allow(clippy::too_many_arguments)]
    fn texte(&mut self, p: Pos2, texte: impl Into<String>, taille: f32, ancre: Vec2, gras: bool, italique: bool) {
        let texte = texte.into();
        if texte.is_empty() {
            return;
        }
        self.pousser(Prim::Texte { p, texte, taille: taille * self.sp, couleur: self.c, ancre, gras, italique });
    }

    /// Liaison (courbe en croissant) de `x1` à `x2` à hauteur `y` ; `sens` 1 : vers le bas.
    fn liaison(&mut self, x1: f32, x2: f32, y: f32, sens: f32) {
        let sp = self.sp;
        let l = (x2 - x1).max(0.5 * sp);
        let h = (0.32 * sp + 0.06 * l).min(0.95 * sp);
        let ep = 0.17 * sp;
        let n = 20;
        let point = |t: f32, hh: f32| {
            // Cubique symétrique : poignées au quart et aux trois quarts.
            let u = 1.0 - t;
            let c = hh / 0.75;
            let x = x1 + l * (3.0 * u * u * t * 0.22 + 3.0 * u * t * t * 0.78 + t * t * t);
            let yy = y + sens * (3.0 * u * u * t * c + 3.0 * u * t * t * c);
            Pos2::new(x, yy)
        };
        let ext: Vec<Pos2> = (0..=n).map(|i| point(i as f32 / n as f32, h)).collect();
        let int: Vec<Pos2> = (0..=n).map(|i| point(i as f32 / n as f32, h - ep)).collect();
        let mut tri = Vec::with_capacity(n * 6);
        for i in 0..n {
            tri.extend([ext[i], ext[i + 1], int[i + 1], ext[i], int[i + 1], int[i]]);
        }
        let mut contour = ext;
        contour.extend(int.into_iter().rev());
        self.pousser(Prim::Forme { contours: vec![contour], triangles: tri, couleur: self.c });
    }
}

/// Largeur approchée d'un texte (pixels) : sans les métriques de la police.
fn largeur_texte(s: &str, taille: f32) -> f32 {
    s.chars()
        .map(|c| match c {
            'i' | 'l' | 'j' | '\'' | '.' | ',' | ':' | ';' | '!' | '|' | 'I' | 'f' | 't' | 'r' => 0.32,
            'm' | 'w' | 'M' | 'W' => 0.85,
            c if c.is_uppercase() => 0.68,
            c if c.is_ascii_digit() => 0.56,
            ' ' => 0.3,
            _ => 0.54,
        })
        .sum::<f32>()
        * taille
}

// ─── Portées ─────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cle {
    Sol,
    Sol8,
    Fa,
    Fa8,
    Ut3,
    Ut4,
    Percussion,
}

impl Cle {
    /// Note de la ligne du bas (rang diatonique : octave × 7 + lettre).
    fn bas(self) -> i32 {
        match self {
            Cle::Sol | Cle::Percussion => 30,
            Cle::Sol8 => 23,
            Cle::Fa => 18,
            Cle::Fa8 => 11,
            Cle::Ut3 => 24,
            Cle::Ut4 => 22,
        }
    }

    fn depuis_nom(s: &str) -> Option<Cle> {
        Some(match crate::jeu::couleur::normaliser_nom(s).as_str() {
            "sol" | "g" | "treble" | "violon" => Cle::Sol,
            "sol8" | "g8" | "guitare" | "sol_8" => Cle::Sol8,
            "fa" | "f" | "bass" | "basse" | "fa4" => Cle::Fa,
            "fa8" | "fa_8" | "f8" => Cle::Fa8,
            "ut3" | "ut" | "alto" | "c" | "do" => Cle::Ut3,
            "ut4" | "tenor" | "c4" => Cle::Ut4,
            "percussion" | "batterie" | "percussions" => Cle::Percussion,
            _ => return None,
        })
    }

    fn largeur(self) -> f32 {
        match self {
            Cle::Sol | Cle::Sol8 => 1.95,
            Cle::Fa | Cle::Fa8 => 2.85,
            Cle::Ut3 | Cle::Ut4 => 2.15,
            Cle::Percussion => 1.2,
        }
    }
}

fn mediane(p: &Piste) -> Option<i32> {
    let mut v: Vec<i32> = p.evenements.iter().map(|e| e.note.midi()).collect();
    if v.is_empty() {
        return None;
    }
    v.sort_unstable();
    Some(v[v.len() / 2])
}

fn cle_pour(p: &Piste) -> Cle {
    if let Some(c) = p.cle.as_deref().and_then(Cle::depuis_nom) {
        return c;
    }
    if p.percussion() {
        return Cle::Percussion;
    }
    let med = mediane(p).unwrap_or(67);
    match p.instrument.programme {
        24..=31 => return if med >= 62 { Cle::Sol } else { Cle::Sol8 },
        32..=39 | 43 => return if med < 45 { Cle::Fa8 } else { Cle::Fa },
        41 if (48..67).contains(&med) => return Cle::Ut3,
        42 | 57 | 58 | 70 if med < 62 => return Cle::Fa,
        _ => {}
    }
    if med < 41 {
        Cle::Fa8
    } else if med < 57 {
        Cle::Fa
    } else {
        Cle::Sol
    }
}

/// Note de partage main droite / main gauche : le plus grand vide de
/// hauteurs autour du do central (sinon le do central).
fn partage_piano(p: &Piste) -> i32 {
    let mut v: Vec<i32> = p.evenements.iter().map(|e| e.note.midi()).collect();
    v.sort_unstable();
    v.dedup();
    let mut meilleur = (2, 0, 60);
    for s in 48..=72 {
        let dessous = v.iter().rev().find(|x| **x < s);
        let dessus = v.iter().find(|x| **x >= s);
        if let (Some(a), Some(b)) = (dessous, dessus) {
            let ecart = b - a;
            let cle = (ecart, -(s - 60).abs(), s);
            if (cle.0, cle.1) > (meilleur.0, meilleur.1) {
                meilleur = cle;
            }
        }
    }
    meilleur.2
}

/// Piano écrit en plusieurs voix (`//`) : les voix de la main droite et
/// celles de la main gauche, d'après leur hauteur médiane — si les deux
/// mains en ont.
fn voix_par_main(p: &Piste) -> Option<(Vec<u8>, Vec<u8>)> {
    let mut voix: Vec<u8> = p.evenements.iter().map(|e| e.voix).collect();
    voix.sort_unstable();
    voix.dedup();
    if voix.len() < 2 {
        return None;
    }
    let mediane = |v: u8| {
        let mut h: Vec<i32> = p.evenements.iter().filter(|e| e.voix == v).map(|e| e.note.midi()).collect();
        h.sort_unstable();
        h[h.len() / 2]
    };
    let haute = voix.iter().copied().max_by_key(|v| mediane(*v))?;
    let (droite, gauche): (Vec<u8>, Vec<u8>) = voix.iter().partition(|v| **v == haute || mediane(**v) >= 60);
    (!gauche.is_empty()).then_some((droite, gauche))
}

fn en_deux_portees(p: &Piste, force: Option<bool>) -> bool {
    if p.percussion() || p.cle.is_some() || p.evenements.is_empty() {
        return false;
    }
    let clavier = matches!(p.instrument.programme, 0..=7 | 16..=23) || p.nom.to_lowercase().contains("piano");
    if let Some(f) = force {
        return f && clavier;
    }
    if !clavier {
        return false;
    }
    if voix_par_main(p).is_some() {
        return true;
    }
    let n = p.evenements.len();
    let coupe = partage_piano(p);
    let bas = p.evenements.iter().filter(|e| e.note.midi() < coupe).count();
    let min = p.evenements.iter().map(|e| e.note.midi()).min().unwrap_or(60);
    let max = p.evenements.iter().map(|e| e.note.midi()).max().unwrap_or(60);
    bas * 6 >= n && (n - bas) * 6 >= n && min < 53 && max > 67
}

struct Portee {
    nom: String,
    cle: Cle,
    tonalite: Option<Gamme>,
    mesures: Vec<Mesure>,
    /// Accolade (piano) : numéro du groupe.
    groupe: Option<usize>,
    /// Premier des deux (porte le nom du groupe).
    tete_groupe: bool,
}

impl Portee {
    fn percussion(&self) -> bool {
        self.cle == Cle::Percussion
    }
}

/// Batterie telle qu'on l'écrit : chaque coup dure jusqu'au suivant (une
/// noire au plus), les coups simultanés forment des accords.
fn batterie_ecrite(p: &Piste, fin: Temps) -> Piste {
    let mut q = p.clone();
    let mut debuts: Vec<Temps> = q.evenements.iter().map(|e| e.debut).collect();
    debuts.sort();
    debuts.dedup();
    for e in &mut q.evenements {
        let i = debuts.partition_point(|t| *t <= e.debut);
        let suivant = debuts.get(i).copied().unwrap_or(fin.max(e.fin()));
        e.duree = (suivant - e.debut).min(Temps::from_integer(1)).max(e.duree.min(Temps::from_integer(1)));
    }
    q
}

/// Morceau vu par la partition : pistes choisies, piano sur deux portées.
/// Portée à graver : (nom de la piste, clé, groupe de piano, main droite).
type InfoPortee = (String, Cle, Option<usize>, bool);

fn preparer(m: &Morceau, o: &Options) -> (Morceau, Vec<InfoPortee>) {
    let mut vue = m.clone();
    vue.pistes.clear();
    let choisies: Vec<&Piste> = if o.pistes.is_empty() {
        m.pistes.iter().filter(|p| !p.muette || m.pistes.iter().all(|q| q.muette)).collect()
    } else {
        let mut v = Vec::new();
        for c in &o.pistes {
            let p = match c {
                Choix::Numero(i) => i.checked_sub(1).and_then(|i| m.pistes.get(i)),
                Choix::Nom(n) => {
                    let n = crate::jeu::couleur::normaliser_nom(n);
                    m.pistes.iter().find(|p| crate::jeu::couleur::normaliser_nom(&p.nom) == n || crate::jeu::couleur::normaliser_nom(&p.instrument.nom) == n)
                }
            };
            if let Some(p) = p {
                v.push(p);
            }
        }
        v
    };
    let mut infos = Vec::new();
    let mut groupe = 0;
    for p in choisies {
        if en_deux_portees(p, o.piano) {
            let mut haut = p.clone();
            let mut bas = p.clone();
            if let Some((droite, gauche)) = voix_par_main(p) {
                // Chaque main garde ses voix, renumérotées depuis 0.
                let garder = |piste: &mut Piste, voix: &[u8]| {
                    piste.evenements.retain(|e| voix.contains(&e.voix));
                    for e in &mut piste.evenements {
                        e.voix = voix.iter().position(|v| *v == e.voix).unwrap_or(0) as u8;
                    }
                };
                garder(&mut haut, &droite);
                garder(&mut bas, &gauche);
            } else {
                let coupe = partage_piano(p);
                haut.evenements.retain(|e| e.note.midi() >= coupe);
                bas.evenements.retain(|e| e.note.midi() < coupe);
            }
            bas.accords.clear();
            for e in &mut bas.evenements {
                e.parole = None;
            }
            vue.pistes.push(haut);
            infos.push((p.nom.clone(), Cle::Sol, Some(groupe), true));
            vue.pistes.push(bas);
            infos.push((p.nom.clone(), Cle::Fa, Some(groupe), false));
            groupe += 1;
        } else if p.percussion() {
            infos.push((p.nom.clone(), cle_pour(p), None, false));
            vue.pistes.push(batterie_ecrite(p, m.fin()));
        } else {
            infos.push((p.nom.clone(), cle_pour(p), None, false));
            vue.pistes.push(p.clone());
        }
    }
    (vue, infos)
}

// ─── Disposition horizontale ─────────────────────────────────────────────

#[derive(Clone, Debug)]
struct Colonne {
    t: Temps,
    gauche: f32,
    avance: f32,
}

#[derive(Clone, Debug)]
struct Disposition {
    colonnes: Vec<Colonne>,
    /// Place d'un changement de chiffrage en début de mesure.
    chiffrage: f32,
}

impl Disposition {
    fn fixe(&self, sp: f32, avec_chiffrage: bool) -> f32 {
        1.1 * sp + if avec_chiffrage { self.chiffrage } else { 0.0 } + self.colonnes.iter().map(|c| c.gauche).sum::<f32>()
    }
    fn elastique(&self) -> f32 {
        self.colonnes.iter().map(|c| c.avance).sum()
    }
}

/// Espace idéal après une note de durée `d` (en noires), en interlignes.
fn espace(d: Temps) -> f32 {
    let d = morceau::reel(d).max(1.0 / 64.0) as f32;
    1.15 * (1.0 + 1.35 * (1.0 + 2.0 * d).log2())
}

/// Colonnes d'altérations nécessaires (empilement sans chevauchement).
fn colonnes_alterations(pas: &[(i32, Option<i8>)]) -> Vec<usize> {
    // Du haut vers le bas ; première colonne libre (une sixte d'écart).
    let mut ordre: Vec<usize> = (0..pas.len()).collect();
    ordre.sort_by(|a, b| pas[*b].0.cmp(&pas[*a].0));
    let mut colonnes: Vec<Vec<i32>> = Vec::new();
    let mut res = vec![0usize; pas.len()];
    for i in ordre {
        if pas[i].1.is_none() {
            continue;
        }
        let p = pas[i].0;
        let c = colonnes.iter().position(|col| col.iter().all(|q| (q - p).abs() >= 6)).unwrap_or(colonnes.len());
        if c == colonnes.len() {
            colonnes.push(Vec::new());
        }
        colonnes[c].push(p);
        res[i] = c;
    }
    res
}

// ─── Composition ─────────────────────────────────────────────────────────

/// Bloc vertical de la partition (titre, système).
#[derive(Clone, Debug)]
pub struct Bloc {
    pub y0: f32,
    pub y1: f32,
    pub prims: Vec<Prim>,
}

/// Repère pour le curseur d'écoute : une mesure dans un système.
#[derive(Clone, Debug)]
struct Repere {
    debut: Temps,
    fin: Temps,
    x0: f32,
    x1: f32,
    colonnes: Vec<(Temps, f32)>,
    y0: f32,
    y1: f32,
}

pub struct Composition {
    pub largeur: f32,
    pub hauteur: f32,
    pub blocs: Vec<Bloc>,
    reperes: Vec<Repere>,
}

struct Systeme {
    mesures: std::ops::Range<usize>,
    premier: bool,
    chiffrage: bool,
    facteur: f32,
    /// Système final court : portée arrêtée à la dernière barre.
    court: bool,
}

struct PosMesure {
    k: usize,
    x0: f32,
    x1: f32,
    /// x du chiffrage en début de mesure (changement).
    chiffrage: Option<f32>,
    colonnes: Vec<(Temps, f32)>,
}

impl PosMesure {
    fn x(&self, t: Temps) -> f32 {
        match self.colonnes.binary_search_by(|c| c.0.cmp(&t)) {
            Ok(i) => self.colonnes[i].1,
            Err(i) => {
                // Entre deux colonnes : interpolation.
                let a = if i == 0 { (t, self.x0 + 1.5) } else { self.colonnes[i - 1] };
                let b = self.colonnes.get(i).copied().unwrap_or((t, self.x1 - 1.0));
                if a.0 == b.0 {
                    a.1
                } else {
                    let f = morceau::reel((t - a.0) / (b.0 - a.0)) as f32;
                    a.1 + (b.1 - a.1) * f
                }
            }
        }
    }
}

struct Graveuse<'a> {
    o: &'a Options,
    sp: f32,
    portees: Vec<Portee>,
    /// Indices des mesures gravées (filtre « mesures »).
    mesures: Vec<usize>,
    /// Altérations à écrire : (portée, mesure, voix, élément) → par note.
    alts: HashMap<(usize, usize, usize, usize), Vec<Option<i8>>>,
    disp: HashMap<usize, Disposition>,
    derniere: usize,
}

/// Stem : vers le haut ?
#[derive(Clone, Debug)]
struct Tete {
    pas: i32,
    x: f32,
    y: f32,
    alt: Option<i8>,
    forme: TeteBatterie,
    midi: i32,
}

#[derive(Clone, Debug)]
struct Geo {
    tetes: Vec<Tete>,
    haut: bool,
    hampe: bool,
    x_hampe: f32,
    y_attache: f32,
    y_bout: f32,
    traits: u8,
    ligature: bool,
}

const DEMI_TETE: f32 = 0.59;

impl<'a> Graveuse<'a> {
    fn new(m: &Morceau, o: &'a Options) -> Result<Graveuse<'a>, String> {
        let (vue, infos) = preparer(m, o);
        if vue.pistes.is_empty() {
            return Err("partition : aucune piste à graver".into());
        }
        let mut portees = Vec::new();
        for (i, (nom, cle, groupe, tete)) in infos.into_iter().enumerate() {
            let mesures = ecriture::mesures(&vue, i);
            let tonalite = if cle == Cle::Percussion { None } else { vue.tonalite.clone() };
            portees.push(Portee { nom, cle, tonalite, mesures, groupe, tete_groupe: tete });
        }
        let nb = portees.iter().map(|p| p.mesures.len()).max().unwrap_or(0);
        if nb == 0 {
            return Err("partition : morceau vide".into());
        }
        let mesures: Vec<usize> = (0..nb)
            .filter(|&k| {
                let n = portees[0].mesures.get(k).map(|x| x.numero).unwrap_or(k);
                o.de.is_none_or(|d| n >= d) && o.jusqua.is_none_or(|f| n <= f)
            })
            .collect();
        if mesures.is_empty() {
            return Err("partition : aucune mesure dans l'intervalle demandé".into());
        }
        let mut g = Graveuse { o, sp: o.interligne, portees, mesures, alts: HashMap::new(), disp: HashMap::new(), derniere: nb - 1 };
        g.calculer_alterations();
        let ks = g.mesures.clone();
        for k in ks {
            let d = g.disposer(k);
            g.disp.insert(k, d);
        }
        Ok(g)
    }

    fn pas(&self, s: usize, h: &Hauteur) -> (i32, TeteBatterie) {
        let p = &self.portees[s];
        if p.percussion() {
            let (l, o, t) = ecriture::position_batterie(h.midi());
            (o * 7 + l as i32 - 30, t)
        } else {
            (h.octave.unwrap_or(4) * 7 + h.lettre as i32 - p.cle.bas(), TeteBatterie::Normale)
        }
    }

    fn y_pas(&self, p: i32) -> f32 {
        (4.0 - 0.5 * p as f32) * self.sp
    }

    fn calculer_alterations(&mut self) {
        for s in 0..self.portees.len() {
            if self.portees[s].percussion() {
                continue;
            }
            let mut alt = Alterations::new(self.portees[s].tonalite.as_ref());
            for k in 0..self.portees[s].mesures.len() {
                alt.nouvelle_mesure();
                let mes = &self.portees[s].mesures[k];
                let mut ordre: Vec<(Temps, usize, usize)> = Vec::new();
                for (iv, v) in mes.voix.iter().enumerate() {
                    for (ie, e) in v.iter().enumerate() {
                        if !e.silence() && !e.invisible {
                            ordre.push((e.debut, iv, ie));
                        }
                    }
                }
                ordre.sort();
                let mut res = Vec::new();
                for (_, iv, ie) in ordre {
                    let e = &mes.voix[iv][ie];
                    let mut v = Vec::new();
                    for h in &e.notes {
                        if e.suite {
                            alt.retenir(h);
                            v.push(None);
                        } else {
                            v.push(alt.ecrire(h));
                        }
                    }
                    res.push(((s, k, iv, ie), v));
                }
                self.alts.extend(res);
            }
        }
    }

    fn disposer(&self, k: usize) -> Disposition {
        let sp = self.sp;
        let mut instants: BTreeSet<Temps> = BTreeSet::new();
        let mut gauche: HashMap<Temps, f32> = HashMap::new();
        let mut droite: HashMap<Temps, f32> = HashMap::new();
        let mut syllabes: HashMap<Temps, f32> = HashMap::new();
        let mut symboles: Vec<(Temps, f32)> = Vec::new();
        let mut debut = Temps::zero();
        let mut fin = Temps::zero();
        let mut chiffrage = 0.0;
        for (s, p) in self.portees.iter().enumerate() {
            let Some(mes) = p.mesures.get(k) else { continue };
            debut = mes.debut;
            fin = mes.debut + mes.duree;
            if mes.nouvelle_signature && k > 0 {
                chiffrage = 2.6 * sp;
            }
            instants.insert(mes.debut);
            for (iv, v) in mes.voix.iter().enumerate() {
                for (ie, e) in v.iter().enumerate() {
                    if e.invisible {
                        continue;
                    }
                    instants.insert(e.debut);
                    let mut g = 0.0f32;
                    if !e.silence() {
                        let pas: Vec<(i32, Option<i8>)> = e
                            .notes
                            .iter()
                            .enumerate()
                            .map(|(i, h)| (self.pas(s, h).0, self.alts.get(&(s, k, iv, ie)).and_then(|v| v.get(i).copied().flatten())))
                            .collect();
                        let cols = colonnes_alterations(&pas);
                        let n = pas.iter().zip(&cols).filter(|(p, _)| p.1.is_some()).map(|(_, c)| c + 1).max().unwrap_or(0);
                        g += n as f32 * 1.05 * sp + if n > 0 { 0.15 * sp } else { 0.0 };
                        let mut tri: Vec<i32> = pas.iter().map(|p| p.0).collect();
                        tri.sort_unstable();
                        if tri.windows(2).any(|w| w[1] - w[0] == 1) {
                            g += 1.1 * sp;
                        }
                    }
                    let d = (2.0 * DEMI_TETE + 0.55 + 0.5 * e.figure.points as f32) * sp;
                    let x = gauche.entry(e.debut).or_insert(0.0);
                    *x = x.max(g);
                    let x = droite.entry(e.debut).or_insert(0.0);
                    *x = x.max(d);
                    if let (Some(sy), true, 0) = (&e.parole, self.o.paroles, iv) {
                        if !e.suite {
                            let w = largeur_texte(sy.trim_end_matches('-'), 1.6 * sp);
                            let x = syllabes.entry(e.debut).or_insert(0.0);
                            *x = x.max(w);
                        }
                    }
                }
            }
            if self.o.accords && s == self.portee_accords() {
                for (t, a) in &mes.accords {
                    instants.insert(*t);
                    symboles.push((*t, largeur_texte(&a.symbole(self.o.anglais), 1.75 * sp)));
                }
            }
        }
        let liste: Vec<Temps> = instants.into_iter().filter(|t| *t < fin || fin == debut).collect();
        let mut colonnes: Vec<Colonne> = Vec::new();
        for (i, t) in liste.iter().enumerate() {
            let suivant = liste.get(i + 1).copied().unwrap_or(fin);
            let delta = (suivant - *t).max(Temps::new(1, 64));
            let mut avance = espace(delta) * sp * self.o.espacement;
            avance = avance.max(droite.get(t).copied().unwrap_or(2.0 * DEMI_TETE * sp) + 0.45 * sp);
            if i + 1 == liste.len() {
                avance = avance.max(2.2 * sp);
            }
            // Paroles : la syllabe suivante ne doit pas toucher celle-ci.
            if let Some(w) = syllabes.get(t) {
                let w2 = liste.get(i + 1).and_then(|u| syllabes.get(u)).copied().unwrap_or(0.0);
                let g2 = liste.get(i + 1).and_then(|u| gauche.get(u)).copied().unwrap_or(0.0);
                avance = avance.max((w + w2) / 2.0 + 0.9 * sp - g2);
            }
            colonnes.push(Colonne { t: *t, gauche: gauche.get(t).copied().unwrap_or(0.0), avance });
        }
        // Symboles d'accords : place jusqu'au suivant.
        symboles.sort_by_key(|a| a.0);
        for (j, (t, w)) in symboles.iter().enumerate() {
            let t2 = symboles.get(j + 1).map(|x| x.0).unwrap_or(fin);
            let idx: Vec<usize> = colonnes.iter().enumerate().filter(|(_, c)| c.t >= *t && c.t < t2).map(|(i, _)| i).collect();
            let dispo: f32 = idx.iter().map(|&i| colonnes[i].avance).sum::<f32>() + idx.iter().skip(1).map(|&i| colonnes[i].gauche).sum::<f32>();
            let besoin = w + 1.0 * sp;
            if dispo < besoin && !idx.is_empty() {
                let f = besoin / dispo.max(1.0);
                for i in idx {
                    colonnes[i].avance *= f;
                }
            }
        }
        if colonnes.is_empty() {
            colonnes.push(Colonne { t: debut, gauche: 0.0, avance: 4.0 * sp });
        }
        Disposition { colonnes, chiffrage }
    }

    /// Portée qui porte les symboles d'accords : la première qui en a.
    fn portee_accords(&self) -> usize {
        self.portees.iter().position(|p| p.mesures.iter().any(|m| !m.accords.is_empty())).unwrap_or(0)
    }

    fn quintes(&self, s: usize) -> i32 {
        self.portees[s].tonalite.as_ref().map(|g| g.quintes().clamp(-7, 7)).unwrap_or(0)
    }

    /// Largeur de l'en-tête d'un système (clé, armure, chiffrage).
    fn entete(&self, chiffrage: bool) -> f32 {
        let sp = self.sp;
        let cle = self.portees.iter().map(|p| p.cle.largeur()).fold(0.0f32, f32::max);
        let q = (0..self.portees.len()).map(|s| self.quintes(s).abs()).max().unwrap_or(0);
        let armure = if q > 0 { q as f32 * 1.0 + 0.5 } else { 0.0 };
        (0.6 + cle + 0.9 + armure + if chiffrage { 2.5 } else { 0.0 }) * sp
    }

    fn largeur_noms(&self, premier: bool) -> f32 {
        let montrer = self.o.noms.unwrap_or(self.portees.len() > 1 || self.portees[0].groupe.is_some());
        if !premier || !montrer {
            return 0.0;
        }
        let w = self.portees.iter().filter(|p| p.groupe.is_none() || p.tete_groupe).map(|p| largeur_texte(&p.nom, 1.55 * self.sp)).fold(0.0, f32::max);
        if w > 0.0 {
            w + 1.2 * self.sp
        } else {
            0.0
        }
    }

    fn marge(&self) -> f32 {
        (2.5 * self.sp).max(16.0)
    }

    fn x_portee(&self, premier: bool) -> f32 {
        let accolade = if self.portees.iter().any(|p| p.groupe.is_some()) { 2.6 * self.sp } else if self.portees.len() > 1 { 0.6 * self.sp } else { 0.0 };
        self.marge() + self.largeur_noms(premier) + accolade
    }

    /// Coupe en systèmes : le moins de lignes possible (au plus juste,
    /// comme on remplit une ligne), puis la répartition la plus égale entre
    /// elles — pas de mesure orpheline sur la dernière ligne.
    fn couper(&self) -> Vec<Systeme> {
        let sp = self.sp;
        let n = self.mesures.len();
        if n == 0 {
            return Vec::new();
        }
        // Largeurs : fixe (selon que la mesure ouvre la ligne) et élastique.
        let fixe_de = |x: usize, ouvre: bool| self.disp[&self.mesures[x]].fixe(sp, !ouvre);
        let mut f_suite = vec![0.0f32; n + 1];
        let mut e_cumul = vec![0.0f32; n + 1];
        for x in 0..n {
            f_suite[x + 1] = f_suite[x] + fixe_de(x, false);
            e_cumul[x + 1] = e_cumul[x] + self.disp[&self.mesures[x]].elastique();
        }
        let largeurs = |i: usize, j: usize| -> (f32, f32) { (f_suite[j] - f_suite[i] - fixe_de(i, false) + fixe_de(i, true), e_cumul[j] - e_cumul[i]) };
        let dispo_de = |i: usize, premier: bool| -> (f32, bool) {
            let k0 = self.mesures[i];
            let chiffrage = premier || self.portees[0].mesures.get(k0).is_some_and(|m| m.nouvelle_signature);
            (self.o.largeur - self.marge() - self.x_portee(premier) - self.entete(chiffrage), chiffrage)
        };
        // Nombre de lignes : en remplissant au plus juste.
        let mut lignes = 0;
        let mut i = 0;
        while i < n {
            let (dispo, _) = dispo_de(i, lignes == 0);
            let mut j = i + 1;
            while j < n {
                let (f, e) = largeurs(i, j + 1);
                if f + e > dispo {
                    break;
                }
                j += 1;
            }
            lignes += 1;
            i = j;
        }
        // Répartition : coût = place perdue au carré ; la dernière ligne
        // peut être courte, mais pas presque vide.
        let cout = |i: usize, j: usize, premier: bool| -> f32 {
            let (dispo, _) = dispo_de(i, premier);
            let (f, e) = largeurs(i, j);
            let w = f + e;
            if w > dispo && j > i + 1 {
                return f32::INFINITY;
            }
            let rempli = w / dispo.max(1.0);
            if j == n {
                if rempli < 0.6 { (0.6 - rempli).powi(2) * 4.0 } else { 0.0 }
            } else {
                (1.0 - rempli).powi(2)
            }
        };
        let mut meilleur = vec![vec![(f32::INFINITY, 0usize); n + 1]; lignes + 1];
        meilleur[0][0] = (0.0, 0);
        for k in 1..=lignes {
            for j in 1..=n {
                for i in (k - 1..j).rev() {
                    let avant = meilleur[k - 1][i].0;
                    if !avant.is_finite() {
                        continue;
                    }
                    let c = cout(i, j, k == 1);
                    if !c.is_finite() {
                        break;
                    }
                    if avant + c < meilleur[k][j].0 {
                        meilleur[k][j] = (avant + c, i);
                    }
                }
            }
        }
        let mut coupes = vec![n];
        if meilleur[lignes][n].0.is_finite() {
            let mut j = n;
            for k in (1..=lignes).rev() {
                j = meilleur[k][j].1;
                coupes.push(j);
            }
        } else {
            coupes.push(0);
        }
        coupes.reverse();
        coupes.dedup();
        let mut systemes = Vec::new();
        let seul = coupes.len() == 2;
        for w in coupes.windows(2) {
            let (i, j) = (w[0], w[1]);
            let premier = systemes.is_empty();
            let (dispo, chiffrage) = dispo_de(i, premier);
            let (fixe, elastique) = largeurs(i, j);
            let dernier = j >= n;
            // Dernière ligne justifiée comme les autres, sauf si elle est
            // presque vide (ou si la pièce tient sur une ligne courte).
            let court = dernier && fixe + elastique < if seul { 0.72 } else { 0.4 } * dispo;
            let facteur = if court { 1.0 } else { ((dispo - fixe) / elastique.max(1.0)).max(0.45) };
            systemes.push(Systeme { mesures: i..j, premier, chiffrage, facteur, court });
        }
        systemes
    }

    fn placer(&self, sys: &Systeme) -> (f32, f32, Vec<PosMesure>) {
        let sp = self.sp;
        let x_portee = self.x_portee(sys.premier);
        let mut x = x_portee + self.entete(sys.chiffrage);
        let mut res = Vec::new();
        for i in sys.mesures.clone() {
            let k = self.mesures[i];
            let d = &self.disp[&k];
            let x0 = x;
            x += 1.1 * sp;
            let mut chiffrage = None;
            if i > sys.mesures.start && d.chiffrage > 0.0 {
                chiffrage = Some(x + 0.4 * sp);
                x += d.chiffrage;
            }
            let mut colonnes = Vec::new();
            for c in &d.colonnes {
                x += c.gauche;
                colonnes.push((c.t, x + DEMI_TETE * sp));
                x += c.avance * sys.facteur;
            }
            res.push(PosMesure { k, x0, x1: x, chiffrage, colonnes });
        }
        let x_fin = if sys.court { x } else { (self.o.largeur - self.marge()).max(x) };
        // Dernière mesure : jusqu'au bout de la portée.
        if let Some(last) = res.last_mut() {
            last.x1 = x_fin;
        }
        (x_portee, x_fin, res)
    }

    // ─── Gravure d'une portée dans un système ───

    fn graver_entete(&self, g: &mut Graveur, s: usize, x0: f32, chiffrage: Option<(u32, u32)>) {
        let sp = self.sp;
        let p = &self.portees[s];
        let mut x = x0 + 0.6 * sp;
        let o = |pas: f32| self.y_pas(0) - pas * 0.5 * sp;
        match p.cle {
            Cle::Sol | Cle::Sol8 => {
                g.glyphe(G::CleSol, Pos2::new(x + 0.75 * sp, o(2.0)), 1.0, false);
                if p.cle == Cle::Sol8 {
                    g.texte(Pos2::new(x + 0.55 * sp, o(2.0) + 3.6 * sp), "8", 1.15, Vec2::new(0.5, 0.5), true, true);
                }
            }
            Cle::Fa | Cle::Fa8 => {
                g.glyphe(G::CleFa, Pos2::new(x, o(6.0)), 1.0, false);
                if p.cle == Cle::Fa8 {
                    g.texte(Pos2::new(x + 1.0 * sp, o(6.0) + 3.6 * sp), "8", 1.15, Vec2::new(0.5, 0.5), true, true);
                }
            }
            Cle::Ut3 => g.glyphe(G::CleUt, Pos2::new(x, o(4.0)), 1.0, false),
            Cle::Ut4 => g.glyphe(G::CleUt, Pos2::new(x, o(6.0)), 1.0, false),
            Cle::Percussion => g.glyphe(G::ClePercussion, Pos2::new(x, o(4.0)), 1.0, false),
        }
        let cle_max = self.portees.iter().map(|p| p.cle.largeur()).fold(0.0f32, f32::max);
        x += (cle_max + 0.9) * sp;
        let q = self.quintes(s);
        if q != 0 {
            let r = (30 - p.cle.bas()).rem_euclid(7);
            let decal = if r > 2 { r - 7 } else { r };
            let base: [i32; 7] = if q > 0 { [8, 5, 9, 6, 3, 7, 4] } else { [4, 7, 3, 6, 2, 5, 1] };
            for (i, b) in base.iter().take(q.unsigned_abs() as usize).enumerate() {
                let mut pas = b + decal;
                while pas > 9 || (q > 0 && pas > 8 && decal != 0) {
                    pas -= 7;
                }
                while pas < -1 {
                    pas += 7;
                }
                let xa = x + (i as f32 + 0.5) * sp;
                g.glyphe(if q > 0 { G::Diese } else { G::Bemol }, Pos2::new(xa, self.y_pas(pas)), 1.0, false);
            }
        }
        let qmax = (0..self.portees.len()).map(|s| self.quintes(s).abs()).max().unwrap_or(0);
        if qmax > 0 {
            x += (qmax as f32 + 0.5) * sp;
        }
        if let Some(sig) = chiffrage {
            self.graver_chiffrage(g, s, x + 1.0 * sp, sig);
        }
    }

    fn graver_chiffrage(&self, g: &mut Graveur, s: usize, x: f32, sig: (u32, u32)) {
        let sp = self.sp;
        if self.portees[s].percussion() && false {
            return;
        }
        let haut = sig.0.to_string();
        let bas = sig.1.to_string();
        g.texte(Pos2::new(x, 1.0 * sp), haut, 2.85, Vec2::new(0.5, 0.5), true, false);
        g.texte(Pos2::new(x, 3.0 * sp), bas, 2.85, Vec2::new(0.5, 0.5), true, false);
    }

    fn tetes(&self, s: usize, e: &Element, alts: Option<&Vec<Option<i8>>>, x: f32, haut: bool, hampe: bool) -> Vec<Tete> {
        let sp = self.sp;
        let mut t: Vec<Tete> = e
            .notes
            .iter()
            .enumerate()
            .map(|(i, h)| {
                let (pas, forme) = self.pas(s, h);
                Tete { pas, x, y: self.y_pas(pas), alt: alts.and_then(|a| a.get(i).copied().flatten()), forme, midi: h.midi() }
            })
            .collect();
        t.sort_by_key(|h| h.pas);
        let n = t.len();
        let large = e.figure.base <= 0;
        let ecart = if large { 1.5 * sp } else { (2.0 * DEMI_TETE - 0.1) * sp };
        let mut decale = vec![false; n];
        if haut || !hampe {
            for i in 1..n {
                decale[i] = t[i].pas - t[i - 1].pas == 1 && !decale[i - 1];
            }
            for i in 0..n {
                if decale[i] {
                    t[i].x = x + ecart;
                }
            }
        } else {
            for i in (0..n.saturating_sub(1)).rev() {
                decale[i] = t[i + 1].pas - t[i].pas == 1 && !decale[i + 1];
            }
            for i in 0..n {
                if decale[i] {
                    t[i].x = x - ecart;
                }
            }
        }
        t
    }

    /// Hampe vers le haut selon la position moyenne des notes.
    fn sens_auto(&self, pas: &[i32]) -> bool {
        let (Some(min), Some(max)) = (pas.iter().min(), pas.iter().max()) else { return true };
        let dessus = max - 4;
        let dessous = 4 - min;
        dessous > dessus
    }

    /// Groupes de ligatures d'une voix : indices d'éléments.
    fn groupes(&self, mes: &Mesure, v: &[Element]) -> Vec<Vec<usize>> {
        let pulse = ecriture::pulsation(mes.signature);
        let mut groupes: Vec<Vec<usize>> = Vec::new();
        let mut courant: Vec<usize> = Vec::new();
        let mut temps_courant: Option<i64> = None;
        let mut dans_nolet = false;
        for (i, e) in v.iter().enumerate() {
            let ligable = !e.silence() && !e.invisible && e.figure.base >= 3;
            let temps = ((e.debut - mes.debut) / pulse).floor().to_integer();
            let debut_nolet = e.nolet_debut.is_some();
            if (!ligable || (!dans_nolet && Some(temps) != temps_courant) || debut_nolet) && !courant.is_empty() {
                groupes.push(std::mem::take(&mut courant));
            }
            if debut_nolet {
                dans_nolet = true;
            }
            if ligable {
                courant.push(i);
                temps_courant = Some(temps);
            } else {
                temps_courant = None;
            }
            if e.nolet_fin {
                dans_nolet = false;
                if !courant.is_empty() {
                    groupes.push(std::mem::take(&mut courant));
                }
                temps_courant = None;
            }
        }
        if !courant.is_empty() {
            groupes.push(courant);
        }
        // 4/4 et 2/4 : croches par deux temps.
        if matches!(mes.signature, (4, 4) | (2, 4)) {
            let paire = |g: &Vec<usize>| g.len() == 2 && g.iter().all(|&i| v[i].figure.base == 3 && v[i].figure.points == 0 && v[i].figure.nolet.is_none());
            let mut res: Vec<Vec<usize>> = Vec::new();
            for g in groupes {
                if let Some(prec) = res.last_mut() {
                    let t_prec = ((v[prec[0]].debut - mes.debut) / pulse).floor().to_integer();
                    let t = ((v[g[0]].debut - mes.debut) / pulse).floor().to_integer();
                    if paire(prec) && paire(&g) && t_prec % 2 == 0 && t == t_prec + 1 && g[0] == prec[prec.len() - 1] + 1 {
                        prec.extend(g);
                        continue;
                    }
                }
                res.push(g);
            }
            groupes = res;
        }
        groupes
    }

    #[allow(clippy::too_many_arguments)]
    fn graver_voix(&self, g: &mut Graveur, s: usize, pm: &PosMesure, iv: usize, sens: Option<bool>, liaisons: &mut Vec<(i32, f32, f32, f32)>, x_debut: f32, paroles: &mut Vec<(f32, String)>, nuances: &mut Vec<(f32, String)>, nolets: &mut Vec<(f32, f32, u32, bool, f32)>) {
        let sp = self.sp;
        let mes = &self.portees[s].mesures[pm.k];
        let v = &mes.voix[iv];
        let groupes = self.groupes(mes, v);
        let mut geos: Vec<Option<Geo>> = vec![None; v.len()];
        let y_milieu = 2.0 * sp;
        // Éléments seuls (hors ligatures).
        let mut dans_groupe = vec![false; v.len()];
        for gr in &groupes {
            if gr.len() >= 2 {
                for &i in gr {
                    dans_groupe[i] = true;
                }
            }
        }
        let mut unites: Vec<Vec<usize>> = groupes.iter().filter(|g| g.len() >= 2).cloned().collect();
        for (i, e) in v.iter().enumerate() {
            if !dans_groupe[i] && !e.silence() && !e.invisible {
                unites.push(vec![i]);
            }
        }
        for u in &unites {
            let mut tous_pas = Vec::new();
            for &i in u {
                for h in &v[i].notes {
                    tous_pas.push(self.pas(s, h).0);
                }
            }
            let haut = sens.unwrap_or_else(|| if self.portees[s].percussion() { true } else { self.sens_auto(&tous_pas) });
            for &i in u {
                let e = &v[i];
                let x = pm.x(e.debut);
                let hampe = e.figure.base >= 1;
                let alts = self.alts.get(&(s, pm.k, iv, i));
                let tetes = self.tetes(s, e, alts, x, haut, hampe);
                let haute = tetes.iter().map(|t| t.y).fold(f32::INFINITY, f32::min);
                let basse = tetes.iter().map(|t| t.y).fold(f32::NEG_INFINITY, f32::max);
                let traits = (e.figure.base - 2).max(0) as u8;
                let rallonge = if traits >= 2 { (traits as f32 - 1.5) * 0.75 * sp } else { 0.0 };
                let (x_hampe, y_attache, mut y_bout) = if haut {
                    (x + (DEMI_TETE - 0.06) * sp, basse, haute - 3.5 * sp - rallonge)
                } else {
                    (x - (DEMI_TETE - 0.06) * sp, haute, basse + 3.5 * sp + rallonge)
                };
                if haut && y_bout > y_milieu {
                    y_bout = y_milieu;
                }
                if !haut && y_bout < y_milieu {
                    y_bout = y_milieu;
                }
                geos[i] = Some(Geo { tetes, haut, hampe, x_hampe, y_attache, y_bout, traits, ligature: u.len() >= 2 });
            }
            if u.len() >= 2 {
                self.ligaturer(g, u, &mut geos, v);
            }
        }
        // Dessin des notes.
        for (i, e) in v.iter().enumerate() {
            if e.invisible {
                continue;
            }
            if e.silence() {
                let entiere = v.iter().filter(|x| !x.invisible).count() == 1 && e.duree == mes.duree;
                let x = if entiere { (pm.x0 + pm.x1) / 2.0 + 0.3 * sp } else { pm.x(e.debut) };
                self.graver_silence(g, e, x, sens, entiere);
                if let Some(n) = &e.nuance {
                    nuances.push((x, n.clone()));
                }
                continue;
            }
            let Some(geo) = geos[i].clone() else { continue };
            self.graver_note(g, s, e, &geo);
            // Liaisons de prolongation.
            let n = geo.tetes.len();
            for (j, t) in geo.tetes.iter().enumerate() {
                let sens_liaison = if n > 1 {
                    if j * 2 >= n { -1.0 } else { 1.0 }
                } else if !geo.hampe {
                    if t.pas >= 4 { -1.0 } else { 1.0 }
                } else if geo.haut {
                    1.0
                } else {
                    -1.0
                };
                if e.suite {
                    if let Some(k) = liaisons.iter().position(|l| l.0 == t.midi) {
                        let l = liaisons.remove(k);
                        g.liaison(l.1, t.x - 0.72 * sp, l.2 + l.3 * 0.5 * sp, l.3);
                    } else {
                        g.liaison(x_debut, t.x - 0.72 * sp, t.y + sens_liaison * 0.5 * sp, sens_liaison);
                    }
                }
                if e.lie {
                    liaisons.push((t.midi, t.x + 0.72 * sp, t.y, sens_liaison));
                }
            }
            if self.o.paroles && iv == 0 && !e.suite {
                if let Some(p) = &e.parole {
                    paroles.push((geo.tetes.first().map(|t| t.x).unwrap_or(pm.x(e.debut)), p.clone()));
                }
            }
            if let Some(nu) = &e.nuance {
                nuances.push((pm.x(e.debut), nu.clone()));
            }
        }
        // Nolets.
        let mut debut: Option<(usize, u32)> = None;
        for (i, e) in v.iter().enumerate() {
            if let Some((n, _)) = e.nolet_debut {
                debut = Some((i, n));
            }
            if e.nolet_fin {
                if let Some((d, n)) = debut.take() {
                    let membres: Vec<usize> = (d..=i).collect();
                    let x0 = pm.x(v[d].debut) - DEMI_TETE * sp;
                    let x1 = pm.x(v[i].debut) + DEMI_TETE * sp;
                    let geos_m: Vec<&Geo> = membres.iter().filter_map(|&j| geos[j].as_ref()).collect();
                    let dessus = match sens {
                        Some(h) => h,
                        None => geos_m.iter().filter(|g| g.haut).count() * 2 >= geos_m.len().max(1),
                    };
                    let mut y = if dessus { 0.0f32 } else { 4.0 * sp };
                    for gm in &geos_m {
                        for t in &gm.tetes {
                            y = if dessus { y.min(t.y) } else { y.max(t.y) };
                        }
                        if gm.hampe {
                            y = if dessus { y.min(gm.y_bout) } else { y.max(gm.y_bout) };
                        }
                    }
                    let y = if dessus { y - 1.1 * sp } else { y + 1.1 * sp };
                    let un_groupe = geos_m.len() == membres.len() && geos_m.iter().all(|g| g.ligature) && groupes.iter().any(|gr| gr.len() == membres.len() && gr[0] == d);
                    nolets.push((x0, x1, n, !un_groupe, if dessus { -y } else { y }));
                }
            }
        }
    }

    fn ligaturer(&self, g: &mut Graveur, u: &[usize], geos: &mut [Option<Geo>], v: &[Element]) {
        let sp = self.sp;
        let haut = geos[u[0]].as_ref().is_some_and(|x| x.haut);
        let xs: Vec<f32> = u.iter().map(|&i| geos[i].as_ref().map(|x| x.x_hampe).unwrap_or(0.0)).collect();
        let ext: Vec<f32> = u
            .iter()
            .map(|&i| {
                let gm = geos[i].as_ref().expect("géométrie");
                if haut {
                    gm.tetes.iter().map(|t| t.y).fold(f32::INFINITY, f32::min)
                } else {
                    gm.tetes.iter().map(|t| t.y).fold(f32::NEG_INFINITY, f32::max)
                }
            })
            .collect();
        let traits: Vec<u8> = u.iter().map(|&i| geos[i].as_ref().map(|x| x.traits).unwrap_or(1).max(1)).collect();
        let maxb = *traits.iter().max().unwrap_or(&1);
        let min_long = (3.0 + 0.75 * (maxb as f32 - 1.0)).max(3.0) * sp;
        let n = u.len();
        let sgn = if haut { -1.0 } else { 1.0 };
        let dx = xs[n - 1] - xs[0];
        let mut dy = (ext[n - 1] - ext[0]).clamp(-sp, sp);
        dy = dy.clamp(-0.3 * dx.abs(), 0.3 * dx.abs());
        let extremes_interieurs = (1..n - 1).any(|i| if haut { ext[i] < ext[0].min(ext[n - 1]) } else { ext[i] > ext[0].max(ext[n - 1]) });
        if extremes_interieurs || (ext[n - 1] - ext[0]).abs() < 0.01 {
            dy = 0.0;
        }
        let pente = if dx.abs() > 1e-3 { dy / dx } else { 0.0 };
        let y_milieu = 2.0 * sp;
        let mut y0 = if haut { f32::INFINITY } else { f32::NEG_INFINITY };
        for i in 0..n {
            let d = xs[i] - xs[0];
            let besoin = ext[i] + sgn * min_long - pente * d;
            let milieu = y_milieu - pente * d;
            y0 = if haut { y0.min(besoin).min(milieu) } else { y0.max(besoin).max(milieu) };
        }
        let ligne = |x: f32| y0 + pente * (x - xs[0]);
        for (j, &i) in u.iter().enumerate() {
            if let Some(gm) = geos[i].as_mut() {
                gm.y_bout = ligne(xs[j]);
            }
        }
        let ep = 0.5 * sp;
        let pas_trait = 0.75 * sp;
        let demi_hampe = 0.06 * sp;
        let poutre = |g: &mut Graveur, xa: f32, xb: f32, niveau: u8| {
            let off = -sgn * (niveau as f32 - 1.0) * pas_trait;
            let (ya, yb) = (ligne(xa) + off, ligne(xb) + off);
            let e = -sgn * ep;
            g.convexe(vec![Pos2::new(xa, ya), Pos2::new(xb, yb), Pos2::new(xb, yb + e), Pos2::new(xa, ya + e)]);
        };
        poutre(g, xs[0] - demi_hampe, xs[n - 1] + demi_hampe, 1);
        for niveau in 2..=maxb {
            let mut j = 0;
            while j < n {
                if traits[j] < niveau {
                    j += 1;
                    continue;
                }
                let mut k = j;
                while k + 1 < n && traits[k + 1] >= niveau {
                    k += 1;
                }
                if k > j {
                    poutre(g, xs[j] - demi_hampe, xs[k] + demi_hampe, niveau);
                } else {
                    // Crochet partiel : vers la note voisine du même temps.
                    let gauche = j == n - 1 || (j > 0 && v[u[j - 1]].figure.points > 0);
                    let l = 1.1 * sp;
                    if gauche {
                        poutre(g, xs[j] - l, xs[j] + demi_hampe, niveau);
                    } else {
                        poutre(g, xs[j] - demi_hampe, xs[j] + l, niveau);
                    }
                }
                j = k + 1;
            }
        }
    }

    fn graver_note(&self, g: &mut Graveur, s: usize, e: &Element, geo: &Geo) {
        let sp = self.sp;
        let base = e.figure.base;
        // Lignes supplémentaires.
        let xmin = geo.tetes.iter().map(|t| t.x).fold(f32::INFINITY, f32::min);
        let xmax = geo.tetes.iter().map(|t| t.x).fold(f32::NEG_INFINITY, f32::max);
        let demi = if base <= 0 { 0.8 } else { DEMI_TETE };
        let pmax = geo.tetes.iter().map(|t| t.pas).max().unwrap_or(0);
        let pmin = geo.tetes.iter().map(|t| t.pas).min().unwrap_or(0);
        let mut p = 10;
        while p <= pmax {
            let y = self.y_pas(p);
            g.ligne(Pos2::new(xmin - (demi + 0.38) * sp, y), Pos2::new(xmax + (demi + 0.38) * sp, y), 0.16);
            p += 2;
        }
        let mut p = -2;
        while p >= pmin {
            let y = self.y_pas(p);
            g.ligne(Pos2::new(xmin - (demi + 0.38) * sp, y), Pos2::new(xmax + (demi + 0.38) * sp, y), 0.16);
            p -= 2;
        }
        // Têtes.
        for t in &geo.tetes {
            let c = Pos2::new(t.x, t.y);
            match t.forme {
                TeteBatterie::Normale => {
                    if base <= 0 {
                        g.ellipse(c, 0.8 * sp, 0.5 * sp, 0.0, Some((0.36 * sp, 0.27 * sp, 1.0)));
                        if base < 0 {
                            g.rect(c.x - 1.05 * sp, c.y - 0.6 * sp, c.x - 0.93 * sp, c.y + 0.6 * sp);
                            g.rect(c.x + 0.93 * sp, c.y - 0.6 * sp, c.x + 1.05 * sp, c.y + 0.6 * sp);
                        }
                    } else if base == 1 {
                        g.ellipse(c, DEMI_TETE * sp, 0.43 * sp, -0.38, Some((0.47 * sp, 0.23 * sp, -0.62)));
                    } else {
                        g.ellipse(c, DEMI_TETE * sp, 0.43 * sp, -0.38, None);
                    }
                }
                TeteBatterie::Croix | TeteBatterie::CroixCerclee => {
                    let r = 0.45 * sp;
                    g.ligne(Pos2::new(c.x - r, c.y - r), Pos2::new(c.x + r, c.y + r), 0.15);
                    g.ligne(Pos2::new(c.x - r, c.y + r), Pos2::new(c.x + r, c.y - r), 0.15);
                    if t.forme == TeteBatterie::CroixCerclee {
                        g.ellipse(c, 0.62 * sp, 0.62 * sp, 0.0, Some((0.52 * sp, 0.52 * sp, 0.0)));
                    }
                }
                TeteBatterie::Triangle => {
                    let pts = vec![Pos2::new(c.x, c.y - 0.5 * sp), Pos2::new(c.x + 0.55 * sp, c.y + 0.45 * sp), Pos2::new(c.x - 0.55 * sp, c.y + 0.45 * sp)];
                    g.convexe(pts);
                }
                TeteBatterie::Losange => {
                    let pts = vec![Pos2::new(c.x, c.y - 0.5 * sp), Pos2::new(c.x + 0.55 * sp, c.y), Pos2::new(c.x, c.y + 0.5 * sp), Pos2::new(c.x - 0.55 * sp, c.y)];
                    g.convexe(pts);
                }
            }
        }
        // Altérations.
        let pas: Vec<(i32, Option<i8>)> = geo.tetes.iter().map(|t| (t.pas, t.alt)).collect();
        let cols = colonnes_alterations(&pas);
        let bord = xmin - demi * sp - 0.22 * sp;
        for (t, c) in geo.tetes.iter().zip(&cols) {
            if let Some(a) = t.alt {
                let (gl, w) = match a {
                    1 => (Some(G::Diese), 0.55),
                    -1 => (Some(G::Bemol), 0.48),
                    0 => (Some(G::Becarre), 0.32),
                    2 => (Some(G::DoubleDiese), 0.5),
                    _ => (None, 0.95),
                };
                let xa = bord - *c as f32 * 1.05 * sp - w * sp;
                match gl {
                    Some(gl) => g.glyphe(gl, Pos2::new(xa, t.y), 1.0, false),
                    None => {
                        g.glyphe(G::Bemol, Pos2::new(xa - 0.4 * sp, t.y), 1.0, false);
                        g.glyphe(G::Bemol, Pos2::new(xa + 0.35 * sp, t.y), 1.0, false);
                    }
                }
            }
        }
        // Points.
        if e.figure.points > 0 {
            let xd = xmax + (demi + 0.45) * sp;
            for t in &geo.tetes {
                let pas = if t.pas % 2 == 0 { if !geo.haut && geo.ligature { t.pas - 1 } else { t.pas + 1 } } else { t.pas };
                for j in 0..e.figure.points {
                    g.disque(Pos2::new(xd + j as f32 * 0.5 * sp, self.y_pas(pas)), 0.19 * sp);
                }
            }
        }
        // Hampe et crochets.
        if geo.hampe {
            g.ligne(Pos2::new(geo.x_hampe, geo.y_attache + if geo.haut { -0.15 * sp } else { 0.15 * sp }), Pos2::new(geo.x_hampe, geo.y_bout), 0.12);
            if !geo.ligature && geo.traits > 0 {
                for j in 0..geo.traits {
                    let dy = j as f32 * 0.78 * sp;
                    let o = if geo.haut { Pos2::new(geo.x_hampe - 0.06 * sp, geo.y_bout + dy) } else { Pos2::new(geo.x_hampe - 0.06 * sp, geo.y_bout - dy) };
                    g.glyphe(G::Crochet, o, 1.0, !geo.haut);
                }
            }
        }
        // Articulations : du côté des têtes (opposé à la hampe).
        let a = &e.articulation;
        let dessous = geo.haut;
        let y_tete = if dessous { geo.tetes.iter().map(|t| t.y).fold(f32::NEG_INFINITY, f32::max) } else { geo.tetes.iter().map(|t| t.y).fold(f32::INFINITY, f32::min) };
        let x_art = geo.tetes.first().map(|t| t.x).unwrap_or(0.0);
        let sgn = if dessous { 1.0 } else { -1.0 };
        let mut y = y_tete + sgn * 1.0 * sp;
        let dans_portee = |y: f32| y > -0.1 * sp && y < 4.1 * sp && ((y / (0.5 * sp)).round() as i32) % 2 == 0;
        if dans_portee(y) {
            y += sgn * 0.5 * sp;
        }
        if a.staccato {
            g.disque(Pos2::new(x_art, y), 0.15 * sp);
            y += sgn * 0.8 * sp;
        }
        if a.tenuto {
            g.rect(x_art - 0.6 * sp, y - 0.07 * sp, x_art + 0.6 * sp, y + 0.07 * sp);
            y += sgn * 0.8 * sp;
        }
        if a.accent {
            g.glyphe(G::Accent, Pos2::new(x_art, y + sgn * 0.2 * sp), 1.0, false);
        }
        if a.point_orgue {
            let haut_notes = geo.tetes.iter().map(|t| t.y).fold(f32::INFINITY, f32::min).min(if geo.haut && geo.hampe { geo.y_bout } else { f32::INFINITY });
            let y = (haut_notes - 1.2 * sp).min(-1.2 * sp);
            g.glyphe(G::PointOrgue, Pos2::new(x_art, y), 1.0, false);
        }
        let _ = s;
    }

    fn graver_silence(&self, g: &mut Graveur, e: &Element, x: f32, sens: Option<bool>, entiere: bool) {
        let sp = self.sp;
        let decal = match sens {
            Some(true) => -2.0 * sp,
            Some(false) => 2.0 * sp,
            None => 0.0,
        };
        let base = if entiere { 0 } else { e.figure.base };
        let y_mil = 2.0 * sp + decal;
        let mut x_droite = x + 0.6 * sp;
        match base {
            b if b < 0 => g.rect(x - 0.28 * sp, 1.0 * sp + decal, x + 0.28 * sp, 2.0 * sp + decal),
            0 => {
                let y = 1.0 * sp + decal;
                g.rect(x - 0.62 * sp, y, x + 0.62 * sp, y + 0.52 * sp);
                if !(-0.1 * sp..=4.1 * sp).contains(&y) {
                    g.ligne(Pos2::new(x - 1.0 * sp, y), Pos2::new(x + 1.0 * sp, y), 0.16);
                }
                x_droite = x + 0.8 * sp;
            }
            1 => {
                let y = 2.0 * sp + decal;
                g.rect(x - 0.62 * sp, y - 0.52 * sp, x + 0.62 * sp, y);
                if !(-0.1 * sp..=4.1 * sp).contains(&y) {
                    g.ligne(Pos2::new(x - 1.0 * sp, y), Pos2::new(x + 1.0 * sp, y), 0.16);
                }
                x_droite = x + 0.8 * sp;
            }
            2 => g.glyphe(G::SoupirNoire, Pos2::new(x, y_mil), 1.0, false),
            b => {
                let n = (b - 2).clamp(1, 5) as u8;
                let gl = silence_crochets(n);
                g.glyphe_de(&gl, Pos2::new(x, y_mil + if n >= 3 { 0.5 * sp } else { 0.0 }), 1.0, false);
            }
        }
        if e.figure.points > 0 && !entiere {
            for j in 0..e.figure.points {
                g.disque(Pos2::new(x_droite + 0.25 * sp + j as f32 * 0.5 * sp, 1.5 * sp + decal), 0.19 * sp);
            }
        }
    }

    /// Une portée d'un système, en coordonnées locales (ligne du haut : y = 0).
    fn graver_portee(&self, s: usize, sys: &Systeme, x0: f32, x1: f32, pos: &[PosMesure], haut_du_systeme: bool) -> Graveur {
        let sp = self.sp;
        let mut g = Graveur::new(sp, self.o.couleur);
        let p = &self.portees[s];
        // Lignes.
        let lignes = if p.cle == Cle::Percussion && false { 1 } else { 5 };
        for i in 0..lignes {
            let y = i as f32 * sp;
            g.ligne(Pos2::new(x0, y), Pos2::new(x1, y), 0.1);
        }
        let k0 = pos.first().map(|p| p.k).unwrap_or(0);
        let chiffrage = if sys.chiffrage { p.mesures.get(k0).map(|m| m.signature) } else { None };
        self.graver_entete(&mut g, s, x0, chiffrage);
        let mut liaisons: Vec<(i32, f32, f32, f32)> = Vec::new();
        let mut paroles: Vec<(f32, String)> = Vec::new();
        let mut nuances: Vec<(f32, String)> = Vec::new();
        let mut accords: Vec<(f32, String)> = Vec::new();
        let mut tempos: Vec<(f32, f64, (u32, u32))> = Vec::new();
        let mut nolets: Vec<(f32, f32, u32, bool, f32)> = Vec::new();
        let x_debut = pos.first().map(|p| p.x0 + 0.3 * sp).unwrap_or(x0);
        let mut tempo_prec: Option<f64> = if k0 > 0 { self.tempo_avant(k0) } else { None };
        for pm in pos {
            let Some(mes) = p.mesures.get(pm.k) else { continue };
            if let Some(xc) = pm.chiffrage {
                self.graver_chiffrage(&mut g, s, xc + 0.8 * sp, mes.signature);
            }
            // Barre de mesure.
            let fin_morceau = pm.k == self.derniere;
            if fin_morceau {
                g.ligne(Pos2::new(pm.x1 - 0.95 * sp, 0.0), Pos2::new(pm.x1 - 0.95 * sp, 4.0 * sp), 0.16);
                g.rect(pm.x1 - 0.5 * sp, -0.05 * sp, pm.x1, 4.05 * sp);
            } else {
                g.ligne(Pos2::new(pm.x1, 0.0), Pos2::new(pm.x1, 4.0 * sp), 0.16);
            }
            let visibles: Vec<usize> = (0..mes.voix.len()).filter(|&iv| mes.voix[iv].iter().any(|e| !e.invisible)).collect();
            let multi = visibles.len() > 1;
            for (rang, &iv) in visibles.iter().enumerate() {
                let sens = if multi { Some(rang % 2 == 0) } else { None };
                self.graver_voix(&mut g, s, pm, iv, sens, &mut liaisons, x_debut, &mut paroles, &mut nuances, &mut nolets);
            }
            if self.o.accords && s == self.portee_accords() {
                for (t, a) in &mes.accords {
                    accords.push((pm.x(*t) - DEMI_TETE * sp, a.symbole(self.o.anglais)));
                }
            }
            if haut_du_systeme {
                if let Some(tp) = mes.tempo {
                    if tempo_prec.is_none_or(|x| (x - tp).abs() > 1e-6) {
                        tempos.push((pm.colonnes.first().map(|c| c.1).unwrap_or(pm.x0) - DEMI_TETE * sp, tp, mes.signature));
                    }
                    tempo_prec = Some(tp);
                }
            }
        }
        // Liaisons coupées en fin de système.
        for l in liaisons {
            g.liaison(l.1, x1 - 0.3 * sp, l.2 + l.3 * 0.5 * sp, l.3);
        }
        // Nolets.
        for (xa, xb, n, crochet, y) in nolets {
            let dessus = y < 0.0;
            let y = y.abs();
            let xm = (xa + xb) / 2.0;
            g.texte(Pos2::new(xm, y), n.to_string(), 1.45, Vec2::new(0.5, 0.5), true, true);
            if crochet {
                let sgn = if dessus { 1.0 } else { -1.0 };
                let gap = 0.7 * sp;
                g.ligne(Pos2::new(xa, y), Pos2::new(xm - gap, y), 0.1);
                g.ligne(Pos2::new(xm + gap, y), Pos2::new(xb, y), 0.1);
                g.ligne(Pos2::new(xa, y - 0.05 * sp * sgn), Pos2::new(xa, y + 0.6 * sp * sgn), 0.1);
                g.ligne(Pos2::new(xb, y - 0.05 * sp * sgn), Pos2::new(xb, y + 0.6 * sp * sgn), 0.1);
            }
        }
        // Rangées sous la portée : nuances, puis paroles.
        let bas_notes = g.bas.max(4.0 * sp);
        let mut y_rangee = (bas_notes + 1.0 * sp).max(5.6 * sp);
        if self.o.nuances && !nuances.is_empty() {
            let y = y_rangee + 0.9 * sp;
            for (x, n) in &nuances {
                let n = n.as_str();
                let (texte, gras) = match n.trim_end_matches('.') {
                    "cresc" => ("cresc.".to_string(), false),
                    "dim" | "decresc" => ("dim.".to_string(), false),
                    autre => (autre.to_string(), true),
                };
                g.texte(Pos2::new(*x - 0.3 * sp, y), texte, if gras { 1.95 } else { 1.5 }, Vec2::new(0.0, 0.5), gras, true);
            }
            y_rangee = y + 1.4 * sp;
        }
        if self.o.paroles && !paroles.is_empty() {
            let y = y_rangee + 0.9 * sp;
            let taille = 1.6 * sp;
            for (j, (x, p)) in paroles.iter().enumerate() {
                let tiret = p.ends_with('-');
                let texte = p.trim_end_matches('-');
                g.texte(Pos2::new(*x, y), texte, 1.6, Vec2::new(0.5, 0.5), false, false);
                if tiret {
                    let fin = x + largeur_texte(texte, taille) / 2.0;
                    let suivant = paroles.get(j + 1).map(|(x2, t2)| x2 - largeur_texte(t2.trim_end_matches('-'), taille) / 2.0).unwrap_or(fin + 2.0 * sp);
                    let xm = (fin + suivant) / 2.0;
                    if suivant - fin > 0.6 * sp {
                        g.ligne(Pos2::new(xm - 0.3 * sp, y + 0.05 * sp), Pos2::new(xm + 0.3 * sp, y + 0.05 * sp), 0.12);
                    }
                }
            }
        }
        // Au-dessus : symboles d'accords, tempo, numéro de mesure.
        let haut_notes = g.haut.min(0.0);
        let mut y_dessus = (haut_notes - 0.9 * sp).min(-1.6 * sp);
        if !accords.is_empty() {
            let y = y_dessus - 0.6 * sp;
            for (x, a) in &accords {
                g.texte(Pos2::new(*x, y), a.clone(), 1.75, Vec2::new(0.0, 0.5), true, false);
            }
            y_dessus = y - 1.3 * sp;
        }
        if !tempos.is_empty() {
            let y = y_dessus - 0.7 * sp;
            for (x, tp, sig) in &tempos {
                // Noire (ou noire pointée en mesure composée) = tempo.
                let compose = sig.1 == 8 && sig.0 % 3 == 0 && sig.0 > 3;
                let c = Pos2::new(*x + 0.45 * sp, y + 0.35 * sp);
                g.ellipse(c, 0.42 * sp, 0.31 * sp, -0.38, None);
                g.ligne(Pos2::new(c.x + 0.37 * sp, c.y), Pos2::new(c.x + 0.37 * sp, c.y - 2.3 * sp), 0.1);
                let mut xt = c.x + 0.9 * sp;
                let valeur = if compose {
                    g.disque(Pos2::new(c.x + 0.8 * sp, c.y), 0.14 * sp);
                    xt += 0.4 * sp;
                    tp / 1.5
                } else {
                    *tp
                };
                g.texte(Pos2::new(xt, y - 0.2 * sp), format!("= {}", super::fmt_nombre((valeur * 10.0).round() / 10.0)), 1.55, Vec2::new(0.0, 0.5), true, false);
            }
        }
        if haut_du_systeme && !sys.premier && self.o.numeros {
            if let Some(pm) = pos.first() {
                if let Some(mes) = p.mesures.get(pm.k) {
                    g.texte(Pos2::new(pm.x0 + 0.1 * sp, -1.4 * sp), mes.numero.to_string(), 1.15, Vec2::new(0.0, 1.0), false, true);
                }
            }
        }
        g
    }

    fn tempo_avant(&self, k: usize) -> Option<f64> {
        self.portees[0].mesures[..k].iter().rev().find_map(|m| m.tempo)
    }

    fn composer(&self, titre: Option<&str>, compositeur: Option<&str>) -> Composition {
        let sp = self.sp;
        let mut blocs = Vec::new();
        let mut y = self.marge();
        let largeur = self.o.largeur;
        // Titre.
        let titre = titre.filter(|t| !t.is_empty());
        let compositeur = compositeur.filter(|t| !t.is_empty());
        if titre.is_some() || compositeur.is_some() {
            let mut g = Graveur::new(sp, self.o.couleur);
            let mut yy = y;
            if let Some(t) = titre {
                g.texte(Pos2::new(largeur / 2.0, yy + 1.6 * sp), t, 3.0, Vec2::new(0.5, 0.5), true, false);
                yy += 3.6 * sp;
            }
            if let Some(c) = compositeur {
                g.texte(Pos2::new(largeur - self.marge(), yy + 0.8 * sp), c, 1.55, Vec2::new(1.0, 0.5), false, false);
                yy += 1.8 * sp;
            }
            blocs.push(Bloc { y0: y, y1: yy, prims: g.prims });
            y = yy + 2.0 * sp;
        }
        let systemes = self.couper();
        let mut reperes = Vec::new();
        for sys in &systemes {
            let (x0, x1, pos) = self.placer(sys);
            let mut portees: Vec<Graveur> = Vec::new();
            for s in 0..self.portees.len() {
                portees.push(self.graver_portee(s, sys, x0, x1, &pos, s == 0));
            }
            // Empilement vertical.
            let mut ys: Vec<f32> = Vec::new();
            for (s, g) in portees.iter().enumerate() {
                if s == 0 {
                    ys.push(0.0);
                } else {
                    let prec = &portees[s - 1];
                    let meme_groupe = self.portees[s].groupe.is_some() && self.portees[s].groupe == self.portees[s - 1].groupe;
                    let minimum = if meme_groupe { 8.5 * sp } else { 10.0 * sp };
                    let besoin = prec.bas - g.haut + 1.2 * sp;
                    ys.push(ys[s - 1] + minimum.max(besoin));
                }
            }
            let haut = portees[0].haut.min(-sp);
            let decal_y = y - haut;
            let mut sg = Graveur::new(sp, self.o.couleur);
            let mut bas = 0.0f32;
            for (s, g) in portees.into_iter().enumerate() {
                bas = bas.max(ys[s] + g.bas);
                sg.absorber(g, Vec2::new(0.0, ys[s] + decal_y));
            }
            let y_haut = decal_y;
            let y_bas = decal_y + ys.last().copied().unwrap_or(0.0) + 4.0 * sp;
            // Trait de début de système, accolades, barres traversant les groupes.
            if self.portees.len() > 1 {
                sg.ligne(Pos2::new(x0, y_haut), Pos2::new(x0, y_bas), 0.16);
            }
            for s in 0..self.portees.len() {
                if self.portees[s].tete_groupe && s + 1 < self.portees.len() {
                    let ya = decal_y + ys[s];
                    let yb = decal_y + ys[s + 1] + 4.0 * sp;
                    self.accolade(&mut sg, x0 - 0.5 * sp, ya, yb);
                    for pm in &pos {
                        let xb = if pm.k == self.derniere { pm.x1 - 0.25 * sp } else { pm.x1 };
                        sg.ligne(Pos2::new(xb, ya + 4.0 * sp), Pos2::new(xb, decal_y + ys[s + 1]), if pm.k == self.derniere { 0.5 } else { 0.16 });
                    }
                }
            }
            // Noms des instruments (premier système).
            if self.largeur_noms(sys.premier) > 0.0 {
                let decal_accolade = if self.portees.iter().any(|p| p.groupe.is_some()) { 2.6 * sp } else { 0.6 * sp };
                for s in 0..self.portees.len() {
                    let p = &self.portees[s];
                    if p.groupe.is_some() && !p.tete_groupe {
                        continue;
                    }
                    let yc = if p.tete_groupe && s + 1 < self.portees.len() { decal_y + (ys[s] + ys[s + 1] + 4.0 * sp) / 2.0 } else { decal_y + ys[s] + 2.0 * sp };
                    sg.texte(Pos2::new(x0 - decal_accolade - 0.4 * sp, yc), p.nom.clone(), 1.55, Vec2::new(1.0, 0.5), false, false);
                }
            }
            let y_fin = decal_y + bas;
            for pm in &pos {
                let mes = &self.portees[0].mesures[pm.k];
                reperes.push(Repere { debut: mes.debut, fin: mes.debut + mes.duree, x0: pm.x0, x1: pm.x1, colonnes: pm.colonnes.clone(), y0: y_haut - 1.5 * sp, y1: y_bas + 1.5 * sp });
            }
            blocs.push(Bloc { y0: y, y1: y_fin, prims: sg.prims });
            y = y_fin + 2.8 * sp;
        }
        let hauteur = y + self.marge() - 2.8 * sp;
        Composition { largeur, hauteur, blocs, reperes }
    }

    fn accolade(&self, g: &mut Graveur, x: f32, ya: f32, yb: f32) {
        let sp = self.sp;
        let h = yb - ya;
        let m = (ya + yb) / 2.0;
        let pts = |sens: f32| -> Vec<(Pos2, f32)> {
            // De la pointe (milieu) vers un bout.
            let t = Trace::de(-0.55, 0.0, 0.02)
                .c((-0.05, 0.03 * sens), (0.05, 0.12 * sens), (0.0, 0.25 * sens, 0.14))
                .c((-0.06, 0.38 * sens), (-0.15, 0.45 * sens), (0.25, 0.5 * sens, 0.02));
            t.0.iter().map(|&(px, py, w)| (Pos2::new(x - 0.9 * sp + px * 2.0 * sp, m + py * h), w * 1.45 * sp * (h / (12.0 * sp)).clamp(0.8, 1.6))).collect()
        };
        g.tracer_px(&pts(-1.0));
        g.tracer_px(&pts(1.0));
    }
}

// ─── Sorties ─────────────────────────────────────────────────────────────

fn couleur_hex(c: Color32) -> String {
    if c.a() == 255 {
        format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b())
    } else {
        let [r, g, b, a] = c.to_srgba_unmultiplied();
        format!("rgba({r},{g},{b},{:.3})", a as f32 / 255.0)
    }
}

fn echapper(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn vers_svg(prims: &[Prim], largeur: f32, hauteur: f32, fond: Color32) -> String {
    let mut s = String::new();
    let _ = writeln!(s, r#"<svg xmlns="http://www.w3.org/2000/svg" width="{l:.0}" height="{h:.0}" viewBox="0 0 {l:.0} {h:.0}">"#, l = largeur, h = hauteur);
    if fond.a() > 0 {
        let _ = writeln!(s, r#"<rect width="100%" height="100%" fill="{}"/>"#, couleur_hex(fond));
    }
    let _ = writeln!(s, r#"<g font-family="DejaVu Serif, Georgia, 'Times New Roman', serif">"#);
    for p in prims {
        match p {
            Prim::Forme { contours, couleur, .. } => {
                let mut d = String::new();
                for c in contours {
                    for (i, q) in c.iter().enumerate() {
                        let _ = write!(d, "{}{:.2} {:.2}", if i == 0 { "M" } else { "L" }, q.x, q.y);
                    }
                    d.push('Z');
                }
                let _ = writeln!(s, r#"<path d="{d}" fill="{}"/>"#, couleur_hex(*couleur));
            }
            Prim::Ligne { a, b, ep, couleur } => {
                let _ = writeln!(s, r#"<line x1="{:.2}" y1="{:.2}" x2="{:.2}" y2="{:.2}" stroke="{}" stroke-width="{:.2}"/>"#, a.x, a.y, b.x, b.y, couleur_hex(*couleur), ep);
            }
            Prim::Texte { p, texte, taille, couleur, ancre, gras, italique } => {
                let ta = if ancre.x < 0.25 { "start" } else if ancre.x > 0.75 { "end" } else { "middle" };
                // Ligne de base approchée selon l'ancre verticale.
                let y = p.y + taille * (0.78 - ancre.y * 0.86);
                let style = format!("{}{}", if *gras { r#" font-weight="bold""# } else { "" }, if *italique { r#" font-style="italic""# } else { "" });
                let _ = writeln!(s, r#"<text x="{:.2}" y="{:.2}" font-size="{:.2}" fill="{}" text-anchor="{ta}"{style}>{}</text>"#, p.x, y, taille, couleur_hex(*couleur), echapper(texte));
            }
        }
    }
    s.push_str("</g>\n</svg>\n");
    s
}

fn vers_cmds(prims: &[Prim], k: f32, d: Vec2, cmds: &mut Vec<Cmd>) {
    let tr = |p: Pos2| Pos2::new((p.x + d.x) * k, (p.y + d.y) * k);
    for p in prims {
        match p {
            Prim::Forme { contours, triangles, couleur } => {
                let sommets: Vec<(Pos2, Color32)> = triangles.iter().map(|q| (tr(*q), *couleur)).collect();
                let indices: Vec<u32> = (0..sommets.len() as u32).collect();
                cmds.push(Cmd::Maillage { sommets, indices });
                // Contour fin : bords lissés (coupé aux angles aigus : pas de pointes).
                for c in contours {
                    for morceau in contour_lisse(&c.iter().map(|q| tr(*q)).collect::<Vec<_>>()) {
                        cmds.push(Cmd::Poly { points: morceau, ferme: false, style: Style::trait_(0.55, *couleur) });
                    }
                }
            }
            Prim::Ligne { a, b, ep, couleur } => cmds.push(Cmd::Ligne { a: tr(*a), b: tr(*b), epaisseur: (ep * k).max(0.6), couleur: *couleur }),
            Prim::Texte { p, texte, taille, couleur, ancre, gras, .. } => {
                let t = taille * k;
                let base = tr(*p);
                let mut fois = vec![Vec2::ZERO];
                if *gras {
                    fois.push(Vec2::new(t * 0.035, 0.0));
                    fois.push(Vec2::new(t * 0.018, t * 0.012));
                }
                for f in fois {
                    cmds.push(Cmd::Texte { pos: base + f, texte: texte.clone(), taille: t, couleur: *couleur, angle: 0.0, ancre: *ancre, police: None, largeur_max: None });
                }
            }
        }
    }
}

/// Contour fermé → lignes ouvertes, sans points doublés et coupées aux
/// angles aigus (le trait d'egui y ferait des pointes).
fn contour_lisse(c: &[Pos2]) -> Vec<Vec<Pos2>> {
    let mut pts: Vec<Pos2> = Vec::with_capacity(c.len() + 1);
    for p in c {
        if pts.last().is_none_or(|q: &Pos2| (*q - *p).length() > 0.15) {
            pts.push(*p);
        }
    }
    if pts.len() < 3 {
        return Vec::new();
    }
    pts.push(pts[0]);
    let mut res: Vec<Vec<Pos2>> = Vec::new();
    let mut courant = vec![pts[0]];
    for i in 1..pts.len() {
        courant.push(pts[i]);
        if i + 1 < pts.len() {
            let a = (pts[i] - pts[i - 1]).normalized();
            let b = (pts[i + 1] - pts[i]).normalized();
            if a.dot(b) < 0.2 {
                res.push(std::mem::take(&mut courant));
                courant.push(pts[i]);
            }
        }
    }
    if courant.len() >= 2 {
        res.push(courant);
    }
    res
}

impl Composition {
    /// Pages : (hauteur, primitives) ; une seule si `hauteur_page` est None.
    fn pages(&self, hauteur_page: Option<f32>, marge: f32) -> Vec<(f32, Vec<Prim>)> {
        let Some(hp) = hauteur_page else {
            return vec![(self.hauteur, self.blocs.iter().flat_map(|b| b.prims.iter().cloned()).collect())];
        };
        let mut pages: Vec<(f32, Vec<Prim>)> = Vec::new();
        let mut courante: Vec<Prim> = Vec::new();
        let mut y = marge;
        for b in &self.blocs {
            let h = b.y1 - b.y0;
            if y + h > hp - marge && !courante.is_empty() {
                pages.push((hp, std::mem::take(&mut courante)));
                y = marge;
            }
            let d = Vec2::new(0.0, y - b.y0);
            for p in &b.prims {
                let mut p = p.clone();
                p.decaler(d);
                courante.push(p);
            }
            y += h + (b.y1 - b.y0).min(0.0) + marge * 0.6;
        }
        if !courante.is_empty() {
            pages.push((hp, courante));
        }
        pages
    }

    /// Position du curseur d'écoute au temps `t` (en noires).
    fn curseur(&self, t: f64) -> Option<(f32, f32, f32)> {
        let r = self.reperes.iter().find(|r| morceau::reel(r.debut) <= t && t < morceau::reel(r.fin))?;
        let mut pts: Vec<(f64, f32)> = r.colonnes.iter().map(|c| (morceau::reel(c.0), c.1)).collect();
        pts.push((morceau::reel(r.fin), r.x1 - 0.5));
        let mut x = pts[0].1;
        for w in pts.windows(2) {
            if t >= w[0].0 && t <= w[1].0 {
                let f = if w[1].0 > w[0].0 { ((t - w[0].0) / (w[1].0 - w[0].0)) as f32 } else { 0.0 };
                x = w[0].1 + (w[1].1 - w[0].1) * f;
                break;
            }
        }
        if t < pts[0].0 {
            x = r.x0;
        }
        Some((x, r.y0, r.y1))
    }
}

pub fn composer(m: &Morceau, o: &Options) -> Result<Composition, String> {
    let g = Graveuse::new(m, o)?;
    let titre = o.titre.clone().or_else(|| m.titre.clone());
    let compositeur = o.compositeur.clone().or_else(|| m.compositeur.clone());
    let c = g.composer(titre.as_deref(), compositeur.as_deref());
    if o.ajuster && o.page.is_none() {
        let systemes = g.couper();
        if systemes.len() == 1 && systemes[0].court {
            // Largeur utile : la musique, et le titre s'il est plus large.
            let mut droite = 0.0f32;
            let mut texte_max = 0.0f32;
            for b in &c.blocs {
                for p in &b.prims {
                    match p {
                        Prim::Forme { contours, .. } => {
                            for q in contours.iter().flatten() {
                                droite = droite.max(q.x);
                            }
                        }
                        Prim::Ligne { a, b, .. } => droite = droite.max(a.x.max(b.x)),
                        Prim::Texte { texte, taille, .. } => texte_max = texte_max.max(texte.chars().count() as f32 * taille * 0.58),
                    }
                }
            }
            let marge = g.marge();
            let utile = (droite + marge).max(texte_max + 3.0 * marge).ceil();
            if utile < o.largeur * 0.95 {
                let mut o2 = o.clone();
                o2.largeur = utile.max(200.0);
                o2.ajuster = false;
                return composer(m, &o2);
            }
        }
    }
    Ok(c)
}

fn marge_pages(o: &Options) -> f32 {
    (2.5 * o.interligne).max(16.0)
}

pub fn svg(m: &Morceau, o: &Options) -> String {
    match composer(m, o) {
        Ok(c) => {
            let pages = c.pages(None, marge_pages(o));
            let (h, prims) = &pages[0];
            vers_svg(prims, c.largeur, *h, o.fond)
        }
        Err(e) => format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"400\" height=\"40\"><text x=\"10\" y=\"25\">{}</text></svg>\n", echapper(&e)),
    }
}

/// Fichiers de pages : « nom.png », ou « nom_1.png », « nom_2.png »…
fn noms_pages(chemin: &str, n: usize) -> Vec<String> {
    if n <= 1 {
        return vec![chemin.to_string()];
    }
    let p = std::path::Path::new(chemin);
    let ext = p.extension().map(|e| e.to_string_lossy().to_string()).unwrap_or_else(|| "png".into());
    let racine = chemin[..chemin.len() - ext.len() - 1].to_string();
    (1..=n).map(|i| format!("{racine}_{i}.{ext}")).collect()
}

pub fn svg_fichiers(m: &Morceau, o: &Options, chemin: &str) -> Result<Vec<String>, String> {
    let c = composer(m, o)?;
    let pages = c.pages(o.page, marge_pages(o));
    let noms = noms_pages(chemin, pages.len());
    for ((h, prims), nom) in pages.iter().zip(&noms) {
        std::fs::write(nom, vers_svg(prims, c.largeur, *h, o.fond)).map_err(|e| format!("« {nom} » : {e}"))?;
    }
    Ok(noms)
}

pub fn png(m: &Morceau, o: &Options, chemin: &str) -> Result<(), String> {
    png_fichiers(m, o, chemin).map(|_| ())
}

pub fn png_fichiers(m: &Morceau, o: &Options, chemin: &str) -> Result<Vec<String>, String> {
    let c = composer(m, o)?;
    // Très longue partition : découpée en pages (limite des images).
    let mut page = o.page;
    if page.is_none() && c.hauteur * o.echelle > 16000.0 {
        page = Some(c.largeur * std::f32::consts::SQRT_2);
    }
    let pages = c.pages(page, marge_pages(o));
    let noms = noms_pages(chemin, pages.len());
    for ((h, prims), nom) in pages.iter().zip(&noms) {
        let k = o.echelle.min(16000.0 / h.max(1.0)).min(16000.0 / c.largeur.max(1.0));
        let mut cmds = vec![Cmd::Effacer(o.fond)];
        vers_cmds(prims, k, Vec2::ZERO, &mut cmds);
        crate::jeu::rendre_png(Vec2::new((c.largeur * k).round(), (h * k).round()), o.fond, &cmds, nom)?;
    }
    Ok(noms)
}

// ─── Fenêtre ─────────────────────────────────────────────────────────────

/// Fenêtre de la partition : molette ou flèches = défiler, +/− = zoom,
/// Espace = écouter (curseur), S = enregistrer en PNG, Échap = fermer.
pub fn afficher(m: &Morceau, o: &Options) -> Result<(), String> {
    let titre_fenetre = format!("Fari — {}", m.titre.clone().unwrap_or_else(|| "partition".into()));
    let mut o = o.clone();
    o.ajuster = false;
    let taille0 = Vec2::new(o.largeur.clamp(500.0, 1280.0), 760.0);
    let mut zoom = 1.0f32;
    let mut defil = 0.0f32;
    let mut cache: Option<(f32, f32, Composition)> = None;
    let mut lecture: Option<(u64, std::time::Instant)> = None;
    let mut volume = CurseurVolume::default();
    let mut fermer = false;
    let mut message: Option<(String, std::time::Instant)> = None;
    let interligne0 = o.interligne;
    let fond = o.fond;
    let mut erreur: Option<String> = None;
    let r = crate::jeu::visualiser(&titre_fenetre, taille0, fond, &mut |taille, evenements| {
        if fermer || erreur.is_some() {
            return None;
        }
        let mut molette = 0.0f32;
        let mut jouer = false;
        let mut sauver = false;
        let rail = volume::rail(taille.x - 10.0, taille.y - 12.0);
        for e in evenements {
            if volume.evenement(e, rail) {
                continue;
            }
            match e {
                egui::Event::MouseWheel { delta, unit, modifiers, .. } => {
                    let d = match unit {
                        egui::MouseWheelUnit::Point => delta.y,
                        egui::MouseWheelUnit::Line => delta.y * 40.0,
                        egui::MouseWheelUnit::Page => delta.y * taille.y,
                    };
                    if modifiers.ctrl || modifiers.command {
                        zoom = (zoom * if d > 0.0 { 1.1 } else { 1.0 / 1.1 }).clamp(0.4, 4.0);
                    } else {
                        molette += d;
                    }
                }
                egui::Event::Zoom(z) => zoom = (zoom * z).clamp(0.4, 4.0),
                egui::Event::Key { key, pressed: true, .. } => match key {
                    egui::Key::Escape | egui::Key::Q => fermer = true,
                    egui::Key::ArrowDown | egui::Key::J => molette -= 60.0,
                    egui::Key::ArrowUp | egui::Key::K => molette += 60.0,
                    egui::Key::PageDown => molette -= taille.y * 0.9,
                    egui::Key::PageUp => molette += taille.y * 0.9,
                    egui::Key::Home => defil = 0.0,
                    egui::Key::End => defil = f32::INFINITY,
                    egui::Key::Plus | egui::Key::Equals => zoom = (zoom * 1.15).min(4.0),
                    egui::Key::Minus => zoom = (zoom / 1.15).max(0.4),
                    egui::Key::Num0 => zoom = 1.0,
                    egui::Key::Space | egui::Key::P => jouer = true,
                    egui::Key::S => sauver = true,
                    _ => {}
                },
                _ => {}
            }
        }
        if fermer {
            return None;
        }
        // Mise en page à la largeur de la fenêtre.
        let besoin = cache.as_ref().is_none_or(|(l, z, _)| (l - taille.x).abs() > 0.5 || (z - zoom).abs() > 1e-4);
        if besoin {
            o.largeur = taille.x.max(200.0);
            o.interligne = interligne0 * zoom;
            match composer(m, &o) {
                Ok(c) => cache = Some((taille.x, zoom, c)),
                Err(e) => {
                    erreur = Some(e);
                    return None;
                }
            }
        }
        let c = &cache.as_ref().expect("composition").2;
        let max_defil = (c.hauteur - taille.y).max(0.0);
        defil = (defil - molette).clamp(0.0, max_defil);
        // Écoute.
        if jouer {
            match lecture.take() {
                Some((id, _)) => crate::jeu::son::arreter_voix(id, 0.05),
                None => match super::direct::jouer_morceau(m, 0.0, 1.0, true) {
                    Ok(id) => lecture = Some((id, std::time::Instant::now())),
                    Err(e) => message = Some((format!("son : {e}"), std::time::Instant::now())),
                },
            }
        }
        if let Some((id, _)) = lecture {
            if !crate::jeu::son::voix_en_cours(id) {
                lecture = None;
            }
        }
        if sauver {
            let nom = nom_libre("partition", "png");
            let mut o2 = o.clone();
            o2.largeur = o.largeur;
            message = Some(match png(m, &o2, &nom) {
                Ok(()) => (format!("enregistrée : {nom}"), std::time::Instant::now()),
                Err(e) => (format!("erreur : {e}"), std::time::Instant::now()),
            });
        }
        let mut curseur = None;
        if let Some((_, debut)) = lecture {
            let t = m.temps_de(debut.elapsed().as_secs_f64());
            if let Some((x, y0, y1)) = c.curseur(t) {
                // Suivre le curseur.
                if y1 > defil + taille.y || y0 < defil {
                    defil = (y0 - 20.0).clamp(0.0, max_defil);
                }
                curseur = Some((x, y0, y1));
            }
        }
        let mut cmds = vec![Cmd::Effacer(fond)];
        for b in &c.blocs {
            if b.y1 + 40.0 < defil || b.y0 - 40.0 > defil + taille.y {
                continue;
            }
            vers_cmds(&b.prims, 1.0, Vec2::new(0.0, -defil), &mut cmds);
        }
        if let Some((x, y0, y1)) = curseur {
            cmds.push(Cmd::Rect {
                rect: egui::Rect::from_min_max(Pos2::new(x - 1.5, y0 - defil), Pos2::new(x + 1.5, y1 - defil)),
                arrondi: 1.5,
                angle: 0.0,
                style: Style::plein(Color32::from_rgba_unmultiplied(30, 110, 230, 150)),
            });
        }
        // Barre d'aide.
        let aide = match &message {
            Some((t, quand)) if quand.elapsed().as_secs_f32() < 4.0 => t.clone(),
            _ => "Espace : écouter · molette / flèches : défiler · +/− : zoom · S : PNG · Échap : fermer".to_string(),
        };
        let bas = taille.y;
        let bandeau = |x0: f32, opacite: u8, cmds: &mut Vec<Cmd>| cmds.push(Cmd::Rect { rect: egui::Rect::from_min_max(Pos2::new(x0, bas - 24.0), Pos2::new(taille.x, bas)), arrondi: 0.0, angle: 0.0, style: Style::plein(Color32::from_rgba_unmultiplied(240, 240, 236, opacite)) });
        bandeau(0.0, 235, &mut cmds);
        cmds.push(Cmd::Texte { pos: Pos2::new(10.0, bas - 12.0), texte: aide, taille: 13.0, couleur: Color32::from_gray(70), angle: 0.0, ancre: Vec2::new(0.0, 0.5), police: None, largeur_max: None });
        // Fenêtre étroite : le volume passe devant la fin de l'aide.
        bandeau(taille.x - volume::LARGEUR - 12.0, 255, &mut cmds);
        volume.dessiner(&mut cmds, rail, &volume::Couleurs { texte: Color32::from_gray(70), rail: Color32::from_gray(200), plein: Color32::from_rgb(30, 110, 230) });
        Some(cmds)
    });
    if let Some((id, _)) = lecture {
        crate::jeu::son::arreter_voix(id, 0.05);
    }
    if let Some(e) = erreur {
        return Err(e);
    }
    r
}

fn nom_libre(base: &str, ext: &str) -> String {
    let mut k = 1;
    loop {
        let nom = if k == 1 { format!("{base}.{ext}") } else { format!("{base}_{k}.{ext}") };
        if !std::path::Path::new(&nom).exists() {
            return nom;
        }
        k += 1;
    }
}

// ─── Fonctions Fari ──────────────────────────────────────────────────────

fn morceau_et_options(a: &[Value], quoi: &str, propres: Noms) -> FariResult<(Morceau, IndexMap<String, Value>)> {
    let o = options(a, 1);
    let texte: Noms = if matches!(a.first(), Some(Value::Str(_))) { super::api_morceau::TEXTE } else { &[] };
    verifier_options(&o, quoi, &[OPTIONS, propres, texte])?;
    let m = match a.first() {
        Some(Value::Str(s)) => super::api_morceau::lire_texte(s, &o, None)?,
        _ => super::valeur::morceau_arg(a, 0, quoi)?,
    };
    Ok((m, o))
}

fn partition_f(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (m, o) = morceau_et_options(a, "partition", &[&["fichier", "chemin"]])?;
    let opts = Options::depuis(&o);
    // Fichier demandé : enregistrer au lieu d'afficher.
    if let Some(Value::Str(chemin)) = opt(&o, &["fichier", "chemin"]) {
        let bas = chemin.to_lowercase();
        let noms = if bas.ends_with(".svg") { svg_fichiers(&m, &opts, chemin) } else { png_fichiers(&m, &opts, chemin) }.map_err(|e| err(format!("partition : {e}")))?;
        return Ok(Value::Str(noms[0].clone()));
    }
    afficher(&m, &opts).map_err(|e| err(format!("partition : {e}")))?;
    Ok(Value::Null)
}

fn partition_svg_f(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (m, o) = morceau_et_options(a, "partition_svg", &[])?;
    let opts = Options::depuis(&o);
    let c = composer(&m, &opts).map_err(|e| err(format!("partition_svg : {e}")))?;
    let pages = c.pages(None, marge_pages(&opts));
    Ok(Value::Str(vers_svg(&pages[0].1, c.largeur, pages[0].0, opts.fond)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::musique::notation;
    use crate::musique::synthe::instrument;

    fn morceau(texte: &str, prog: u8) -> Morceau {
        let p = notation::lire(texte, &Default::default()).unwrap();
        let mut m = Morceau::default();
        let mut piste = Piste::new("essai", instrument::gm(prog));
        piste.evenements = p.evenements.clone();
        piste.accords = p.accords.clone();
        m.pistes.push(piste);
        p.regler_morceau(&mut m);
        m
    }

    #[test]
    fn svg_complet() {
        let m = morceau("tempo:96 mesure:3/4 tonalite:ré_majeur fa#4:1 sol la | si:1/2 la sol fa# mi ré | 3(do#:1/2 ré mi) fa#:2 | ré:3 |", 0);
        let s = svg(&m, &Options::default());
        assert!(s.starts_with("<svg"), "{s}");
        assert!(s.contains("<path"));
        // Chiffrage 3/4 et tempo.
        assert!(s.contains(">3</text>") && s.contains(">4</text>"));
        assert!(s.contains("= 96"));
    }

    #[test]
    fn systemes_et_reperes() {
        let texte = "do4:1 ré mi fa | ".repeat(40);
        let m = morceau(&texte, 0);
        let o = Options { largeur: 800.0, ..Default::default() };
        let c = composer(&m, &o).unwrap();
        // Plusieurs systèmes, un repère par mesure.
        assert!(c.blocs.len() > 3, "{}", c.blocs.len());
        assert_eq!(c.reperes.len(), 40);
        let (x, _, _) = c.curseur(4.5).unwrap();
        assert!(x > c.reperes[1].x0 && x < c.reperes[1].x1);
        // Pages.
        let pages = c.pages(Some(500.0), 20.0);
        assert!(pages.len() > 1);
    }

    #[test]
    fn piano_sur_deux_portees() {
        let mut m = morceau("<do2 sol2>:2 <mi4 sol4 do5>:2 | <fa2 do3>:2 <la4 do5 fa5>:2 |", 0);
        m.pistes[0].nom = "piano".into();
        let o = Options::default();
        let g = Graveuse::new(&m, &o).unwrap();
        assert_eq!(g.portees.len(), 2);
        assert_eq!(g.portees[0].cle, Cle::Sol);
        assert_eq!(g.portees[1].cle, Cle::Fa);
    }

    #[test]
    fn png_ecrit() {
        let m = morceau("do4:1/2 ré mi fa sol:1 la:1/4 si do5:1/2 | do5:4 |", 40);
        let dir = std::env::temp_dir().join(format!("fari_partition_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let chemin = dir.join("essai.png");
        png(&m, &Options { echelle: 1.0, ..Default::default() }, chemin.to_str().unwrap()).unwrap();
        assert!(std::fs::metadata(&chemin).unwrap().len() > 1000);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn colonnes_d_alterations() {
        // Do#, Mi♭, Sol# serrés : deux colonnes au moins.
        let c = colonnes_alterations(&[(0, Some(1)), (2, Some(-1)), (4, Some(1))]);
        assert!(c.iter().any(|x| *x > 0));
        let c = colonnes_alterations(&[(0, Some(1)), (7, Some(1))]);
        assert_eq!(c, vec![0, 0]);
    }
}
