//! Polynômes d'une variable à coefficients rationnels : division, PGCD,
//! décomposition sans facteur carré, racines rationnelles, factorisation sur ℚ
//! (racines rationnelles, puis méthode de Kronecker pour les facteurs de
//! degré 2 et 3), racines approchées (Aberth).

use num_bigint::BigInt;
use num_complex::Complex64;
use num_integer::Integer;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};

use super::{calcul, nq, puissance, produit, somme, Nb, Sym};

#[derive(Clone, Debug, PartialEq)]
pub struct PolyQ {
    /// `c[i]` : coefficient de xⁱ ; pas de zéro en fin.
    pub c: Vec<BigRational>,
}

fn q(n: i64) -> BigRational { BigRational::from_integer(BigInt::from(n)) }

impl PolyQ {
    pub fn new(mut c: Vec<BigRational>) -> PolyQ {
        while c.last().is_some_and(|x| x.is_zero()) { c.pop(); }
        PolyQ { c }
    }
    pub fn zero() -> PolyQ { PolyQ { c: vec![] } }
    pub fn constante(a: BigRational) -> PolyQ { PolyQ::new(vec![a]) }
    pub fn x() -> PolyQ { PolyQ::new(vec![q(0), q(1)]) }
    pub fn est_zero(&self) -> bool { self.c.is_empty() }
    /// Degré ; 0 pour le polynôme nul aussi.
    pub fn degre(&self) -> usize { self.c.len().saturating_sub(1) }
    pub fn dominant(&self) -> BigRational { self.c.last().cloned().unwrap_or_else(BigRational::zero) }

    pub fn plus(&self, o: &PolyQ) -> PolyQ {
        let n = self.c.len().max(o.c.len());
        PolyQ::new((0..n).map(|i| self.c.get(i).cloned().unwrap_or_default() + o.c.get(i).cloned().unwrap_or_default()).collect())
    }
    pub fn moins(&self, o: &PolyQ) -> PolyQ {
        let n = self.c.len().max(o.c.len());
        PolyQ::new((0..n).map(|i| self.c.get(i).cloned().unwrap_or_default() - o.c.get(i).cloned().unwrap_or_default()).collect())
    }
    pub fn fois(&self, o: &PolyQ) -> PolyQ {
        if self.est_zero() || o.est_zero() { return PolyQ::zero(); }
        let mut c = vec![BigRational::zero(); self.c.len() + o.c.len() - 1];
        for (i, a) in self.c.iter().enumerate() {
            if a.is_zero() { continue; }
            for (j, b) in o.c.iter().enumerate() { c[i + j] += a * b; }
        }
        PolyQ::new(c)
    }
    pub fn echelle(&self, k: &BigRational) -> PolyQ {
        PolyQ::new(self.c.iter().map(|a| a * k).collect())
    }
    pub fn puissance(&self, n: u32) -> PolyQ {
        let mut r = PolyQ::constante(q(1));
        for _ in 0..n { r = r.fois(self); }
        r
    }

    /// Division euclidienne : (quotient, reste).
    pub fn divrem(&self, d: &PolyQ) -> (PolyQ, PolyQ) {
        if d.est_zero() { return (PolyQ::zero(), self.clone()); }
        let mut r = self.c.clone();
        let dd = d.degre();
        let lead = d.dominant();
        if r.len() < d.c.len() { return (PolyQ::zero(), self.clone()); }
        let mut quot = vec![BigRational::zero(); r.len() - d.c.len() + 1];
        for i in (0..quot.len()).rev() {
            let coef = &r[i + dd] / &lead;
            if coef.is_zero() { continue; }
            for (j, b) in d.c.iter().enumerate() { r[i + j] -= &coef * b; }
            quot[i] = coef;
        }
        (PolyQ::new(quot), PolyQ::new(r))
    }

    pub fn unitaire(&self) -> PolyQ {
        if self.est_zero() { return self.clone(); }
        let l = self.dominant();
        self.echelle(&l.recip())
    }

