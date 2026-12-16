//! Résolution d'équations : polynômes (exacte jusqu'au degré 2 et pour les
//! racines rationnelles, approchée au-delà), équations rationnelles,
//! changement d'inconnue (`e^(2x) - 3e^x + 2 = 0`), inversion des fonctions
//! usuelles, recherche numérique en dernier recours ; systèmes linéaires
//! exacts et systèmes non linéaires par élimination ou méthode de Newton.

use num_complex::Complex64;
use num_rational::BigRational;
use num_traits::Signed;

use super::calcul::{developper, numer_denom, reduire, simplifier};
use super::poly::{self, PolyQ};
use super::*;

/// Une solution est-elle réelle ?
pub fn est_reelle(s: &Sym) -> bool {
    match s.constante() {
        Some(c) => c.im.abs() <= 1e-12 * c.re.abs().max(1.0),
        None => !contient_i(s),
    }
}

fn contient_i(s: &Sym) -> bool {
    match s {
        Sym::Cst(Cst::I) => true,
        _ => s.operandes().iter().any(contient_i),
    }
}

/// Membre `gauche - droite` d'une équation (ou l'expression elle-même : = 0).
pub fn membre(eq: &Sym) -> Sym {
    match eq {
        Sym::Egal(a, b) => moins((**a).clone(), (**b).clone()),
        autre => autre.clone(),
    }
}

/// Solutions de `eq` en `x`. `complexes` : garder aussi les solutions non
/// réelles. Erreur si l'équation est vraie pour tout x ou sans méthode.
pub fn resoudre(eq: &Sym, x: &Sym, complexes: bool) -> Result<Vec<Sym>, String> {
    let f = membre(eq);
    if f.libre_de(x) {
        let z = simplifier(&f);
        return if z.est_zero() { Err("l'égalité est vraie pour tout x".into()) } else { Ok(vec![]) };
    }
    let (num, den) = numer_denom(&reduire(&f));
    let num = developper(&num);
    if num.est_zero() { return Err("l'égalité est vraie pour tout x (là où elle est définie)".into()); }
    let mut candidats = resoudre_zero(&num, x, complexes, 0)?;
    // Écarter les valeurs interdites et les solutions parasites.
    candidats.retain(|s| {
        let d = den.substituer(x, s);
        if d.contient_indef() || simplifier(&d).est_zero() { return false; }
        verifier(&f, x, s)
    });
    if !complexes { candidats.retain(est_reelle); }
    Ok(trier_unique(candidats))
}

/// La solution annule-t-elle (numériquement) l'expression ?
fn verifier(f: &Sym, x: &Sym, s: &Sym) -> bool {
    let v = f.substituer(x, s);
    if v.contient_indef() { return false; }
    match v.constante() {
        Some(c) => c.norm() <= 1e-6 * (1.0 + echelle(f, x, s)),
        None => true, // paramètres symboliques : on ne peut pas vérifier
    }
}

/// Ordre de grandeur des termes (tolérance relative de la vérification).
fn echelle(f: &Sym, x: &Sym, s: &Sym) -> f64 {
    match f {
        Sym::Somme(v) => v.iter().filter_map(|t| t.substituer(x, s).constante()).map(|c| c.norm()).fold(0.0, f64::max),
        _ => 0.0,
    }
}

fn trier_unique(mut v: Vec<Sym>) -> Vec<Sym> {
    let cle = |s: &Sym| s.constante().map(|c| (c.re, c.im)).unwrap_or((f64::INFINITY, 0.0));
    v.sort_by(|a, b| {
        let (ra, ia) = cle(a);
        let (rb, ib) = cle(b);
        ra.partial_cmp(&rb).unwrap_or(std::cmp::Ordering::Equal).then(ia.partial_cmp(&ib).unwrap_or(std::cmp::Ordering::Equal))
    });
    let mut res: Vec<Sym> = Vec::new();
    for s in v {
        let doublon = res.iter().any(|r| *r == s || match (r.constante(), s.constante()) {
            (Some(a), Some(b)) => (a - b).norm() <= 1e-9 * a.norm().max(1.0),
            _ => false,
        });
        if !doublon { res.push(s); }
    }
    res
}

