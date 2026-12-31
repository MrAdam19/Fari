//! Calculs des régressions à plusieurs facteurs : moindres carrés, et cas
//! comptés (Poisson).

use super::modeles::{cholesky, produit, reduire, resoudre, sommet, symetriser, Echec, Modele, Point, Sommet};
use crate::maths::fonctions::lgamma;

/// Mesure expliquée par plusieurs facteurs ; la constante d'abord.
#[derive(Debug)]
pub struct Lineaire {
    pub coefficients: Vec<f64>,
    pub erreurs: Vec<f64>,
    pub calculees: Vec<f64>,
    pub residus: Vec<f64>,
    /// Écart type des résidus.
    pub ecart: f64,
    /// Sujets moins coefficients.
    pub ddl: f64,
    pub r2: f64,
    /// Par combien les autres facteurs multiplient la variance de chacun.
    pub inflation: Vec<f64>,
    /// Distance de Cook de chaque sujet ; `None` s'il décide seul d'un
    /// coefficient.
    pub influences: Vec<Option<f64>>,
}

/// Moindres carrés. `y` n'est pas constant, et il y a plus de sujets que de
/// coefficients.
pub fn lineaire(facteurs: &[Vec<f64>], y: &[f64]) -> Result<Lineaire, Echec> {
    let r = reduire(facteurs)?;
    let (n, p) = (y.len() as f64, facteurs.len());
    let approchee = y.iter().sum::<f64>() / n;
    let moyenne = approchee + y.iter().map(|v| v - approchee).sum::<f64>() / n;
    let centres: Vec<f64> = y.iter().map(|v| v - moyenne).collect();
    let correlations: Vec<Vec<f64>> = r.z.iter().map(|a| r.z.iter().map(|b| produit(a, b) / n).collect()).collect();
    let l = cholesky(&correlations, 0.0).map_err(Echec::Lie)?;
    let reste = |b: &[f64]| -> Vec<f64> { centres.iter().enumerate().map(|(i, c)| c - r.z.iter().zip(b).map(|(z, b)| z[i] * b).sum::<f64>()).collect() };
    let mut b = vec![0.0; p];
    let mut residus = centres.clone();
    // Les tours suivants effacent l'arrondi du premier.
    for _ in 0..3 {
        let pente: Vec<f64> = r.z.iter().map(|z| produit(z, &residus) / n).collect();
        b.iter_mut().zip(resoudre(&l, &pente)).for_each(|(b, pas)| *b += pas);
        residus = reste(&b);
    }
    let grand = y.iter().fold(0.0_f64, |m, v| m.max(v.abs()));
    // Sous l'arrondi des mesures elles-mêmes, un effet est nul.
    if b.iter().any(|b| b.abs() <= 1e-15 * grand) {
        b.iter_mut().filter(|b| b.abs() <= 1e-15 * grand).for_each(|b| *b = 0.0);
        residus = reste(&b);
    }
    if residus.iter().all(|e| e.abs() <= 1e-13 * grand * (p + 1) as f64) {
        residus.iter_mut().for_each(|e| *e = 0.0);
    }
    let ddl = n - p as f64 - 1.0;
    let (sse, sst) = (produit(&residus, &residus), produit(&centres, &centres));
    let variance = sse / ddl;
    let inverse: Vec<Vec<f64>> = (0..p).map(|j| resoudre(&l, &(0..p).map(|k| f64::from(u8::from(j == k))).collect::<Vec<_>>())).collect();
    // Covariance de (moyenne, b), sur les facteurs centrés et réduits.
    let mut covariance = vec![vec![0.0; p + 1]; p + 1];
    covariance[0][0] = variance / n;
    for j in 0..p {
        for k in 0..p {
            covariance[j + 1][k + 1] = variance * inverse[j][k] / n;
        }
    }
    let influences = residus.iter().enumerate().map(|(i, e)| {
        let ligne: Vec<f64> = r.z.iter().map(|z| z[i]).collect();
        let levier = (1.0 + inverse.iter().zip(&ligne).map(|(v, x)| x * produit(v, &ligne)).sum::<f64>()) / n;
        (levier < 1.0 - 1e-10 && variance > 0.0).then(|| e * e * levier / ((p + 1) as f64 * variance * (1.0 - levier).powi(2)))
    }).collect();
    let calculees = y.iter().zip(&residus).map(|(y, e)| y - e).collect();
    let tous: Vec<f64> = std::iter::once(moyenne).chain(b).collect();
    let (coefficients, erreurs) = r.retour(&tous, &covariance);
    Ok(Lineaire { coefficients, erreurs, calculees, residus, ecart: variance.sqrt(), ddl, r2: (1.0 - sse / sst).max(0.0), inflation: (0..p).map(|j| inverse[j][j]).collect(), influences })
}

/// Nombre de cas expliqué par plusieurs facteurs.
#[derive(Debug)]
pub struct Cas {
    pub modele: Modele,
    pub attendus: Vec<f64>,
    pub deviance: f64,
    /// Σ (cas − attendus)² / attendus.
    pub pearson: f64,
}

/// Régression de Poisson : `cas` entiers, au moins un ; `exposition`
/// positive.
pub fn poisson(facteurs: &[Vec<f64>], cas: &[f64], exposition: &[f64]) -> Result<Cas, Echec> {
    let r = reduire(facteurs)?;
    let p = facteurs.len() + 1;
    let (total, suivi) = (cas.iter().sum::<f64>(), exposition.iter().sum::<f64>());
    // Le taux moyen est mis à part : les expositions deviennent les cas
    // attendus sans aucun facteur.
    let sans: Vec<f64> = exposition.iter().map(|e| e / suivi * total).collect();
    let fixe: f64 = cas.iter().map(|c| lgamma(c + 1.0)).sum();
    let ligne = |i: usize| std::iter::once(1.0).chain(r.z.iter().map(move |z| z[i])).collect::<Vec<f64>>();
    let vraisemblance = |b: &[f64]| {
        let mut ici = Point::nul(p);
        ici.ln = -fixe;
        for (i, (c, s)) in cas.iter().zip(&sans).enumerate() {
            let x = ligne(i);
            let score = produit(&x, b);
            let attendus = s * score.exp();
            ici.ln += c * (s.ln() + score) - attendus;
            for j in 0..p {
                ici.pente[j] += (c - attendus) * x[j];
                for k in 0..=j {
                    ici.info[j][k] += attendus * x[j] * x[k];
                }
            }
        }
        symetriser(&mut ici.info);
        ici
    };
    let nul = vraisemblance(&vec![0.0; p]).ln;
    let Sommet { b, ln, covariance } = sommet(vec![0.0; p], &vraisemblance)?;
    let attendus: Vec<f64> = sans.iter().enumerate().map(|(i, s)| s * produit(&ligne(i), &b).exp()).collect();
    let (mut coefficients, erreurs) = r.retour(&b, &covariance);
    coefficients[0] += (total / suivi).ln();
    let deviance = 2.0 * cas.iter().zip(&attendus).map(|(c, m)| if *c > 0.0 { c * (c / m).ln() - (c - m) } else { *m }).sum::<f64>();
    let pearson = cas.iter().zip(&attendus).map(|(c, m)| (c - m).powi(2) / m).sum();
    Ok(Cas { modele: Modele { coefficients, erreurs, ln: (ln, nul) }, attendus, deviance: deviance.max(0.0), pearson })
}
