//! Comparaisons multiples : valeurs p corrigées, plage studentisée, groupes
//! comparés deux à deux. Nombres purs : les données sont vérifiées dans
//! `comparer.rs`.

use super::comparaisons::Anova;
use super::mesures::rangs;
use crate::maths::analyse;
use crate::maths::fonctions::erfc;
use crate::maths::proba;
use crate::science::donnees::signal;

// ─── Correction de valeurs p ─────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Correction {
    /// Risque d'au moins un faux positif (Holm, 1979 ; Bonferroni ;
    /// Hochberg, 1988).
    Holm,
    Bonferroni,
    Hochberg,
    /// Part de faux positifs parmi les positifs (Benjamini et Hochberg,
    /// 1995 ; Benjamini et Yekutieli, 2001).
    BenjaminiHochberg,
    BenjaminiYekutieli,
}

/// Valeurs p corrigées, dans l'ordre donné (Wright, 1992 ; `p.adjust` de R).
pub fn corriger(p: &[f64], c: Correction) -> Vec<f64> {
    let n = p.len() as f64;
    let harmonique: f64 = (1..=p.len()).map(|i| 1.0 / i as f64).sum();
    let facteur = |i: usize| match c {
        Correction::Bonferroni => n,
        Correction::Holm | Correction::Hochberg => n - i as f64,
        Correction::BenjaminiHochberg => n / (i as f64 + 1.0),
        Correction::BenjaminiYekutieli => harmonique * n / (i as f64 + 1.0),
    };
    let mut ordre: Vec<usize> = (0..p.len()).collect();
    ordre.sort_by(|a, b| p[*a].total_cmp(&p[*b]));
    let mut corrigees = vec![0.0; p.len()];
    // Une valeur p plus grande ne peut pas devenir plus petite qu'une autre :
    // de la plus petite à la plus grande, ou l'inverse.
    if matches!(c, Correction::Holm | Correction::Bonferroni) {
        let mut avant = 0.0_f64;
        for (i, k) in ordre.iter().enumerate() {
            avant = avant.max(facteur(i) * p[*k]).min(1.0);
            corrigees[*k] = avant;
        }
    } else {
        let mut apres = 1.0_f64;
        for (i, k) in ordre.iter().enumerate().rev() {
            apres = apres.min(facteur(i) * p[*k]);
            corrigees[*k] = apres;
        }
    }
    corrigees
}

// ─── Plage studentisée ───────────────────────────────────────────────────

/// P(W > w), où W est l'écart entre le plus grand et le plus petit de `k`
/// nombres normaux : k ∫ φ(z) [Φ(z)ᵐ − (Φ(z) − Φ(z − w))ᵐ] dz, m = k − 1.
/// La différence de puissances est développée en une somme de termes
/// positifs : juste même quand la probabilité est minuscule.
fn plage_normale(w: f64, k: usize) -> f64 {
    const PAS: f64 = 0.25;
    // e^(−w²/4) est déjà nul pour un nombre flottant.
    if w > 80.0 {
        return 0.0;
    }
        let repartition = |x: f64| 0.5 * erfc(-x / std::f64::consts::SQRT_2);
    let fin = ((w / 2.0 + 9.0).max(9.0) + 9.0) / PAS;
    let mut somme = 0.0;
    for i in 0..=fin.ceil() as usize {
        let z = -9.0 + PAS * i as f64;
        let (a, b) = (repartition(z), repartition(z - w));
        let (mut puissances, mut c) = (0.0, 1.0);
        for _ in 1..k {
            puissances = puissances * a + c;
            c *= a - b;
        }
        somme += (-z * z / 2.0).exp() * b * puissances;
    }
    (k as f64 * somme * PAS / (2.0 * std::f64::consts::PI).sqrt()).min(1.0)
}

