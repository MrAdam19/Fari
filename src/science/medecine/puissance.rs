//! Puissance d'une comparaison de deux groupes et nombre de sujets qu'elle
//! demande. Nombres purs : les données sont vérifiées dans `etudes.rs`.

use crate::maths::proba;
use crate::science::donnees::signal;

/// Risque de se tromper quand il n'y a pas de différence, partagé entre les
/// deux sens si le test est bilatéral.
#[derive(Clone, Copy, Debug)]
pub struct Seuil {
    pub alpha: f64,
    pub bilateral: bool,
}

impl Seuil {
    /// Probabilité dans une queue.
    fn queue(self) -> f64 {
        if self.bilateral { self.alpha / 2.0 } else { self.alpha }
    }

    pub fn z(self) -> f64 {
        -proba::normale_quantile_std(self.queue())
    }
}

fn phi(x: f64) -> f64 {
    proba::normale_repartition(x, 0.0, 1.0)
}

/// Khi-deux de Pearson sur deux proportions : variance commune sous
/// l'hypothèse nulle, variances séparées sinon (Fleiss).
pub fn proportions((p1, p2): (f64, f64), (n1, n2): (f64, f64), seuil: Seuil) -> f64 {
    let ecart = (p1 - p2).abs();
    let commune = (n1 * p1 + n2 * p2) / (n1 + n2);
    let marge = seuil.z() * (commune * (1.0 - commune) * (1.0 / n1 + 1.0 / n2)).sqrt();
    let s = (p1 * (1.0 - p1) / n1 + p2 * (1.0 - p2) / n2).sqrt();
    if s == 0.0 {
        return if ecart > marge { 1.0 } else { 0.0 };
    }
    phi((ecart - marge) / s) + if seuil.bilateral { phi((-ecart - marge) / s) } else { 0.0 }
}

/// Effectif du premier groupe quand le test est celui de Fisher (ou un
/// khi-deux corrigé) : formule de Casagrande, Pike et Smith (1978), étendue
/// aux groupes inégaux. `ratio` = n2/n1.
pub fn corriger(n1: f64, ecart: f64, ratio: f64) -> f64 {
    let a = 2.0 * (ratio + 1.0) / (ratio * ecart.abs());
    n1 / 4.0 * (1.0 + (1.0 + a / n1).sqrt()).powi(2)
}

/// L'inverse : l'effectif sans correction de même puissance.
pub fn decorriger(n1: f64, ecart: f64, ratio: f64) -> f64 {
    let quart = (ratio + 1.0) / (2.0 * ratio * ecart.abs());
    if n1 > quart { (n1 - quart).powi(2) / n1 } else { 0.0 }
}

/// Test de Student : la statistique suit une loi de Student décentrée.
/// `effet` : différence des moyennes divisée par l'écart type.
pub fn moyennes(effet: f64, (n1, n2): (f64, f64), seuil: Seuil) -> f64 {
    student(effet.abs() * (n1 * n2 / (n1 + n2)).sqrt(), n1 + n2 - 2.0, seuil)
}

/// Même calcul sur les différences de n paires.
pub fn paires(effet: f64, n: f64, seuil: Seuil) -> f64 {
    student(effet.abs() * n.sqrt(), n - 1.0, seuil)
}

fn student(decentrage: f64, ddl: f64, seuil: Seuil) -> f64 {
    let t = student_seuil(seuil.queue(), ddl);
    proba::student_decentre_survie(t, ddl, decentrage) + if seuil.bilateral { proba::student_decentre_survie(t, ddl, -decentrage) } else { 0.0 }
}

