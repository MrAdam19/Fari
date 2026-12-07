//! Géométrie des jeux : vecteurs, collisions, triangulation, courbes
//! d'adoucissement, bruit de Perlin. Fonctions pures, sans fenêtre.
//!
//! Angles en **degrés** dans le script (sens horaire à l'écran, l'axe y
//! descendant), en radians dans le code Rust.
//! Formes acceptées par les collisions :
//! - rectangle : `[x, y, l, h]` (coin haut-gauche) ou dict/objet avec
//!   `x`, `y`, `l`/`largeur`, `h`/`hauteur` ;
//! - cercle : `[x, y, r]` (centre) ou dict/objet avec `x`, `y`, `r`/`rayon` ;
//! - polygone : liste de points `[[x, y], …]` ou dict/objet avec `points`.

use std::cell::RefCell;

use egui::{Pos2, Rect, Vec2};

use super::{liste, nombre, nombre_ou, pt, reel};
use crate::error::{FariError, FariResult};
use crate::value::Value;

pub const NOMS: &[&str] = &[
    "distance", "angle_vers", "interpoler", "approcher", "enrouler", "radians", "degres",
    "vec_ajouter", "vec_soustraire", "vec_multiplier", "vec_diviser", "vec_longueur", "vec_normaliser",
    "vec_distance", "vec_scalaire", "vec_vectoriel", "vec_angle", "vec_depuis_angle", "vec_tourner",
    "vec_interpoler", "vec_limiter", "vec_reflechir", "vec_perpendiculaire",
    "collision", "collision_rects", "collision_cercles", "collision_cercle_rect", "collision_polygones",
    "point_dans", "point_dans_rect", "point_dans_cercle", "point_dans_polygone",
    "segments_croisement", "separation", "rayon_lancer",
    "adoucir", "bruit", "bruit_fractal", "bruit_graine",
];

// ─── Formes ──────────────────────────────────────────────────────────────

#[derive(Clone, Debug, PartialEq)]
pub enum Forme {
    Rect(Rect),
    Cercle(Pos2, f32),
    Poly(Vec<Pos2>),
}

/// Lit un champ numérique d'un dict ou d'une instance (premier nom trouvé).
pub fn champ_nombre(v: &Value, noms: &[&str]) -> Option<f64> {
    let lire = |m: &indexmap::IndexMap<String, Value>| noms.iter().find_map(|n| m.get(*n).and_then(Value::to_number));
    match v {
        Value::Dict(d) => lire(&d.0.lock().unwrap()),
        Value::Instance(i) => lire(&i.attrs.lock().unwrap()),
        _ => None,
    }
}

fn champ_valeur(v: &Value, nom: &str) -> Option<Value> {
    match v {
        Value::Dict(d) => d.0.lock().unwrap().get(nom).cloned(),
        Value::Instance(i) => i.attrs.lock().unwrap().get(nom).cloned(),
        _ => None,
    }
}

/// Liste de points : `[[x, y], …]`, `[{"x":…, "y":…}, …]` ou à plat `[x1, y1, x2, y2, …]`.
pub fn points(v: &Value, fonction: &str, line: usize) -> FariResult<Vec<Pos2>> {
    let Value::List(l) = v else {
        return Err(FariError::at(format!("{fonction} : liste de points attendue."), line));
    };
    let l = l.0.lock().unwrap().clone();
    if l.iter().all(|x| matches!(x, Value::Int(_) | Value::Float(_))) {
        if l.len() % 2 != 0 {
            return Err(FariError::at(format!("{fonction} : liste à plat de coordonnées de longueur impaire."), line));
        }
        return Ok(l.chunks(2).map(|c| Pos2::new(reel(&c[0]), reel(&c[1]))).collect());
    }
    l.iter().map(|p| pt(p, fonction, line)).collect()
}

/// Reconnaît la forme d'une valeur (voir l'en-tête du module).
pub fn forme(v: &Value, fonction: &str, line: usize) -> FariResult<Forme> {
    let erreur = || FariError::at(format!(
        "{fonction} : forme attendue — rectangle [x, y, l, h], cercle [x, y, r], polygone [[x, y], …] ou objet avec x, y et l/h ou r."), line);
    match v {
        Value::List(l) => {
            let elems = l.0.lock().unwrap().clone();
            let nombres: Option<Vec<f32>> = elems.iter().map(|x| match x {
                Value::Int(_) | Value::Float(_) => Some(reel(x)),
                _ => None,
            }).collect();
            match nombres.as_deref() {
                Some([x, y, l, h]) => Ok(Forme::Rect(Rect::from_min_size(Pos2::new(*x, *y), Vec2::new(*l, *h)))),
                Some([x, y, r]) => Ok(Forme::Cercle(Pos2::new(*x, *y), *r)),
                Some(_) => Err(erreur()),
                None => Ok(Forme::Poly(points(v, fonction, line)?)),
            }
        }
        Value::Dict(_) | Value::Instance(_) => {
            if let Some(p) = champ_valeur(v, "points") {
                // Points relatifs à (x, y) s'ils sont donnés.
                let decal = Vec2::new(
                    champ_nombre(v, &["x"]).unwrap_or(0.0) as f32,
                    champ_nombre(v, &["y"]).unwrap_or(0.0) as f32,
                );
                return Ok(Forme::Poly(points(&p, fonction, line)?.into_iter().map(|q| q + decal).collect()));
            }
            let x = champ_nombre(v, &["x"]).ok_or_else(erreur)? as f32;
            let y = champ_nombre(v, &["y"]).ok_or_else(erreur)? as f32;
            if let Some(r) = champ_nombre(v, &["r", "rayon"]) {
                return Ok(Forme::Cercle(Pos2::new(x, y), r as f32));
            }
            let l = champ_nombre(v, &["l", "largeur"]).ok_or_else(erreur)? as f32;
            let h = champ_nombre(v, &["h", "hauteur"]).ok_or_else(erreur)? as f32;
            Ok(Forme::Rect(Rect::from_min_size(Pos2::new(x, y), Vec2::new(l, h))))
        }
        _ => Err(erreur()),
    }
}