/// Zéros de `e` (développée, sans dénominateur).
fn resoudre_zero(e: &Sym, x: &Sym, complexes: bool, prof: u32) -> Result<Vec<Sym>, String> {
    if prof > 6 { return Err("équation trop imbriquée".into()); }
    // Produit nul : chaque facteur.
    let fact = calcul::factoriser(e);
    if let Sym::Produit(fs) = &fact {
        if fs.iter().filter(|f| !f.libre_de(x)).count() > 1 {
            let mut res = Vec::new();
            for f in fs.iter().filter(|f| !f.libre_de(x)) {
                let base = match f { Sym::Puiss(b, k) if k.nb().is_some_and(|k| !k.est_negatif()) => (**b).clone(), autre => autre.clone() };
                res.extend(resoudre_zero(&developper(&base), x, complexes, prof + 1)?);
            }
            return Ok(res);
        }
    }
    if let Some(c) = poly::coefficients(e, x) {
        return resoudre_polynome(&c, x, complexes);
    }
    if let Some(r) = changement_inconnue(e, x, complexes, prof)? { return Ok(r); }
    if let Some(r) = isoler(e, x, complexes, prof)? { return Ok(r); }
    racines_numeriques(e, x)
}

/// Polynôme de coefficients `c` (c[k] devant xᵏ).
fn resoudre_polynome(c: &[Sym], x: &Sym, complexes: bool) -> Result<Vec<Sym>, String> {
    let d = c.len().saturating_sub(1);
    if d == 0 { return Ok(vec![]); }
    // Coefficients rationnels : factorisation exacte.
    if c.iter().all(|k| matches!(k, Sym::Nb(Nb::Q(_)))) {
        let p = PolyQ::new(c.iter().map(|k| k.nb().and_then(|n| n.q().cloned()).unwrap_or_default()).collect());
        let (_, facteurs) = p.factoriser();
        let mut res = Vec::new();
        for (f, _) in facteurs {
            let cs: Vec<Sym> = f.c.iter().map(|a| nq(a.clone())).collect();
            match f.degre() {
                1 | 2 => res.extend(formule(&cs)),
                d if cs[1..d].iter().all(Sym::est_zero) => res.extend(binome(&cs[d], &cs[0], d, complexes)),
                _ => {
                    res.extend(f.racines_approchees().into_iter().map(complexe_sym));
                }
            }
        }
        let _ = (x, complexes);
        return Ok(res);
    }
    // Coefficients approchés : racines numériques.
    if c.iter().all(|k| k.est_nombre()) && d > 2 {
        let lead = c[d].nb().map(Nb::f64).unwrap_or(1.0);
        let coef: Vec<Complex64> = c.iter().map(|k| Complex64::new(k.nb().map(Nb::f64).unwrap_or(0.0) / lead, 0.0)).collect();
        return Ok(poly::racines_aberth(&coef).into_iter().map(complexe_sym).collect());
    }
    if d <= 2 { return Ok(formule(c)); }
    Err(format!("pas de formule générale pour un polynôme de degré {} à coefficients littéraux", d))
}

/// Racines exactes de a·xⁿ + b : xⁿ = c avec c = -b/a, soit
/// |c|^(1/n)·e^(i(2k + [c < 0])π/n) ; les réelles seules sans `complexes`.
fn binome(a: &Sym, b: &Sym, n: usize, complexes: bool) -> Vec<Sym> {
    let c = simplifier(&oppose(divise(b.clone(), a.clone())));
    let negatif = c.nb().is_some_and(Nb::est_negatif);
    let module = puissance(if negatif { oppose(c) } else { c }, q(1, n as i64));
    let decalage = i64::from(negatif);
    (0..n as i64).filter_map(|k| {
        let angle = 2 * k + decalage; // en multiples de π/n
        let reel = angle % (n as i64) == 0;
        if !complexes && !reel { return None; }
        let theta = fois(q(angle, n as i64), pi());
        let rotation = plus(fonction(Fonc::Cos, theta.clone()), fois(Sym::Cst(Cst::I), fonction(Fonc::Sin, theta)));
        Some(simplifier(&developper(&fois(module.clone(), rotation))))
    }).collect()
}