/// t dépassé avec la probabilité `queue`. Au-delà de 100 000 degrés de
/// liberté, développement autour de la loi normale (Fisher et Cornish).
fn student_seuil(queue: f64, ddl: f64) -> f64 {
    if ddl <= 1e5 {
        return signal::student_quantile(1.0 - queue, ddl);
    }
    let z = -proba::normale_quantile_std(queue);
    z + (z.powi(3) + z) / (4.0 * ddl) + (5.0 * z.powi(5) + 16.0 * z.powi(3) + 3.0 * z) / (96.0 * ddl * ddl)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Methode {
    Schoenfeld,
    Freedman,
}

/// Écart type attendu du log-rank par racine d'événement : la statistique
/// attendue vaut ce nombre fois √événements. `k` = n1/n2, `risques` :
/// rapport des risques instantanés du premier groupe au second.
fn effet_log_rank(risques: f64, k: f64, methode: Methode) -> f64 {
    match methode {
        Methode::Schoenfeld => risques.ln().abs() * k.sqrt() / (1.0 + k),
        Methode::Freedman => k.sqrt() * (1.0 - risques).abs() / (1.0 + k * risques),
    }
}

pub fn survies(risques: f64, k: f64, evenements: f64, seuil: Seuil, methode: Methode) -> f64 {
    let attendu = effet_log_rank(risques, k, methode) * evenements.sqrt();
    phi(attendu - seuil.z()) + if seuil.bilateral { phi(-attendu - seuil.z()) } else { 0.0 }
}

/// Plus petit entier à partir de `min` où `puissance` atteint `cible` ;
/// `None` au-delà de `max`. `puissance` croît avec n.
pub fn plus_petit(min: f64, max: f64, cible: f64, puissance: impl Fn(f64) -> f64) -> Option<f64> {
    let assez = |n: f64| puissance(n) >= cible;
    let (mut bas, mut haut) = (min - 1.0, min);
    while !assez(haut) {
        if haut >= max {
            return None;
        }
        (bas, haut) = (haut, (2.0 * haut).min(max));
    }
    while haut - bas > 1.0 {
        let milieu = ((bas + haut) / 2.0).floor();
        if assez(milieu) { haut = milieu } else { bas = milieu }
    }
    Some(haut)
}

/// Sujets nécessaires pour connaître une proportion `p` à ± `marge` près ;
/// `population` : taille de la population si elle est petite.
pub fn estimer_proportion(p: f64, marge: f64, z: f64, population: Option<f64>) -> f64 {
    let n = z * z * p * (1.0 - p) / (marge * marge);
    population.map_or(n, |total| total * n / (total - 1.0 + n))
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEUX: Seuil = Seuil { alpha: 0.05, bilateral: true };
    /// Le bon sens seulement d'un test bilatéral : ce que compte R, sauf avec
    /// `strict = TRUE`. Fari compte aussi l'autre sens.
    const UN: Seuil = Seuil { alpha: 0.025, bilateral: false };

    fn proche(x: f64, attendu: f64, ecart: f64) {
        assert!((x - attendu).abs() <= ecart, "{x} au lieu de {attendu}");
    }

    /// Exemples de `power.prop.test` et `power.t.test`, sorties de R.
    #[test]
    fn exemples_de_r() {
        proche(proportions((0.5, 0.75), (50.0, 50.0), UN), 0.7401659, 1e-7);
        assert_eq!(plus_petit(2.0, 1e9, 0.9, |n| proportions((0.5, 0.75), (n, n), DEUX)), Some(77.0));
        let severe = Seuil { alpha: 0.001, bilateral: true };
        assert_eq!(plus_petit(2.0, 1e9, 0.9, |n| proportions((0.5, 0.501), (n, n), severe)), Some(10451937.0));
        proche(moyennes(1.0, (20.0, 20.0), UN), 0.8689528, 1e-7);
        assert_eq!(plus_petit(2.0, 1e9, 0.9, |n| moyennes(1.0, (n, n), DEUX)), Some(23.0));
        assert_eq!(plus_petit(2.0, 1e9, 0.9, |n| moyennes(1.0, (n, n), Seuil { bilateral: false, ..DEUX })), Some(18.0));
    }

    /// Les deux sens, recalculés avec mpmath.
    #[test]
    fn deux_sens() {
        proche(proportions((0.5, 0.75), (50.0, 50.0), DEUX), 0.740167193453611, 1e-12);
        proche(moyennes(1.0, (20.0, 20.0), DEUX), 0.86895302772399, 1e-10);
        // Sans différence, on conclut à tort dans α des cas.
        proche(moyennes(0.0, (20.0, 20.0), DEUX), 0.05, 1e-9);
    }

    /// Les deux écritures du seuil se rejoignent, et une étude immense
    /// donne la loi normale (recalculée avec mpmath).
    #[test]
    fn grandes_etudes() {
        proche(student_seuil(0.025, 1e5), student_seuil(0.025, 1e5 + 0.1), 1e-9);
        let n = 4e8;
        proche(moyennes(1e-4, (n, n), DEUX), 0.292988936447987, 1e-8);
    }

    #[test]
    fn correction_et_inverse() {
        for (n, d, r) in [(77.0, 0.25, 1.0), (300.0, 0.1, 2.5), (12.0, 0.7, 0.5)] {
            proche(decorriger(corriger(n, d, r), d, r), n, 1e-9 * n);
        }
    }

    #[test]
    fn sans_solution() {
        assert_eq!(plus_petit(2.0, 1e6, 0.9, |n| moyennes(1e-6, (n, n), DEUX)), None);
        proche(estimer_proportion(0.5, 0.1, DEUX.z(), Some(1.0)), 1.0, 1e-12);
    }
}
