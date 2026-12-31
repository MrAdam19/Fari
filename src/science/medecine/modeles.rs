//! Calculs des modèles de plusieurs facteurs (régression logistique, Cox),
//! par maximum de vraisemblance, et synthèse de plusieurs études.

use crate::maths::proba;
use crate::science::donnees::signal::student_quantile;

/// Logarithme de la vraisemblance, sa pente et l'information en un point.
pub(super) struct Point {
    pub(super) ln: f64,
    pub(super) pente: Vec<f64>,
    pub(super) info: Vec<Vec<f64>>,
}

impl Point {
    pub(super) fn nul(p: usize) -> Point {
        Point { ln: 0.0, pente: vec![0.0; p], info: vec![vec![0.0; p]; p] }
    }
}

/// Modèle ajusté, dans les unités des facteurs reçus.
#[derive(Debug)]
pub struct Modele {
    pub coefficients: Vec<f64>,
    pub erreurs: Vec<f64>,
    /// Logarithmes des vraisemblances : avec, puis sans les facteurs.
    pub ln: (f64, f64),
}

impl Modele {
    /// Rapport des vraisemblances : χ² et valeur p, pour `ddl` facteurs.
    pub fn test(&self, ddl: usize) -> (f64, f64) {
        let khi2 = (2.0 * (self.ln.0 - self.ln.1)).max(0.0);
        (khi2, proba::khi2_survie(khi2, ddl as f64))
    }
}

/// Pourquoi un modèle n'a pas de solution ; le nombre est le rang du facteur.
#[derive(Debug, PartialEq)]
pub enum Echec {
    Constant(usize),
    Lie(usize),
    /// Il ne varie pas parmi les sujets que le modèle compare.
    Muet(usize),
    /// La vraisemblance monte sans fin : un coefficient serait infini.
    Infini,
}

/// Facteurs centrés et réduits, pour que l'arrondi ne dépende pas des unités.
pub(super) struct Reduits {
    pub(super) z: Vec<Vec<f64>>,
    moyennes: Vec<f64>,
    echelles: Vec<f64>,
}

impl Reduits {
    /// Retour aux unités de départ d'un modèle avec constante : coefficients
    /// et erreurs-types, d'après ceux des facteurs réduits et leur
    /// covariance. La constante est le score quand tous les facteurs valent
    /// zéro.
    pub(super) fn retour(&self, b: &[f64], covariance: &[Vec<f64>]) -> (Vec<f64>, Vec<f64>) {
        let recul: Vec<f64> = std::iter::once(1.0).chain(self.moyennes.iter().zip(&self.echelles).map(|(m, s)| -m / s)).collect();
        let constante = produit(&recul, b);
        // Des termes qui s'annulent exactement ne laissent qu'un arrondi.
        let taille: f64 = recul.iter().zip(b).map(|(a, b)| (a * b).abs()).sum();
        let mut coefficients = vec![if constante.abs() <= 1e-15 * taille { 0.0 } else { constante }];
        let mut erreurs = vec![recul.iter().zip(covariance).map(|(a, ligne)| a * produit(ligne, &recul)).sum::<f64>().sqrt()];
        for (j, s) in self.echelles.iter().enumerate() {
            coefficients.push(b[j + 1] / s);
            erreurs.push(covariance[j + 1][j + 1].sqrt() / s);
        }
        (coefficients, erreurs)
    }
}

pub(super) fn reduire(facteurs: &[Vec<f64>]) -> Result<Reduits, Echec> {
    let mut r = Reduits { z: Vec::new(), moyennes: Vec::new(), echelles: Vec::new() };
    for (j, x) in facteurs.iter().enumerate() {
        let n = x.len() as f64;
        let approchee = x.iter().sum::<f64>() / n;
        let m = approchee + x.iter().map(|v| v - approchee).sum::<f64>() / n;
        let s = (x.iter().map(|v| (v - m).powi(2)).sum::<f64>() / n).sqrt();
        if s.is_nan() || s <= 1e-12 * m.abs() {
            return Err(Echec::Constant(j));
        }
        r.z.push(x.iter().map(|v| (v - m) / s).collect());
        r.moyennes.push(m);
        r.echelles.push(s);
    }
    let correlations: Vec<Vec<f64>> = r.z.iter().map(|a| r.z.iter().map(|b| produit(a, b) / a.len() as f64).collect()).collect();
    cholesky(&correlations, 1e-10).map_err(Echec::Lie)?;
    Ok(r)
}

