//! Calculs sur les expressions : développer, dériver, réduire au même
//! dénominateur, simplifier, factoriser, limites, développements de Taylor.

use num_bigint::BigInt;
use num_integer::Integer;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};

use super::poly::{self, PolyQ};
use super::*;

// ─── Développer ──────────────────────────────────────────────────────────

/// Développe produits et puissances entières positives de sommes.
pub fn developper(e: &Sym) -> Sym {
    match e {
        Sym::Somme(v) => somme(v.iter().map(developper).collect()),
        Sym::Produit(v) => {
            let facteurs: Vec<Sym> = v.iter().map(developper).collect();
            facteurs.into_iter().fold(un(), |acc, f| distribuer(&acc, &f))
        }
        Sym::Puiss(b, ex) => {
            let b = developper(b);
            let ex = developper(ex);
            if let (Sym::Somme(_), Some(k)) = (&b, ex.nb().and_then(Nb::entier_i64)) {
                if (2..=60).contains(&k) {
                    let mut r = b.clone();
                    for _ in 1..k { r = distribuer(&r, &b); }
                    return r;
                }
            }
            puissance(b, ex)
        }
        Sym::Fn(f, a) => fonction(*f, developper(a)),
        Sym::Egal(a, b) => Sym::Egal(Box::new(developper(a)), Box::new(developper(b))),
        Sym::Ineg(r, a, b) => Sym::Ineg(*r, Box::new(developper(a)), Box::new(developper(b))),
        autre => autre.clone(),
    }
}

/// Produit de deux expressions développées, sommes distribuées.
fn distribuer(a: &Sym, b: &Sym) -> Sym {
    let ta = match a { Sym::Somme(v) => v.clone(), x => vec![x.clone()] };
    let tb = match b { Sym::Somme(v) => v.clone(), x => vec![x.clone()] };
    let mut termes = Vec::with_capacity(ta.len() * tb.len());
    for x in &ta {
        for y in &tb { termes.push(produit(vec![x.clone(), y.clone()])); }
    }
    somme(termes)
}

// ─── Dériver ─────────────────────────────────────────────────────────────

/// Dérivée par rapport à `x`.
pub fn deriver(e: &Sym, x: &Sym) -> Sym {
    if e.libre_de(x) { return if let Sym::Egal(..) | Sym::Ineg(..) = e { e.transformer(&mut |o| deriver(o, x)) } else { zero() }; }
    match e {
        _ if e == x => un(),
        Sym::Somme(v) => somme(v.iter().map(|t| deriver(t, x)).collect()),
        Sym::Produit(v) => {
            let mut termes = Vec::with_capacity(v.len());
            for i in 0..v.len() {
                if v[i].libre_de(x) { continue; }
                let mut facteurs = v.clone();
                facteurs[i] = deriver(&v[i], x);
                termes.push(produit(facteurs));
            }
            somme(termes)
        }
        Sym::Puiss(b, ex) => {
            let (b, ex) = (&**b, &**ex);
            if ex.libre_de(x) {
                // (u^n)' = n·u^(n−1)·u'
                produit(vec![ex.clone(), puissance(b.clone(), moins(ex.clone(), un())), deriver(b, x)])
            } else if b.libre_de(x) {
                // (a^v)' = a^v·ln(a)·v'
                produit(vec![e.clone(), fonction(Fonc::Ln, b.clone()), deriver(ex, x)])
            } else {
                // (u^v)' = u^v·(v'·ln(u) + v·u'/u)
                produit(vec![e.clone(), plus(
                    fois(deriver(ex, x), fonction(Fonc::Ln, b.clone())),
                    divise(fois(ex.clone(), deriver(b, x)), b.clone()),
                )])
            }
        }
        Sym::Fn(f, u) => {
            let u = &**u;
            let du = deriver(u, x);
            let externe = match f {
                Fonc::Sin => fonction(Fonc::Cos, u.clone()),
                Fonc::Cos => oppose(fonction(Fonc::Sin, u.clone())),
                Fonc::Tan => plus(un(), carre(fonction(Fonc::Tan, u.clone()))),
                Fonc::Asin => puissance(moins(un(), carre(u.clone())), q(-1, 2)),
                Fonc::Acos => oppose(puissance(moins(un(), carre(u.clone())), q(-1, 2))),
                Fonc::Atan => puissance(plus(un(), carre(u.clone())), n(-1)),
                Fonc::Sinh => fonction(Fonc::Cosh, u.clone()),
                Fonc::Cosh => fonction(Fonc::Sinh, u.clone()),
                Fonc::Tanh => moins(un(), carre(fonction(Fonc::Tanh, u.clone()))),
                Fonc::Asinh => puissance(plus(carre(u.clone()), un()), q(-1, 2)),
                Fonc::Acosh => puissance(moins(carre(u.clone()), un()), q(-1, 2)),
                Fonc::Atanh => puissance(moins(un(), carre(u.clone())), n(-1)),
                Fonc::Exp => e.clone(),
                Fonc::Ln => puissance(u.clone(), n(-1)),
                Fonc::Abs => fonction(Fonc::Signe, u.clone()),
                Fonc::Signe | Fonc::Plancher | Fonc::Plafond => zero(),
            };
            fois(externe, du)
        }
        Sym::Egal(a, b) => Sym::Egal(Box::new(deriver(a, x)), Box::new(deriver(b, x))),
        Sym::Ineg(r, a, b) => Sym::Ineg(*r, Box::new(deriver(a, x)), Box::new(deriver(b, x))),
        _ => zero(),
    }
}

// ─── Fractions ───────────────────────────────────────────────────────────

