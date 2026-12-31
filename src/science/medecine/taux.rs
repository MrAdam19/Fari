//! Taux, standardisation et mesures d'impact. Nombres purs : les données
//! sont vérifiées dans `epidemiologie.rs` et `populations.rs`.

use super::calculs::{self, Mesure};
use crate::maths::fonctions::lgamma;
use crate::maths::proba;

/// Une tranche d'âge : cas, personnes-temps, poids dans la population type.
pub type Tranche = (f64, f64, f64);

/// Taux standardisé directement et son intervalle « gamma » (Fay et Feuer,
/// 1997). La somme des poids n'a pas besoin de valoir 1.
pub fn standardise(tranches: &[Tranche], niveau: f64) -> (f64, (f64, f64)) {
    let total: f64 = tranches.iter().map(|t| t.2).sum();
    let (mut taux, mut variance, mut plus_grand) = (0.0, 0.0, 0.0f64);
    for (cas, temps, poids) in tranches {
        let p = poids / total / temps;
        taux += p * cas;
        variance += p * p * cas;
        plus_grand = plus_grand.max(p);
    }
    let demi_alpha = (1.0 - niveau) / 2.0;
    // Loi gamma de moyenne m et de variance v.
    let quantile = |m: f64, v: f64, p: f64| calculs::quantile_gamma(m * m / v, p) * v / m;
    let bas = if taux == 0.0 { 0.0 } else { quantile(taux, variance, demi_alpha) };
    (taux, (bas, quantile(taux + plus_grand, variance + plus_grand * plus_grand, 1.0 - demi_alpha)))
}

/// Part de malades dans une population où `apparente` est la part de
/// positifs d'un test imparfait (Rogan et Gladen, 1978).
pub fn rogan_gladen(apparente: f64, sensibilite: f64, specificite: f64) -> f64 {
    (apparente + specificite - 1.0) / (sensibilite + specificite - 1.0)
}

/// Intervalle de cette part quand la sensibilité (vp sur malades) et la
/// spécificité (vn sur sains) sont elles-mêmes estimées (Lang et Reiczigel,
/// 2014). `None` si le test ainsi estimé ne vaut pas mieux que le hasard.
pub fn intervalle_corrige((positifs, testes): (f64, f64), (vp, malades): (f64, f64), (vn, sains): (f64, f64), z: f64) -> Option<(f64, f64)> {
    let z2 = z * z;
    let n = testes + z2;
    let ap = (positifs + z2 / 2.0) / n;
    // Un succès et un échec de plus dans chaque essai.
    let (se, sp) = ((vp + 1.0) / (malades + 2.0), (vn + 1.0) / (sains + 2.0));
    let (var_se, var_sp) = (se * (1.0 - se) / (malades + 2.0), sp * (1.0 - sp) / (sains + 2.0));
    let youden = se + sp - 1.0;
    let p = (ap + sp - 1.0) / youden;
    let centre = p + 2.0 * z2 * (p * var_se - (1.0 - p) * var_sp);
    let demi = z * (ap * (1.0 - ap) / n + p * p * var_se + (1.0 - p).powi(2) * var_sp).sqrt() / youden;
    (youden > 0.0).then_some((centre - demi, centre + demi))
}

/// Marge des comparaisons de probabilités, comme dans R : deux
/// probabilités égales ne se distinguent pas à cause des arrondis.
const EGALES: f64 = 1.0 + 1e-7;

/// Valeur p bilatérale exacte : somme des probabilités des résultats aussi
/// peu probables que `x`, ou moins. La loi est unimodale ; `mode` est son
/// sommet, `min..=max` ses valeurs.
fn p_bilaterale(x: f64, mode: f64, (min, max): (f64, f64), ln_proba: impl Fn(f64) -> f64, jusqu_a: impl Fn(f64) -> f64, a_partir_de: impl Fn(f64) -> f64) -> f64 {
    let limite = ln_proba(x) + EGALES.ln();
    if ln_proba(mode) <= limite {
        return 1.0;
    }
    // De l'autre côté du sommet, le résultat le plus proche qui est aussi
    // peu probable que x.
    let (dessous, dessus) = if x < mode {
        let (mut bas, mut haut) = (mode, max + 1.0);
        while haut - bas > 1.0 {
            let m = ((bas + haut) / 2.0).floor();
            if ln_proba(m) <= limite { haut = m } else { bas = m }
        }
        (x, haut)
    } else {
        let (mut bas, mut haut) = (min - 1.0, mode);
        while haut - bas > 1.0 {
            let m = ((bas + haut) / 2.0).floor();
            if ln_proba(m) <= limite { bas = m } else { haut = m }
        }
        (bas, x)
    };
    let p = if dessous < min { 0.0 } else { jusqu_a(dessous) } + if dessus > max { 0.0 } else { a_partir_de(dessus) };
    p.min(1.0)
}

