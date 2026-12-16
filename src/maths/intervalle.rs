//! Parties de ℝ : unions d'intervalles disjoints, triés. Ce sont les
//! solutions des inéquations (`resoudre(x² < 4, x)` → `]-2 ; 2[`), et des
//! valeurs à part entière : `intervalle(0, 1, "[[")`, `x ∈ I`, `union`,
//! `intersection`, `complementaire`.

use std::fmt;
use std::sync::Arc;

use crate::error::{FariError, FariResult};
use crate::interpreter::Interpreter;
use crate::maths::sym::{self, affichage::afficher, calcul, Sym};
use crate::maths::{nombre, Quand};
use crate::value::Value;

/// Borne finie : valeur exacte (ou approchée), sa valeur réelle, et si elle
/// appartient à l'ensemble.
#[derive(Clone, Debug)]
pub struct Borne {
    pub val: Sym,
    pub x: f64,
    pub incluse: bool,
}

/// Intervalle ; `None` : -∞ en bas, +∞ en haut.
#[derive(Clone, Debug)]
pub struct Intervalle {
    pub bas: Option<Borne>,
    pub haut: Option<Borne>,
}

/// Union d'intervalles disjoints, non vides, triés, non accolés.
#[derive(Clone, Debug, Default)]
pub struct Ensemble(pub Vec<Intervalle>);

fn proches(a: f64, b: f64) -> bool { (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.0) }

impl Intervalle {
    fn est_point(&self) -> bool {
        matches!((&self.bas, &self.haut), (Some(a), Some(b)) if proches(a.x, b.x))
    }

    fn contient(&self, x: f64) -> bool {
        let bas = match &self.bas {
            None => true,
            Some(b) => if proches(x, b.x) { b.incluse } else { x > b.x },
        };
        let haut = match &self.haut {
            None => true,
            Some(b) => if proches(x, b.x) { b.incluse } else { x < b.x },
        };
        bas && haut
    }
}

impl Ensemble {
    pub fn vide() -> Ensemble { Ensemble(vec![]) }
    pub fn reels() -> Ensemble { Ensemble(vec![Intervalle { bas: None, haut: None }]) }

    pub fn contient_reel(&self, x: f64) -> bool { self.0.iter().any(|i| i.contient(x)) }

    /// Appartenance d'une valeur Fari (nombre réel, constante exacte).
    pub fn contient(&self, v: &Value) -> FariResult<bool> {
        match reel(v) {
            Some(x) => Ok(self.contient_reel(x)),
            None => Err(FariError::new(format!("∈ un intervalle : nombre réel attendu, reçu {}.", v.to_display()))),
        }
    }

    /// Bornes finies (triées, sans doublon).
    fn points(&self) -> Vec<(Sym, f64)> {
        let mut p: Vec<(Sym, f64)> = Vec::new();
        for i in &self.0 {
            for b in [&i.bas, &i.haut].into_iter().flatten() {
                p.push((b.val.clone(), b.x));
            }
        }
        trier_points(p)
    }

    /// Ensemble décrit morceau par morceau : points triés p₀ < … < pₙ₋₁,
    /// `dans(k)` dit si le k-ième morceau en fait partie ; les morceaux pairs
    /// sont les intervalles ouverts (avant p₀, entre p₀ et p₁, …), les
    /// impairs les points.
    pub fn construire(points: &[(Sym, f64)], dans: &dyn Fn(usize) -> bool) -> Ensemble {
        let n = points.len();
        let total = 2 * n + 1;
        let borne = |i: usize, incluse: bool| Borne { val: points[i].0.clone(), x: points[i].1, incluse };
        let mut res = Vec::new();
        let mut k = 0;
        while k < total {
            if !dans(k) { k += 1; continue; }
            let debut = k;
            while k + 1 < total && dans(k + 1) { k += 1; }
            let fin = k;
            // Morceau pair 2i : intervalle ouvert entre pᵢ₋₁ et pᵢ ; impair 2i + 1 : pᵢ.
            let bas = if debut == 0 { None } else if debut % 2 == 1 { Some(borne(debut / 2, true)) } else { Some(borne(debut / 2 - 1, false)) };
            let haut = if fin == total - 1 { None } else if fin % 2 == 1 { Some(borne(fin / 2, true)) } else { Some(borne(fin / 2, false)) };
            res.push(Intervalle { bas, haut });
            k += 1;
        }
        Ensemble(res)
    }

