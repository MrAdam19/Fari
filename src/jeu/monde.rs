//! Styles « objets et scènes » et « déclaratif » : un monde d'objets que Fari
//! met à jour, fait bouger, entrechoque et dessine tout seul.
//!
//! Un objet est une **instance d'archet** ou un **dict**. Fari utilise ses
//! champs s'ils existent :
//! - position et taille : `x`, `y` (coin haut-gauche ; centre pour un cercle),
//!   `l`/`largeur`, `h`/`hauteur` ou `r`/`rayon` (sinon la taille de l'image) ;
//! - mouvement : `vx`, `vy` (pixels/s), `ax`, `ay`, `gravite`, `amorti`
//!   (0–1, perte de vitesse par seconde), `vmax`, `rebond` (0–1) ;
//! - obstacles : `solide` (ne bouge pas sous la physique, arrête les autres),
//!   `traversable` (un objet mobile qui ignore les solides) ;
//! - affichage : `image` (ou animation), `couleur`, `texte`, `taille_texte`,
//!   `rotation`, `echelle`, `miroir_x`, `opacite`, `origine`, `z` (ordre),
//!   `visible`, `hud` (dessiné hors caméra, par-dessus) ;
//! - vie : `duree` (secondes avant disparition), `mort` (retiré à la fin de l'image) ;
//! - `groupe` : nom de groupe pour les collisions (le nom de l'archet compte aussi).
//!
//! Fari remplit `sur_sol`, `contre_mur`, `contre_plafond` après la physique.
//!
//! Méthodes (archets) ou fonctions rangées dans le dict, appelées si présentes :
//! `demarrer()`, `mettre_a_jour(dt)`, `dessiner()`, `en_collision(autre)`,
//! `touche_appuyee(nom)`, `clic(bouton)`. Une scène est un objet comme un autre,
//! avec en plus `entrer()`, `sortir()`, `dessiner_dessus()` ; chaque scène a son
//! propre monde d'objets.

use crate::value::Verrou as _;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use egui::{Pos2, Rect, Vec2};

use super::geometrie::{self, Forme};
use super::{liste, nombre_ou};
use crate::error::{FariError, FariResult};
use crate::interpreter::Interpreter;
use crate::value::Value;

pub const NOMS: &[&str] = &[
    "objet", "objet_ajouter", "objet_retirer", "objets", "objets_vider", "objet_touche",
    "monde_jouer", "monde_mettre_a_jour", "monde_dessiner", "scene_jouer",
    "scene_changer", "scene_empiler", "scene_depiler", "scene_courante",
    "quand_collision", "camera_suivre", "sur_sol",
];

struct Niveau {
    scene: Value,
    objets: Vec<Value>,
}

struct Monde {
    pile: Vec<Niveau>,
    a_ajouter: Vec<Value>,
    a_retirer: Vec<usize>,
    regles: Vec<(String, String, Value)>,
    suivi: Option<(Value, f32)>,
    /// Augmente à chaque changement de scène : la mise à jour en cours s'arrête.
    generation: u64,
    /// Niveau en train d'être dessiné (une scène sous une scène transparente
    /// voit ses propres objets dans `objets()`).
    actif: Option<usize>,
}

impl Default for Monde {
    fn default() -> Self {
        Monde { pile: vec![Niveau { scene: Value::Null, objets: Vec::new() }], a_ajouter: Vec::new(), a_retirer: Vec::new(), regles: Vec::new(), suivi: None, generation: 0, actif: None }
    }
}

thread_local! {
    static MONDE: RefCell<Monde> = RefCell::new(Monde::default());
}

fn avec<R>(f: impl FnOnce(&mut Monde) -> R) -> R {
    MONDE.with(|m| f(&mut m.borrow_mut()))
}

pub fn reinitialiser() {
    avec(|m| *m = Monde::default());
}

// ─── Champs d'un objet (dict ou instance) ────────────────────────────────

/// Identité d'un objet (adresse de ses champs partagés).
pub fn ident(o: &Value) -> usize {
    match o {
        Value::Dict(d) => Arc::as_ptr(&d.0) as usize,
        Value::Instance(i) => Arc::as_ptr(&i.attrs) as usize,
        _ => 0,
    }
}

pub fn lire(o: &Value, k: &str) -> Option<Value> {
    match o {
        Value::Dict(d) => d.0.verrou().get(k).cloned(),
        Value::Instance(i) => i.attrs.verrou().get(k).cloned(),
        _ => None,
    }
}

fn lire_n(o: &Value, ks: &[&str]) -> Option<f64> {
    geometrie::champ_nombre(o, ks)
}

fn vrai(o: &Value, k: &str) -> bool {
    lire(o, k).is_some_and(|v| v.is_truthy())
}

