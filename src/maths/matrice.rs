//! Matrices et vecteurs : vraies valeurs Fari (`matrice([[1, 2], [3, 4]])`,
//! `vecteur(1, 2, 3)`), avec `+ - * /`, `**` (puissances, inverse pour -1),
//! `ᵀ`, `×` (produit vectoriel), indices `M[i, j]`.
//!
//! Les coefficients sont des nombres de la tour (entiers, fractions, réels,
//! complexes) ou des expressions : déterminant, inverse, rang, noyau,
//! systèmes, polynôme caractéristique et éléments propres sont exacts quand
//! les coefficients le sont. Les décompositions LU, QR, Cholesky et les
//! valeurs propres approchées (Hessenberg + QR de Francis, Jacobi pour les
//! symétriques) travaillent en flottants.
//!
//! Comme les listes, une matrice est partagée par référence : `B <- A` puis
//! `B[1, 1] <- 0` modifie aussi `A` (`copie(A)` pour une copie).

// Les calculs de matrices se lisent mieux avec des indices.
#![allow(clippy::needless_range_loop)]

use std::sync::{Arc, Mutex};

use num_complex::Complex64;
use num_rational::BigRational;
use num_traits::{Signed, Zero};

use crate::ast::BinOp;
use crate::error::{FariError, FariResult};
use crate::maths::{nombre, sym};
use crate::value::{FariList, Value, Verrou as _};

#[derive(Clone, Debug)]
pub struct Mat {
    pub l: usize,
    pub c: usize,
    /// Coefficients ligne par ligne.
    pub d: Vec<Value>,
    /// Vecteur (colonne) plutôt que matrice n×1.
    pub vecteur: bool,
}

#[derive(Clone, Debug)]
pub struct FariMatrice(pub Arc<Mutex<Mat>>);

fn err(msg: impl Into<String>) -> FariError { FariError::new(msg) }

impl Mat {
    pub fn new(l: usize, c: usize, d: Vec<Value>) -> Mat { Mat { l, c, d, vecteur: false } }
    pub fn vecteur(d: Vec<Value>) -> Mat { Mat { l: d.len(), c: 1, d, vecteur: true } }
    pub fn zeros(l: usize, c: usize) -> Mat { Mat::new(l, c, vec![Value::Int(0); l * c]) }
    pub fn identite(n: usize) -> Mat {
        let mut m = Mat::zeros(n, n);
        for i in 0..n { m.d[i * n + i] = Value::Int(1); }
        m
    }
    pub fn get(&self, i: usize, j: usize) -> &Value { &self.d[i * self.c + j] }
    pub fn set(&mut self, i: usize, j: usize, v: Value) { self.d[i * self.c + j] = v; }
    pub fn lignes(&self) -> Vec<Vec<Value>> {
        (0..self.l).map(|i| self.d[i * self.c..(i + 1) * self.c].to_vec()).collect()
    }
    pub fn depuis_lignes(lignes: Vec<Vec<Value>>) -> Mat {
        let l = lignes.len();
        let c = lignes.first().map_or(0, Vec::len);
        Mat::new(l, c, lignes.into_iter().flatten().collect())
    }
    pub fn transposee(&self) -> Mat {
        let mut d = Vec::with_capacity(self.d.len());
        for j in 0..self.c { for i in 0..self.l { d.push(self.get(i, j).clone()); } }
        Mat::new(self.c, self.l, d)
    }
    pub fn carree(&self) -> bool { self.l == self.c }
    pub fn en_valeur(self) -> Value { Value::Matrice(FariMatrice(Arc::new(Mutex::new(self)))) }

    /// Coefficients flottants (None si l'un n'est pas un réel).
    pub fn f64s(&self) -> Option<Vec<Vec<f64>>> {
        (0..self.l).map(|i| (0..self.c).map(|j| reel(self.get(i, j))).collect()).collect()
    }
    pub fn complexes(&self) -> Option<Vec<Vec<Complex64>>> {
        (0..self.l).map(|i| (0..self.c).map(|j| complexe(self.get(i, j))).collect()).collect()
    }
    fn exacte(&self) -> bool { self.d.iter().all(|v| nombre::est_exact(v) || matches!(v, Value::Sym(_))) }
}

fn reel(v: &Value) -> Option<f64> {
    match v {
        Value::Sym(s) => s.evaluer(&|_| None),
        autre => nombre::reel(autre),
    }
}

fn complexe(v: &Value) -> Option<Complex64> {
    match v {
        Value::Sym(s) => s.constante(),
        autre => nombre::complexe_de(autre),
    }
}

pub fn lire(v: &Value) -> Option<Mat> {
    match v { Value::Matrice(m) => Some(m.0.verrou().clone()), _ => None }
}

/// Coefficient acceptable dans une matrice : nombre ou expression.
pub fn coefficient_valide(v: &Value) -> bool { nombre::est_nombre(v) || matches!(v, Value::Sym(_)) || matches!(v, Value::Bool(_)) }

// ─── Arithmétique des coefficients ───────────────────────────────────────

fn ar(op: BinOp, a: &Value, b: &Value) -> FariResult<Value> {
    let r = crate::maths::arith(&op, a, b)?;
    Ok(simplifier_coef(r))
}

/// Simplifie un coefficient symbolique (√2·√2 → 2…).
fn simplifier_coef(v: Value) -> Value {
    match v {
        Value::Sym(s) => sym::vers_valeur(sym::calcul::simplifier(&s)),
        autre => autre,
    }
}

fn add(a: &Value, b: &Value) -> FariResult<Value> { ar(BinOp::Add, a, b) }
fn sub(a: &Value, b: &Value) -> FariResult<Value> { ar(BinOp::Sub, a, b) }
fn mul(a: &Value, b: &Value) -> FariResult<Value> { ar(BinOp::Mul, a, b) }
fn div(a: &Value, b: &Value) -> FariResult<Value> {
    // Division exacte entre entiers (fractions), pas décimale.
    if nombre::est_entier(a) && nombre::est_entier(b) {
        let (x, y) = (nombre::exact(a).unwrap_or_default(), nombre::exact(b).unwrap_or_default());
        if y.is_zero() { return Err(err("Division par zéro.")); }
        return Ok(nombre::rationnel(x / y));
    }
    ar(BinOp::Div, a, b)
}
fn neg(a: &Value) -> FariResult<Value> { ar(BinOp::Mul, &Value::Int(-1), a) }

pub fn est_nul(v: &Value) -> bool {
    match v {
        Value::Sym(s) => s.est_zero() || sym::calcul::simplifier(s).est_zero(),
        autre => nombre::est_zero(autre) || matches!(autre, Value::Bool(false)),
    }
}

fn module(v: &Value) -> f64 { complexe(v).map_or(0.0, |c| c.norm()) }

// ─── Opérations ──────────────────────────────────────────────────────────

