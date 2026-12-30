//! Tableaux 2 × 2 répartis en strates : méthode de Mantel et Haenszel.
//! Nombres purs : les données sont vérifiées dans `epidemiologie.rs`.

use super::calculs::Mesure;
use crate::maths::proba;

/// Cas et non-cas des exposés, cas et non-cas des non exposés.
pub type Strate = [f64; 4];

pub struct Commun {
    pub rapport_cotes: Mesure,
    pub risque_relatif: Mesure,
    /// `None` si aucune strate ne compare deux groupes.
    pub difference: Option<(f64, Option<(f64, f64)>)>,
    /// Khi-deux sans correction, puis avec la correction de continuité.
    pub khi2: Option<(f64, f64)>,
    /// Test d'homogénéité des rapports de cotes : khi-deux et degrés de
    /// liberté (Breslow et Day, corrigé par Tarone).
    pub homogeneite: Option<(f64, f64)>,
}

/// Une strate renseigne sur les rapports si ses quatre totaux sont non nuls.
pub fn utile([a, b, c, d]: Strate) -> bool {
    a + b > 0.0 && c + d > 0.0 && a + c > 0.0 && b + d > 0.0
}

/// Mesure sur l'échelle du logarithme, à partir de deux sommes et de la
/// variance du logarithme.
fn rapport(nom: &str, haut: f64, bas: f64, variance: f64, z: f64) -> Mesure {
    if bas == 0.0 {
        return Mesure { valeur: None, intervalle: None, raison: Some(format!("{nom} indéfini : le dénominateur est nul dans toutes les strates (division par zéro)")) };
    }
    let v = haut / bas;
    if haut == 0.0 {
        return Mesure { valeur: Some(0.0), intervalle: None, raison: Some(format!("intervalle du {nom} indéfini : le numérateur est nul dans toutes les strates (logarithme de zéro)")) };
    }
    let e = z * variance.sqrt();
    if e == 0.0 {
        return Mesure { valeur: Some(v), intervalle: None, raison: Some(format!("intervalle du {nom} indéfini : erreur-type nulle")) };
    }
    Mesure { valeur: Some(v), intervalle: Some((v * (-e).exp(), v * e.exp())), raison: None }
}

pub fn mantel_haenszel(strates: &[Strate], z: f64) -> Commun {
    // Rapport de cotes, variance de Robins, Breslow et Greenland (1986).
    let (mut r, mut s, mut pr, mut croise, mut qs) = (0.0, 0.0, 0.0, 0.0, 0.0);
    // Risque relatif et différence (Greenland et Robins, 1985).
    let (mut haut, mut bas, mut var_rr) = (0.0, 0.0, 0.0);
    let (mut poids, mut ecart, mut sato_p, mut sato_q) = (0.0, 0.0, 0.0, 0.0);
    // Test : cas exposés observés moins attendus, et variance.
    let (mut exces, mut variance) = (0.0, 0.0);
    for [a, b, c, d] in strates {
        let (n1, n2, m1, m2) = (a + b, c + d, a + c, b + d);
        let n = n1 + n2;
        let (ri, si) = (a * d / n, b * c / n);
        let (pi, qi) = ((a + d) / n, (b + c) / n);
        r += ri;
        s += si;
        pr += pi * ri;
        croise += pi * si + qi * ri;
        qs += qi * si;
        haut += a * n2 / n;
        bas += c * n1 / n;
        var_rr += (n1 * n2 * m1 - a * c * n) / (n * n);
        poids += n1 * n2 / n;
        ecart += (a * n2 - c * n1) / n;
        // Différence : variance de Sato (code du paquet R epiR).
        sato_p += (n1 * n1 * c - n2 * n2 * a + n1 * n2 * (n2 - n1) / 2.0) / (n * n);
        sato_q += (a * (n2 - c) + c * (n1 - a)) / (2.0 * n);
        if n > 1.0 {
            exces += a - n1 * m1 / n;
            variance += n1 * n2 * m1 * m2 / (n * n * (n - 1.0));
        }
    }
    let rapport_cotes = rapport("rapport de cotes commun", r, s, pr / (2.0 * r * r) + croise / (2.0 * r * s) + qs / (2.0 * s * s), z);
    let risque_relatif = rapport("risque relatif commun", haut, bas, var_rr / (haut * bas), z);
    let difference = (poids > 0.0).then(|| {
        let v = ecart / poids;
        let e = z * ((v * sato_p + sato_q) / (poids * poids)).max(0.0).sqrt();
        (v, (e > 0.0).then_some((v - e, v + e)))
    });
    let khi2 = (variance > 0.0).then(|| {
        let e = exces.abs();
        (e * e / variance, (e - if e >= 0.5 { 0.5 } else { 0.0 }).powi(2) / variance)
    });
    let homogeneite = rapport_cotes.valeur.filter(|v| *v > 0.0).and_then(|cotes| homogeneite(strates, cotes));
    Commun { rapport_cotes, risque_relatif, difference, khi2, homogeneite }
}

