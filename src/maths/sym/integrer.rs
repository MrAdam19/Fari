//! Primitives : linéarité, table des primitives usuelles (aussi de `f(ax + b)`),
//! changement de variable (« la dérivée divise »), intégration par parties
//! (polynôme × exp/sin/cos/ln/arctan…), fractions rationnelles (décomposition
//! en éléments simples sur ℚ), linéarisation de sin² et cos². Chaque primitive
//! trouvée est vérifiée numériquement en la dérivant.

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Signed, Zero};

use super::calcul::{deriver, developper, numer_denom, reduire, simplifier};
use super::poly::{self, PolyQ};
use super::*;

/// Primitive de `e` en `x` (sans constante), ou `None` si aucune méthode
/// n'aboutit.
pub fn integrer(e: &Sym, x: &Sym) -> Option<Sym> {
    let r = integrer_rec(e, x, 0)?;
    // Primitive d'un polynôme : développée (x⁴/4 - x²/2), comme au tableau.
    let r = if super::poly::coefficients(&super::calcul::developper(&r), x).is_some() {
        super::calcul::developper(&r)
    } else {
        simplifier(&r)
    };
    verifier(e, &r, x).then_some(r)
}

/// F' = f en quelques points (là où les deux sont définis).
fn verifier(f: &Sym, primitive: &Sym, x: &Sym) -> bool {
    let Sym::Var(nom) = x else { return true };
    if f.variables().iter().any(|v| v != nom) { return true; }
    let d = deriver(primitive, x);
    for &t in &[0.37, 1.23, 2.71, -0.61, 0.913, 4.4, -2.2, 0.05] {
        let (Some(a), Some(b)) = (f.evaluer(&|v| (v == &**nom).then_some(t)), d.evaluer(&|v| (v == &**nom).then_some(t))) else { continue };
        if !a.is_finite() || !b.is_finite() { continue; }
        if (a - b).abs() > 1e-7 * (1.0 + a.abs()) { return false; }
    }
    true
}

fn integrer_rec(e: &Sym, x: &Sym, prof: u32) -> Option<Sym> {
    if prof > 8 { return None; }
    if e.libre_de(x) { return Some(fois(e.clone(), x.clone())); }
    match e {
        Sym::Somme(v) => {
            let mut res = Vec::with_capacity(v.len());
            for t in v { res.push(integrer_rec(t, x, prof + 1)?); }
            return Some(somme(res));
        }
        Sym::Produit(v) => {
            let (constants, variables): (Vec<Sym>, Vec<Sym>) = v.iter().cloned().partition(|f| f.libre_de(x));
            if !constants.is_empty() {
                let reste = produit(variables);
                return Some(fois(produit(constants), integrer_rec(&reste, x, prof + 1)?));
            }
        }
        _ => {}
    }
    if let Some(r) = table(e, x) { return Some(r); }
    if let Some(r) = lineaire(e, x) { return Some(r); }
    if let Some(r) = fraction_rationnelle(e, x) { return Some(r); }
    if let Some(r) = derivee_divise(e, x, prof) { return Some(r); }
    if let Some(r) = par_parties(e, x, prof) { return Some(r); }
    // Développer puis réessayer.
    let d = developper(e);
    if d != *e && matches!(d, Sym::Somme(_)) {
        if let Some(r) = integrer_rec(&d, x, prof + 1) { return Some(r); }
    }
    // Linéariser sin², cos², sin·cos.
    let l = lineariser(e);
    if l != *e {
        if let Some(r) = integrer_rec(&developper(&l), x, prof + 1) { return Some(r); }
    }
    // sin² = 1 − cos² pour les puissances impaires.
    None
}