/// Opération dont l'un des opérandes au moins est une matrice.
pub fn operer(op: &BinOp, a: &Value, b: &Value) -> Option<FariResult<Value>> {
    let (ma, mb) = (lire(a), lire(b));
    if ma.is_none() && mb.is_none() { return None; }
    Some(match (op, ma, mb) {
        (BinOp::Add | BinOp::Sub, Some(x), Some(y)) => terme_a_terme(op, &x, &y),
        (BinOp::Mul, Some(x), Some(y)) => produit(&x, &y),
        (BinOp::Croix, Some(x), Some(y)) => {
            if x.vecteur && y.vecteur { vectoriel(&x, &y) } else { produit(&x, &y) }
        }
        (BinOp::Mul | BinOp::Croix, Some(x), None) => scalaire(&x, b, BinOp::Mul, false),
        (BinOp::Mul | BinOp::Croix, None, Some(y)) => scalaire(&y, a, BinOp::Mul, true),
        (BinOp::Pow, None, Some(_)) => Err(err("Un nombre ne s'élève pas à une puissance matricielle (voir exp_matrice).")),
        (BinOp::Div, Some(x), None) => scalaire(&x, b, BinOp::Div, false),
        (BinOp::Div, Some(x), Some(y)) => inverse(&y).and_then(|iy| match lire(&iy) {
            Some(iy) => produit(&x, &iy),
            None => Err(err("Division par une matrice non inversible.")),
        }),
        (BinOp::Pow, Some(x), None) => puissance(&x, b),
        (BinOp::Pow, Some(_), Some(_)) => Err(err("Puissance d'une matrice : exposant entier attendu.")),
        (BinOp::Eq, Some(x), Some(y)) => Ok(Value::Bool(egales(&x, &y))),
        (BinOp::Add | BinOp::Sub, _, _) => Err(err("On n'ajoute pas un nombre à une matrice (utiliser k·identite(n)).")),
        _ => Err(err("Opération impossible sur une matrice.")),
    })
}

/// `a × b` : produit vectoriel de deux vecteurs, produit ordinaire sinon.
pub fn croix(a: &Value, b: &Value) -> FariResult<Value> {
    match operer(&BinOp::Croix, a, b) {
        Some(r) => r,
        // Produit ordinaire ; son erreur cite l'opérateur écrit.
        None => a.mul(b).map_err(|e| {
            let (ta, tb) = (a.type_name(), b.type_name());
            if e.message == format!("Opération '*' invalide entre {ta} et {tb}") {
                FariError::new(format!("Opération '×' invalide entre {ta} et {tb}"))
            } else {
                e
            }
        }),
    }
}

pub fn egales(x: &Mat, y: &Mat) -> bool {
    x.l == y.l && x.c == y.c && x.d.iter().zip(&y.d).all(|(a, b)| match (a, b) {
        (Value::Sym(p), Value::Sym(q)) => sym::egales(p, q),
        _ => nombre::egal(a, b).unwrap_or_else(|| a.compare_eq(b)),
    })
}

fn terme_a_terme(op: &BinOp, x: &Mat, y: &Mat) -> FariResult<Value> {
    if x.l != y.l || x.c != y.c {
        return Err(err(format!("Dimensions incompatibles : {}×{} et {}×{}.", x.l, x.c, y.l, y.c)));
    }
    let d: FariResult<Vec<Value>> = x.d.iter().zip(&y.d).map(|(a, b)| ar(op.clone(), a, b)).collect();
    Ok(Mat { l: x.l, c: x.c, d: d?, vecteur: x.vecteur && y.vecteur }.en_valeur())
}

fn scalaire(m: &Mat, k: &Value, op: BinOp, gauche: bool) -> FariResult<Value> {
    if !coefficient_valide(k) { return Err(err(format!("Matrice et {} : opération impossible.", k.type_name()))); }
    let d: FariResult<Vec<Value>> = m.d.iter().map(|a| match (&op, gauche) {
        (BinOp::Div, _) => div(a, k),
        (_, true) => mul(k, a),
        _ => mul(a, k),
    }).collect();
    Ok(Mat { d: d?, ..m.clone() }.en_valeur())
}

/// Produit matriciel ; vecteur·vecteur = produit scalaire.
pub fn produit(x: &Mat, y: &Mat) -> FariResult<Value> {
    if x.vecteur && y.vecteur {
        return produit_scalaire(x, y);
    }
    if x.c != y.l {
        return Err(err(format!("Produit impossible : {}×{} fois {}×{} (colonnes ≠ lignes).", x.l, x.c, y.l, y.c)));
    }
    let mut d = Vec::with_capacity(x.l * y.c);
    for i in 0..x.l {
        for j in 0..y.c {
            let mut s = Value::Int(0);
            for k in 0..x.c { s = add(&s, &mul(x.get(i, k), y.get(k, j))?)?; }
            d.push(s);
        }
    }
    Ok(Mat { l: x.l, c: y.c, d, vecteur: y.vecteur }.en_valeur())
}

pub fn produit_scalaire(x: &Mat, y: &Mat) -> FariResult<Value> {
    if x.d.len() != y.d.len() { return Err(err("Produit scalaire : vecteurs de tailles différentes.")); }
    let mut s = Value::Int(0);
    for (a, b) in x.d.iter().zip(&y.d) {
        // Conjugué pour les complexes (produit hermitien).
        let a = match a { Value::Complexe(c) => Value::Complexe(c.conj()), autre => autre.clone() };
        s = add(&s, &mul(&a, b)?)?;
    }
    Ok(s)
}

pub fn vectoriel(x: &Mat, y: &Mat) -> FariResult<Value> {
    if x.d.len() != 3 || y.d.len() != 3 { return Err(err("Produit vectoriel : vecteurs de dimension 3 attendus.")); }
    let (a, b) = (&x.d, &y.d);
    let comp = |i: usize, j: usize| -> FariResult<Value> { sub(&mul(&a[i], &b[j])?, &mul(&a[j], &b[i])?) };
    Ok(Mat::vecteur(vec![comp(1, 2)?, comp(2, 0)?, comp(0, 1)?]).en_valeur())
}

fn puissance(m: &Mat, k: &Value) -> FariResult<Value> {
    if !m.carree() { return Err(err("Puissance d'une matrice non carrée.")); }
    let Some(n) = k.to_int().filter(|_| nombre::est_entier(k)) else {
        return Err(err("Puissance de matrice : exposant entier attendu."));
    };
    let mut base = if n < 0 { lire(&inverse(m)?).ok_or_else(|| err("inverse"))? } else { m.clone() };
    let mut e = n.unsigned_abs();
    let mut r = Mat::identite(m.l);
    while e > 0 {
        if e & 1 == 1 { r = lire(&produit(&r, &base)?).ok_or_else(|| err("produit"))?; }
        e >>= 1;
        if e > 0 { base = lire(&produit(&base, &base)?).ok_or_else(|| err("produit"))?; }
    }
    Ok(r.en_valeur())
}