    /// PGCD unitaire.
    pub fn pgcd(a: &PolyQ, b: &PolyQ) -> PolyQ {
        let (mut a, mut b) = (a.clone(), b.clone());
        while !b.est_zero() {
            let (_, r) = a.divrem(&b);
            a = b;
            b = r.unitaire();
        }
        a.unitaire()
    }

    pub fn derivee(&self) -> PolyQ {
        PolyQ::new(self.c.iter().enumerate().skip(1).map(|(i, a)| a * q(i as i64)).collect())
    }

    pub fn eval(&self, x: &BigRational) -> BigRational {
        let mut r = BigRational::zero();
        for a in self.c.iter().rev() { r = r * x + a; }
        r
    }

    pub fn eval_c(&self, x: Complex64) -> Complex64 {
        let mut r = Complex64::new(0.0, 0.0);
        for a in self.c.iter().rev() { r = r * x + crate::maths::nombre::rationnel_vers_f64(a); }
        r
    }

    /// Contenu et partie primitive à coefficients entiers, dominant positif :
    /// self = contenu × primitive.
    pub fn primitive(&self) -> (BigRational, Vec<BigInt>) {
        if self.est_zero() { return (BigRational::zero(), vec![]); }
        let ppcm = self.c.iter().fold(BigInt::one(), |acc, a| acc.lcm(a.denom()));
        let entiers: Vec<BigInt> = self.c.iter().map(|a| (a * BigRational::from_integer(ppcm.clone())).to_integer()).collect();
        let mut g = entiers.iter().fold(BigInt::zero(), |acc, a| acc.gcd(a));
        if g.is_zero() { g = BigInt::one(); }
        if entiers.last().is_some_and(|l| l.is_negative()) { g = -g; }
        let prim: Vec<BigInt> = entiers.iter().map(|a| a / &g).collect();
        (BigRational::new(g, ppcm), prim)
    }

    pub fn depuis_entiers(c: &[BigInt]) -> PolyQ {
        PolyQ::new(c.iter().map(|a| BigRational::from_integer(a.clone())).collect())
    }

    /// Décomposition sans facteur carré (Yun) : produit des fᵢ^i, fᵢ unitaires.
    pub fn sans_carre(&self) -> Vec<(PolyQ, u32)> {
        let mut res = Vec::new();
        if self.degre() == 0 { return res; }
        let f = self.unitaire();
        let fp = f.derivee();
        let a0 = PolyQ::pgcd(&f, &fp);
        let mut b = f.divrem(&a0).0;
        let mut c = fp.divrem(&a0).0;
        let mut d = c.moins(&b.derivee());
        let mut i = 1;
        while b.degre() > 0 {
            let a = PolyQ::pgcd(&b, &d);
            if a.degre() > 0 { res.push((a.clone(), i)); }
            b = b.divrem(&a).0;
            c = d.divrem(&a).0;
            d = c.moins(&b.derivee());
            i += 1;
            if i > 10_000 { break; }
        }
        res
    }

    /// Racines rationnelles (sans multiplicité), par le théorème des racines
    /// rationnelles sur la partie primitive.
    pub fn racines_rationnelles(&self) -> Vec<BigRational> {
        let mut res = Vec::new();
        if self.degre() == 0 { return res; }
        let (_, prim) = self.primitive();
        // Racine nulle.
        let mut k = 0;
        while prim.get(k).is_some_and(|a| a.is_zero()) { k += 1; }
        if k > 0 { res.push(BigRational::zero()); }
        let prim = &prim[k..];
        if prim.len() < 2 { return res; }
        let (a0, an) = (prim[0].abs(), prim[prim.len() - 1].abs());
        let (Some(dp), Some(dq)) = (diviseurs(&a0), diviseurs(&an)) else {
            return res;
        };
        let p = PolyQ::depuis_entiers(prim);
        let mut vus = std::collections::HashSet::new();
        for pp in &dp {
            for qq in &dq {
                for s in [1, -1] {
                    let r = BigRational::new(pp * s, qq.clone());
                    if !vus.insert(r.clone()) { continue; }
                    if p.eval(&r).is_zero() { res.push(r); }
                }
            }
        }
        res.sort();
        res
    }