/// Numérateur et dénominateur après réduction au même dénominateur.
pub fn numer_denom(e: &Sym) -> (Sym, Sym) {
    match e {
        Sym::Somme(v) => {
            let mut n_acc = zero();
            let mut d_acc = un();
            for t in v {
                let (nt, dt) = numer_denom(t);
                if dt == d_acc {
                    n_acc = plus(n_acc, nt);
                } else if dt.est_un() {
                    n_acc = plus(n_acc, fois(nt, d_acc.clone()));
                } else if d_acc.est_un() {
                    n_acc = plus(fois(n_acc, dt.clone()), nt);
                    d_acc = dt;
                } else {
                    // Dénominateur commun : ppcm des facteurs.
                    let (commun, fa, fb) = ppcm_facteurs(&d_acc, &dt);
                    n_acc = plus(fois(n_acc, fb), fois(nt, fa));
                    d_acc = commun;
                }
            }
            (n_acc, d_acc)
        }
        Sym::Produit(v) => {
            let mut nums = Vec::new();
            let mut dens = Vec::new();
            for f in v {
                let (nf, df) = numer_denom(f);
                nums.push(nf);
                dens.push(df);
            }
            (produit(nums), produit(dens))
        }
        Sym::Puiss(b, ex) => {
            if ex.semble_negatif() {
                let pos = oppose((**ex).clone());
                let (nb, db) = numer_denom(b);
                (puissance(db, pos.clone()), puissance(nb, pos))
            } else if ex.nb().is_some_and(|k| k.est_entier()) {
                let (nb, db) = numer_denom(b);
                (puissance(nb, (**ex).clone()), puissance(db, (**ex).clone()))
            } else {
                (e.clone(), un())
            }
        }
        Sym::Nb(Nb::Q(r)) if !r.is_integer() => (nq(BigRational::from_integer(r.numer().clone())), nq(BigRational::from_integer(r.denom().clone()))),
        _ => (e.clone(), un()),
    }
}

/// Facteurs (base, exposant entier) d'un produit.
fn facteurs_de(e: &Sym) -> Vec<(Sym, BigRational)> {
    let liste = match e { Sym::Produit(v) => v.clone(), x => vec![x.clone()] };
    liste.into_iter().map(|f| {
        match &f {
            Sym::Puiss(b, ex) => match ex.nb() {
                Some(Nb::Q(k)) => ((**b).clone(), k.clone()),
                _ => (f.clone(), BigRational::one()),
            },
            Sym::Nb(_) => (f.clone(), BigRational::one()),
            _ => (f.clone(), BigRational::one()),
        }
    }).collect()
}

/// ppcm(a, b) au sens des facteurs, et les multiplicateurs fa, fb tels que
/// a·fb… : renvoie (ppcm, ppcm/b, ppcm/a).
fn ppcm_facteurs(a: &Sym, b: &Sym) -> (Sym, Sym, Sym) {
    let fa = facteurs_de(a);
    let fb = facteurs_de(b);
    let mut l: Vec<(Sym, BigRational)> = fa.clone();
    for (base, k) in &fb {
        match l.iter_mut().find(|(x, _)| x == base) {
            Some((_, kl)) => if k > kl { *kl = k.clone() },
            None => l.push((base.clone(), k.clone())),
        }
    }
    let ppcm = produit(l.iter().map(|(b, k)| puissance(b.clone(), nq(k.clone()))).collect());
    let pour_a = divise(ppcm.clone(), a.clone());
    let pour_b = divise(ppcm.clone(), b.clone());
    (ppcm, pour_b, pour_a)
}

/// Fraction réduite : numérateur et dénominateur sans facteur commun.
pub fn reduire(e: &Sym) -> Sym {
    if let Sym::Egal(..) | Sym::Ineg(..) = e { return e.transformer(&mut |o| reduire(o)); }
    let (n_, d_) = numer_denom(e);
    if d_.est_un() { return developper(&n_); }
    let (n_, d_) = (developper(&n_), developper(&d_));
    let (n2, d2) = annuler(&n_, &d_);
    if d2.est_un() { return n2; }
    divise(n2, d2)
}

/// Simplifie n/d par leurs facteurs communs.
pub fn annuler(n_: &Sym, d_: &Sym) -> (Sym, Sym) {
    let vars: Vec<_> = {
        let mut v = n_.variables();
        v.extend(d_.variables());
        v.sort();
        v.dedup();
        v
    };
    if vars.len() == 1 {
        let x = Sym::Var(vars[0].clone());
        if let (Some(pn), Some(pd)) = (PolyQ::depuis_sym(n_, &x), PolyQ::depuis_sym(d_, &x)) {
            if pd.est_zero() { return (n_.clone(), d_.clone()); }
            let g = PolyQ::pgcd(&pn, &pd);
            let (qn, _) = pn.divrem(&g);
            let (qd, _) = pd.divrem(&g);
            // Coefficients entiers, dénominateur de dominant positif.
            let (cn, en) = qn.primitive();
            let (cd, ed) = qd.primitive();
            let c = cn / cd;
            let num = produit(vec![nq(c), PolyQ::depuis_entiers(&en).vers_sym(&x)]);
            let den = PolyQ::depuis_entiers(&ed).vers_sym(&x);
            return (num, den);
        }
    }
    // Cas général : factoriser et retirer les facteurs communs.
    let fn_ = facteurs_de(&factoriser(n_));
    let fd = facteurs_de(&factoriser(d_));
    let mut num: Vec<(Sym, BigRational)> = fn_;
    let mut den: Vec<(Sym, BigRational)> = Vec::new();
    for (b, k) in fd {
        match num.iter_mut().find(|(x, _)| *x == b) {
            Some((_, kn)) => {
                let m = std::cmp::min(kn.clone(), k.clone());
                *kn -= &m;
                let reste = k - m;
                if !reste.is_zero() { den.push((b, reste)); }
            }
            None => den.push((b, k)),
        }
    }
    let construire = |v: Vec<(Sym, BigRational)>| produit(v.into_iter().filter(|(_, k)| !k.is_zero()).map(|(b, k)| puissance(b, nq(k))).collect());
    (developper(&construire(num)), developper(&construire(den)))
}

// ─── Factoriser ──────────────────────────────────────────────────────────