    /// Ensemble des réels où `garder(dans_a, dans_b)` est vrai.
    fn combiner(&self, autre: &Ensemble, garder: &dyn Fn(bool, bool) -> bool) -> Ensemble {
        let mut p = self.points();
        p.extend(autre.points());
        let p = trier_points(p);
        let essai = |k: usize| -> f64 {
            if k % 2 == 1 { return p[k / 2].1; }
            point_test(&p, k / 2)
        };
        Ensemble::construire(&p, &|k| { let t = essai(k); garder(self.contient_reel(t), autre.contient_reel(t)) })
    }

    pub fn union(&self, autre: &Ensemble) -> Ensemble { self.combiner(autre, &|a, b| a || b) }
    pub fn intersection(&self, autre: &Ensemble) -> Ensemble { self.combiner(autre, &|a, b| a && b) }
    pub fn complementaire(&self) -> Ensemble { self.combiner(&Ensemble::vide(), &|a, _| !a) }

    /// ℝ privé de points isolés : `Some(points)`.
    fn reels_prives(&self) -> Option<Vec<&Sym>> {
        let v = &self.0;
        if v.len() < 2 || v[0].bas.is_some() || v[v.len() - 1].haut.is_some() { return None; }
        let mut pts = Vec::new();
        for w in v.windows(2) {
            let (h, b) = (w[0].haut.as_ref()?, w[1].bas.as_ref()?);
            if h.incluse || b.incluse || !proches(h.x, b.x) { return None; }
            pts.push(&h.val);
        }
        Some(pts)
    }
}

/// Point de test à l'intérieur du k-ième intervalle ouvert.
fn point_test(p: &[(Sym, f64)], k: usize) -> f64 {
    let n = p.len();
    match (k.checked_sub(1).map(|i| p[i].1), p.get(k).map(|q| q.1)) {
        (None, None) => 0.0,
        (None, Some(b)) => b - b.abs().max(1.0),
        (Some(a), None) => a + a.abs().max(1.0),
        (Some(a), Some(b)) => { let _ = n; a + (b - a) / 2.0 }
    }
}

/// Trie par valeur, sans doublon (la forme exacte l'emporte).
pub fn trier_points(mut p: Vec<(Sym, f64)>) -> Vec<(Sym, f64)> {
    p.retain(|(_, x)| x.is_finite());
    p.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
    let mut res: Vec<(Sym, f64)> = Vec::new();
    for (s, x) in p {
        match res.last_mut() {
            Some(der) if proches(der.1, x) => {
                if der.0.contient_flottant() && !s.contient_flottant() { *der = (s, x); }
            }
            _ => res.push((s, x)),
        }
    }
    res
}

/// Valeur réelle d'un nombre Fari ou d'une constante exacte.
fn reel(v: &Value) -> Option<f64> {
    match v {
        Value::Sym(s) => s.constante().filter(|c| c.im == 0.0).map(|c| c.re),
        autre => nombre::reel(autre),
    }
}

fn texte_borne(b: &Borne) -> String { afficher(&b.val) }

impl fmt::Display for Ensemble {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.0.is_empty() { return write!(f, "∅"); }
        if let Some(pts) = self.reels_prives() {
            let pts: Vec<String> = pts.iter().map(|s| afficher(s)).collect();
            return write!(f, "ℝ ∖ {{{}}}", pts.join(" ; "));
        }
        let morceaux: Vec<String> = self.0.iter().map(|i| {
            if i.est_point() {
                return format!("{{{}}}", texte_borne(i.bas.as_ref().expect("point")));
            }
            match (&i.bas, &i.haut) {
                (None, None) => "ℝ".to_string(),
                (bas, haut) => {
                    let g = match bas {
                        None => "]-∞".to_string(),
                        Some(b) => format!("{}{}", if b.incluse { "[" } else { "]" }, texte_borne(b)),
                    };
                    let d = match haut {
                        None => "+∞[".to_string(),
                        Some(b) => format!("{}{}", texte_borne(b), if b.incluse { "]" } else { "[" }),
                    };
                    format!("{g} ; {d}")
                }
            }
        }).collect();
        // Points isolés groupés : {1} ∪ {2} → {1 ; 2}.
        if self.0.iter().all(Intervalle::est_point) {
            let pts: Vec<String> = self.0.iter().map(|i| texte_borne(i.bas.as_ref().expect("point"))).collect();
            return write!(f, "{{{}}}", pts.join(" ; "));
        }
        write!(f, "{}", morceaux.join(" ∪ "))
    }
}

