//! Courbes : fonctions, courbes paramétrées et polaires, courbes implicites,
//! nuages de points, histogrammes. Affichage dans une fenêtre (molette :
//! zoom, glisser : déplacer, double-clic ou Origine : vue de départ) ou
//! enregistrement en PNG (rendu logiciel des jeux) ou SVG.
//!
//! `tracer(f, a, b)` fait tout d'un coup ; pour composer une figure :
//! `figure({…})`, puis `courbe`, `nuage`, `histogramme`…, puis
//! `afficher_figure()` ou `enregistrer_figure("courbe.png")`.

use std::cell::RefCell;
use std::fmt::Write as _;

use egui::{Color32, Pos2, Rect, Vec2};
use indexmap::IndexMap;

use super::api::{arg, options, reel, reels_liste};
use super::sym;
use super::{err, Api, Fct, Quand};
use crate::error::FariResult;
use crate::interpreter::Interpreter;
use crate::jeu::dessin::{Cmd, Style};
use crate::value::Value;

type Entree = (&'static [&'static str], Api, Quand);

pub(super) static TABLE: &[Entree] = &[
    (&["tracer"], tracer, Quand::Toujours),
    (&["figure", "nouvelle_figure"], figure, Quand::Toujours),
    (&["courbe"], courbe, Quand::Toujours),
    (&["courbe_parametrique"], courbe_parametrique, Quand::Toujours),
    (&["courbe_polaire"], courbe_polaire, Quand::Toujours),
    (&["courbe_implicite"], courbe_implicite, Quand::Toujours),
    (&["nuage", "nuage_points"], nuage, Quand::Toujours),
    (&["histogramme"], histogramme, Quand::Toujours),
    (&["segment"], segment, Quand::Toujours),
    (&["placer_point"], placer_point, Quand::Toujours),
    (&["texte_figure"], texte_figure, Quand::Toujours),
    (&["afficher_figure"], afficher_figure, Quand::Toujours),
    (&["enregistrer_figure"], enregistrer_figure, Quand::Toujours),
];

/// Couleurs des séries, dans cet ordre (palette validée daltonisme, fond blanc).
const PALETTE: [Color32; 8] = [
    Color32::from_rgb(0x25, 0x7d, 0xe0), Color32::from_rgb(0xf4, 0x72, 0x30),
    Color32::from_rgb(0x00, 0xb8, 0x94), Color32::from_rgb(0xf2, 0xa6, 0x00),
    Color32::from_rgb(0xee, 0x7f, 0xac), Color32::from_rgb(0x00, 0x8a, 0x17),
    Color32::from_rgb(0x6a, 0x4c, 0xe2), Color32::from_rgb(0xec, 0x46, 0x47),
];
const FOND: Color32 = Color32::WHITE;
const TEXTE: Color32 = Color32::from_rgb(0x19, 0x19, 0x19);
const TEXTE_2: Color32 = Color32::from_rgb(0x66, 0x66, 0x66);
const GRILLE: Color32 = Color32::from_rgb(0xec, 0xec, 0xec);
const AXES: Color32 = Color32::from_rgb(0x8c, 0x8c, 0x8c);

#[derive(Clone)]
enum Forme {
    Fonction { f: Fct, a: Option<f64>, b: Option<f64> },
    Parametrique { fx: Fct, fy: Option<Fct>, t0: f64, t1: f64 },
    Polaire { r: Fct, t0: f64, t1: f64 },
    Implicite { f: Fct },
    /// Points ; `erreurs` : demi-largeurs des barres d'erreur (x, y), ou vide.
    Points { pts: Vec<(f64, f64)>, relier: bool, erreurs: Vec<(f64, f64)> },
    /// Ligne brisée sans marqueurs (modèle ajusté, données reliées).
    Polyligne { pts: Vec<(f64, f64)> },
    Barres { barres: Vec<(f64, f64, f64)> },
    Segment { a: (f64, f64), b: (f64, f64) },
    Point { p: (f64, f64), nom: Option<String> },
    Texte { p: (f64, f64), texte: String },
    /// Petits traits verticaux (suivis arrêtés sur une courbe de survie).
    Marques { pts: Vec<(f64, f64)> },
    /// Carré plein, de `cote` pixels (poids d'une étude).
    Carre { p: (f64, f64), cote: f32 },
    /// Losange plein : ses deux pointes et son centre (effet moyen).
    Losange { x: [f64; 3], y: f64, demi: f32 },
    /// Droite sur toute la largeur (ou la hauteur) du cadre.
    Droite { verticale: bool, v: f64 },
    /// Bande claire entre deux ordonnées, sur toute la largeur.
    Bande { y0: f64, y1: f64 },
}

/// Durées de suivi d'un groupe : sous l'axe des x, combien de sujets sont
/// encore suivis à chaque graduation.
#[derive(Clone)]
struct Suivi {
    nom: Option<String>,
    couleur: Color32,
    /// En ordre croissant.
    temps: Vec<f64>,
}

#[derive(Clone)]
struct Trace {
    forme: Forme,
    couleur: Color32,
    epaisseur: f32,
    pointilles: bool,
    nom: Option<String>,
}

#[derive(Clone)]
struct Figure {
    titre: Option<String>,
    traces: Vec<Trace>,
    x: (Option<f64>, Option<f64>),
    y: (Option<f64>, Option<f64>),
    taille: Vec2,
    grille: bool,
    axes: bool,
    orthonorme: bool,
    legende: bool,
    etiquette_x: Option<String>,
    etiquette_y: Option<String>,
    graduations_pi: bool,
    series: usize,
    /// Échelles logarithmiques (base 10).
    log_x: bool,
    log_y: bool,
    /// Les ordonnées sont opposées à ce qu'on lit : 0 en haut.
    y_oppose: bool,
    /// Noms à gauche, à la place des graduations de y.
    categories: Vec<(f64, String)>,
    /// Textes à droite du cadre.
    notes: Vec<(f64, String)>,
    suivis: Vec<Suivi>,
}

impl Default for Figure {
    fn default() -> Self {
        Figure {
            titre: None, traces: Vec::new(), x: (None, None), y: (None, None),
            taille: Vec2::new(800.0, 560.0), grille: true, axes: true, orthonorme: false, legende: true,
            etiquette_x: None, etiquette_y: None, graduations_pi: false, series: 0, log_x: false, log_y: false, y_oppose: false,
            categories: Vec::new(), notes: Vec::new(), suivis: Vec::new(),
        }
    }
}

thread_local! {
    static FIGURE: RefCell<Figure> = RefCell::new(Figure::default());
}

fn avec<R>(f: impl FnOnce(&mut Figure) -> R) -> R { FIGURE.with(|c| f(&mut c.borrow_mut())) }

// ─── Options ─────────────────────────────────────────────────────────────

fn opt<'a>(o: &'a IndexMap<String, Value>, noms: &[&str]) -> Option<&'a Value> {
    noms.iter().find_map(|n| o.get(*n)).filter(|v| !matches!(v, Value::Null))
}

fn opt_reel(o: &IndexMap<String, Value>, noms: &[&str]) -> FariResult<Option<f64>> {
    opt(o, noms).map(super::valeur_reelle).transpose()
}

fn opt_texte(o: &IndexMap<String, Value>, noms: &[&str]) -> Option<String> {
    opt(o, noms).map(|v| v.to_display())
}

/// Multiple rationnel de π (pour graduer en π).
fn multiple_de_pi(v: &Value) -> bool {
    match v {
        Value::Sym(s) => {
            let q = sym::divise((**s).clone(), sym::pi());
            q.nb().is_some_and(|n| matches!(n, sym::Nb::Q(_)))
        }
        _ => false,
    }
}

fn appliquer_options_figure(fig: &mut Figure, o: &IndexMap<String, Value>) -> FariResult<()> {
    if let Some(t) = opt_texte(o, &["titre"]) { fig.titre = Some(t); }
    if let Some(v) = opt_reel(o, &["xmin"])? { fig.x.0 = Some(v); }
    if let Some(v) = opt_reel(o, &["xmax"])? { fig.x.1 = Some(v); }
    if let Some(v) = opt_reel(o, &["ymin"])? { fig.y.0 = Some(v); }
    if let Some(v) = opt_reel(o, &["ymax"])? { fig.y.1 = Some(v); }
    if opt(o, &["xmin", "xmax"]).is_some_and(multiple_de_pi) { fig.graduations_pi = true; }
    if let Some(v) = opt_reel(o, &["largeur"])? { fig.taille.x = v.clamp(100.0, 8000.0) as f32; }
    if let Some(v) = opt_reel(o, &["hauteur"])? { fig.taille.y = v.clamp(100.0, 8000.0) as f32; }
    if let Some(v) = opt(o, &["grille"]) { fig.grille = v.is_truthy(); }
    if let Some(v) = opt(o, &["axes"]) { fig.axes = v.is_truthy(); }
    if let Some(v) = opt(o, &["orthonorme", "repere_orthonorme"]) { fig.orthonorme = v.is_truthy(); }
    if let Some(v) = opt(o, &["legende"]) { fig.legende = v.is_truthy(); }
    if let Some(v) = opt(o, &["graduations_pi", "pi"]) { fig.graduations_pi = v.is_truthy(); }
    if let Some(t) = opt_texte(o, &["etiquette_x", "nom_x"]) { fig.etiquette_x = Some(t); }
    if let Some(t) = opt_texte(o, &["etiquette_y", "nom_y"]) { fig.etiquette_y = Some(t); }
    let echelle = |noms: &[&str], log: &[&str]| -> Option<bool> {
        if let Some(v) = opt(o, log) { return Some(v.is_truthy()); }
        opt_texte(o, noms).map(|e| matches!(e.to_lowercase().as_str(), "log" | "log10" | "logarithmique"))
    };
    if let Some(b) = echelle(&["echelle_x", "échelle_x"], &["log_x"]) { fig.log_x = b; }
    if let Some(b) = echelle(&["echelle_y", "échelle_y"], &["log_y"]) { fig.log_y = b; }
    Ok(())
}

/// Style d'un tracé : couleur suivante de la palette sauf `"couleur"`.
fn style(fig: &mut Figure, o: &IndexMap<String, Value>, forme: Forme, nom_defaut: Option<String>) -> FariResult<Trace> {
    let couleur = match opt(o, &["couleur"]) {
        Some(c) => crate::jeu::couleur::couleur(c, "courbe", 0)?,
        None => {
            let c = PALETTE[fig.series % PALETTE.len()];
            fig.series += 1;
            c
        }
    };
    Ok(Trace {
        forme,
        couleur,
        epaisseur: opt_reel(o, &["epaisseur"])?.unwrap_or(2.0).clamp(0.5, 20.0) as f32,
        pointilles: opt(o, &["pointilles", "tirets"]).is_some_and(Value::is_truthy),
        nom: opt_texte(o, &["nom", "legende"]).or(nom_defaut),
    })
}

/// Nom lisible d'une fonction tracée (pour la légende).
fn nom_de(v: &Value) -> Option<String> {
    match v {
        Value::Sym(s) => Some(sym::affichage::afficher(s)),
        Value::Func(f) if f.name != "<lambda>" => Some(f.name.clone()),
        _ => None,
    }
}

// ─── Fonctions exposées ──────────────────────────────────────────────────

fn figure(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let mut fig = Figure::default();
    appliquer_options_figure(&mut fig, &options(a, 0))?;
    avec(|f| *f = fig);
    Ok(Value::Null)
}