/// Produit non simplifié (garde la forme factorisée).
fn produit_factorise(coef: BigRational, mut facteurs: Vec<Sym>) -> Sym {
    facteurs.retain(|f| !f.est_un());
    if facteurs.is_empty() { return nq(coef); }
    // Un seul facteur, sans coefficient.
    if coef.is_one() && facteurs.len() == 1 { return facteurs.pop().unwrap_or_else(un); }
    facteurs.sort_by(ordre);
    if !coef.is_one() { facteurs.insert(0, nq(coef)); }
    Sym::Produit(facteurs)
}

/// Factorise : polynômes sur ℚ (une inconnue, ou homogènes en deux),
/// fractions (numérateur et dénominateur), mise en facteur commun sinon.
pub fn factoriser(e: &Sym) -> Sym {
    if let Sym::Egal(..) | Sym::Ineg(..) = e { return e.transformer(&mut |o| factoriser(o)); }
    let (n_, d_) = numer_denom(e);
    if !d_.est_un() {
        let (n2, d2) = annuler(&developper(&n_), &developper(&d_));
        let fnum = factoriser_entier(&n2);
        let fden = factoriser_entier(&d2);
        if fden.est_un() { return fnum; }
        return Sym::Produit(vec![fnum, Sym::Puiss(Box::new(fden), Box::new(n(-1)))]);
    }
    factoriser_entier(e)
}

/// Factorise une expression sans dénominateur.
fn factoriser_entier(e: &Sym) -> Sym {
    let vars = e.variables();
    let dev = developper(e);
    if vars.len() == 1 {
        let x = Sym::Var(vars[0].clone());
        if let Some(p) = PolyQ::depuis_sym(&dev, &x) {
            return depuis_facteurs(&p, &x);
        }
    }
    if vars.len() == 2 {
        if let Some(f) = factoriser_homogene(&dev, &Sym::Var(vars[0].clone()), &Sym::Var(vars[1].clone())) {
            return f;
        }
    }
    mettre_en_facteur(&dev).unwrap_or_else(|| e.clone())
}

fn depuis_facteurs(p: &PolyQ, x: &Sym) -> Sym {
    let (c, facteurs) = p.factoriser();
    if facteurs.is_empty() { return nq(c); }
    let fs: Vec<Sym> = facteurs.into_iter().map(|(f, m)| {
        let s = f.vers_sym(x);
        if m == 1 { s } else { Sym::Puiss(Box::new(s), Box::new(n(m as i64))) }
    }).collect();
    produit_factorise(c, fs)
}

/// Polynôme homogène en x, y : factoriser p(x, 1) puis rehomogénéiser.
fn factoriser_homogene(e: &Sym, x: &Sym, y: &Sym) -> Option<Sym> {
    let termes = match e { Sym::Somme(v) => v.clone(), autre => vec![autre.clone()] };
    // Degré total de chaque terme.
    let mut degre = None;
    for t in &termes {
        let dx = poly::degre(t, x)?;
        let dy = poly::degre(t, y)?;
        let d = dx + dy;
        if degre.is_some_and(|d0| d0 != d) { return None; }
        degre = Some(d);
    }
    let degre = degre?;
    if degre < 2 { return None; }
    let p = PolyQ::depuis_sym(&e.substituer(y, &un()), x)?;
    // Puissance de y en facteur si p a perdu des degrés.
    let manque = degre - p.degre();
    let (c, facteurs) = p.factoriser();
    if facteurs.is_empty() { return None; }
    let mut fs = Vec::new();
    if manque > 0 { fs.push(if manque == 1 { y.clone() } else { Sym::Puiss(Box::new(y.clone()), Box::new(n(manque as i64))) }); }
    for (f, m) in facteurs {
        // y^d · f(x/y)
        let d = f.degre();
        let s = somme(f.c.iter().enumerate().map(|(i, a)| produit(vec![
            nq(a.clone()), puissance(x.clone(), n(i as i64)), puissance(y.clone(), n((d - i) as i64)),
        ])).collect());
        fs.push(if m == 1 { s } else { Sym::Puiss(Box::new(s), Box::new(n(m as i64))) });
    }
    Some(produit_factorise(c, fs))
}

/// Facteur commun aux termes d'une somme : `x·eˣ + eˣ` → `eˣ(x + 1)`.
fn mettre_en_facteur(e: &Sym) -> Option<Sym> {
    let Sym::Somme(termes) = e else { return None };
    let decomp: Vec<(Nb, Vec<(Sym, Sym)>)> = termes.iter().map(|t| {
        let (c, reste) = t.coefficient();
        let fs = match &reste { Sym::Produit(v) => v.clone(), autre if autre.est_un() => vec![], autre => vec![autre.clone()] };
        (c, fs.into_iter().map(|f| f.base_exposant()).collect())
    }).collect();
    // Bases communes, avec le plus petit exposant numérique.
    let mut communs: Vec<(Sym, Sym)> = Vec::new();
    if let Some((_, premiers)) = decomp.first() {
        'base: for (b, e0) in premiers {
            let mut emin = e0.clone();
            for (_, fs) in &decomp[1..] {
                match fs.iter().find(|(b2, _)| b2 == b) {
                    Some((_, e2)) => {
                        match (emin.nb(), e2.nb()) {
                            (Some(a), Some(c)) => if c.cmp(a) == std::cmp::Ordering::Less { emin = e2.clone() },
                            _ => if *e2 != emin {
                                // Exposants symboliques : e^(x+1) et e^x → e^x en commun.
                                let diff = moins(e2.clone(), emin.clone());
                                if diff.est_nombre() {
                                    if diff.semble_negatif() { emin = e2.clone(); }
                                } else { continue 'base; }
                            },
                        }
                    }
                    None => continue 'base,
                }
            }
            communs.push((b.clone(), emin));
        }
    }
    // PGCD des coefficients rationnels.
    let coef_commun = decomp.iter().try_fold(None::<BigRational>, |acc, (c, _)| {
        let q = c.q()?.clone();
        Some(Some(match acc {
            None => q.abs(),
            Some(a) => BigRational::new(a.numer().gcd(q.numer()), a.denom().lcm(q.denom())),
        }))
    }).flatten().filter(|c| !c.is_one() && !c.is_zero());
    if communs.is_empty() && coef_commun.is_none() { return None; }
    let facteur = produit(communs.iter().map(|(b, e)| puissance(b.clone(), e.clone())).collect());
    let facteur = match &coef_commun { Some(c) => fois(nq(c.clone()), facteur), None => facteur };
    let reste = developper(&divise(e.clone(), facteur.clone()));
    let (c, f) = facteur.coefficient();
    let mut fs = match f { Sym::Produit(v) => v, x if x.est_un() => vec![], x => vec![x] };
    // Le reste peut lui-même se factoriser.
    let reste_f = if reste.variables().len() == 1 { factoriser_entier(&reste) } else { reste };
    match reste_f {
        Sym::Produit(v) if !matches!(v.first(), Some(Sym::Nb(_))) => fs.extend(v),
        r => fs.push(r),
    }
    Some(produit_factorise(c.q().cloned().unwrap_or_else(BigRational::one), fs))
}