/// Écrit des champs d'un objet, tous ensemble : si l'objet est un
/// dictionnaire typé (`dict[texte, reel]`) qui en refuse un, il reste
/// intact. `fonction` : la prédéfinie que cite le message.
fn ecrire(o: &Value, fonction: &str, champs: Vec<(&str, Value)>, line: usize) -> FariResult<()> {
    match o {
        Value::Dict(d) => d.poser_champs(fonction, champs).map_err(|e| e.with_line(line)),
        Value::Instance(i) => {
            i.attrs.verrou().extend(champs.into_iter().map(|(k, v)| (k.to_string(), v)));
            Ok(())
        }
        _ => Ok(()),
    }
}

fn classe(o: &Value) -> Option<&str> {
    match o {
        Value::Instance(i) => Some(i.class_name.as_str()),
        _ => None,
    }
}

/// Appartient au groupe `g` (champ `groupe`, nom d'archet, ou `"tous"`).
fn dans_groupe(o: &Value, g: &str) -> bool {
    g == "tous" || g == "*" || classe(o) == Some(g) || matches!(lire(o, "groupe"), Some(Value::Str(s)) if s == g)
        || matches!(lire(o, "groupe"), Some(Value::List(l)) if l.0.verrou().iter().any(|x| matches!(x, Value::Str(s) if s == g)))
}

/// L'objet a-t-il le crochet `nom` (méthode d'archet ou fonction dans le dict) ?
fn a_crochet(interp: &Interpreter, o: &Value, nom: &str) -> bool {
    match o {
        Value::Instance(i) => interp.a_methode(&i.class_name, nom),
        Value::Dict(d) => matches!(d.0.verrou().get(nom), Some(Value::Func(_))),
        _ => false,
    }
}

/// Appelle le crochet `nom` s'il existe. Un dict reçoit l'objet en premier argument.
fn crochet(interp: &mut Interpreter, o: &Value, nom: &str, args: Vec<Value>, line: usize) -> FariResult<Option<Value>> {
    match o {
        Value::Instance(i) => match interp.arite_methode(&i.class_name, nom) {
            Some(n) => {
                let mut args = args;
                args.truncate(n);
                interp.call_method(o.clone(), nom, args, line).map(Some)
            }
            None => Ok(None),
        },
        Value::Dict(d) => {
            let f = d.0.verrou().get(nom).cloned();
            match f {
                Some(f @ Value::Func(_)) => {
                    let mut tous = vec![o.clone()];
                    tous.extend(args);
                    super::appeler_adapte(interp, &f, tous, line).map(Some)
                }
                _ => Ok(None),
            }
        }
        _ => Ok(None),
    }
}

/// Taille d'un objet : champs `l`/`h`, sinon taille de son image × échelle.
fn taille(o: &Value) -> Option<Vec2> {
    let l = lire_n(o, &["l", "largeur"]);
    let h = lire_n(o, &["h", "hauteur"]);
    if let (Some(l), Some(h)) = (l, h) {
        return Some(Vec2::new(l as f32, h as f32));
    }
    let img = lire(o, "image")?;
    let vue = super::images::vue(&img, "objet", 0).ok()?;
    let k = lire_n(o, &["echelle"]).unwrap_or(1.0) as f32;
    let t = vue.source.size() * k;
    Some(Vec2::new(l.map(|x| x as f32).unwrap_or(t.x), h.map(|x| x as f32).unwrap_or(t.y)))
}

/// Boîte de collision d'un objet, s'il en a une.
pub fn forme_de(o: &Value) -> Option<Forme> {
    let x = lire_n(o, &["x"])? as f32;
    let y = lire_n(o, &["y"])? as f32;
    if let Some(r) = lire_n(o, &["r", "rayon"]) {
        return Some(Forme::Cercle(Pos2::new(x, y), r as f32));
    }
    if let Some(p) = lire(o, "points") {
        let pts = geometrie::points(&p, "objet", 0).ok()?;
        return Some(Forme::Poly(pts.into_iter().map(|q| q + Vec2::new(x, y)).collect()));
    }
    let t = taille(o)?;
    Some(Forme::Rect(Rect::from_min_size(Pos2::new(x, y), t)))
}

fn englobant(f: &Forme) -> Rect {
    match f {
        Forme::Rect(r) => *r,
        Forme::Cercle(c, r) => Rect::from_center_size(*c, Vec2::splat(r * 2.0)),
        Forme::Poly(p) => {
            let mut r = Rect::NOTHING;
            for q in p {
                r.extend_with(*q);
            }
            r
        }
    }
}

// ─── Physique arcade ──────────────────────────────────────────────────────