pub(super) fn produit(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

/// L triangulaire, L·Lᵀ = a ; sinon le rang de la première ligne qui se
/// déduit des précédentes, à `seuil` près.
pub(super) fn cholesky(a: &[Vec<f64>], seuil: f64) -> Result<Vec<Vec<f64>>, usize> {
    let n = a.len();
    let mut l = vec![vec![0.0; n]; n];
    for i in 0..n {
        for j in 0..=i {
            let reste = a[i][j] - produit(&l[i][..j], &l[j][..j]);
            if i != j {
                l[i][j] = reste / l[j][j];
            } else if reste > seuil {
                l[i][i] = reste.sqrt();
            } else {
                return Err(i);
            }
        }
    }
    Ok(l)
}

/// Solution de L·Lᵀ·x = b.
pub(super) fn resoudre(l: &[Vec<f64>], b: &[f64]) -> Vec<f64> {
    let n = b.len();
    let mut x = b.to_vec();
    for i in 0..n {
        x[i] = (x[i] - produit(&l[i][..i], &x[..i])) / l[i][i];
    }
    for i in (0..n).rev() {
        let somme: f64 = (i + 1..n).map(|k| l[k][i] * x[k]).sum();
        x[i] = (x[i] - somme) / l[i][i];
    }
    x
}

/// Sommet d'une vraisemblance : où il est, sa hauteur et la covariance des
/// estimations.
pub(super) struct Sommet {
    pub(super) b: Vec<f64>,
    pub(super) ln: f64,
    pub(super) covariance: Vec<Vec<f64>>,
}

/// Sommet d'une vraisemblance concave, par la méthode de Newton ; le pas est
/// réduit de moitié tant qu'elle baisse.
pub(super) fn sommet(depart: Vec<f64>, f: &dyn Fn(&[f64]) -> Point) -> Result<Sommet, Echec> {
    let mut b = depart;
    let mut ici = f(&b);
    let seuil = 1e-12 * (0..b.len()).map(|i| ici.info[i][i]).fold(0.0, f64::max);
    for _ in 0..200 {
        let l = cholesky(&ici.info, seuil).map_err(|_| Echec::Infini)?;
        let mut pas = resoudre(&l, &ici.pente);
        if pas.iter().zip(&b).all(|(p, b)| p.abs() <= 1e-10 * (1.0 + b.abs())) {
            for (b, p) in b.iter_mut().zip(&pas) {
                *b += p;
            }
            let covariance = (0..b.len()).map(|i| resoudre(&l, &(0..b.len()).map(|j| f64::from(u8::from(i == j))).collect::<Vec<_>>())).collect();
            return Ok(Sommet { b, ln: ici.ln, covariance });
        }
        let mut suivant = None;
        for _ in 0..60 {
            let essai: Vec<f64> = b.iter().zip(&pas).map(|(b, p)| b + p).collect();
            let la = f(&essai);
            if la.ln >= ici.ln - 1e-12 * (1.0 + ici.ln.abs()) {
                suivant = Some((essai, la));
                break;
            }
            pas.iter_mut().for_each(|p| *p /= 2.0);
        }
        (b, ici) = suivant.ok_or(Echec::Infini)?;
    }
    Err(Echec::Infini)
}

/// ln(1 + eˣ), sans dépassement.
fn ln_un_plus_exp(x: f64) -> f64 {
    if x > 0.0 { x + (-x).exp().ln_1p() } else { x.exp().ln_1p() }
}

/// Régression logistique : la constante d'abord, puis un coefficient par
/// facteur ; et la probabilité calculée pour chaque sujet. `issues` contient
/// au moins une fois `true` et une fois `false`.
pub fn logistique(facteurs: &[Vec<f64>], issues: &[bool]) -> Result<(Modele, Vec<f64>), Echec> {
    let r = reduire(facteurs)?;
    let (n, p) = (issues.len(), facteurs.len() + 1);
    let score = |b: &[f64], i: usize| b[0] + r.z.iter().zip(&b[1..]).map(|(z, b)| z[i] * b).sum::<f64>();
    let vraisemblance = |b: &[f64]| {
        let mut ici = Point::nul(p);
        let mut x = vec![1.0; p];
        for (i, oui) in issues.iter().enumerate() {
            for (x, z) in x[1..].iter_mut().zip(&r.z) {
                *x = z[i];
            }
            let s = produit(&x, b);
            let vers = if *oui { -s } else { s };
            ici.ln -= ln_un_plus_exp(vers);
            // Écart à l'issue : 1 − p ou −p, exact même tout près de 0 et 1.
            let ecart = 1.0 / (1.0 + (-vers).exp());
            let signe = if *oui { ecart } else { -ecart };
            let poids = ecart / (1.0 + vers.exp());
            for j in 0..p {
                ici.pente[j] += signe * x[j];
                for k in 0..=j {
                    ici.info[j][k] += poids * x[j] * x[k];
                }
            }
        }
        symetriser(&mut ici.info);
        ici
    };
    let oui = issues.iter().filter(|x| **x).count() as f64;
    let non = n as f64 - oui;
    let mut depart = vec![0.0; p];
    depart[0] = (oui / non).ln();
    let Sommet { b, ln, covariance: v } = sommet(depart, &vraisemblance)?;
    let probabilites = (0..n).map(|i| 1.0 / (1.0 + (-score(&b, i)).exp())).collect();
    let (coefficients, erreurs) = r.retour(&b, &v);
    let nul = oui * (oui / n as f64).ln() + non * (non / n as f64).ln();
    Ok((Modele { coefficients, erreurs, ln: (ln, nul) }, probabilites))
}

pub(super) fn symetriser(m: &mut [Vec<f64>]) {
    for i in 0..m.len() {
        for j in 0..i {
            m[j][i] = m[i][j];
        }
    }
}

/// Comment compter plusieurs événements à la même date.
#[derive(Clone, Copy, PartialEq)]
pub enum Egalites {
    Efron,
    Breslow,
}

/// Sommes sur un groupe de sujets : w, w·z et w·z·zᵀ (moitié basse).
#[derive(Clone)]
struct Sommes {
    s0: f64,
    s1: Vec<f64>,
    s2: Vec<Vec<f64>>,
}

impl Sommes {
    fn nulles(p: usize) -> Sommes {
        Sommes { s0: 0.0, s1: vec![0.0; p], s2: vec![vec![0.0; p]; p] }
    }

    fn ajouter(&mut self, w: f64, z: &[f64]) {
        self.s0 += w;
        for j in 0..z.len() {
            self.s1[j] += w * z[j];
            for k in 0..=j {
                self.s2[j][k] += w * z[j] * z[k];
            }
        }
    }
}

/// Une date d'événement dans le modèle de Cox.
struct Etape {
    /// Sujets touchés à cette date.
    touches: Vec<usize>,
    /// Moyenne des facteurs du groupe à risque.
    moyenne: Vec<f64>,
    ici: Point,
}

/// Les sujets du modèle de Cox, facteurs centrés et réduits, du dernier
/// suivi au premier : le groupe à risque ne fait que grandir.
struct Cox<'a> {
    r: Reduits,
    z: Vec<Vec<f64>>,
    ordre: Vec<usize>,
    suivis: &'a [super::durees::Suivi],
    egalites: Egalites,
}

