//! Biais de publication : régression d'Egger, rang de Begg, études ajoutées
//! par symétrie. Nombres purs : les données sont vérifiées dans
//! `publication.rs`.

use super::liens::{self, Lien};
use super::modeles::{synthese, Synthese};
use crate::science::grandeur::arrondi_sig;

/// Effet d'une étude et son erreur-type.
type Etude = (f64, f64);

/// Régression de l'effet sur l'erreur-type, avec les poids 1/s².
pub struct Regression {
    /// Pente et son erreur-type : 0 si l'entonnoir est symétrique.
    pub biais: (f64, f64),
    /// Effet d'une étude sans erreur, et son erreur-type.
    pub limite: (f64, f64),
    pub ddl: f64,
}

#[derive(Debug, PartialEq)]
pub enum Impossible {
    /// Toutes les études ont la même erreur-type.
    MemeTaille,
    /// Les effets suivent exactement une droite.
    SansDispersion,
}

/// Toutes les erreurs-types sont égales.
pub fn meme_taille(etudes: &[Etude]) -> bool {
    etudes.iter().all(|e| (e.1 / etudes[0].1 - 1.0).abs() < 1e-9)
}

/// Egger et al. (1997) : l'effet divisé par son erreur-type, contre
/// l'inverse de cette erreur-type. Au moins trois études.
pub fn egger(etudes: &[Etude]) -> Result<Regression, Impossible> {
    if meme_taille(etudes) {
        return Err(Impossible::MemeTaille);
    }
    // Compter depuis le premier effet ne change que la limite.
    let origine = etudes[0].0;
    let n = etudes.len() as f64;
    let points: Vec<(f64, f64)> = etudes.iter().map(|(y, s)| (1.0 / s, (y - origine) / s)).collect();
    let (mx, mz) = points.iter().fold((0.0, 0.0), |m, p| (m.0 + p.0 / n, m.1 + p.1 / n));
    let sxx: f64 = points.iter().map(|p| (p.0 - mx).powi(2)).sum();
    let pente = points.iter().map(|p| (p.0 - mx) * (p.1 - mz)).sum::<f64>() / sxx;
    let biais = mz - pente * mx;
    let reste: f64 = points.iter().map(|p| (p.1 - biais - pente * p.0).powi(2)).sum();
    let taille: f64 = points.iter().map(|p| p.1 * p.1).sum();
    if reste <= 1e-22 * taille {
        return Err(Impossible::SansDispersion);
    }
    let variance = reste / (n - 2.0);
    Ok(Regression {
        biais: (biais, (variance * (1.0 / n + mx * mx / sxx)).sqrt()),
        limite: (origine + pente, (variance / sxx).sqrt()),
        ddl: n - 2.0,
    })
}

/// Begg et Mazumdar (1994) : tau de Kendall entre l'effet, une fois réduit,
/// et sa variance.
pub fn begg(etudes: &[Etude]) -> Option<Lien> {
    let moyen = synthese(etudes).fixe.0;
    let poids: Vec<f64> = etudes.iter().map(|e| e.1.powi(-2)).collect();
    let total: f64 = poids.iter().sum();
    let taille = etudes.iter().map(|e| e.0.abs()).fold(0.0, f64::max);
    let reduits: Vec<f64> = etudes.iter().enumerate().map(|(i, (y, _))| {
        let ecart = y - moyen;
        if ecart.abs() <= 1e-12 * taille {
            return 0.0;
        }
        // Variance de l'écart : 1/w − 1/Σw, sans perdre de chiffres.
        let autres: f64 = poids.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, w)| w).sum();
        arrondi_sig(ecart / (autres / (poids[i] * total)).sqrt(), 12)
    }).collect();
    // Deux intervalles de même largeur donnent la même variance à un
    // arrondi près.
    let variances: Vec<f64> = etudes.iter().map(|e| arrondi_sig(e.1 * e.1, 12)).collect();
    liens::kendall(&reduits, &variances)
}

