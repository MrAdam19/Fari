//! Comparer des groupes : tests de Fisher et du khi-deux, tests des rangs,
//! analyse de variance. Nombres purs : les données sont vérifiées dans
//! `groupes.rs`.

use super::calculs;
use super::mesures::rangs;
use crate::maths::fonctions::erfc;
use crate::maths::proba;
use crate::science::donnees::signal::moyenne;

// ─── Tableaux d'effectifs ────────────────────────────────────────────────

/// Test exact de Fisher, à totaux de lignes et de colonnes fixés.
#[derive(Debug, PartialEq)]
pub struct Fisher {
    /// Probabilité des tableaux au plus aussi probables que l'observé.
    pub p: f64,
    /// La même, les tableaux aussi probables que l'observé comptant pour
    /// moitié (« mi-p », Lydersen, Fagerland et Laake, 2009).
    pub p_mi: f64,
    /// Tableau 2 × 2 seulement : première case aussi petite ou plus petite,
    /// puis aussi grande ou plus grande.
    pub cotes: Option<(f64, f64)>,
}

/// Deux probabilités sont égales à ce rapport près, comme dans R.
const EGALES: f64 = 1.0 + 1e-7;

/// Poids, relatif au plus grand, sous lequel un tableau ne change plus aucune
/// somme. Bien au-dessus du plus petit nombre flottant : multiplié par 0.999,
/// celui-ci reste le même, et le parcours ne finirait pas.
const NEGLIGEABLE: f64 = 1e-300;

/// Tableau 2 × 2. Les probabilités hypergéométriques sont calculées de
/// proche en proche depuis la plus grande : pas de factorielle, donc pas de
/// perte de précision ni de limite d'effectif.
pub fn fisher_2x2(t: [[f64; 2]; 2]) -> Fisher {
    let [[a, b], [c, d]] = t;
    let (ligne, colonne) = (a + b, a + c);
    let reste = c + d - colonne;
    let (min, max) = ((-reste).max(0.0), ligne.min(colonne));
    // P(x + 1)/P(x)
    let suivant = |x: f64| (ligne - x) * (colonne - x) / ((x + 1.0) * (reste + x + 1.0));
    let mode = ((ligne + 1.0) * (colonne + 1.0) / (ligne + c + d + 2.0)).floor().clamp(min, max);
    // Poids relatifs au mode.
    let (mut avant, mut apres) = (Vec::new(), vec![1.0]);
    let (mut x, mut poids) = (mode, 1.0);
    while x < max && poids > NEGLIGEABLE {
        poids *= suivant(x);
        x += 1.0;
        apres.push(poids);
    }
    (x, poids) = (mode, 1.0);
    while x > min && poids > NEGLIGEABLE {
        x -= 1.0;
        poids /= suivant(x);
        avant.push(poids);
    }
    let premier = x;
    let tous: Vec<f64> = avant.into_iter().rev().chain(apres).collect();
    let total: f64 = tous.iter().sum();
    let rang = a - premier;
    let observe = if rang >= 0.0 { tous.get(rang as usize).copied().unwrap_or(0.0) } else { 0.0 };
    let (mut moins, mut autant, mut bas, mut haut) = (0.0, 0.0, 0.0, 0.0);
    for (i, p) in tous.iter().enumerate() {
        if *p * EGALES < observe { moins += p } else if *p <= observe * EGALES { autant += p }
        if i as f64 <= rang { bas += p }
        if i as f64 >= rang { haut += p }
    }
    let part = |x: f64| (x / total).min(1.0);
    Fisher { p: part(moins + autant), p_mi: part(moins + autant / 2.0), cotes: Some((part(bas), part(haut))) }
}

/// Nombre de cases remplies au plus avant de renoncer au calcul exact.
const CASES_MAX: u64 = 60_000_000;
/// Effectif au plus d'un tableau plus grand que 2 × 2.
const EFFECTIF_MAX: f64 = 100_000.0;