/// Primitives directes en `x`.
fn table(e: &Sym, x: &Sym) -> Option<Sym> {
    if e == x { return Some(divise(carre(x.clone()), n(2))); }
    match e {
        Sym::Puiss(b, k) if **b == *x && k.libre_de(x) => {
            if k.est_entier(-1) { return Some(fonction(Fonc::Ln, fonction(Fonc::Abs, x.clone()))); }
            let k1 = plus((**k).clone(), un());
            Some(divise(puissance(x.clone(), k1.clone()), k1))
        }
        // a^x
        Sym::Puiss(b, k) if b.libre_de(x) && **k == *x => Some(divise(e.clone(), fonction(Fonc::Ln, (**b).clone()))),
        Sym::Fn(f, a) if **a == *x => {
            let u = x.clone();
            Some(match f {
                Fonc::Exp => e.clone(),
                Fonc::Sin => oppose(fonction(Fonc::Cos, u)),
                Fonc::Cos => fonction(Fonc::Sin, u),
                Fonc::Tan => oppose(fonction(Fonc::Ln, fonction(Fonc::Abs, fonction(Fonc::Cos, u)))),
                Fonc::Sinh => fonction(Fonc::Cosh, u),
                Fonc::Cosh => fonction(Fonc::Sinh, u),
                Fonc::Tanh => fonction(Fonc::Ln, fonction(Fonc::Cosh, u)),
                Fonc::Ln => moins(fois(u.clone(), fonction(Fonc::Ln, u.clone())), u),
                Fonc::Atan => moins(fois(u.clone(), fonction(Fonc::Atan, u.clone())), divise(fonction(Fonc::Ln, plus(carre(u.clone()), un())), n(2))),
                Fonc::Asin => plus(fois(u.clone(), fonction(Fonc::Asin, u.clone())), racine(moins(un(), carre(u)))),
                Fonc::Acos => moins(fois(u.clone(), fonction(Fonc::Acos, u.clone())), racine(moins(un(), carre(u)))),
                Fonc::Asinh => moins(fois(u.clone(), fonction(Fonc::Asinh, u.clone())), racine(plus(carre(u.clone()), un()))),
                Fonc::Acosh => moins(fois(u.clone(), fonction(Fonc::Acosh, u.clone())), racine(moins(carre(u.clone()), un()))),
                Fonc::Atanh => plus(fois(u.clone(), fonction(Fonc::Atanh, u.clone())), divise(fonction(Fonc::Ln, moins(un(), carre(u))), n(2))),
                Fonc::Abs => divise(fois(x.clone(), fonction(Fonc::Abs, x.clone())), n(2)),
                Fonc::Signe => fonction(Fonc::Abs, x.clone()),
                _ => return None,
            })
        }
        // 1/(1 + x²), 1/√(1 − x²), 1/cos²
        Sym::Puiss(b, k) => {
            let kb = k.nb()?;
            if let Some(c) = poly::coefficients(b, x) {
                if c.len() == 3 && c[1].est_zero() && c[0].est_un() && c[2].est_un() && kb.entier_i64() == Some(-1) {
                    return Some(fonction(Fonc::Atan, x.clone()));
                }
                if c.len() == 3 && c[1].est_zero() && c[0].est_un() && c[2].est_entier(-1) && kb.egal(&Nb::frac(-1, 2)) {
                    return Some(fonction(Fonc::Asin, x.clone()));
                }
                if c.len() == 3 && c[1].est_zero() && c[2].est_un() && kb.egal(&Nb::frac(-1, 2)) {
                    // 1/√(x² + a) = ln|x + √(x² + a)|
                    return Some(fonction(Fonc::Ln, fonction(Fonc::Abs, plus(x.clone(), racine((**b).clone())))));
                }
            }
            if let (Sym::Fn(Fonc::Cos, a), Some(-2)) = (&**b, kb.entier_i64()) {
                if **a == *x { return Some(fonction(Fonc::Tan, x.clone())); }
            }
            if let (Sym::Fn(Fonc::Sin, a), Some(-2)) = (&**b, kb.entier_i64()) {
                if **a == *x { return Some(oppose(divise(fonction(Fonc::Cos, x.clone()), fonction(Fonc::Sin, x.clone())))); }
            }
            None
        }
        _ => None,
    }
}

/// `f(a·x + b)` avec f dans la table : F(a·x + b)/a.
fn lineaire(e: &Sym, x: &Sym) -> Option<Sym> {
    let (interieur, rebatir): (Sym, Box<dyn Fn(Sym) -> Sym>) = match e {
        Sym::Fn(f, a) => { let f = *f; ((**a).clone(), Box::new(move |u| fonction(f, u))) }
        Sym::Puiss(b, k) if k.libre_de(x) => { let k = (**k).clone(); ((**b).clone(), Box::new(move |u| puissance(u, k.clone()))) }
        Sym::Puiss(b, k) if b.libre_de(x) => { let b = (**b).clone(); ((**k).clone(), Box::new(move |u| puissance(b.clone(), u))) }
        _ => return None,
    };
    if interieur == *x { return None; }
    let c = poly::coefficients(&interieur, x)?;
    if c.len() != 2 || !c[1].libre_de(x) { return None; }
    let t = var("τ");
    let f_t = rebatir(t.clone());
    let primitive_t = table(&f_t, &t)?;
    Some(divise(primitive_t.substituer(&t, &interieur), c[1].clone()))
}