impl PartialEq for Ensemble {
    fn eq(&self, o: &Ensemble) -> bool {
        self.0.len() == o.0.len() && self.0.iter().zip(&o.0).all(|(a, b)| {
            let borne = |x: &Option<Borne>, y: &Option<Borne>| match (x, y) {
                (None, None) => true,
                (Some(x), Some(y)) => x.incluse == y.incluse && proches(x.x, y.x),
                _ => false,
            };
            borne(&a.bas, &b.bas) && borne(&a.haut, &b.haut)
        })
    }
}

// ─── Inéquations ─────────────────────────────────────────────────────────

/// Solutions réelles de `g R d` d'inconnue `x`.
pub fn resoudre_inequation(rel: sym::Rel, g: &Sym, d: &Sym, x: &Sym) -> Result<Ensemble, String> {
    let Sym::Var(nom) = x else { return Err("inconnue attendue".into()) };
    let f = calcul::simplifier(&sym::moins(g.clone(), d.clone()));
    if f.libre_de(x) {
        if !f.variables().is_empty() { return Err("l'inéquation ne dépend pas de l'inconnue mais d'autres lettres".into()); }
        let v = if f.est_zero() { Some(0.0) } else { f.constante().filter(|c| c.im == 0.0).map(|c| c.re) };
        return match v {
            Some(v) if rel.verifiee(v) => Ok(Ensemble::reels()),
            Some(_) => Ok(Ensemble::vide()),
            None => Err("membres non réels".into()),
        };
    }
    if f.variables().iter().any(|v| v != nom) {
        return Err("l'inéquation contient d'autres inconnues que celle cherchée".into());
    }
    if periodique(&f, x) {
        return Err("inéquation trigonométrique : ses solutions forment une infinité d'intervalles ; tracer les deux membres avec courbe(…) aide à les lire".into());
    }
    // Points où le signe peut changer : zéros, pôles, bords du domaine.
    let mut candidats: Vec<Sym> = Vec::new();
    let zeros = |e: &Sym| -> Result<Vec<Sym>, String> {
        let eq = Sym::Egal(Box::new(e.clone()), Box::new(sym::zero()));
        match sym::resoudre::resoudre(&eq, x, false) {
            Ok(v) => Ok(v),
            Err(_) => sym::resoudre::racines_numeriques(e, x),
        }
    };
    let (_, den) = calcul::numer_denom(&calcul::reduire(&f));
    candidats.extend(zeros(&f)?);
    if !den.libre_de(x) { candidats.extend(zeros(&den)?); }
    let mut bords = Vec::new();
    bords_domaine(&f, x, &mut bords);
    for b in bords { candidats.extend(zeros(&b)?); }

    let points = trier_points(candidats.into_iter().filter_map(|s| {
        let c = s.constante()?;
        (c.im.abs() <= 1e-12 * c.re.abs().max(1.0)).then_some((s, c.re))
    }).collect());

    let valeur = |t: f64| f.evaluer(&|v| (v == &**nom).then_some(t)).filter(|v| v.is_finite());
    let dans = |k: usize| -> bool {
        if k.is_multiple_of(2) {
            return valeur(point_test(&points, k / 2)).is_some_and(|v| rel.verifiee(v));
        }
        let (p, px) = &points[k / 2];
        let s = f.substituer(x, p);
        if s.contient_indef() { return false; }
        let s = calcul::simplifier(&s);
        if s.contient_indef() { return false; }
        if s.est_zero() { return rel.verifiee(0.0); }
        match s.constante() {
            Some(c) if c.im.abs() <= 1e-9 * c.re.abs().max(1.0) && c.re.is_finite() => {
                // Racine approchée : un reste minuscule vaut zéro.
                let v = if p.contient_flottant() && c.re.abs() <= 1e-9 * px.abs().max(1.0) { 0.0 } else { c.re };
                rel.verifiee(v)
            }
            _ => false,
        }
    };
    Ok(Ensemble::construire(&points, &dans))
}

/// La fonction dépend-elle de x par une fonction périodique (ou en escalier) ?
fn periodique(e: &Sym, x: &Sym) -> bool {
    match e {
        Sym::Fn(f, a) if !a.libre_de(x) && matches!(f, sym::Fonc::Sin | sym::Fonc::Cos | sym::Fonc::Tan | sym::Fonc::Plancher | sym::Fonc::Plafond) => true,
        _ => e.operandes().iter().any(|o| periodique(o, x)),
    }
}