/// Tableau de toute taille (Freeman et Halton, 1951), en parcourant tous les
/// tableaux de mêmes totaux. `None` s'il y en a trop.
pub fn fisher(t: &[Vec<f64>]) -> Option<Fisher> {
    if let [l1, l2] = t {
        if let ([a, b], [c, d]) = (&l1[..], &l2[..]) {
            return Some(fisher_2x2([[*a, *b], [*c, *d]]));
        }
    }
    let n: f64 = t.iter().flatten().sum();
    if n > EFFECTIF_MAX {
        return None;
    }
    // Moins de lignes que de colonnes : moins de cases à essayer.
    let colonnes = t[0].len();
    let t: Vec<Vec<usize>> = if t.len() <= colonnes {
        t.iter().map(|l| l.iter().map(|x| *x as usize).collect()).collect()
    } else {
        (0..colonnes).map(|j| t.iter().map(|l| l[j] as usize).collect()).collect()
    };
    let mut ln_factorielle = vec![0.0; n as usize + 1];
    for i in 2..ln_factorielle.len() {
        ln_factorielle[i] = ln_factorielle[i - 1] + (i as f64).ln();
    }
    let f = |x: usize| ln_factorielle[x];
    let lignes: Vec<usize> = t.iter().map(|l| l.iter().sum()).collect();
    let totaux: Vec<usize> = (0..t[0].len()).map(|j| t.iter().map(|l| l[j]).sum()).collect();
    let commun: f64 = lignes.iter().chain(&totaux).map(|x| f(*x)).sum::<f64>() - f(n as usize);
    let ln_observe = commun - t.iter().flatten().map(|x| f(*x)).sum::<f64>();
    let mut p = Parcours { ln_factorielle: &ln_factorielle, totaux: &totaux, observe: ln_observe.exp(), moins: 0.0, autant: 0.0, cases: 0 };
    p.colonne(0, &mut lignes.clone(), commun).then(|| {
        let part = |x: f64| x.min(1.0);
        Fisher { p: part(p.moins + p.autant), p_mi: part(p.moins + p.autant / 2.0), cotes: None }
    })
}

struct Parcours<'a> {
    ln_factorielle: &'a [f64],
    totaux: &'a [usize],
    observe: f64,
    moins: f64,
    autant: f64,
    cases: u64,
}

impl Parcours<'_> {
    /// Remplit la colonne `j` de toutes les façons, puis les suivantes ;
    /// `libres` : ce qui reste à placer dans chaque ligne. `false` s'il y a
    /// trop de tableaux.
    fn colonne(&mut self, j: usize, libres: &mut Vec<usize>, ln_p: f64) -> bool {
        if j + 1 == self.totaux.len() {
            self.cases += libres.len() as u64;
            let p = (ln_p - libres.iter().map(|x| self.ln_factorielle[*x]).sum::<f64>()).exp();
            if p * EGALES < self.observe { self.moins += p } else if p <= self.observe * EGALES { self.autant += p }
            return self.cases < CASES_MAX;
        }
        self.case(j, 0, self.totaux[j], libres, ln_p)
    }

    fn case(&mut self, j: usize, i: usize, a_placer: usize, libres: &mut Vec<usize>, ln_p: f64) -> bool {
        self.cases += 1;
        if self.cases >= CASES_MAX {
            return false;
        }
        if i + 1 == libres.len() {
            if a_placer > libres[i] {
                return true;
            }
            libres[i] -= a_placer;
            let suite = self.colonne(j + 1, libres, ln_p - self.ln_factorielle[a_placer]);
            libres[i] += a_placer;
            return suite;
        }
        let place_apres: usize = libres[i + 1..].iter().sum();
        for x in a_placer.saturating_sub(place_apres)..=a_placer.min(libres[i]) {
            libres[i] -= x;
            let suite = self.case(j, i + 1, a_placer - x, libres, ln_p - self.ln_factorielle[x]);
            libres[i] += x;
            if !suite {
                return false;
            }
        }
        true
    }
}

