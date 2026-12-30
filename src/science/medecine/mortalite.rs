//! Table de mortalité abrégée (Chiang) et variance de l'espérance de vie.
//! Nombres purs : les données sont vérifiées dans `populations.rs`.

/// Une tranche d'âge de la table.
#[derive(Debug, Clone, Default)]
pub struct Ligne {
    /// Décès par personne-année.
    pub taux: f64,
    /// Probabilité de mourir dans la tranche.
    pub quotient: f64,
    /// Survivants au début de la tranche, sur 100 000 naissances.
    pub survivants: f64,
    pub deces: f64,
    /// Années vécues dans la tranche par ces 100 000 personnes.
    pub annees: f64,
    /// Années restant à vivre en moyenne, et erreur type ; `None` si
    /// personne n'atteint la tranche.
    pub esperance: Option<(f64, f64)>,
}

pub const NAISSANCES: f64 = 100_000.0;

/// `ages` : début de chaque tranche, la dernière étant ouverte ; `fractions` :
/// part de la tranche vécue en moyenne par ceux qui y meurent (la dernière
/// n'est pas lue). Il faut au moins un décès dans la dernière tranche.
pub fn table(ages: &[f64], deces: &[f64], temps: &[f64], fractions: &[f64]) -> Vec<Ligne> {
    let k = ages.len();
    let mut lignes = vec![Ligne::default(); k];
    let mut survivants = NAISSANCES;
    for i in 0..k {
        let taux = deces[i] / temps[i];
        let (quotient, annees);
        if i + 1 == k {
            (quotient, annees) = (1.0, survivants / taux);
        } else {
            let n = ages[i + 1] - ages[i];
            quotient = (n * taux / (1.0 + n * (1.0 - fractions[i]) * taux)).min(1.0);
            annees = n * survivants * (1.0 - quotient + fractions[i] * quotient);
        }
        lignes[i] = Ligne { taux, quotient, survivants, deces: survivants * quotient, annees, esperance: None };
        survivants *= 1.0 - quotient;
    }
    // Du plus vieux au plus jeune : années qui restent à vivre, et variance de
    // Chiang ; pour la tranche ouverte, celle de Silcocks et al. (2001).
    let (mut reste, mut variance) = (0.0, 0.0);
    let mut suivante = 0.0;
    for i in (0..k).rev() {
        let l = &mut lignes[i];
        reste += l.annees;
        if l.survivants == 0.0 {
            continue;
        }
        if i + 1 == k {
            variance = l.survivants * l.survivants / (deces[i] * l.taux * l.taux);
        } else if deces[i] > 0.0 {
            let n = ages[i + 1] - ages[i];
            let v = l.quotient * l.quotient * (1.0 - l.quotient) / deces[i];
            variance += v * (l.survivants * ((1.0 - fractions[i]) * n + suivante)).powi(2);
        }
        suivante = reste / l.survivants;
        l.esperance = Some((suivante, variance.sqrt() / l.survivants));
    }
    lignes
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Essai du paquet R PHEindicatormethods (Santé publique d'Angleterre) ;
    /// il arrondit le quantile à 1.96.
    #[test]
    fn exemple_publie() {
        let ages: Vec<f64> = [0.0, 1.0].into_iter().chain((1..19).map(|i| 5.0 * i as f64)).collect();
        let temps = [7060.0, 35059.0, 46974.0, 48489.0, 43219.0, 38561.0, 46009.0, 57208.0, 61435.0, 55601.0, 50209.0, 56416.0, 46411.0, 39820.0, 37978.0, 37039.0, 33288.0, 23306.0, 11936.0, 11936.0];
        let deces = [17.0, 9.0, 4.0, 8.0, 20.0, 15.0, 24.0, 33.0, 50.0, 71.0, 100.0, 163.0, 263.0, 304.0, 536.0, 872.0, 1390.0, 1605.0, 1936.0, 1937.0];
        let mut fractions = [0.5; 20];
        fractions[0] = 0.1;
        let t = table(&ages, &deces, &temps, &fractions);
        for (i, e, bas) in [(0, 80.16960813, 79.88268548), (1, 79.36245674, 79.0898816), (12, 27.26027992, 27.04337271), (18, 6.163942934, 5.978358351), (19, 6.16210635, 5.887683386)] {
            let (v, s) = t[i].esperance.unwrap();
            assert!((v - e).abs() < 1e-7, "{i} : {v}");
            assert!((v - 1.96 * s - bas).abs() < 1e-7, "{i} : {}", v - 1.96 * s);
        }
        assert!((t.iter().map(|l| l.deces).sum::<f64>() - NAISSANCES).abs() < 1e-6);
    }

    /// Un taux de décès constant m donne une espérance de 1/m à tout âge.
    #[test]
    fn taux_constant() {
        let ages: Vec<f64> = (0..200).map(|i| i as f64 / 10.0).collect();
        let t = table(&ages, &vec![100.0; 200], &vec![1000.0; 200], &vec![0.5; 200]);
        for l in &t {
            assert!((l.esperance.unwrap().0 - 10.0).abs() < 1e-3);
        }
    }
}