fn coins(r: &Rect) -> Vec<Pos2> {
    vec![r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()]
}

/// Chevauchement strict de deux formes (se toucher par un bord ne compte pas).
pub fn se_touchent(a: &Forme, b: &Forme) -> bool {
    use Forme::*;
    match (a, b) {
        (Rect(r1), Rect(r2)) => rects(r1, r2),
        (Cercle(c1, r1), Cercle(c2, r2)) => (*c1 - *c2).length_sq() < (r1 + r2) * (r1 + r2),
        (Cercle(c, r), Rect(re)) | (Rect(re), Cercle(c, r)) => cercle_rect(*c, *r, re),
        (Poly(p), Rect(re)) | (Rect(re), Poly(p)) => polygones(p, &coins(re)),
        (Poly(p1), Poly(p2)) => polygones(p1, p2),
        (Poly(p), Cercle(c, r)) | (Cercle(c, r), Poly(p)) => {
            point_dans_polygone(*c, p) || aretes(p).any(|(a, b)| distance_segment(*c, a, b) < *r)
        }
    }
}

pub fn rects(a: &Rect, b: &Rect) -> bool {
    a.min.x < b.max.x && b.min.x < a.max.x && a.min.y < b.max.y && b.min.y < a.max.y
}

pub fn cercle_rect(c: Pos2, r: f32, re: &Rect) -> bool {
    let proche = Pos2::new(c.x.clamp(re.min.x, re.max.x), c.y.clamp(re.min.y, re.max.y));
    (c - proche).length_sq() < r * r
}

fn aretes(p: &[Pos2]) -> impl Iterator<Item = (Pos2, Pos2)> + '_ {
    (0..p.len()).map(move |i| (p[i], p[(i + 1) % p.len()]))
}

pub fn distance_segment(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let t = if ab.length_sq() > 0.0 { ((p - a).dot(ab) / ab.length_sq()).clamp(0.0, 1.0) } else { 0.0 };
    (p - (a + ab * t)).length()
}

pub fn point_dans_polygone(p: Pos2, poly: &[Pos2]) -> bool {
    let mut dedans = false;
    for (a, b) in aretes(poly) {
        if (a.y > p.y) != (b.y > p.y) {
            let x = a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x);
            if p.x < x {
                dedans = !dedans;
            }
        }
    }
    dedans
}

/// Deux polygones quelconques se chevauchent-ils ? (une arête en croise une
/// autre, ou l'un contient un sommet de l'autre).
pub fn polygones(a: &[Pos2], b: &[Pos2]) -> bool {
    if a.len() < 3 || b.len() < 3 {
        return false;
    }
    if convexe(a) && convexe(b) {
        return separation_sat(a, b).is_some();
    }
    aretes(a).any(|(p, q)| aretes(b).any(|(r, s)| croisement(p, q, r, s).is_some()))
        || point_dans_polygone(a[0], b)
        || point_dans_polygone(b[0], a)
}

/// Théorème des axes séparateurs (polygones convexes) : vecteur minimal pour
/// sortir `a` de `b`, ou `None` s'ils ne se chevauchent pas.
pub fn separation_sat(a: &[Pos2], b: &[Pos2]) -> Option<Vec2> {
    let mut meilleur: Option<(f32, Vec2)> = None;
    for poly in [a, b] {
        for (p, q) in aretes(poly) {
            let arete = q - p;
            let axe = Vec2::new(-arete.y, arete.x).normalized();
            if !axe.is_finite() {
                continue;
            }
            let proj = |pts: &[Pos2]| {
                pts.iter().fold((f32::INFINITY, f32::NEG_INFINITY), |(mn, mx), v| {
                    let d = v.to_vec2().dot(axe);
                    (mn.min(d), mx.max(d))
                })
            };
            let (amin, amax) = proj(a);
            let (bmin, bmax) = proj(b);
            let chevauche = amax.min(bmax) - amin.max(bmin);
            if chevauche <= 0.0 {
                return None;
            }
            if meilleur.is_none_or(|(m, _)| chevauche < m) {
                // Orienter l'axe pour pousser `a` hors de `b`.
                let sens = if (amin + amax) / 2.0 < (bmin + bmax) / 2.0 { -1.0 } else { 1.0 };
                meilleur = Some((chevauche, axe * sens));
            }
        }
    }
    meilleur.map(|(d, axe)| axe * d)
}