// ─── Simplifier ──────────────────────────────────────────────────────────

/// La forme la plus courte parmi : telle quelle, développée, réduite au même
/// dénominateur, factorisée, et après sin² + cos² = 1.
pub fn simplifier(e: &Sym) -> Sym {
    if let Sym::Egal(..) | Sym::Ineg(..) = e { return e.transformer(&mut |o| simplifier(o)); }
    // Arguments des fonctions d'abord.
    let e = match e {
        Sym::Fn(f, a) => fonction(*f, simplifier(a)),
        Sym::Puiss(b, x) => puissance(simplifier(b), simplifier(x)),
        autre => autre.clone(),
    };
    let mut candidats = vec![e.clone()];
    let dev = developper(&e);
    candidats.push(dev.clone());
    candidats.push(reduire(&e));
    candidats.push(trigo(&dev));
    candidats.push(reduire(&trigo(&dev)));
    candidats.push(logarithmes(&dev));
    if e.variables().len() <= 2 {
        let f = factoriser(&e);
        candidats.push(f);
    }
    candidats.into_iter().min_by_key(|c| (c.taille(), c.contient_indef() as u8)).unwrap_or(e)
}

/// sin²u + cos²u = 1, cosh²u − sinh²u = 1 : remplace sin² par 1 − cos²
/// (et sinh² par cosh² − 1) puis garde la forme la plus courte.
fn trigo(e: &Sym) -> Sym {
    let remplacer = |e: &Sym, de: Fonc, vers: &dyn Fn(Sym) -> Sym| -> Sym {
        fn parcourir(e: &Sym, de: Fonc, vers: &dyn Fn(Sym) -> Sym) -> Sym {
            match e {
                Sym::Puiss(b, x) => {
                    if let (Sym::Fn(f, u), Some(k)) = (&**b, x.nb().and_then(Nb::entier_i64)) {
                        if *f == de && k >= 2 {
                            let reste = puissance((**b).clone(), n(k - 2));
                            return fois(vers((**u).clone()), reste);
                        }
                    }
                    e.transformer(&mut |o| parcourir(o, de, vers))
                }
                _ => e.transformer(&mut |o| parcourir(o, de, vers)),
            }
        }
        developper(&parcourir(e, de, vers))
    };
    let a = remplacer(e, Fonc::Sin, &|u| moins(un(), carre(fonction(Fonc::Cos, u))));
    let b = remplacer(e, Fonc::Cos, &|u| moins(un(), carre(fonction(Fonc::Sin, u))));
    let c = remplacer(e, Fonc::Sinh, &|u| moins(carre(fonction(Fonc::Cosh, u)), un()));
    [e.clone(), a, b, c].into_iter().min_by_key(Sym::taille).unwrap_or_else(|| e.clone())
}

/// ln(a) + ln(b) = ln(a·b), n·ln(a) = ln(aⁿ) quand c'est plus court.
fn logarithmes(e: &Sym) -> Sym {
    let Sym::Somme(v) = e else { return e.clone() };
    let mut args = Vec::new();
    let mut autres = Vec::new();
    for t in v {
        let (c, reste) = t.coefficient();
        match (&reste, c.q()) {
            (Sym::Fn(Fonc::Ln, a), Some(k)) if k.is_integer() => args.push(puissance((**a).clone(), nq(k.clone()))),
            _ => autres.push(t.clone()),
        }
    }
    if args.len() < 2 { return e.clone(); }
    autres.push(fonction(Fonc::Ln, produit(args)));
    somme(autres)
}

// ─── Limites ─────────────────────────────────────────────────────────────

/// Valeur étendue : finie, ±∞, ou pas de limite.
#[derive(Clone, Debug, PartialEq)]
pub enum Ext { Fini(Sym), PlusInf, MoinsInf, Aucune }

impl Ext {
    fn signe_inf(&self) -> Option<i8> {
        match self { Ext::PlusInf => Some(1), Ext::MoinsInf => Some(-1), _ => None }
    }
    fn est_zero(&self) -> bool { matches!(self, Ext::Fini(s) if s.est_zero()) }
    fn depuis_signe(s: f64) -> Ext { if s > 0.0 { Ext::PlusInf } else { Ext::MoinsInf } }
}

/// Point où l'on cherche la limite.
#[derive(Clone, Debug)]
pub enum Point { Fini(Sym), PlusInf, MoinsInf }

/// Limite de `e` quand `x` tend vers `a` ; `cote` : +1 à droite, -1 à gauche,
/// 0 des deux côtés.
pub fn limite(e: &Sym, x: &Sym, a: &Point, cote: i8) -> Ext {
    match limite_rec(e, x, a, cote, 0) {
        Some(r) => r,
        None => limite_numerique(e, x, a, cote),
    }
}