pub fn oppose(m: &Mat) -> FariResult<Value> {
    let d: FariResult<Vec<Value>> = m.d.iter().map(neg).collect();
    Ok(Mat { d: d?, ..m.clone() }.en_valeur())
}

// ─── Élimination de Gauss ────────────────────────────────────────────────

/// Échelonne (forme réduite si `reduite`) ; renvoie les colonnes pivots, le
/// nombre d'échanges et le produit des pivots (pour le déterminant).
fn eliminer(m: &mut Mat, ncols: usize, reduite: bool) -> FariResult<(Vec<usize>, usize, Value)> {
    let exacte = m.exacte();
    let mut pivots = Vec::new();
    let mut echanges = 0;
    let mut prod = Value::Int(1);
    let mut r = 0;
    for c in 0..ncols {
        if r >= m.l { break; }
        let p = if exacte {
            (r..m.l).find(|&i| !est_nul(m.get(i, c)))
        } else {
            (r..m.l).max_by(|&a, &b| module(m.get(a, c)).partial_cmp(&module(m.get(b, c))).unwrap_or(std::cmp::Ordering::Equal))
                .filter(|&i| module(m.get(i, c)) > 1e-12)
        };
        let Some(p) = p else { continue };
        if p != r {
            for j in 0..m.c { m.d.swap(r * m.c + j, p * m.c + j); }
            echanges += 1;
        }
        let piv = m.get(r, c).clone();
        prod = mul(&prod, &piv)?;
        // Ligne pivot normalisée.
        for j in 0..m.c {
            let v = div(m.get(r, j), &piv)?;
            m.set(r, j, v);
        }
        let debut = if reduite { 0 } else { r + 1 };
        for i in debut..m.l {
            if i == r { continue; }
            let f = m.get(i, c).clone();
            if est_nul(&f) { continue; }
            for j in 0..m.c {
                let v = sub(m.get(i, j), &mul(&f, m.get(r, j))?)?;
                m.set(i, j, v);
            }
        }
        pivots.push(c);
        r += 1;
    }
    Ok((pivots, echanges, prod))
}

pub fn determinant(m: &Mat) -> FariResult<Value> {
    if !m.carree() { return Err(err(format!("Déterminant d'une matrice non carrée ({}×{}).", m.l, m.c))); }
    if m.l == 0 { return Ok(Value::Int(1)); }
    // Expressions : développement (sans division) jusqu'à 4×4.
    if m.d.iter().any(|v| matches!(v, Value::Sym(_))) && m.l <= 4 {
        return determinant_cofacteurs(m).map(simplifier_coef);
    }
    let mut a = m.clone();
    let (pivots, echanges, prod) = eliminer(&mut a, m.c, false)?;
    if pivots.len() < m.l { return Ok(if m.exacte() { Value::Int(0) } else { Value::Float(0.0) }); }
    let d = if echanges % 2 == 1 { neg(&prod)? } else { prod };
    Ok(simplifier_coef(d))
}

fn determinant_cofacteurs(m: &Mat) -> FariResult<Value> {
    if m.l == 1 { return Ok(m.d[0].clone()); }
    if m.l == 2 { return sub(&mul(m.get(0, 0), m.get(1, 1))?, &mul(m.get(0, 1), m.get(1, 0))?); }
    let mut s = Value::Int(0);
    for j in 0..m.c {
        let a = m.get(0, j);
        if est_nul(a) { continue; }
        let mineur = sous_matrice(m, 0, j);
        let t = mul(a, &determinant_cofacteurs(&mineur)?)?;
        s = if j % 2 == 0 { add(&s, &t)? } else { sub(&s, &t)? };
    }
    Ok(s)
}

fn sous_matrice(m: &Mat, li: usize, cj: usize) -> Mat {
    let mut d = Vec::with_capacity((m.l - 1) * (m.c - 1));
    for i in 0..m.l {
        if i == li { continue; }
        for j in 0..m.c { if j != cj { d.push(m.get(i, j).clone()); } }
    }
    Mat::new(m.l - 1, m.c - 1, d)
}

pub fn inverse(m: &Mat) -> FariResult<Value> {
    if !m.carree() { return Err(err(format!("Inverse d'une matrice non carrée ({}×{}).", m.l, m.c))); }
    let n = m.l;
    let mut aug = Mat::zeros(n, 2 * n);
    for i in 0..n {
        for j in 0..n { aug.set(i, j, m.get(i, j).clone()); }
        aug.set(i, n + i, Value::Int(1));
    }
    let (pivots, _, _) = eliminer(&mut aug, n, true)?;
    if pivots.len() < n { return Err(err("Matrice non inversible (déterminant nul).")); }
    let mut d = Vec::with_capacity(n * n);
    for i in 0..n { for j in 0..n { d.push(simplifier_coef(aug.get(i, n + j).clone())); } }
    Ok(Mat::new(n, n, d).en_valeur())
}

pub fn echelonnee(m: &Mat) -> FariResult<(Mat, Vec<usize>)> {
    let mut a = m.clone();
    a.vecteur = false;
    let (p, _, _) = eliminer(&mut a, m.c, true)?;
    for v in a.d.iter_mut() { *v = simplifier_coef(v.clone()); }
    Ok((a, p))
}

pub fn rang(m: &Mat) -> FariResult<usize> { Ok(echelonnee(m)?.1.len()) }

/// Base du noyau (vecteurs colonnes).
pub fn noyau(m: &Mat) -> FariResult<Vec<Mat>> {
    let (r, pivots) = echelonnee(m)?;
    let libres: Vec<usize> = (0..m.c).filter(|j| !pivots.contains(j)).collect();
    let mut base = Vec::new();
    for &f in &libres {
        let mut v = vec![Value::Int(0); m.c];
        v[f] = Value::Int(1);
        for (ligne, &p) in pivots.iter().enumerate() {
            v[p] = neg(r.get(ligne, f))?;
        }
        base.push(Mat::vecteur(v.into_iter().map(simplifier_coef).collect()));
    }
    Ok(base)
}

/// Base de l'image (colonnes pivots de la matrice d'origine).
pub fn image(m: &Mat) -> FariResult<Vec<Mat>> {
    let (_, pivots) = echelonnee(m)?;
    Ok(pivots.iter().map(|&j| Mat::vecteur((0..m.l).map(|i| m.get(i, j).clone()).collect())).collect())
}