/// Ajoute une ou plusieurs fonctions sur [a, b] (bornes optionnelles).
fn ajouter_fonctions(a: &[Value]) -> FariResult<()> {
    let f = arg(a, 0, "courbe(f, a, b)")?;
    let fonctions: Vec<Value> = match f {
        Value::List(_) => super::elements(f).unwrap_or_default(),
        autre => vec![autre.clone()],
    };
    let (borne_a, borne_b, io) = match (a.get(1), a.get(2)) {
        (Some(x), Some(y)) if !matches!(x, Value::Dict(_)) => (Some(super::valeur_reelle(x)?), Some(super::valeur_reelle(y)?), 3),
        _ => (None, None, 1),
    };
    if let (Some(x), Some(y)) = (borne_a, borne_b) {
        if x.partial_cmp(&y) != Some(std::cmp::Ordering::Less) { return Err(err("courbe(f, a, b) : a < b attendu.")); }
    }
    let o = options(a, io);
    let pi = a.get(1).is_some_and(multiple_de_pi) || a.get(2).is_some_and(multiple_de_pi);
    avec(|fig| -> FariResult<()> {
        if pi { fig.graduations_pi = true; }
        for f in &fonctions {
            let fct = super::api::fonction_reelle(f)?;
            let t = style(fig, &o, Forme::Fonction { f: fct, a: borne_a, b: borne_b }, nom_de(f))?;
            fig.traces.push(t);
        }
        Ok(())
    })
}

fn courbe(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    ajouter_fonctions(a)?;
    Ok(Value::Null)
}

/// `tracer(f, a, b, options)` : nouvelle figure, la courbe, puis affichage
/// (ou fichier si `"fichier"` est donné).
fn tracer(i: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let io = a.iter().position(|v| matches!(v, Value::Dict(_))).unwrap_or(a.len());
    let o = options(a, io);
    let mut fig = Figure::default();
    appliquer_options_figure(&mut fig, &o)?;
    avec(|f| *f = fig);
    ajouter_fonctions(a)?;
    match opt_texte(&o, &["fichier"]) {
        Some(chemin) => enregistrer(i, &chemin),
        None => afficher(i),
    }
}

fn courbe_parametrique(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    // (fx, fy, t0, t1) ou (f → [x, y], t0, t1)
    let deux = matches!(a.get(1), Some(Value::Func(_) | Value::Sym(_)));
    let (fx, fy, i0) = if deux {
        (Fct::depuis(&a[0], None)?, Some(Fct::depuis(&a[1], None)?), 2)
    } else {
        (Fct::depuis(arg(a, 0, "f")?, None)?, None, 1)
    };
    let (t0, t1) = (reel(a, i0, "t0")?, reel(a, i0 + 1, "t1")?);
    let o = options(a, i0 + 2);
    avec(|fig| -> FariResult<()> {
        let t = style(fig, &o, Forme::Parametrique { fx, fy, t0, t1 }, None)?;
        fig.traces.push(t);
        Ok(())
    })?;
    Ok(Value::Null)
}

fn courbe_polaire(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let r = super::api::fonction_reelle(arg(a, 0, "r(θ)")?)?;
    let (t0, t1) = match (a.get(1), a.get(2)) {
        (Some(x), Some(y)) if !matches!(x, Value::Dict(_)) => (super::valeur_reelle(x)?, super::valeur_reelle(y)?),
        _ => (0.0, 2.0 * std::f64::consts::PI),
    };
    let o = options(a, if a.len() > 2 && !matches!(a[1], Value::Dict(_)) { 3 } else { 1 });
    let nom = nom_de(&a[0]).map(|n| format!("r = {n}"));
    avec(|fig| -> FariResult<()> {
        fig.orthonorme = true;
        let t = style(fig, &o, Forme::Polaire { r, t0, t1 }, nom)?;
        fig.traces.push(t);
        Ok(())
    })?;
    Ok(Value::Null)
}

/// `courbe_implicite(F, xmin, xmax, ymin, ymax)` : la courbe F(x, y) = 0.
fn courbe_implicite(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let f = Fct::depuis(arg(a, 0, "F(x, y)")?, None)?;
    if let Fct::Expr(_, vars) = &f {
        if vars.len() != 2 { return Err(err("courbe_implicite : expression de deux inconnues attendue (par exemple x² + y² = 1).")); }
    }
    let bornes = if a.len() >= 5 { Some((reel(a, 1, "xmin")?, reel(a, 2, "xmax")?, reel(a, 3, "ymin")?, reel(a, 4, "ymax")?)) } else { None };
    let o = options(a, if bornes.is_some() { 5 } else { 1 });
    let nom = match &a[0] {
        Value::Sym(s) if !matches!(**s, sym::Sym::Egal(..) | sym::Sym::Ineg(..)) => Some(format!("{} = 0", sym::affichage::afficher(s))),
        autre => nom_de(autre),
    };
    avec(|fig| -> FariResult<()> {
        if let Some((x0, x1, y0, y1)) = bornes {
            fig.x = (fig.x.0.or(Some(x0)), fig.x.1.or(Some(x1)));
            fig.y = (fig.y.0.or(Some(y0)), fig.y.1.or(Some(y1)));
        }
        let t = style(fig, &o, Forme::Implicite { f }, nom)?;
        fig.traces.push(t);
        Ok(())
    })?;
    Ok(Value::Null)
}

fn nuage(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (xs, ux, unite_x) = serie(arg(a, 0, "xs")?, "xs")?;
    let ((ys, uy, unite_y), io) = match a.get(1) {
        Some(v @ (Value::List(_) | Value::Matrice(_))) => (serie(v, "ys")?, 2),
        _ => ((((1..=xs.len()).map(|k| k as f64).collect::<Vec<_>>()), None, String::new()), 1),
    };
    // nuage(ys) seul : abscisses 1, 2, 3…
    let ((xs, ux, unite_x), (ys, uy, unite_y)) = if io == 1 { ((ys, uy, unite_y), (xs, ux, unite_x)) } else { ((xs, ux, unite_x), (ys, uy, unite_y)) };
    if xs.len() != ys.len() { return Err(err("nuage(xs, ys) : listes de même longueur attendues.")); }
    let o = options(a, io);
    let relier = opt(&o, &["relier", "lignes"]).is_some_and(Value::is_truthy);
    let incertitudes = |noms: &[&str], auto: Option<Vec<f64>>| -> FariResult<Option<Vec<f64>>> {
        match opt(&o, noms) {
            Some(v @ (Value::List(_) | Value::Matrice(_))) => {
                let u = serie(v, "incertitudes")?.0;
                if u.len() != xs.len() { return Err(err("nuage : autant d'incertitudes que de points attendues.")); }
                Ok(Some(u))
            }
            Some(v) => Ok(Some(vec![serie_nombre(v)?; xs.len()])),
            None => Ok(auto),
        }
    };
    let ex = incertitudes(&["erreurs_x", "incertitudes_x"], ux)?;
    let ey = incertitudes(&["erreurs_y", "incertitudes_y", "erreurs", "incertitudes"], uy)?;
    let erreurs: Vec<(f64, f64)> = if ex.is_some() || ey.is_some() {
        (0..xs.len()).map(|k| (ex.as_ref().map_or(0.0, |u| u[k].abs()), ey.as_ref().map_or(0.0, |u| u[k].abs()))).collect()
    } else { Vec::new() };
    avec(|fig| -> FariResult<()> {
        // Unités des grandeurs en étiquette des axes (si aucune n'est donnée).
        if fig.etiquette_x.is_none() && !unite_x.is_empty() { fig.etiquette_x = Some(format!("({unite_x})")); }
        if fig.etiquette_y.is_none() && !unite_y.is_empty() { fig.etiquette_y = Some(format!("({unite_y})")); }
        let t = style(fig, &o, Forme::Points { pts: xs.into_iter().zip(ys).collect(), relier, erreurs }, None)?;
        fig.traces.push(t);
        Ok(())
    })?;
    Ok(Value::Null)
}

/// Liste de nombres ou de grandeurs (converties dans l'unité de la
/// première) : valeurs, incertitudes des mesures, unité.
fn serie(v: &Value, quoi: &str) -> FariResult<(Vec<f64>, Option<Vec<f64>>, String)> {
    let e = super::elements(v).ok_or_else(|| err(format!("liste de nombres attendue ({quoi}).")))?;
    let premiere = e.iter().find_map(|x| match x {
        Value::Science(_) => crate::science::en_grandeur(x).filter(|g| !g.unite.est_vide()),
        _ => None,
    });
    let Some(p) = premiere else {
        if e.iter().any(|x| crate::science::en_grandeur(x).is_some_and(|g| !g.inc.is_empty())) {
            let gs: Vec<crate::science::Grandeur> = e.iter().map(|x| crate::science::en_grandeur(x).ok_or_else(|| err(format!("nombres attendus ({quoi}).")))).collect::<FariResult<_>>()?;
            return Ok((gs.iter().map(|g| g.v).collect(), Some(gs.iter().map(|g| g.u()).collect()), String::new()));
        }
        return Ok((e.iter().map(super::valeur_reelle).collect::<FariResult<_>>()?, None, String::new()));
    };
    let mut vals = Vec::with_capacity(e.len());
    let mut incs = Vec::with_capacity(e.len());
    for x in &e {
        let g = crate::science::en_grandeur(x).ok_or_else(|| err(format!("grandeurs attendues ({quoi}).")))?;
        let g = g.convertir(&p.unite).map_err(|m| err(format!("{quoi} : {m}")))?;
        vals.push(g.v);
        incs.push(g.u());
    }
    let a_inc = incs.iter().any(|u| *u > 0.0);
    Ok((vals, a_inc.then_some(incs), p.unite.to_string()))
}

fn serie_nombre(v: &Value) -> FariResult<f64> {
    match crate::science::en_grandeur(v) {
        Some(g) => Ok(g.v),
        None => super::valeur_reelle(v),
    }
}

/// `histogramme(valeurs, classes)` : `classes` = nombre de classes (10 par
/// défaut) ou liste des bornes. Option `"densite": vrai` pour une aire 1.
fn histogramme(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let v = reels_liste(arg(a, 0, "valeurs")?, "valeurs")?;
    let v: Vec<f64> = v.into_iter().filter(|x| x.is_finite()).collect();
    if v.is_empty() { return Err(err("histogramme : aucune valeur.")); }
    let (bornes, io) = match a.get(1) {
        Some(b @ (Value::List(_) | Value::Matrice(_))) => (reels_liste(b, "bornes")?, 2),
        Some(Value::Dict(_)) | None => (Vec::new(), 1),
        Some(_) => {
            let n = super::api::naturel(a, 1, "classes", 10_000)?.max(1) as usize;
            let (lo, hi) = (v.iter().cloned().fold(f64::INFINITY, f64::min), v.iter().cloned().fold(f64::NEG_INFINITY, f64::max));
            let hi = if hi > lo { hi } else { lo + 1.0 };
            ((0..=n).map(|k| lo + (hi - lo) * k as f64 / n as f64).collect(), 2)
        }
    };
    let bornes = if bornes.is_empty() {
        let n = ((v.len() as f64).sqrt().ceil() as usize).clamp(5, 50);
        let (lo, hi) = (v.iter().cloned().fold(f64::INFINITY, f64::min), v.iter().cloned().fold(f64::NEG_INFINITY, f64::max));
        let hi = if hi > lo { hi } else { lo + 1.0 };
        (0..=n).map(|k| lo + (hi - lo) * k as f64 / n as f64).collect()
    } else { bornes };
    if bornes.len() < 2 || bornes.windows(2).any(|w| w[1] <= w[0]) { return Err(err("histogramme : bornes croissantes attendues.")); }
    let o = options(a, io);
    let densite = opt(&o, &["densite"]).is_some_and(Value::is_truthy);
    let n = bornes.len() - 1;
    let mut comptes = vec![0usize; n];
    for x in &v {
        if *x < bornes[0] || *x > bornes[n] { continue; }
        let k = bornes.partition_point(|b| b <= x).saturating_sub(1).min(n - 1);
        comptes[k] += 1;
    }
    let total = v.len() as f64;
    let barres = (0..n).map(|k| {
        let h = if densite { comptes[k] as f64 / total / (bornes[k + 1] - bornes[k]) } else { comptes[k] as f64 };
        (bornes[k], bornes[k + 1], h)
    }).collect();
    let nom = if densite { "fréquences" } else { "effectifs" };
    avec(|fig| -> FariResult<()> {
        let t = style(fig, &o, Forme::Barres { barres }, Some(nom.to_string()))?;
        fig.traces.push(t);
        Ok(())
    })?;
    Ok(Value::Null)
}