/// Racines d'un polynôme de degré 1 ou 2 (formule).
fn formule(c: &[Sym]) -> Vec<Sym> {
    match c.len() {
        2 => vec![simplifier(&oppose(divise(c[0].clone(), c[1].clone())))],
        3 => {
            let (a, b, cc) = (c[2].clone(), c[1].clone(), c[0].clone());
            let delta = simplifier(&moins(carre(b.clone()), produit(vec![n(4), a.clone(), cc])));
            let deux_a = fois(n(2), a);
            if delta.est_zero() { return vec![simplifier(&divise(oppose(b), deux_a))]; }
            // ±|u| = ±u : les deux signes sont pris, la valeur absolue est inutile.
            let r = match racine(delta) {
                Sym::Fn(Fonc::Abs, u) => *u,
                Sym::Produit(v) => produit(v.into_iter().map(|f| match f { Sym::Fn(Fonc::Abs, u) => *u, autre => autre }).collect()),
                autre => autre,
            };
            vec![
                simplifier(&divise(moins(oppose(b.clone()), r.clone()), deux_a.clone())),
                simplifier(&divise(plus(oppose(b), r), deux_a)),
            ]
        }
        _ => vec![],
    }
}

/// Nombre complexe approché → expression (réel si la partie imaginaire est nulle).
pub fn complexe_sym(z: Complex64) -> Sym {
    let arrondi = |v: f64| if (v - v.round()).abs() < 1e-12 * v.abs().max(1.0) { v.round() } else { v };
    let (re, im) = (arrondi(z.re), arrondi(z.im));
    let nombre = |v: f64| if v.fract() == 0.0 && v.abs() < 1e15 { n(v as i64) } else { nf(v) };
    if im == 0.0 { nombre(re) } else { plus(nombre(re), fois(nombre(im), Sym::Cst(Cst::I))) }
}

/// Noyaux non polynomiaux contenant x : `e^(2x)` est ramené à `(e^x)²`.
fn noyaux(e: &Sym, x: &Sym, acc: &mut Vec<Sym>) {
    if e.libre_de(x) || e == x { return; }
    match e {
        Sym::Fn(Fonc::Exp, a) => {
            let (c, reste) = a.coefficient();
            let base = if c.est_entier() && !c.est_negatif() || c.est_entier() { fonction(Fonc::Exp, reste) } else { e.clone() };
            if !acc.contains(&base) { acc.push(base); }
        }
        Sym::Fn(..) => if !acc.contains(e) { acc.push(e.clone()) },
        Sym::Puiss(b, k) => {
            if k.nb().is_some_and(Nb::est_entier) { noyaux(b, x, acc) }
            else if k.libre_de(x) {
                // x^(1/2), x^(3/2) → noyau x^(1/q)
                if let Some(Nb::Q(r)) = k.nb() {
                    let base = puissance((**b).clone(), nq(BigRational::new(1.into(), r.denom().clone())));
                    if !acc.contains(&base) { acc.push(base); }
                } else if !acc.contains(e) { acc.push(e.clone()) }
            } else if !acc.contains(e) { acc.push(e.clone()) }
        }
        _ => e.operandes().iter().for_each(|o| noyaux(o, x, acc)),
    }
}

/// Réécrit `e^(k·u)` en `(e^u)^k` et `b^(p/q)` en `(b^(1/q))^p`.
fn reecrire_noyau(e: &Sym, k: &Sym, t: &Sym) -> Sym {
    if e == k { return t.clone(); }
    match (e, k) {
        (Sym::Fn(Fonc::Exp, a), Sym::Fn(Fonc::Exp, ka)) => {
            let ratio = simplifier(&divise((**a).clone(), (**ka).clone()));
            if let Some(Nb::Q(r)) = ratio.nb() {
                if r.is_integer() { return puissance(t.clone(), ratio.clone()); }
            }
            e.clone()
        }
        (Sym::Puiss(b, p), Sym::Puiss(kb, kp)) if b == kb => {
            let ratio = simplifier(&divise((**p).clone(), (**kp).clone()));
            if ratio.nb().is_some_and(Nb::est_entier) { return puissance(t.clone(), ratio); }
            e.clone()
        }
        _ => e.transformer(&mut |o| reecrire_noyau(o, k, t)),
    }
}