/// P(Q > q) pour la plage studentisée de `k` moyennes : W / S, où S² est un
/// khi-deux divisé par ses `ddl` degrés de liberté. Somme sur ln S par la
/// méthode des trapèzes, qui converge très vite sur ces fonctions.
pub fn plage_survie(q: f64, k: usize, ddl: f64) -> f64 {
    if q <= 0.0 {
        return 1.0;
    }
    // ln de la densité de u = ln S, nul en u = 0 ; négligeable (e⁻⁴⁰) à `a`
    // au-dessus du sommet et à a + a² au-dessous.
    let ln_densite = |u: f64| ddl * (u - (2.0 * u).exp_m1() / 2.0);
    let a = (40.0 / ddl).sqrt();
    let sommet = -0.5 * (q * q / (2.0 * ddl)).ln_1p();
    let (debut, fin) = (sommet - a - a * a, a);
    let n = ((fin - debut) / (0.2 / (2.0 * ddl).sqrt())).ceil();
    let (mut somme, mut total) = (0.0, 0.0);
    for i in 0..=n as usize {
        let u = debut + (fin - debut) * i as f64 / n;
        let poids = ln_densite(u).exp();
        total += poids;
        if poids > 0.0 {
            somme += poids * plage_normale(q * u.exp(), k);
        }
    }
    somme / total
}

/// Plage dépassée avec la probabilité `alpha`. Elle est entre celle de deux
/// moyennes et celle de Bonferroni.
pub fn plage_seuil(alpha: f64, k: usize, ddl: f64) -> f64 {
    let student = |queue: f64| std::f64::consts::SQRT_2 * signal::student_quantile(1.0 - queue, ddl);
    let bas = student(alpha / 2.0);
    if k == 2 {
        return bas;
    }
    let haut = student(alpha / (k * (k - 1)) as f64);
    analyse::brent(&|q| (plage_survie(q, k, ddl) / alpha).ln(), bas * (1.0 - 1e-9), haut * (1.0 + 1e-9), 1e-11, 60).unwrap_or(f64::NAN)
}

// ─── Deux à deux ─────────────────────────────────────────────────────────

#[derive(Debug, PartialEq)]
pub struct Paire {
    /// Rangs des deux groupes.
    pub groupes: (usize, usize),
    /// Moyenne (ou rang moyen) du premier moins celle du second.
    pub difference: f64,
    /// q (Tukey ; Games et Howell) ou z (Dunn), et ses degrés de liberté.
    pub statistique: f64,
    pub ddl: f64,
    pub p: f64,
    pub intervalle: (f64, f64),
}

/// Toutes les paires de groupes, dans l'ordre.
pub fn paires(k: usize) -> impl Iterator<Item = (usize, usize)> {
    (0..k).flat_map(move |i| (i + 1..k).map(move |j| (i, j)))
}

/// Variance d'une différence de moyennes, et ses degrés de liberté ; absente
/// si la dispersion est inconnue ou nulle.
pub type Variance = Option<(f64, f64)>;

/// Tukey (1949) et Kramer (1956) : même dispersion dans tous les groupes.
pub fn variance_commune(d: &Anova, tailles: &[f64], (i, j): (usize, usize)) -> Variance {
    let ddl = tailles.iter().sum::<f64>() - tailles.len() as f64;
    (ddl > 0.0 && d.dans > 0.0).then(|| (d.dans / ddl * (1.0 / tailles[i] + 1.0 / tailles[j]), ddl))
}

/// Games et Howell (1976) : la dispersion de chaque groupe, et les degrés de
/// liberté de Welch.
pub fn variance_welch(d: &Anova, tailles: &[f64], (i, j): (usize, usize)) -> Variance {
    let part = |g: usize| d.ecarts_types[g].map(|s| (s * s / tailles[g], tailles[g] - 1.0));
    let ((a, na), (b, nb)) = (part(i)?, part(j)?);
    (a + b > 0.0).then(|| (a + b, (a + b).powi(2) / (a * a / na + b * b / nb)))
}

/// Comparaison de deux moyennes parmi `k`, par la plage studentisée ;
/// `seuil` donne la plage à ne pas dépasser, selon les degrés de liberté.
pub fn par_plage(groupes: (usize, usize), difference: f64, (variance, ddl): (f64, f64), k: usize, seuil: &mut dyn FnMut(f64) -> f64) -> Paire {
    let erreur = (variance / 2.0).sqrt();
    let statistique = difference.abs() / erreur;
    let marge = seuil(ddl) * erreur;
    Paire { groupes, difference, statistique, ddl, p: plage_survie(statistique, k, ddl), intervalle: (difference - marge, difference + marge) }
}

/// Rangs moyens, et pour chaque paire : différence, z et p non corrigée
/// (Dunn, 1964). La variance est celle des rangs observés, ex æquo compris.
/// `None` si toutes les mesures sont égales.
pub struct Dunn {
    pub rangs_moyens: Vec<f64>,
    pub paires: Option<Vec<(f64, f64, f64)>>,
}