/// Vecteur minimal pour sortir la forme `a` de la forme `b` (`None` si elles
/// ne se chevauchent pas). Polygones : convexes seulement.
pub fn separation(a: &Forme, b: &Forme) -> Option<Vec2> {
    use Forme::*;
    match (a, b) {
        (Rect(r1), Rect(r2)) => {
            if !rects(r1, r2) {
                return None;
            }
            let dx1 = r2.max.x - r1.min.x; // pousser a vers la droite
            let dx2 = r1.max.x - r2.min.x; // vers la gauche
            let dy1 = r2.max.y - r1.min.y;
            let dy2 = r1.max.y - r2.min.y;
            let dx = if dx1 < dx2 { dx1 } else { -dx2 };
            let dy = if dy1 < dy2 { dy1 } else { -dy2 };
            Some(if dx.abs() < dy.abs() { Vec2::new(dx, 0.0) } else { Vec2::new(0.0, dy) })
        }
        (Cercle(c1, r1), Cercle(c2, r2)) => {
            let d = *c1 - *c2;
            let l = d.length();
            if l >= r1 + r2 {
                return None;
            }
            let n = if l > 1e-6 { d / l } else { Vec2::new(0.0, -1.0) };
            Some(n * (r1 + r2 - l))
        }
        (Cercle(c, r), Rect(re)) => {
            let proche = Pos2::new(c.x.clamp(re.min.x, re.max.x), c.y.clamp(re.min.y, re.max.y));
            let d = *c - proche;
            let l = d.length();
            if l > 1e-6 {
                return (l < *r).then(|| d / l * (r - l));
            }
            // Centre dans le rectangle : sortir par le bord le plus proche.
            let options = [
                (c.x - re.min.x + r, Vec2::new(-1.0, 0.0)),
                (re.max.x - c.x + r, Vec2::new(1.0, 0.0)),
                (c.y - re.min.y + r, Vec2::new(0.0, -1.0)),
                (re.max.y - c.y + r, Vec2::new(0.0, 1.0)),
            ];
            let (d, n) = options.into_iter().min_by(|x, y| x.0.total_cmp(&y.0)).unwrap();
            Some(n * d)
        }
        (Rect(_), Cercle(..)) => separation(b, a).map(|v| -v),
        (Poly(p), Rect(re)) => separation_sat(p, &coins(re)),
        (Rect(re), Poly(p)) => separation_sat(&coins(re), p),
        (Poly(p1), Poly(p2)) => separation_sat(p1, p2),
        (Poly(p), Cercle(c, r)) => {
            let poly_cercle = points_ellipse(*c, Vec2::splat(*r), 0.0, *r);
            separation_sat(p, &poly_cercle)
        }
        (Cercle(..), Poly(_)) => separation(b, a).map(|v| -v),
    }
}

/// Point de croisement de deux segments, s'il existe.
pub fn croisement(a1: Pos2, a2: Pos2, b1: Pos2, b2: Pos2) -> Option<Pos2> {
    let r = a2 - a1;
    let s = b2 - b1;
    let denom = r.x * s.y - r.y * s.x;
    if denom.abs() < 1e-9 {
        return None;
    }
    let qp = b1 - a1;
    let t = (qp.x * s.y - qp.y * s.x) / denom;
    let u = (qp.x * r.y - qp.y * r.x) / denom;
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then(|| a1 + r * t)
}

/// Lancer de rayon : distance (en longueurs de `dir`) jusqu'à la forme.
pub fn rayon(origine: Pos2, dir: Vec2, f: &Forme) -> Option<f32> {
    match f {
        Forme::Rect(re) => {
            let mut tmin = f32::NEG_INFINITY;
            let mut tmax = f32::INFINITY;
            for (o, d, mn, mx) in [(origine.x, dir.x, re.min.x, re.max.x), (origine.y, dir.y, re.min.y, re.max.y)] {
                if d.abs() < 1e-12 {
                    if o < mn || o > mx {
                        return None;
                    }
                } else {
                    let (t1, t2) = ((mn - o) / d, (mx - o) / d);
                    tmin = tmin.max(t1.min(t2));
                    tmax = tmax.min(t1.max(t2));
                }
            }
            (tmax >= tmin.max(0.0)).then_some(tmin.max(0.0))
        }
        Forme::Cercle(c, r) => {
            let m = origine - *c;
            let a = dir.length_sq();
            if a < 1e-12 {
                return None;
            }
            let b = m.dot(dir);
            let cc = m.length_sq() - r * r;
            if cc <= 0.0 {
                return Some(0.0);
            }
            let disc = b * b - a * cc;
            if disc < 0.0 || b > 0.0 {
                return None;
            }
            Some((-b - disc.sqrt()) / a)
        }
        Forme::Poly(p) => {
            if point_dans_polygone(origine, p) {
                return Some(0.0);
            }
            let loin = origine + dir * 1e6;
            aretes(p)
                .filter_map(|(a, b)| croisement(origine, loin, a, b))
                .map(|q| (q - origine).length() / dir.length())
                .min_by(f32::total_cmp)
        }
    }
}

// ─── Polygones : convexité, triangulation, ellipses ──────────────────────

fn aire_signee(p: &[Pos2]) -> f32 {
    aretes(p).map(|(a, b)| a.x * b.y - b.x * a.y).sum::<f32>() / 2.0
}

pub fn convexe(p: &[Pos2]) -> bool {
    if p.len() < 4 {
        return true;
    }
    let mut signe = 0.0f32;
    for i in 0..p.len() {
        let (a, b, c) = (p[i], p[(i + 1) % p.len()], p[(i + 2) % p.len()]);
        let z = (b - a).x * (c - b).y - (b - a).y * (c - b).x;
        if z.abs() > 1e-6 {
            if signe == 0.0 {
                signe = z.signum();
            } else if z.signum() != signe {
                return false;
            }
        }
    }
    true
}

/// Triangulation par oreilles d'un polygone simple (même concave) : indices
/// de triangles dans `p`.
pub fn trianguler(p: &[Pos2]) -> Vec<u32> {
    let n = p.len();
    let mut res = Vec::with_capacity(n.saturating_sub(2) * 3);
    if n < 3 {
        return res;
    }
    let mut idx: Vec<usize> = (0..n).collect();
    if aire_signee(p) < 0.0 {
        idx.reverse();
    }
    let croix = |a: Pos2, b: Pos2, c: Pos2| (b - a).x * (c - a).y - (b - a).y * (c - a).x;
    let dans_triangle = |q: Pos2, a: Pos2, b: Pos2, c: Pos2| {
        croix(a, b, q) >= 0.0 && croix(b, c, q) >= 0.0 && croix(c, a, q) >= 0.0
    };
    let mut garde = 0;
    while idx.len() > 3 && garde < n * n {
        garde += 1;
        let m = idx.len();
        let mut trouve = false;
        for i in 0..m {
            let (ia, ib, ic) = (idx[(i + m - 1) % m], idx[i], idx[(i + 1) % m]);
            let (a, b, c) = (p[ia], p[ib], p[ic]);
            if croix(a, b, c) <= 0.0 {
                continue; // sommet rentrant
            }
            let oreille = idx.iter().all(|&j| j == ia || j == ib || j == ic || !dans_triangle(p[j], a, b, c));
            if oreille {
                res.extend_from_slice(&[ia as u32, ib as u32, ic as u32]);
                idx.remove(i);
                trouve = true;
                break;
            }
        }
        if !trouve {
            break; // polygone dégénéré : on finit en éventail
        }
    }
    for i in 1..idx.len().saturating_sub(1) {
        res.extend_from_slice(&[idx[0] as u32, idx[i] as u32, idx[i + 1] as u32]);
    }
    res
}