/// Observer x cas quand on en attend `attendus` (loi de Poisson) : valeur p
/// exacte, celle de `poisson.test` dans R.
pub fn p_poisson(x: f64, attendus: f64) -> f64 {
    let ln_proba = |k: f64| k * attendus.ln() - attendus - lgamma(k + 1.0);
    // Au-delà, rien ne compte : même un cas y serait moins probable.
    let max = (2.0 * attendus.max(x) + 60.0 * attendus.sqrt() + 100.0).ceil();
    p_bilaterale(x, attendus.floor(), (0.0, max), ln_proba,
        |k| proba::khi2_survie(2.0 * attendus, 2.0 * (k + 1.0)),
        |k| if k <= 0.0 { 1.0 } else { proba::khi2_repartition(2.0 * attendus, 2.0 * k) })
}

/// Deux taux : x1 cas pour t1 personnes-temps, x2 pour t2.
pub struct Comparaison {
    pub rapport: Mesure,
    pub difference: (f64, f64),
    pub p: f64,
}

/// Rapport de deux taux par la méthode exacte conditionnelle (x1 suit une
/// loi binomiale quand x1 + x2 est connu), et intervalle de la différence.
pub fn comparer((x1, t1): (f64, f64), (x2, t2): (f64, f64), niveau: f64) -> Comparaison {
    let n = x1 + x2;
    let demi_alpha = (1.0 - niveau) / 2.0;
    // Bornes de Clopper et Pearson, sur le logarithme de la cote.
    let borne = |a: f64, b: f64, p: f64| {
        let cote = proba::quantile_numerique(&|l| if l < 0.0 { proba::beta_inc(a, b, 1.0 / (1.0 + (-l).exp())) } else { 1.0 - proba::beta_inc(b, a, 1.0 / (1.0 + l.exp())) }, p, -60.0, 60.0);
        cote.exp() * t2 / t1
    };
    let bas = if x1 == 0.0 { 0.0 } else { borne(x1, x2 + 1.0, demi_alpha) };
    let rapport = if x2 == 0.0 {
        let raison = if x1 == 0.0 {
            "rapport des taux indéfini : aucun cas dans les deux groupes (zéro divisé par zéro)".to_string()
        } else {
            format!("rapport des taux indéfini : aucun cas chez les non exposés (division par zéro) ; son intervalle exact va de {} à l'infini", crate::science::grandeur::fmt_nombre(super::lecture::arrondi_sig(bas, 6)))
        };
        Mesure { valeur: None, intervalle: None, raison: Some(raison) }
    } else {
        Mesure { valeur: Some((x1 / t1) / (x2 / t2)), intervalle: Some((bas, borne(x1 + 1.0, x2, 1.0 - demi_alpha))), raison: None }
    };
    // Différence : intervalles du score des deux taux, combinés comme dans la
    // méthode 10 de Newcombe (Zou et Donner, 2008).
    let z = calculs::z(niveau);
    let score = |x: f64, t: f64| {
        let (centre, demi) = (x + z * z / 2.0, z * (x + z * z / 4.0).sqrt());
        (if x == 0.0 { 0.0 } else { (centre - demi) / t }, (centre + demi) / t)
    };
    let (r1, r2) = (x1 / t1, x2 / t2);
    let ((b1, h1), (b2, h2)) = (score(x1, t1), score(x2, t2));
    let d = r1 - r2;
    let difference = (d - (r1 - b1).hypot(h2 - r2), d + (h1 - r1).hypot(r2 - b2));
    // Valeur p exacte : part des personnes-temps du premier groupe.
    let part = t1 / (t1 + t2);
    let (ln_part, ln_reste) = (part.ln(), (t2 / (t1 + t2)).ln());
    let ln_proba = |k: f64| lgamma(n + 1.0) - (lgamma(k + 1.0) + lgamma(n - k + 1.0)) + (k * ln_part + (n - k) * ln_reste);
    let p = if n == 0.0 {
        1.0
    } else {
        p_bilaterale(x1, ((n + 1.0) * part).floor().min(n), (0.0, n), ln_proba,
            |k| if k >= n { 1.0 } else { proba::beta_inc(n - k, k + 1.0, 1.0 - part) },
            |k| if k <= 0.0 { 1.0 } else { proba::beta_inc(k, n - k + 1.0, part) })
    };
    Comparaison { rapport, difference, p }
}

/// Part des cas de la population due à l'exposition (Miettinen, 1974), et
/// l'intervalle de Jewell (2004, p. 84-85) sur le logarithme de 1 − part. Cases a, b
/// (exposés : cas, non-cas), c, d ; `None` si l'intervalle n'existe pas.
pub fn part_population([a, b, c, d]: [f64; 4], z: f64) -> (f64, Option<(f64, f64)>) {
    let n = a + b + c + d;
    let part = 1.0 - (c / (c + d)) / ((a + c) / n);
    if c == 0.0 {
        return (part, None);
    }
    (part, bornes_du_reste(part, (b + part * (a + d)) / (n * c), z))
}