/// Changement de variable u = g(x) quand f = h(u)·u'.
fn derivee_divise(e: &Sym, x: &Sym, prof: u32) -> Option<Sym> {
    let mut candidats = Vec::new();
    sous_expressions(e, x, &mut candidats);
    let t = var("τ");
    for u in candidats {
        if u == *x { continue; }
        let du = deriver(&u, x);
        if du.est_zero() { continue; }
        let quotient = reduire(&divise(e.clone(), du));
        let en_t = quotient.substituer(&u, &t);
        // Remplacer aussi les puissances de u : u² ↔ (u)²…
        let en_t = remplacer_puissances(&en_t, &u, &t);
        if !en_t.libre_de(x) { continue; }
        if let Some(p) = integrer_rec(&en_t, &t, prof + 1) {
            return Some(p.substituer(&t, &u));
        }
    }
    None
}

/// Remplace les xᵏ par tᵐ quand u = x^j et j divise k.
fn remplacer_puissances(e: &Sym, u: &Sym, t: &Sym) -> Sym {
    if let Sym::Puiss(ub, uk) = u {
        if let Some(j) = uk.nb().and_then(Nb::entier_i64) {
            fn parcourir(e: &Sym, ub: &Sym, j: i64, t: &Sym) -> Sym {
                if let Sym::Puiss(b, k) = e {
                    if **b == *ub {
                        if let Some(kk) = k.nb().and_then(Nb::entier_i64) {
                            if j != 0 && kk % j == 0 { return puissance(t.clone(), n(kk / j)); }
                        }
                    }
                }
                e.transformer(&mut |o| parcourir(o, ub, j, t))
            }
            return parcourir(e, ub, j, t);
        }
    }
    e.clone()
}

fn sous_expressions(e: &Sym, x: &Sym, acc: &mut Vec<Sym>) {
    if e.libre_de(x) { return; }
    match e {
        Sym::Fn(_, a) => {
            if !acc.contains(e) { acc.push(e.clone()); }
            if !acc.contains(a) { acc.push((**a).clone()); }
            sous_expressions(a, x, acc);
        }
        Sym::Puiss(b, k) => {
            if !acc.contains(b) { acc.push((**b).clone()); }
            if !k.libre_de(x) && !acc.contains(k) { acc.push((**k).clone()); }
            if !acc.contains(e) && !k.nb().is_some_and(|k| k.est_negatif()) { acc.push(e.clone()); }
            sous_expressions(b, x, acc);
            sous_expressions(k, x, acc);
        }
        Sym::Produit(v) | Sym::Somme(v) => v.iter().for_each(|f| sous_expressions(f, x, acc)),
        _ => {}
    }
}

