//! Affichage des expressions : écriture mathématique (`x² + 2x + 1`,
//! `√2/2`, `e^(-x)`) relisible par Fari, et LaTeX.

use std::cmp::Ordering;

use num_traits::{One, Signed};

use super::{Cst, Fonc, Nb, Sym};
use crate::maths::nombre;

const EXPOSANTS: [char; 10] = ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'];

/// Entier en exposant : `-12` → `⁻¹²`.
pub fn exposant(n: i64) -> String {
    let mut s = String::new();
    if n < 0 { s.push('⁻'); }
    for c in n.unsigned_abs().to_string().chars() {
        s.push(EXPOSANTS[c.to_digit(10).unwrap_or(0) as usize]);
    }
    s
}

fn nb_texte(n: &Nb) -> String {
    match n {
        Nb::Q(q) if q.is_integer() => q.numer().to_string(),
        Nb::Q(q) => nombre::fmt_fraction(q),
        Nb::F(f) => nombre::fmt_reel(*f),
    }
}

fn cst_texte(c: Cst) -> &'static str {
    match c { Cst::Pi => "π", Cst::E => "e", Cst::I => "i" }
}

/// Niveau de priorité d'un affichage : 1 somme, 2 produit, 3 puissance, 4 atome.
fn niveau(s: &Sym) -> u8 {
    match s {
        Sym::Somme(_) | Sym::Egal(..) | Sym::Ineg(..) => 1,
        Sym::Produit(_) => 2,
        Sym::Nb(n) if n.est_negatif() => 2,
        Sym::Nb(Nb::Q(q)) if !q.is_integer() => 2,
        Sym::Puiss(_, e) if matches!(&**e, Sym::Nb(n) if n.est_negatif()) => 2,
        Sym::Puiss(..) => 3,
        _ => 4,
    }
}

fn entre_parentheses_si(s: &Sym, min: u8) -> String {
    let t = afficher(s);
    if niveau(s) < min { format!("({})", t) } else { t }
}

/// Écriture mathématique de l'expression.
pub fn afficher(s: &Sym) -> String {
    match s {
        Sym::Nb(n) => nb_texte(n),
        Sym::Var(v) => v.to_string(),
        Sym::Cst(c) => cst_texte(*c).to_string(),
        Sym::Somme(v) => afficher_somme(v),
        Sym::Produit(_) => afficher_produit(s),
        Sym::Puiss(b, e) => afficher_puissance(b, e),
        Sym::Fn(f, a) => afficher_fonction(*f, a),
        Sym::Egal(a, b) => format!("{} = {}", afficher(a), afficher(b)),
        Sym::Ineg(r, a, b) => format!("{} {} {}", afficher(a), r.symbole(), afficher(b)),
        Sym::Indef => "indéfini".to_string(),
    }
}

/// Exposants des inconnues d'un terme, pour l'ordre d'affichage (degré total
/// décroissant, puis ordre lexicographique des inconnues).
fn monome(t: &Sym) -> (i64, Vec<(String, i64)>) {
    let mut exps: Vec<(String, i64)> = Vec::new();
    let mut ajouter = |f: &Sym| match f {
        Sym::Var(v) => exps.push((v.to_string(), 1)),
        Sym::Puiss(b, e) => if let (Sym::Var(v), Some(k)) = (&**b, e.nb().and_then(Nb::entier_i64)) {
            exps.push((v.to_string(), k));
        },
        _ => {}
    };
    match t {
        Sym::Produit(v) => v.iter().for_each(&mut ajouter),
        autre => ajouter(autre),
    }
    exps.sort();
    (exps.iter().map(|e| e.1).sum(), exps)
}

fn ordre_affichage(a: &Sym, b: &Sym) -> Ordering {
    // Les nombres à la fin.
    match (a.est_nombre(), b.est_nombre()) {
        (true, false) => return Ordering::Greater,
        (false, true) => return Ordering::Less,
        _ => {}
    }
    let (da, ma) = monome(a);
    let (db, mb) = monome(b);
    db.cmp(&da).then_with(|| {
        for ((va, ea), (vb, eb)) in ma.iter().zip(mb.iter()) {
            let o = va.cmp(vb).then_with(|| eb.cmp(ea));
            if o != Ordering::Equal { return o; }
        }
        mb.len().cmp(&ma.len())
    }).then_with(|| super::ordre(a, b))
}

