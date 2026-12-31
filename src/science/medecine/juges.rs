//! Fiabilité des mesures : plusieurs juges (Fleiss, Krippendorff),
//! corrélation intraclasse, alpha de Cronbach. Nombres purs : les données
//! sont vérifiées dans `fiabilite.rs`.

use crate::maths::proba;

/// Quantile de la loi F.
fn f_quantile(p: f64, d1: f64, d2: f64) -> f64 {
    proba::quantile_numerique(&|x| proba::fisher_repartition(x, d1, d2), p, 0.0, 10.0)
}

// ─── Plusieurs juges, des catégories ─────────────────────────────────────

/// Un coefficient et son erreur-type.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Coefficient {
    pub valeur: f64,
    pub erreur: f64,
}

#[derive(Debug, PartialEq)]
pub struct Accord {
    pub observe: f64,
    pub hasard: f64,
    /// Part de chaque catégorie, chaque sujet comptant autant.
    pub parts: Vec<f64>,
    /// Absent si une seule catégorie est employée.
    pub kappa: Option<Coefficient>,
    pub alpha: Option<Coefficient>,
}

/// Kappa de Fleiss et alpha de Krippendorff, avec les variances de Gwet.
/// `n[i][j]` : avis pour le sujet i dans la catégorie j ; chaque sujet a au
/// moins un avis, et l'un d'eux au moins deux. `poids(j, l)` : symétrique,
/// 1 pour un accord complet.
pub fn accord(n: &[Vec<f64>], poids: &dyn Fn(usize, usize) -> f64) -> Accord {
    let q = n[0].len();
    let avis: Vec<f64> = n.iter().map(|l| l.iter().sum()).collect();
    // Accord de chaque sujet : Σ nⱼ (Σ poids × nₗ − 1), à diviser par les
    // paires d'avis possibles.
    let accords: Vec<f64> = n.iter().map(|l| (0..q).map(|j| l[j] * ((0..q).map(|m| poids(j, m) * l[m]).sum::<f64>() - 1.0)).sum()).collect();
    let doubles: Vec<usize> = (0..n.len()).filter(|i| avis[*i] >= 2.0).collect();
    let observe = doubles.iter().map(|&i| accords[i] / (avis[i] * (avis[i] - 1.0))).sum::<f64>() / doubles.len() as f64;
    let parts: Vec<f64> = (0..q).map(|j| n.iter().zip(&avis).map(|(l, r)| l[j] / r).sum::<f64>() / n.len() as f64).collect();
    let hasard = au_hasard(&parts, poids);
    let une_seule = |parts: &[f64]| parts.iter().filter(|p| **p > 0.0).count() < 2;

    let kappa = (!une_seule(&parts)).then(|| {
        let k = (observe - hasard) / (1.0 - hasard);
        let part = n.len() as f64 / doubles.len() as f64;
        let ecarts = (0..n.len()).map(|i| {
            let propre = if avis[i] >= 2.0 { part * (accords[i] / (avis[i] * (avis[i] - 1.0)) - hasard) / (1.0 - hasard) } else { 0.0 };
            propre - 2.0 * (1.0 - k) * (attendu(&n[i], &parts, poids) / avis[i] - hasard) / (1.0 - hasard) - k
        });
        Coefficient { valeur: k, erreur: erreur_type(ecarts) }
    });

    // Krippendorff : seuls comptent les sujets d'au moins deux avis, et le
    // hasard tient compte du nombre d'avis.
    let total: f64 = doubles.iter().map(|&i| avis[i]).sum();
    let moyenne = total / doubles.len() as f64;
    let parts_doubles: Vec<f64> = (0..q).map(|j| doubles.iter().map(|&i| n[i][j]).sum::<f64>() / total).collect();
    let alpha = (!une_seule(&parts_doubles)).then(|| {
        let e = 1.0 / total;
        let propres: Vec<f64> = doubles.iter().map(|&i| accords[i] / (moyenne * (avis[i] - 1.0))).collect();
        let pa = propres.iter().sum::<f64>() / doubles.len() as f64;
        let pe = au_hasard(&parts_doubles, poids);
        let a = ((1.0 - e) * pa + e - pe) / (1.0 - pe);
        let ecarts = doubles.iter().zip(&propres).map(|(&i, p)| {
            let ecart = (avis[i] - moyenne) / moyenne;
            let propre = ((1.0 - e) * (p - pa * ecart) + e - pe) / (1.0 - pe);
            propre - (1.0 - a) * (attendu(&n[i], &parts_doubles, poids) / moyenne - ecart - pe) / (1.0 - pe) - a
        });
        Coefficient { valeur: a, erreur: erreur_type(ecarts) }
    });
    Accord { observe, hasard, parts, kappa, alpha }
}