/// Points d'une ellipse (rayons `r`, tournée de `angle` radians) ; le nombre
/// de segments suit la taille à l'écran `rayon_ecran`.
pub fn points_ellipse(c: Pos2, r: Vec2, angle: f32, rayon_ecran: f32) -> Vec<Pos2> {
    arc(c, r, angle, 0.0, std::f32::consts::TAU, rayon_ecran, false)
}

/// Points d'un arc d'ellipse de `debut` à `fin` (radians) ; `inclure_fin`
/// ajoute le dernier point (arc ouvert).
pub fn arc(c: Pos2, r: Vec2, angle: f32, debut: f32, fin: f32, rayon_ecran: f32, inclure_fin: bool) -> Vec<Pos2> {
    let balayage = fin - debut;
    let n = ((rayon_ecran.abs().sqrt() * 4.0 * (balayage.abs() / std::f32::consts::TAU)).ceil() as usize).clamp(8, 256);
    let (sa, ca) = angle.sin_cos();
    let total = if inclure_fin { n + 1 } else { n };
    (0..total)
        .map(|i| {
            let t = debut + balayage * i as f32 / n as f32;
            let (s, co) = t.sin_cos();
            let (x, y) = (r.x * co, r.y * s);
            Pos2::new(c.x + x * ca - y * sa, c.y + x * sa + y * ca)
        })
        .collect()
}

// ─── Adoucissement (easing) ──────────────────────────────────────────────

/// Courbe d'adoucissement `nom` en `t` (0–1).
pub fn adoucir(nom: &str, t: f64) -> Option<f64> {
    use std::f64::consts::PI;
    let t = t.clamp(0.0, 1.0);
    let rebond = |t: f64| {
        let (n, d) = (7.5625, 2.75);
        if t < 1.0 / d {
            n * t * t
        } else if t < 2.0 / d {
            let t = t - 1.5 / d;
            n * t * t + 0.75
        } else if t < 2.5 / d {
            let t = t - 2.25 / d;
            n * t * t + 0.9375
        } else {
            let t = t - 2.625 / d;
            n * t * t + 0.984375
        }
    };
    let entree = |f: &dyn Fn(f64) -> f64| f(t);
    let sortie = |f: &dyn Fn(f64) -> f64| 1.0 - f(1.0 - t);
    let entree_sortie = |f: &dyn Fn(f64) -> f64| if t < 0.5 { f(2.0 * t) / 2.0 } else { 1.0 - f(2.0 - 2.0 * t) / 2.0 };
    let puissance = |p: i32| move |x: f64| x.powi(p);
    let sinus = |x: f64| 1.0 - (x * PI / 2.0).cos();
    let expo = |x: f64| if x == 0.0 { 0.0 } else { 2f64.powf(10.0 * x - 10.0) };
    let circ = |x: f64| 1.0 - (1.0 - x * x).max(0.0).sqrt();
    let retour = |x: f64| 2.70158 * x * x * x - 1.70158 * x * x;
    let elastique = |x: f64| {
        if x == 0.0 || x == 1.0 { x } else { -(2f64.powf(10.0 * x - 10.0)) * ((x * 10.0 - 10.75) * (2.0 * PI / 3.0)).sin() }
    };
    let rebond_entree = |x: f64| 1.0 - rebond(1.0 - x);
    let nom = super::couleur::normaliser_nom(nom);
    let (genre, forme) = match nom.split_once('_') {
        Some(("entree" | "sortie", _)) if nom.starts_with("entree_sortie_") => ("entree_sortie", &nom["entree_sortie_".len()..]),
        Some((g @ ("entree" | "sortie"), f)) => (g, f),
        _ if nom == "lineaire" => return Some(t),
        _ => ("entree_sortie", nom.as_str()),
    };
    let f: Box<dyn Fn(f64) -> f64> = match forme {
        "quad" | "quadratique" => Box::new(puissance(2)),
        "cubique" | "cubic" => Box::new(puissance(3)),
        "quart" | "quartique" => Box::new(puissance(4)),
        "quint" | "quintique" => Box::new(puissance(5)),
        "sinus" | "sin" => Box::new(sinus),
        "expo" | "exponentielle" => Box::new(expo),
        "circ" | "circulaire" => Box::new(circ),
        "retour" | "back" => Box::new(retour),
        "elastique" | "elastic" => Box::new(elastique),
        "rebond" | "bounce" => Box::new(rebond_entree),
        _ => return None,
    };
    Some(match genre {
        "entree" => entree(&*f),
        "sortie" => sortie(&*f),
        _ => entree_sortie(&*f),
    })
}

// ─── Bruit de Perlin (« improved noise », Ken Perlin 2002) ────────────────

thread_local! {
    static PERMUTATION: RefCell<[u8; 512]> = RefCell::new(permutation(0));
}

fn permutation(graine: u64) -> [u8; 512] {
    let mut p: Vec<u8> = (0..=255).collect();
    let mut etat = graine ^ 0x9E37_79B9_7F4A_7C15;
    for i in (1..256).rev() {
        // xorshift64*
        etat ^= etat >> 12;
        etat ^= etat << 25;
        etat ^= etat >> 27;
        let j = (etat.wrapping_mul(0x2545_F491_4F6C_DD1D) % (i as u64 + 1)) as usize;
        p.swap(i, j);
    }
    let mut res = [0u8; 512];
    for i in 0..512 {
        res[i] = p[i & 255];
    }
    res
}