/// Intégration par parties : P(x)·g(x) avec g ∈ {exp, sin, cos, sinh, cosh}
/// (tabulaire), P(x)·ln/arctan/arcsin (u = la fonction), e^(ax)·sin/cos.
fn par_parties(e: &Sym, x: &Sym, prof: u32) -> Option<Sym> {
    let Sym::Produit(v) = e else {
        return None;
    };
    // Séparer polynôme et partie transcendante.
    let (poly_f, autres): (Vec<Sym>, Vec<Sym>) = v.iter().cloned().partition(|f| poly::degre(f, x).is_some());
    let p = produit(poly_f);
    let g = produit(autres.clone());
    if autres.len() == 1 {
        match &g {
            Sym::Fn(Fonc::Exp | Fonc::Sin | Fonc::Cos | Fonc::Sinh | Fonc::Cosh, _) | Sym::Puiss(..) if poly::degre(&p, x).is_some_and(|d| d >= 1) && !matches!(&g, Sym::Puiss(b, _) if !b.libre_de(x)) => {
                // ∫P·g = Σ (−1)^k P^(k)·G_(k+1)
                let mut termes = Vec::new();
                let mut pk = p.clone();
                let mut gk = g.clone();
                let mut signe = 1;
                for _ in 0..40 {
                    if pk.est_zero() { break; }
                    gk = integrer_rec(&gk, x, prof + 1)?;
                    termes.push(fois(n(signe), fois(pk.clone(), gk.clone())));
                    pk = deriver(&pk, x);
                    signe = -signe;
                }
                return Some(somme(termes));
            }
            Sym::Fn(Fonc::Ln | Fonc::Atan | Fonc::Asin | Fonc::Acos | Fonc::Atanh | Fonc::Asinh, _) => {
                // u = g, dv = P dx
                let vp = integrer_rec(&p, x, prof + 1)?;
                let reste = reduire(&fois(vp.clone(), deriver(&g, x)));
                let ir = integrer_rec(&developper(&reste), x, prof + 1)
                    .or_else(|| integrer_rec(&reste, x, prof + 1))?;
                return Some(moins(fois(vp, g), ir));
            }
            Sym::Puiss(b, k) if poly::degre(&p, x).is_some_and(|d| d >= 1) => {
                // ln(x)^n · P : récurrence par parties
                if let (Sym::Fn(Fonc::Ln, _), Some(kk)) = (&**b, k.nb().and_then(Nb::entier_i64)) {
                    if kk >= 2 {
                        let vp = integrer_rec(&p, x, prof + 1)?;
                        let reste = reduire(&fois(vp.clone(), deriver(&g, x)));
                        let ir = integrer_rec(&developper(&reste), x, prof + 1)?;
                        return Some(moins(fois(vp, g), ir));
                    }
                }
            }
            _ => {}
        }
    }
    // e^(ax)·sin(bx) et e^(ax)·cos(bx)
    if autres.len() == 2 && p.libre_de(x) {
        let (mut ex, mut tr) = (None, None);
        for f in &autres {
            match f {
                Sym::Fn(Fonc::Exp, a) => ex = Some((**a).clone()),
                Sym::Fn(Fonc::Sin | Fonc::Cos, _) => tr = Some(f.clone()),
                _ => {}
            }
        }
        if let (Some(ea), Some(t)) = (ex, tr) {
            let ca = poly::coefficients(&ea, x)?;
            let Sym::Fn(ft, ta) = &t else { return None };
            let cb = poly::coefficients(ta, x)?;
            if ca.len() != 2 || cb.len() != 2 { return None; }
            let (a, b) = (ca[1].clone(), cb[1].clone());
            let den = plus(carre(a.clone()), carre(b.clone()));
            let ex_f = fonction(Fonc::Exp, ea);
            let (s, c) = (fonction(Fonc::Sin, (**ta).clone()), fonction(Fonc::Cos, (**ta).clone()));
            let num = match ft {
                Fonc::Sin => moins(fois(a, s), fois(b, c)),
                _ => plus(fois(a, c), fois(b, s)),
            };
            return Some(fois(p, divise(fois(ex_f, num), den)));
        }
    }
    None
}

/// sin²u → (1 − cos 2u)/2, cos²u → (1 + cos 2u)/2, sin u·cos u → sin(2u)/2.
fn lineariser(e: &Sym) -> Sym {
    match e {
        Sym::Puiss(b, k) => {
            if let (Sym::Fn(f @ (Fonc::Sin | Fonc::Cos), u), Some(kk)) = (&**b, k.nb().and_then(Nb::entier_i64)) {
                if kk >= 2 && kk % 2 == 0 {
                    let deux_u = fois(n(2), (**u).clone());
                    let base = if *f == Fonc::Sin {
                        divise(moins(un(), fonction(Fonc::Cos, deux_u)), n(2))
                    } else {
                        divise(plus(un(), fonction(Fonc::Cos, deux_u)), n(2))
                    };
                    return puissance(base, n(kk / 2));
                }
            }
            e.transformer(&mut lineariser)
        }
        Sym::Produit(v) => {
            // sin(u)·cos(u)
            let s = v.iter().position(|f| matches!(f, Sym::Fn(Fonc::Sin, _)));
            let c = v.iter().position(|f| matches!(f, Sym::Fn(Fonc::Cos, _)));
            if let (Some(i), Some(j)) = (s, c) {
                if let (Sym::Fn(_, a), Sym::Fn(_, b)) = (&v[i], &v[j]) {
                    if a == b {
                        let mut reste: Vec<Sym> = v.iter().enumerate().filter(|(k, _)| *k != i && *k != j).map(|(_, f)| f.clone()).collect();
                        reste.push(divise(fonction(Fonc::Sin, fois(n(2), (**a).clone())), n(2)));
                        return produit(reste);
                    }
                }
            }
            produit(v.iter().map(lineariser).collect())
        }
        _ => e.transformer(&mut lineariser),
    }
}