impl Cox<'_> {
    fn nouveau<'a>(facteurs: &[Vec<f64>], suivis: &'a [super::durees::Suivi], egalites: Egalites) -> Result<Cox<'a>, Echec> {
        let r = reduire(facteurs)?;
        let mut ordre: Vec<usize> = (0..suivis.len()).collect();
        ordre.sort_by(|a, b| suivis[*b].0.total_cmp(&suivis[*a].0));
        let z = (0..suivis.len()).map(|i| r.z.iter().map(|c| c[i]).collect()).collect();
        Ok(Cox { r, z, ordre, suivis, egalites })
    }

    /// Ce que chaque date d'événement apporte, de la dernière à la première.
    fn etapes(&self, b: &[f64], mut voir: impl FnMut(Etape)) {
        let p = b.len();
        let scores: Vec<f64> = self.z.iter().map(|z| produit(z, b)).collect();
        // Seuls les rapports comptent : le plus grand score ramené à 0.
        let haut = scores.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let mut a_risque = Sommes::nulles(p);
        for ensemble in self.ordre.chunk_by(|a, b| self.suivis[*a].0 == self.suivis[*b].0) {
            let mut morts = Sommes::nulles(p);
            let mut e = Etape { touches: Vec::new(), moyenne: vec![0.0; p], ici: Point::nul(p) };
            for &i in ensemble {
                let w = (scores[i] - haut).exp();
                a_risque.ajouter(w, &self.z[i]);
                if self.suivis[i].1 {
                    e.touches.push(i);
                    morts.ajouter(w, &self.z[i]);
                    e.ici.ln += scores[i] - haut;
                    e.ici.pente.iter_mut().zip(&self.z[i]).for_each(|(g, z)| *g += z);
                }
            }
            let d = e.touches.len();
            for l in 0..d {
                let part = if self.egalites == Egalites::Efron { l as f64 / d as f64 } else { 0.0 };
                let s0 = a_risque.s0 - part * morts.s0;
                let moyenne: Vec<f64> = a_risque.s1.iter().zip(&morts.s1).map(|(a, m)| (a - part * m) / s0).collect();
                e.ici.ln -= s0.ln();
                for j in 0..p {
                    e.ici.pente[j] -= moyenne[j];
                    e.moyenne[j] += moyenne[j] / d as f64;
                    for k in 0..=j {
                        e.ici.info[j][k] += (a_risque.s2[j][k] - part * morts.s2[j][k]) / s0 - moyenne[j] * moyenne[k];
                    }
                }
            }
            if d > 0 {
                symetriser(&mut e.ici.info);
                voir(e);
            }
        }
    }

    fn vraisemblance(&self, b: &[f64]) -> Point {
        let mut tout = Point::nul(b.len());
        self.etapes(b, |e| {
            tout.ln += e.ici.ln;
            tout.pente.iter_mut().zip(&e.ici.pente).for_each(|(t, x)| *t += x);
            cumuler(&mut tout.info, 1.0, &e.ici.info);
        });
        tout
    }

    fn sommet(&self) -> Result<(Sommet, f64), Echec> {
        let depart = vec![0.0; self.r.z.len()];
        let nul = self.vraisemblance(&depart);
        let evenements = self.suivis.iter().filter(|s| s.1).count() as f64;
        cholesky(&nul.info, 1e-10 * evenements).map_err(Echec::Muet)?;
        Ok((sommet(depart, &|b| self.vraisemblance(b))?, nul.ln))
    }
}