/// Bruit de Perlin 3D, dans [-1, 1] environ ; vaut 0 aux points entiers.
pub fn bruit(x: f64, y: f64, z: f64) -> f64 {
    fn fondu(t: f64) -> f64 {
        t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
    }
    fn lerp(t: f64, a: f64, b: f64) -> f64 {
        a + t * (b - a)
    }
    fn grad(h: u8, x: f64, y: f64, z: f64) -> f64 {
        let h = h & 15;
        let u = if h < 8 { x } else { y };
        let v = if h < 4 { y } else if h == 12 || h == 14 { x } else { z };
        (if h & 1 == 0 { u } else { -u }) + (if h & 2 == 0 { v } else { -v })
    }
    PERMUTATION.with(|p| {
        let p = p.borrow();
        let (xi, yi, zi) = ((x.floor() as i64 & 255) as usize, (y.floor() as i64 & 255) as usize, (z.floor() as i64 & 255) as usize);
        let (x, y, z) = (x - x.floor(), y - y.floor(), z - z.floor());
        let (u, v, w) = (fondu(x), fondu(y), fondu(z));
        let a = p[xi] as usize + yi;
        let (aa, ab) = (p[a] as usize + zi, p[a + 1] as usize + zi);
        let b = p[xi + 1] as usize + yi;
        let (ba, bb) = (p[b] as usize + zi, p[b + 1] as usize + zi);
        lerp(w,
            lerp(v, lerp(u, grad(p[aa], x, y, z), grad(p[ba], x - 1.0, y, z)),
                    lerp(u, grad(p[ab], x, y - 1.0, z), grad(p[bb], x - 1.0, y - 1.0, z))),
            lerp(v, lerp(u, grad(p[aa + 1], x, y, z - 1.0), grad(p[ba + 1], x - 1.0, y, z - 1.0)),
                    lerp(u, grad(p[ab + 1], x, y - 1.0, z - 1.0), grad(p[bb + 1], x - 1.0, y - 1.0, z - 1.0))))
    })
}

/// Somme d'octaves de bruit (relief, nuages…), normalisée dans [-1, 1].
pub fn bruit_fractal(x: f64, y: f64, z: f64, octaves: u32, persistance: f64) -> f64 {
    let (mut total, mut amplitude, mut frequence, mut max) = (0.0, 1.0, 1.0, 0.0);
    for _ in 0..octaves.clamp(1, 16) {
        total += bruit(x * frequence, y * frequence, z * frequence) * amplitude;
        max += amplitude;
        amplitude *= persistance;
        frequence *= 2.0;
    }
    total / max
}

// ─── Fonctions du script ─────────────────────────────────────────────────

fn vecteur(v: &Value, fonction: &str, line: usize) -> FariResult<Vec<f64>> {
    match v {
        Value::List(l) => l.0.lock().unwrap().iter().map(|x| x.to_number()
            .ok_or_else(|| FariError::at(format!("{fonction} : vecteur de nombres attendu."), line))).collect(),
        Value::Dict(_) | Value::Instance(_) => {
            let x = champ_nombre(v, &["x"]);
            let y = champ_nombre(v, &["y"]);
            let z = champ_nombre(v, &["z"]);
            match (x, y, z) {
                (Some(x), Some(y), Some(z)) => Ok(vec![x, y, z]),
                (Some(x), Some(y), None) => Ok(vec![x, y]),
                _ => Err(FariError::at(format!("{fonction} : vecteur [x, y] attendu."), line)),
            }
        }
        _ => Err(FariError::at(format!("{fonction} : vecteur [x, y] attendu, reçu {}.", v.type_name()), line)),
    }
}

/// Efface les résidus de la trigonométrie (cos 90° ≈ 6e-17 → 0).
fn net(x: f64) -> f64 {
    if x.abs() < 1e-12 { 0.0 } else { x }
}

fn vers_liste(v: &[f64]) -> Value {
    // « + 0.0 » change -0.0 en 0.0 (affiché « -0.0 » sinon).
    liste(v.iter().map(|x| Value::Float(*x + 0.0)).collect())
}

fn vec2(v: &[f64], fonction: &str, line: usize) -> FariResult<(f64, f64)> {
    match v {
        [x, y] => Ok((*x, *y)),
        _ => Err(FariError::at(format!("{fonction} : vecteur à deux dimensions [x, y] attendu."), line)),
    }
}

fn longueur(v: &[f64]) -> f64 {
    v.iter().map(|x| x * x).sum::<f64>().sqrt()
}

fn meme_dimension(a: &[f64], b: &[f64], fonction: &str, line: usize) -> FariResult<()> {
    if a.len() != b.len() {
        return Err(FariError::at(format!("{fonction} : vecteurs de dimensions différentes ({} et {}).", a.len(), b.len()), line));
    }
    Ok(())
}

fn forme_arg(args: &[Value], i: usize, fonction: &str, line: usize) -> FariResult<Forme> {
    let v = args.get(i).ok_or_else(|| FariError::at(format!("{fonction} : forme n°{} manquante.", i + 1), line))?;
    forme(v, fonction, line)
}

fn point_arg(args: &[Value], i: usize, fonction: &str, line: usize) -> FariResult<(Pos2, usize)> {
    // Un point s'écrit (x, y) ou [x, y] : renvoie aussi le nombre d'arguments lus.
    match args.get(i) {
        Some(Value::List(_)) | Some(Value::Dict(_)) | Some(Value::Instance(_)) => Ok((pt(&args[i], fonction, line)?, 1)),
        _ => Ok((Pos2::new(nombre(args, i, fonction, line)? as f32, nombre(args, i + 1, fonction, line)? as f32), 2)),
    }
}