/// Accord attendu de deux avis tirés au hasard.
fn au_hasard(parts: &[f64], poids: &dyn Fn(usize, usize) -> f64) -> f64 {
    attendu(parts, parts, poids)
}

fn attendu(a: &[f64], b: &[f64], poids: &dyn Fn(usize, usize) -> f64) -> f64 {
    a.iter().enumerate().map(|(j, x)| x * b.iter().enumerate().map(|(l, y)| poids(j, l) * y).sum::<f64>()).sum()
}

/// Erreur-type de la moyenne d'écarts de somme nulle.
fn erreur_type(ecarts: impl Iterator<Item = f64>) -> f64 {
    let (n, s) = ecarts.fold((0.0, 0.0), |(n, s), e| (n + 1.0, s + e * e));
    (s / (n * (n - 1.0))).sqrt()
}

// ─── Corrélation intraclasse ─────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Modele {
    /// Deux facteurs, accord absolu : ICC(2,1) de Shrout et Fleiss.
    Accord,
    /// Deux facteurs, cohérence : ICC(3,1).
    Coherence,
    /// Un facteur, des juges différents pour chaque sujet : ICC(1,1).
    UnFacteur,
}

/// Carrés moyens d'un tableau complet, un sujet par ligne.
#[derive(Debug, PartialEq)]
pub struct Carres {
    n: f64,
    k: f64,
    sujets: f64,
    juges: f64,
    residu: f64,
    /// Entre les mesures d'un même sujet.
    dans: f64,
}

/// `bruit` : écart dû à l'arrondi des mesures, compté pour nul.
pub fn carres(x: &[Vec<f64>], bruit: f64) -> Carres {
    let (n, k) = (x.len() as f64, x[0].len() as f64);
    let lignes: Vec<f64> = x.iter().map(|l| l.iter().sum::<f64>() / k).collect();
    let colonnes: Vec<f64> = (0..x[0].len()).map(|j| x.iter().map(|l| l[j]).sum::<f64>() / n).collect();
    let g = lignes.iter().sum::<f64>() / n;
    let carre = |e: f64| if e.abs() <= bruit { 0.0 } else { e * e };
    let residu: f64 = x.iter().zip(&lignes).map(|(l, m)| l.iter().zip(&colonnes).map(|(v, c)| carre(v - m - c + g)).sum::<f64>()).sum();
    let dans: f64 = x.iter().zip(&lignes).map(|(l, m)| l.iter().map(|v| carre(v - m)).sum::<f64>()).sum();
    Carres {
        n,
        k,
        sujets: k * lignes.iter().map(|m| carre(m - g)).sum::<f64>() / (n - 1.0),
        juges: n * colonnes.iter().map(|c| carre(c - g)).sum::<f64>() / (k - 1.0),
        residu: residu / ((n - 1.0) * (k - 1.0)),
        dans: dans / (n * (k - 1.0)),
    }
}

#[derive(Debug, PartialEq)]
pub struct Icc {
    /// Un seul juge.
    pub un: f64,
    pub intervalle_un: Option<(f64, f64)>,
    /// Moyenne des k juges ; absente si toutes les moyennes sont égales.
    pub moyenne: Option<f64>,
    pub intervalle_moyenne: Option<(f64, f64)>,
}