    /// Factorisation sur ℚ : constante × Π facteurᵐ (facteurs primitifs entiers,
    /// dominant positif, irréductibles autant que la méthode le permet).
    pub fn factoriser(&self) -> (BigRational, Vec<(PolyQ, u32)>) {
        if self.degre() == 0 { return (self.c.first().cloned().unwrap_or_default(), vec![]); }
        let (contenu, prim) = self.primitive();
        let mut constante = contenu;
        let mut facteurs: Vec<(PolyQ, u32)> = Vec::new();
        for (part, m) in PolyQ::depuis_entiers(&prim).sans_carre() {
            for f in factoriser_sans_carre(&part) {
                // Normaliser : coefficients entiers primitifs.
                let (c, p) = f.primitive();
                let pe = PolyQ::depuis_entiers(&p);
                constante *= num_traits::pow::Pow::pow(&c, m);
                facteurs.push((pe, m));
            }
        }
        // Le produit des facteurs vaut self / constante à un rationnel près :
        // recaler la constante exactement.
        let mut prod = PolyQ::constante(q(1));
        for (f, m) in &facteurs { prod = prod.fois(&f.puissance(*m)); }
        if !prod.est_zero() {
            constante = self.dominant() / prod.dominant();
        }
        facteurs.sort_by(|a, b| a.0.degre().cmp(&b.0.degre()).then_with(|| comparer_coef(&a.0, &b.0)));
        (constante, facteurs)
    }

    /// Racines complexes approchées (méthode d'Aberth–Ehrlich).
    pub fn racines_approchees(&self) -> Vec<Complex64> {
        let n = self.degre();
        if n == 0 { return vec![]; }
        let coef: Vec<Complex64> = self.unitaire().c.iter()
            .map(|a| Complex64::new(crate::maths::nombre::rationnel_vers_f64(a), 0.0)).collect();
        racines_aberth(&coef)
    }

    /// Expression en `x`.
    pub fn vers_sym(&self, x: &Sym) -> Sym {
        somme(self.c.iter().enumerate().filter(|(_, a)| !a.is_zero())
            .map(|(i, a)| produit(vec![nq(a.clone()), puissance(x.clone(), super::n(i as i64))]))
            .collect())
    }

    /// Polynôme en `x` si l'expression en est un à coefficients rationnels.
    pub fn depuis_sym(e: &Sym, x: &Sym) -> Option<PolyQ> {
        let coefs = coefficients(e, x)?;
        let mut c = Vec::with_capacity(coefs.len());
        for k in coefs {
            match k {
                Sym::Nb(Nb::Q(r)) => c.push(r),
                _ => return None,
            }
        }
        Some(PolyQ::new(c))
    }
}

fn comparer_coef(a: &PolyQ, b: &PolyQ) -> std::cmp::Ordering {
    for (x, y) in a.c.iter().zip(b.c.iter()) {
        let o = x.abs().cmp(&y.abs()).then_with(|| x.cmp(y));
        if o != std::cmp::Ordering::Equal { return o; }
    }
    std::cmp::Ordering::Equal
}

/// Diviseurs positifs de n (n ≤ 10¹⁸ environ ; `None` au-delà ou si n = 0).
pub fn diviseurs(n: &BigInt) -> Option<Vec<BigInt>> {
    if n.is_zero() { return None; }
    let n = n.abs().to_u128()?;
    if n > 1_000_000_000_000_000_000 { return None; }
    let facteurs = crate::maths::entiers::facteurs_u128(n);
    let mut divs: Vec<u128> = vec![1];
    for (p, e) in facteurs {
        let mut nouveaux = Vec::new();
        for d in &divs {
            let mut pk = 1u128;
            for _ in 0..=e {
                nouveaux.push(d * pk);
                pk *= p;
            }
        }
        divs = nouveaux;
        if divs.len() > 200_000 { return None; }
    }
    divs.sort();
    Some(divs.into_iter().map(BigInt::from).collect())
}