/// Un seul noyau K : résoudre en t = K, puis K = t₀.
fn changement_inconnue(e: &Sym, x: &Sym, complexes: bool, prof: u32) -> Result<Option<Vec<Sym>>, String> {
    let mut ks = Vec::new();
    noyaux(e, x, &mut ks);
    if ks.len() != 1 { return Ok(None); }
    let k = ks.pop().ok_or("noyau")?;
    let t = var("τ");
    let et = developper(&reecrire_noyau(e, &k, &t));
    if !et.libre_de(x) || et.libre_de(&t) { return Ok(None); }
    if poly::coefficients(&et, &t).is_none() { return Ok(None); }
    let valeurs = resoudre_zero(&et, &t, complexes, prof + 1)?;
    let mut res = Vec::new();
    for v in valeurs {
        if !complexes && !est_reelle(&v) { continue; }
        res.extend(resoudre_egal(&k, &v, x, complexes, prof + 1)?);
    }
    Ok(Some(res))
}

/// Solutions de `u = v` (v sans x) en inversant la fonction de tête de u.
fn resoudre_egal(u: &Sym, v: &Sym, x: &Sym, complexes: bool, prof: u32) -> Result<Vec<Sym>, String> {
    if u == x { return Ok(vec![simplifier(v)]); }
    let vr = v.constante().map(|c| c.re);
    let reel = |s: Sym| s;
    let interieur: Vec<(Sym, Sym)> = match u {
        Sym::Fn(f, a) => {
            let a = (**a).clone();
            let vals: Vec<Sym> = match f {
                Fonc::Exp => {
                    if vr.is_some_and(|r| r <= 0.0) && !complexes { vec![] } else { vec![fonction(Fonc::Ln, v.clone())] }
                }
                Fonc::Ln => vec![fonction(Fonc::Exp, v.clone())],
                Fonc::Sin => {
                    if vr.is_some_and(|r| r.abs() > 1.0) { vec![] } else {
                        let s = fonction(Fonc::Asin, v.clone());
                        vec![s.clone(), moins(pi(), s)]
                    }
                }
                Fonc::Cos => {
                    if vr.is_some_and(|r| r.abs() > 1.0) { vec![] } else {
                        let s = fonction(Fonc::Acos, v.clone());
                        vec![oppose(s.clone()), s]
                    }
                }
                Fonc::Tan => vec![fonction(Fonc::Atan, v.clone())],
                Fonc::Asin => vec![fonction(Fonc::Sin, v.clone())],
                Fonc::Acos => vec![fonction(Fonc::Cos, v.clone())],
                Fonc::Atan => vec![fonction(Fonc::Tan, v.clone())],
                Fonc::Sinh => vec![fonction(Fonc::Asinh, v.clone())],
                Fonc::Cosh => {
                    if vr.is_some_and(|r| r < 1.0) { vec![] } else {
                        let s = fonction(Fonc::Acosh, v.clone());
                        vec![oppose(s.clone()), s]
                    }
                }
                Fonc::Tanh => vec![fonction(Fonc::Atanh, v.clone())],
                Fonc::Abs => {
                    if vr.is_some_and(|r| r < 0.0) { vec![] } else { vec![oppose(v.clone()), v.clone()] }
                }
                _ => return racines_numeriques(&moins(u.clone(), v.clone()), x),
            };
            vals.into_iter().map(|w| (a.clone(), reel(w))).collect()
        }
        Sym::Puiss(b, k) if k.libre_de(x) => {
            // b^k = v → b = v^(1/k) (et −v^(1/k) pour k pair).
            let inv = puissance(v.clone(), puissance((**k).clone(), n(-1)));
            let mut vals = vec![inv.clone()];
            if let Some(Nb::Q(r)) = k.nb() {
                if r.is_integer() && r.to_integer() % 2 == 0.into() { vals.insert(0, oppose(inv)); }
                if !r.is_integer() && r.denom() % 2 == 0.into() && vr.is_some_and(|r| r < 0.0) { vals.clear(); }
            }
            vals.into_iter().map(|w| ((**b).clone(), w)).collect()
        }
        Sym::Puiss(b, k) if b.libre_de(x) => {
            // b^k = v → k = ln v / ln b
            if vr.is_some_and(|r| r <= 0.0) && !complexes { return Ok(vec![]); }
            vec![((**k).clone(), divise(fonction(Fonc::Ln, v.clone()), fonction(Fonc::Ln, (**b).clone())))]
        }
        _ => {
            let eq = developper(&moins(u.clone(), v.clone()));
            return resoudre_zero(&eq, x, complexes, prof + 1);
        }
    };
    let mut res = Vec::new();
    for (a, w) in interieur {
        let w = simplifier(&w);
        if a == *x { res.push(w); continue; }
        let eq = developper(&moins(a, w));
        res.extend(resoudre_zero(&eq, x, complexes, prof + 1)?);
    }
    Ok(res)
}