/// Khi-deux d'indépendance de Pearson, sans correction de continuité.
#[derive(Debug, PartialEq)]
pub struct Khi2 {
    pub khi2: f64,
    pub ddl: f64,
    pub p: f64,
    /// V de Cramér : de 0 (aucune liaison) à 1.
    pub v: f64,
    pub attendus: Vec<Vec<f64>>,
}

/// Aucune ligne ni colonne vide.
pub fn khi2(t: &[Vec<f64>]) -> Khi2 {
    let (l, c) = (t.len(), t[0].len());
    let n: f64 = t.iter().flatten().sum();
    let lignes: Vec<f64> = t.iter().map(|l| l.iter().sum()).collect();
    let colonnes: Vec<f64> = (0..c).map(|j| t.iter().map(|l| l[j]).sum()).collect();
    let attendus: Vec<Vec<f64>> = lignes.iter().map(|x| colonnes.iter().map(|y| x * y / n).collect()).collect();
    let khi2: f64 = t.iter().flatten().zip(attendus.iter().flatten()).map(|(o, a)| (o - a) * (o - a) / a).sum();
    let ddl = ((l - 1) * (c - 1)) as f64;
    let v = (khi2 / (n * (l.min(c) - 1) as f64)).sqrt().min(1.0);
    Khi2 { khi2, ddl, p: proba::khi2_survie(khi2, ddl), v, attendus }
}

// ─── Tests des rangs ─────────────────────────────────────────────────────

/// Mesures au plus pour la loi exacte des rangs de deux groupes, et paires
/// au plus pour celle des rangs signés. Au-delà, loi normale.
pub const EXACT_DEUX_GROUPES: usize = 100;
pub const EXACT_PAIRES: usize = 200;

/// Rangs doublés : entiers même avec des ex æquo (3.5 → 7).
fn doubles(r: &[f64]) -> Vec<usize> {
    r.iter().map(|x| (2.0 * x).round() as usize).collect()
}

/// Loi de la somme de `m` des `poids`, tous les choix étant équiprobables :
/// `loi[s]` = probabilité que la somme vaille `s`.
fn loi_choix(poids: &[usize], m: usize) -> Vec<f64> {
    let max: usize = poids.iter().sum();
    let mut n = vec![vec![0.0_f64; max + 1]; m + 1];
    n[0][0] = 1.0;
    for (vus, p) in poids.iter().enumerate() {
        for k in (1..=m.min(vus + 1)).rev() {
            let (bas, haut) = n.split_at_mut(k);
            for s in *p..=max {
                haut[0][s] += bas[k - 1][s - p];
            }
        }
    }
    normer(n.swap_remove(m))
}

/// Loi de la somme des `poids` pris ou non, à pile ou face.
fn loi_signes(poids: &[usize]) -> Vec<f64> {
    let max: usize = poids.iter().sum();
    let mut n = vec![0.0; max + 1];
    n[0] = 1.0;
    let mut haut = 0;
    for p in poids {
        haut += p;
        for s in (0..=haut).rev() {
            n[s] = (n[s] + if s >= *p { n[s - p] } else { 0.0 }) / 2.0;
        }
    }
    n
}

fn normer(v: Vec<f64>) -> Vec<f64> {
    let total: f64 = v.iter().sum();
    v.into_iter().map(|x| x / total).collect()
}

/// Deux fois la plus petite des probabilités « au plus » et « au moins ».
fn bilaterale(loi: &[f64], observe: usize) -> f64 {
    let bas: f64 = loi[..=observe].iter().sum();
    let haut: f64 = loi[observe..].iter().sum();
    (2.0 * bas.min(haut)).min(1.0)
}

/// Combien de valeurs ordonnées laisser de chaque côté : le plus grand k tel
/// que P(statistique ≤ k − 1) ≤ α/2 (Bauer, 1972).
fn bornes_exactes(loi: &[f64], alpha: f64) -> usize {
    let mut cumul = 0.0;
    loi.iter().take_while(|p| { cumul += **p; cumul <= alpha / 2.0 * (1.0 + 1e-9) }).count()
}

fn p_normale(ecart: f64, variance: f64) -> f64 {
    erfc(ecart.abs() / (2.0 * variance).sqrt())
}