/// Fait avancer les objets mobiles et les arrête contre les solides.
fn physique(objets: &[Value], dt: f32, fonction: &str, line: usize) -> FariResult<()> {
    if dt <= 0.0 {
        return Ok(());
    }
    let solides: Vec<(usize, Forme)> = objets.iter().filter(|o| vrai(o, "solide")).filter_map(|o| Some((ident(o), forme_de(o)?))).collect();
    for o in objets {
        let mobile = ["vx", "vy", "ax", "ay", "gravite"].iter().any(|k| lire(o, k).is_some());
        if !mobile {
            continue;
        }
        let mut vx = lire_n(o, &["vx"]).unwrap_or(0.0) as f32;
        let mut vy = lire_n(o, &["vy"]).unwrap_or(0.0) as f32;
        vx += lire_n(o, &["ax"]).unwrap_or(0.0) as f32 * dt;
        vy += (lire_n(o, &["ay"]).unwrap_or(0.0) + lire_n(o, &["gravite"]).unwrap_or(0.0)) as f32 * dt;
        if let Some(a) = lire_n(o, &["amorti", "friction"]) {
            let k = (1.0 - a.clamp(0.0, 1.0) as f32).powf(dt);
            vx *= k;
            vy *= k;
        }
        if let Some(m) = lire_n(o, &["vmax", "vitesse_max"]) {
            let v = Vec2::new(vx, vy);
            if v.length() > m as f32 {
                let v = v.normalized() * m as f32;
                vx = v.x;
                vy = v.y;
            }
        }
        let (mut x, mut y) = (lire_n(o, &["x"]).unwrap_or(0.0) as f32, lire_n(o, &["y"]).unwrap_or(0.0) as f32);
        let bloque = !vrai(o, "solide") && !vrai(o, "traversable") && !solides.is_empty();
        let rebond = lire_n(o, &["rebond"]).unwrap_or(0.0).clamp(0.0, 1.0) as f32;
        let (mut sol, mut mur, mut plafond) = (false, false, false);
        if bloque {
            let id = ident(o);
            let Some(f0) = forme_de(o) else { continue };
            let taille_min = englobant(&f0).size().min_elem().max(1.0);
            // Sous-pas : jamais plus d'une demi-taille par pas (pas de traversée).
            let pas = ((vx.abs().max(vy.abs()) * dt / (taille_min / 2.0)).ceil() as usize).clamp(1, 32);
            let h = dt / pas as f32;
            for _ in 0..pas {
                for axe in 0..2 {
                    if axe == 0 { x += vx * h } else { y += vy * h }
                    let f = deplacee(&f0, Vec2::new(x, y) - origine(&f0));
                    for (sid, s) in &solides {
                        if *sid == id {
                            continue;
                        }
                        let Some(d) = geometrie::separation(&f, s) else { continue };
                        let d = if axe == 0 { Vec2::new(d.x, 0.0) } else { Vec2::new(0.0, d.y) };
                        if d == Vec2::ZERO {
                            continue;
                        }
                        x += d.x;
                        y += d.y;
                        if axe == 0 {
                            mur = true;
                            vx = -vx * rebond;
                        } else {
                            if d.y < 0.0 { sol = true } else { plafond = true }
                            vy = -vy * rebond;
                            // Un rebond trop faible n'en est pas un : l'objet se pose.
                            if sol && vy.abs() < 1.0 {
                                vy = 0.0;
                            }
                        }
                        break;
                    }
                }
            }
        } else {
            x += vx * dt;
            y += vy * dt;
        }
        let reel = |v: f32| Value::Float(v as f64);
        let mut champs = vec![("x", reel(x)), ("y", reel(y)), ("vx", reel(vx)), ("vy", reel(vy))];
        if bloque {
            champs.extend([("sur_sol", Value::Bool(sol)), ("contre_mur", Value::Bool(mur)), ("contre_plafond", Value::Bool(plafond))]);
        }
        ecrire(o, fonction, champs, line)?;
    }
    Ok(())
}

/// Point de référence d'une forme (x, y de l'objet).
fn origine(f: &Forme) -> Vec2 {
    match f {
        Forme::Rect(r) => r.min.to_vec2(),
        Forme::Cercle(c, _) => c.to_vec2(),
        Forme::Poly(p) => p.first().map(|q| q.to_vec2()).unwrap_or_default(),
    }
}

fn deplacee(f: &Forme, d: Vec2) -> Forme {
    match f {
        Forme::Rect(r) => Forme::Rect(r.translate(d)),
        Forme::Cercle(c, r) => Forme::Cercle(*c + d, *r),
        Forme::Poly(p) => Forme::Poly(p.iter().map(|q| *q + d).collect()),
    }
}