/// `f(x) + c = 0` avec x dans un seul terme : isoler ce terme.
fn isoler(e: &Sym, x: &Sym, complexes: bool, prof: u32) -> Result<Option<Vec<Sym>>, String> {
    match e {
        Sym::Somme(v) => {
            let avec: Vec<&Sym> = v.iter().filter(|t| !t.libre_de(x)).collect();
            if avec.len() != 1 { return Ok(None); }
            let terme = avec[0].clone();
            let reste = somme(v.iter().filter(|t| t.libre_de(x)).cloned().collect());
            // c·g(x) = −reste
            let (c, g) = terme.coefficient();
            let cible = divise(oppose(reste), Sym::Nb(c));
            let (cf, gf) = match &g {
                Sym::Produit(fs) => {
                    let (sans, avec): (Vec<Sym>, Vec<Sym>) = fs.iter().cloned().partition(|f| f.libre_de(x));
                    (produit(sans), produit(avec))
                }
                autre => (un(), autre.clone()),
            };
            let cible = divise(cible, cf);
            Ok(Some(resoudre_egal(&gf, &cible, x, complexes, prof + 1)?))
        }
        Sym::Fn(..) | Sym::Puiss(..) => Ok(Some(resoudre_egal(e, &zero(), x, complexes, prof + 1)?)),
        _ => Ok(None),
    }
}

/// Racines réelles cherchées numériquement : balayage de [-100, 100] puis
/// dichotomie/sécante (Brent) sur chaque changement de signe.
pub fn racines_numeriques(e: &Sym, x: &Sym) -> Result<Vec<Sym>, String> {
    let Sym::Var(nom) = x else { return Err("inconnue attendue".into()) };
    if !e.variables().iter().all(|v| v == nom) {
        return Err("l'équation contient d'autres inconnues : pas de résolution numérique".into());
    }
    let f = |t: f64| e.evaluer(&|v| (v == &**nom).then_some(t));
    let mut res = Vec::new();
    // Points denses près de 0, plus espacés au loin.
    let mut pts: Vec<f64> = (0..=4000).map(|i| -100.0 + 200.0 * i as f64 / 4000.0).collect();
    pts.extend((-200..=200).map(|i| i as f64 * 0.01));
    pts.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    pts.dedup();
    let mut prec: Option<(f64, f64)> = None;
    for &t in &pts {
        let Some(v) = f(t).filter(|v| v.is_finite()) else { prec = None; continue };
        if v == 0.0 {
            res.push(t);
        } else if let Some((tp, vp)) = prec {
            if vp != 0.0 && vp.signum() != v.signum() {
                if let Some(r) = crate::maths::analyse::brent(&|s| f(s).unwrap_or(f64::NAN), tp, t, 1e-15, 200) {
                    // Écarter les pôles (changement de signe par l'infini).
                    if f(r).is_some_and(|y| y.abs() < 1e-6 * (1.0 + vp.abs().min(v.abs()))) { res.push(r); }
                }
            }
        }
        prec = Some((t, v));
    }
    if res.is_empty() {
        return Ok(vec![]);
    }
    Ok(res.into_iter().map(|r| {
        // Reconnaître un rationnel simple.
        match crate::maths::nombre::f64_vers_fraction_simple(r, 1e-12) {
            Some(q) if q.denom() <= &num_bigint::BigInt::from(1000) && (crate::maths::nombre::rationnel_vers_f64(&q) - r).abs() < 1e-12 => nq(q),
            _ => nf(r),
        }
    }).collect())
}