/// Solution de A·x = b : unique (vecteur) ; erreur si aucune ou une infinité.
pub fn resoudre(a: &Mat, b: &Mat) -> FariResult<Value> {
    if b.l != a.l { return Err(err("resoudre(A, b) : b doit avoir autant de lignes que A.")); }
    let mut aug = Mat::zeros(a.l, a.c + b.c);
    for i in 0..a.l {
        for j in 0..a.c { aug.set(i, j, a.get(i, j).clone()); }
        for j in 0..b.c { aug.set(i, a.c + j, b.get(i, j).clone()); }
    }
    let (pivots, _, _) = eliminer(&mut aug, a.c, true)?;
    for i in pivots.len()..a.l {
        if (0..b.c).any(|j| !est_nul(aug.get(i, a.c + j))) { return Err(err("Système incompatible : aucune solution.")); }
    }
    if pivots.len() < a.c { return Err(err("Système à infinité de solutions (utiliser noyau(A) pour les décrire).")); }
    let mut d = Vec::with_capacity(a.c * b.c);
    for i in 0..a.c { for j in 0..b.c { d.push(simplifier_coef(aug.get(i, a.c + j).clone())); } }
    Ok(Mat { l: a.c, c: b.c, d, vecteur: b.vecteur }.en_valeur())
}

pub fn trace(m: &Mat) -> FariResult<Value> {
    if !m.carree() { return Err(err("Trace d'une matrice non carrée.")); }
    let mut s = Value::Int(0);
    for i in 0..m.l { s = add(&s, m.get(i, i))?; }
    Ok(s)
}

pub fn comatrice(m: &Mat) -> FariResult<Mat> {
    if !m.carree() { return Err(err("Comatrice d'une matrice non carrée.")); }
    let n = m.l;
    let mut d = Vec::with_capacity(n * n);
    for i in 0..n {
        for j in 0..n {
            let det = if n == 1 { Value::Int(1) } else { determinant(&sous_matrice(m, i, j))? };
            d.push(if (i + j) % 2 == 0 { det } else { neg(&det)? });
        }
    }
    Ok(Mat::new(n, n, d))
}

/// Polynôme caractéristique det(x·I − A) (Faddeev–Le Verrier), en `x`.
pub fn polynome_caracteristique(m: &Mat, x: &sym::Sym) -> FariResult<sym::Sym> {
    if !m.carree() { return Err(err("Polynôme caractéristique d'une matrice non carrée.")); }
    let n = m.l;
    // c_n = 1 ; M_0 = 0 ; M_k = A·M_(k−1) + c_(n−k+1)·I ; c_(n−k) = −tr(A·M_k)/k
    let mut coefs = vec![Value::Int(0); n + 1];
    coefs[n] = Value::Int(1);
    let mut mk = Mat::zeros(n, n);
    for k in 1..=n {
        let am = lire(&produit(m, &mk)?).ok_or_else(|| err("produit"))?;
        let mut nouvelle = am.clone();
        for i in 0..n {
            let v = add(am.get(i, i), &coefs[n - k + 1])?;
            nouvelle.set(i, i, v);
        }
        mk = nouvelle;
        let amk = lire(&produit(m, &mk)?).ok_or_else(|| err("produit"))?;
        let t = trace(&amk)?;
        coefs[n - k] = neg(&div(&t, &Value::Int(k as i64))?)?;
    }
    let termes: Option<Vec<sym::Sym>> = coefs.iter().enumerate().map(|(i, c)| {
        Some(sym::fois(sym::depuis_valeur(c)?, sym::puissance(x.clone(), sym::n(i as i64))))
    }).collect();
    Ok(sym::calcul::simplifier(&sym::somme(termes.ok_or_else(|| err("coefficients non numériques"))?)))
}

/// Valeurs propres (avec multiplicité), exactes si possible.
pub fn valeurs_propres(m: &Mat) -> FariResult<Vec<Value>> {
    if !m.carree() { return Err(err("Valeurs propres d'une matrice non carrée.")); }
    let x = sym::var("λ");
    if m.d.iter().all(nombre::est_exact) {
        let p = polynome_caracteristique(m, &x)?;
        if let Some(pq) = sym::poly::PolyQ::depuis_sym(&p, &x) {
            let (_, facteurs) = pq.factoriser();
            let mut res = Vec::new();
            for (f, mult) in facteurs {
                let racines: Vec<sym::Sym> = if f.degre() <= 2 {
                    sym::resoudre::resoudre(&f.vers_sym(&x), &x, true).map_err(err)?
                } else {
                    f.racines_approchees().into_iter().map(sym::resoudre::complexe_sym).collect()
                };
                for r in racines { for _ in 0..mult { res.push(sym::vers_valeur(r.clone())); } }
            }
            return Ok(res);
        }
    }
    let Some(a) = m.f64s() else {
        // Coefficients symboliques : racines du polynôme caractéristique.
        let p = polynome_caracteristique(m, &x)?;
        let r = sym::resoudre::resoudre(&p, &x, true).map_err(err)?;
        return Ok(r.into_iter().map(sym::vers_valeur).collect());
    };
    let vp = if symetrique_f64(&a) {
        jacobi(&a).0.into_iter().map(|v| Complex64::new(v, 0.0)).collect()
    } else {
        valeurs_propres_qr(a)?
    };
    let mut vp = vp;
    vp.sort_by(|p, q| p.re.partial_cmp(&q.re).unwrap_or(std::cmp::Ordering::Equal).then(p.im.partial_cmp(&q.im).unwrap_or(std::cmp::Ordering::Equal)));
    Ok(vp.into_iter().map(|z| if z.im.abs() < 1e-12 * z.re.abs().max(1.0) { Value::Float(z.re) } else { Value::Complexe(z) }).collect())
}

/// Couples (valeur propre, base de l'espace propre).
pub fn elements_propres(m: &Mat) -> FariResult<Vec<(Value, Vec<Mat>)>> {
    let mut vps = valeurs_propres(m)?;
    // Sans doublons.
    let mut uniques: Vec<Value> = Vec::new();
    for v in vps.drain(..) {
        if !uniques.iter().any(|u| proches(u, &v)) { uniques.push(v); }
    }
    let n = m.l;
    let mut res = Vec::new();
    for lambda in uniques {
        let mut a = m.clone();
        a.vecteur = false;
        for i in 0..n {
            let v = sub(a.get(i, i), &lambda)?;
            a.set(i, i, v);
        }
        let base = if a.exacte() {
            noyau(&a)?
        } else {
            vec![vecteur_propre_approche(m, &lambda)?]
        };
        res.push((lambda, base));
    }
    Ok(res)
}

fn proches(a: &Value, b: &Value) -> bool {
    match (complexe(a), complexe(b)) {
        (Some(x), Some(y)) => (x - y).norm() <= 1e-9 * x.norm().max(1.0),
        _ => a.compare_eq(b),
    }
}