/// a += f·b.
fn cumuler(a: &mut [Vec<f64>], f: f64, b: &[Vec<f64>]) {
    for (a, b) in a.iter_mut().flatten().zip(b.iter().flatten()) {
        *a += f * b;
    }
}

/// Modèle de Cox. `suivis` : durée, et si l'événement a eu lieu (au moins
/// une fois).
pub fn cox(facteurs: &[Vec<f64>], suivis: &[super::durees::Suivi], egalites: Egalites) -> Result<Modele, Echec> {
    let c = Cox::nouveau(facteurs, suivis, egalites)?;
    let (Sommet { b, ln, covariance: v }, nul) = c.sommet()?;
    Ok(Modele {
        coefficients: b.iter().zip(&c.r.echelles).map(|(b, s)| b / s).collect(),
        erreurs: v.iter().enumerate().map(|(j, v)| v[j].sqrt() / c.r.echelles[j]).collect(),
        ln: (ln, nul),
    })
}

/// Sur quelle échelle un effet pourrait changer avec le temps.
#[derive(Clone, Copy, PartialEq)]
pub enum Echelle {
    /// Part des sujets déjà touchés, juste avant (1 − Kaplan-Meier).
    Survie,
    /// Rang parmi toutes les durées de suivi (moyen pour les ex æquo).
    Rang,
    Temps,
    Log,
}