/// Expressions dont les zéros bornent le domaine : argument d'un ln, d'une
/// racine paire ; argument ∓ 1 d'un arcsin, arccos, argth ; argument − 1
/// d'un argch.
fn bords_domaine(e: &Sym, x: &Sym, acc: &mut Vec<Sym>) {
    use sym::Fonc;
    match e {
        Sym::Fn(Fonc::Ln, a) if !a.libre_de(x) => acc.push((**a).clone()),
        Sym::Fn(Fonc::Asin | Fonc::Acos | Fonc::Atanh, a) if !a.libre_de(x) => {
            acc.push(sym::moins((**a).clone(), sym::un()));
            acc.push(sym::plus((**a).clone(), sym::un()));
        }
        Sym::Fn(Fonc::Acosh, a) if !a.libre_de(x) => acc.push(sym::moins((**a).clone(), sym::un())),
        Sym::Puiss(b, k) if !b.libre_de(x) => {
            if let Some(sym::Nb::Q(q)) = k.nb() {
                if !q.is_integer() && q.denom() % num_bigint::BigInt::from(2) == num_bigint::BigInt::from(0) {
                    acc.push((**b).clone());
                }
            }
        }
        _ => {}
    }
    for o in e.operandes() { bords_domaine(&o, x, acc); }
}

// ─── Fonctions Fari ──────────────────────────────────────────────────────

type Api = fn(&mut Interpreter, &[Value]) -> FariResult<Value>;

pub(crate) const TABLE: &[(&[&str], Api, Quand)] = &[
    // `intervalle(n)`, `intervalle(a, b[, pas])` restent la plage d'entiers :
    // il faut des crochets en texte ou une borne non entière (∞, π, ½).
    (&["intervalle"], intervalle, Quand::Si(intervalle_maths)),
    (&["intervalle_reel"], intervalle, Quand::Toujours),
    (&["union"], union, Quand::Si(premier_intervalle)),
    (&["intersection"], intersection, Quand::Si(premier_intervalle)),
    (&["complementaire"], complementaire, Quand::Toujours),
];

fn premier_intervalle(a: &[Value]) -> bool { matches!(a.first(), Some(Value::Intervalle(_))) }

fn intervalle_maths(a: &[Value]) -> bool {
    matches!(a.get(2), Some(Value::Str(_)))
        || a.iter().take(2).any(|v| match v {
            Value::Float(f) => f.is_infinite(),
            autre => crate::maths::nouveau_type(autre),
        })
}

fn err(m: impl Into<String>) -> FariError { FariError::new(m) }

pub fn valeur(e: Ensemble) -> Value { Value::Intervalle(Arc::new(e)) }

fn ensemble(a: &[Value], i: usize, quoi: &str) -> FariResult<Arc<Ensemble>> {
    match a.get(i) {
        Some(Value::Intervalle(e)) => Ok(e.clone()),
        Some(v) => Err(err(format!("{quoi} : intervalle attendu, reçu {}.", v.type_name()))),
        None => Err(err(format!("{quoi} : intervalle manquant."))),
    }
}

/// Borne d'intervalle : nombre, constante exacte, ou ±∞.
fn borne(v: &Value, quoi: &str) -> FariResult<Option<(Sym, f64)>> {
    let x = reel(v).ok_or_else(|| err(format!("intervalle : {quoi} doit être un nombre réel ou ∞.")))?;
    if x.is_infinite() { return Ok(None); }
    let s = sym::depuis_valeur(v).unwrap_or_else(|| sym::nf(x));
    Ok(Some((s, x)))
}