fn segment(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (p, q) = ((reel(a, 0, "x0")?, reel(a, 1, "y0")?), (reel(a, 2, "x1")?, reel(a, 3, "y1")?));
    let o = options(a, 4);
    avec(|fig| -> FariResult<()> {
        let t = style(fig, &o, Forme::Segment { a: p, b: q }, None)?;
        fig.traces.push(t);
        Ok(())
    })?;
    Ok(Value::Null)
}

fn placer_point(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let p = (reel(a, 0, "x")?, reel(a, 1, "y")?);
    let (nom, io) = match a.get(2) { Some(Value::Str(s)) => (Some(s.clone()), 3), _ => (None, 2) };
    let o = options(a, io);
    avec(|fig| -> FariResult<()> {
        let t = style(fig, &o, Forme::Point { p, nom: nom.clone() }, None)?;
        fig.traces.push(Trace { nom: None, ..t });
        Ok(())
    })?;
    Ok(Value::Null)
}

fn texte_figure(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let p = (reel(a, 0, "x")?, reel(a, 1, "y")?);
    let texte = arg(a, 2, "texte")?.to_display();
    let o = options(a, 3);
    avec(|fig| -> FariResult<()> {
        let mut t = style(fig, &o, Forme::Texte { p, texte }, None)?;
        if opt(&o, &["couleur"]).is_none() { fig.series -= 1; t.couleur = TEXTE; }
        t.nom = None;
        fig.traces.push(t);
        Ok(())
    })?;
    Ok(Value::Null)
}

fn afficher_figure(i: &mut Interpreter, _: &[Value]) -> FariResult<Value> { afficher(i) }

fn enregistrer_figure(i: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let chemin = arg(a, 0, "enregistrer_figure(chemin)")?.to_display();
    if let Some(Value::Dict(_)) = a.get(1) {
        avec(|fig| appliquer_options_figure(fig, &options(a, 1)))?;
    }
    enregistrer(i, &chemin)
}

// ─── Mise en page ────────────────────────────────────────────────────────

/// Fenêtre des données visible.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Vue { x0: f64, x1: f64, y0: f64, y1: f64 }

enum Prim {
    Ligne { pts: Vec<Pos2>, couleur: Color32, epaisseur: f32, pointilles: bool },
    Rect { r: Rect, fond: Option<Color32>, bord: Option<(f32, Color32)> },
    Disque { c: Pos2, r: f32, fond: Color32, bord: Option<(f32, Color32)> },
    Polygone { pts: Vec<Pos2>, fond: Color32 },
    Texte { p: Pos2, texte: String, taille: f32, couleur: Color32, ancre: Vec2 },
}

struct Cadre { plot: Rect, vue: Vue }

impl Cadre {
    fn px(&self, x: f64, y: f64) -> Pos2 {
        let r = self.plot;
        Pos2::new(
            r.min.x + ((x - self.vue.x0) / (self.vue.x1 - self.vue.x0)) as f32 * r.width(),
            r.max.y - ((y - self.vue.y0) / (self.vue.y1 - self.vue.y0)) as f32 * r.height(),
        )
    }
    fn donnee(&self, p: Pos2) -> (f64, f64) {
        let r = self.plot;
        (
            self.vue.x0 + ((p.x - r.min.x) / r.width()) as f64 * (self.vue.x1 - self.vue.x0),
            self.vue.y0 + ((r.max.y - p.y) / r.height()) as f64 * (self.vue.y1 - self.vue.y0),
        )
    }
}

/// Points (x, y) d'un tracé échantillonné sur [x0, x1], coupés aux
/// discontinuités et aux valeurs non définies.
fn echantillons(i: &mut Interpreter, t: &Trace, vue: &Vue, n: usize) -> FariResult<Vec<Vec<(f64, f64)>>> {
    let mut morceaux: Vec<Vec<(f64, f64)>> = Vec::new();
    let mut courant: Vec<(f64, f64)> = Vec::new();
    let hauteur = (vue.y1 - vue.y0).abs();
    let pousser = |courant: &mut Vec<(f64, f64)>, morceaux: &mut Vec<Vec<(f64, f64)>>, p: Option<(f64, f64)>| {
        match p {
            Some(p) if p.0.is_finite() && p.1.is_finite() => courant.push(p),
            _ => if courant.len() > 1 { morceaux.push(std::mem::take(courant)); } else { courant.clear(); },
        }
    };
    match &t.forme {
        Forme::Fonction { f, a, b } => {
            let lo = a.map_or(vue.x0, |a| a.max(vue.x0));
            let hi = b.map_or(vue.x1, |b| b.min(vue.x1));
            if hi <= lo { return Ok(morceaux); }
            let mut prec: Option<(f64, f64)> = None;
            for k in 0..=n {
                let x = lo + (hi - lo) * k as f64 / n as f64;
                let y = f.reel(i, x)?;
                if let (Some((xp, yp)), true) = (prec, y.is_finite()) {
                    // Saut ou pôle entre deux échantillons : on coupe le tracé.
                    if hauteur > 0.0 && (y - yp).abs() > 0.5 * hauteur {
                        let m = f.reel(i, 0.5 * (x + xp))?;
                        let entre = m.is_finite() && m >= y.min(yp) - 1e-9 * hauteur && m <= y.max(yp) + 1e-9 * hauteur;
                        if !entre { pousser(&mut courant, &mut morceaux, None); }
                    }
                }
                pousser(&mut courant, &mut morceaux, Some((x, y)));
                prec = if y.is_finite() { Some((x, y)) } else { None };
            }
        }
        Forme::Parametrique { fx, fy, t0, t1 } => {
            let n = n.max(1000);
            for k in 0..=n {
                let tt = t0 + (t1 - t0) * k as f64 / n as f64;
                let p = match fy {
                    Some(fy) => (fx.reel(i, tt)?, fy.reel(i, tt)?),
                    None => {
                        let v = fx.vecteur(i, vec![Value::Float(tt)])?;
                        if v.len() != 2 { return Err(err("courbe_parametrique : f(t) doit donner [x, y].")); }
                        (v[0], v[1])
                    }
                };
                pousser(&mut courant, &mut morceaux, Some(p));
            }
        }
        Forme::Polaire { r, t0, t1 } => {
            let n = n.max(1000);
            for k in 0..=n {
                let th = t0 + (t1 - t0) * k as f64 / n as f64;
                let rr = r.reel(i, th)?;
                pousser(&mut courant, &mut morceaux, Some((rr * th.cos(), rr * th.sin())));
            }
        }
        Forme::Points { pts, relier: true, .. } | Forme::Polyligne { pts } => return Ok(vec![pts.clone()]),
        Forme::Segment { a, b } => return Ok(vec![vec![*a, *b]]),
        _ => {}
    }
    if courant.len() > 1 { morceaux.push(courant); }
    Ok(morceaux)
}

/// Segments de la courbe F(x, y) = 0 (carrés marchants).
fn implicite(i: &mut Interpreter, f: &Fct, vue: &Vue, n: usize) -> FariResult<Vec<[(f64, f64); 2]>> {
    let (nx, ny) = (n, n);
    let mut g = vec![vec![0.0f64; ny + 1]; nx + 1];
    let xs: Vec<f64> = (0..=nx).map(|k| vue.x0 + (vue.x1 - vue.x0) * k as f64 / nx as f64).collect();
    let ys: Vec<f64> = (0..=ny).map(|k| vue.y0 + (vue.y1 - vue.y0) * k as f64 / ny as f64).collect();
    for (a, x) in xs.iter().enumerate() {
        for (b, y) in ys.iter().enumerate() {
            g[a][b] = f.reels(i, &[*x, *y])?;
        }
    }
    let mut segs = Vec::new();
    let interp = |p: (f64, f64), q: (f64, f64), vp: f64, vq: f64| -> (f64, f64) {
        let t = vp / (vp - vq);
        (p.0 + t * (q.0 - p.0), p.1 + t * (q.1 - p.1))
    };
    for a in 0..nx {
        for b in 0..ny {
            let c = [(xs[a], ys[b]), (xs[a + 1], ys[b]), (xs[a + 1], ys[b + 1]), (xs[a], ys[b + 1])];
            let v = [g[a][b], g[a + 1][b], g[a + 1][b + 1], g[a][b + 1]];
            if v.iter().any(|x| !x.is_finite()) { continue; }
            let mut pts = Vec::new();
            for k in 0..4 {
                let (p, q) = (k, (k + 1) % 4);
                if (v[p] < 0.0) != (v[q] < 0.0) {
                    // Écarte les « fausses » coupures d'un pôle (1/x = 0…).
                    let saut = (v[p] - v[q]).abs();
                    if saut.is_finite() { pts.push(interp(c[p], c[q], v[p], v[q])); }
                }
            }
            match pts.len() {
                2 => segs.push([pts[0], pts[1]]),
                4 => { segs.push([pts[0], pts[1]]); segs.push([pts[2], pts[3]]); }
                _ => {}
            }
        }
    }
    Ok(segs)
}