fn afficher_somme(v: &[Sym]) -> String {
    let mut termes: Vec<&Sym> = v.iter().collect();
    termes.sort_by(|a, b| ordre_affichage(a, b));
    // Nombre complexe ou constante : partie rationnelle d'abord, i à la fin
    // (`-1/2 + √3·i/2`, `1 + √2`).
    if v.iter().all(|t| t.variables().is_empty()) {
        let rang = |t: &Sym| if contient_i(t) { 2 } else if t.est_nombre() { 0 } else { 1 };
        termes.sort_by_key(|t| rang(t));
    }
    // Deux termes : le positif d'abord, `1 - ln(x)` plutôt que `-ln(x) + 1`.
    if termes.len() == 2 && termes[0].semble_negatif() {
        if let Some(k) = termes.iter().position(|t| !t.semble_negatif() && !contient_i(t)) {
            let t = termes.remove(k);
            termes.insert(0, t);
        }
    }
    let mut s = String::new();
    for (i, t) in termes.iter().enumerate() {
        let neg = t.semble_negatif();
        let corps = if neg { afficher(&super::oppose((*t).clone())) } else { afficher(t) };
        let corps = if matches!(t, Sym::Egal(..) | Sym::Ineg(..)) { format!("({})", corps) } else { corps };
        match (i, neg) {
            (0, true) => { s.push('-'); s.push_str(&corps); }
            (0, false) => s.push_str(&corps),
            (_, true) => { s.push_str(" - "); s.push_str(&corps); }
            (_, false) => { s.push_str(" + "); s.push_str(&corps); }
        }
    }
    s
}

fn contient_i(s: &Sym) -> bool {
    match s {
        Sym::Cst(Cst::I) => true,
        Sym::Produit(v) => v.iter().any(contient_i),
        _ => false,
    }
}

/// Facteurs d'un produit répartis en numérateur et dénominateur.
fn repartir(s: &Sym) -> (Option<Nb>, Vec<Sym>, Vec<Sym>) {
    let facteurs = match s { Sym::Produit(v) => v.clone(), autre => vec![autre.clone()] };
    // Décomposition en facteurs premiers (2³·3²·5) : le 5 est un facteur.
    let decomposition = facteurs.iter().any(|f| matches!(f, Sym::Puiss(b, e) if b.est_nombre() && e.nb().is_some_and(|n| n.est_entier())));
    let mut coef = None;
    let (mut num, mut den) = (Vec::new(), Vec::new());
    for f in facteurs {
        match f {
            Sym::Nb(n) if decomposition && !n.est_negatif() => num.push(Sym::Nb(n)),
            Sym::Nb(n) => coef = Some(n),
            Sym::Puiss(b, e) if e.semble_negatif() => {
                den.push(super::puissance(*b, super::oppose(*e)));
            }
            autre => num.push(autre),
        }
    }
    (coef, num, den)
}

/// Ordre des facteurs d'un produit à l'affichage : constantes (π, i),
/// monômes, radicaux, sommes, puis fonctions (`2πx²`, `x·cos(x)`, `(x - 1)·e^x`).
fn rang_facteur(f: &Sym) -> u8 {
    match f {
        Sym::Cst(Cst::Pi) => 0,
        Sym::Var(_) => 1,
        Sym::Puiss(b, e) if matches!(&**b, Sym::Var(_)) && e.est_nombre() => 1,
        Sym::Nb(_) => 2,
        Sym::Puiss(b, e) if b.est_nombre() && e.est_nombre() => 2,
        Sym::Somme(_) => 3,
        Sym::Cst(Cst::I) => 5,
        _ => 4,
    }
}

/// Inconnue d'un facteur `x` ou `xⁿ`.
fn lettre(f: &Sym) -> Option<&str> {
    match f {
        Sym::Var(v) => Some(v),
        Sym::Puiss(b, e) if e.est_nombre() => match &**b { Sym::Var(v) => Some(v), _ => None },
        _ => None,
    }
}

/// Base numérique d'un facteur (`2³` → 2), pour ranger une décomposition.
fn base_numerique(f: &Sym) -> Option<f64> {
    match f {
        Sym::Nb(n) => Some(n.f64()),
        Sym::Puiss(b, _) => b.nb().map(|n| n.f64()),
        _ => None,
    }
}