/// `intervalle(a, b, "][")` : crochets comme en maths (`"[]"`, `"[["`,
/// `"]]"`, `"]["`) ; `intervalle_reel(a, b)` : [a ; b].
fn intervalle(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (va, vb) = match (a.first(), a.get(1)) {
        (Some(x), Some(y)) => (x, y),
        _ => return Err(err("intervalle(a, b, \"[]\") ou intervalle_reel(a, b) attendu.")),
    };
    let crochets = match a.get(2) {
        None => "[]".to_string(),
        Some(Value::Str(s)) => s.replace(' ', ""),
        Some(_) => return Err(err("intervalle(a, b, crochets) : crochets en texte, \"[]\", \"[[\", \"]]\" ou \"][\".")),
    };
    let c: Vec<char> = crochets.chars().collect();
    if c.len() != 2 || !c.iter().all(|c| matches!(c, '[' | ']')) {
        return Err(err("intervalle : crochets \"[]\", \"[[\", \"]]\" ou \"][\" attendus."));
    }
    let (ga, gb) = (c[0] == '[', c[1] == ']');
    let (ba, bb) = (borne(va, "a")?, borne(vb, "b")?);
    if reel(va).is_some_and(|x| x == f64::INFINITY) || reel(vb).is_some_and(|x| x == f64::NEG_INFINITY) {
        return Err(err("intervalle(a, b) : a ≤ b attendu."));
    }
    if let (Some((_, x)), Some((_, y))) = (&ba, &bb) {
        if x > y { return Err(err("intervalle(a, b) : a ≤ b attendu.")); }
        if proches(*x, *y) && !(ga && gb) { return Ok(valeur(Ensemble::vide())); }
    }
    let bas = ba.map(|(s, x)| Borne { val: s, x, incluse: ga });
    let haut = bb.map(|(s, x)| Borne { val: s, x, incluse: gb });
    Ok(valeur(Ensemble(vec![Intervalle { bas, haut }])))
}

fn union(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let mut e = (*ensemble(a, 0, "union")?).clone();
    for i in 1..a.len() { e = e.union(&*ensemble(a, i, "union")?); }
    Ok(valeur(e))
}

fn intersection(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let mut e = (*ensemble(a, 0, "intersection")?).clone();
    for i in 1..a.len() { e = e.intersection(&*ensemble(a, i, "intersection")?); }
    Ok(valeur(e))
}

fn complementaire(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    Ok(valeur(ensemble(a, 0, "complementaire")?.complementaire()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::maths::sym::{carre, n, var, Rel};

    fn sol(rel: Rel, g: Sym, d: Sym) -> String {
        resoudre_inequation(rel, &g, &d, &var("x")).unwrap().to_string()
    }

    #[test]
    fn polynomes() {
        let x = || var("x");
        assert_eq!(sol(Rel::Inf, carre(x()), n(4)), "]-2 ; 2[");
        assert_eq!(sol(Rel::SupEg, carre(x()), n(4)), "]-∞ ; -2] ∪ [2 ; +∞[");
        assert_eq!(sol(Rel::Sup, carre(x()), n(0)), "ℝ ∖ {0}");
        assert_eq!(sol(Rel::SupEg, carre(x()), n(0)), "ℝ");
        assert_eq!(sol(Rel::Inf, carre(x()), n(0)), "∅");
        assert_eq!(sol(Rel::InfEg, carre(x()), n(0)), "{0}");
    }

    #[test]
    fn quotients_et_domaines() {
        let x = || var("x");
        // 1/x > 0 ; ln(x) < 1 ; √(x - 1) ≥ 2.
        assert_eq!(sol(Rel::Sup, sym::divise(n(1), x()), n(0)), "]0 ; +∞[");
        assert_eq!(sol(Rel::Inf, sym::f(sym::Fonc::Ln, x()), n(1)), "]0 ; e[");
        assert_eq!(sol(Rel::SupEg, sym::racine(sym::moins(x(), n(1))), n(2)), "[5 ; +∞[");
    }

    #[test]
    fn operations() {
        let i = |a: i64, b: i64, g: bool, d: bool| Ensemble(vec![Intervalle {
            bas: Some(Borne { val: n(a), x: a as f64, incluse: g }),
            haut: Some(Borne { val: n(b), x: b as f64, incluse: d }),
        }]);
        assert_eq!(i(0, 2, true, false).union(&i(1, 3, true, true)).to_string(), "[0 ; 3]");
        assert_eq!(i(0, 2, true, false).intersection(&i(1, 3, true, true)).to_string(), "[1 ; 2[");
        assert_eq!(i(0, 1, true, true).union(&i(1, 2, false, true)).to_string(), "[0 ; 2]");
        assert_eq!(i(0, 1, true, true).complementaire().to_string(), "]-∞ ; 0[ ∪ ]1 ; +∞[");
        assert!(i(0, 1, false, true).contient_reel(1.0));
        assert!(!i(0, 1, false, true).contient_reel(0.0));
    }
}