/// Résultat d'un test des rangs, avec le décalage de Hodges et Lehmann.
#[derive(Debug, PartialEq)]
pub struct Rangs {
    /// U du premier groupe, ou somme des rangs des différences positives.
    pub statistique: f64,
    /// Somme des rangs des différences négatives (test apparié seulement).
    pub autre: f64,
    /// Absente quand toutes les valeurs sont égales.
    pub p: Option<f64>,
    pub exacte: bool,
    pub decalage: f64,
    /// Absent quand il y a trop peu de mesures pour le niveau demandé.
    pub intervalle: Option<(f64, f64)>,
}

/// Test de Mann et Whitney (1947) : U = nombre de paires (x, y) où x > y,
/// une égalité comptant pour ½. Loi exacte des rangs observés, ex æquo
/// compris ; loi normale au-delà de `EXACT_DEUX_GROUPES` mesures, avec la
/// variance des rangs observés, sans correction de continuité.
pub fn mann_whitney(x: &[f64], y: &[f64], niveau: f64) -> Rangs {
    let (m, n) = (x.len(), y.len());
    let (mf, nf) = (m as f64, n as f64);
    let total = m + n;
    let r = rangs(&x.iter().chain(y).copied().collect::<Vec<f64>>());
    let somme: f64 = r[..m].iter().sum();
    let u = somme - mf * (mf + 1.0) / 2.0;
    let exacte = total <= EXACT_DEUX_GROUPES;
    let centre = (total as f64 + 1.0) / 2.0;
    let carres: f64 = r.iter().map(|r| (r - centre).powi(2)).sum();
    let p = (carres > 0.0).then(|| if exacte {
        let poids = doubles(&r);
        let observe = poids[..m].iter().sum();
        bilaterale(&loi_choix(&poids, m), observe)
    } else {
        p_normale(u - mf * nf / 2.0, mf * nf * carres / (total as f64 * (total as f64 - 1.0)))
    });
    let alpha = 1.0 - niveau;
    let k = if exacte {
        // Sans ex æquo, la loi de U commence à la plus petite somme.
        let loi = loi_choix(&(1..=total).collect::<Vec<usize>>(), m);
        bornes_exactes(&loi[m * (m + 1) / 2..], alpha)
    } else {
        bornes_normales(mf * nf / 2.0, mf * nf * (total as f64 + 1.0) / 12.0, niveau)
    };
    let (mut x, mut y) = (x.to_vec(), y.to_vec());
    x.sort_by(f64::total_cmp);
    y.sort_by(f64::total_cmp);
    let compte = |limite: f64| {
        let mut j = n;
        x.iter().map(|a| {
            while j > 0 && a - y[n - j] > limite { j -= 1 }
            j
        }).sum()
    };
    let etendue = (x[0] - y[n - 1], x[m - 1] - y[0]);
    let (decalage, intervalle) = hodges_lehmann(&compte, m * n, etendue, k);
    Rangs { statistique: u, autre: mf * nf - u, p, exacte, decalage, intervalle }
}