/// Paires d'objets qui se touchent parmi `formes`, triées par une grille.
fn paires(formes: &[(usize, Forme)]) -> Vec<(usize, usize)> {
    if formes.len() < 2 {
        return Vec::new();
    }
    let boites: Vec<Rect> = formes.iter().map(|(_, f)| englobant(f)).collect();
    let mut tailles: Vec<f32> = boites.iter().map(|b| b.size().max_elem()).collect();
    tailles.sort_by(f32::total_cmp);
    let case = (tailles[tailles.len() / 2] * 2.0).max(8.0);
    let mut grille: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    for (i, b) in boites.iter().enumerate() {
        for cx in (b.min.x / case).floor() as i32..=(b.max.x / case).floor() as i32 {
            for cy in (b.min.y / case).floor() as i32..=(b.max.y / case).floor() as i32 {
                grille.entry((cx, cy)).or_default().push(i);
            }
        }
    }
    let mut vues = std::collections::HashSet::new();
    let mut res = Vec::new();
    for occupants in grille.values() {
        for (k, &i) in occupants.iter().enumerate() {
            for &j in &occupants[k + 1..] {
                let p = (i.min(j), i.max(j));
                if vues.insert(p) && geometrie::rects(&boites[p.0], &boites[p.1]) && geometrie::se_touchent(&formes[p.0].1, &formes[p.1].1) {
                    res.push(p);
                }
            }
        }
    }
    res.sort_unstable();
    res
}

// ─── Mise à jour et dessin ─────────────────────────────────────────────────

fn objets_du_haut() -> Vec<Value> {
    avec(|m| {
        let i = m.actif.filter(|i| *i < m.pile.len()).unwrap_or(m.pile.len().saturating_sub(1));
        m.pile.get(i).map(|n| n.objets.clone()).unwrap_or_default()
    })
}

/// Prépare un objet qui va entrer dans la scène : `sur_sol`… existent dès
/// l'ajout, `o["sur_sol"]` marche avant la 1re image.
fn preparer(o: &Value, fonction: &str, line: usize) -> FariResult<()> {
    let mobile = ["vx", "vy", "ax", "ay", "gravite"].iter().any(|k| lire(o, k).is_some());
    if !mobile || vrai(o, "solide") || vrai(o, "traversable") {
        return Ok(());
    }
    let champs = ["sur_sol", "contre_mur", "contre_plafond"].into_iter().filter(|k| lire(o, k).is_none());
    ecrire(o, fonction, champs.map(|k| (k, Value::Bool(false))).collect(), line)
}

fn appliquer_attente(interp: &mut Interpreter, line: usize) -> FariResult<()> {
    loop {
        let (ajouts, retraits) = avec(|m| (std::mem::take(&mut m.a_ajouter), std::mem::take(&mut m.a_retirer)));
        if ajouts.is_empty() && retraits.is_empty() {
            return Ok(());
        }
        avec(|m| {
            if let Some(n) = m.pile.last_mut() {
                n.objets.retain(|o| !retraits.contains(&ident(o)));
                for o in &ajouts {
                    if !n.objets.iter().any(|x| ident(x) == ident(o)) {
                        n.objets.push(o.clone());
                    }
                }
            }
        });
        for o in &ajouts {
            crochet(interp, o, "demarrer", vec![], line)?;
        }
    }
}