pub fn appeler(nom: &str, args: &[Value], line: usize) -> FariResult<Value> {
    let n = |i: usize| nombre(args, i, nom, line);
    let v = |i: usize| -> FariResult<Vec<f64>> {
        vecteur(args.get(i).ok_or_else(|| FariError::at(format!("{nom} : vecteur n°{} manquant.", i + 1), line))?, nom, line)
    };
    let ok_f = |x: f64| Ok(Value::Float(x));
    match nom {
        "distance" => {
            let (a, k) = point_arg(args, 0, nom, line)?;
            let (b, _) = point_arg(args, k, nom, line)?;
            ok_f((a - b).length() as f64)
        }
        "angle_vers" => {
            let (a, k) = point_arg(args, 0, nom, line)?;
            let (b, _) = point_arg(args, k, nom, line)?;
            ok_f(((b.y - a.y) as f64).atan2((b.x - a.x) as f64).to_degrees())
        }
        "interpoler" => {
            let t = n(2)?;
            match (&args[0], &args[1]) {
                (Value::List(_), Value::List(_)) => {
                    let (a, b) = (v(0)?, v(1)?);
                    meme_dimension(&a, &b, nom, line)?;
                    Ok(vers_liste(&a.iter().zip(&b).map(|(x, y)| x + (y - x) * t).collect::<Vec<_>>()))
                }
                _ => {
                    let (a, b) = (n(0)?, n(1)?);
                    ok_f(a + (b - a) * t)
                }
            }
        }
        "approcher" => {
            let (val, cible, pas) = (n(0)?, n(1)?, n(2)?.abs());
            ok_f(if (cible - val).abs() <= pas { cible } else { val + pas * (cible - val).signum() })
        }
        "enrouler" => {
            let (val, mn, mx) = (n(0)?, n(1)?, n(2)?);
            if mx <= mn {
                return Err(FariError::at("enrouler(valeur, min, max) : max doit dépasser min.", line));
            }
            ok_f(mn + (val - mn).rem_euclid(mx - mn))
        }
        "radians" => ok_f(n(0)?.to_radians()),
        "degres" => ok_f(n(0)?.to_degrees()),

        "vec_ajouter" | "vec_soustraire" => {
            let (a, b) = (v(0)?, v(1)?);
            meme_dimension(&a, &b, nom, line)?;
            let signe = if nom == "vec_ajouter" { 1.0 } else { -1.0 };
            Ok(vers_liste(&a.iter().zip(&b).map(|(x, y)| x + signe * y).collect::<Vec<_>>()))
        }
        "vec_multiplier" => {
            let (a, k) = (v(0)?, n(1)?);
            Ok(vers_liste(&a.iter().map(|x| x * k).collect::<Vec<_>>()))
        }
        "vec_diviser" => {
            let (a, k) = (v(0)?, n(1)?);
            if k == 0.0 {
                return Err(FariError::at("vec_diviser : division par zéro.", line));
            }
            Ok(vers_liste(&a.iter().map(|x| x / k).collect::<Vec<_>>()))
        }
        "vec_longueur" => ok_f(longueur(&v(0)?)),
        "vec_normaliser" => {
            let a = v(0)?;
            let l = longueur(&a);
            Ok(vers_liste(&a.iter().map(|x| if l > 0.0 { x / l } else { 0.0 }).collect::<Vec<_>>()))
        }
        "vec_distance" => {
            let (a, b) = (v(0)?, v(1)?);
            meme_dimension(&a, &b, nom, line)?;
            ok_f(longueur(&a.iter().zip(&b).map(|(x, y)| x - y).collect::<Vec<_>>()))
        }
        "vec_scalaire" => {
            let (a, b) = (v(0)?, v(1)?);
            meme_dimension(&a, &b, nom, line)?;
            ok_f(a.iter().zip(&b).map(|(x, y)| x * y).sum())
        }
        "vec_vectoriel" => {
            let (a, b) = (v(0)?, v(1)?);
            meme_dimension(&a, &b, nom, line)?;
            match (a.as_slice(), b.as_slice()) {
                ([ax, ay], [bx, by]) => ok_f(ax * by - ay * bx),
                ([ax, ay, az], [bx, by, bz]) => Ok(vers_liste(&[ay * bz - az * by, az * bx - ax * bz, ax * by - ay * bx])),
                _ => Err(FariError::at("vec_vectoriel : vecteurs à 2 ou 3 dimensions attendus.", line)),
            }
        }
        "vec_angle" => {
            let (x, y) = vec2(&v(0)?, nom, line)?;
            ok_f(y.atan2(x).to_degrees())
        }
        "vec_depuis_angle" => {
            let (angle, l) = (n(0)?.to_radians(), super::nombre_ou(args, 1, 1.0));
            Ok(vers_liste(&[net(angle.cos() * l), net(angle.sin() * l)]))
        }
        "vec_tourner" => {
            let (x, y) = vec2(&v(0)?, nom, line)?;
            let (s, c) = n(1)?.to_radians().sin_cos();
            Ok(vers_liste(&[net(x * c - y * s), net(x * s + y * c)]))
        }
        "vec_interpoler" => {
            let (a, b, t) = (v(0)?, v(1)?, n(2)?);
            meme_dimension(&a, &b, nom, line)?;
            Ok(vers_liste(&a.iter().zip(&b).map(|(x, y)| x + (y - x) * t).collect::<Vec<_>>()))
        }
        "vec_limiter" => {
            let (a, max) = (v(0)?, n(1)?);
            let l = longueur(&a);
            let k = if l > max && l > 0.0 { max / l } else { 1.0 };
            Ok(vers_liste(&a.iter().map(|x| x * k).collect::<Vec<_>>()))
        }
        "vec_reflechir" => {
            let (a, normale) = (v(0)?, v(1)?);
            meme_dimension(&a, &normale, nom, line)?;
            let ln = longueur(&normale);
            if ln == 0.0 {
                return Err(FariError::at("vec_reflechir : normale nulle.", line));
            }
            let nn: Vec<f64> = normale.iter().map(|x| x / ln).collect();
            let d: f64 = a.iter().zip(&nn).map(|(x, y)| x * y).sum();
            Ok(vers_liste(&a.iter().zip(&nn).map(|(x, y)| x - 2.0 * d * y).collect::<Vec<_>>()))
        }
        "vec_perpendiculaire" => {
            let (x, y) = vec2(&v(0)?, nom, line)?;
            Ok(vers_liste(&[-y, x]))
        }

        "collision" => Ok(Value::Bool(se_touchent(&forme_arg(args, 0, nom, line)?, &forme_arg(args, 1, nom, line)?))),
        "collision_rects" | "collision_cercles" | "collision_cercle_rect" | "collision_polygones" => {
            let (a, b) = (forme_arg(args, 0, nom, line)?, forme_arg(args, 1, nom, line)?);
            let attendu = matches!(
                (nom, &a, &b),
                ("collision_rects", Forme::Rect(_), Forme::Rect(_))
                    | ("collision_cercles", Forme::Cercle(..), Forme::Cercle(..))
                    | ("collision_cercle_rect", Forme::Cercle(..), Forme::Rect(_))
                    | ("collision_polygones", _, _)
            );
            if !attendu {
                return Err(FariError::at(format!("{nom} : formes inattendues (utilisez collision(a, b) pour des formes quelconques)."), line));
            }
            let (a, b) = match (a, b) {
                (Forme::Rect(r), x) if nom == "collision_polygones" => (Forme::Poly(coins(&r)), x),
                (x, Forme::Rect(r)) if nom == "collision_polygones" => (x, Forme::Poly(coins(&r))),
                (x, y) => (x, y),
            };
            Ok(Value::Bool(se_touchent(&a, &b)))
        }
        "point_dans" | "point_dans_rect" | "point_dans_cercle" | "point_dans_polygone" => {
            let (p, k) = point_arg(args, 0, nom, line)?;
            let f = forme_arg(args, k, nom, line)?;
            let dedans = match (&f, nom) {
                (Forme::Rect(r), "point_dans" | "point_dans_rect") => p.x >= r.min.x && p.x < r.max.x && p.y >= r.min.y && p.y < r.max.y,
                (Forme::Cercle(c, r), "point_dans" | "point_dans_cercle") => (p - *c).length_sq() <= r * r,
                (Forme::Poly(poly), "point_dans" | "point_dans_polygone") => point_dans_polygone(p, poly),
                _ => return Err(FariError::at(format!("{nom} : forme inattendue (utilisez point_dans pour une forme quelconque)."), line)),
            };
            Ok(Value::Bool(dedans))
        }
        "segments_croisement" => {
            let (a1, k1) = point_arg(args, 0, nom, line)?;
            let (a2, k2) = point_arg(args, k1, nom, line)?;
            let (b1, k3) = point_arg(args, k1 + k2, nom, line)?;
            let (b2, _) = point_arg(args, k1 + k2 + k3, nom, line)?;
            Ok(croisement(a1, a2, b1, b2).map(|p| liste(vec![Value::Float(p.x as f64), Value::Float(p.y as f64)])).unwrap_or(Value::Null))
        }
        "separation" => Ok(separation(&forme_arg(args, 0, nom, line)?, &forme_arg(args, 1, nom, line)?)
            .map(|d| liste(vec![Value::Float(d.x as f64), Value::Float(d.y as f64)]))
            .unwrap_or(Value::Null)),
        "rayon_lancer" => {
            let (o, k) = point_arg(args, 0, nom, line)?;
            let (d, k2) = point_arg(args, k, nom, line)?;
            let f = forme_arg(args, k + k2, nom, line)?;
            Ok(rayon(o, d.to_vec2(), &f).map(|t| Value::Float(t as f64)).unwrap_or(Value::Null))
        }
        "adoucir" => {
            let courbe = match args.first() {
                Some(Value::Str(s)) => s.clone(),
                _ => return Err(FariError::at("adoucir(nom, t) : nom de courbe attendu (\"entree_quad\", \"sortie_rebond\"…).", line)),
            };
            adoucir(&courbe, n(1)?).map(Value::Float).ok_or_else(|| FariError::at(format!(
                "adoucir : courbe « {courbe} » inconnue — lineaire, ou [entree_|sortie_|entree_sortie_] + quad, cubique, quart, quint, sinus, expo, circ, retour, elastique, rebond."), line))
        }
        "bruit" => ok_f(bruit(n(0)?, nombre_ou(args, 1, 0.0), nombre_ou(args, 2, 0.0))),
        "bruit_fractal" => ok_f(bruit_fractal(n(0)?, nombre_ou(args, 1, 0.0), nombre_ou(args, 2, 0.0),
            nombre_ou(args, 3, 4.0).max(1.0) as u32, nombre_ou(args, 4, 0.5))),
        "bruit_graine" => {
            let g = n(0)? as i64 as u64;
            PERMUTATION.with(|p| *p.borrow_mut() = permutation(g));
            Ok(Value::Null)
        }
        _ => Err(FariError::at(format!("Fonction '{nom}' inconnue."), line)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(x: f32, y: f32, l: f32, h: f32) -> Forme {
        Forme::Rect(Rect::from_min_size(Pos2::new(x, y), Vec2::new(l, h)))
    }

    #[test]
    fn collisions_de_base() {
        assert!(se_touchent(&r(0.0, 0.0, 10.0, 10.0), &r(5.0, 5.0, 10.0, 10.0)));
        assert!(!se_touchent(&r(0.0, 0.0, 10.0, 10.0), &r(10.0, 0.0, 10.0, 10.0)), "bord contre bord");
        assert!(se_touchent(&Forme::Cercle(Pos2::new(0.0, 0.0), 5.0), &Forme::Cercle(Pos2::new(8.0, 0.0), 4.0)));
        assert!(!se_touchent(&Forme::Cercle(Pos2::new(0.0, 0.0), 5.0), &Forme::Cercle(Pos2::new(10.0, 0.0), 4.0)));
        assert!(se_touchent(&Forme::Cercle(Pos2::new(12.0, 5.0), 3.0), &r(0.0, 0.0, 10.0, 10.0)));
        assert!(!se_touchent(&Forme::Cercle(Pos2::new(14.0, 14.0), 3.0), &r(0.0, 0.0, 10.0, 10.0)));
        let tri = Forme::Poly(vec![Pos2::new(0.0, 0.0), Pos2::new(10.0, 0.0), Pos2::new(0.0, 10.0)]);
        assert!(se_touchent(&tri, &r(1.0, 1.0, 2.0, 2.0)));
        assert!(!se_touchent(&tri, &r(8.0, 8.0, 2.0, 2.0)));
        // L'hypoténuse x + y = 10 est à √2 ≈ 1,41 du point (6, 6).
        assert!(se_touchent(&tri, &Forme::Cercle(Pos2::new(6.0, 6.0), 1.5)));
        assert!(!se_touchent(&tri, &Forme::Cercle(Pos2::new(6.0, 6.0), 1.3)));
    }

    #[test]
    fn separations() {
        let d = separation(&r(0.0, 0.0, 10.0, 10.0), &r(8.0, 0.0, 10.0, 10.0)).unwrap();
        assert_eq!(d, Vec2::new(-2.0, 0.0));
        let d = separation(&Forme::Cercle(Pos2::new(0.0, 0.0), 5.0), &Forme::Cercle(Pos2::new(8.0, 0.0), 5.0)).unwrap();
        assert!((d - Vec2::new(-2.0, 0.0)).length() < 1e-4);
        let d = separation(&Forme::Cercle(Pos2::new(5.0, 12.0), 3.0), &r(0.0, 0.0, 10.0, 10.0)).unwrap();
        assert!((d - Vec2::new(0.0, 1.0)).length() < 1e-4);
        assert!(separation(&r(0.0, 0.0, 1.0, 1.0), &r(5.0, 5.0, 1.0, 1.0)).is_none());
        let a = coins(&Rect::from_min_size(Pos2::ZERO, Vec2::splat(10.0)));
        let b = coins(&Rect::from_min_size(Pos2::new(9.0, 2.0), Vec2::splat(10.0)));
        let d = separation_sat(&a, &b).unwrap();
        assert!((d - Vec2::new(-1.0, 0.0)).length() < 1e-4, "{d:?}");
    }

    #[test]
    fn rayons_et_segments() {
        assert_eq!(rayon(Pos2::new(0.0, 5.0), Vec2::new(1.0, 0.0), &r(10.0, 0.0, 5.0, 10.0)), Some(10.0));
        assert_eq!(rayon(Pos2::new(0.0, 50.0), Vec2::new(1.0, 0.0), &r(10.0, 0.0, 5.0, 10.0)), None);
        let t = rayon(Pos2::new(0.0, 0.0), Vec2::new(1.0, 0.0), &Forme::Cercle(Pos2::new(10.0, 0.0), 2.0)).unwrap();
        assert!((t - 8.0).abs() < 1e-4);
        let p = croisement(Pos2::new(0.0, 0.0), Pos2::new(10.0, 10.0), Pos2::new(0.0, 10.0), Pos2::new(10.0, 0.0)).unwrap();
        assert!((p - Pos2::new(5.0, 5.0)).length() < 1e-4);
        assert!(croisement(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0), Pos2::new(5.0, 0.0), Pos2::new(6.0, 0.0)).is_none());
    }

    #[test]
    fn triangulation_concave() {
        // Forme en L : 6 sommets → 4 triangles, aire conservée.
        let l = vec![Pos2::new(0.0, 0.0), Pos2::new(20.0, 0.0), Pos2::new(20.0, 10.0), Pos2::new(10.0, 10.0), Pos2::new(10.0, 20.0), Pos2::new(0.0, 20.0)];
        assert!(!convexe(&l));
        let idx = trianguler(&l);
        assert_eq!(idx.len(), 12);
        let aire: f32 = idx.chunks(3).map(|t| aire_signee(&[l[t[0] as usize], l[t[1] as usize], l[t[2] as usize]]).abs()).sum();
        assert!((aire - 300.0).abs() < 1e-3, "{aire}");
        assert!(convexe(&coins(&Rect::from_min_size(Pos2::ZERO, Vec2::splat(3.0)))));
    }

    #[test]
    fn adoucissements() {
        for nom in ["lineaire", "entree_quad", "sortie_cubique", "entree_sortie_sinus", "sortie_rebond", "elastique", "entree_retour", "expo", "circ", "quint"] {
            let a = adoucir(nom, 0.0).unwrap();
            let b = adoucir(nom, 1.0).unwrap();
            assert!(a.abs() < 1e-6 && (b - 1.0).abs() < 1e-6, "{nom} : {a} {b}");
        }
        assert!((adoucir("entree_quad", 0.5).unwrap() - 0.25).abs() < 1e-9);
        assert!((adoucir("sortie_quad", 0.5).unwrap() - 0.75).abs() < 1e-9);
        assert!(adoucir("plop", 0.5).is_none());
    }

    #[test]
    fn bruit_perlin() {
        assert_eq!(bruit(1.0, 2.0, 3.0), 0.0);
        let v = bruit(1.3, 2.7, 0.5);
        assert!(v.abs() <= 1.0 && v != 0.0);
        assert_eq!(v, bruit(1.3, 2.7, 0.5), "déterministe");
        // Continu : deux points proches donnent des valeurs proches.
        assert!((bruit(4.2, 1.1, 0.0) - bruit(4.2001, 1.1, 0.0)).abs() < 0.01);
        let f = bruit_fractal(0.37, 0.81, 0.0, 5, 0.5);
        assert!(f.abs() <= 1.0);
    }
}