/// Fractions rationnelles P/Q à coefficients rationnels : division puis
/// éléments simples (facteurs linéaires de toute multiplicité, facteurs du
/// second degré simples ou multiples par récurrence).
fn fraction_rationnelle(e: &Sym, x: &Sym) -> Option<Sym> {
    let (quot, elements) = decomposer(e, x)?;
    let mut res = vec![integrer_poly(&quot, x)];
    for (a, f, j) in &elements {
        if f.degre() > 2 { return None; }
        res.push(integrer_element(a, f, *j, x)?);
    }
    Some(somme(res))
}

/// Décomposition en éléments simples sur ℚ d'une fraction rationnelle :
/// partie entière Q et termes A/fʲ (f irréductible, deg A < deg f).
pub type Decomposition = (PolyQ, Vec<(PolyQ, PolyQ, u32)>);

pub fn decomposer(e: &Sym, x: &Sym) -> Option<Decomposition> {
    let (num, den) = numer_denom(e);
    if den.libre_de(x) { return None; }
    let pn = PolyQ::depuis_sym(&developper(&num), x)?;
    let pd = PolyQ::depuis_sym(&developper(&den), x)?;
    let (quot, reste) = pn.divrem(&pd);
    if reste.est_zero() { return Some((quot, vec![])); }
    let (c, facteurs) = pd.factoriser();
    // Inconnues : pour (f, m), coefficients des Aⱼ/fʲ (j = 1..m), Aⱼ de degré < deg f.
    let mut blocs: Vec<(PolyQ, u32, usize)> = Vec::new(); // (facteur, puissance j, nb inconnues)
    for (f, m) in &facteurs {
        for j in 1..=*m { blocs.push((f.clone(), j, f.degre())); }
    }
    let nb_inconnues: usize = blocs.iter().map(|b| b.2).sum();
    let mut prod_total = PolyQ::constante(c.clone());
    for (f, m) in &facteurs { prod_total = prod_total.fois(&f.puissance(*m)); }
    // reste = Σ Aⱼ · (Q / fʲ)
    let mut colonnes: Vec<PolyQ> = Vec::with_capacity(nb_inconnues);
    for (f, j, nbi) in &blocs {
        let cofacteur = prod_total.divrem(&f.puissance(*j)).0;
        for k in 0..*nbi {
            colonnes.push(cofacteur.fois(&PolyQ::x().puissance(k as u32)));
        }
    }
    let lignes = pd.degre();
    let mut m: Vec<Vec<BigRational>> = (0..lignes).map(|i| {
        let mut l: Vec<BigRational> = colonnes.iter().map(|p| p.c.get(i).cloned().unwrap_or_default()).collect();
        l.push(reste.c.get(i).cloned().unwrap_or_default());
        l
    }).collect();
    let sol = crate::maths::matrice::gauss_rationnel(&mut m, nb_inconnues)?;
    let mut idx = 0;
    let mut elements = Vec::new();
    for (f, j, nbi) in &blocs {
        let a = PolyQ::new(sol[idx..idx + nbi].to_vec());
        idx += nbi;
        if !a.est_zero() { elements.push((a, f.clone(), *j)); }
    }
    Some((quot, elements))
}

/// Décomposition en éléments simples, sous forme d'expression.
pub fn elements_simples(e: &Sym, x: &Sym) -> Option<Sym> {
    let (quot, elements) = decomposer(e, x)?;
    let mut termes = vec![quot.vers_sym(x)];
    for (a, f, j) in elements {
        // Facteur unitaire au dénominateur : A/(c·g)ʲ = (A/cʲ)/gʲ
        let c = f.dominant();
        let g = f.unitaire();
        let a = a.echelle(&(BigRational::one() / num_traits::pow::Pow::pow(&c, j as u64)));
        let gj = if j == 1 { g.vers_sym(x) } else { Sym::Puiss(Box::new(g.vers_sym(x)), Box::new(n(j as i64))) };
        termes.push(divise(a.vers_sym(x), gj));
    }
    Some(somme(termes))
}

