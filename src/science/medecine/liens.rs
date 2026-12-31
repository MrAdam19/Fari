//! Lien entre deux séries (Pearson, Spearman, Kendall) et taille d'un effet.
//! Nombres purs : les données sont vérifiées dans `comparer.rs`.

use super::mesures::rangs;
use super::multiples::student_bilateral;
use crate::maths::fonctions::{erfc, lgamma};
use crate::maths::proba;
use crate::science::donnees::signal::{ecart_type, moyenne};

// ─── Corrélations ────────────────────────────────────────────────────────

/// Paires au plus pour la loi exacte de Spearman, et de Kendall.
pub const EXACT_SPEARMAN: usize = 10;
pub const EXACT_KENDALL: usize = 50;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Loi {
    Exacte,
    Student,
    Normale,
}

#[derive(Debug, PartialEq)]
pub struct Lien {
    pub r: f64,
    pub p: f64,
    pub loi: Loi,
    /// Erreur-type d'atanh(r) ; absente avec trop peu de paires.
    erreur: Option<f64>,
}

impl Lien {
    /// Intervalle de Fisher : symétrique pour atanh(r).
    pub fn intervalle(&self, niveau: f64) -> Option<(f64, f64)> {
        let marge = self.erreur.filter(|_| self.r.abs() < 1.0)? * -proba::normale_quantile_std((1.0 - niveau) / 2.0);
        let z = self.r.atanh();
        Some(((z - marge).tanh(), (z + marge).tanh()))
    }
}

/// Corrélation de deux séries, sans p ; `None` si l'une ne varie pas.
fn coefficient(x: &[f64], y: &[f64]) -> Option<f64> {
    let ecarts = |v: &[f64]| {
        let m = moyenne(v);
        let bruit = 1e-14 * v.iter().fold(0.0_f64, |a, x| a.max(x.abs()));
        v.iter().map(|x| if (x - m).abs() <= bruit { 0.0 } else { x - m }).collect::<Vec<f64>>()
    };
    let (dx, dy) = (ecarts(x), ecarts(y));
    let norme = |d: &[f64]| d.iter().map(|x| x * x).sum::<f64>().sqrt();
    let (nx, ny) = (norme(&dx), norme(&dy));
    if nx == 0.0 || ny == 0.0 {
        return None;
    }
    let r = dx.iter().zip(&dy).map(|(a, b)| a / nx * (b / ny)).sum::<f64>();
    // Des points alignés donnent 0.9999999999999998.
    Some(if 1.0 - r.abs() < 1e-14 { r.signum() } else { r })
}

/// p de Student pour une corrélation, à n − 2 degrés de liberté.
fn p_student(r: f64, n: f64) -> f64 {
    let reste = (1.0 - r) * (1.0 + r);
    if reste <= 0.0 { 0.0 } else { student_bilateral(r * ((n - 2.0) / reste).sqrt(), n - 2.0) }
}

pub fn pearson(x: &[f64], y: &[f64]) -> Option<Lien> {
    let (r, n) = (coefficient(x, y)?, x.len() as f64);
    Some(Lien { r, p: p_student(r, n), loi: Loi::Student, erreur: (n > 3.0).then(|| (n - 3.0).sqrt().recip()) })
}

/// Corrélation des rangs ; erreur-type de Bonett et Wright (2000).
pub fn spearman(x: &[f64], y: &[f64]) -> Option<Lien> {
    let (rx, ry, n) = (rangs(x), rangs(y), x.len() as f64);
    let r = coefficient(&rx, &ry)?;
    let exacte = x.len() <= EXACT_SPEARMAN;
    let p = if exacte { permutations(&rx, &ry) } else { p_student(r, n) };
    Some(Lien { r, p, loi: if exacte { Loi::Exacte } else { Loi::Student }, erreur: (n > 3.0).then(|| ((1.0 + r * r / 2.0) / (n - 3.0)).sqrt()) })
}