fn valeur_ext(s: Sym) -> Option<Ext> {
    if s.contient_indef() { return None; }
    if let Sym::Nb(Nb::F(f)) = &s {
        if f.is_infinite() { return Some(Ext::depuis_signe(*f)); }
        if f.is_nan() { return None; }
    }
    Some(Ext::Fini(s))
}

fn limite_rec(e: &Sym, x: &Sym, a: &Point, cote: i8, prof: u32) -> Option<Ext> {
    if prof > 12 { return None; }
    if e.libre_de(x) { return Some(Ext::Fini(e.clone())); }
    if e == x {
        return Some(match a { Point::Fini(v) => Ext::Fini(v.clone()), Point::PlusInf => Ext::PlusInf, Point::MoinsInf => Ext::MoinsInf });
    }
    // Point fini : substitution directe si elle a un sens.
    if let Point::Fini(v) = a {
        let s = e.substituer(x, v);
        if !s.contient_indef() {
            if let Some(c) = s.constante() {
                if c.re.is_finite() && c.im.is_finite() {
                    return Some(Ext::Fini(simplifier(&s)));
                }
            } else {
                return Some(Ext::Fini(s));
            }
        }
    }
    match e {
        Sym::Somme(v) => {
            let mut fini = Vec::new();
            let mut inf: Option<i8> = None;
            for t in v {
                match limite_rec(t, x, a, cote, prof + 1)? {
                    Ext::Fini(s) => fini.push(s),
                    Ext::Aucune => return Some(Ext::Aucune),
                    l => {
                        let s = l.signe_inf()?;
                        if inf.is_some_and(|i| i != s) {
                            // ∞ − ∞ : réduire au même dénominateur.
                            return limite_quotient(e, x, a, cote, prof);
                        }
                        inf = Some(s);
                    }
                }
            }
            Some(match inf { Some(s) => Ext::depuis_signe(s as f64), None => Ext::Fini(simplifier(&somme(fini))) })
        }
        Sym::Produit(_) => {
            let (num, den) = numer_denom(e);
            if !den.est_un() { return limite_quotient(e, x, a, cote, prof); }
            let fs = match e { Sym::Produit(v) => v.clone(), _ => unreachable!() };
            let mut fini = Vec::new();
            let mut signe_inf: Option<f64> = None;
            let mut zero = false;
            for f in &fs {
                match limite_rec(f, x, a, cote, prof + 1)? {
                    Ext::Fini(s) => { if s.est_zero() { zero = true; } fini.push(s); }
                    Ext::Aucune => return Some(Ext::Aucune),
                    l => signe_inf = Some(signe_inf.unwrap_or(1.0) * l.signe_inf()? as f64),
                }
            }
            let _ = num;
            match (signe_inf, zero) {
                (None, _) => Some(Ext::Fini(simplifier(&produit(fini)))),
                (Some(_), true) => limite_forme_0_inf(&fs, x, a, cote, prof),
                (Some(s), false) => {
                    let c = produit(fini).constante()?;
                    if c.im != 0.0 { return None; }
                    Some(Ext::depuis_signe(s * c.re))
                }
            }
        }
        Sym::Puiss(b, ex) => {
            if ex.semble_negatif() || !ex.libre_de(x) && !b.libre_de(x) {
                if ex.libre_de(x) { return limite_quotient(e, x, a, cote, prof); }
                // u^v = exp(v·ln u)
                let l = limite_rec(&fois((**ex).clone(), fonction(Fonc::Ln, (**b).clone())), x, a, cote, prof + 1)?;
                return Some(exp_ext(l));
            }
            let lb = limite_rec(b, x, a, cote, prof + 1)?;
            if ex.libre_de(x) {
                let k = ex.constante()?.re;
                return Some(match lb {
                    Ext::Fini(s) => valeur_ext(puissance(s, (**ex).clone()))?,
                    Ext::PlusInf => if k > 0.0 { Ext::PlusInf } else { Ext::Fini(zero()) },
                    Ext::MoinsInf => {
                        let ki = ex.nb().and_then(Nb::entier_i64)?;
                        if ki % 2 == 0 { Ext::PlusInf } else { Ext::MoinsInf }
                    }
                    Ext::Aucune => Ext::Aucune,
                });
            }
            // a^v : a constant.
            let base = b.constante()?.re;
            let lv = limite_rec(ex, x, a, cote, prof + 1)?;
            Some(match lv {
                Ext::Fini(s) => valeur_ext(puissance((**b).clone(), s))?,
                Ext::PlusInf => if base > 1.0 { Ext::PlusInf } else if base > 0.0 && base < 1.0 { Ext::Fini(zero()) } else { return None },
                Ext::MoinsInf => if base > 1.0 { Ext::Fini(zero()) } else if base > 0.0 && base < 1.0 { Ext::PlusInf } else { return None },
                Ext::Aucune => Ext::Aucune,
            })
        }
        Sym::Fn(f, u) => {
            let lu = limite_rec(u, x, a, cote, prof + 1)?;
            Some(limite_fonction(*f, lu, u, x, a, cote)?)
        }
        _ => None,
    }
}

fn exp_ext(l: Ext) -> Ext {
    match l {
        Ext::Fini(s) => Ext::Fini(fonction(Fonc::Exp, s)),
        Ext::PlusInf => Ext::PlusInf,
        Ext::MoinsInf => Ext::Fini(zero()),
        Ext::Aucune => Ext::Aucune,
    }
}

