//! Durées de survie censurées : courbe de Kaplan-Meier, test du log-rank,
//! rapports des risques instantanés. Nombres purs : les données sont
//! vérifiées dans `survie.rs`.

use super::calculs;
use crate::maths::proba;

/// Une durée de suivi, et si l'événement a eu lieu à la fin (`false` :
/// censurée, le sujet n'est plus suivi après).
pub type Suivi = (f64, bool);

/// La courbe descend à chaque durée où un événement a eu lieu.
#[derive(Clone, Debug, PartialEq)]
pub struct Palier {
    pub temps: f64,
    /// Sujets encore suivis juste avant.
    pub a_risque: usize,
    pub survenus: usize,
    /// À partir de cette durée.
    pub survie: f64,
    /// Absentes quand la survie vaut 0.
    pub bornes: Option<(f64, f64)>,
}

#[derive(Debug, PartialEq)]
pub struct Courbe {
    pub paliers: Vec<Palier>,
    pub mediane: Option<f64>,
    pub mediane_basse: Option<f64>,
    pub mediane_haute: Option<f64>,
    pub dernier: f64,
}

/// Une survie calculée par produits vaut ½ à ce rapport près.
const DEMI: f64 = 1e-12;

/// Kaplan et Meier (1958) ; variance de Greenwood ; bornes calculées sur
/// log(−log S), qui restent entre 0 et 1 ; intervalle de la médiane de
/// Brookmeyer et Crowley (1982). `suivis` : non vide.
pub fn kaplan_meier(suivis: &[Suivi], niveau: f64) -> Courbe {
    let mut s = suivis.to_vec();
    s.sort_by(|a, b| a.0.total_cmp(&b.0));
    let z = calculs::z(niveau);
    let mut paliers = Vec::new();
    let (mut survie, mut greenwood, mut i) = (1.0, 0.0, 0);
    while i < s.len() {
        let temps = s[i].0;
        let ensemble = s[i..].iter().take_while(|x| x.0 == temps).count();
        let survenus = s[i..i + ensemble].iter().filter(|x| x.1).count();
        let a_risque = s.len() - i;
        i += ensemble;
        if survenus == 0 {
            continue;
        }
        let (n, d) = (a_risque as f64, survenus as f64);
        survie *= (n - d) / n;
        greenwood += d / (n * (n - d));
        let bornes = (survie > 0.0).then(|| {
            let marge = z * greenwood.sqrt() / f64::ln(survie).abs();
            (survie.powf(marge.exp()), survie.powf((-marge).exp()))
        });
        paliers.push(Palier { temps, a_risque, survenus, survie, bornes });
    }
    let mediane = paliers.iter().position(|p| p.survie <= 0.5 * (1.0 + DEMI)).map(|k| match paliers.get(k + 1) {
        // Exactement ½ jusqu'à l'événement suivant : le milieu.
        Some(suivant) if paliers[k].survie >= 0.5 * (1.0 - DEMI) => paliers[k].temps / 2.0 + suivant.temps / 2.0,
        _ => paliers[k].temps,
    });
    let debut = paliers.iter().position(|p| p.bornes.is_some_and(|b| b.0 <= 0.5));
    let fin = debut.and_then(|d| paliers[d..].iter().find(|p| p.bornes.is_none_or(|b| b.1 < 0.5)));
    Courbe {
        mediane,
        mediane_basse: debut.map(|d| paliers[d].temps),
        mediane_haute: fin.map(|p| p.temps),
        dernier: s[s.len() - 1].0,
        paliers,
    }
}

impl Courbe {
    /// Survie et bornes à une durée ; `None` après le dernier suivi, sauf si
    /// la courbe est déjà à 0.
    pub fn a(&self, temps: f64) -> Option<(f64, Option<(f64, f64)>)> {
        let palier = self.paliers.iter().rev().find(|p| p.temps <= temps);
        if temps > self.dernier && palier.is_none_or(|p| p.survie > 0.0) {
            return None;
        }
        Some(palier.map_or((1.0, None), |p| (p.survie, p.bornes)))
    }
}

/// Événements observés et attendus dans chaque groupe si tous avaient à
/// chaque instant le même risque (Mantel, 1966 ; Peto et al., 1977).
#[derive(Debug, PartialEq)]
pub struct LogRank {
    pub observes: Vec<f64>,
    pub attendus: Vec<f64>,
    /// Variances et covariances des observés, à totaux fixés.
    pub variance: Vec<Vec<f64>>,
}

pub fn log_rank(groupes: &[Vec<Suivi>]) -> LogRank {
    let k = groupes.len();
    let tries: Vec<Vec<f64>> = groupes.iter().map(|g| {
        let mut t: Vec<f64> = g.iter().map(|x| x.0).collect();
        t.sort_by(f64::total_cmp);
        t
    }).collect();
    let mut evenements: Vec<(f64, usize)> = groupes.iter().enumerate().flat_map(|(i, g)| g.iter().filter(|x| x.1).map(move |x| (x.0, i))).collect();
    evenements.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut r = LogRank { observes: vec![0.0; k], attendus: vec![0.0; k], variance: vec![vec![0.0; k]; k] };
    for simultanes in evenements.chunk_by(|a, b| a.0 == b.0) {
        let temps = simultanes[0].0;
        let n: Vec<f64> = tries.iter().map(|t| (t.len() - t.partition_point(|x| *x < temps)) as f64).collect();
        let (total, d) = (n.iter().sum::<f64>(), simultanes.len() as f64);
        for (_, i) in simultanes {
            r.observes[*i] += 1.0;
        }
        let commun = if total > 1.0 { d * (total - d) / (total - 1.0) } else { 0.0 };
        for i in 0..k {
            r.attendus[i] += d * n[i] / total;
            for j in 0..k {
                let egal = if i == j { n[i] / total } else { 0.0 };
                r.variance[i][j] += commun * (egal - n[i] * n[j] / (total * total));
            }
        }
    }
    r
}