impl Carres {
    /// Carré moyen des erreurs du modèle.
    fn erreur(&self, m: Modele) -> f64 {
        if m == Modele::UnFacteur { self.dans } else { self.residu }
    }

    /// Variance des juges, négative quand elle est plus petite que le bruit.
    pub fn variance_juges(&self) -> f64 {
        (self.juges - self.residu) / self.n
    }

    /// F des sujets, degrés de liberté et p ; `None` sans erreur de mesure.
    pub fn f(&self, m: Modele) -> Option<(f64, (f64, f64), f64)> {
        let e = self.erreur(m);
        let ddl = (self.n - 1.0, if m == Modele::UnFacteur { self.n * (self.k - 1.0) } else { (self.n - 1.0) * (self.k - 1.0) });
        (e > 0.0).then(|| (self.sujets / e, ddl, proba::fisher_survie(self.sujets / e, ddl.0, ddl.1)))
    }

    /// Erreur-type de mesure : écart type des mesures d'un même sujet.
    pub fn erreur_mesure(&self, m: Modele) -> f64 {
        match m {
            Modele::Accord => (self.variance_juges().max(0.0) + self.residu).sqrt(),
            _ => self.erreur(m).sqrt(),
        }
    }

    /// `None` si toutes les mesures sont égales.
    pub fn icc(&self, m: Modele, niveau: f64) -> Option<Icc> {
        let (n, k, s, e) = (self.n, self.k, self.sujets, self.erreur(m));
        let ecart = if m == Modele::Accord { (self.juges - e) / n } else { 0.0 };
        let bas = s + (k - 1.0) * e + k * ecart;
        if bas <= 0.0 {
            return None;
        }
        let un = (s - e) / bas;
        let moyenne = (s > 0.0 && s + ecart > 0.0).then(|| (s - e) / (s + ecart));
        let queue = (1.0 - niveau) / 2.0;
        let (mut intervalle_un, mut intervalle_moyenne) = (None, None);
        if let (Modele::Accord, true) = (m, e > 0.0) {
            // Degrés de liberté de Satterthwaite.
            let fj = self.juges / e;
            let a = n * (1.0 + (k - 1.0) * un) - k * un;
            let v = (k - 1.0) * (n - 1.0) * (k * un * fj + a).powi(2) / ((n - 1.0) * (k * un * fj).powi(2) + a * a);
            let (fb, fh) = (f_quantile(1.0 - queue, n - 1.0, v), f_quantile(1.0 - queue, v, n - 1.0));
            let reste = k * self.juges + (k * n - k - n) * e;
            let (b, h) = (n * (s - fb * e) / (fb * reste + n * s), n * (fh * s - e) / (reste + n * fh * s));
            intervalle_un = Some((b, h));
            let de_moyenne = |x: f64| k * x / (1.0 + (k - 1.0) * x);
            intervalle_moyenne = (moyenne.is_some() && 1.0 + (k - 1.0) * b > 0.0).then(|| (de_moyenne(b), de_moyenne(h)));
        } else if let Some((f, (d1, d2), _)) = self.f(m) {
            let (b, h) = (f / f_quantile(1.0 - queue, d1, d2), f * f_quantile(1.0 - queue, d2, d1));
            intervalle_un = Some(((b - 1.0) / (b + k - 1.0), (h - 1.0) / (h + k - 1.0)));
            intervalle_moyenne = moyenne.map(|_| (1.0 - 1.0 / b, 1.0 - 1.0 / h));
        }
        Some(Icc { un, intervalle_un, moyenne, intervalle_moyenne })
    }
}

// ─── Questionnaire ───────────────────────────────────────────────────────