/// Le texte d'un facteur peut-il suivre un coefficient sans « · » ?
fn colle_au_nombre(t: &str) -> bool {
    t.starts_with(|c: char| c.is_alphabetic() || c == '(' || c == '√' || c == '∛' || c == '∜' || c == '|' || c == '⌊' || c == '⌈')
        && !t.starts_with('e') // `2e…` se lirait comme un exposant décimal
}

fn joindre_facteurs(coef: Option<String>, facteurs: &[Sym]) -> String {
    let mut s = coef.unwrap_or_default();
    let mut facteurs: Vec<&Sym> = facteurs.iter().collect();
    // Deux sommes : la plus courte d'abord, puis « - » avant « + » :
    // n(n + 1)(2n + 1), (x - y)(x + y).
    let cle = |f: &Sym| { let t = afficher(f); (t.chars().count(), t.replace(" - ", " ! ")) };
    facteurs.sort_by(|a, b| rang_facteur(a).cmp(&rang_facteur(b)).then_with(|| {
        if matches!((a, b), (Sym::Somme(_), Sym::Somme(_))) { return cle(a).cmp(&cle(b)); }
        if let (Some(x), Some(y)) = (base_numerique(a), base_numerique(b)) {
            return x.partial_cmp(&y).unwrap_or(Ordering::Equal);
        }
        // Lettres d'un monôme dans l'ordre alphabétique : 10a²b³.
        if let (Some(x), Some(y)) = (lettre(a), lettre(b)) { return x.cmp(y); }
        ordre_affichage(a, b)
    }));
    for f in facteurs {
        let t = entre_parentheses_si(f, 3);
        // Collé quand la lecture reste la même : `2x`, `πr`, `x²y`.
        let apres_nombre = s.chars().all(|c| c.is_ascii_digit() || c == '.');
        let apres_pi_ou_exposant = s.ends_with('π') || s.ends_with(|c: char| crate::lexer::exposant(c).is_some());
        if s.is_empty() {
            s = t;
        } else if ((apres_nombre || apres_pi_ou_exposant) && colle_au_nombre(&t)) || (s.ends_with(')') && t.starts_with('(')) {
            s.push_str(&t);
        } else {
            s.push('·');
            s.push_str(&t);
        }
    }
    s
}

fn afficher_produit(s: &Sym) -> String {
    let (coef, num, den) = repartir(s);
    let (signe, coef_num, coef_den) = match &coef {
        None => ("", None, None),
        Some(Nb::Q(q)) => {
            let signe = if q.is_negative() { "-" } else { "" };
            let n = q.numer().abs();
            let d = q.denom().clone();
            let cn = if n.is_one() && !num.is_empty() { None } else { Some(n.to_string()) };
            let cd = if d.is_one() { None } else { Some(d.to_string()) };
            (signe, cn, cd)
        }
        Some(Nb::F(f)) => {
            let signe = if *f < 0.0 { "-" } else { "" };
            let v = f.abs();
            (signe, if v == 1.0 && !num.is_empty() && f.fract() == 0.0 { None } else { Some(nombre::fmt_reel(v)) }, None)
        }
    };
    let haut = if num.is_empty() {
        coef_num.unwrap_or_else(|| "1".to_string())
    } else {
        joindre_facteurs(coef_num, &num)
    };
    if den.is_empty() && coef_den.is_none() {
        return format!("{}{}", signe, haut);
    }
    // Un seul facteur : déjà entre parenthèses s'il le faut.
    let bas_simple = den.len() == 1 && coef_den.is_none();
    let bas = joindre_facteurs(coef_den, &den);
    if bas_simple || (den.is_empty() && bas.chars().all(|c| c.is_ascii_digit())) {
        format!("{}{}/{}", signe, haut, bas)
    } else {
        format!("{}{}/({})", signe, haut, bas)
    }
}