/// Pente de l'effet selon l'erreur-type ; l'effet varie d'une étude à
/// l'autre (méthode des moments), sauf avec un effet fixe.
fn pente(etudes: &[Etude], fixe: bool) -> f64 {
    let origine = etudes[0].0;
    let ajuster = |tau2: f64| {
        let w: Vec<f64> = etudes.iter().map(|e| 1.0 / (e.1 * e.1 + tau2)).collect();
        let total: f64 = w.iter().sum();
        let moyenne = |f: &dyn Fn(&Etude) -> f64| w.iter().zip(etudes).map(|(w, e)| w * f(e)).sum::<f64>() / total;
        let (ms, my) = (moyenne(&|e| e.1), moyenne(&|e| e.0 - origine));
        let sxx: f64 = w.iter().zip(etudes).map(|(w, e)| w * (e.1 - ms).powi(2)).sum();
        let b = w.iter().zip(etudes).map(|(w, e)| w * (e.1 - ms) * (e.0 - origine - my)).sum::<f64>() / sxx;
        let q: f64 = w.iter().zip(etudes).map(|(w, e)| w * (e.0 - origine - my - b * (e.1 - ms)).powi(2)).sum();
        let trace = total - w.iter().zip(etudes).map(|(w, e)| w * w * (1.0 / total + (e.1 - ms).powi(2) / sxx)).sum::<f64>();
        (b, q, trace)
    };
    let (b, q, trace) = ajuster(0.0);
    if fixe { b } else { ajuster(((q - (etudes.len() as f64 - 2.0)) / trace).max(0.0)).0 }
}

/// Études ajoutées pour rendre l'entonnoir symétrique.
pub struct Complement {
    /// Il manque des études à gauche (petits effets), ou à droite.
    pub gauche: bool,
    pub ajoutees: Vec<Etude>,
    /// Effet moyen de toutes les études, et son erreur-type.
    pub effet: (f64, f64),
}

fn moyen(s: &Synthese, fixe: bool) -> (f64, f64) {
    if fixe { s.fixe } else { s.aleatoire }
}

/// Duval et Tweedie (2000), estimateur L0. `gauche` : le côté où chercher ;
/// sinon celui que la pente désigne. `None` si le calcul ne se stabilise
/// pas.
pub fn completer(etudes: &[Etude], fixe: bool, gauche: Option<bool>) -> Option<Complement> {
    let gauche = gauche.unwrap_or_else(|| pente(etudes, fixe) >= 0.0);
    let sens = if gauche { 1.0 } else { -1.0 };
    // Il manque toujours des études à gauche de celles-ci.
    let origine = etudes[0].0;
    let mut e: Vec<Etude> = etudes.iter().map(|(y, s)| (sens * (y - origine), *s)).collect();
    e.sort_by(|a, b| a.0.total_cmp(&b.0));
    let k = e.len();
    let n = k as f64;
    // Deux écarts égaux à un arrondi près ont le même rang.
    let grain = 1e-12 * (e[k - 1].0 - e[0].0).max(f64::MIN_POSITIVE);
    let mut manquantes = 0;
    for _ in 0..100 {
        let centre = moyen(&synthese(&e[..k - manquantes]), fixe).0;
        let mut ecarts: Vec<f64> = e.iter().map(|x| ((x.0 - centre) / grain).round()).collect();
        ecarts.sort_by(|a, b| a.abs().total_cmp(&b.abs()));
        let rangs: f64 = ecarts.iter().enumerate().filter(|(_, c)| **c > 0.0).map(|(i, _)| i as f64 + 1.0).sum();
        let estimees = ((4.0 * rangs - n * (n + 1.0)) / (2.0 * n - 1.0)).round().max(0.0) as usize;
        if estimees == manquantes {
            let ajoutees: Vec<Etude> = e[k - manquantes..].iter().map(|(y, s)| (origine + sens * (2.0 * centre - y), *s)).collect();
            let toutes: Vec<Etude> = etudes.iter().chain(&ajoutees).copied().collect();
            return Some(Complement { gauche, effet: moyen(&synthese(&toutes), fixe), ajoutees });
        }
        manquantes = estimees;
    }
    None
}