/// Vue de départ : bornes données, sinon déduites des tracés.
fn vue_initiale(i: &mut Interpreter, fig: &Figure, taille: Vec2) -> FariResult<Vue> {
    let mut xs: Vec<f64> = Vec::new();
    let mut ys: Vec<f64> = Vec::new();
    for t in &fig.traces {
        match &t.forme {
            Forme::Fonction { a, b, .. } => xs.extend(a.iter().chain(b.iter()).copied()),
            Forme::Points { pts, erreurs, .. } => for (k, p) in pts.iter().enumerate() {
                let (ex, ey) = erreurs.get(k).copied().unwrap_or((0.0, 0.0));
                xs.extend([p.0 - ex, p.0 + ex]);
                ys.extend([p.1 - ey, p.1 + ey]);
            },
            Forme::Polyligne { pts } => for p in pts { xs.push(p.0); ys.push(p.1); },
            Forme::Barres { barres } => for b in barres { xs.push(b.0); xs.push(b.1); ys.push(0.0); ys.push(b.2); },
            Forme::Segment { a, b } => { xs.extend([a.0, b.0]); ys.extend([a.1, b.1]); }
            Forme::Point { p, .. } | Forme::Texte { p, .. } | Forme::Carre { p, .. } => { xs.push(p.0); ys.push(p.1); }
            Forme::Marques { pts } => for p in pts { xs.push(p.0); ys.push(p.1); },
            Forme::Losange { x, y, .. } => { xs.extend(x); ys.push(*y); }
            Forme::Droite { verticale: true, v } => xs.push(*v),
            Forme::Droite { verticale: false, v } => ys.push(*v),
            Forme::Bande { y0, y1 } => ys.extend([y0, y1]),
            _ => {}
        }
    }
    let etendue = |v: &[f64]| -> Option<(f64, f64)> {
        let f: Vec<f64> = v.iter().cloned().filter(|x| x.is_finite()).collect();
        if f.is_empty() { return None; }
        Some((f.iter().cloned().fold(f64::INFINITY, f64::min), f.iter().cloned().fold(f64::NEG_INFINITY, f64::max)))
    };
    let a_fonctions = fig.traces.iter().any(|t| matches!(t.forme, Forme::Fonction { .. }));
    let (mut x0, mut x1) = etendue(&xs).unwrap_or((-10.0, 10.0));
    if fig.traces.iter().all(|t| matches!(t.forme, Forme::Fonction { a: None, .. } | Forme::Implicite { .. })) && xs.is_empty() { x0 = -10.0; x1 = 10.0; }
    if !a_fonctions || xs.len() > 2 {
        // Marge autour des données.
        let m = if x1 > x0 { 0.05 * (x1 - x0) } else { 1.0 };
        if !fig.traces.iter().all(|t| matches!(t.forme, Forme::Fonction { .. })) { x0 -= m; x1 += m; }
    }
    let x0 = fig.x.0.unwrap_or(x0);
    let x1 = fig.x.1.unwrap_or(x1);
    let (x0, x1) = if x1 > x0 { (x0, x1) } else { (x0 - 1.0, x0 + 1.0) };
    // Ordonnées des courbes échantillonnées.
    let provisoire = Vue { x0, x1, y0: -1.0, y1: 1.0 };
    let mut yc: Vec<f64> = Vec::new();
    for t in &fig.traces {
        if matches!(t.forme, Forme::Fonction { .. } | Forme::Parametrique { .. } | Forme::Polaire { .. }) {
            let hors = Vue { y0: f64::NEG_INFINITY, y1: f64::INFINITY, ..provisoire };
            for m in echantillons(i, t, &Vue { y0: 0.0, y1: 0.0, ..hors }, 400)? {
                for p in m {
                    if matches!(t.forme, Forme::Parametrique { .. } | Forme::Polaire { .. }) { xs.push(p.0); }
                    yc.push(p.1);
                }
            }
        }
    }
    // Courbes paramétrées : les abscisses viennent aussi des échantillons.
    let (x0, x1) = if fig.x.0.is_none() && fig.x.1.is_none() && fig.traces.iter().any(|t| matches!(t.forme, Forme::Parametrique { .. } | Forme::Polaire { .. })) {
        let (a, b) = etendue(&xs).unwrap_or((x0, x1));
        let m = if b > a { 0.05 * (b - a) } else { 1.0 };
        (a - m, b + m)
    } else { (x0, x1) };
    // Ordonnées robustes : on écarte les valeurs extrêmes (pôles).
    let mut toutes: Vec<f64> = ys.iter().chain(&yc).cloned().filter(|y| y.is_finite()).collect();
    toutes.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let (mut y0, mut y1) = if toutes.is_empty() { (-1.0, 1.0) } else if yc.len() > 50 {
        let q = |p: f64| toutes[((toutes.len() - 1) as f64 * p).round() as usize];
        let (a, b) = (q(0.02), q(0.98));
        let (mi, ma) = (toutes[0], toutes[toutes.len() - 1]);
        // Garder les extrêmes s'ils ne sont pas aberrants.
        let e = (b - a).max(1e-12);
        (if a - mi < 2.0 * e { mi } else { a - 0.5 * e }, if ma - b < 2.0 * e { ma } else { b + 0.5 * e })
    } else { (toutes[0], toutes[toutes.len() - 1]) };
    if ys.iter().any(|_| fig.traces.iter().any(|t| matches!(t.forme, Forme::Barres { .. }))) { y0 = y0.min(0.0); }
    if (y1 - y0).abs() < 1e-12 { y0 -= 1.0; y1 += 1.0; } else {
        let m = 0.06 * (y1 - y0);
        y0 -= m;
        y1 += m;
        if fig.traces.iter().any(|t| matches!(t.forme, Forme::Barres { .. })) && y0 < 0.0 && toutes.first().is_some_and(|v| *v >= 0.0) { y0 = 0.0; }
    }
    let y0 = fig.y.0.unwrap_or(y0);
    let y1 = fig.y.1.unwrap_or(y1);
    let mut v = Vue { x0, x1, y0, y1 };
    if fig.orthonorme { v = orthonormer(v, cadre_plot(fig, taille)); }
    Ok(v)
}

/// Même échelle sur les deux axes (on agrandit le plus petit côté).
fn orthonormer(v: Vue, plot: Rect) -> Vue {
    let ex = (v.x1 - v.x0) / plot.width() as f64;
    let ey = (v.y1 - v.y0) / plot.height() as f64;
    if ex > ey {
        let c = 0.5 * (v.y0 + v.y1);
        let h = ex * plot.height() as f64 / 2.0;
        Vue { y0: c - h, y1: c + h, ..v }
    } else {
        let c = 0.5 * (v.x0 + v.x1);
        let w = ey * plot.width() as f64 / 2.0;
        Vue { x0: c - w, x1: c + w, ..v }
    }
}

/// Largeur approchée d'un texte de 12 pixels.
fn largeur_texte(t: &str) -> f32 { t.chars().count() as f32 * 7.2 }

/// Texte raccourci pour tenir dans `largeur` pixels.
fn raccourcir(t: &str, largeur: f32) -> String {
    let place = (largeur / 7.2).max(2.0) as usize;
    if t.chars().count() <= place { t.to_string() } else { t.chars().take(place - 1).collect::<String>() + "…" }
}

/// Largeur prise à gauche par des noms, au plus deux cinquièmes de la figure.
fn marge_noms<'a>(noms: impl Iterator<Item = &'a str>, taille: Vec2) -> f32 {
    noms.map(largeur_texte).fold(0.0, f32::max).min(0.4 * taille.x) + 18.0
}

/// Hauteur des lignes « encore suivis » sous l'axe des x.
fn hauteur_suivis(fig: &Figure) -> f32 {
    if fig.suivis.is_empty() { 0.0 } else { 26.0 + 17.0 * fig.suivis.len() as f32 }
}

fn cadre_plot(fig: &Figure, taille: Vec2) -> Rect {
    let haut = if fig.titre.is_some() { 44.0 } else { 18.0 };
    let bas = hauteur_suivis(fig) + if fig.etiquette_x.is_some() { 56.0 } else { 36.0 };
    let gauche: f32 = if fig.etiquette_y.is_some() { 78.0 } else { 58.0 };
    let noms = fig.categories.iter().map(|c| c.1.as_str()).chain(fig.suivis.iter().filter_map(|s| s.nom.as_deref()));
    let gauche = if fig.categories.is_empty() && fig.suivis.is_empty() { gauche } else { gauche.max(marge_noms(noms, taille)) };
    let droite = if fig.notes.is_empty() { 20.0 } else { marge_noms(fig.notes.iter().map(|n| n.1.as_str()), taille) };
    Rect::from_min_max(Pos2::new(gauche, haut), Pos2::new((taille.x - droite).max(gauche + 10.0), (taille.y - bas).max(haut + 10.0)))
}

/// Pas de graduation « rond » (1, 2, 5 × 10ᵏ) pour environ `cible` graduations.
fn pas_rond(etendue: f64, cible: f64) -> f64 {
    let brut = etendue / cible.max(1.0);
    let p = 10f64.powf(brut.log10().floor());
    let r = brut / p;
    p * if r < 1.5 { 1.0 } else if r < 3.5 { 2.0 } else if r < 7.5 { 5.0 } else { 10.0 }
}

fn fmt_graduation(v: f64, pas: f64) -> String {
    if v.abs() < pas * 1e-9 { return "0".into(); }
    if v.abs() >= 1e6 || v.abs() < 1e-4 {
        let s = format!("{v:e}");
        return s.replace("e", "·10^");
    }
    let dec = (-(pas.log10().floor()) as i32).max(0) as usize;
    let s = format!("{v:.dec$}");
    s.replace('-', "−")
}

/// Graduation en multiples de π : « π/2 », « −3π/4 »…
fn fmt_pi(k: i64, d: i64) -> String {
    let g = num_integer::gcd(k.abs(), d);
    let (k, d) = (k / g.max(1), d / g.max(1));
    if k == 0 { return "0".into(); }
    let signe = if k < 0 { "−" } else { "" };
    let n = k.abs();
    let num = if n == 1 { "π".to_string() } else { format!("{n}π") };
    if d == 1 { format!("{signe}{num}") } else { format!("{signe}{num}/{d}") }
}

fn graduations(lo: f64, hi: f64, longueur: f32, pi: bool) -> Vec<(f64, String)> {
    let cible = (longueur / 90.0).clamp(2.0, 12.0) as f64;
    if pi {
        let pas_pi = pas_rond((hi - lo) / std::f64::consts::PI, cible);
        // Fractions de π : 1/12, 1/6, 1/4, 1/2, 1, 2, 5…
        let d = if pas_pi >= 1.0 { 1 } else if pas_pi >= 0.5 { 2 } else if pas_pi >= 0.2 { 4 } else if pas_pi >= 0.1 { 6 } else { 12 };
        let mult = if pas_pi >= 1.0 { pas_pi.round() as i64 } else { 1 };
        let pas = std::f64::consts::PI * mult as f64 / d as f64;
        if (hi - lo) / pas < 60.0 {
            let k0 = (lo / pas).ceil() as i64;
            let k1 = (hi / pas).floor() as i64;
            return (k0..=k1).map(|k| (k as f64 * pas, fmt_pi(k * mult, d))).collect();
        }
    }
    let pas = pas_rond(hi - lo, cible);
    let k0 = (lo / pas).ceil() as i64;
    let k1 = (hi / pas).floor() as i64;
    if k1 - k0 > 200 { return vec![]; }
    (k0..=k1).map(|k| { let v = k as f64 * pas; (v, fmt_graduation(v, pas)) }).collect()
}

/// Coupe une ligne brisée au rectangle `r` (Liang–Barsky par segment).
fn decouper(pts: &[Pos2], r: Rect) -> Vec<Vec<Pos2>> {
    let mut res: Vec<Vec<Pos2>> = Vec::new();
    let mut cour: Vec<Pos2> = Vec::new();
    for w in pts.windows(2) {
        let (p, q) = (w[0], w[1]);
        let d = q - p;
        let (mut t0, mut t1) = (0.0f32, 1.0f32);
        let mut dedans = true;
        for (pp, qq) in [(-d.x, p.x - r.min.x), (d.x, r.max.x - p.x), (-d.y, p.y - r.min.y), (d.y, r.max.y - p.y)] {
            if pp == 0.0 {
                if qq < 0.0 { dedans = false; break; }
            } else {
                let t = qq / pp;
                if pp < 0.0 { t0 = t0.max(t); } else { t1 = t1.min(t); }
                if t0 > t1 { dedans = false; break; }
            }
        }
        if !dedans {
            if cour.len() > 1 { res.push(std::mem::take(&mut cour)); } else { cour.clear(); }
            continue;
        }
        let a = p + d * t0;
        let b = p + d * t1;
        if cour.last().is_none_or(|l| (*l - a).length() > 0.01) {
            if cour.len() > 1 { res.push(std::mem::take(&mut cour)); } else { cour.clear(); }
            cour.push(a);
        }
        cour.push(b);
        if t1 < 1.0 { res.push(std::mem::take(&mut cour)); }
    }
    if cour.len() > 1 { res.push(cour); }
    res
}

/// Primitives de la figure pour une vue et une taille.
/// Barres d'erreur (avec petits traits aux bouts).
fn barres_erreur(p: &mut Vec<Prim>, cadre: &Cadre, pts: &[(f64, f64)], erreurs: &[(f64, f64)], couleur: Color32) {
    for ((x, y), (ex, ey)) in pts.iter().zip(erreurs) {
        if *ey > 0.0 {
            let (a, b) = (cadre.px(*x, y - ey), cadre.px(*x, y + ey));
            p.push(Prim::Ligne { pts: vec![a, b], couleur, epaisseur: 1.3, pointilles: false });
            for q in [a, b] {
                p.push(Prim::Ligne { pts: vec![q - Vec2::new(4.0, 0.0), q + Vec2::new(4.0, 0.0)], couleur, epaisseur: 1.3, pointilles: false });
            }
        }
        if *ex > 0.0 {
            let (a, b) = (cadre.px(x - ex, *y), cadre.px(x + ex, *y));
            p.push(Prim::Ligne { pts: vec![a, b], couleur, epaisseur: 1.3, pointilles: false });
            for q in [a, b] {
                p.push(Prim::Ligne { pts: vec![q - Vec2::new(0.0, 4.0), q + Vec2::new(0.0, 4.0)], couleur, epaisseur: 1.3, pointilles: false });
            }
        }
    }
}