/// `fonction` : la prédéfinie appelée, pour les messages.
fn mettre_a_jour(interp: &mut Interpreter, fonction: &str, line: usize) -> FariResult<()> {
    let dt = super::avec(|e| e.horloge.dt) as f32;
    let gen = avec(|m| m.generation);
    // La scène a changé pendant un rappel : le reste de cette image concerne l'ancienne.
    let change = || avec(|m| m.generation != gen);
    appliquer_attente(interp, line)?;
    let scene = avec(|m| m.pile.last().map(|n| n.scene.clone()).unwrap_or(Value::Null));

    // Touches et clics : à la scène d'abord, puis aux objets qui les attendent.
    let (touches, clics, souris, cam_inv) = super::avec(|e| {
        let touches: Vec<String> = e.entrees.noms_enfoncees().into_iter()
            .filter(|n| super::entrees::touche(n).is_some_and(|t| e.entrees.appuyee(t))).collect();
        let clics: Vec<usize> = (0..5).filter(|b| e.entrees.bouton_appuye(*b)).collect();
        (touches, clics, e.entrees.souris, e.camera_trans().inverse())
    });
    const BOUTONS: [&str; 5] = ["gauche", "droite", "milieu", "precedent", "suivant"];
    for t in &touches {
        crochet(interp, &scene, "touche_appuyee", vec![Value::Str(t.clone())], line)?;
        if change() {
            return Ok(());
        }
    }
    for b in &clics {
        crochet(interp, &scene, "clic", vec![Value::Str(BOUTONS[*b].into())], line)?;
        if change() {
            return Ok(());
        }
    }
    crochet(interp, &scene, "mettre_a_jour", vec![Value::Float(dt as f64)], line)?;
    if change() {
        return Ok(());
    }
    appliquer_attente(interp, line)?;
    let objets = objets_du_haut();
    if !touches.is_empty() || !clics.is_empty() {
        for o in &objets {
            for t in &touches {
                crochet(interp, o, "touche_appuyee", vec![Value::Str(t.clone())], line)?;
                if change() {
                    return Ok(());
                }
            }
            if !clics.is_empty() && a_crochet(interp, o, "clic") {
                let p = if vrai(o, "hud") { souris } else { cam_inv.map(|t| t.appliquer(souris)).unwrap_or(souris) };
                if forme_de(o).is_some_and(|f| match f {
                    Forme::Rect(r) => r.contains(p),
                    Forme::Cercle(c, r) => (p - c).length() <= r,
                    Forme::Poly(pts) => geometrie::point_dans_polygone(p, &pts),
                }) {
                    for b in &clics {
                        crochet(interp, o, "clic", vec![Value::Str(BOUTONS[*b].into())], line)?;
                        if change() {
                            return Ok(());
                        }
                    }
                }
            }
        }
    }

    for o in &objets {
        if !vrai(o, "mort") {
            crochet(interp, o, "mettre_a_jour", vec![Value::Float(dt as f64)], line)?;
            if change() {
                return Ok(());
            }
        }
    }
    let objets = { appliquer_attente(interp, line)?; objets_du_haut() };
    physique(&objets, dt, fonction, line)?;

    // Durée de vie.
    for o in &objets {
        if let Some(d) = lire_n(o, &["duree"]) {
            let d = d - dt as f64;
            let mut champs = vec![("duree", Value::Float(d))];
            if d <= 0.0 {
                champs.push(("mort", Value::Bool(true)));
            }
            ecrire(o, fonction, champs, line)?;
        }
    }

    // Collisions : règles quand_collision et crochets en_collision.
    let regles = avec(|m| m.regles.clone());
    let interesses: Vec<bool> = objets.iter().map(|o| a_crochet(interp, o, "en_collision") || regles.iter().any(|(a, b, _)| dans_groupe(o, a) || dans_groupe(o, b))).collect();
    if interesses.iter().any(|x| *x) {
        let formes: Vec<(usize, Forme)> = objets.iter().enumerate().filter_map(|(i, o)| Some((i, forme_de(o)?))).collect();
        for (a, b) in paires(&formes) {
            let (i, j) = (formes[a].0, formes[b].0);
            if !interesses[i] && !interesses[j] {
                continue;
            }
            let (oi, oj) = (&objets[i], &objets[j]);
            if vrai(oi, "mort") || vrai(oj, "mort") {
                continue;
            }
            crochet(interp, oi, "en_collision", vec![oj.clone()], line)?;
            crochet(interp, oj, "en_collision", vec![oi.clone()], line)?;
            if change() {
                return Ok(());
            }
            for (ga, gb, f) in &regles {
                if dans_groupe(oi, ga) && dans_groupe(oj, gb) {
                    super::appeler_adapte(interp, f, vec![oi.clone(), oj.clone()], line)?;
                } else if dans_groupe(oj, ga) && dans_groupe(oi, gb) {
                    super::appeler_adapte(interp, f, vec![oj.clone(), oi.clone()], line)?;
                }
                if change() {
                    return Ok(());
                }
            }
        }
    }

    // Morts retirés, ajouts appliqués.
    let morts: Vec<usize> = objets_du_haut().iter().filter(|o| vrai(o, "mort")).map(ident).collect();
    avec(|m| m.a_retirer.extend(morts));
    appliquer_attente(interp, line)?;

    // Caméra qui suit un objet.
    if let Some((o, lissage)) = avec(|m| m.suivi.clone()) {
        if let Some(f) = forme_de(&o) {
            let c = englobant(&f).center();
            super::avec(|e| {
                let cam = e.camera.get_or_insert(super::Camera { x: c.x, y: c.y, zoom: 1.0, rotation: 0.0 });
                let k = if lissage <= 0.0 { 1.0 } else { 1.0 - (-dt / lissage).exp() };
                cam.x += (c.x - cam.x) * k;
                cam.y += (c.y - cam.y) * k;
            });
        }
    }
    Ok(())
}