/// Le modèle de Cox tient-il ?
#[derive(Debug)]
pub struct Verification {
    /// χ² à un degré de liberté de chaque facteur, puis χ² et degrés de
    /// liberté de l'ensemble ; `None` si rien ne permet de les calculer.
    pub khi2: Vec<Option<f64>>,
    pub ensemble: Option<(f64, usize)>,
    /// Date de chaque événement, et coefficient de chaque facteur vu à cette
    /// date (résidus de Schoenfeld mis à l'échelle).
    pub dates: Vec<f64>,
    pub effets: Vec<Vec<f64>>,
    /// Paires de sujets : le plus exposé selon le modèle est touché le
    /// premier, ou le second, ou les deux sont à égalité.
    pub paires: [f64; 3],
}

/// Test du score pour un effet qui changerait avec le temps (Grambsch et
/// Therneau, 1994 ; calcul exact, comme R depuis survival 3.0).
pub fn verifier_cox(facteurs: &[Vec<f64>], suivis: &[super::durees::Suivi], egalites: Egalites, echelle: Echelle) -> Result<Verification, Echec> {
    let c = Cox::nouveau(facteurs, suivis, egalites)?;
    let (Sommet { b, covariance: v, .. }, _) = c.sommet()?;
    let p = b.len();
    let mut etapes = Vec::new();
    c.etapes(&b, |e| etapes.push(e));
    etapes.reverse();
    let temps = |e: &Etape| suivis[e.touches[0]].0;
    let total: f64 = etapes.iter().map(|e| e.touches.len() as f64).sum();
    let mut durees: Vec<f64> = suivis.iter().map(|s| s.0).collect();
    durees.sort_by(f64::total_cmp);
    let mut survie = 1.0;
    let g: Vec<f64> = etapes.iter().map(|e| {
        let (t, d) = (temps(e), e.touches.len() as f64);
        let (finis, ici) = (durees.partition_point(|x| *x < t), durees.partition_point(|x| *x <= t));
        let avant = survie;
        survie *= 1.0 - d / (durees.len() - finis) as f64;
        match echelle {
            Echelle::Survie => 1.0 - avant,
            Echelle::Rang => (finis + ici + 1) as f64 / 2.0,
            Echelle::Temps => t,
            Echelle::Log => t.ln(),
        }
    }).collect();
    let milieu = etapes.iter().zip(&g).map(|(e, g)| e.touches.len() as f64 * g).sum::<f64>() / total;
    let mut pente = vec![0.0; p];
    let mut h = [vec![vec![0.0; p]; p], vec![vec![0.0; p]; p]];
    for (e, g) in etapes.iter().zip(&g) {
        let g = g - milieu;
        pente.iter_mut().zip(&e.ici.pente).for_each(|(u, x)| *u += g * x);
        cumuler(&mut h[0], g, &e.ici.info);
        cumuler(&mut h[1], g * g, &e.ici.info);
    }
    // Information sur l'effet qui change, une fois les coefficients ajustés.
    let mut info = h[1].clone();
    for j in 0..p {
        let vers: Vec<f64> = v.iter().map(|ligne| produit(ligne, &h[0][j])).collect();
        for k in 0..p {
            info[j][k] -= produit(&vers, &h[0][k]);
        }
    }
    let utile = |j: usize| etapes.len() > 1 && info[j][j] > 1e-10 * h[1][j][j];
    let khi2 = (0..p).map(|j| utile(j).then(|| pente[j] * pente[j] / info[j][j])).collect();
    let (somme, rang) = if (0..p).any(utile) { super::durees::forme_quadratique(info.clone(), pente) } else { (0.0, 0) };
    let mut effets = vec![Vec::new(); p];
    let mut dates = Vec::new();
    for e in &etapes {
        for &i in &e.touches {
            dates.push(temps(e));
            let ecart: Vec<f64> = c.z[i].iter().zip(&e.moyenne).map(|(z, m)| z - m).collect();
            for j in 0..p {
                effets[j].push((b[j] + total * produit(&v[j], &ecart)) / c.r.echelles[j]);
            }
        }
    }
    let scores: Vec<f64> = c.z.iter().map(|z| produit(z, &b)).collect();
    let mut paires = [0.0; 3];
    for &i in etapes.iter().flat_map(|e| &e.touches) {
        for (j, s) in suivis.iter().enumerate() {
            if s.0 > suivis[i].0 || (s.0 == suivis[i].0 && !s.1) {
                paires[if scores[i] > scores[j] { 0 } else if scores[i] < scores[j] { 1 } else { 2 }] += 1.0;
            }
        }
    }
    Ok(Verification { khi2, ensemble: (rang > 0).then_some((somme, rang)), dates, effets, paires })
}