/// Test des rangs signés de Wilcoxon (1945). `differences` : arrondies, pour
/// que deux différences égales le soient vraiment. `garder_zeros` : les
/// différences nulles comptent dans les rangs, sans signe (Pratt, 1959) ;
/// sinon elles sont écartées avant (Wilcoxon).
pub fn wilcoxon(differences: &[f64], garder_zeros: bool, niveau: f64) -> Rangs {
    let retenues: Vec<f64> = differences.iter().copied().filter(|d| garder_zeros || *d != 0.0).collect();
    let tous = rangs(&retenues.iter().map(|d| d.abs()).collect::<Vec<f64>>());
    let signes: Vec<(f64, f64)> = retenues.into_iter().zip(tous).filter(|(d, _)| *d != 0.0).collect();
    let positifs: f64 = signes.iter().filter(|(d, _)| *d > 0.0).map(|(_, r)| r).fold(0.0, |s, r| s + r);
    let negatifs: f64 = signes.iter().filter(|(d, _)| *d < 0.0).map(|(_, r)| r).fold(0.0, |s, r| s + r);
    let n = differences.len();
    let exacte = n <= EXACT_PAIRES;
    let r: Vec<f64> = signes.iter().map(|(_, r)| *r).collect();
    let p = (!r.is_empty()).then(|| if exacte {
        bilaterale(&loi_signes(&doubles(&r)), (2.0 * positifs).round() as usize)
    } else {
        p_normale((positifs - negatifs) / 2.0, r.iter().map(|r| r * r).sum::<f64>() / 4.0)
    });
    let k = if exacte {
        bornes_exactes(&loi_signes(&(1..=n).collect::<Vec<usize>>()), 1.0 - niveau)
    } else {
        let nf = n as f64;
        bornes_normales(nf * (nf + 1.0) / 4.0, nf * (nf + 1.0) * (2.0 * nf + 1.0) / 24.0, niveau)
    };
    let mut d = differences.to_vec();
    d.sort_by(f64::total_cmp);
    // Moyennes des paires (i ≤ j), chaque différence avec elle-même comprise.
    let compte = |limite: f64| {
        let mut j = n;
        (0..n).map(|i| {
            while j > 0 && d[i] / 2.0 + d[j - 1] / 2.0 > limite { j -= 1 }
            j.saturating_sub(i)
        }).sum()
    };
    let (decalage, intervalle) = hodges_lehmann(&compte, n * (n + 1) / 2, (d[0], d[n - 1]), k);
    Rangs { statistique: positifs, autre: negatifs, p, exacte, decalage, intervalle }
}

fn bornes_normales(moyenne: f64, variance: f64, niveau: f64) -> usize {
    (moyenne - calculs::z(niveau) * variance.sqrt()).ceil().max(0.0) as usize
}

/// Médiane des `total` écarts, et intervalle entre le k-ième plus petit et le
/// k-ième plus grand (Hodges et Lehmann, 1963). `compte(x)` : combien
/// d'écarts valent au plus x ; aucun n'est gardé en mémoire.
fn hodges_lehmann(compte: &dyn Fn(f64) -> usize, total: usize, etendue: (f64, f64), k: usize) -> (f64, Option<(f64, f64)>) {
    let ieme = |i: usize| ieme_ecart(compte, i, etendue);
    let mediane = if total % 2 == 1 { ieme(total / 2 + 1) } else { ieme(total / 2) / 2.0 + ieme(total / 2 + 1) / 2.0 };
    (mediane, (k > 0).then(|| (ieme(k), ieme(total + 1 - k))))
}

/// Le i-ième plus petit écart, par dichotomie sur les nombres flottants
/// rangés dans l'ordre : le résultat est l'un des écarts, sans approximation.
fn ieme_ecart(compte: &dyn Fn(f64) -> usize, i: usize, (min, max): (f64, f64)) -> f64 {
    // L'ordre des nombres flottants est celui de ces entiers.
    let rang = |x: f64| { let b = x.to_bits() as i64; b ^ (((b >> 63) as u64) >> 1) as i64 };
    let valeur = |r: i64| f64::from_bits((r ^ (((r >> 63) as u64) >> 1) as i64) as u64);
    let (mut bas, mut haut) = (rang(min + 0.0), rang(max + 0.0));
    while bas < haut {
        let milieu = bas + ((haut as i128 - bas as i128) / 2) as i64;
        if compte(valeur(milieu)) >= i { haut = milieu } else { bas = milieu + 1 }
    }
    valeur(haut) + 0.0
}

/// Test de Kruskal et Wallis (1952).
#[derive(Debug, PartialEq)]
pub struct KruskalWallis {
    pub rangs_moyens: Vec<f64>,
    /// Avec la correction des ex æquo, et p par la loi du khi-deux ; absents
    /// quand toutes les valeurs sont égales.
    pub h: Option<(f64, f64)>,
}