/// Dessine un objet sans méthode `dessiner` d'après ses champs.
fn dessin_auto(o: &Value, line: usize) -> FariResult<()> {
    if lire(o, "visible").is_some_and(|v| !v.is_truthy()) {
        return Ok(());
    }
    let x = lire_n(o, &["x"]).unwrap_or(0.0);
    let y = lire_n(o, &["y"]).unwrap_or(0.0);
    let couleur = lire(o, "couleur");
    if let Some(img) = lire(o, "image") {
        let mut opts: Vec<(&str, Value)> = Vec::new();
        for k in ["rotation", "echelle", "miroir_x", "miroir_y", "opacite", "teinte", "origine"] {
            if let Some(v) = lire(o, k) {
                opts.push((k, v));
            }
        }
        if let (Some(l), Some(h)) = (lire(o, "l").or_else(|| lire(o, "largeur")), lire(o, "h").or_else(|| lire(o, "hauteur"))) {
            if lire(o, "echelle").is_none() {
                opts.push(("largeur", l));
                opts.push(("hauteur", h));
            }
        }
        super::base("dessiner_image", &[img, Value::Float(x), Value::Float(y), super::dict(opts)], line)?;
    } else if let Some(r) = lire_n(o, &["r", "rayon"]) {
        super::base("cercle", &[Value::Float(x), Value::Float(y), Value::Float(r), couleur.unwrap_or(Value::Str("blanc".into()))], line)?;
    } else if let Some(t) = taille(o) {
        let c = couleur.unwrap_or(Value::Str("blanc".into()));
        let rot = lire_n(o, &["rotation"]).unwrap_or(0.0);
        if rot != 0.0 {
            super::base("transformer_pousser", &[], line)?;
            super::base("translater", &[Value::Float(x + t.x as f64 / 2.0), Value::Float(y + t.y as f64 / 2.0)], line)?;
            super::base("tourner", &[Value::Float(rot)], line)?;
            super::base("rectangle", &[Value::Float(-t.x as f64 / 2.0), Value::Float(-t.y as f64 / 2.0), Value::Float(t.x as f64), Value::Float(t.y as f64), c], line)?;
            super::base("transformer_tirer", &[], line)?;
        } else {
            super::base("rectangle", &[Value::Float(x), Value::Float(y), Value::Float(t.x as f64), Value::Float(t.y as f64), c], line)?;
        }
    }
    if let Some(t) = lire(o, "texte") {
        let taille = lire(o, "taille_texte").unwrap_or(Value::Int(20));
        let c = lire(o, "couleur_texte").unwrap_or(Value::Str("blanc".into()));
        super::base("dessiner_texte", &[t, Value::Float(x), Value::Float(y), taille, c], line)?;
    }
    Ok(())
}

pub fn dessiner(interp: &mut Interpreter, line: usize) -> FariResult<()> {
    // Niveaux visibles : le plus haut, et ceux du dessous tant que le niveau
    // au-dessus est `transparente` (menu de pause par-dessus la partie).
    let niveaux: Vec<(usize, Value, Vec<Value>)> = avec(|m| {
        let mut debut = m.pile.len().saturating_sub(1);
        while debut > 0 && vrai(&m.pile[debut].scene, "transparente") {
            debut -= 1;
        }
        m.pile.iter().enumerate().skip(debut).map(|(i, n)| (i, n.scene.clone(), n.objets.clone())).collect()
    });
    for (indice, scene, objets) in niveaux {
        avec(|m| m.actif = Some(indice));
        let r = dessiner_niveau(interp, &scene, &objets, line);
        avec(|m| m.actif = None);
        r?;
    }
    Ok(())
}

fn dessiner_niveau(interp: &mut Interpreter, scene: &Value, objets: &[Value], line: usize) -> FariResult<()> {
    crochet(interp, scene, "dessiner", vec![], line)?;
    let mut tries: Vec<(f64, usize, &Value)> = objets.iter().enumerate().map(|(i, o)| (lire_n(o, &["z"]).unwrap_or(0.0), i, o)).collect();
    tries.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let monde: Vec<&Value> = tries.iter().filter(|t| !vrai(t.2, "hud")).map(|t| t.2).collect();
    let hud: Vec<&Value> = tries.iter().filter(|t| vrai(t.2, "hud")).map(|t| t.2).collect();
    for o in monde {
        dessiner_objet(interp, o, line)?;
    }
    // Interface (objets `hud`, puis `dessiner_dessus` de la scène) : hors caméra.
    let camera = super::avec(|e| e.camera.take());
    let r = hud.into_iter().try_for_each(|o| dessiner_objet(interp, o, line))
        .and_then(|_| crochet(interp, scene, "dessiner_dessus", vec![], line).map(|_| ()));
    super::avec(|e| e.camera = camera);
    r
}

fn dessiner_objet(interp: &mut Interpreter, o: &Value, line: usize) -> FariResult<()> {
    if lire(o, "visible").is_some_and(|v| !v.is_truthy()) {
        return Ok(());
    }
    if a_crochet(interp, o, "dessiner") {
        crochet(interp, o, "dessiner", vec![], line).map(|_| ())
    } else {
        dessin_auto(o, line)
    }
}

fn objet_valide(v: &Value, fonction: &str, line: usize) -> FariResult<()> {
    match v {
        Value::Dict(_) | Value::Instance(_) => Ok(()),
        _ => Err(FariError::at(format!("{fonction} : objet attendu (instance d'archet ou dict), reçu {}.", v.type_name()), line)),
    }
}