impl LogRank {
    /// χ², degrés de liberté et valeur p ; `None` si aucun événement n'a eu
    /// lieu pendant que plusieurs groupes étaient suivis.
    pub fn test(&self) -> Option<(f64, usize, f64)> {
        let ecarts = self.observes.iter().zip(&self.attendus).map(|(o, e)| o - e).collect();
        let (khi2, ddl) = forme_quadratique(self.variance.clone(), ecarts);
        (ddl > 0).then(|| (khi2, ddl, proba::khi2_survie(khi2, ddl as f64)))
    }
}

/// uᵀ·V⁻·u et le rang de V, une matrice de covariance : elle n'est pas
/// inversible (la somme des écarts est nulle, et un groupe peut ne jamais
/// compter), d'où l'élimination qui s'arrête quand il ne reste rien.
pub(super) fn forme_quadratique(mut v: Vec<Vec<f64>>, mut u: Vec<f64>) -> (f64, usize) {
    let mut reste: Vec<usize> = (0..u.len()).collect();
    let seuil = 1e-10 * (0..u.len()).map(|i| v[i][i]).fold(0.0, f64::max);
    let (mut somme, mut rang) = (0.0, 0);
    while let Some((place, p)) = reste.iter().copied().enumerate().max_by(|a, b| v[a.1][a.1].total_cmp(&v[b.1][b.1])).filter(|(_, p)| v[*p][*p] > seuil) {
        reste.swap_remove(place);
        somme += u[p] * u[p] / v[p][p];
        rang += 1;
        for &i in &reste {
            let f = v[i][p] / v[p][p];
            u[i] -= f * u[p];
            for &j in &reste {
                v[i][j] -= f * v[p][j];
            }
        }
    }
    (somme, rang)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn proche(x: f64, attendu: f64) {
        assert!((x - attendu).abs() <= 1e-9 * attendu.abs().max(1.0), "{x} au lieu de {attendu}");
    }

    /// Sans censure, la courbe est la part des sujets encore là, et la
    /// variance de Greenwood celle d'une proportion.
    #[test]
    fn sans_censure() {
        let s: Vec<Suivi> = [3.0, 1.0, 2.0, 2.0, 5.0, 4.0, 4.0, 4.0].map(|t| (t, true)).to_vec();
        let c = kaplan_meier(&s, 0.95);
        for p in &c.paliers {
            let reste = s.iter().filter(|x| x.0 > p.temps).count() as f64;
            proche(p.survie, reste / 8.0);
            if let Some((bas, _)) = p.bornes {
                let z = (bas.ln() / p.survie.ln()).ln() * p.survie.ln().abs() / calculs::z(0.95);
                proche(z * p.survie, (p.survie * (1.0 - p.survie) / 8.0).sqrt());
            }
        }
        // S = 4/8 après 3 : de 3 à 4.
        assert_eq!(c.mediane, Some(3.5));
        assert_eq!(c.a(9.0), Some((0.0, None)));
        assert_eq!(c.a(0.5), Some((1.0, None)));
    }

    /// Deux groupes : la forme générale redonne (O − E)²/V.
    #[test]
    fn log_rank_a_deux_groupes() {
        let a: Vec<Suivi> = vec![(6.0, true), (6.0, false), (7.0, true), (10.0, true), (11.0, false), (13.0, true)];
        let b: Vec<Suivi> = vec![(1.0, true), (2.0, true), (6.0, true), (8.0, true), (13.0, true), (15.0, false)];
        let r = log_rank(&[a.clone(), b.clone()]);
        proche(r.observes.iter().sum(), r.attendus.iter().sum());
        let (khi2, ddl, _) = r.test().unwrap();
        proche(khi2, (r.observes[0] - r.attendus[0]).powi(2) / r.variance[0][0]);
        assert_eq!(ddl, 1);
        // L'ordre des groupes ne compte pas, un groupe jamais suivi non plus.
        let s = log_rank(&[b, vec![(0.5, false)], a]).test().unwrap();
        proche(s.0, khi2);
        assert_eq!(s.1, 1);
    }

    /// Un seul groupe reste suivi : plus rien à comparer.
    #[test]
    fn rien_a_comparer() {
        assert_eq!(log_rank(&[vec![(1.0, false)], vec![(2.0, true), (3.0, true)]]).test(), None);
        let seul = kaplan_meier(&[(4.0, true)], 0.95);
        assert_eq!((seul.mediane, seul.mediane_basse, seul.mediane_haute), (Some(4.0), None, None));
    }
}