/// Graduations d'un axe logarithmique (vue en log10) : puissances de dix,
/// et 2 et 5 quand l'axe couvre peu de décades.
fn graduations_log(lo: f64, hi: f64) -> Vec<(f64, String)> {
    let (k0, k1) = (lo.floor() as i64, hi.ceil() as i64);
    if k1 - k0 > 300 { return vec![]; }
    let multiples: &[f64] = if hi - lo <= 1.5 { &[1.0, 2.0, 3.0, 5.0] } else if hi - lo <= 4.0 { &[1.0, 2.0, 5.0] } else { &[1.0] };
    let saut = (((k1 - k0) as f64) / 10.0).ceil().max(1.0) as i64;
    let mut v = Vec::new();
    for k in k0..=k1 {
        if multiples.len() == 1 && k.rem_euclid(saut) != 0 { continue; }
        for m in multiples {
            let x = (m * 10f64.powi(k as i32)).log10();
            if x >= lo - 1e-9 && x <= hi + 1e-9 {
                let texte = if (-3..=4).contains(&k) {
                    fmt_graduation(m * 10f64.powi(k as i32), 10f64.powi(k as i32))
                } else if *m == 1.0 {
                    format!("10{}", crate::science::unite::exposant(k as i32))
                } else {
                    format!("{m}·10{}", crate::science::unite::exposant(k as i32))
                };
                v.push((x, texte));
            }
        }
    }
    v
}

/// Figure prête pour des axes logarithmiques : coordonnées en log10 (les
/// valeurs non positives sont écartées), fonctions échantillonnées.
fn journaliser(i: &mut Interpreter, fig: &Figure) -> FariResult<Figure> {
    if !fig.log_x && !fig.log_y { return Ok(fig.clone()); }
    let lx = |x: f64| if fig.log_x { if x > 0.0 { x.log10() } else { f64::NAN } } else { x };
    let ly = |y: f64| if fig.log_y { if y > 0.0 { y.log10() } else { f64::NAN } } else { y };
    let ok = |p: &(f64, f64)| p.0.is_finite() && p.1.is_finite();
    // Étendue des données en x (pour les fonctions sans bornes).
    let mut xs: Vec<f64> = Vec::new();
    for t in &fig.traces {
        match &t.forme {
            Forme::Points { pts, .. } | Forme::Polyligne { pts } => xs.extend(pts.iter().map(|p| p.0)),
            Forme::Fonction { a, b, .. } => xs.extend(a.iter().chain(b.iter())),
            _ => {}
        }
    }
    let positifs: Vec<f64> = xs.iter().copied().filter(|x| !fig.log_x || *x > 0.0).collect();
    let (dx0, dx1) = (fig.x.0.or(positifs.iter().copied().reduce(f64::min)), fig.x.1.or(positifs.iter().copied().reduce(f64::max)));
    let (dx0, dx1) = match (dx0, dx1) {
        (Some(a), Some(b)) if b > a => (a, b),
        _ => if fig.log_x { (0.01, 100.0) } else { (-10.0, 10.0) },
    };
    let mut g = fig.clone();
    g.x = (fig.x.0.map(lx), fig.x.1.map(lx));
    g.y = (fig.y.0.map(ly), fig.y.1.map(ly));
    g.traces.clear();
    for t in &fig.traces {
        let forme = match &t.forme {
            Forme::Points { pts, relier, erreurs } => {
                let mut np = Vec::new();
                let mut ne = Vec::new();
                for (k, p) in pts.iter().enumerate() {
                    let q = (lx(p.0), ly(p.1));
                    if !ok(&q) { continue; }
                    np.push(q);
                    if let Some((ex, ey)) = erreurs.get(k) {
                        // Barre dissymétrique en log : on garde la demi-largeur supérieure.
                        let e = |v: f64, u: f64, log: bool| if log && u > 0.0 { (v + u).log10() - v.log10() } else { u };
                        ne.push((e(p.0, *ex, fig.log_x), e(p.1, *ey, fig.log_y)));
                    }
                }
                Forme::Points { pts: np, relier: *relier, erreurs: ne }
            }
            Forme::Polyligne { pts } => Forme::Polyligne { pts: pts.iter().map(|p| (lx(p.0), ly(p.1))).filter(ok).collect() },
            Forme::Fonction { f, a, b } => {
                let (lo, hi) = (a.unwrap_or(dx0), b.unwrap_or(dx1));
                let n = 600;
                let mut pts = Vec::with_capacity(n + 1);
                for k in 0..=n {
                    let s = k as f64 / n as f64;
                    let x = if fig.log_x && lo > 0.0 { lo * (hi / lo).powf(s) } else { lo + (hi - lo) * s };
                    let y = f.reel(i, x)?;
                    pts.push((lx(x), ly(y)));
                }
                Forme::Polyligne { pts: pts.into_iter().filter(ok).collect() }
            }
            Forme::Parametrique { .. } | Forme::Polaire { .. } => {
                let large = Vue { x0: f64::NEG_INFINITY, x1: f64::INFINITY, y0: 0.0, y1: 0.0 };
                let mut pts = Vec::new();
                for m in echantillons(i, t, &large, 800)? { pts.extend(m); }
                Forme::Polyligne { pts: pts.into_iter().map(|p| (lx(p.0), ly(p.1))).filter(ok).collect() }
            }
            Forme::Barres { barres } => Forme::Barres { barres: barres.iter().map(|(a, b, h)| (lx(*a), lx(*b), ly(*h))).filter(|b| b.0.is_finite() && b.1.is_finite() && b.2.is_finite()).collect() },
            Forme::Segment { a, b } => Forme::Polyligne { pts: vec![(lx(a.0), ly(a.1)), (lx(b.0), ly(b.1))].into_iter().filter(ok).collect() },
            Forme::Point { p, nom } => Forme::Point { p: (lx(p.0), ly(p.1)), nom: nom.clone() },
            Forme::Texte { p, texte } => Forme::Texte { p: (lx(p.0), ly(p.1)), texte: texte.clone() },
            Forme::Marques { pts } => Forme::Marques { pts: pts.iter().map(|p| (lx(p.0), ly(p.1))).filter(ok).collect() },
            Forme::Carre { p, cote } => Forme::Carre { p: (lx(p.0), ly(p.1)), cote: *cote },
            Forme::Losange { x, y, demi } => Forme::Losange { x: x.map(lx), y: ly(*y), demi: *demi },
            Forme::Droite { verticale, v } => Forme::Droite { verticale: *verticale, v: if *verticale { lx(*v) } else { ly(*v) } },
            Forme::Bande { y0, y1 } => Forme::Bande { y0: ly(*y0), y1: ly(*y1) },
            Forme::Implicite { .. } => return Err(err("échelle logarithmique : les courbes implicites n'y sont pas permises.")),
        };
        g.traces.push(Trace { forme, ..t.clone() });
    }
    Ok(g)
}