/// Plusieurs études réunies.
#[derive(Debug)]
pub struct Synthese {
    /// Effet et erreur-type si toutes les études mesurent le même effet.
    pub fixe: (f64, f64),
    /// Effet moyen et erreur-type si l'effet varie d'une étude à l'autre.
    pub aleatoire: (f64, f64),
    /// Parts des études dans les deux cas ; leur somme vaut 1.
    pub poids_fixes: Vec<f64>,
    pub poids: Vec<f64>,
    /// Q de Cochran.
    pub q: f64,
    /// Variance de l'effet entre les études.
    pub tau2: f64,
}

/// DerSimonian et Laird. `etudes` : effet et erreur-type (positive), au
/// moins deux.
pub fn synthese(etudes: &[(f64, f64)]) -> Synthese {
    // Les effets sont comptés depuis le premier : leur dispersion ne dépend
    // plus de leur taille.
    let origine = etudes[0].0;
    let reunir = |tau2: f64| {
        let w: Vec<f64> = etudes.iter().map(|e| 1.0 / (e.1 * e.1 + tau2)).collect();
        let total: f64 = w.iter().sum();
        let effet = w.iter().zip(etudes).map(|(w, e)| w * (e.0 - origine)).sum::<f64>() / total;
        (effet, total, w)
    };
    let (fixe, total, w) = reunir(0.0);
    let q: f64 = w.iter().zip(etudes).map(|(w, e)| w * (e.0 - origine - fixe).powi(2)).sum();
    let ddl = etudes.len() as f64 - 1.0;
    let c = total - w.iter().map(|w| w * w).sum::<f64>() / total;
    let tau2 = ((q - ddl) / c).max(0.0);
    let (moyen, total2, w2) = reunir(tau2);
    Synthese {
        fixe: (origine + fixe, total.sqrt().recip()),
        aleatoire: (origine + moyen, total2.sqrt().recip()),
        poids_fixes: w.iter().map(|w| w / total).collect(),
        poids: w2.iter().map(|w| w / total2).collect(),
        q,
        tau2,
    }
}

impl Synthese {
    /// Part de la dispersion que le hasard n'explique pas ; `None` sans
    /// aucune dispersion.
    pub fn i2(&self) -> Option<f64> {
        let ddl = self.poids.len() as f64 - 1.0;
        (self.q > 0.0).then(|| ((self.q - ddl) / self.q).max(0.0))
    }