fn integrer_poly(p: &PolyQ, x: &Sym) -> Sym {
    somme(p.c.iter().enumerate().map(|(i, a)| {
        let k = BigRational::from_integer(BigInt::from(i as i64 + 1));
        produit(vec![nq(a / &k), puissance(x.clone(), nq(k))])
    }).collect())
}

/// ∫ A(x)/f(x)^j, deg A < deg f ≤ 2.
fn integrer_element(a: &PolyQ, f: &PolyQ, j: u32, x: &Sym) -> Option<Sym> {
    let fs = f.vers_sym(x);
    if f.degre() == 1 {
        // a/(px + q)^j
        let (c0, p) = (a.c.first().cloned().unwrap_or_default(), f.c[1].clone());
        let coef = nq(c0 / &p);
        return Some(if j == 1 {
            fois(coef, fonction(Fonc::Ln, fonction(Fonc::Abs, fs)))
        } else {
            let k = 1 - j as i64;
            fois(divise(coef, n(k)), puissance(fs, n(k)))
        });
    }
    // (Bx + C)/(x² + px + q)^j avec f = c2·(x² + px + q)
    let c2 = f.c[2].clone();
    let (p, qq) = (&f.c[1] / &c2, &f.c[0] / &c2);
    let b = a.c.get(1).cloned().unwrap_or_default() / &c2;
    let c = a.c.first().cloned().unwrap_or_default() / &c2;
    let unitaire = f.unitaire().vers_sym(x);
    // Bx + C = (B/2)(2x + p) + (C − Bp/2)
    let demi_b = &b / BigRational::from_integer(2.into());
    let reste_c = &c - &demi_b * &p;
    let quatre_q_moins_p2 = BigRational::from_integer(4.into()) * &qq - &p * &p;
    if !quatre_q_moins_p2.is_positive() { return None; }
    let k = racine(nq(quatre_q_moins_p2.clone()));
    let mut termes = Vec::new();
    if j == 1 {
        if !demi_b.is_zero() { termes.push(fois(nq(demi_b), fonction(Fonc::Ln, unitaire.clone()))); }
        if !reste_c.is_zero() {
            let arg = divise(plus(fois(n(2), x.clone()), nq(p.clone())), k.clone());
            termes.push(fois(divise(fois(n(2), nq(reste_c)), k), fonction(Fonc::Atan, arg)));
        }
        let _ = c2;
        return Some(somme(termes));
    }
    // j ≥ 2 : partie en (2x+p) directe, partie constante par récurrence
    // I_j = (2x+p)/((j−1)Δ(x²+px+q)^(j−1)) + 2(2j−3)/((j−1)Δ) I_(j−1), Δ = 4q − p².
    if !demi_b.is_zero() {
        let k1 = 1 - j as i64;
        termes.push(fois(divise(nq(demi_b), n(k1)), puissance(unitaire.clone(), n(k1))));
    }
    if !reste_c.is_zero() {
        termes.push(fois(nq(reste_c), integrale_quadratique(&unitaire, &p, &quatre_q_moins_p2, j, x)));
    }
    Some(somme(termes))
}

/// ∫ dx/(x² + px + q)^j.
fn integrale_quadratique(u: &Sym, p: &BigRational, delta: &BigRational, j: u32, x: &Sym) -> Sym {
    if j == 1 {
        let k = racine(nq(delta.clone()));
        let arg = divise(plus(fois(n(2), x.clone()), nq(p.clone())), k.clone());
        return fois(divise(n(2), k), fonction(Fonc::Atan, arg));
    }
    let jm1 = BigRational::from_integer(BigInt::from(j as i64 - 1));
    let a = divise(plus(fois(n(2), x.clone()), nq(p.clone())), fois(nq(&jm1 * delta), puissance(u.clone(), nq(jm1.clone()))));
    let coef = BigRational::from_integer(BigInt::from(2 * (2 * j as i64 - 3))) / (&jm1 * delta);
    plus(a, fois(nq(coef), integrale_quadratique(u, p, delta, j - 1, x)))
}