fn composer(i: &mut Interpreter, fig: &Figure, vue: Vue, taille: Vec2, curseur: Option<Pos2>) -> FariResult<Vec<Prim>> {
    let plot = cadre_plot(fig, taille);
    let cadre = Cadre { plot, vue };
    let mut p: Vec<Prim> = Vec::new();
    p.push(Prim::Rect { r: Rect::from_min_size(Pos2::ZERO, taille), fond: Some(FOND), bord: None });
    let gx = if fig.log_x { graduations_log(vue.x0, vue.x1) } else { graduations(vue.x0, vue.x1, plot.width(), fig.graduations_pi) };
    let gy = if !fig.categories.is_empty() { Vec::new() } else if fig.log_y { graduations_log(vue.y0, vue.y1) } else if fig.y_oppose { graduations(-vue.y1, -vue.y0, plot.height(), false).into_iter().map(|(y, nom)| (-y, nom)).collect() } else { graduations(vue.y0, vue.y1, plot.height(), false) };
    if fig.grille {
        for (x, _) in &gx {
            let a = cadre.px(*x, vue.y0);
            p.push(Prim::Ligne { pts: vec![Pos2::new(a.x, plot.min.y), Pos2::new(a.x, plot.max.y)], couleur: GRILLE, epaisseur: 1.0, pointilles: false });
        }
        for (y, _) in &gy {
            let a = cadre.px(vue.x0, *y);
            p.push(Prim::Ligne { pts: vec![Pos2::new(plot.min.x, a.y), Pos2::new(plot.max.x, a.y)], couleur: GRILLE, epaisseur: 1.0, pointilles: false });
        }
    }
    // Axes x = 0 et y = 0 s'ils sont visibles.
    if fig.axes && !fig.log_x && !fig.log_y {
        if vue.y0 <= 0.0 && vue.y1 >= 0.0 {
            let y = cadre.px(0.0, 0.0).y;
            p.push(Prim::Ligne { pts: vec![Pos2::new(plot.min.x, y), Pos2::new(plot.max.x, y)], couleur: AXES, epaisseur: 1.2, pointilles: false });
        }
        if vue.x0 <= 0.0 && vue.x1 >= 0.0 {
            let x = cadre.px(0.0, 0.0).x;
            p.push(Prim::Ligne { pts: vec![Pos2::new(x, plot.min.y), Pos2::new(x, plot.max.y)], couleur: AXES, epaisseur: 1.2, pointilles: false });
        }
    }
    // Tracés
    let debut_traces = p.len();
    let n = (plot.width() as usize * 2).clamp(200, 4000);
    for t in &fig.traces {
        match &t.forme {
            Forme::Fonction { .. } | Forme::Parametrique { .. } | Forme::Polaire { .. } | Forme::Points { relier: true, .. } | Forme::Polyligne { .. } | Forme::Segment { .. } => {
                for m in echantillons(i, t, &vue, n)? {
                    let pts: Vec<Pos2> = m.iter().map(|(x, y)| cadre.px(*x, *y)).collect();
                    let large = plot.expand(t.epaisseur);
                    for morceau in decouper(&pts, large) {
                        p.push(Prim::Ligne { pts: morceau, couleur: t.couleur, epaisseur: t.epaisseur, pointilles: t.pointilles });
                    }
                }
                if let Forme::Points { pts, erreurs, .. } = &t.forme {
                    barres_erreur(&mut p, &cadre, pts, erreurs, t.couleur);
                    for (x, y) in pts {
                        let c = cadre.px(*x, *y);
                        if plot.contains(c) { p.push(Prim::Disque { c, r: 4.0, fond: t.couleur, bord: Some((1.5, FOND)) }); }
                    }
                }
            }
            Forme::Implicite { f } => {
                let res = ((plot.width().max(plot.height()) / 3.0) as usize).clamp(60, 400);
                for s in implicite(i, f, &vue, res)? {
                    p.push(Prim::Ligne { pts: vec![cadre.px(s[0].0, s[0].1), cadre.px(s[1].0, s[1].1)], couleur: t.couleur, epaisseur: t.epaisseur, pointilles: false });
                }
            }
            Forme::Points { pts, relier: false, erreurs } => {
                barres_erreur(&mut p, &cadre, pts, erreurs, t.couleur);
                for (x, y) in pts {
                    let c = cadre.px(*x, *y);
                    if plot.contains(c) { p.push(Prim::Disque { c, r: 4.0, fond: t.couleur, bord: Some((1.5, FOND)) }); }
                }
            }
            Forme::Barres { barres } => {
                for (a, b, h) in barres {
                    let (p0, p1) = (cadre.px(*a, 0.0f64.max(vue.y0)), cadre.px(*b, *h));
                    let r = Rect::from_min_max(Pos2::new(p0.x.min(p1.x) + 1.0, p1.y.min(p0.y)), Pos2::new(p0.x.max(p1.x) - 1.0, p1.y.max(p0.y)));
                    let r = r.intersect(plot);
                    if r.width() > 0.0 && r.height() > 0.0 { p.push(Prim::Rect { r, fond: Some(t.couleur), bord: None }); }
                }
            }
            Forme::Point { p: (x, y), nom } => {
                let c = cadre.px(*x, *y);
                if plot.contains(c) {
                    p.push(Prim::Disque { c, r: 4.5, fond: t.couleur, bord: Some((1.5, FOND)) });
                    if let Some(n) = nom { p.push(Prim::Texte { p: c + Vec2::new(7.0, -6.0), texte: n.clone(), taille: 13.0, couleur: TEXTE, ancre: Vec2::new(0.0, 1.0) }); }
                }
            }
            Forme::Texte { p: (x, y), texte } => {
                let c = cadre.px(*x, *y);
                if plot.contains(c) { p.push(Prim::Texte { p: c, texte: texte.clone(), taille: 13.0, couleur: t.couleur, ancre: Vec2::new(0.5, 0.5) }); }
            }
            Forme::Marques { pts } => {
                for (x, y) in pts {
                    let c = cadre.px(*x, *y);
                    if plot.contains(c) { p.push(Prim::Ligne { pts: vec![c - Vec2::new(0.0, 5.0), c + Vec2::new(0.0, 5.0)], couleur: t.couleur, epaisseur: 1.5, pointilles: false }); }
                }
            }
            Forme::Carre { p: (x, y), cote } => {
                let c = cadre.px(*x, *y);
                if plot.contains(c) { p.push(Prim::Rect { r: Rect::from_center_size(c, Vec2::splat(*cote)), fond: Some(t.couleur), bord: None }); }
            }
            Forme::Losange { x: [bas, centre, haut], y, demi } => {
                let c = cadre.px(*centre, *y);
                if c.y >= plot.min.y && c.y <= plot.max.y {
                    // Coupé au bord du cadre, comme les intervalles.
                    let bord = |x: f64| cadre.px(x, *y).x.clamp(plot.min.x, plot.max.x);
                    let milieu = c.x.clamp(plot.min.x, plot.max.x);
                    p.push(Prim::Polygone { pts: vec![Pos2::new(bord(*bas), c.y), Pos2::new(milieu, c.y - demi), Pos2::new(bord(*haut), c.y), Pos2::new(milieu, c.y + demi)], fond: t.couleur });
                }
            }
            Forme::Droite { verticale, v } => {
                let c = cadre.px(if *verticale { *v } else { vue.x0 }, if *verticale { vue.y0 } else { *v });
                let (a, b) = if *verticale { (Pos2::new(c.x, plot.min.y), Pos2::new(c.x, plot.max.y)) } else { (Pos2::new(plot.min.x, c.y), Pos2::new(plot.max.x, c.y)) };
                if plot.expand(0.5).contains(a) { p.push(Prim::Ligne { pts: vec![a, b], couleur: t.couleur, epaisseur: t.epaisseur, pointilles: t.pointilles }); }
            }
            Forme::Bande { y0, y1 } => {
                let (haut, bas) = (cadre.px(vue.x0, *y1).y.max(plot.min.y), cadre.px(vue.x0, *y0).y.min(plot.max.y));
                if bas > haut {
                    let [r, g, b, _] = t.couleur.to_srgba_unmultiplied();
                    p.push(Prim::Rect { r: Rect::from_min_max(Pos2::new(plot.min.x, haut), Pos2::new(plot.max.x, bas)), fond: Some(Color32::from_rgba_unmultiplied(r, g, b, 38)), bord: None });
                }
            }
        }
    }
    // Marges blanches (les tracés débordants sont recouverts) puis cadre.
    p.push(Prim::Rect { r: Rect::from_min_max(Pos2::ZERO, Pos2::new(taille.x, plot.min.y - 1.0)), fond: Some(FOND), bord: None });
    p.push(Prim::Rect { r: Rect::from_min_max(Pos2::new(0.0, plot.max.y + 1.0), Pos2::new(taille.x, taille.y)), fond: Some(FOND), bord: None });
    p.push(Prim::Rect { r: Rect::from_min_max(Pos2::ZERO, Pos2::new(plot.min.x - 1.0, taille.y)), fond: Some(FOND), bord: None });
    p.push(Prim::Rect { r: Rect::from_min_max(Pos2::new(plot.max.x + 1.0, 0.0), Pos2::new(taille.x, taille.y)), fond: Some(FOND), bord: None });
    p.push(Prim::Rect { r: plot, fond: None, bord: Some((1.0, Color32::from_rgb(0xbf, 0xbf, 0xbf))) });
    for (x, s) in &gx {
        let a = cadre.px(*x, vue.y0);
        p.push(Prim::Ligne { pts: vec![Pos2::new(a.x, plot.max.y), Pos2::new(a.x, plot.max.y + 4.0)], couleur: AXES, epaisseur: 1.0, pointilles: false });
        p.push(Prim::Texte { p: Pos2::new(a.x, plot.max.y + 7.0), texte: s.clone(), taille: 12.0, couleur: TEXTE_2, ancre: Vec2::new(0.5, 0.0) });
    }
    for (y, s) in &gy {
        let a = cadre.px(vue.x0, *y);
        p.push(Prim::Ligne { pts: vec![Pos2::new(plot.min.x - 4.0, a.y), Pos2::new(plot.min.x, a.y)], couleur: AXES, epaisseur: 1.0, pointilles: false });
        p.push(Prim::Texte { p: Pos2::new(plot.min.x - 7.0, a.y), texte: s.clone(), taille: 12.0, couleur: TEXTE_2, ancre: Vec2::new(1.0, 0.5) });
    }
    let visible = |y: f64| Some(cadre.px(vue.x0, y).y).filter(|y| *y >= plot.min.y && *y <= plot.max.y);
    for (y, nom) in &fig.categories {
        let Some(y) = visible(*y) else { continue };
        p.push(Prim::Texte { p: Pos2::new(plot.min.x - 9.0, y), texte: raccourcir(nom, plot.min.x - 12.0), taille: 12.0, couleur: TEXTE, ancre: Vec2::new(1.0, 0.5) });
    }
    for (y, note) in &fig.notes {
        let Some(y) = visible(*y) else { continue };
        p.push(Prim::Texte { p: Pos2::new(plot.max.x + 8.0, y), texte: raccourcir(note, taille.x - plot.max.x - 10.0), taille: 12.0, couleur: TEXTE, ancre: Vec2::new(0.0, 0.5) });
    }
    if !fig.suivis.is_empty() {
        let haut = taille.y - hauteur_suivis(fig);
        p.push(Prim::Texte { p: Pos2::new(10.0, haut + 6.0), texte: "Encore suivis".into(), taille: 12.0, couleur: TEXTE_2, ancre: Vec2::new(0.0, 0.5) });
        for (k, s) in fig.suivis.iter().enumerate() {
            let y = haut + 24.0 + 17.0 * k as f32;
            if let Some(nom) = &s.nom {
                p.push(Prim::Texte { p: Pos2::new(plot.min.x - 18.0, y), texte: raccourcir(nom, plot.min.x - 20.0), taille: 12.0, couleur: s.couleur, ancre: Vec2::new(1.0, 0.5) });
            }
            for (x, _) in gx.iter().filter(|(x, _)| *x >= 0.0) {
                // Une graduation est un multiple calculé : 0,3 vaut 0,30000000000000004.
                let n = s.temps.len() - s.temps.partition_point(|t| *t < x - 1e-9 * x.abs());
                p.push(Prim::Texte { p: Pos2::new(cadre.px(*x, vue.y0).x, y), texte: n.to_string(), taille: 12.0, couleur: TEXTE, ancre: Vec2::new(0.5, 0.5) });
            }
        }
    }
    if let Some(t) = &fig.titre {
        // Avec de longs noms à gauche, le milieu du cadre est loin du milieu.
        let milieu = if fig.categories.is_empty() { plot.center().x } else { taille.x / 2.0 };
        p.push(Prim::Texte { p: Pos2::new(milieu, 14.0), texte: t.clone(), taille: 17.0, couleur: TEXTE, ancre: Vec2::new(0.5, 0.0) });
    }
    if let Some(t) = &fig.etiquette_x {
        p.push(Prim::Texte { p: Pos2::new(plot.center().x, taille.y - 8.0 - hauteur_suivis(fig)), texte: t.clone(), taille: 13.0, couleur: TEXTE, ancre: Vec2::new(0.5, 1.0) });
    }
    if let Some(t) = &fig.etiquette_y {
        p.push(Prim::Texte { p: Pos2::new(10.0, plot.min.y - 4.0), texte: t.clone(), taille: 13.0, couleur: TEXTE, ancre: Vec2::new(0.0, 1.0) });
    }
    // Légende (au moins deux séries nommées, ou un nom donné explicitement).
    // Repère : 0 trait, 1 point (nuage), 2 carré (barres).
    let repere = |f: &Forme| match f { Forme::Points { relier: false, .. } => 1u8, Forme::Barres { .. } => 2, _ => 0 };
    let noms: Vec<(&str, Color32, u8)> = fig.traces.iter().filter_map(|t| t.nom.as_deref().map(|n| (n, t.couleur, repere(&t.forme)))).collect();
    if fig.legende && noms.len() >= 2 {
        let largeur = noms.iter().map(|(n, _, _)| n.chars().count()).max().unwrap_or(4) as f32 * 7.2 + 44.0;
        let h = noms.len() as f32 * 20.0 + 10.0;
        // Le coin où elle cache le moins de points : en haut à droite, sauf
        // si les données y sont.
        let coins = [
            Pos2::new(plot.max.x - largeur - 10.0, plot.min.y + 10.0),
            Pos2::new(plot.min.x + 10.0, plot.min.y + 10.0),
            Pos2::new(plot.max.x - largeur - 10.0, plot.max.y - h - 10.0),
            Pos2::new(plot.min.x + 10.0, plot.max.y - h - 10.0),
        ];
        let caches = |r: &Rect| -> usize {
            p[debut_traces..].iter().map(|x| match x {
                Prim::Disque { c, .. } => 4 * r.expand(4.0).contains(*c) as usize,
                Prim::Ligne { pts, .. } => pts.windows(2).filter(|w| r.contains(w[0].lerp(w[1], 0.5)) || r.contains(w[0])).count(),
                _ => 0,
            }).sum()
        };
        let r = coins
            .iter()
            .map(|c| Rect::from_min_size(*c, Vec2::new(largeur, h)))
            .min_by_key(caches)
            .unwrap_or_else(|| Rect::from_min_size(coins[0], Vec2::new(largeur, h)));
        p.push(Prim::Rect { r, fond: Some(Color32::from_rgba_unmultiplied(255, 255, 255, 235)), bord: Some((1.0, Color32::from_rgb(0xdd, 0xdd, 0xdd))) });
        for (k, (n, c, point)) in noms.iter().enumerate() {
            let y = r.min.y + 15.0 + k as f32 * 20.0;
            match point {
                1 => p.push(Prim::Disque { c: Pos2::new(r.min.x + 18.0, y), r: 4.0, fond: *c, bord: None }),
                2 => p.push(Prim::Rect { r: Rect::from_center_size(Pos2::new(r.min.x + 18.0, y), Vec2::splat(10.0)), fond: Some(*c), bord: None }),
                _ => p.push(Prim::Ligne { pts: vec![Pos2::new(r.min.x + 8.0, y), Pos2::new(r.min.x + 28.0, y)], couleur: *c, epaisseur: 2.5, pointilles: false }),
            }
            p.push(Prim::Texte { p: Pos2::new(r.min.x + 36.0, y), texte: n.to_string(), taille: 13.0, couleur: TEXTE, ancre: Vec2::new(0.0, 0.5) });
        }
    }
    // Coordonnées sous le curseur (fenêtre).
    if let Some(c) = curseur.filter(|c| plot.contains(*c)) {
        let (x, y) = cadre.donnee(c);
        let pas = (vue.x1 - vue.x0) / plot.width() as f64;
        let pas_y = (vue.y1 - vue.y0) / plot.height() as f64;
        // Échelle logarithmique : la vue est en log10.
        let (x, pas) = if fig.log_x { (10f64.powf(x), 10f64.powf(x) * pas * std::f64::consts::LN_10) } else { (x, pas) };
        let (y, pas_y) = if fig.log_y { (10f64.powf(y), 10f64.powf(y) * pas_y * std::f64::consts::LN_10) } else { (y, pas_y) };
        let y = if fig.y_oppose { -y } else { y };
        let t = format!("x = {}   y = {}", fmt_graduation(x, pas * 10.0), fmt_graduation(y, pas_y * 10.0));
        p.push(Prim::Texte { p: Pos2::new(plot.max.x - 6.0, plot.max.y - 6.0), texte: t, taille: 12.0, couleur: TEXTE_2, ancre: Vec2::new(1.0, 1.0) });
    }
    Ok(p)
}