/// Cas exposés attendus dans une strate, à totaux fixés, si son rapport de
/// cotes valait `cotes`.
fn attendus([a, b, c, d]: Strate, cotes: f64) -> f64 {
    let (n1, n2, m1) = (a + b, c + d, a + c);
    // x(n2 − m1 + x) = cotes·(n1 − x)(m1 − x)
    let (qa, qb, qc) = (cotes - 1.0, -(cotes * (n1 + m1) + n2 - m1), cotes * n1 * m1);
    if qa.abs() < 1e-12 {
        return -qc / qb;
    }
    // La racine entre max(0, m1 − n2) et min(n1, m1), écrite sans soustraire
    // deux nombres voisins.
    2.0 * qc / (-qb + (qb * qb - 4.0 * qa * qc).max(0.0).sqrt())
}

fn homogeneite(strates: &[Strate], cotes: f64) -> Option<(f64, f64)> {
    let (mut somme, mut exces, mut variance, mut k) = (0.0, 0.0, 0.0, 0.0);
    for s in strates.iter().filter(|s| utile(**s)) {
        let [a, b, c, d] = *s;
        let (n1, n2, m1) = (a + b, c + d, a + c);
        let e = attendus(*s, cotes);
        let v = 1.0 / (1.0 / e + 1.0 / (n1 - e) + 1.0 / (m1 - e) + 1.0 / (n2 - m1 + e));
        somme += (a - e).powi(2) / v;
        exces += a - e;
        variance += v;
        k += 1.0;
    }
    (k >= 2.0).then(|| (somme - exces * exces / variance, k - 1.0))
}

pub fn p_khi2(x: f64, ddl: f64) -> f64 {
    proba::khi2_survie(x, ddl)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn proche(x: f64, attendu: f64, ecart: f64) {
        assert!((x - attendu).abs() <= ecart, "{x} au lieu de {attendu}");
    }

    /// `mantelhaen.test`, sorties de R : pénicilline et lapins (Agresti).
    #[test]
    fn exemple_de_r() {
        let lapins = [[0.0, 6.0, 0.0, 5.0], [3.0, 3.0, 0.0, 6.0], [6.0, 0.0, 2.0, 4.0], [5.0, 1.0, 6.0, 0.0], [2.0, 0.0, 5.0, 0.0]];
        let m = mantel_haenszel(&lapins, crate::science::medecine::calculs::z(0.95));
        proche(m.rapport_cotes.valeur.unwrap(), 7.0, 1e-12);
        let (bas, haut) = m.rapport_cotes.intervalle.unwrap();
        proche(bas, 1.026713, 1e-6);
        proche(haut, 47.725133, 1e-6);
        proche(m.khi2.unwrap().1, 3.9286, 5e-5);
        assert_eq!(m.homogeneite.unwrap().1, 2.0);
    }

    /// L'effectif attendu redonne le rapport de cotes demandé.
    #[test]
    fn attendus_par_leur_definition() {
        for s in [[19.0, 33.0, 4.0, 40.0], [6.0, 4.0, 5.0, 11.0], [1.0, 999.0, 3.0, 2.0]] {
            for cotes in [1e-3, 0.4, 1.0, 1.0 + 1e-9, 3.1, 500.0] {
                let [a, b, c, d] = s;
                let x = attendus(s, cotes);
                let (n1, m1, n2) = (a + b, a + c, c + d);
                assert!(x > 0.0 && x < n1.min(m1));
                proche(x * (n2 - m1 + x) / ((n1 - x) * (m1 - x)) / cotes, 1.0, 1e-6);
            }
        }
    }

    /// Une seule strate : les mesures ordinaires d'un tableau.
    #[test]
    fn une_strate() {
        let m = mantel_haenszel(&[[30.0, 44.0, 29.0, 86.0]], 1.96);
        proche(m.rapport_cotes.valeur.unwrap(), 30.0 * 86.0 / (44.0 * 29.0), 1e-12);
        proche(m.risque_relatif.valeur.unwrap(), (30.0 / 74.0) / (29.0 / 115.0), 1e-12);
        proche(m.difference.unwrap().0, 30.0 / 74.0 - 29.0 / 115.0, 1e-12);
        assert!(m.homogeneite.is_none());
    }
}