/// Écarts à la moyenne, sans le bruit d'arrondi.
fn ecarts(v: &[f64], bruit: f64) -> Vec<f64> {
    let m = v.iter().sum::<f64>() / v.len() as f64;
    v.iter().map(|x| if (x - m).abs() <= bruit { 0.0 } else { x - m }).collect()
}

/// Alpha de Cronbach ; `questions[j][i]` : réponse de la personne i.
/// `None` si les totaux ne varient pas.
pub fn cronbach(questions: &[Vec<f64>], bruit: f64) -> Option<f64> {
    let k = questions.len() as f64;
    let carres = |v: &[f64]| ecarts(v, bruit).iter().map(|e| e * e).sum::<f64>();
    let total = carres(&totaux(questions));
    (total > 0.0).then(|| k / (k - 1.0) * (1.0 - questions.iter().map(|q| carres(q)).sum::<f64>() / total))
}

pub fn totaux(questions: &[Vec<f64>]) -> Vec<f64> {
    (0..questions[0].len()).map(|i| questions.iter().map(|q| q[i]).sum()).collect()
}

/// Intervalle de Feldt pour alpha, de `n` personnes et `k` questions.
pub fn intervalle_feldt(alpha: f64, n: f64, k: f64, niveau: f64) -> (f64, f64) {
    let queue = (1.0 - niveau) / 2.0;
    let (d1, d2) = (n - 1.0, (n - 1.0) * (k - 1.0));
    // Le petit quantile de F(d1, d2) est l'inverse du grand de F(d2, d1).
    (1.0 - (1.0 - alpha) * f_quantile(1.0 - queue, d1, d2), 1.0 - (1.0 - alpha) / f_quantile(1.0 - queue, d2, d1))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn proche(a: f64, b: f64, ecart: f64) {
        assert!((a - b).abs() <= ecart, "{a} au lieu de {b}");
    }

    /// Feldt, Woodruff et Salih : α 0.913, 873 personnes, 20 questions.
    #[test]
    fn feldt_publie() {
        let (b, h) = intervalle_feldt(0.913, 873.0, 20.0, 0.95);
        proche(b, 0.9044024, 5e-8);
        proche(h, 0.9211588, 5e-8);
    }

    /// Un tableau sans avis manquant : Krippendorff ne diffère de Fleiss que
    /// par 1/(nombre d'avis).
    #[test]
    fn krippendorff_et_fleiss() {
        let n = [[3.0, 0.0], [1.0, 2.0], [0.0, 3.0], [2.0, 1.0]].map(|l| l.to_vec());
        let r = accord(&n, &|i, j| f64::from(i == j));
        let (k, a) = (r.kappa.unwrap().valeur, r.alpha.unwrap().valeur);
        proche(a, k + (1.0 - k) / 12.0, 1e-14);
    }

    /// Avec deux juges, l'alpha de Cronbach est l'ICC de cohérence de la
    /// moyenne des colonnes, quel que soit le nombre de colonnes.
    #[test]
    fn cronbach_et_icc() {
        let x = [[9.0, 2.0, 5.0, 8.0], [6.0, 1.0, 3.0, 2.0], [8.0, 4.0, 6.0, 8.0], [7.0, 1.0, 2.0, 6.0], [10.0, 5.0, 6.0, 9.0], [6.0, 2.0, 4.0, 7.0]].map(|l| l.to_vec());
        let colonnes: Vec<Vec<f64>> = (0..4).map(|j| x.iter().map(|l| l[j]).collect()).collect();
        let icc = carres(&x, 0.0).icc(Modele::Coherence, 0.95).unwrap();
        proche(cronbach(&colonnes, 0.0).unwrap(), icc.moyenne.unwrap(), 1e-13);
        let (b, h) = intervalle_feldt(icc.moyenne.unwrap(), 6.0, 4.0, 0.95);
        proche(b, icc.intervalle_moyenne.unwrap().0, 1e-10);
        proche(h, icc.intervalle_moyenne.unwrap().1, 1e-10);
    }
}