/// Deux fois la plus petite des deux queues, au plus 1.
fn bilaterale(nombres: &[f64], observe: usize) -> f64 {
    let total: f64 = nombres.iter().sum();
    let queue = nombres[..=observe].iter().sum::<f64>().min(nombres[observe..].iter().sum());
    (2.0 * queue / total).min(1.0)
}

/// Valeur p exacte : la somme des produits des rangs, tous les ordres du
/// second étant équiprobables (ex æquo compris). Pour chaque ensemble de
/// rangs déjà placés, combien d'ordres donnent chaque somme.
fn permutations(rx: &[f64], ry: &[f64]) -> f64 {
    let double = |v: &[f64]| v.iter().map(|r| (2.0 * r).round() as usize).collect::<Vec<_>>();
    let (a, b) = (double(rx), double(ry));
    let observe: usize = a.iter().zip(&b).map(|(x, y)| x * y).sum();
    let max: usize = a.iter().map(|x| x * x).sum::<usize>().max(b.iter().map(|y| y * y).sum());
    let n = a.len();
    let mut ordres: Vec<Vec<f64>> = vec![Vec::new(); 1 << n];
    ordres[0] = vec![0.0; max + 1];
    ordres[0][0] = 1.0;
    for places in 1..1_usize << n {
        let x = a[places.count_ones() as usize - 1];
        let mut ici = vec![0.0; max + 1];
        for j in (0..n).filter(|j| places >> j & 1 == 1) {
            let produit = x * b[j];
            for (vers, de) in ici[produit.min(max)..].iter_mut().zip(&ordres[places & !(1 << j)]) {
                *vers += de;
            }
        }
        ordres[places] = ici;
    }
    bilaterale(&ordres[(1 << n) - 1], observe)
}

/// Combien de paires d'ex æquo, et les deux autres sommes de la variance de
/// Kendall : Σt(t − 1)/2, Σt(t − 1)(t − 2), Σt(t − 1)(2t + 5).
fn ex_aequo<T: PartialEq>(tries: &[T]) -> [f64; 3] {
    tries.chunk_by(|a, b| a == b).map(|g| g.len() as f64).fold([0.0; 3], |[a, b, c], t| [a + t * (t - 1.0) / 2.0, b + t * (t - 1.0) * (t - 2.0), c + t * (t - 1.0) * (2.0 * t + 5.0)])
}

/// Trie `v` et compte les échanges de voisins qu'il a fallu (tri fusion).
fn echanges(v: &mut [f64]) -> f64 {
    if v.len() < 2 {
        return 0.0;
    }
    let milieu = v.len() / 2;
    let mut nombre = echanges(&mut v[..milieu]) + echanges(&mut v[milieu..]);
    let (gauche, droite) = (v[..milieu].to_vec(), v[milieu..].to_vec());
    let (mut i, mut j) = (0, 0);
    for place in v.iter_mut() {
        if j == droite.len() || (i < gauche.len() && gauche[i] <= droite[j]) {
            *place = gauche[i];
            i += 1;
        } else {
            *place = droite[j];
            j += 1;
            nombre += (gauche.len() - i) as f64;
        }
    }
    nombre
}