// ─── Systèmes ────────────────────────────────────────────────────────────

/// Résultat d'un système : solutions (valeur de chaque inconnue), ou infinité.
pub enum SolSysteme {
    Solutions(Vec<Vec<Sym>>),
    /// Infinité de solutions : expressions des inconnues en fonction des
    /// inconnues libres.
    Infinite(Vec<Sym>),
}

/// Système d'équations `eqs` en `vars`.
pub fn resoudre_systeme(eqs: &[Sym], vars: &[Sym]) -> Result<SolSysteme, String> {
    let membres: Vec<Sym> = eqs.iter().map(|e| developper(&numer_denom(&reduire(&membre(e))).0)).collect();
    // Linéaire ?
    let lineaire = membres.iter().all(|m| vars.iter().all(|v| poly::degre(m, v).is_some_and(|d| d <= 1))
        && !vars.iter().enumerate().any(|(i, a)| vars[i + 1..].iter().any(|b| !poly::coefficients(m, a).map(|c| c.get(1).cloned().unwrap_or_else(zero)).unwrap_or_else(zero).libre_de(b))));
    if lineaire { return systeme_lineaire(&membres, vars); }
    // Élimination : une équation de degré 1 en une inconnue.
    for (i, m) in membres.iter().enumerate() {
        for (j, v) in vars.iter().enumerate() {
            let Some(c) = poly::coefficients(m, v) else { continue };
            if c.len() != 2 || !c[1].libre_de(v) { continue; }
            // Le coefficient ne doit pas pouvoir s'annuler : un nombre.
            if !c[1].est_nombre() { continue; }
            let expr = simplifier(&oppose(divise(c[0].clone(), c[1].clone())));
            let autres_eqs: Vec<Sym> = membres.iter().enumerate().filter(|(k, _)| *k != i).map(|(_, e)| e.substituer(v, &expr)).collect();
            let autres_vars: Vec<Sym> = vars.iter().enumerate().filter(|(k, _)| *k != j).map(|(_, v)| v.clone()).collect();
            if autres_vars.is_empty() {
                return Ok(SolSysteme::Solutions(vec![vec![expr]]));
            }
            let sous = if autres_eqs.len() == 1 && autres_vars.len() == 1 {
                let sols = resoudre(&autres_eqs[0], &autres_vars[0], false)?;
                SolSysteme::Solutions(sols.into_iter().map(|s| vec![s]).collect())
            } else {
                resoudre_systeme(&autres_eqs, &autres_vars)?
            };
            return Ok(match sous {
                SolSysteme::Solutions(ss) => SolSysteme::Solutions(ss.into_iter().map(|s| {
                    let mut val = expr.clone();
                    for (k, var) in autres_vars.iter().enumerate() { val = val.substituer(var, &s[k]); }
                    let mut complet = s.clone();
                    complet.insert(j, simplifier(&val));
                    complet
                }).collect()),
                SolSysteme::Infinite(_) => return Err("système non linéaire à infinité de solutions".into()),
            });
        }
    }
    newton_systeme(&membres, vars)
}