/// Factorise un polynôme sans facteur carré : racines rationnelles, puis
/// Kronecker (facteurs de degré 2 et 3), puis substitution x → x^k.
fn factoriser_sans_carre(p: &PolyQ) -> Vec<PolyQ> {
    let mut reste = p.clone();
    let mut res = Vec::new();
    for r in p.racines_rationnelles() {
        let lin = PolyQ::new(vec![-r.clone(), q(1)]);
        let (quot, rem) = reste.divrem(&lin);
        if rem.est_zero() {
            res.push(lin);
            reste = quot;
        }
    }
    if reste.degre() == 0 { return res; }
    let mut pile = vec![reste];
    while let Some(f) = pile.pop() {
        if f.degre() <= 3 {
            res.push(f);
            continue;
        }
        match chercher_facteur(&f) {
            Some(g) => {
                let (h, _) = f.divrem(&g);
                pile.push(g);
                pile.push(h);
            }
            None => res.push(f),
        }
    }
    res
}

/// Un facteur non trivial de f (degré ≥ 4, sans racine rationnelle), s'il en
/// trouve un.
fn chercher_facteur(f: &PolyQ) -> Option<PolyQ> {
    // f(x) = g(x^k) : factoriser g puis remplacer.
    let indices: Vec<usize> = f.c.iter().enumerate().filter(|(_, a)| !a.is_zero()).map(|(i, _)| i).collect();
    let k = indices.iter().fold(0usize, |acc, i| acc.gcd(i));
    if k >= 2 {
        let g = PolyQ::new((0..=f.degre() / k).map(|i| f.c[i * k].clone()).collect());
        let (_, fg) = g.factoriser();
        for (h, _) in fg {
            if h.degre() >= 1 && h.degre() < g.degre() {
                // h(x^k) divise f.
                let mut c = vec![BigRational::zero(); h.degre() * k + 1];
                for (i, a) in h.c.iter().enumerate() { c[i * k] = a.clone(); }
                let cand = PolyQ::new(c);
                if f.divrem(&cand).1.est_zero() { return Some(cand); }
            }
        }
    }
    for d in 2..=(f.degre() / 2).min(3) {
        if let Some(g) = kronecker(f, d) { return Some(g); }
    }
    None
}

/// Méthode de Kronecker : facteur entier de degré `d` de f (primitif).
fn kronecker(f: &PolyQ, d: usize) -> Option<PolyQ> {
    let (_, prim) = f.primitive();
    let fz = PolyQ::depuis_entiers(&prim);
    // Points où |f| est petit et non nul.
    let mut points: Vec<(i64, BigInt)> = (-12i64..=12)
        .filter_map(|a| {
            let v = fz.eval(&q(a)).to_integer();
            (!v.is_zero()).then_some((a, v))
        })
        .collect();
    points.sort_by_key(|a| a.1.abs());
    points.truncate(d + 1);
    if points.len() < d + 1 { return None; }
    let listes: Vec<Vec<BigInt>> = points.iter().map(|(_, v)| {
        diviseurs(v).map(|ds| ds.iter().flat_map(|x| [x.clone(), -x.clone()]).collect()).unwrap_or_default()
    }).collect();
    if listes.iter().any(|l| l.is_empty()) { return None; }
    let total: f64 = listes.iter().map(|l| l.len() as f64).product();
    if total > 400_000.0 { return None; }
    let xs: Vec<BigRational> = points.iter().map(|(a, _)| q(*a)).collect();
    let mut idx = vec![0usize; d + 1];
    loop {
        // Premier choix toujours positif (le signe global est libre).
        if listes[0][idx[0]].is_positive() {
            let ys: Vec<BigRational> = (0..=d).map(|i| BigRational::from_integer(listes[i][idx[i]].clone())).collect();
            let g = interpoler(&xs, &ys);
            if g.degre() == d && g.c.iter().all(|a| a.is_integer()) && f.divrem(&g).1.est_zero() {
                return Some(g);
            }
        }
        // Combinaison suivante.
        let mut i = 0;
        loop {
            if i > d { return None; }
            idx[i] += 1;
            if idx[i] < listes[i].len() { break; }
            idx[i] = 0;
            i += 1;
        }
    }
}