pub fn kruskal_wallis(groupes: &[Vec<f64>]) -> KruskalWallis {
    let tous = rangs(&groupes.concat());
    let n = tous.len() as f64;
    let mut debut = 0;
    let rangs_moyens: Vec<f64> = groupes.iter().map(|g| {
        let m = moyenne(&tous[debut..debut + g.len()]);
        debut += g.len();
        m
    }).collect();
    let centre = (n + 1.0) / 2.0;
    let entre: f64 = groupes.iter().zip(&rangs_moyens).map(|(g, r)| g.len() as f64 * (r - centre).powi(2)).sum();
    let carres: f64 = tous.iter().map(|r| (r - centre).powi(2)).sum();
    let h = (carres > 0.0).then(|| {
        let h = (n - 1.0) * entre / carres;
        (h, proba::khi2_survie(h, groupes.len() as f64 - 1.0))
    });
    KruskalWallis { rangs_moyens, h }
}

// ─── Analyse de variance ─────────────────────────────────────────────────

/// F, ses degrés de liberté et sa valeur p.
#[derive(Debug, PartialEq)]
pub struct TestF {
    pub f: f64,
    pub ddl: (f64, f64),
    pub p: f64,
}

impl TestF {
    fn nouveau(f: f64, ddl: (f64, f64)) -> TestF {
        TestF { f, ddl, p: proba::fisher_survie(f, ddl.0, ddl.1) }
    }
}

#[derive(Debug, PartialEq)]
pub struct Anova {
    pub moyennes: Vec<f64>,
    /// Absent pour un groupe d'une seule mesure.
    pub ecarts_types: Vec<Option<f64>>,
    /// Sommes des carrés, entre les groupes et dans les groupes.
    pub entre: f64,
    pub dans: f64,
}

/// Décomposition de la variance à un facteur. Les écarts types plus petits
/// que `bruit` sont des arrondis : ils valent 0.
pub fn anova(groupes: &[Vec<f64>], bruit: f64) -> Anova {
    let net = |x: f64| if x.abs() <= bruit { 0.0 } else { x };
    let moyennes: Vec<f64> = groupes.iter().map(|g| moyenne(g)).collect();
    let n: f64 = groupes.iter().map(|g| g.len() as f64).sum();
    let generale = groupes.iter().zip(&moyennes).map(|(g, m)| g.len() as f64 * m).sum::<f64>() / n;
    let carres: Vec<f64> = groupes.iter().zip(&moyennes).map(|(g, m)| g.iter().map(|x| net(x - m).powi(2)).sum()).collect();
    Anova {
        entre: groupes.iter().zip(&moyennes).map(|(g, m)| g.len() as f64 * net(m - generale).powi(2)).sum(),
        dans: carres.iter().sum(),
        ecarts_types: groupes.iter().zip(&carres).map(|(g, c)| (g.len() > 1).then(|| (c / (g.len() as f64 - 1.0)).sqrt())).collect(),
        moyennes,
    }
}

impl Anova {
    /// Test F, variances supposées égales ; absent si aucun groupe n'est
    /// dispersé.
    pub fn f(&self, n: f64) -> Option<TestF> {
        let k = self.moyennes.len() as f64;
        let ddl = (k - 1.0, n - k);
        (self.dans > 0.0).then(|| TestF::nouveau(self.entre / ddl.0 / (self.dans / ddl.1), ddl))
    }