// ─── Sorties ─────────────────────────────────────────────────────────────

fn tirets(pts: &[Pos2]) -> Vec<Vec<Pos2>> {
    let (plein, vide) = (8.0f32, 5.0f32);
    let mut res = Vec::new();
    let mut cour = vec![pts[0]];
    let mut reste = plein;
    let mut trace = true;
    for w in pts.windows(2) {
        let (mut a, b) = (w[0], w[1]);
        let mut d = (b - a).length();
        while d > 0.0 {
            let pas = reste.min(d);
            let p = a + (b - a).normalized() * pas;
            if trace { cour.push(p); }
            reste -= pas;
            d -= pas;
            a = p;
            if reste <= 0.0 {
                if trace { res.push(std::mem::take(&mut cour)); }
                trace = !trace;
                reste = if trace { plein } else { vide };
                if trace { cour = vec![a]; }
            }
        }
    }
    if trace && cour.len() > 1 { res.push(cour); }
    res
}

fn vers_cmds(prims: &[Prim]) -> Vec<Cmd> {
    let mut cmds = Vec::with_capacity(prims.len());
    for p in prims {
        match p {
            Prim::Ligne { pts, couleur, epaisseur, pointilles } => {
                if pts.len() < 2 { continue; }
                let morceaux = if *pointilles { tirets(pts) } else { vec![pts.clone()] };
                for m in morceaux {
                    if m.len() == 2 {
                        cmds.push(Cmd::Ligne { a: m[0], b: m[1], epaisseur: *epaisseur, couleur: *couleur });
                    } else if m.len() > 2 {
                        cmds.push(Cmd::Poly { points: m, ferme: false, style: Style::trait_(*epaisseur, *couleur) });
                    }
                }
            }
            Prim::Rect { r, fond, bord } => cmds.push(Cmd::Rect { rect: *r, arrondi: 0.0, angle: 0.0, style: Style { rempli: *fond, contour: *bord } }),
            Prim::Disque { c, r, fond, bord } => cmds.push(Cmd::Cercle { centre: *c, rayon: *r, style: Style { rempli: Some(*fond), contour: *bord } }),
            Prim::Polygone { pts, fond } => cmds.push(Cmd::Poly { points: pts.clone(), ferme: true, style: Style::plein(*fond) }),
            Prim::Texte { p, texte, taille, couleur, ancre } => cmds.push(Cmd::Texte {
                pos: *p, texte: texte.clone(), taille: *taille, couleur: *couleur, angle: 0.0, ancre: *ancre, police: None, largeur_max: None,
            }),
        }
    }
    cmds
}

fn hex(c: Color32) -> String {
    if c.a() == 255 { format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b()) } else {
        let [r, g, b, a] = c.to_srgba_unmultiplied();
        format!("rgba({r},{g},{b},{:.3})", a as f32 / 255.0)
    }
}