/// Polynôme d'interpolation de Lagrange.
pub fn interpoler(xs: &[BigRational], ys: &[BigRational]) -> PolyQ {
    let mut res = PolyQ::zero();
    for (i, (xi, yi)) in xs.iter().zip(ys.iter()).enumerate() {
        if yi.is_zero() { continue; }
        let mut terme = PolyQ::constante(yi.clone());
        for (j, xj) in xs.iter().enumerate() {
            if i == j { continue; }
            let denom = xi - xj;
            terme = terme.fois(&PolyQ::new(vec![-xj.clone() / &denom, BigRational::one() / &denom]));
        }
        res = res.plus(&terme);
    }
    res
}

/// Racines d'un polynôme unitaire (coefficients croissants), méthode
/// d'Aberth–Ehrlich puis polissage de Newton.
pub fn racines_aberth(coef: &[Complex64]) -> Vec<Complex64> {
    let n = coef.len() - 1;
    if n == 0 { return vec![]; }
    let eval = |z: Complex64| {
        let mut p = Complex64::new(0.0, 0.0);
        let mut dp = Complex64::new(0.0, 0.0);
        for a in coef.iter().rev() {
            dp = dp * z + p;
            p = p * z + a;
        }
        (p, dp)
    };
    // Borne de Cauchy pour placer les points de départ.
    let borne = 1.0 + coef[..n].iter().map(|a| a.norm()).fold(0.0, f64::max);
    let mut z: Vec<Complex64> = (0..n).map(|k| {
        let angle = 2.0 * std::f64::consts::PI * (k as f64) / (n as f64) + 0.4;
        Complex64::from_polar(borne * 0.5 + 0.1, angle)
    }).collect();
    for _ in 0..500 {
        let mut fini = true;
        for i in 0..n {
            let (p, dp) = eval(z[i]);
            if p.norm() == 0.0 { continue; }
            let ratio = p / dp;
            let somme: Complex64 = (0..n).filter(|&j| j != i).map(|j| {
                let d = z[i] - z[j];
                if d.norm() == 0.0 { Complex64::new(0.0, 0.0) } else { d.inv() }
            }).sum();
            let pas = ratio / (Complex64::new(1.0, 0.0) - ratio * somme);
            if !pas.re.is_finite() || !pas.im.is_finite() { continue; }
            z[i] -= pas;
            if pas.norm() > 1e-14 * z[i].norm().max(1.0) { fini = false; }
        }
        if fini { break; }
    }
    // Nettoyage : parties imaginaires infimes, ordre croissant.
    for r in &mut z {
        if r.im.abs() < 1e-10 * r.re.abs().max(1.0) { r.im = 0.0; }
    }
    z.sort_by(|a, b| a.re.partial_cmp(&b.re).unwrap_or(std::cmp::Ordering::Equal)
        .then(a.im.partial_cmp(&b.im).unwrap_or(std::cmp::Ordering::Equal)));
    z
}

/// Coefficients de `e` vu comme polynôme en `x` : `c[k]` (sans x) devant xᵏ.
/// `None` si `e` n'est pas un polynôme en `x`.
pub fn coefficients(e: &Sym, x: &Sym) -> Option<Vec<Sym>> {
    let d = calcul::developper(e);
    let termes = match &d { Sym::Somme(v) => v.clone(), autre => vec![autre.clone()] };
    let mut c: Vec<Vec<Sym>> = Vec::new();
    for t in termes {
        let (k, reste) = degre_terme(&t, x)?;
        if c.len() <= k { c.resize(k + 1, Vec::new()); }
        c[k].push(reste);
    }
    let mut res: Vec<Sym> = c.into_iter().map(somme).collect();
    while res.last().is_some_and(|s| s.est_zero()) { res.pop(); }
    Some(res)
}