/// Tau-b de Kendall (1938). Loi exacte sans ex æquo jusqu'à `EXACT_KENDALL`
/// paires, loi normale sinon ; erreur-type de Fieller, Hartley et Pearson
/// (1957).
pub fn kendall(x: &[f64], y: &[f64]) -> Option<Lien> {
    let n = x.len() as f64;
    let mut points: Vec<(f64, f64)> = x.iter().copied().zip(y.iter().copied()).collect();
    points.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let [tx, x0, x1] = ex_aequo(&points.iter().map(|p| p.0).collect::<Vec<_>>());
    let [communs, ..] = ex_aequo(&points);
    let mut ordonnees: Vec<f64> = points.iter().map(|p| p.1).collect();
    let inversions = echanges(&mut ordonnees);
    let [ty, y0, y1] = ex_aequo(&ordonnees);
    let total = n * (n - 1.0) / 2.0;
    if tx == total || ty == total {
        return None;
    }
    // Paires dans le même ordre, moins paires dans l'ordre inverse.
    let s = total - tx - ty + communs - 2.0 * inversions;
    let r = s / ((total - tx) * (total - ty)).sqrt();
    let exacte = tx == 0.0 && ty == 0.0 && x.len() <= EXACT_KENDALL;
    let p = if exacte {
        // Ordres de n objets selon leur nombre d'inversions.
        let mut ordres = vec![1.0];
        for k in 2..=x.len() {
            let mut suite = vec![0.0; ordres.len() + k - 1];
            for (i, v) in ordres.iter().enumerate() {
                for vers in &mut suite[i..i + k] {
                    *vers += v;
                }
            }
            let somme: f64 = suite.iter().sum();
            ordres = suite.into_iter().map(|v| v / somme).collect();
        }
        bilaterale(&ordres, inversions as usize)
    } else {
        let m = n * (n - 1.0);
        let variance = (m * (2.0 * n + 5.0) - x1 - y1) / 18.0 + 2.0 * tx * ty / m + x0 * y0 / (9.0 * m * (n - 2.0));
        erfc(s.abs() / (2.0 * variance).sqrt())
    };
    let r = if 1.0 - r.abs() < 1e-14 { r.signum() } else { r };
    Some(Lien { r, p, loi: if exacte { Loi::Exacte } else { Loi::Normale }, erreur: (n > 4.0).then(|| (0.437 / (n - 4.0)).sqrt()) })
}

// ─── Taille d'un effet ───────────────────────────────────────────────────

/// Différence divisée par un écart type (d), avec son intervalle, et la
/// correction des petits échantillons (g).
#[derive(Debug, PartialEq)]
pub struct Effet {
    pub d: f64,
    pub intervalle: (f64, f64),
    /// g = correction × d (Hedges, 1981).
    pub correction: f64,
}

/// Γ(ν/2) / (√(ν/2)·Γ((ν − 1)/2)). ν = 1 : la correction n'existe pas (0).
fn correction_hedges(ddl: f64) -> f64 {
    if ddl <= 1.0 { 0.0 } else if ddl > 1e5 { 1.0 - 3.0 / (4.0 * ddl - 1.0) } else { (lgamma(ddl / 2.0) - lgamma((ddl - 1.0) / 2.0)).exp() / (ddl / 2.0).sqrt() }
}

/// Intervalle : les décentrages pour lesquels t serait juste au bord
/// (Steiger, 2004), divisés par l'échelle t/d.
fn effet(d: f64, echelle: f64, ddl: f64, niveau: f64) -> Effet {
    let t = d * echelle;
    let queue = (1.0 - niveau) / 2.0;
    let bord = |p: f64| proba::quantile_numerique(&|delta| proba::student_decentre_survie(t, ddl, delta), p, t.min(0.0) - 2.0, t.max(0.0) + 2.0) / echelle;
    Effet { d, intervalle: (bord(queue), bord(1.0 - queue)), correction: correction_hedges(ddl) }
}

/// Deux groupes indépendants, écart type commun. `None` sans dispersion.
pub fn effet_groupes(a: &[f64], b: &[f64], bruit: f64, niveau: f64) -> Option<Effet> {
    let (n1, n2) = (a.len() as f64, b.len() as f64);
    let ddl = n1 + n2 - 2.0;
    let carres = |v: &[f64]| { let m = moyenne(v); v.iter().map(|x| (x - m).powi(2)).sum::<f64>() };
    let s = ((carres(a) + carres(b)) / ddl).sqrt();
    (ddl > 0.0 && s > bruit).then(|| effet((moyenne(a) - moyenne(b)) / s, (n1 * n2 / (n1 + n2)).sqrt(), ddl, niveau))
}

/// Mesures appariées : différences divisées par leur écart type.
pub fn effet_differences(d: &[f64], bruit: f64, niveau: f64) -> Option<Effet> {
    let n = d.len() as f64;
    let s = if d.len() > 1 { ecart_type(d) } else { 0.0 };
    (s > bruit).then(|| effet(moyenne(d) / s, n.sqrt(), n - 1.0, niveau))
}