fn afficher_puissance(b: &Sym, e: &Sym) -> String {
    if let Sym::Nb(Nb::Q(k)) = e {
        let racine = |signe: &str| {
            let t = afficher(b);
            if niveau(b) >= 4 { format!("{}{}", signe, t) } else { format!("{}({})", signe, t) }
        };
        if *k == num_rational::BigRational::new(1.into(), 2.into()) { return racine("√"); }
        if *k == num_rational::BigRational::new(1.into(), 3.into()) { return racine("∛"); }
        if *k == num_rational::BigRational::new(1.into(), 4.into()) { return racine("∜"); }
        if k.is_negative() {
            let inv = super::puissance(b.clone(), super::nq(-k.clone()));
            let t = afficher(&inv);
            return if niveau(&inv) >= 3 { format!("1/{}", t) } else { format!("1/({})", t) };
        }
        if k.is_integer() {
            if let Some(n) = num_traits::ToPrimitive::to_i64(&k.to_integer()) {
                return format!("{}{}", entre_parentheses_si(b, 4), exposant(n));
            }
        }
    }
    let base = entre_parentheses_si(b, 4);
    let exp = afficher(e);
    if niveau(e) >= 4 && !exp.starts_with('-') { format!("{}^{}", base, exp) } else { format!("{}^({})", base, exp) }
}

fn afficher_fonction(f: Fonc, a: &Sym) -> String {
    let arg = afficher(a);
    match f {
        Fonc::Abs => format!("|{}|", arg),
        Fonc::Plancher => format!("⌊{}⌋", arg),
        Fonc::Plafond => format!("⌈{}⌉", arg),
        Fonc::Exp => {
            if let Some(n) = a.nb().and_then(Nb::entier_i64) { return format!("e{}", exposant(n)); }
            if niveau(a) >= 4 { format!("e^{}", arg) } else { format!("e^({})", arg) }
        }
        _ => format!("{}({})", f.nom(), arg),
    }
}

// ─── LaTeX ───────────────────────────────────────────────────────────────

fn latex_nb(n: &Nb) -> String {
    match n {
        Nb::Q(q) if q.is_integer() => q.numer().to_string(),
        Nb::Q(q) => {
            let s = if q.is_negative() { "-" } else { "" };
            format!("{}\\frac{{{}}}{{{}}}", s, q.numer().abs(), q.denom())
        }
        Nb::F(f) => nombre::fmt_reel(*f),
    }
}

fn latex_par(s: &Sym, min: u8) -> String {
    let t = latex(s);
    if niveau(s) < min { format!("\\left({}\\right)", t) } else { t }
}