/// Itération inverse (complexe) autour d'une valeur propre approchée.
fn vecteur_propre_approche(m: &Mat, lambda: &Value) -> FariResult<Mat> {
    let a = m.complexes().ok_or_else(|| err("coefficients non numériques"))?;
    let l = complexe(lambda).ok_or_else(|| err("valeur propre non numérique"))?;
    let n = a.len();
    let decal = l + Complex64::new(1e-10 * l.norm().max(1.0), 0.0);
    let mut v: Vec<Complex64> = (0..n).map(|i| Complex64::new(1.0 + 0.1 * i as f64, 0.0)).collect();
    for _ in 0..8 {
        let mut b = a.clone();
        for (i, ligne) in b.iter_mut().enumerate() { ligne[i] -= decal; }
        let Some(w) = resoudre_complexe(b, v.clone()) else { break };
        let norme = w.iter().map(|z| z.norm_sqr()).sum::<f64>().sqrt();
        if norme == 0.0 || !norme.is_finite() { break; }
        v = w.into_iter().map(|z| z / norme).collect();
    }
    // Normaliser : plus grande composante réelle positive.
    let k = (0..n).max_by(|&i, &j| v[i].norm().partial_cmp(&v[j].norm()).unwrap_or(std::cmp::Ordering::Equal)).unwrap_or(0);
    let phase = if v[k].norm() > 0.0 { v[k].conj() / v[k].norm() } else { Complex64::new(1.0, 0.0) };
    Ok(Mat::vecteur(v.into_iter().map(|z| {
        let z = nombre::nettoyer(z * phase);
        if z.im.abs() < 1e-12 { Value::Float(z.re) } else { Value::Complexe(z) }
    }).collect()))
}

// ─── Numérique (flottants) ───────────────────────────────────────────────