fn limite_fonction(f: Fonc, lu: Ext, u: &Sym, x: &Sym, a: &Point, cote: i8) -> Option<Ext> {
    use std::f64::consts::PI;
    Some(match lu {
        Ext::Fini(s) => {
            let v = fonction(f, s.clone());
            if !v.contient_indef() {
                if let Some(c) = v.constante() {
                    if c.re.is_finite() && c.im.abs() < 1e-300 { return Some(Ext::Fini(v)); }
                } else {
                    return Some(Ext::Fini(v));
                }
            }
            // ln(0⁺) = −∞, tan(π/2⁻) = +∞…
            match f {
                Fonc::Ln if s.est_zero() => Ext::MoinsInf,
                Fonc::Tan | Fonc::Atanh => {
                    let sgn = signe_pres(&fonction(f, u.clone()), x, a, cote)?;
                    if sgn.1 { Ext::depuis_signe(sgn.0) } else { Ext::Aucune }
                }
                _ => return None,
            }
        }
        Ext::PlusInf => match f {
            Fonc::Exp | Fonc::Ln | Fonc::Sinh | Fonc::Cosh | Fonc::Asinh | Fonc::Acosh | Fonc::Abs | Fonc::Plancher | Fonc::Plafond => Ext::PlusInf,
            Fonc::Atan => Ext::Fini(divise(pi(), n(2))),
            Fonc::Tanh | Fonc::Signe => Ext::Fini(un()),
            Fonc::Sin | Fonc::Cos | Fonc::Tan => Ext::Aucune,
            _ => return None,
        },
        Ext::MoinsInf => match f {
            Fonc::Exp => Ext::Fini(zero()),
            Fonc::Sinh | Fonc::Asinh | Fonc::Plancher | Fonc::Plafond => Ext::MoinsInf,
            Fonc::Cosh | Fonc::Abs => Ext::PlusInf,
            Fonc::Atan => Ext::Fini(oppose(divise(pi(), n(2)))),
            Fonc::Tanh | Fonc::Signe => Ext::Fini(n(-1)),
            Fonc::Sin | Fonc::Cos | Fonc::Tan => Ext::Aucune,
            _ => return None,
        },
        Ext::Aucune => { let _ = PI; Ext::Aucune }
    })
}

/// Forme 0·∞ : f·g = f / (1/g) puis quotient.
fn limite_forme_0_inf(fs: &[Sym], x: &Sym, a: &Point, cote: i8, prof: u32) -> Option<Ext> {
    // Séparer le facteur qui tend vers 0 et le reste.
    for i in 0..fs.len() {
        if limite_rec(&fs[i], x, a, cote, prof + 1)?.est_zero() {
            let mut autres = fs.to_vec();
            let z = autres.remove(i);
            let inf = produit(autres);
            // z / (1/inf) ou inf / (1/z) : essayer les deux.
            for (num, den) in [(z.clone(), puissance(inf.clone(), n(-1))), (inf.clone(), puissance(z.clone(), n(-1)))] {
                if let Some(r) = hopital(&num, &den, x, a, cote, prof + 1) { return Some(r); }
            }
            return None;
        }
    }
    None
}

fn limite_quotient(e: &Sym, x: &Sym, a: &Point, cote: i8, prof: u32) -> Option<Ext> {
    let (n0, d0) = numer_denom(e);
    let (num, den) = annuler(&developper(&n0), &developper(&d0));
    if den.est_un() {
        if num == *e { return None; }
        return limite_rec(&num, x, a, cote, prof + 1);
    }
    // Fractions rationnelles à l'infini : termes dominants.
    if matches!(a, Point::PlusInf | Point::MoinsInf) {
        if let (Some(cn), Some(cd)) = (poly::coefficients(&num, x), poly::coefficients(&den, x)) {
            let (dn, dd) = (cn.len().saturating_sub(1), cd.len().saturating_sub(1));
            let (an, ad) = (cn.last()?.clone(), cd.last()?.clone());
            if dn < dd { return Some(Ext::Fini(zero())); }
            let ratio = divise(an, ad);
            if dn == dd { return Some(Ext::Fini(ratio)); }
            let s = ratio.constante()?.re;
            let signe_x = if matches!(a, Point::MoinsInf) && (dn - dd) % 2 == 1 { -1.0 } else { 1.0 };
            return Some(Ext::depuis_signe(s * signe_x));
        }
    }
    hopital(&num, &den, x, a, cote, prof)
}

/// Règle de L'Hôpital pour num/den.
fn hopital(num: &Sym, den: &Sym, x: &Sym, a: &Point, cote: i8, prof: u32) -> Option<Ext> {
    if prof > 10 { return None; }
    let ln = limite_rec(num, x, a, cote, prof + 1)?;
    let ld = limite_rec(den, x, a, cote, prof + 1)?;
    match (&ln, &ld) {
        (Ext::Aucune, _) | (_, Ext::Aucune) => None,
        (Ext::Fini(p), Ext::Fini(q)) if !q.est_zero() => valeur_ext(simplifier(&divise(p.clone(), q.clone()))),
        (Ext::Fini(p), Ext::Fini(_)) if !p.est_zero() => {
            // c/0 : ±∞ selon le signe près du point.
            let (s, constant) = signe_pres(&divise(num.clone(), den.clone()), x, a, cote)?;
            Some(if constant { Ext::depuis_signe(s) } else { Ext::Aucune })
        }
        (Ext::Fini(_), l) if l.signe_inf().is_some() => Some(Ext::Fini(zero())),
        (l, Ext::Fini(q)) if l.signe_inf().is_some() => {
            let c = q.constante()?.re;
            if c == 0.0 {
                let (s, constant) = signe_pres(&divise(num.clone(), den.clone()), x, a, cote)?;
                return Some(if constant { Ext::depuis_signe(s) } else { Ext::Aucune });
            }
            Some(Ext::depuis_signe(l.signe_inf()? as f64 * c))
        }
        // 0/0 ou ∞/∞
        _ => {
            let dn = deriver(num, x);
            let dd = deriver(den, x);
            let q2 = reduire(&divise(dn, dd));
            let (n2, d2) = numer_denom(&q2);
            hopital(&n2, &d2, x, a, cote, prof + 1)
        }
    }
}