/// Écriture LaTeX de l'expression.
pub fn latex(s: &Sym) -> String {
    match s {
        Sym::Nb(n) => latex_nb(n),
        Sym::Var(v) => {
            let v = v.to_string();
            if v.chars().count() > 1 { format!("\\mathrm{{{}}}", v) } else { v }
        }
        Sym::Cst(Cst::Pi) => "\\pi".to_string(),
        Sym::Cst(Cst::E) => "e".to_string(),
        Sym::Cst(Cst::I) => "i".to_string(),
        Sym::Somme(v) => {
            let mut termes: Vec<&Sym> = v.iter().collect();
            termes.sort_by(|a, b| ordre_affichage(a, b));
            let mut out = String::new();
            for (i, t) in termes.iter().enumerate() {
                let neg = t.semble_negatif();
                let corps = if neg { latex(&super::oppose((*t).clone())) } else { latex(t) };
                match (i, neg) {
                    (0, true) => { out.push('-'); out.push_str(&corps); }
                    (0, false) => out.push_str(&corps),
                    (_, true) => { out.push_str(" - "); out.push_str(&corps); }
                    (_, false) => { out.push_str(" + "); out.push_str(&corps); }
                }
            }
            out
        }
        Sym::Produit(_) => {
            let (coef, num, den) = repartir(s);
            let (signe, cn, cd) = match &coef {
                None => ("", None, None),
                Some(Nb::Q(q)) => (
                    if q.is_negative() { "-" } else { "" },
                    if q.numer().abs().is_one() && !num.is_empty() { None } else { Some(q.numer().abs().to_string()) },
                    if q.denom().is_one() { None } else { Some(q.denom().to_string()) },
                ),
                Some(Nb::F(f)) => (if *f < 0.0 { "-" } else { "" }, Some(nombre::fmt_reel(f.abs())), None),
            };
            let joindre = |c: Option<String>, fs: &[Sym], dans_fraction: bool| {
                // Seul sur sa ligne de fraction, un facteur n'a pas besoin
                // de parenthèses : la barre en tient lieu.
                if dans_fraction && c.is_none() && fs.len() == 1 { return latex(&fs[0]); }
                let mut parts: Vec<String> = c.into_iter().collect();
                parts.extend(fs.iter().map(|f| latex_par(f, 3)));
                if parts.is_empty() { "1".to_string() } else { parts.join(" \\cdot ").replace(" \\cdot \\left(", " \\left(") }
            };
            let fraction = !den.is_empty() || cd.is_some();
            let haut = joindre(cn, &num, fraction);
            if !fraction { return format!("{}{}", signe, haut); }
            format!("{}\\frac{{{}}}{{{}}}", signe, haut, joindre(cd, &den, true))
        }
        Sym::Puiss(b, e) => {
            if let Sym::Nb(Nb::Q(k)) = &**e {
                if *k == num_rational::BigRational::new(1.into(), 2.into()) { return format!("\\sqrt{{{}}}", latex(b)); }
                if k.numer().is_one() && !k.is_integer() { return format!("\\sqrt[{}]{{{}}}", k.denom(), latex(b)); }
                if k.is_negative() {
                    let inv = super::puissance((**b).clone(), super::nq(-k.clone()));
                    return format!("\\frac{{1}}{{{}}}", latex(&inv));
                }
            }
            format!("{}^{{{}}}", latex_par(b, 4), latex(e))
        }
        Sym::Fn(f, a) => match f {
            Fonc::Abs => format!("\\left|{}\\right|", latex(a)),
            Fonc::Plancher => format!("\\left\\lfloor {} \\right\\rfloor", latex(a)),
            Fonc::Plafond => format!("\\left\\lceil {} \\right\\rceil", latex(a)),
            Fonc::Exp => format!("e^{{{}}}", latex(a)),
            Fonc::Sin | Fonc::Cos | Fonc::Tan | Fonc::Sinh | Fonc::Cosh | Fonc::Tanh | Fonc::Ln => {
                format!("\\{}\\left({}\\right)", f.nom(), latex(a))
            }
            Fonc::Asin => format!("\\arcsin\\left({}\\right)", latex(a)),
            Fonc::Acos => format!("\\arccos\\left({}\\right)", latex(a)),
            Fonc::Atan => format!("\\arctan\\left({}\\right)", latex(a)),
            _ => format!("\\operatorname{{{}}}\\left({}\\right)", f.nom(), latex(a)),
        },
        Sym::Egal(a, b) => format!("{} = {}", latex(a), latex(b)),
        Sym::Ineg(r, a, b) => format!("{} {} {}", latex(a), r.latex(), latex(b)),
        Sym::Indef => "\\text{indéfini}".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use super::afficher;

    fn x() -> Sym { var("x") }

    #[test]
    fn polynome() {
        let p = plus(plus(carre(x()), fois(n(2), x())), un());
        assert_eq!(afficher(&p), "x² + 2x + 1");
        let p = moins(carre(x()), fois(n(3), x()));
        assert_eq!(afficher(&p), "x² - 3x");
        assert_eq!(afficher(&oppose(x())), "-x");
    }

    #[test]
    fn fractions_et_racines() {
        assert_eq!(afficher(&divise(x(), n(2))), "x/2");
        assert_eq!(afficher(&divise(fois(n(3), x()), n(4))), "3x/4");
        assert_eq!(afficher(&racine(n(8))), "2√2");
        assert_eq!(afficher(&divise(racine(n(2)), n(2))), "√2/2");
        assert_eq!(afficher(&divise(un(), x())), "1/x");
        assert_eq!(afficher(&divise(un(), plus(x(), un()))), "1/(x + 1)");
        assert_eq!(afficher(&racine(plus(x(), un()))), "√(x + 1)");
    }

    #[test]
    fn fonctions() {
        assert_eq!(afficher(&f(Fonc::Exp, oppose(x()))), "e^(-x)");
        assert_eq!(afficher(&f(Fonc::Exp, x())), "e^x");
        assert_eq!(afficher(&fois(n(2), f(Fonc::Sin, x()))), "2sin(x)");
        assert_eq!(afficher(&f(Fonc::Abs, x())), "|x|");
        assert_eq!(afficher(&fois(x(), var("y"))), "x·y");
    }
}