fn echapper(s: &str) -> String { s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;") }

fn vers_svg(prims: &[Prim], taille: Vec2) -> String {
    let mut s = String::new();
    let _ = writeln!(s, r#"<svg xmlns="http://www.w3.org/2000/svg" width="{}" height="{}" viewBox="0 0 {} {}" font-family="DejaVu Sans, Arial, sans-serif">"#, taille.x, taille.y, taille.x, taille.y);
    for p in prims {
        match p {
            Prim::Ligne { pts, couleur, epaisseur, pointilles } => {
                if pts.len() < 2 { continue; }
                let d: Vec<String> = pts.iter().map(|q| format!("{:.2},{:.2}", q.x, q.y)).collect();
                let tirets = if *pointilles { r#" stroke-dasharray="8 5""# } else { "" };
                let _ = writeln!(s, r#"<polyline points="{}" fill="none" stroke="{}" stroke-width="{}" stroke-linejoin="round" stroke-linecap="round"{tirets}/>"#, d.join(" "), hex(*couleur), epaisseur);
            }
            Prim::Rect { r, fond, bord } => {
                let f = fond.map_or("none".to_string(), hex);
                let b = bord.map_or(String::new(), |(e, c)| format!(r#" stroke="{}" stroke-width="{e}""#, hex(c)));
                let _ = writeln!(s, r#"<rect x="{:.2}" y="{:.2}" width="{:.2}" height="{:.2}" fill="{f}"{b}/>"#, r.min.x, r.min.y, r.width(), r.height());
            }
            Prim::Disque { c, r, fond, bord } => {
                let b = bord.map_or(String::new(), |(e, c)| format!(r#" stroke="{}" stroke-width="{e}""#, hex(c)));
                let _ = writeln!(s, r#"<circle cx="{:.2}" cy="{:.2}" r="{r}" fill="{}"{b}/>"#, c.x, c.y, hex(*fond));
            }
            Prim::Polygone { pts, fond } => {
                let d: Vec<String> = pts.iter().map(|q| format!("{:.2},{:.2}", q.x, q.y)).collect();
                let _ = writeln!(s, r#"<polygon points="{}" fill="{}"/>"#, d.join(" "), hex(*fond));
            }
            Prim::Texte { p, texte, taille, couleur, ancre } => {
                let ta = if ancre.x < 0.25 { "start" } else if ancre.x > 0.75 { "end" } else { "middle" };
                let db = if ancre.y < 0.25 { "hanging" } else if ancre.y > 0.75 { "auto" } else { "central" };
                let _ = writeln!(s, r#"<text x="{:.2}" y="{:.2}" font-size="{taille}" fill="{}" text-anchor="{ta}" dominant-baseline="{db}">{}</text>"#, p.x, p.y, hex(*couleur), echapper(texte));
            }
        }
    }
    s.push_str("</svg>\n");
    s
}

fn figure_courante() -> FariResult<Figure> {
    let f = avec(|f| f.clone());
    if f.traces.is_empty() { return Err(err("la figure est vide (ajouter une courbe avec courbe(f, a, b), nuage(xs, ys)…).")); }
    Ok(f)
}

fn enregistrer(i: &mut Interpreter, chemin: &str) -> FariResult<Value> {
    let fig = journaliser(i, &figure_courante()?)?;
    let vue = vue_initiale(i, &fig, fig.taille)?;
    let prims = composer(i, &fig, vue, fig.taille, None)?;
    let bas = chemin.to_lowercase();
    if bas.ends_with(".svg") {
        std::fs::write(chemin, vers_svg(&prims, fig.taille)).map_err(|e| err(format!("« {chemin} » : {e}")))?;
    } else if bas.ends_with(".png") {
        crate::jeu::rendre_png(fig.taille, FOND, &vers_cmds(&prims), chemin).map_err(err)?;
    } else {
        return Err(err(format!("« {chemin} » : extension .png ou .svg attendue.")));
    }
    Ok(Value::Str(chemin.to_string()))
}

// ─── Pour les autres modules (données d'expériences) ─────────────────────

/// Nouvelle figure avec ces options.
pub(crate) fn nouvelle_figure(o: &IndexMap<String, Value>) -> FariResult<()> {
    let mut fig = Figure::default();
    appliquer_options_figure(&mut fig, o)?;
    avec(|f| *f = fig);
    Ok(())
}

/// Étiquettes des axes, si elles ne sont pas déjà données.
pub(crate) fn etiquettes_par_defaut(x: &str, y: &str) {
    avec(|f| {
        if f.etiquette_x.is_none() && !x.is_empty() { f.etiquette_x = Some(x.to_string()); }
        if f.etiquette_y.is_none() && !y.is_empty() { f.etiquette_y = Some(y.to_string()); }
    });
}

/// Ajoute des points (barres d'erreur : (u(x), u(y)) par point, ou vide).
pub(crate) fn ajouter_points(pts: Vec<(f64, f64)>, erreurs: Vec<(f64, f64)>, nom: Option<String>, o: &IndexMap<String, Value>) -> FariResult<()> {
    avec(|fig| -> FariResult<()> {
        let t = style(fig, o, Forme::Points { pts, relier: false, erreurs }, nom)?;
        fig.traces.push(t);
        Ok(())
    })
}

/// Ajoute une ligne brisée.
pub(crate) fn ajouter_ligne(pts: Vec<(f64, f64)>, nom: Option<String>, o: &IndexMap<String, Value>) -> FariResult<()> {
    avec(|fig| -> FariResult<()> {
        let t = style(fig, o, Forme::Polyligne { pts }, nom)?;
        fig.traces.push(t);
        Ok(())
    })
}

/// Ajoute deux lignes en tirets fins de la couleur du dernier tracé (bande
/// d'incertitude d'un modèle).
pub(crate) fn ajouter_bande(bas: Vec<(f64, f64)>, haut: Vec<(f64, f64)>) {
    avec(|fig| {
        let couleur = fig.traces.last().map_or(PALETTE[0], |t| t.couleur);
        for pts in [bas, haut] {
            fig.traces.push(Trace { forme: Forme::Polyligne { pts }, couleur, epaisseur: 1.2, pointilles: true, nom: None });
        }
    });
}

/// Ligne de référence grise en tirets (zéro des résidus, tirage au hasard).
pub(crate) fn ajouter_reference(pts: Vec<(f64, f64)>, nom: Option<&str>) {
    avec(|fig| fig.traces.push(Trace { forme: Forme::Polyligne { pts }, couleur: AXES, epaisseur: 1.2, pointilles: true, nom: nom.map(str::to_string) }));
}

/// Ajoute des points reliés par une ligne (même couleur).
pub(crate) fn ajouter_points_relies(pts: Vec<(f64, f64)>, nom: Option<String>, o: &IndexMap<String, Value>) -> FariResult<()> {
    avec(|fig| -> FariResult<()> {
        let t = style(fig, o, Forme::Points { pts, relier: true, erreurs: Vec::new() }, nom)?;
        fig.traces.push(t);
        Ok(())
    })
}

/// Ajoute une forme de la couleur du dernier tracé, sans nom.
fn ajouter_suite(forme: Forme) {
    avec(|fig| {
        let couleur = fig.traces.last().map_or(PALETTE[0], |t| t.couleur);
        fig.traces.push(Trace { forme, couleur, epaisseur: 1.5, pointilles: false, nom: None });
    });
}

/// Petits traits verticaux, de la couleur du dernier tracé.
pub(crate) fn ajouter_marques(pts: Vec<(f64, f64)>) { ajouter_suite(Forme::Marques { pts }); }

/// Bande claire entre deux ordonnées, de la couleur n° `serie` de la palette.
pub(crate) fn ajouter_bande_y(y0: f64, y1: f64, serie: usize) {
    avec(|fig| fig.traces.push(Trace { forme: Forme::Bande { y0, y1 }, couleur: PALETTE[serie % PALETTE.len()], epaisseur: 1.0, pointilles: false, nom: None }));
}

/// Droite horizontale sur tout le cadre, de la couleur n° `serie`.
pub(crate) fn ajouter_niveau(y: f64, serie: usize, pointilles: bool) {
    avec(|fig| fig.traces.push(Trace { forme: Forme::Droite { verticale: false, v: y }, couleur: PALETTE[serie % PALETTE.len()], epaisseur: 1.8, pointilles, nom: None }));
}

/// Durées de suivi du dernier tracé : leur nombre s'écrit sous l'axe des x.
pub(crate) fn ajouter_suivis(nom: Option<String>, mut temps: Vec<f64>) {
    temps.sort_by(f64::total_cmp);
    avec(|fig| {
        let couleur = fig.traces.last().map_or(PALETTE[0], |t| t.couleur);
        fig.suivis.push(Suivi { nom, couleur, temps });
    });
}

/// Une étude d'un graphique en forêt : son intervalle, et un carré de
/// `cote` pixels sur son effet.
pub(crate) fn ajouter_etude(y: f64, effet: f64, intervalle: (f64, f64), cote: f32) {
    avec(|fig| {
        let mut poser = |forme, epaisseur| fig.traces.push(Trace { forme, couleur: PALETTE[0], epaisseur, pointilles: false, nom: None });
        poser(Forme::Segment { a: (intervalle.0, y), b: (intervalle.1, y) }, 1.5);
        poser(Forme::Carre { p: (effet, y), cote }, 1.0);
    });
}

/// L'effet moyen d'un graphique en forêt, et où tomberait une étude de plus.
pub(crate) fn ajouter_effet_moyen(y: f64, [bas, effet, haut]: [f64; 3], prediction: Option<(f64, f64, f64)>) {
    avec(|fig| {
        let mut poser = |forme, epaisseur| fig.traces.push(Trace { forme, couleur: TEXTE, epaisseur, pointilles: false, nom: None });
        poser(Forme::Losange { x: [bas, effet, haut], y, demi: 8.0 }, 1.0);
        if let Some((y, bas, haut)) = prediction {
            poser(Forme::Segment { a: (bas, y), b: (haut, y) }, 3.0);
        }
    });
}

/// Droite grise verticale sur tout le cadre (aucun effet).
pub(crate) fn ajouter_repere_vertical(x: f64) {
    avec(|fig| fig.traces.push(Trace { forme: Forme::Droite { verticale: true, v: x }, couleur: AXES, epaisseur: 1.3, pointilles: true, nom: None }));
}

/// Les ordonnées tracées sont l'opposé de ce que l'axe montre : 0 en haut.
pub(crate) fn opposer_ordonnees() {
    avec(|fig| fig.y_oppose = true);
}

/// Noms à gauche du cadre (à la place des graduations) et textes à droite,
/// chacun à son ordonnée.
pub(crate) fn ecrire_autour(gauche: Vec<(f64, String)>, droite: Vec<(f64, String)>) {
    avec(|fig| {
        fig.categories = gauche;
        fig.notes = droite;
    });
}

/// Écrit la figure en cours (PNG ou SVG).
pub(crate) fn enregistrer_figure_courante(i: &mut Interpreter, chemin: &str) -> FariResult<Value> {
    enregistrer(i, chemin)
}

/// Fenêtre d'une figure qui change : `maj` refait la figure en cours avant
/// chaque image et rend faux quand plus rien ne changera (la dernière image
/// reste alors affichée). Échap, Q ou la croix ferment ; S enregistre l'image.
pub(crate) fn afficher_direct(i: &mut Interpreter, titre: &str, maj: &mut dyn FnMut(&mut Interpreter) -> FariResult<bool>) -> FariResult<()> {
    let taille0 = avec(|f| f.taille);
    let mut erreur: Option<crate::error::FariError> = None;
    let mut fermer = false;
    let mut sauver = false;
    let mut actif = true;
    let mut cache: Option<(Vec2, Vec<Cmd>)> = None;
    let r = crate::jeu::visualiser(titre, taille0, FOND, &mut |taille, evenements| {
        if erreur.is_some() || fermer { return None; }
        for e in evenements {
            if let egui::Event::Key { key, pressed: true, .. } = e {
                match key {
                    egui::Key::Escape | egui::Key::Q => fermer = true,
                    egui::Key::S => sauver = true,
                    _ => {}
                }
            }
        }
        if fermer { return None; }
        if actif {
            match maj(i) {
                Ok(a) => { actif = a; cache = None; }
                Err(e) => { erreur = Some(e); return None; }
            }
        }
        if let Some((t, cmds)) = &cache {
            if *t == taille && !sauver { return Some(cmds.clone()); }
        }
        let r = journaliser(i, &avec(|f| f.clone())).and_then(|fig| {
            let vue = vue_initiale(i, &fig, taille)?;
            composer(i, &fig, vue, taille, None)
        });
        match r {
            Ok(prims) => {
                let cmds = vers_cmds(&prims);
                if sauver {
                    sauver = false;
                    let nom = nom_libre();
                    match crate::jeu::rendre_png(taille, FOND, &cmds, &nom) {
                        Ok(()) => println!("Figure enregistrée : {nom}"),
                        Err(e) => eprintln!("Enregistrement impossible : {e}"),
                    }
                }
                cache = Some((taille, cmds.clone()));
                Some(cmds)
            }
            Err(e) => { erreur = Some(e); None }
        }
    });
    if let Some(e) = erreur { return Err(e); }
    r.map_err(|e| err(format!("impossible d'ouvrir la fenêtre ({e})")))?;
    Ok(())
}

/// Échelle logarithmique en x sur la figure en cours.
pub(crate) fn echelle_log_x() -> bool {
    avec(|f| f.log_x)
}

/// Affiche la figure, ou l'écrit si l'option `"fichier"` est donnée.
pub(crate) fn montrer(i: &mut Interpreter, o: &IndexMap<String, Value>) -> FariResult<Value> {
    match opt_texte(o, &["fichier"]) {
        Some(chemin) => enregistrer(i, &chemin),
        None => afficher(i),
    }
}

/// Premier nom libre : figure.png, figure_2.png…
fn nom_libre() -> String {
    let mut k = 1;
    loop {
        let nom = if k == 1 { "figure.png".to_string() } else { format!("figure_{k}.png") };
        if !std::path::Path::new(&nom).exists() { return nom; }
        k += 1;
    }
}

/// Fenêtre interactive : molette = zoom autour du curseur, glisser = déplacer,
/// Origine (ou R) = vue de départ, S = enregistrer la vue en PNG, Échap = fermer.
fn afficher(i: &mut Interpreter) -> FariResult<Value> {
    let fig = journaliser(i, &figure_courante()?)?;
    let depart = vue_initiale(i, &fig, fig.taille)?;
    let mut vue = depart;
    let mut taille_prec = fig.taille;
    let mut curseur: Option<Pos2> = None;
    let mut glisse: Option<(Pos2, Vue)> = None;
    let mut cache: Option<(Vue, Vec2, Option<Pos2>, Vec<Cmd>)> = None;
    let mut erreur: Option<crate::error::FariError> = None;
    let mut fermer = false;
    let mut sauver = false;
    let titre = fig.titre.clone().unwrap_or_else(|| "Fari — courbes".to_string());
    let r = crate::jeu::visualiser(&titre, fig.taille, FOND, &mut |taille, evenements| {
        if erreur.is_some() || fermer { return None; }
        let plot = cadre_plot(&fig, taille);
        // Fenêtre redimensionnée : garder l'échelle des données.
        if (taille - taille_prec).length() > 0.5 {
            let ancien = cadre_plot(&fig, taille_prec);
            let kx = plot.width() as f64 / ancien.width() as f64;
            let ky = plot.height() as f64 / ancien.height() as f64;
            vue.x1 = vue.x0 + (vue.x1 - vue.x0) * kx;
            vue.y0 = vue.y1 - (vue.y1 - vue.y0) * ky;
            taille_prec = taille;
        }
        let mut molette = 0.0f32;
        for e in evenements {
            match e {
                egui::Event::PointerMoved(p) => {
                    curseur = Some(*p);
                    if let Some((p0, v0)) = glisse {
                        let dx = (p.x - p0.x) as f64 / plot.width() as f64 * (v0.x1 - v0.x0);
                        let dy = (p.y - p0.y) as f64 / plot.height() as f64 * (v0.y1 - v0.y0);
                        vue = Vue { x0: v0.x0 - dx, x1: v0.x1 - dx, y0: v0.y0 + dy, y1: v0.y1 + dy };
                    }
                }
                egui::Event::PointerGone => curseur = None,
                egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, .. } => {
                    glisse = if *pressed && plot.contains(*pos) { Some((*pos, vue)) } else { None };
                }
                // Cumulée sur l'image : un cran arrive parfois en deux événements.
                egui::Event::MouseWheel { delta, unit, .. } => molette += match unit {
                    egui::MouseWheelUnit::Point => delta.y / 60.0,
                    egui::MouseWheelUnit::Line => delta.y.signum(),
                    egui::MouseWheelUnit::Page => delta.y.signum() * 3.0,
                },
                egui::Event::Zoom(z) => {
                    let k = 1.0 / *z as f64;
                    let c = curseur.unwrap_or(plot.center());
                    let (cx, cy) = Cadre { plot, vue }.donnee(c);
                    vue = Vue { x0: cx + (vue.x0 - cx) * k, x1: cx + (vue.x1 - cx) * k, y0: cy + (vue.y0 - cy) * k, y1: cy + (vue.y1 - cy) * k };
                }
                egui::Event::Key { key, pressed: true, .. } => match key {
                    egui::Key::Home | egui::Key::R => { vue = depart; taille_prec = fig.taille; }
                    // Même unité sur les deux axes, autour du centre de la vue.
                    egui::Key::O => vue = orthonormer(vue, plot),
                    egui::Key::Escape | egui::Key::Q => fermer = true,
                    egui::Key::S => sauver = true,
                    egui::Key::Plus | egui::Key::Equals => vue = zoomer(vue, 0.8),
                    egui::Key::Minus => vue = zoomer(vue, 1.25),
                    _ => {}
                },
                _ => {}
            }
        }
        if molette != 0.0 {
            // Un cran : 15 %, autour du point sous le curseur.
            let k = 0.85f64.powf(molette.clamp(-1.0, 1.0) as f64);
            let c = curseur.filter(|c| plot.contains(*c)).unwrap_or(plot.center());
            let (cx, cy) = Cadre { plot, vue }.donnee(c);
            vue = Vue { x0: cx + (vue.x0 - cx) * k, x1: cx + (vue.x1 - cx) * k, y0: cy + (vue.y0 - cy) * k, y1: cy + (vue.y1 - cy) * k };
        }
        if fermer { return None; }
        if vue.x1 - vue.x0 < 1e-12 || vue.y1 - vue.y0 < 1e-12 || !(vue.x0.is_finite() && vue.x1.is_finite() && vue.y0.is_finite() && vue.y1.is_finite()) {
            vue = depart;
        }
        if sauver {
            sauver = false;
            // La vue telle qu'affichée, sans les coordonnées du curseur.
            let nom = nom_libre();
            let r = composer(i, &fig, vue, taille, None)
                .and_then(|p| crate::jeu::rendre_png(taille, FOND, &vers_cmds(&p), &nom).map_err(err));
            match r {
                Ok(()) => println!("Figure enregistrée : {nom}"),
                Err(e) => eprintln!("Enregistrement impossible : {}", e.message),
            }
        }
        if let Some((v, t, c, cmds)) = &cache {
            if *v == vue && *t == taille && *c == curseur { return Some(cmds.clone()); }
        }
        match composer(i, &fig, vue, taille, curseur) {
            Ok(prims) => {
                let cmds = vers_cmds(&prims);
                cache = Some((vue, taille, curseur, cmds.clone()));
                Some(cmds)
            }
            Err(e) => { erreur = Some(e); None }
        }
    });
    if let Some(e) = erreur { return Err(e); }
    r.map_err(|e| err(format!("impossible d'ouvrir la fenêtre ({e}) ; enregistrer_figure(\"courbe.png\") fonctionne sans écran.")))?;
    Ok(Value::Null)
}

fn zoomer(v: Vue, k: f64) -> Vue {
    let (cx, cy) = (0.5 * (v.x0 + v.x1), 0.5 * (v.y0 + v.y1));
    Vue { x0: cx + (v.x0 - cx) * k, x1: cx + (v.x1 - cx) * k, y0: cy + (v.y0 - cy) * k, y1: cy + (v.y1 - cy) * k }
}

#[cfg(test)]
mod tests {
    use super::graduations_log;

    #[test]
    fn graduations_logarithmiques_extremes() {
        let textes = |lo, hi| graduations_log(lo, hi).into_iter().map(|(_, t)| t).collect::<Vec<_>>();
        assert_eq!(textes(200.0, 201.0), ["10²⁰⁰", "2·10²⁰⁰", "3·10²⁰⁰", "5·10²⁰⁰", "10²⁰¹"]);
        assert_eq!(textes(-150.0, -149.0)[0], "10⁻¹⁵⁰");
    }
}