pub fn appeler(interp: &mut Interpreter, nom: &str, args: &[Value], line: usize) -> FariResult<Value> {
    let arg0 = || args.first().cloned().unwrap_or(Value::Null);
    match nom {
        "objet" => {
            let o = match args.first() {
                None | Some(Value::Null) => super::dict(vec![]),
                Some(Value::Dict(d)) => Value::Dict(d.clone()),
                Some(v) => return Err(FariError::at(format!("{nom}(proprietes) : dict attendu, reçu {}.", v.type_name()), line)),
            };
            preparer(&o, nom, line)?;
            avec(|m| m.a_ajouter.push(o.clone()));
            appliquer_attente(interp, line)?;
            Ok(o)
        }
        "objet_ajouter" => {
            let o = arg0();
            objet_valide(&o, nom, line)?;
            preparer(&o, nom, line)?;
            avec(|m| m.a_ajouter.push(o.clone()));
            appliquer_attente(interp, line)?;
            Ok(o)
        }
        "objet_retirer" => {
            let o = arg0();
            objet_valide(&o, nom, line)?;
            ecrire(&o, nom, vec![("mort", Value::Bool(true))], line)?;
            avec(|m| m.a_retirer.push(ident(&o)));
            appliquer_attente(interp, line)?;
            Ok(Value::Null)
        }
        "objets" => {
            let tous = objets_du_haut();
            Ok(liste(match args.first() {
                Some(Value::Str(g)) => tous.into_iter().filter(|o| dans_groupe(o, g)).collect(),
                _ => tous,
            }))
        }
        "objets_vider" => {
            avec(|m| {
                if let Some(n) = m.pile.last_mut() {
                    n.objets.clear();
                }
                m.a_ajouter.clear();
            });
            Ok(Value::Null)
        }
        "objet_touche" => {
            // objet_touche(o, groupe) : premier objet du groupe qui touche o (ou nul).
            let o = arg0();
            objet_valide(&o, nom, line)?;
            let g = args.get(1).map(Value::to_display).unwrap_or_else(|| "tous".into());
            let Some(f) = forme_de(&o) else { return Ok(Value::Null) };
            Ok(objets_du_haut().into_iter()
                .find(|x| ident(x) != ident(&o) && dans_groupe(x, &g) && !vrai(x, "mort") && forme_de(x).is_some_and(|fx| geometrie::se_touchent(&f, &fx)))
                .unwrap_or(Value::Null))
        }
        "monde_jouer" | "scene_jouer" => {
            mettre_a_jour(interp, nom, line)?;
            dessiner(interp, line)?;
            Ok(Value::Null)
        }
        "monde_mettre_a_jour" => mettre_a_jour(interp, nom, line).map(|_| Value::Null),
        "monde_dessiner" => dessiner(interp, line).map(|_| Value::Null),
        "scene_changer" | "scene_empiler" => {
            let s = arg0();
            objet_valide(&s, nom, line)?;
            if nom == "scene_changer" {
                // Toutes les scènes empilées sont quittées.
                let anciennes: Vec<Value> = avec(|m| m.pile.iter().rev().map(|n| n.scene.clone()).collect());
                for a in anciennes {
                    crochet(interp, &a, "sortir", vec![], line)?;
                }
                avec(|m| {
                    m.pile.clear();
                    m.a_ajouter.clear();
                    m.a_retirer.clear();
                    m.suivi = None;
                });
            }
            avec(|m| {
                m.pile.push(Niveau { scene: s.clone(), objets: Vec::new() });
                m.generation += 1;
            });
            crochet(interp, &s, "entrer", vec![], line)?;
            appliquer_attente(interp, line)?;
            Ok(Value::Null)
        }
        "scene_depiler" => {
            let partie = avec(|m| {
                m.generation += 1;
                if m.pile.len() > 1 { m.pile.pop() } else { None }
            });
            match partie {
                Some(n) => {
                    crochet(interp, &n.scene, "sortir", vec![], line)?;
                    Ok(n.scene)
                }
                None => Err(FariError::at(format!("{nom} : aucune scène empilée à retirer."), line)),
            }
        }
        "scene_courante" => Ok(avec(|m| m.pile.last().map(|n| n.scene.clone()).unwrap_or(Value::Null))),
        "quand_collision" => {
            let a = args.first().map(Value::to_display).ok_or_else(|| FariError::at(format!("{nom}(groupe_a, groupe_b, fonction) : groupes attendus."), line))?;
            let b = args.get(1).map(Value::to_display).ok_or_else(|| FariError::at(format!("{nom} : second groupe attendu."), line))?;
            let f = match args.get(2) {
                Some(f @ Value::Func(_)) => f.clone(),
                _ => return Err(FariError::at(format!("{nom} : fonction (a, b) attendue en troisième argument."), line)),
            };
            avec(|m| m.regles.push((a, b, f)));
            Ok(Value::Null)
        }
        "camera_suivre" => {
            let o = arg0();
            if matches!(o, Value::Null) {
                avec(|m| m.suivi = None);
            } else {
                objet_valide(&o, nom, line)?;
                let lissage = nombre_ou(args, 1, 0.0) as f32;
                avec(|m| m.suivi = Some((o, lissage)));
            }
            Ok(Value::Null)
        }
        "sur_sol" => Ok(Value::Bool(vrai(&arg0(), "sur_sol"))),
        _ => Err(FariError::at(format!("Fonction '{nom}' inconnue."), line)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn obj(champs: Vec<(&str, Value)>) -> Value {
        super::super::dict(champs)
    }
    fn f(v: f64) -> Value {
        Value::Float(v)
    }

    #[test]
    fn chute_et_pose_sur_le_sol() {
        let balle = obj(vec![("x", f(10.0)), ("y", f(0.0)), ("l", f(10.0)), ("h", f(10.0)), ("vy", f(0.0)), ("gravite", f(1000.0))]);
        let sol = obj(vec![("x", f(0.0)), ("y", f(100.0)), ("l", f(200.0)), ("h", f(20.0)), ("solide", Value::Bool(true))]);
        let objets = vec![balle.clone(), sol.clone()];
        for _ in 0..120 {
            physique(&objets, 1.0 / 60.0, "monde_jouer", 1).unwrap();
        }
        let y = lire_n(&balle, &["y"]).unwrap();
        assert!((y - 90.0).abs() < 0.01, "posée sur le sol : y = {y}");
        assert!(vrai(&balle, "sur_sol"));
        assert_eq!(lire_n(&balle, &["vy"]).unwrap(), 0.0);
        assert_eq!(lire_n(&sol, &["y"]).unwrap(), 100.0, "le sol ne bouge pas");
    }

    #[test]
    fn mur_et_rebond_sans_traversee() {
        // Très rapide : 3000 px/s contre un mur fin de 4 px — pas de traversée.
        let balle = obj(vec![("x", f(0.0)), ("y", f(0.0)), ("r", f(5.0)), ("vx", f(3000.0)), ("rebond", f(1.0))]);
        let mur = obj(vec![("x", f(100.0)), ("y", f(-50.0)), ("l", f(4.0)), ("h", f(100.0)), ("solide", Value::Bool(true))]);
        let objets = vec![balle.clone(), mur];
        physique(&objets, 1.0 / 20.0, "monde_jouer", 1).unwrap();
        let x = lire_n(&balle, &["x"]).unwrap();
        assert!(x <= 95.0 + 1e-3, "reste devant le mur : x = {x}");
        assert!(lire_n(&balle, &["vx"]).unwrap() < 0.0, "rebondit");
        assert!(vrai(&balle, "contre_mur"));
    }

    #[test]
    fn objet_type_que_la_physique_refuse_reste_intact() {
        // Devant un solide, la physique écrit `sur_sol`…, des booléens : un
        // `dict[texte, reel]` les refuse, et la position calculée avec eux
        // n'est pas écrite non plus. Sans solide, l'objet avance.
        use crate::value::{FariDict, TypeDict};
        use fari_runtime::messages::OuElement;
        let d = FariDict::nouveau([("x", f(1.0)), ("y", f(2.0)), ("vx", f(60.0)), ("r", f(5.0))].map(|(k, v)| (k.to_string(), v)).into());
        d.naitre(TypeDict::lire("dict[texte, reel]").ok().flatten().unwrap(), OuElement::Methode("objet")).unwrap();
        let mur = obj(vec![("x", f(100.0)), ("y", f(-50.0)), ("l", f(4.0)), ("h", f(100.0)), ("solide", Value::Bool(true))]);
        let e = physique(&[Value::Dict(d.clone()), mur], 0.5, "monde_jouer", 7).unwrap_err();
        assert_eq!(e.message, "monde_jouer(): valeur de dict[texte, reel], clé 'sur_sol' — type 'reel' attendu, reçu 'bool' (valeur : faux).");
        assert_eq!(e.line, Some(7));
        assert_eq!(Value::Dict(d.clone()).to_display(), "{x: 1.0, y: 2.0, vx: 60.0, r: 5.0}");
        physique(&[Value::Dict(d.clone())], 0.5, "monde_jouer", 7).unwrap();
        assert_eq!(Value::Dict(d).to_display(), "{x: 31.0, y: 2.0, vx: 60.0, r: 5.0, vy: 0.0}");
    }

    #[test]
    fn paires_par_grille() {
        let formes: Vec<(usize, Forme)> = (0..50).map(|i| (i, Forme::Rect(Rect::from_min_size(Pos2::new(i as f32 * 10.0, 0.0), Vec2::new(12.0, 12.0))))).collect();
        let p = paires(&formes);
        assert_eq!(p.len(), 49, "chaque carré touche son voisin");
        assert!(p.iter().all(|(a, b)| b - a == 1));
    }
}