/// Terme `a·xᵏ` (a sans x) : (k, a).
fn degre_terme(t: &Sym, x: &Sym) -> Option<(usize, Sym)> {
    if t.libre_de(x) { return Some((0, t.clone())); }
    if t == x { return Some((1, super::un())); }
    match t {
        Sym::Puiss(b, e) if **b == *x => {
            let k = e.nb()?.entier_i64()?;
            (k >= 0).then_some((k as usize, super::un()))
        }
        Sym::Produit(v) => {
            let mut k = 0usize;
            let mut autres = Vec::new();
            for f in v {
                if f.libre_de(x) { autres.push(f.clone()); continue; }
                let (kf, rf) = degre_terme(f, x)?;
                if !rf.est_un() { return None; }
                k += kf;
            }
            Some((k, produit(autres)))
        }
        _ => None,
    }
}

/// Degré de `e` en `x` (None si ce n'est pas un polynôme en x).
pub fn degre(e: &Sym, x: &Sym) -> Option<usize> {
    coefficients(e, x).map(|c| c.len().saturating_sub(1))
}

/// Racines entières rapides d'un polynôme à coefficients entiers `i128`
/// (pour les tests de cohérence).
#[allow(dead_code)]
pub fn evaluer_i128(c: &[i128], x: i128) -> i128 {
    c.iter().rev().fold(0i128, |acc, a| acc * x + a)
}

/// Polynôme unitaire de racines données.
pub fn depuis_racines(rs: &[BigRational]) -> PolyQ {
    rs.iter().fold(PolyQ::constante(q(1)), |acc, r| acc.fois(&PolyQ::new(vec![-r.clone(), q(1)])))
}

impl PolyQ {
    /// Valeur approchée des coefficients.
    pub fn f64s(&self) -> Vec<f64> {
        self.c.iter().map(|a| a.to_f64().unwrap_or(f64::NAN)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(c: &[i64]) -> PolyQ { PolyQ::new(c.iter().map(|&a| q(a)).collect()) }

    #[test]
    fn division_et_pgcd() {
        // (x² - 1) / (x - 1) = x + 1
        let (qt, r) = p(&[-1, 0, 1]).divrem(&p(&[-1, 1]));
        assert_eq!(qt, p(&[1, 1]));
        assert!(r.est_zero());
        assert_eq!(PolyQ::pgcd(&p(&[-1, 0, 1]), &p(&[1, 2, 1])), p(&[1, 1]));
    }

    #[test]
    fn racines_rationnelles() {
        // 2x² - 3x + 1 = (2x - 1)(x - 1)
        let r = p(&[1, -3, 2]).racines_rationnelles();
        assert_eq!(r, vec![BigRational::new(1.into(), 2.into()), q(1)]);
    }

    #[test]
    fn factorisation() {
        // x⁴ - 5x² + 6 = (x² - 2)(x² - 3)
        let (c, f) = p(&[6, 0, -5, 0, 1]).factoriser();
        assert_eq!(c, q(1));
        assert_eq!(f.len(), 2);
        // x⁴ + 4 = (x² - 2x + 2)(x² + 2x + 2) (Kronecker)
        let (_, f) = p(&[4, 0, 0, 0, 1]).factoriser();
        assert_eq!(f.len(), 2, "{f:?}");
        // (x - 1)²(x + 2)
        let (_, f) = p(&[2, -3, 0, 1]).factoriser();
        assert_eq!(f, vec![(p(&[-1, 1]), 2), (p(&[2, 1]), 1)]);
    }

    #[test]
    fn aberth() {
        let r = p(&[-6, 11, -6, 1]).racines_approchees();
        for (z, attendu) in r.iter().zip([1.0, 2.0, 3.0]) {
            assert!((z.re - attendu).abs() < 1e-9 && z.im.abs() < 1e-9, "{r:?}");
        }
    }
}