/// La même part dans une étude cas-témoins, où les témoins montrent la
/// population et le rapport de cotes remplace le risque relatif.
pub fn part_population_temoins([a, b, c, d]: [f64; 4], z: f64) -> (f64, Option<(f64, f64)>) {
    let part = 1.0 - (c / (a + c)) / (d / (b + d));
    if c == 0.0 || d == 0.0 {
        return (part, None);
    }
    (part, bornes_du_reste(part, a / (c * (a + c)) + b / (d * (b + d)), z))
}

fn bornes_du_reste(part: f64, variance: f64, z: f64) -> Option<(f64, f64)> {
    let e = z * variance.sqrt();
    (variance > 0.0).then(|| (1.0 - (1.0 - part) * e.exp(), 1.0 - (1.0 - part) * (-e).exp()))
}

/// Part due à l'exposition quand la proportion d'exposés dans la population
/// est connue (Levin, 1953).
pub fn part_levin(exposes: f64, risque_relatif: f64) -> f64 {
    let exces = exposes * (risque_relatif - 1.0);
    exces / (1.0 + exces)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn proche(x: f64, attendu: f64, relatif: f64) {
        assert!((x - attendu).abs() <= relatif * attendu.abs(), "{x} au lieu de {attendu}");
    }

    /// `poisson.test`, sorties de R : ouvriers du nickel, puis cancers du
    /// poumon à Fredericia et dans trois autres villes.
    #[test]
    fn exemples_de_r() {
        let c = comparer((11.0, 800.0), (21.0, 3011.0), 0.95);
        proche(c.p, 0.0796686330333295, 1e-10);
        proche(c.rapport.valeur.unwrap(), 1.971488, 1e-6);
        let (bas, haut) = c.rapport.intervalle.unwrap();
        proche(bas, 0.8584264, 1e-7);
        proche(haut, 4.2772659, 1e-7);
        proche(p_poisson(137.0, 24.19893), 2.8452272641144952e-56, 1e-9);
    }

    /// Sommes faites terme à terme, comme les ferait R.
    #[test]
    fn valeurs_p_terme_a_terme() {
        for (x, m) in [(0.0, 3.2), (3.0, 3.0), (4.0, 3.5), (9.0, 3.5), (2.0, 11.7), (40.0, 25.0), (12.0, 25.0), (0.0, 0.4), (1.0, 0.4), (1.0, 1e-3)] {
            let q = |k: f64| (k * f64::ln(m) - m - lgamma(k + 1.0)).exp();
            let attendu: f64 = (0..400).map(|k| q(k as f64)).filter(|p| *p <= q(x) * EGALES).sum();
            proche(p_poisson(x, m), attendu.min(1.0), 1e-9);
        }
        for (x1, x2, t1, t2) in [(0.0, 5.0, 1.0, 1.0), (5.0, 0.0, 1.0, 1.0), (7.0, 3.0, 2.0, 1.0), (3.0, 7.0, 1.0, 1.0), (30.0, 12.0, 1.0, 3.0), (2.0, 9.0, 5.0, 1.0), (1.0, 0.0, 1.0, 9.0)] {
            let (n, s): (f64, f64) = (x1 + x2, t1 / (t1 + t2));
            let q = |k: f64| (lgamma(n + 1.0) - lgamma(k + 1.0) - lgamma(n - k + 1.0) + k * s.ln() + (n - k) * (1.0 - s).ln()).exp();
            let attendu: f64 = (0..=n as i32).map(|k| q(k as f64)).filter(|p| *p <= q(x1) * EGALES).sum();
            proche(comparer((x1, t1), (x2, t2), 0.95).p, attendu.min(1.0), 1e-9);
        }
    }

    /// Une seule tranche, ou des poids proportionnels à la population :
    /// l'intervalle exact de Garwood (Fay et Feuer, 1997).
    #[test]
    fn standardise_rejoint_garwood() {
        let (bas, haut) = calculs::garwood(17.0, 0.95);
        for t in [vec![(17.0, 1000.0, 3.0)], vec![(5.0, 400.0, 40.0), (12.0, 600.0, 60.0)]] {
            let (taux, (b, h)) = standardise(&t, 0.95);
            proche(taux, 0.017, 1e-12);
            proche(b, bas / 1000.0, 1e-9);
            proche(h, haut / 1000.0, 1e-9);
        }
        let (taux, (b, h)) = standardise(&[(0.0, 1000.0, 1.0)], 0.95);
        assert!(taux == 0.0 && b == 0.0);
        proche(h, calculs::garwood(0.0, 0.95).1 / 1000.0, 1e-9);
    }

    /// Même part, calculée par Levin avec la proportion d'exposés de l'étude.
    #[test]
    fn deux_formules_de_la_part() {
        let (part, _) = part_population([30.0, 44.0, 29.0, 86.0], 1.96);
        proche(part_levin(74.0 / 189.0, (30.0 / 74.0) / (29.0 / 115.0)), part, 1e-12);
        proche(part, 0.19218865143699337, 1e-12);
    }
}