/// Pivot de Gauss exact sur les coefficients.
fn systeme_lineaire(membres: &[Sym], vars: &[Sym]) -> Result<SolSysteme, String> {
    let nv = vars.len();
    let mut lignes: Vec<Vec<Sym>> = Vec::new();
    for m in membres {
        let mut ligne = Vec::with_capacity(nv + 1);
        let mut reste = m.clone();
        for v in vars {
            let c = poly::coefficients(m, v).ok_or("équation non linéaire")?;
            let a = c.get(1).cloned().unwrap_or_else(zero);
            ligne.push(simplifier(&a));
            reste = reste.substituer(v, &zero());
        }
        ligne.push(simplifier(&oppose(reste)));
        lignes.push(ligne);
    }
    let (rref, pivots) = echelonner(lignes, nv);
    // Incompatible : ligne 0 = c ≠ 0.
    for l in &rref {
        if l[..nv].iter().all(Sym::est_zero) && !l[nv].est_zero() { return Ok(SolSysteme::Solutions(vec![])); }
    }
    if pivots.len() == nv {
        let mut sol = vec![zero(); nv];
        for (r, &c) in pivots.iter().enumerate() { sol[c] = rref[r][nv].clone(); }
        return Ok(SolSysteme::Solutions(vec![sol]));
    }
    // Inconnues libres : elles-mêmes.
    let mut sol: Vec<Sym> = vars.to_vec();
    for (r, &c) in pivots.iter().enumerate() {
        let mut val = rref[r][nv].clone();
        for k in 0..nv {
            if k != c && !pivots.contains(&k) { val = moins(val, fois(rref[r][k].clone(), vars[k].clone())); }
        }
        sol[c] = simplifier(&val);
    }
    Ok(SolSysteme::Infinite(sol))
}

/// Forme échelonnée réduite (coefficients symboliques ou exacts) ; renvoie
/// aussi les colonnes pivots parmi les `ncols` premières.
pub fn echelonner(mut m: Vec<Vec<Sym>>, ncols: usize) -> (Vec<Vec<Sym>>, Vec<usize>) {
    let mut pivots = Vec::new();
    let mut r = 0;
    for c in 0..ncols {
        if r >= m.len() { break; }
        // Pivot : le plus « simple » non nul (exact de préférence).
        let Some(p) = (r..m.len()).filter(|&i| !simplifier(&m[i][c]).est_zero())
            .min_by_key(|&i| m[i][c].taille()) else { continue };
        m.swap(r, p);
        let piv = m[r][c].clone();
        m[r] = m[r].iter().map(|a| simplifier(&divise(a.clone(), piv.clone()))).collect();
        for i in 0..m.len() {
            if i == r { continue; }
            let f = m[i][c].clone();
            if f.est_zero() { continue; }
            let ligne_r = m[r].clone();
            m[i] = m[i].iter().zip(ligne_r.iter()).map(|(a, b)| simplifier(&moins(a.clone(), fois(f.clone(), b.clone())))).collect();
        }
        pivots.push(c);
        r += 1;
    }
    (m, pivots)
}

