//! Équations de réaction : lecture (`2 H2 + O2 -> 2 H2O`, `⇌`, `=`),
//! équilibrage exact (noyau d'une matrice de rationnels), vérification,
//! combinaison (loi de Hess), avancement.

use std::collections::BTreeMap;

use num_bigint::BigInt;
use num_rational::{BigRational, Ratio};
use num_traits::{One, Signed, ToPrimitive, Zero};

use super::formule::{self, Atome, Formule};
use crate::science::grandeur::fmt_nombre;

pub type Coef = Ratio<i64>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fleche {
    /// `->`, `→` : réaction totale.
    Simple,
    /// `<=>`, `⇌` : équilibre.
    Equilibre,
    /// `=` : demi-équation, écriture « neutre ».
    Egal,
}

impl Fleche {
    pub fn texte(self) -> &'static str {
        match self {
            Fleche::Simple => "→",
            Fleche::Equilibre => "⇌",
            Fleche::Egal => "=",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Terme {
    pub coef: Coef,
    pub espece: Formule,
    /// Le coefficient était écrit (sinon il vaut 1 par défaut).
    pub ecrit: bool,
}

#[derive(Clone, Debug)]
pub struct Reaction {
    pub reactifs: Vec<Terme>,
    pub produits: Vec<Terme>,
    pub fleche: Fleche,
}

fn texte_coef(c: Coef) -> String {
    if c.is_one() {
        String::new()
    } else if c.is_integer() {
        format!("{} ", c.numer())
    } else {
        format!("{}/{} ", c.numer(), c.denom())
    }
}

impl Reaction {
    pub fn afficher(&self) -> String {
        let cote = |t: &[Terme]| t.iter().map(|t| format!("{}{}", texte_coef(t.coef), t.espece.afficher())).collect::<Vec<_>>().join(" + ");
        let g = if self.reactifs.is_empty() { "∅".to_string() } else { cote(&self.reactifs) };
        let d = if self.produits.is_empty() { "∅".to_string() } else { cote(&self.produits) };
        format!("{g} {} {d}", self.fleche.texte())
    }

    /// Termes avec leur signe : réactifs −, produits +.
    pub fn signes(&self) -> Vec<(Coef, &Formule)> {
        self.reactifs.iter().map(|t| (-t.coef, &t.espece)).chain(self.produits.iter().map(|t| (t.coef, &t.espece))).collect()
    }

    pub fn termes(&self) -> impl Iterator<Item = &Terme> {
        self.reactifs.iter().chain(self.produits.iter())
    }

    /// Bilan de chaque atome et de la charge : produits − réactifs.
    pub fn bilan(&self) -> (BTreeMap<Atome, Coef>, Coef) {
        let mut atomes: BTreeMap<Atome, Coef> = BTreeMap::new();
        let mut charge = Coef::zero();
        for (c, f) in self.signes() {
            for (a, k) in &f.atomes {
                *atomes.entry(*a).or_insert_with(Coef::zero) += c * Coef::from_integer(*k);
            }
            charge += c * Coef::from_integer(f.charge as i64);
        }
        (atomes, charge)
    }

    pub fn est_equilibree(&self) -> bool {
        let (a, q) = self.bilan();
        a.values().all(Zero::is_zero) && q.is_zero()
    }

    /// Ce qui ne s'équilibre pas : « O : 2 à gauche, 1 à droite ».
    pub fn desequilibres(&self) -> Vec<String> {
        let mut v = Vec::new();
        let compte = |t: &[Terme], a: Option<Atome>| -> Coef {
            t.iter().map(|t| t.coef * Coef::from_integer(match a {
                Some(a) => t.espece.atomes.get(&a).copied().unwrap_or(0),
                None => t.espece.charge as i64,
            })).sum()
        };
        let mut atomes: Vec<Atome> = self.termes().flat_map(|t| t.espece.atomes.keys().copied()).collect();
        atomes.sort();
        atomes.dedup();
        for a in atomes {
            let (g, d) = (compte(&self.reactifs, Some(a)), compte(&self.produits, Some(a)));
            if g != d {
                v.push(format!("{} : {} à gauche, {} à droite", formule::symbole(a), nombre(g), nombre(d)));
            }
        }
        let (g, d) = (compte(&self.reactifs, None), compte(&self.produits, None));
        if g != d {
            v.push(format!("charge : {} à gauche, {} à droite", fmt_coef(g), fmt_coef(d)));
        }
        v
    }

    pub fn inverse(&self) -> Reaction {
        Reaction { reactifs: self.produits.clone(), produits: self.reactifs.clone(), fleche: self.fleche }
    }

    pub fn multiplier(&self, k: Coef) -> Reaction {
        if k.is_negative() {
            return self.inverse().multiplier(-k);
        }
        let m = |t: &[Terme]| t.iter().map(|t| Terme { coef: t.coef * k, ..t.clone() }).collect();
        Reaction { reactifs: m(&self.reactifs), produits: m(&self.produits), fleche: self.fleche }
    }

    /// Coefficient stœchiométrique d'une espèce (positif), et son côté.
    pub fn coefficient(&self, f: &Formule) -> Option<(Coef, bool)> {
        let trouve = |t: &[Terme]| t.iter().find(|t| t.espece == *f).or_else(|| t.iter().find(|t| t.espece.meme_espece(f))).map(|t| t.coef);
        trouve(&self.reactifs).map(|c| (c, true)).or_else(|| trouve(&self.produits).map(|c| (c, false)))
    }
}

/// `2`, `1/2`, `0`.
pub fn nombre(c: Coef) -> String {
    if c.is_integer() {
        c.numer().to_string()
    } else {
        format!("{}/{}", c.numer(), c.denom())
    }
}

fn fmt_coef(c: Coef) -> String {
    if c.is_integer() {
        format!("{:+}", c.numer()).replace("+0", "0")
    } else {
        format!("{:+}/{}", c.numer(), c.denom())
    }
}

/// Combinaison de réactions (loi de Hess) : `Σ kᵢ·Rᵢ`, les espèces présentes
/// des deux côtés se simplifient.
pub fn combiner(parts: &[(Coef, &Reaction)]) -> Reaction {
    let mut ordre: Vec<Formule> = Vec::new();
    let mut net: Vec<Coef> = Vec::new();
    for (k, r) in parts {
        for (c, f) in r.signes() {
            let i = match ordre.iter().position(|g| g == f) {
                Some(i) => i,
                None => {
                    ordre.push(f.clone());
                    net.push(Coef::zero());
                    ordre.len() - 1
                }
            };
            net[i] += *k * c;
        }
    }
    let mut reactifs = Vec::new();
    let mut produits = Vec::new();
    for (f, c) in ordre.into_iter().zip(net) {
        if c.is_negative() {
            reactifs.push(Terme { coef: -c, espece: f, ecrit: true });
        } else if c.is_positive() {
            produits.push(Terme { coef: c, espece: f, ecrit: true });
        }
    }
    let fleche = if parts.iter().all(|(_, r)| r.fleche == Fleche::Equilibre) { Fleche::Equilibre } else if parts.iter().all(|(_, r)| r.fleche == Fleche::Egal) { Fleche::Egal } else { Fleche::Simple };
    Reaction { reactifs, produits, fleche }
}

// ─── Lecture ─────────────────────────────────────────────────────────────

const FLECHES: [(&str, Fleche); 12] = [
    ("<=>", Fleche::Equilibre), ("<-->", Fleche::Equilibre), ("<->", Fleche::Equilibre), ("⇌", Fleche::Equilibre),
    ("⇄", Fleche::Equilibre), ("↔", Fleche::Equilibre), ("-->", Fleche::Simple), ("->", Fleche::Simple),
    ("→", Fleche::Simple), ("⟶", Fleche::Simple), ("=>", Fleche::Simple), ("=", Fleche::Egal),
];

pub fn est_reaction(t: &str) -> bool {
    FLECHES.iter().any(|(f, _)| t.contains(f))
}

pub fn lire(texte: &str) -> Result<Reaction, String> {
    let (p, f, fleche) = FLECHES.iter().find_map(|(f, k)| texte.find(f).map(|p| (p, *f, *k)))
        .ok_or_else(|| format!("« {texte} » : flèche attendue (->, →, <=>, ⇌ ou =)"))?;
    let gauche = &texte[..p];
    let droite = &texte[p + f.len()..];
    if FLECHES.iter().any(|(g, _)| droite.contains(g) && !(*g == "=" && f == "=>")) {
        return Err(format!("« {texte} » : une seule flèche par équation"));
    }
    let reactifs = termes(gauche, texte)?;
    let produits = termes(droite, texte)?;
    if reactifs.is_empty() && produits.is_empty() {
        return Err(format!("« {texte} » : équation vide"));
    }
    Ok(Reaction { reactifs, produits, fleche })
}

/// Découpe un côté en termes. Un `+` sépare deux espèces s'il est entouré
/// d'espaces, ou s'il est suivi directement d'une espèce (`H2+O2`) ; sinon
/// c'est une charge (`Na+ + Cl-`).
fn termes(cote: &str, texte: &str) -> Result<Vec<Terme>, String> {
    let car: Vec<char> = cote.chars().collect();
    let mut morceaux: Vec<String> = Vec::new();
    let mut courant = String::new();
    for (i, &c) in car.iter().enumerate() {
        if c == '+' && !courant.trim().is_empty() {
            let avant = i > 0 && car[i - 1].is_whitespace();
            let apres = car.get(i + 1).is_some_and(|c| c.is_whitespace());
            let suivi = car.get(i + 1).is_some_and(|&c| c.is_uppercase() || c.is_ascii_digit() || c == '(' || c == '[' || "⁰¹²³⁴⁵⁶⁷⁸⁹½⅓¼¾".contains(c));
            if (avant && apres) || suivi {
                morceaux.push(std::mem::take(&mut courant));
                continue;
            }
        }
        courant.push(c);
    }
    morceaux.push(courant);
    let morceaux: Vec<String> = morceaux.into_iter().map(|m| m.trim().to_string()).collect();
    if morceaux.len() == 1 && (morceaux[0].is_empty() || morceaux[0] == "∅") {
        return Ok(Vec::new());
    }
    morceaux.iter().map(|m| {
        if m.is_empty() {
            return Err(format!("« {texte} » : espèce manquante autour d'un « + »"));
        }
        let (coef, reste) = lire_coef(m);
        // Une formule, sinon un nom (« dioxyde de carbone », « eau(l) »).
        let espece = formule::lire(reste).or_else(|e| {
            let (corps, etat) = formule::separer_etat(reste);
            match super::noms::formule_de(corps) {
                Some(f) => formule::lire(&f).map(|x| x.avec_etat(etat.or(x.etat))),
                None => Err(e),
            }
        })?;
        Ok(Terme { coef: coef.unwrap_or_else(Coef::one), espece, ecrit: coef.is_some() })
    }).collect()
}

/// Coefficient devant une espèce : `2`, `1/2`, `½`, `0.5`, `2.5`.
fn lire_coef(t: &str) -> (Option<Coef>, &str) {
    let t = t.trim();
    for (c, v) in [('½', (1, 2)), ('⅓', (1, 3)), ('¼', (1, 4)), ('¾', (3, 4)), ('⅔', (2, 3))] {
        if let Some(r) = t.strip_prefix(c) {
            return (Some(Coef::new(v.0, v.1)), r.trim_start());
        }
    }
    let n = t.chars().take_while(|c| c.is_ascii_digit()).count();
    if n == 0 {
        return (None, t);
    }
    let entier: i64 = match t[..n].parse() {
        Ok(x) => x,
        Err(_) => return (None, t),
    };
    let mut reste = &t[n..];
    let mut coef = Coef::from_integer(entier);
    if let Some(r) = reste.strip_prefix('/') {
        let m = r.chars().take_while(|c| c.is_ascii_digit()).count();
        if let Ok(d) = r[..m].parse::<i64>() {
            if d != 0 {
                coef = Coef::new(entier, d);
                reste = &r[m..];
            }
        }
    } else if let Some(r) = reste.strip_prefix(['.', ',']) {
        let m = r.chars().take_while(|c| c.is_ascii_digit()).count();
        if m > 0 && m < 10 {
            if let Ok(frac) = r[..m].parse::<i64>() {
                let d = 10i64.pow(m as u32);
                coef = Coef::new(entier * d + frac, d);
                reste = &r[m..];
            }
        }
    }
    // « 2H2O » : le chiffre est un coefficient s'il est suivi d'une espèce.
    let suite = reste.trim_start();
    let espace = reste.starts_with(char::is_whitespace);
    if suite.starts_with(|c: char| c.is_uppercase() || c == '(' || c == '[' || c == 'e' || "⁰¹²³⁴⁵⁶⁷⁸⁹".contains(c))
        || espace && suite.starts_with(char::is_alphabetic)
    {
        (Some(coef), suite)
    } else {
        (None, t)
    }
}

// ─── Équilibrage ─────────────────────────────────────────────────────────

fn q(n: i64) -> BigRational {
    BigRational::from_integer(BigInt::from(n))
}

/// Base du noyau de `m` (lignes de longueur `n`), par élimination de Gauss
/// exacte.
pub fn noyau(m: &[Vec<BigRational>], n: usize) -> Vec<Vec<BigRational>> {
    let mut a: Vec<Vec<BigRational>> = m.to_vec();
    let mut pivots: Vec<usize> = Vec::new();
    let mut ligne = 0;
    for col in 0..n {
        let Some(p) = (ligne..a.len()).find(|&r| !a[r][col].is_zero()) else { continue };
        a.swap(ligne, p);
        let piv = a[ligne][col].clone();
        for x in a[ligne].iter_mut() {
            *x = &*x / &piv;
        }
        for r in 0..a.len() {
            if r != ligne && !a[r][col].is_zero() {
                let f = a[r][col].clone();
                for c in 0..n {
                    let v = &a[ligne][c] * &f;
                    a[r][c] -= v;
                }
            }
        }
        pivots.push(col);
        ligne += 1;
        if ligne == a.len() {
            break;
        }
    }
    let libres: Vec<usize> = (0..n).filter(|c| !pivots.contains(c)).collect();
    libres.iter().map(|&f| {
        let mut v = vec![BigRational::zero(); n];
        v[f] = BigRational::one();
        for (r, &p) in pivots.iter().enumerate() {
            v[p] = -a[r][f].clone();
        }
        v
    }).collect()
}

/// Plus petits entiers proportionnels à `v`.
fn entiers(v: &[BigRational]) -> Option<Vec<i64>> {
    let mut ppcm = BigInt::one();
    for x in v {
        ppcm = num_integer::Integer::lcm(&ppcm, x.denom());
    }
    let ent: Vec<BigInt> = v.iter().map(|x| (x * BigRational::from_integer(ppcm.clone())).to_integer()).collect();
    let mut g = BigInt::zero();
    for x in &ent {
        g = num_integer::Integer::gcd(&g, x);
    }
    if g.is_zero() {
        return None;
    }
    ent.iter().map(|x| (x / &g).to_i64()).collect()
}

/// Matrice de conservation : une ligne par atome, plus la charge.
fn matrice(especes: &[&Formule]) -> (Vec<Vec<BigRational>>, Vec<Atome>) {
    let mut atomes: Vec<Atome> = especes.iter().flat_map(|f| f.atomes.keys().copied()).collect();
    atomes.sort();
    atomes.dedup();
    let mut m: Vec<Vec<BigRational>> = atomes.iter().map(|a| especes.iter().map(|f| q(f.atomes.get(a).copied().unwrap_or(0))).collect()).collect();
    if especes.iter().any(|f| f.charge != 0) {
        m.push(especes.iter().map(|f| q(f.charge as i64)).collect());
    }
    (m, atomes)
}

/// Coefficients entiers `c` (avec signe) tels que `Σ cᵢ·espèceᵢ = 0`, le
/// premier positif ; `Err` si aucune solution ou plusieurs indépendantes.
pub fn combinaison_nulle(especes: &[&Formule], liens: &[(usize, usize, Coef)]) -> Result<Vec<i64>, usize> {
    let n = especes.len();
    let (mut m, _) = matrice(especes);
    // Rapports imposés : xᵢ·b − xⱼ·a = 0 pour xᵢ/xⱼ = a/b.
    for &(i, j, r) in liens {
        let mut l = vec![BigRational::zero(); n];
        l[i] = q(*r.denom());
        l[j] = -q(*r.numer());
        m.push(l);
    }
    let base = noyau(&m, n);
    if base.len() != 1 {
        return Err(base.len());
    }
    let mut v = entiers(&base[0]).ok_or(0usize)?;
    if v.first().is_some_and(|&x| x < 0) {
        v.iter_mut().for_each(|x| *x = -*x);
    }
    Ok(v)
}

pub fn equilibrer(r: &Reaction, texte: &str) -> Result<Reaction, String> {
    let especes: Vec<&Formule> = r.termes().map(|t| &t.espece).collect();
    let nr = r.reactifs.len();
    // Coefficients écrits : leurs rapports sont gardés.
    let ecrits: Vec<(usize, Coef)> = r.termes().enumerate().filter(|(_, t)| t.ecrit).map(|(i, t)| (i, t.coef)).collect();
    let liens: Vec<(usize, usize, Coef)> = ecrits.windows(2).map(|w| (w[0].0, w[1].0, w[0].1 / w[1].1)).collect();
    // Côté signé : réactifs +, produits −.
    let signees: Vec<Formule> = especes.iter().enumerate().map(|(i, f)| {
        let mut g = (*f).clone();
        if i >= nr {
            g.atomes.values_mut().for_each(|k| *k = -*k);
            g.charge = -g.charge;
        }
        g
    }).collect();
    let refs: Vec<&Formule> = signees.iter().collect();
    // Coefficients écrits faux : on les oublie. Plusieurs réactions
    // mêlées : les coefficients non écrits (1) départagent, du dernier au
    // premier, tant qu'il le faut.
    let mut resultat = combinaison_nulle(&refs, &liens);
    let mut gardes = !ecrits.is_empty();
    if resultat == Err(0) && !liens.is_empty() {
        resultat = combinaison_nulle(&refs, &[]);
        gardes = false;
    }
    if let (Err(k), Some(&(premier, c))) = (&resultat, ecrits.first()) {
        if *k > 1 {
            let mut plus = liens.clone();
            for (i, t) in r.termes().enumerate().collect::<Vec<_>>().into_iter().rev().filter(|(_, t)| !t.ecrit) {
                plus.push((premier, i, c / t.coef));
                match combinaison_nulle(&refs, &plus) {
                    Ok(v) => {
                        resultat = Ok(v);
                        break;
                    }
                    Err(0) => {
                        plus.pop();
                    }
                    Err(_) => {}
                }
            }
        }
    }
    let v = match resultat {
        Ok(v) => v,
        Err(0) => {
            let mut e = format!("impossible d'équilibrer « {texte} »");
            let seul = |dans: &[Terme], hors: &[Terme]| dans.iter().flat_map(|t| t.espece.par_element().into_keys()).find(|z| !hors.iter().any(|t| t.espece.contient(*z)));
            if let Some(z) = seul(&r.reactifs, &r.produits) {
                e += &format!(" : l'élément {} n'est que dans les réactifs", super::element::par_z(z as u32).map_or("?", |x| x.sym));
            } else if let Some(z) = seul(&r.produits, &r.reactifs) {
                e += &format!(" : l'élément {} n'est que dans les produits", super::element::par_z(z as u32).map_or("?", |x| x.sym));
            } else if !ecrits.is_empty() {
                e += " avec les coefficients écrits";
            } else {
                e += " : vérifiez les formules et les charges";
            }
            return Err(e);
        }
        Err(k) => {
            return Err(format!(
                "« {texte} » s'équilibre de plusieurs façons ({k} réactions indépendantes mélangées) : écrivez au moins un coefficient pour en choisir une, ou séparez les réactions"
            ));
        }
    };
    for (i, &x) in v.iter().enumerate() {
        let nom = especes[i].afficher();
        if x == 0 {
            return Err(format!("impossible d'équilibrer « {texte} » : {nom} ne participe pas à la réaction"));
        }
        if x < 0 {
            let cote = if i < nr { "des produits" } else { "des réactifs" };
            return Err(format!("impossible d'équilibrer « {texte} » : {nom} devrait être du côté {cote}"));
        }
    }
    // Les coefficients écrits gardent leur valeur (`H2 + 1/2 O2 -> H2O`).
    let echelle = match ecrits.first() {
        Some(&(i, c)) if gardes || ecrits.len() == 1 => c / Coef::from_integer(v[i]),
        _ => Coef::one(),
    };
    let pose = |t: &Terme, k: i64| Terme { coef: Coef::from_integer(k) * echelle, espece: t.espece.clone(), ecrit: true };
    Ok(Reaction {
        reactifs: r.reactifs.iter().zip(&v[..nr]).map(|(t, &k)| pose(t, k)).collect(),
        produits: r.produits.iter().zip(&v[nr..]).map(|(t, &k)| pose(t, k)).collect(),
        fleche: r.fleche,
    })
}

/// Équation formée avec des espèces dont le côté n'est pas fixé : le signe
/// des coefficients le décide. La première espèce est un réactif.
pub fn equation_libre(especes: &[Formule], fleche: Fleche) -> Result<Reaction, String> {
    let refs: Vec<&Formule> = especes.iter().collect();
    let v = combinaison_nulle(&refs, &[]).map_err(|k| if k == 0 {
        "aucune équation ne relie ces espèces".to_string()
    } else {
        "plusieurs équations possibles relient ces espèces".to_string()
    })?;
    let mut reactifs = Vec::new();
    let mut produits = Vec::new();
    for (f, &k) in especes.iter().zip(&v) {
        let t = Terme { coef: Coef::from_integer(k.abs()), espece: f.clone(), ecrit: true };
        match k.signum() {
            1 => reactifs.push(t),
            -1 => produits.push(t),
            _ => {}
        }
    }
    Ok(Reaction { reactifs, produits, fleche })
}

// ─── Avancement ──────────────────────────────────────────────────────────

pub struct Avancement {
    /// Quantités initiales (mol) dans l'ordre réactifs puis produits ;
    /// `INFINITY` : en excès.
    pub initial: Vec<f64>,
    pub xmax: f64,
    /// Indices (dans les réactifs) des réactifs limitants.
    pub limitants: Vec<usize>,
    pub final_: Vec<f64>,
}

pub fn avancement(r: &Reaction, initial: &[f64]) -> Result<Avancement, String> {
    let nr = r.reactifs.len();
    let mut xmax = f64::INFINITY;
    for (t, &n) in r.reactifs.iter().zip(initial) {
        if n < 0.0 {
            return Err(format!("quantité négative pour {}", t.espece.afficher()));
        }
        let nu = t.coef.to_f64().unwrap_or(1.0);
        xmax = xmax.min(n / nu);
    }
    if !xmax.is_finite() {
        return Err("tous les réactifs sont en excès : donnez la quantité d'au moins un réactif".into());
    }
    let limitants: Vec<usize> = r.reactifs.iter().zip(initial).enumerate()
        .filter(|(_, (t, &n))| n.is_finite() && (n / t.coef.to_f64().unwrap_or(1.0) - xmax).abs() <= 1e-12 * xmax.abs().max(1e-300))
        .map(|(i, _)| i).collect();
    let final_: Vec<f64> = r.termes().zip(initial).enumerate().map(|(i, (t, &n))| {
        let nu = t.coef.to_f64().unwrap_or(1.0);
        if i < nr {
            let reste = n - nu * xmax;
            if limitants.contains(&i) { 0.0 } else { reste }
        } else {
            n + nu * xmax
        }
    }).collect();
    Ok(Avancement { initial: initial.to_vec(), xmax, limitants, final_ })
}

/// Tableau d'avancement en texte, quantités en `unite` (divisées par
/// `facteur`).
pub fn tableau(r: &Reaction, a: &Avancement, facteur: f64, unite: &str) -> String {
    let nr = r.reactifs.len();
    let q = |n: f64| if n.is_finite() { format!("{} {unite}", fmt_nombre(arrondi(n / facteur))) } else { "excès".to_string() };
    let mut colonnes: Vec<[String; 4]> = Vec::new();
    for (i, t) in r.termes().enumerate() {
        let nu = t.coef;
        let x = if nu.is_one() { "x".to_string() } else { format!("{}x", texte_coef(nu).trim()) };
        let n0 = a.initial[i];
        let en_cours = if !n0.is_finite() {
            "excès".into()
        } else if n0 == 0.0 {
            if i < nr { format!("−{x}") } else { x }
        } else {
            format!("{} {} {x}", fmt_nombre(arrondi(n0 / facteur)), if i < nr { "−" } else { "+" })
        };
        colonnes.push([format!("{}{}", texte_coef(nu), t.espece.afficher()), q(n0), en_cours, q(a.final_[i])]);
    }
    let titres = ["Équation", "État initial", "En cours", "État final"];
    let larg_titre = titres.iter().map(|t| t.chars().count()).max().unwrap_or(0);
    let largeurs: Vec<usize> = colonnes.iter().map(|c| c.iter().map(|s| s.chars().count()).max().unwrap_or(0)).collect();
    let mut s = String::new();
    for (l, titre) in titres.iter().enumerate() {
        let mut ligne = format!("{titre:<larg_titre$}");
        for (k, c) in colonnes.iter().enumerate() {
            let sep = if l == 0 {
                if k == 0 { "   " } else if k == nr { if r.fleche == Fleche::Equilibre { " ⇌ " } else { " → " } } else { " + " }
            } else {
                "   "
            };
            let w = largeurs[k];
            let cellule = &c[l];
            let pad = w.saturating_sub(cellule.chars().count());
            ligne.push_str(sep);
            ligne.push_str(cellule);
            ligne.push_str(&" ".repeat(pad));
        }
        s.push_str(ligne.trim_end());
        s.push('\n');
    }
    let lim: Vec<String> = a.limitants.iter().map(|&i| r.reactifs[i].espece.afficher()).collect();
    let quoi = match lim.len() {
        0 => String::new(),
        1 => format!(" ; réactif limitant : {}", lim[0]),
        _ if lim.len() == nr => " ; mélange stœchiométrique".to_string(),
        _ => format!(" ; réactifs limitants : {}", lim.join(", ")),
    };
    s.push_str(&format!("x max = {}{quoi}", q(a.xmax)));
    s
}

/// Arrondi d'affichage : enlève le bruit des calculs en virgule flottante.
fn arrondi(x: f64) -> f64 {
    if x == 0.0 || !x.is_finite() {
        return x;
    }
    let e = x.abs().log10().floor() as i32;
    let k = 10f64.powi(10 - e);
    (x * k).round() / k
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eq(t: &str) -> String {
        let r = lire(t).unwrap_or_else(|e| panic!("{t} : {e}"));
        equilibrer(&r, t).unwrap_or_else(|e| panic!("{t} : {e}")).afficher()
    }

    #[test]
    fn equilibrages() {
        assert_eq!(eq("H2 + O2 -> H2O"), "2 H₂ + O₂ → 2 H₂O");
        assert_eq!(eq("Fe + O2 -> Fe2O3"), "4 Fe + 3 O₂ → 2 Fe₂O₃");
        assert_eq!(eq("C3H8 + O2 -> CO2 + H2O"), "C₃H₈ + 5 O₂ → 3 CO₂ + 4 H₂O");
        assert_eq!(eq("MnO4- + Fe2+ + H+ -> Mn2+ + Fe3+ + H2O"), "MnO₄⁻ + 5 Fe²⁺ + 8 H⁺ → Mn²⁺ + 5 Fe³⁺ + 4 H₂O");
        assert_eq!(eq("Cu + NO3- + H+ -> Cu2+ + NO + H2O"), "3 Cu + 2 NO₃⁻ + 8 H⁺ → 3 Cu²⁺ + 2 NO + 4 H₂O");
        assert_eq!(eq("Na+ + Cl- -> NaCl"), "Na⁺ + Cl⁻ → NaCl");
        assert_eq!(eq("H2+O2->H2O"), "2 H₂ + O₂ → 2 H₂O");
        assert_eq!(eq("N2 + H2 <=> NH3"), "N₂ + 3 H₂ ⇌ 2 NH₃");
        assert_eq!(eq("Fe3+ + e- = Fe2+"), "Fe³⁺ + e⁻ = Fe²⁺");
        assert_eq!(eq("CuSO4·5H2O -> CuSO4 + H2O"), "CuSO₄·5H₂O → CuSO₄ + 5 H₂O");
        assert_eq!(eq("K4[Fe(CN)6] + KMnO4 + H2SO4 -> KHSO4 + Fe2(SO4)3 + MnSO4 + HNO3 + CO2 + H2O"),
            "10 K₄[Fe(CN)₆] + 122 KMnO₄ + 299 H₂SO₄ → 162 KHSO₄ + 5 Fe₂(SO₄)₃ + 122 MnSO₄ + 60 HNO₃ + 60 CO₂ + 188 H₂O");
        // Coefficients écrits : gardés.
        assert_eq!(eq("H2 + 1/2 O2 -> H2O"), "H₂ + 1/2 O₂ → H₂O");
        assert!(equilibrer(&lire("C + O2 -> CO + CO2").unwrap(), "").unwrap_err().contains("plusieurs façons"));
        assert!(equilibrer(&lire("Fe -> O2").unwrap(), "").unwrap_err().contains("que dans les réactifs"));
        assert!(equilibrer(&lire("H2O -> H2 + O2 + He").unwrap(), "").is_err());
    }

    #[test]
    fn verifications() {
        let r = lire("2 H2 + O2 -> 2 H2O").unwrap();
        assert!(r.est_equilibree());
        let r = lire("H2 + O2 -> H2O").unwrap();
        assert!(!r.est_equilibree());
        assert_eq!(r.desequilibres(), vec!["O : 2 à gauche, 1 à droite".to_string()]);
    }

    #[test]
    fn hess() {
        let a = lire("C + O2 -> CO2").unwrap();
        let b = lire("CO + 1/2 O2 -> CO2").unwrap();
        let c = combiner(&[(Coef::one(), &a), (-Coef::one(), &b)]);
        assert_eq!(c.afficher(), "C + 1/2 O₂ → CO");
    }

    #[test]
    fn avancements() {
        let r = lire("2 H2 + O2 -> 2 H2O").unwrap();
        let a = avancement(&r, &[3.0, 1.0, 0.0]).unwrap();
        assert_eq!(a.xmax, 1.0);
        assert_eq!(a.limitants, vec![1]);
        assert_eq!(a.final_, vec![1.0, 0.0, 2.0]);
        let t = tableau(&r, &a, 1.0, "mol");
        assert!(t.contains("x max = 1 mol ; réactif limitant : O₂"), "{t}");
        assert!(t.contains("3 − 2x"), "{t}");
    }
}