/// Résout A·x = b en flottants (pivot partiel).
pub fn resoudre_f64(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Option<Vec<f64>> {
    let n = b.len();
    for c in 0..n {
        let p = (c..n).max_by(|&i, &j| a[i][c].abs().partial_cmp(&a[j][c].abs()).unwrap_or(std::cmp::Ordering::Equal))?;
        if a[p][c].abs() < 1e-300 { return None; }
        a.swap(c, p);
        b.swap(c, p);
        for i in c + 1..n {
            let f = a[i][c] / a[c][c];
            for j in c..n { a[i][j] -= f * a[c][j]; }
            b[i] -= f * b[c];
        }
    }
    let mut x = vec![0.0; n];
    for i in (0..n).rev() {
        let s: f64 = (i + 1..n).map(|j| a[i][j] * x[j]).sum();
        x[i] = (b[i] - s) / a[i][i];
    }
    Some(x)
}

fn resoudre_complexe(mut a: Vec<Vec<Complex64>>, mut b: Vec<Complex64>) -> Option<Vec<Complex64>> {
    let n = b.len();
    for c in 0..n {
        let p = (c..n).max_by(|&i, &j| a[i][c].norm().partial_cmp(&a[j][c].norm()).unwrap_or(std::cmp::Ordering::Equal))?;
        if a[p][c].norm() < 1e-300 { a[p][c] = Complex64::new(1e-300, 0.0); }
        a.swap(c, p);
        b.swap(c, p);
        for i in c + 1..n {
            let f = a[i][c] / a[c][c];
            for j in c..n { let t = a[c][j]; a[i][j] -= f * t; }
            let t = b[c];
            b[i] -= f * t;
        }
    }
    let mut x = vec![Complex64::new(0.0, 0.0); n];
    for i in (0..n).rev() {
        let s: Complex64 = (i + 1..n).map(|j| a[i][j] * x[j]).sum();
        x[i] = (b[i] - s) / a[i][i];
    }
    Some(x)
}

/// Gauss exact sur une matrice augmentée de rationnels (n inconnues) ;
/// None si le système n'a pas une solution unique.
pub fn gauss_rationnel(m: &mut [Vec<BigRational>], n: usize) -> Option<Vec<BigRational>> {
    let lignes = m.len();
    let mut r = 0;
    let mut pivots = Vec::new();
    for c in 0..n {
        let p = (r..lignes).find(|&i| !m[i][c].is_zero())?;
        m.swap(r, p);
        let piv = m[r][c].clone();
        for v in m[r].iter_mut() { *v /= &piv; }
        for i in 0..lignes {
            if i == r || m[i][c].is_zero() { continue; }
            let f = m[i][c].clone();
            let ligne_r = m[r].clone();
            for (v, w) in m[i].iter_mut().zip(ligne_r.iter()) { *v -= &f * w; }
        }
        pivots.push(c);
        r += 1;
    }
    Some((0..n).map(|i| m[i][n].clone()).collect())
}

fn symetrique_f64(a: &[Vec<f64>]) -> bool {
    let n = a.len();
    (0..n).all(|i| (0..i).all(|j| (a[i][j] - a[j][i]).abs() <= 1e-12 * (a[i][j].abs() + a[j][i].abs()).max(1e-300)))
}

/// Jacobi (matrice symétrique) : (valeurs propres croissantes, vecteurs en colonnes).
pub fn jacobi(a: &[Vec<f64>]) -> (Vec<f64>, Vec<Vec<f64>>) {
    let n = a.len();
    let mut a = a.to_vec();
    let mut v = vec![vec![0.0; n]; n];
    for (i, l) in v.iter_mut().enumerate() { l[i] = 1.0; }
    for _ in 0..100 {
        let hors: f64 = (0..n).flat_map(|i| (0..n).filter(move |&j| j != i).map(move |j| (i, j))).map(|(i, j)| a[i][j] * a[i][j]).sum();
        if hors < 1e-30 { break; }
        for p in 0..n {
            for q in p + 1..n {
                if a[p][q].abs() < 1e-300 { continue; }
                let theta = (a[q][q] - a[p][p]) / (2.0 * a[p][q]);
                let t = theta.signum() / (theta.abs() + (theta * theta + 1.0).sqrt());
                let t = if theta == 0.0 { 1.0 } else { t };
                let c = 1.0 / (t * t + 1.0).sqrt();
                let s = t * c;
                for k in 0..n {
                    let (akp, akq) = (a[k][p], a[k][q]);
                    a[k][p] = c * akp - s * akq;
                    a[k][q] = s * akp + c * akq;
                }
                for k in 0..n {
                    let (apk, aqk) = (a[p][k], a[q][k]);
                    a[p][k] = c * apk - s * aqk;
                    a[q][k] = s * apk + c * aqk;
                }
                for row in v.iter_mut() {
                    let (vkp, vkq) = (row[p], row[q]);
                    row[p] = c * vkp - s * vkq;
                    row[q] = s * vkp + c * vkq;
                }
            }
        }
    }
    let mut idx: Vec<usize> = (0..n).collect();
    idx.sort_by(|&i, &j| a[i][i].partial_cmp(&a[j][j]).unwrap_or(std::cmp::Ordering::Equal));
    let vals = idx.iter().map(|&i| a[i][i]).collect();
    let vecs = (0..n).map(|r| idx.iter().map(|&i| v[r][i]).collect()).collect();
    (vals, vecs)
}

/// Valeurs propres d'une matrice réelle quelconque : réduction de Hessenberg
/// puis QR à double décalage de Francis (algorithme « hqr »).
pub fn valeurs_propres_qr(mut a: Vec<Vec<f64>>) -> FariResult<Vec<Complex64>> {
    let n = a.len();
    if n == 0 { return Ok(vec![]); }
    // Hessenberg par éliminations stabilisées.
    for m in 1..n.saturating_sub(1) {
        let (mut x, mut i) = (0.0f64, m);
        for j in m..n {
            if a[j][m - 1].abs() > x.abs() { x = a[j][m - 1]; i = j; }
        }
        if i != m {
            for j in m - 1..n { let t = a[i][j]; a[i][j] = a[m][j]; a[m][j] = t; }
            for row in a.iter_mut() { row.swap(i, m); }
        }
        if x != 0.0 {
            for i in m + 1..n {
                let mut y = a[i][m - 1];
                if y != 0.0 {
                    y /= x;
                    a[i][m - 1] = y;
                    for j in m..n { a[i][j] -= y * a[m][j]; }
                    for row in a.iter_mut() { row[m] += y * row[i]; }
                }
            }
        }
    }
    for i in 2..n { for j in 0..i - 1 { a[i][j] = 0.0; } }
    // QR de Francis.
    let mut wr = vec![0.0; n];
    let mut wi = vec![0.0; n];
    let anorm: f64 = a.iter().flatten().map(|v| v.abs()).sum();
    let mut nn = n as isize - 1;
    let mut t = 0.0;
    let (mut p, mut q, mut r) = (0.0f64, 0.0f64, 0.0f64);
    while nn >= 0 {
        let mut its = 0;
        loop {
            let mut l = nn;
            while l >= 1 {
                let s = a[l as usize - 1][l as usize - 1].abs() + a[l as usize][l as usize].abs();
                let s = if s == 0.0 { anorm } else { s };
                if a[l as usize][l as usize - 1].abs() + s == s { a[l as usize][l as usize - 1] = 0.0; break; }
                l -= 1;
            }
            let nu = nn as usize;
            let x = a[nu][nu];
            if l == nn {
                wr[nu] = x + t; wi[nu] = 0.0; nn -= 1;
                break;
            }
            let y = a[nu - 1][nu - 1];
            let w = a[nu][nu - 1] * a[nu - 1][nu];
            if l == nn - 1 {
                p = 0.5 * (y - x);
                q = p * p + w;
                let z = q.abs().sqrt();
                let x = x + t;
                if q >= 0.0 {
                    let z = p + if p >= 0.0 { z } else { -z };
                    wr[nu - 1] = x + z;
                    wr[nu] = if z != 0.0 { x - w / z } else { x + z };
                    wi[nu - 1] = 0.0; wi[nu] = 0.0;
                } else {
                    wr[nu - 1] = x + p; wr[nu] = x + p;
                    wi[nu - 1] = -z; wi[nu] = z;
                }
                nn -= 2;
                break;
            }
            if its == 60 { return Err(err("Valeurs propres : la méthode QR ne converge pas.")); }
            let (mut x, mut y, mut w) = (x, y, w);
            if its == 10 || its == 20 {
                t += x;
                for i in 0..=nu { a[i][i] -= x; }
                let s = a[nu][nu - 1].abs() + a[nu - 1][nu - 2].abs();
                x = 0.75 * s; y = x; w = -0.4375 * s * s;
            }
            its += 1;
            let mut m = nn - 2;
            while m >= l {
                let mu = m as usize;
                let z = a[mu][mu];
                r = x - z;
                let s = y - z;
                p = (r * s - w) / a[mu + 1][mu] + a[mu][mu + 1];
                q = a[mu + 1][mu + 1] - z - r - s;
                r = a[mu + 2][mu + 1];
                let s = p.abs() + q.abs() + r.abs();
                p /= s; q /= s; r /= s;
                if m == l { break; }
                let u = a[mu][mu - 1].abs() * (q.abs() + r.abs());
                let v = p.abs() * (a[mu - 1][mu - 1].abs() + z.abs() + a[mu + 1][mu + 1].abs());
                if u + v == v { break; }
                m -= 1;
            }
            let mu = m as usize;
            for i in mu + 2..=nu {
                a[i][i - 2] = 0.0;
                if i != mu + 2 { a[i][i - 3] = 0.0; }
            }
            let mut k = mu;
            while k < nu {
                if k != mu {
                    p = a[k][k - 1];
                    q = a[k + 1][k - 1];
                    r = if k + 1 != nu { a[k + 2][k - 1] } else { 0.0 };
                    x = p.abs() + q.abs() + r.abs();
                    if x != 0.0 { p /= x; q /= x; r /= x; }
                }
                let s = (p * p + q * q + r * r).sqrt() * if p >= 0.0 { 1.0 } else { -1.0 };
                if s != 0.0 {
                    if k == mu {
                        if l != m { a[k][k - 1] = -a[k][k - 1]; }
                    } else {
                        a[k][k - 1] = -s * x;
                    }
                    p += s;
                    x = p / s; y = q / s;
                    let z = r / s;
                    q /= p; r /= p;
                    for j in k..=nu {
                        let mut pp = a[k][j] + q * a[k + 1][j];
                        if k + 1 != nu { pp += r * a[k + 2][j]; a[k + 2][j] -= pp * z; }
                        a[k + 1][j] -= pp * y;
                        a[k][j] -= pp * x;
                    }
                    let mmin = if nu < k + 3 { nu } else { k + 3 };
                    for i in l as usize..=mmin {
                        let mut pp = x * a[i][k] + y * a[i][k + 1];
                        if k + 1 != nu { pp += z * a[i][k + 2]; a[i][k + 2] -= pp * r; }
                        a[i][k + 1] -= pp * q;
                        a[i][k] -= pp;
                    }
                }
                k += 1;
            }
            if l >= nn - 1 { break; }
        }
    }
    Ok(wr.into_iter().zip(wi).map(|(r, i)| Complex64::new(r, i)).collect())
}

/// LU avec pivot partiel : (P, L, U) en flottants (exacts si possible).
pub fn lu(m: &Mat) -> FariResult<(Mat, Mat, Mat)> {
    if !m.carree() { return Err(err("LU : matrice carrée attendue.")); }
    let n = m.l;
    let exacte = m.exacte();
    let mut u = m.clone();
    u.vecteur = false;
    let mut l = Mat::identite(n);
    let mut perm: Vec<usize> = (0..n).collect();
    for c in 0..n {
        let p = if exacte { (c..n).find(|&i| !est_nul(u.get(i, c))) } else {
            (c..n).max_by(|&a, &b| module(u.get(a, c)).partial_cmp(&module(u.get(b, c))).unwrap_or(std::cmp::Ordering::Equal))
        };
        let Some(p) = p else { continue };
        if p != c {
            for j in 0..n { u.d.swap(c * n + j, p * n + j); }
            for j in 0..c { l.d.swap(c * n + j, p * n + j); }
            perm.swap(c, p);
        }
        if est_nul(u.get(c, c)) { continue; }
        for i in c + 1..n {
            let f = div(u.get(i, c), u.get(c, c))?;
            l.set(i, c, f.clone());
            for j in c..n {
                let v = sub(u.get(i, j), &mul(&f, u.get(c, j))?)?;
                u.set(i, j, v);
            }
        }
    }
    let mut p = Mat::zeros(n, n);
    for (i, &k) in perm.iter().enumerate() { p.set(i, k, Value::Int(1)); }
    Ok((p, l, u))
}

/// QR (Gram–Schmidt modifié, flottants) : A = Q·R.
pub fn qr(m: &Mat) -> FariResult<(Mat, Mat)> {
    let a = m.f64s().ok_or_else(|| err("QR : coefficients réels attendus."))?;
    let (l, c) = (m.l, m.c);
    let mut q = vec![vec![0.0; c]; l];
    let mut r = vec![vec![0.0; c]; c];
    let mut v: Vec<Vec<f64>> = (0..c).map(|j| (0..l).map(|i| a[i][j]).collect()).collect();
    for j in 0..c {
        for k in 0..j {
            let qk: Vec<f64> = (0..l).map(|i| q[i][k]).collect();
            let rkj: f64 = qk.iter().zip(&v[j]).map(|(a, b)| a * b).sum();
            r[k][j] = rkj;
            for i in 0..l { v[j][i] -= rkj * qk[i]; }
        }
        let norme = v[j].iter().map(|x| x * x).sum::<f64>().sqrt();
        r[j][j] = norme;
        for i in 0..l { q[i][j] = if norme > 0.0 { v[j][i] / norme } else { 0.0 }; }
    }
    let vers = |t: Vec<Vec<f64>>| Mat::depuis_lignes(t.into_iter().map(|l| l.into_iter().map(Value::Float).collect()).collect());
    Ok((vers(q), vers(r)))
}

/// Cholesky : A = L·Lᵀ (A symétrique définie positive).
pub fn cholesky(m: &Mat) -> FariResult<Mat> {
    let a = m.f64s().ok_or_else(|| err("Cholesky : coefficients réels attendus."))?;
    if !m.carree() || !symetrique_f64(&a) { return Err(err("Cholesky : matrice symétrique attendue.")); }
    let n = m.l;
    let mut l = vec![vec![0.0; n]; n];
    for i in 0..n {
        for j in 0..=i {
            let s: f64 = (0..j).map(|k| l[i][k] * l[j][k]).sum();
            if i == j {
                let d = a[i][i] - s;
                if d <= 0.0 { return Err(err("Cholesky : matrice non définie positive.")); }
                l[i][j] = d.sqrt();
            } else {
                l[i][j] = (a[i][j] - s) / l[j][j];
            }
        }
    }
    Ok(Mat::depuis_lignes(l.into_iter().map(|r| r.into_iter().map(Value::Float).collect()).collect()))
}

/// Norme : euclidienne (vecteur), de Frobenius (matrice) ; `p` pour les vecteurs.
pub fn norme(m: &Mat, p: Option<f64>) -> FariResult<Value> {
    let p = p.unwrap_or(2.0);
    if p == 2.0 {
        // Exacte si possible : √(somme des carrés).
        let mut s = Value::Int(0);
        for v in &m.d {
            let carre = match v {
                Value::Complexe(c) => Value::Float(c.norm_sqr()),
                autre => mul(autre, autre)?,
            };
            s = add(&s, &carre)?;
        }
        return crate::maths::fonctions::racine_valeur(&s);
    }
    let vals: Option<Vec<f64>> = m.d.iter().map(|v| complexe(v).map(|c| c.norm())).collect();
    let vals = vals.ok_or_else(|| err("norme : coefficients numériques attendus."))?;
    Ok(Value::Float(if p.is_infinite() { vals.iter().cloned().fold(0.0, f64::max) } else { vals.iter().map(|v| v.powf(p)).sum::<f64>().powf(1.0 / p) }))
}

// ─── Affichage ───────────────────────────────────────────────────────────

fn texte_coef(v: &Value) -> String { v.to_repr() }

pub fn afficher(m: &Mat) -> String {
    if m.vecteur {
        return format!("({})", m.d.iter().map(texte_coef).collect::<Vec<_>>().join(", "));
    }
    if m.l == 0 || m.c == 0 { return "matrice([])".to_string(); }
    let textes: Vec<Vec<String>> = (0..m.l).map(|i| (0..m.c).map(|j| texte_coef(m.get(i, j))).collect()).collect();
    let largeurs: Vec<usize> = (0..m.c).map(|j| textes.iter().map(|l| l[j].chars().count()).max().unwrap_or(0)).collect();
    let mut s = String::new();
    for (i, ligne) in textes.iter().enumerate() {
        let (g, d) = match (m.l, i) {
            (1, _) => ('[', ']'),
            (_, 0) => ('⎡', '⎤'),
            (n, k) if k == n - 1 => ('⎣', '⎦'),
            _ => ('⎢', '⎥'),
        };
        s.push(g);
        for (j, t) in ligne.iter().enumerate() {
            s.push(' ');
            for _ in t.chars().count()..largeurs[j] { s.push(' '); }
            s.push_str(t);
        }
        s.push(' ');
        s.push(d);
        if i + 1 < m.l { s.push('\n'); }
    }
    s
}

pub fn repr(m: &Mat) -> String {
    if m.vecteur { return afficher(m); }
    let lignes: Vec<String> = m.lignes().iter().map(|l| format!("[{}]", l.iter().map(texte_coef).collect::<Vec<_>>().join(", "))).collect();
    format!("matrice([{}])", lignes.join(", "))
}

// ─── Indices ─────────────────────────────────────────────────────────────

fn indice(raw: i64, n: usize) -> FariResult<usize> {
    if raw == 0 {
        return Err(err("Les indices d'une matrice commencent à 1, comme en maths : M[1, 1] est le premier coefficient (M[-1] le dernier)."));
    }
    let i = if raw < 0 { n as i64 + raw } else { raw - 1 };
    if i < 0 || i as usize >= n { return Err(err(format!("Indice {} hors bornes (taille {}).", raw, n))); }
    Ok(i as usize)
}

fn indices(idx: &Value) -> FariResult<Vec<i64>> {
    match idx {
        Value::List(l) => l.0.verrou().iter().map(|v| v.to_int().ok_or_else(|| err("Indice entier attendu."))).collect(),
        v => Ok(vec![v.to_int().ok_or_else(|| err("Indice entier attendu."))?]),
    }
}

/// Parcours (`por cadhuna l in M`) : les coefficients d'un vecteur, les
/// lignes (vecteurs) d'une matrice.
pub fn parcours(fm: &FariMatrice) -> Vec<Value> {
    let m = fm.0.verrou();
    if m.vecteur { return m.d.clone(); }
    (0..m.l).map(|i| Mat::vecteur(m.d[i * m.c..(i + 1) * m.c].to_vec()).en_valeur()).collect()
}

/// `longueur(M)` : taille d'un vecteur, nombre de lignes d'une matrice.
pub fn longueur(fm: &FariMatrice) -> usize {
    let m = fm.0.verrou();
    if m.vecteur { m.d.len() } else { m.l }
}

pub fn index_get(fm: &FariMatrice, idx: &Value) -> FariResult<Value> {
    let m = fm.0.verrou();
    let ix = indices(idx)?;
    match (ix.as_slice(), m.vecteur) {
        ([i], true) => Ok(m.d[indice(*i, m.l)?].clone()),
        ([i], false) => {
            let i = indice(*i, m.l)?;
            Ok(Mat::vecteur(m.d[i * m.c..(i + 1) * m.c].to_vec()).en_valeur())
        }
        ([i, j], _) => Ok(m.get(indice(*i, m.l)?, indice(*j, m.c)?).clone()),
        _ => Err(err("Indice de matrice : M[i] (ligne) ou M[i, j].")),
    }
}

pub fn index_set(fm: &FariMatrice, idx: &Value, val: Value) -> FariResult<()> {
    let mut m = fm.0.verrou();
    let ix = indices(idx)?;
    match (ix.as_slice(), m.vecteur) {
        ([i], true) => {
            if !coefficient_valide(&val) { return Err(err("Un vecteur contient des nombres ou des expressions.")); }
            let i = indice(*i, m.l)?;
            m.d[i] = val;
        }
        ([i], false) => {
            let i = indice(*i, m.l)?;
            let ligne = match &val {
                Value::Matrice(v) => v.0.verrou().d.clone(),
                Value::List(l) => l.0.verrou().clone(),
                _ => return Err(err("M[i] <- ligne : vecteur ou liste attendu.")),
            };
            if ligne.len() != m.c { return Err(err(format!("Ligne de {} éléments attendue.", m.c))); }
            let c = m.c;
            for (j, v) in ligne.into_iter().enumerate() { m.d[i * c + j] = v; }
        }
        ([i, j], _) => {
            if !coefficient_valide(&val) { return Err(err("Une matrice contient des nombres ou des expressions.")); }
            let (i, j) = (indice(*i, m.l)?, indice(*j, m.c)?);
            m.set(i, j, val);
        }
        _ => return Err(err("Indice de matrice : M[i] (ligne) ou M[i, j].")),
    }
    Ok(())
}

// ─── Construction depuis des valeurs Fari ────────────────────────────────

/// `matrice([[1, 2], [3, 4]])`, `matrice(2, 3)` (zéros), `matrice(2, 3, f)`
/// est géré par l'appelant (fonction de i, j).
pub fn depuis_liste(v: &Value) -> FariResult<Mat> {
    match v {
        Value::Matrice(m) => { let mut m = m.0.verrou().clone(); m.vecteur = false; Ok(m) }
        Value::List(l) => {
            let lignes = l.0.verrou().clone();
            if lignes.is_empty() { return Ok(Mat::new(0, 0, vec![])); }
            // Liste de nombres : une seule ligne.
            if lignes.iter().all(coefficient_valide) { return Ok(Mat::new(1, lignes.len(), lignes)); }
            let mut d = Vec::new();
            let mut c = None;
            for ligne in &lignes {
                let elems = match ligne {
                    Value::List(x) => x.0.verrou().clone(),
                    Value::Matrice(x) => x.0.verrou().d.clone(),
                    _ => return Err(err("matrice([[…], […]]) : chaque ligne est une liste.")),
                };
                if c.is_some_and(|c| c != elems.len()) { return Err(err("matrice : toutes les lignes doivent avoir la même longueur.")); }
                c = Some(elems.len());
                for e in &elems { if !coefficient_valide(e) { return Err(err(format!("matrice : coefficient invalide ({}).", e.type_name()))); } }
                d.extend(elems);
            }
            Ok(Mat::new(lignes.len(), c.unwrap_or(0), d))
        }
        _ => Err(err("matrice(lignes) : liste de lignes attendue.")),
    }
}

pub fn vers_liste(m: &Mat) -> Value {
    let liste = |v: Vec<Value>| Value::List(FariList(Arc::new(Mutex::new(v))));
    if m.vecteur { return liste(m.d.clone()); }
    liste(m.lignes().into_iter().map(liste).collect())
}

/// Les éléments d'une valeur vecteur ou liste de nombres.
pub fn elements(v: &Value) -> Option<Vec<Value>> {
    match v {
        Value::Matrice(m) => Some(m.0.verrou().d.clone()),
        Value::List(l) => {
            let e = l.0.verrou().clone();
            e.iter().all(coefficient_valide).then_some(e)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(l: &[&[i64]]) -> Mat {
        Mat::depuis_lignes(l.iter().map(|r| r.iter().map(|&v| Value::Int(v)).collect()).collect())
    }

    #[test]
    fn determinant_et_inverse() {
        let a = m(&[&[2, 1], &[5, 3]]);
        assert_eq!(determinant(&a).unwrap().to_display(), "1");
        let inv = lire(&inverse(&a).unwrap()).unwrap();
        assert_eq!(repr(&inv), "matrice([[3, -1], [-5, 2]])");
        let b = m(&[&[1, 2], &[3, 4]]);
        assert_eq!(determinant(&b).unwrap().to_display(), "-2");
        let inv = lire(&inverse(&b).unwrap()).unwrap();
        assert_eq!(repr(&inv), "matrice([[-2, 1], [3/2, -1/2]])");
    }

    #[test]
    fn rang_noyau() {
        let a = m(&[&[1, 2, 3], &[2, 4, 6], &[1, 0, 1]]);
        assert_eq!(rang(&a).unwrap(), 2);
        let k = noyau(&a).unwrap();
        assert_eq!(k.len(), 1);
        assert_eq!(afficher(&k[0]), "(-1, -1, 1)");
    }

    #[test]
    fn valeurs_propres_exactes() {
        let a = m(&[&[2, 1], &[1, 2]]);
        let vp: Vec<String> = valeurs_propres(&a).unwrap().iter().map(|v| v.to_display()).collect();
        assert_eq!(vp, ["1", "3"]);
        let a = m(&[&[0, -1], &[1, 0]]);
        let vp: Vec<String> = valeurs_propres(&a).unwrap().iter().map(|v| v.to_display()).collect();
        assert_eq!(vp, ["-i", "i"]);
    }

    #[test]
    fn qr_francis() {
        let a = vec![vec![1.0, 2.0, 3.0], vec![4.0, 5.0, 6.0], vec![7.0, 8.0, 10.0]];
        let mut vp = valeurs_propres_qr(a).unwrap();
        vp.sort_by(|a, b| a.re.partial_cmp(&b.re).unwrap());
        let somme: f64 = vp.iter().map(|z| z.re).sum();
        assert!((somme - 16.0).abs() < 1e-9, "{vp:?}");
    }

    #[test]
    fn affichage() {
        let a = m(&[&[1, 20], &[3, 4]]);
        assert_eq!(afficher(&a), "⎡ 1 20 ⎤\n⎣ 3  4 ⎦");
    }
}