/// Newton multidimensionnel depuis plusieurs points de départ.
fn newton_systeme(membres: &[Sym], vars: &[Sym]) -> Result<SolSysteme, String> {
    let noms: Vec<String> = vars.iter().map(|v| match v { Sym::Var(n) => n.to_string(), _ => String::new() }).collect();
    let jac: Vec<Vec<Sym>> = membres.iter().map(|m| vars.iter().map(|v| calcul::deriver(m, v)).collect()).collect();
    let eval = |e: &Sym, p: &[f64]| e.evaluer(&|n| noms.iter().position(|x| x == n).map(|i| p[i]));
    let mut trouvees: Vec<Vec<f64>> = Vec::new();
    let departs: Vec<f64> = vec![0.5, -0.5, 1.5, -1.5, 3.0, -3.0, 0.1, 7.0, -7.0];
    let nv = vars.len();
    for i in 0..departs.len().pow(nv.min(2) as u32) {
        let mut p: Vec<f64> = (0..nv).map(|k| departs[(i / departs.len().pow(k as u32 % 2)) % departs.len()] + 0.13 * k as f64).collect();
        let mut ok = false;
        for _ in 0..100 {
            let fx: Option<Vec<f64>> = membres.iter().map(|m| eval(m, &p)).collect();
            let Some(fx) = fx else { break };
            if fx.iter().all(|v| v.abs() < 1e-13) { ok = true; break; }
            let jx: Option<Vec<Vec<f64>>> = jac.iter().map(|l| l.iter().map(|d| eval(d, &p)).collect()).collect();
            let Some(jx) = jx else { break };
            let Some(pas) = crate::maths::matrice::resoudre_f64(jx, fx.iter().map(|v| -v).collect()) else { break };
            for k in 0..nv { p[k] += pas[k]; }
            if pas.iter().all(|d| d.abs() < 1e-15) { ok = true; break; }
        }
        if ok && p.iter().all(|v| v.is_finite()) && !trouvees.iter().any(|q| q.iter().zip(&p).all(|(a, b)| (a - b).abs() < 1e-7)) {
            trouvees.push(p);
        }
    }
    if trouvees.is_empty() { return Err("aucune solution trouvée (méthode de Newton)".into()); }
    trouvees.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    Ok(SolSysteme::Solutions(trouvees.into_iter().map(|p| p.into_iter().map(|v| complexe_sym(Complex64::new(v, 0.0))).collect()).collect()))
}

/// `true` si l'expression est un nombre réel strictement positif connu.
pub fn positif(s: &Sym) -> Option<bool> {
    let c = s.constante()?;
    (c.im == 0.0).then_some(c.re > 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::maths::sym::affichage::afficher;

    fn x() -> Sym { var("x") }
    fn sols(e: Sym) -> Vec<String> {
        resoudre(&e, &x(), false).unwrap().iter().map(afficher).collect()
    }

    #[test]
    fn second_degre() {
        assert_eq!(sols(moins(carre(x()), n(4))), ["-2", "2"]);
        assert_eq!(sols(moins(carre(x()), n(2))), ["-√2", "√2"]);
        assert_eq!(sols(plus(carre(x()), un())), Vec::<String>::new());
        let c = resoudre(&plus(carre(x()), un()), &x(), true).unwrap();
        assert_eq!(c.iter().map(afficher).collect::<Vec<_>>(), ["-i", "i"]);
    }

    #[test]
    fn rationnelle_et_exponentielle() {
        // 1/x = 2
        assert_eq!(sols(Sym::Egal(Box::new(divise(un(), x())), Box::new(n(2)))), ["1/2"]);
        // e^(2x) - 3e^x + 2 = 0 → 0, ln 2
        let e = plus(moins(fonction(Fonc::Exp, fois(n(2), x())), fois(n(3), fonction(Fonc::Exp, x()))), n(2));
        assert_eq!(sols(e), ["0", "ln(2)"]);
        // ln(x) = 1
        assert_eq!(sols(Sym::Egal(Box::new(fonction(Fonc::Ln, x())), Box::new(un()))), ["e"]);
    }

    #[test]
    fn numerique() {
        // cos(x) = x
        let r = resoudre(&moins(fonction(Fonc::Cos, x()), x()), &x(), false).unwrap();
        assert_eq!(r.len(), 1);
        assert!((r[0].constante().unwrap().re - 0.7390851332151607).abs() < 1e-12);
    }

    #[test]
    fn systemes() {
        let y = var("y");
        let e1 = moins(plus(x(), y.clone()), n(3));
        let e2 = moins(moins(x(), y.clone()), un());
        match resoudre_systeme(&[e1, e2], &[x(), y.clone()]).unwrap() {
            SolSysteme::Solutions(s) => assert_eq!(s, vec![vec![n(2), n(1)]]),
            _ => panic!(),
        }
        // x² + y² = 25, x + y = 7 → (3, 4) et (4, 3)
        let e1 = moins(plus(carre(x()), carre(y.clone())), n(25));
        let e2 = moins(plus(x(), y.clone()), n(7));
        match resoudre_systeme(&[e1, e2], &[x(), y]).unwrap() {
            SolSysteme::Solutions(s) => assert_eq!(s.len(), 2),
            _ => panic!(),
        }
    }
}