/// Intégrale définie exacte ∫ₐᵇ, ou `None` (bornes non numériques, singularité
/// dans l'intervalle, primitive introuvable).
pub fn integrale_definie(e: &Sym, x: &Sym, a: &calcul::Point, b: &calcul::Point) -> Option<Result<Sym, String>> {
    let primitive = integrer(e, x)?;
    // Singularités dans ]a, b[ : racines réelles du dénominateur.
    let (_, den) = numer_denom(&reduire(e));
    let borne = |p: &calcul::Point| match p {
        calcul::Point::Fini(s) => s.constante().map(|c| c.re),
        calcul::Point::PlusInf => Some(f64::INFINITY),
        calcul::Point::MoinsInf => Some(f64::NEG_INFINITY),
    };
    let (fa, fb) = (borne(a)?, borne(b)?);
    let (lo, hi) = if fa <= fb { (fa, fb) } else { (fb, fa) };
    if !den.libre_de(x) {
        let pd = PolyQ::depuis_sym(&developper(&den), x)?;
        for r in pd.racines_approchees() {
            if r.im.abs() < 1e-12 && r.re > lo && r.re < hi {
                return Some(Err(format!("l'intégrande n'est pas défini en x = {} dans l'intervalle", crate::maths::nombre::fmt_reel(r.re))));
            }
        }
    }
    let val = |p: &calcul::Point, cote: i8| calcul::limite(&primitive, x, p, cote);
    let (va, vb) = (val(a, if fa <= fb { 1 } else { -1 }), val(b, if fa <= fb { -1 } else { 1 }));
    Some(match (va, vb) {
        (calcul::Ext::Fini(u), calcul::Ext::Fini(w)) => Ok(simplifier(&moins(w, u))),
        (calcul::Ext::Aucune, _) | (_, calcul::Ext::Aucune) => Err("intégrale impropre sans limite".into()),
        _ => Err("intégrale impropre divergente".into()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::maths::sym::affichage::afficher;

    fn x() -> Sym { var("x") }
    fn prim(e: Sym) -> String { afficher(&integrer(&e, &x()).expect("primitive")) }

    #[test]
    fn usuelles() {
        assert_eq!(prim(carre(x())), "x³/3");
        assert_eq!(prim(divise(un(), x())), "ln(|x|)");
        assert_eq!(prim(fonction(Fonc::Exp, fois(n(2), x()))), "e^(2x)/2");
        assert_eq!(prim(fonction(Fonc::Cos, x())), "sin(x)");
        assert_eq!(prim(divise(un(), plus(carre(x()), un()))), "atan(x)");
    }

    #[test]
    fn changement_de_variable() {
        // 2x·e^(x²) → e^(x²)
        assert_eq!(prim(produit(vec![n(2), x(), fonction(Fonc::Exp, carre(x()))])), "e^(x²)");
        // ln(x)/x → ln(x)²/2
        assert_eq!(prim(divise(fonction(Fonc::Ln, x()), x())), "ln(x)²/2");
    }

    #[test]
    fn parties() {
        assert_eq!(prim(fois(x(), fonction(Fonc::Exp, x()))), "(x - 1)·e^x");
        assert!(integrer(&fois(x(), fonction(Fonc::Ln, x())), &x()).is_some());
        assert!(integrer(&fois(fonction(Fonc::Exp, x()), fonction(Fonc::Sin, x())), &x()).is_some());
    }

    #[test]
    fn rationnelles() {
        // 1/(x² − 1) = (1/2)(ln|x − 1| − ln|x + 1|)
        assert!(integrer(&divise(un(), moins(carre(x()), un())), &x()).is_some());
        assert!(integrer(&divise(x(), plus(plus(carre(x()), x()), un())), &x()).is_some());
    }

    #[test]
    fn trigo() {
        assert!(integrer(&carre(fonction(Fonc::Sin, x())), &x()).is_some());
        assert!(integrer(&fois(fonction(Fonc::Sin, x()), fonction(Fonc::Cos, x())), &x()).is_some());
    }

    #[test]
    fn definie() {
        let r = integrale_definie(&carre(x()), &x(), &calcul::Point::Fini(zero()), &calcul::Point::Fini(n(3))).unwrap().unwrap();
        assert_eq!(r, n(9));
        let r = integrale_definie(&fonction(Fonc::Exp, oppose(x())), &x(), &calcul::Point::Fini(zero()), &calcul::Point::PlusInf).unwrap().unwrap();
        assert_eq!(r, un());
    }
}