pub fn dunn(groupes: &[Vec<f64>]) -> Dunn {
    let r = rangs(&groupes.iter().flatten().copied().collect::<Vec<f64>>());
    let n = r.len() as f64;
    let carres: f64 = r.iter().map(|x| (x - (n + 1.0) / 2.0).powi(2)).sum();
    let mut debut = 0;
    let rangs_moyens: Vec<f64> = groupes.iter().map(|g| {
        let part = &r[debut..debut + g.len()];
        debut += g.len();
        part.iter().sum::<f64>() / g.len() as f64
    }).collect();
    let resultats = (carres > 0.0).then(|| paires(groupes.len()).map(|(i, j)| {
        let difference = rangs_moyens[i] - rangs_moyens[j];
        let z = difference / (carres / (n - 1.0) * (1.0 / groupes[i].len() as f64 + 1.0 / groupes[j].len() as f64)).sqrt();
        (difference, z, erfc(z.abs() / std::f64::consts::SQRT_2))
    }).collect());
    Dunn { rangs_moyens, paires: resultats }
}

/// Valeur p des deux côtés de la loi de Student.
pub fn student_bilateral(t: f64, ddl: f64) -> f64 {
    proba::beta_inc(ddl / 2.0, 0.5, ddl / (ddl + t * t))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn proche(x: f64, attendu: f64, relatif: f64) {
        assert!((x / attendu - 1.0).abs() <= relatif, "{x} au lieu de {attendu}");
    }

    /// Valeurs de `studentized_range` (SciPy 1.18.1).
    #[test]
    fn plage_studentisee() {
        for (q, k, ddl, p) in [(4.65, 5, 10.0, 0.05023614557226208), (3.5, 3, 12.0, 0.06999548527518362), (2.0, 2, 7.0, 0.20020007416624008), (6.0, 20, 40.0, 0.015081946594477591), (1.0, 5, 1.5, 0.9342244902894568), (10.0, 4, 16.0, 1.439229489674787e-5), (30.0, 3, 5.0, 1.0244917914348228e-5)] {
            proche(plage_survie(q, k, ddl), p, 1e-8);
        }
        for (niveau, k, ddl, q) in [(0.95, 5, 10.0, 4.6542929978545375), (0.95, 4, 16.0, 4.046093060626182), (0.99, 3, 12.0, 5.045934725165963), (0.95, 3, 7.3, 4.123580718215203), (0.9, 10, 60.0, 4.253941735825079)] {
            proche(plage_seuil(1.0 - niveau, k, ddl), q, 1e-9);
        }
    }

    /// Avec deux moyennes, q = √2·t : la loi de Student, même très loin.
    #[test]
    fn deux_moyennes_font_student() {
        for (t, ddl) in [(0.1, 1.0), (2.5, 3.0), (12.0, 4.0), (9.0, 30.0), (20.0, 200.0), (4.0, 1e6), (1e4, 1.0)] {
            proche(plage_survie(t * std::f64::consts::SQRT_2, 2, ddl), student_bilateral(t, ddl), 1e-9);
        }
        proche(plage_seuil(0.05, 2, 1e6), std::f64::consts::SQRT_2 * 1.95996635682, 1e-9);
    }

    /// `p.adjust` de R, recalculé à la main sur cinq valeurs.
    #[test]
    fn corrections() {
        let p = [0.01, 0.04, 0.03, 0.005, 0.2];
        let attendu = |c, v: [f64; 5]| for (x, a) in corriger(&p, c).iter().zip(v) { proche(*x, a, 1e-12); };
        attendu(Correction::Bonferroni, [0.05, 0.2, 0.15, 0.025, 1.0]);
        attendu(Correction::Holm, [0.04, 0.09, 0.09, 0.025, 0.2]);
        attendu(Correction::Hochberg, [0.04, 0.08, 0.08, 0.025, 0.2]);
        attendu(Correction::BenjaminiHochberg, [0.025, 0.05, 0.05, 0.025, 0.2]);
        let h = 137.0 / 60.0;
        attendu(Correction::BenjaminiYekutieli, [0.025 * h, 0.05 * h, 0.05 * h, 0.025 * h, 0.2 * h]);
    }
}