/// Signe de l'expression près du point (du côté demandé) ; le booléen dit si
/// le signe est le même des deux côtés.
fn signe_pres(e: &Sym, x: &Sym, a: &Point, cote: i8) -> Option<(f64, bool)> {
    let Sym::Var(nom) = x else { return None };
    let valeur = |t: f64| e.evaluer(&|v| (v == &**nom).then_some(t));
    match a {
        Point::Fini(v) => {
            let a0 = v.constante()?.re;
            let h = 1e-7 * a0.abs().max(1.0);
            let d = valeur(a0 + h);
            let g = valeur(a0 - h);
            match cote {
                1 => Some((d?.signum(), true)),
                -1 => Some((g?.signe_ou(), true)),
                _ => {
                    let (d, g) = (d?, g?);
                    Some((d.signum(), d.signum() == g.signum()))
                }
            }
        }
        Point::PlusInf => Some((valeur(1e8)?.signum(), true)),
        Point::MoinsInf => Some((valeur(-1e8)?.signum(), true)),
    }
}

trait SigneOu { fn signe_ou(self) -> f64; }
impl SigneOu for f64 { fn signe_ou(self) -> f64 { self.signum() } }

/// Limite estimée numériquement, reconnue si elle est rationnelle simple.
fn limite_numerique(e: &Sym, x: &Sym, a: &Point, cote: i8) -> Ext {
    let Sym::Var(nom) = x else { return Ext::Aucune };
    let valeur = |t: f64| e.evaluer(&|v| (v == &**nom).then_some(t));
    let suite = |signe: f64| -> Vec<f64> {
        (3..=9).filter_map(|k| {
            let h = 10f64.powi(-k);
            let t = match a {
                Point::Fini(v) => v.constante()?.re + signe * h,
                Point::PlusInf => 1.0 / h,
                Point::MoinsInf => -1.0 / h,
            };
            valeur(t)
        }).collect()
    };
    let conclure = |vals: &[f64]| -> Ext {
        if vals.len() < 4 { return Ext::Aucune; }
        let dernier = vals[vals.len() - 1];
        let avant = vals[vals.len() - 2];
        if dernier.abs() > 1e8 && dernier.abs() > avant.abs() && dernier.signum() == avant.signum() {
            return Ext::depuis_signe(dernier);
        }
        if (dernier - avant).abs() <= 1e-5 * dernier.abs().max(1.0) {
            if let Some(r) = crate::maths::nombre::f64_vers_fraction_simple(dernier, 1e-9) {
                if r.denom() <= &BigInt::from(1000) { return Ext::Fini(nq(r)); }
            }
            return Ext::Fini(nf(dernier));
        }
        Ext::Aucune
    };
    match (a, cote) {
        (Point::Fini(_), 0) => {
            let (d, g) = (conclure(&suite(1.0)), conclure(&suite(-1.0)));
            if d == g { d } else { Ext::Aucune }
        }
        (Point::Fini(_), c) => conclure(&suite(c as f64)),
        _ => conclure(&suite(1.0)),
    }
}

// ─── Développements limités ──────────────────────────────────────────────

/// Développement de Taylor de `e` en `a` à l'ordre `ordre`.
pub fn taylor(e: &Sym, x: &Sym, a: &Sym, ordre: usize) -> Option<Sym> {
    let mut termes = Vec::with_capacity(ordre + 1);
    let mut d = e.clone();
    let mut fact = BigInt::one();
    let h = if a.est_zero() { x.clone() } else { moins(x.clone(), a.clone()) };
    for k in 0..=ordre {
        if k > 0 { fact *= k; }
        let v = match limite(&d, x, &Point::Fini(a.clone()), 0) {
            Ext::Fini(v) => simplifier(&v),
            _ => return None,
        };
        if !v.est_zero() {
            let hk = if k == 0 { un() } else if k == 1 { h.clone() } else { Sym::Puiss(Box::new(h.clone()), Box::new(n(k as i64))) };
            termes.push(produit(vec![divise(v, nq(BigRational::from_integer(fact.clone()))), hk]));
        }
        d = deriver(&d, x);
    }
    Some(somme(termes))
}

// ─── Sommes ──────────────────────────────────────────────────────────────

/// Σ_{k=d}^{n} e sous forme close : polynômes en k (Faulhaber) et suites
/// géométriques c·rᵏ ; `d` entier, `n` quelconque.
pub fn somme_close(e: &Sym, k: &Sym, d: &Sym, n_: &Sym) -> Option<Sym> {
    let d0 = d.nb().and_then(Nb::entier_i64)?;
    if let Sym::Somme(v) = e {
        let mut res = Vec::new();
        for t in v { res.push(somme_close(t, k, d, n_)?); }
        return Some(simplifier(&somme(res)));
    }
    if e.libre_de(k) {
        return Some(fois(e.clone(), plus(moins(n_.clone(), d.clone()), un())));
    }
    // Polynôme en k : Σ cⱼ kʲ, chaque Σ kʲ par interpolation exacte.
    if let Some(c) = poly::coefficients(&developper(e), k) {
        if c.iter().all(|cj| cj.libre_de(k)) && c.len() <= 40 {
            let mut res = Vec::new();
            for (j, cj) in c.iter().enumerate() {
                if cj.est_zero() { continue; }
                // F(n) = Σ_{k=d}^{n} kʲ, polynôme de degré j + 1 en n.
                let mut xs = Vec::new();
                let mut ys = Vec::new();
                let mut acc = BigRational::zero();
                for i in 0..(j + 2) as i64 {
                    let kk = BigRational::from_integer(BigInt::from(d0 + i));
                    acc += num_traits::pow::Pow::pow(&kk, j as u64);
                    xs.push(kk);
                    ys.push(acc.clone());
                }
                let p = poly::interpoler(&xs, &ys);
                res.push(fois(cj.clone(), p.vers_sym(n_)));
            }
            return Some(simplifier(&developper(&somme(res))));
        }
    }
    // Géométrique : c·r^(αk + β).
    let (c, r) = geometrique(e, k)?;
    if r.est_un() { return Some(fois(c, plus(moins(n_.clone(), d.clone()), un()))); }
    let num = moins(puissance(r.clone(), plus(n_.clone(), un())), puissance(r.clone(), d.clone()));
    Some(simplifier(&fois(c, divise(num, moins(r, un())))))
}