    /// Test de Welch (1951), sans supposer les variances égales. `None` si un
    /// groupe a une seule mesure ou aucune dispersion.
    pub fn welch(&self, effectifs: &[f64]) -> Option<TestF> {
        let k = self.moyennes.len() as f64;
        let poids: Vec<f64> = self.ecarts_types.iter().zip(effectifs).map(|(s, n)| s.filter(|s| *s > 0.0).map(|s| n / (s * s))).collect::<Option<_>>()?;
        let total: f64 = poids.iter().sum();
        let centre = poids.iter().zip(&self.moyennes).map(|(w, m)| w * m).sum::<f64>() / total;
        let entre = poids.iter().zip(&self.moyennes).map(|(w, m)| w * (m - centre).powi(2)).sum::<f64>() / (k - 1.0);
        let l: f64 = poids.iter().zip(effectifs).map(|(w, n)| (1.0 - w / total).powi(2) / (n - 1.0)).sum();
        Some(TestF::nouveau(entre / (1.0 + 2.0 * (k - 2.0) * l / (k * k - 1.0)), (k - 1.0, (k * k - 1.0) / (3.0 * l))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn proche(x: f64, attendu: f64, tolerance: f64) {
        assert!((x - attendu).abs() <= tolerance, "{x} au lieu de {attendu} (± {tolerance})");
    }

    /// Le calcul de proche en proche et le parcours de tous les tableaux
    /// donnent la même chose sur les petits tableaux 2 × 2.
    #[test]
    fn fisher_par_deux_chemins() {
        for t in [[[7.0, 27.0], [1.0, 33.0]], [[3.0, 1.0], [1.0, 3.0]], [[10.0, 2.0], [3.0, 15.0]], [[0.0, 5.0], [4.0, 1.0]], [[6.0, 0.0], [2.0, 9.0]]] {
            let court = fisher_2x2(t);
            let (l, c): (Vec<f64>, Vec<f64>) = (t[0].to_vec(), t[1].to_vec());
            // Une troisième colonne vide ne change pas les tableaux possibles.
            let long = fisher(&[[l, vec![0.0]].concat(), [c, vec![0.0]].concat()]).unwrap();
            proche(court.p, long.p, 1e-12);
            proche(court.p_mi, long.p_mi, 1e-12);
            let [[a, b], [c, d]] = t;
            let loi = |x: f64| proba::hypergeometrique_proba(x as i64, (a + b + c + d) as i64, (a + c) as i64, (a + b) as i64);
            proche(court.cotes.unwrap().0, (0..=a as i64).map(|x| loi(x as f64)).sum(), 1e-12);
            proche(court.cotes.unwrap().1, (a as i64..=(a + b) as i64).map(|x| loi(x as f64)).sum(), 1e-12);
        }
    }

    /// Tableau transposé : même probabilité.
    #[test]
    fn fisher_transpose() {
        let t = [vec![3.0, 1.0, 2.0], vec![0.0, 4.0, 1.0], vec![2.0, 0.0, 5.0]];
        let u: Vec<Vec<f64>> = (0..3).map(|j| t.iter().map(|l| l[j]).collect()).collect();
        proche(fisher(&t).unwrap().p, fisher(&u).unwrap().p, 1e-13);
        proche(fisher(&t).unwrap().p, 0.033_986_166_339_107_52, 1e-13);
        let large = [vec![2.0, 3.0, 0.0], vec![0.0, 1.0, 4.0]];
        let haut = [vec![2.0, 0.0], vec![3.0, 1.0], vec![0.0, 4.0]];
        proche(fisher(&large).unwrap().p, fisher(&haut).unwrap().p, 1e-14);
    }

    /// Lois exactes comparées au compte de tous les choix possibles.
    #[test]
    fn lois_par_enumeration() {
        let poids = [2, 5, 5, 8, 10, 12, 5];
        for m in 1..poids.len() {
            let loi = loi_choix(&poids, m);
            let mut compte = vec![0.0; loi.len()];
            let mut total = 0.0;
            for choix in 0_u32..1 << poids.len() {
                if choix.count_ones() as usize == m {
                    compte[(0..poids.len()).filter(|i| choix >> i & 1 == 1).map(|i| poids[i]).sum::<usize>()] += 1.0;
                    total += 1.0;
                }
            }
            for (p, c) in loi.iter().zip(&compte) {
                proche(*p, c / total, 1e-15);
            }
        }
        let loi = loi_signes(&poids);
        let mut compte = vec![0.0; loi.len()];
        for choix in 0_u32..1 << poids.len() {
            compte[(0..poids.len()).filter(|i| choix >> i & 1 == 1).map(|i| poids[i]).sum::<usize>()] += 1.0 / 128.0;
        }
        for (p, c) in loi.iter().zip(&compte) {
            proche(*p, *c, 1e-15);
        }
    }

    /// Le i-ième écart trouvé sans la liste est celui de la liste triée.
    #[test]
    fn decalage_par_la_liste() {
        let x = [0.80, 0.83, 1.89, 1.04, 1.45, 1.38, 1.91, 1.64, 0.73, 1.46];
        let y = [1.15, 0.88, 0.90, 0.74, 1.21];
        let mut ecarts: Vec<f64> = x.iter().flat_map(|a| y.iter().map(move |b| a - b)).collect();
        ecarts.sort_by(f64::total_cmp);
        let r = mann_whitney(&x, &y, 0.95);
        assert_eq!(r.intervalle, Some((ecarts[8], ecarts[41])));
        proche(r.decalage, (ecarts[24] + ecarts[25]) / 2.0, 1e-15);
        let d = [-1.5, 0.25, 0.0, 3.0, -0.5, 2.0, 2.0, 7.0, -4.0, 1.0];
        let mut moyennes: Vec<f64> = (0..d.len()).flat_map(|i| (i..d.len()).map(move |j| (d[i] + d[j]) / 2.0)).collect();
        moyennes.sort_by(f64::total_cmp);
        // Table des rangs signés : 8 est le plus grand k pour 10 paires à 95 %
        // (P(V ≤ 8) = 0.0244), soit la neuvième moyenne.
        let r = wilcoxon(&d, true, 0.95);
        assert_eq!(r.intervalle, Some((moyennes[8], moyennes[55 - 9])));
        proche(r.decalage, moyennes[27], 1e-15);
        assert_eq!(ieme_ecart(&|x| [-2.0, -0.0, 5.0].iter().filter(|e| **e <= x).count(), 2, (-2.0, 5.0)), 0.0);
    }

    /// La loi normale prend le relais sans saut : 100 puis 101 mesures.
    #[test]
    fn loi_normale_au_dela() {
        let serie = |n: usize, ecart: f64| (0..n).map(|i| ((i * 37) % 101) as f64 + ecart).collect::<Vec<f64>>();
        let y = serie(50, 12.5);
        let (exact, approche) = (mann_whitney(&serie(50, 0.0), &y, 0.95), mann_whitney(&serie(51, 0.0), &y, 0.95));
        assert!(exact.exacte && !approche.exacte);
        assert!((exact.p.unwrap().ln() - approche.p.unwrap().ln()).abs() < 0.3, "{exact:?} {approche:?}");
        // scipy, loi normale sans correction de continuité.
        let d = |n: usize| (0..n).map(|i| ((i * 37) % 101) as f64 - 45.25).collect::<Vec<f64>>();
        let (exact, approche) = (wilcoxon(&d(200), true, 0.95), wilcoxon(&d(201), true, 0.95));
        assert!(exact.exacte && !approche.exacte);
        assert!((exact.p.unwrap() - approche.p.unwrap()).abs() < 0.03, "{exact:?} {approche:?}");
    }

    /// Avec deux groupes, F = t² (Student) ; Welch à deux groupes est le test
    /// t de Welch. Deux formules pour le même nombre.
    #[test]
    fn anova_a_deux_groupes() {
        let (a, b) = (vec![5.1, 4.8, 6.0, 5.5], vec![6.2, 7.9, 6.6, 9.1, 7.0]);
        let r = anova(&[a.clone(), b.clone()], 0.0);
        let (t, ddl, p) = crate::science::donnees::signal::test_t(&a, Some(&b), 0.0, false).unwrap();
        let w = r.welch(&[4.0, 5.0]).unwrap();
        proche(w.f, t * t, 1e-12);
        proche(w.ddl.1, ddl, 1e-12);
        proche(w.p, p, 1e-12);
        let f = r.f(9.0).unwrap();
        // Total = entre + dans.
        let tous = [a, b].concat();
        let m = moyenne(&tous);
        proche(r.entre + r.dans, tous.iter().map(|x| (x - m).powi(2)).sum(), 1e-12);
        assert_eq!(f.ddl, (1.0, 7.0));
    }
}