    /// Où tomberait l'effet d'une nouvelle étude, au niveau voulu ; il faut
    /// trois études.
    pub fn prediction(&self, niveau: f64) -> Option<(f64, f64)> {
        let k = self.poids.len();
        (k > 2).then(|| {
            let t = student_quantile(0.5 + niveau / 2.0, k as f64 - 2.0);
            let ecart = t * (self.tau2 + self.aleatoire.1.powi(2)).sqrt();
            (self.aleatoire.0 - ecart, self.aleatoire.0 + ecart)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn proche(x: f64, attendu: f64, ecart: f64) {
        assert!((x - attendu).abs() <= ecart * attendu.abs().max(1.0), "{x} au lieu de {attendu}");
    }

    fn suite(n: usize, mut graine: u64) -> Vec<f64> {
        (0..n).map(|_| {
            graine = graine.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (graine >> 33) as f64 / (1u64 << 31) as f64
        }).collect()
    }

    #[test]
    fn logistique_d_un_tableau() {
        // Un seul facteur oui/non : le rapport de cotes du tableau, et
        // l'erreur-type de Woolf.
        let (mut x, mut y) = (Vec::new(), Vec::new());
        for (n, facteur, issue) in [(12, 1.0, true), (5, 1.0, false), (7, 0.0, true), (21, 0.0, false)] {
            x.extend(vec![facteur; n]);
            y.extend(vec![issue; n]);
        }
        let (m, p) = logistique(&[x], &y).unwrap();
        proche(m.coefficients[0], (7.0_f64 / 21.0).ln(), 1e-12);
        proche(m.coefficients[1], (12.0_f64 * 21.0 / 35.0).ln(), 1e-12);
        proche(m.erreurs[0], (1.0_f64 / 7.0 + 1.0 / 21.0).sqrt(), 1e-12);
        proche(m.erreurs[1], (1.0_f64 / 12.0 + 1.0 / 5.0 + 1.0 / 7.0 + 1.0 / 21.0).sqrt(), 1e-12);
        proche(p[0], 12.0 / 17.0, 1e-12);
        proche(p[44], 0.25, 1e-12);
    }

    #[test]
    fn logistique_sans_solution() {
        let y = [false, false, false, true, true, true];
        let x = |v: [f64; 6]| v.to_vec();
        assert_eq!(logistique(&[x([1.0, 2.0, 3.0, 4.0, 5.0, 6.0])], &y).unwrap_err(), Echec::Infini);
        // Presque : une valeur commune aux deux issues ne suffit pas.
        assert_eq!(logistique(&[x([1.0, 2.0, 3.0, 3.0, 5.0, 6.0])], &y).unwrap_err(), Echec::Infini);
        assert!(logistique(&[x([1.0, 2.0, 4.0, 3.0, 5.0, 6.0])], &y).is_ok());
        assert_eq!(logistique(&[x([1.0, 2.0, 4.0, 3.0, 5.0, 6.0]), x([7.0; 6])], &y).unwrap_err(), Echec::Constant(1));
        assert_eq!(logistique(&[x([1.0, 2.0, 4.0, 3.0, 5.0, 6.0]), x([3.0, 5.0, 9.0, 7.0, 11.0, 13.0])], &y).unwrap_err(), Echec::Lie(1));
    }

    #[test]
    fn unites_des_facteurs() {
        // Changer d'unité et d'origine change le coefficient, pas le modèle ;
        // 2048 + x/1024 s'écrit ici sans aucun arrondi.
        let x = suite(80, 5);
        let y: Vec<bool> = suite(80, 9).iter().zip(&x).map(|(u, x)| *u < 0.2 + 0.6 * x).collect();
        let loin: Vec<f64> = x.iter().map(|x| 2048.0 + x / 1024.0).collect();
        let (a, _) = logistique(&[x], &y).unwrap();
        let (b, _) = logistique(&[loin], &y).unwrap();
        proche(b.coefficients[1], 1024.0 * a.coefficients[1], 1e-9);
        proche(b.erreurs[1], 1024.0 * a.erreurs[1], 1e-9);
        proche(b.coefficients[0], a.coefficients[0] - 2048.0 * 1024.0 * a.coefficients[1], 1e-9);
        proche(b.ln.0, a.ln.0, 1e-12);
    }

    #[test]
    fn cox_a_la_main() {
        // Trois sujets, x = 1, 0, 1, événements à 1, 2 et 3 : la
        // vraisemblance e/(2e+1) · 1/(e+1) est au plus haut en e = 1/√2.
        let suivis = [(1.0, true), (2.0, true), (3.0, true)];
        for egalites in [Egalites::Efron, Egalites::Breslow] {
            let m = cox(&[vec![1.0, 0.0, 1.0]], &suivis, egalites).unwrap();
            proche(m.coefficients[0], -0.5 * 2.0_f64.ln(), 1e-12);
            let e = 0.5_f64.sqrt();
            proche(m.ln.0, (e / (2.0 * e + 1.0) / (e + 1.0)).ln(), 1e-12);
            proche(m.ln.1, (1.0_f64 / 6.0).ln(), 1e-12);
            let info = 2.0 * e / (2.0 * e + 1.0).powi(2) + e / (1.0 + e).powi(2);
            proche(m.erreurs[0], info.sqrt().recip(), 1e-12);
        }
    }

    #[test]
    fn cox_sans_solution() {
        let suivis = [(1.0, true), (2.0, true), (3.0, false), (4.0, false)];
        // Tous les événements d'un seul côté.
        assert_eq!(cox(&[vec![1.0, 1.0, 0.0, 0.0]], &suivis, Egalites::Efron).unwrap_err(), Echec::Infini);
        // Le facteur ne varie que chez un sujet parti avant tout événement.
        let suivis = [(0.5, false), (1.0, true), (2.0, true), (3.0, false)];
        assert_eq!(cox(&[vec![1.0, 0.0, 0.0, 0.0]], &suivis, Egalites::Efron).unwrap_err(), Echec::Muet(0));
    }

    #[test]
    fn pente_nulle_au_sommet() {
        // La vraisemblance de Cox, écrite d'après sa définition (Breslow),
        // est au plus haut là où le calcul s'arrête.
        let n = 40;
        let (x1, x2) = (suite(n, 3), suite(n, 4));
        let suivis: Vec<(f64, bool)> = suite(n, 6).iter().zip(suite(n, 7)).map(|(t, c)| ((10.0 * t).ceil(), c < 0.7)).collect();
        let ln = |a: f64, b: f64| -> f64 {
            let s = |i: usize| a * x1[i] + b * x2[i];
            (0..n).filter(|i| suivis[*i].1).map(|i| s(i) - (0..n).filter(|j| suivis[*j].0 >= suivis[i].0).map(|j| s(j).exp()).sum::<f64>().ln()).sum()
        };
        let m = cox(&[x1.clone(), x2.clone()], &suivis, Egalites::Breslow).unwrap();
        let (a, b) = (m.coefficients[0], m.coefficients[1]);
        proche(m.ln.0, ln(a, b), 1e-12);
        for (da, db) in [(1e-3, 0.0), (-1e-3, 0.0), (0.0, 1e-3), (0.0, -1e-3)] {
            assert!(ln(a + da, b + db) < ln(a, b));
        }
    }

    #[test]
    fn etudes_identiques() {
        let s = synthese(&[(1e6, 2.0), (1e6, 2.0), (1e6, 2.0), (1e6, 2.0)]);
        assert_eq!((s.q, s.tau2, s.i2()), (0.0, 0.0, None));
        assert_eq!(s.fixe, (1e6, 1.0));
        assert_eq!(s.aleatoire, s.fixe);
    }

    #[test]
    fn deux_etudes_a_la_main() {
        // Effets 0 et 6, erreurs-types 1 : Q = 18, τ² = 17, I² = 17/18.
        let s = synthese(&[(0.0, 1.0), (6.0, 1.0)]);
        proche(s.q, 18.0, 1e-14);
        proche(s.tau2, 17.0, 1e-14);
        proche(s.i2().unwrap(), 17.0 / 18.0, 1e-14);
        proche(s.aleatoire.0, 3.0, 1e-14);
        proche(s.aleatoire.1, 3.0, 1e-14);
        assert!(s.prediction(0.95).is_none());
    }
}