/// e = c·rᵏ avec c, r libres de k.
fn geometrique(e: &Sym, k: &Sym) -> Option<(Sym, Sym)> {
    let facteurs = match e { Sym::Produit(v) => v.clone(), autre => vec![autre.clone()] };
    let mut c = Vec::new();
    let mut r = Vec::new();
    for f in facteurs {
        if f.libre_de(k) { c.push(f); continue; }
        let (b, ex) = f.base_exposant();
        if !b.libre_de(k) { return None; }
        let co = poly::coefficients(&developper(&ex), k)?;
        if co.len() != 2 || !co[1].libre_de(k) { return None; }
        c.push(puissance(b.clone(), co[0].clone()));
        r.push(puissance(b, co[1].clone()));
    }
    if r.is_empty() { return None; }
    Some((produit(c), produit(r)))
}

/// Σ_{k=d}^{∞} e quand une forme close est connue : séries géométriques
/// (|r| < 1) et séries de Riemann 1/k^(2m).
pub fn somme_infinie(e: &Sym, k: &Sym, d: &Sym) -> Option<Sym> {
    if let Some((c, r)) = geometrique(e, k) {
        let rv = r.constante()?;
        if rv.norm() >= 1.0 { return None; }
        return Some(simplifier(&divise(fois(c, puissance(r.clone(), d.clone())), moins(un(), r))));
    }
    // c / k^(2m)
    let (coef, reste) = e.coefficient();
    if let Sym::Puiss(b, ex) = &reste {
        if **b == *k {
            let m = ex.nb().and_then(Nb::entier_i64)?;
            if m < 0 && m % 2 == 0 && m >= -200 {
                let d0 = d.nb().and_then(Nb::entier_i64)?;
                if !(1..=10_000).contains(&d0) { return None; }
                let mut s = crate::maths::fonctions::zeta_pair((-m / 2) as u32);
                for i in 1..d0 {
                    s = moins(s, puissance(n(i), n(m)));
                }
                return Some(simplifier(&fois(Sym::Nb(coef), s)));
            }
        }
    }
    None
}

/// Entier positif d'une expression nombre (pour les exposants, ordres…).
pub fn entier_naturel(s: &Sym) -> Option<u64> {
    match s.nb()? { Nb::Q(q) if q.is_integer() && !q.is_negative() => q.to_integer().to_u64(), _ => None }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::maths::sym::affichage::afficher;

    fn x() -> Sym { var("x") }

    #[test]
    fn developpement() {
        let e = carre(plus(x(), un()));
        assert_eq!(afficher(&developper(&e)), "x² + 2x + 1");
        let e = fois(moins(x(), un()), plus(x(), un()));
        assert_eq!(afficher(&developper(&e)), "x² - 1");
    }

    #[test]
    fn derivees() {
        let e = puissance(x(), n(3));
        assert_eq!(afficher(&deriver(&e, &x())), "3x²");
        let e = fois(x(), fonction(Fonc::Sin, x()));
        assert_eq!(afficher(&deriver(&e, &x())), "x·cos(x) + sin(x)");
        let e = fonction(Fonc::Ln, plus(carre(x()), un()));
        assert_eq!(afficher(&reduire(&deriver(&e, &x()))), "2x/(x² + 1)");
    }

    #[test]
    fn factorisation() {
        let e = moins(carre(x()), un());
        assert_eq!(afficher(&factoriser(&e)), "(x - 1)(x + 1)");
        let e = plus(plus(carre(x()), fois(n(2), x())), un());
        assert_eq!(afficher(&factoriser(&e)), "(x + 1)²");
        let y = var("y");
        let e = moins(carre(x()), carre(y.clone()));
        assert_eq!(afficher(&factoriser(&e)), "(x - y)(x + y)");
        let e = plus(fois(x(), fonction(Fonc::Exp, x())), fonction(Fonc::Exp, x()));
        assert_eq!(afficher(&factoriser(&e)), "(x + 1)·e^x");
    }

    #[test]
    fn reduction() {
        let e = divise(moins(carre(x()), un()), moins(x(), un()));
        assert_eq!(afficher(&reduire(&e)), "x + 1");
        let e = plus(divise(un(), x()), divise(un(), plus(x(), un())));
        assert_eq!(afficher(&reduire(&e)), "(2x + 1)/(x² + x)");
    }

    #[test]
    fn simplification_trigo() {
        let e = plus(carre(fonction(Fonc::Sin, x())), carre(fonction(Fonc::Cos, x())));
        assert_eq!(simplifier(&e), un());
    }

    #[test]
    fn limites() {
        let pt0 = Point::Fini(zero());
        assert_eq!(limite(&divise(fonction(Fonc::Sin, x()), x()), &x(), &pt0, 0), Ext::Fini(un()));
        assert_eq!(limite(&divise(un(), x()), &x(), &pt0, 1), Ext::PlusInf);
        assert_eq!(limite(&divise(un(), x()), &x(), &pt0, 0), Ext::Aucune);
        let e = divise(plus(carre(x()), un()), plus(fois(n(2), carre(x())), x()));
        assert_eq!(limite(&e, &x(), &Point::PlusInf, 0), Ext::Fini(q(1, 2)));
        assert_eq!(limite(&divise(fonction(Fonc::Exp, x()), carre(x())), &x(), &Point::PlusInf, 0), Ext::PlusInf);
        assert_eq!(limite(&fois(x(), fonction(Fonc::Ln, x())), &x(), &pt0, 1), Ext::Fini(zero()));
        // (1 + 1/x)^x → e
        let e = puissance(plus(un(), divise(un(), x())), x());
        assert_eq!(limite(&e, &x(), &Point::PlusInf, 0), Ext::Fini(Sym::Cst(Cst::E)));
    }

    #[test]
    fn taylor_exp() {
        let t = taylor(&fonction(Fonc::Exp, x()), &x(), &zero(), 3).unwrap();
        assert_eq!(afficher(&t), "x³/6 + x²/2 + x + 1");
    }
}
