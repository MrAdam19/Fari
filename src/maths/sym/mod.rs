//! Calcul symbolique : expressions avec des inconnues (`x`, `y`…).
//!
//! Une expression est toujours rangée sous une forme canonique, construite
//! par `somme`, `produit`, `puissance` et `fonction` (simplification
//! automatique, à la manière de J. Cohen, *Computer Algebra and Symbolic
//! Computation*) :
//! - sommes et produits aplatis, triés, termes semblables regroupés
//!   (`x + x` → `2x`, `x·x` → `x²`), constantes calculées ;
//! - un coefficient numérique se distribue sur une somme (`-(x + 1)` →
//!   `-x - 1`), pour que `(x + 1) - (x + 1)` donne 0 ;
//! - puissances de nombres exactes (`√8` → `2√2`, `(1/4)^(1/2)` → `1/2`) ;
//! - valeurs remarquables (`sin(π/6)` → `1/2`, `ln(1)` → 0, `exp(ln(x))` → `x`).
//!
//! Les inconnues sont supposées réelles (`√(x²)` → `|x|`).

pub mod affichage;
pub mod poly;
pub mod calcul;
pub mod resoudre;
pub mod integrer;

use std::cmp::Ordering;
use std::sync::Arc;

use num_bigint::BigInt;
use num_integer::Integer;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};

use crate::ast::BinOp;
use crate::error::{FariError, FariResult};
use crate::maths::nombre;
use crate::value::Value;

// ─── Types ────────────────────────────────────────────────────────────────

/// Nombre dans une expression : exact (rationnel) ou approché.
#[derive(Clone, Debug)]
pub enum Nb {
    Q(BigRational),
    F(f64),
}

/// Constantes : π, e, i (unité imaginaire, i² = -1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Cst { Pi, E, I }

/// Fonctions d'une variable.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Fonc {
    Sin, Cos, Tan, Asin, Acos, Atan,
    Sinh, Cosh, Tanh, Asinh, Acosh, Atanh,
    Exp, Ln, Abs, Signe, Plancher, Plafond,
}

/// Relation d'une inéquation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Rel { Inf, InfEg, Sup, SupEg }

impl Rel {
    pub fn depuis(op: &BinOp) -> Option<Rel> {
        match op {
            BinOp::Lt => Some(Rel::Inf),
            BinOp::Le => Some(Rel::InfEg),
            BinOp::Gt => Some(Rel::Sup),
            BinOp::Ge => Some(Rel::SupEg),
            _ => None,
        }
    }
    pub fn symbole(self) -> &'static str {
        match self { Rel::Inf => "<", Rel::InfEg => "≤", Rel::Sup => ">", Rel::SupEg => "≥" }
    }
    pub fn latex(self) -> &'static str {
        match self { Rel::Inf => "<", Rel::InfEg => "\\leq", Rel::Sup => ">", Rel::SupEg => "\\geq" }
    }
    pub fn stricte(self) -> bool { matches!(self, Rel::Inf | Rel::Sup) }
    /// `a R b` est-elle vraie quand a − b vaut `d` ?
    pub fn verifiee(self, d: f64) -> bool {
        match self { Rel::Inf => d < 0.0, Rel::InfEg => d <= 0.0, Rel::Sup => d > 0.0, Rel::SupEg => d >= 0.0 }
    }
}

#[derive(Clone, Debug)]
pub enum Sym {
    Nb(Nb),
    Var(Arc<str>),
    Cst(Cst),
    /// Au moins deux termes, triés.
    Somme(Vec<Sym>),
    /// Au moins deux facteurs, triés, au plus un nombre (en tête).
    Produit(Vec<Sym>),
    Puiss(Box<Sym>, Box<Sym>),
    Fn(Fonc, Box<Sym>),
    /// Équation `gauche = droite` (seulement à la racine).
    Egal(Box<Sym>, Box<Sym>),
    /// Inéquation `gauche < droite`, `≤`, `>`, `≥` (seulement à la racine).
    Ineg(Rel, Box<Sym>, Box<Sym>),
    /// Valeur non définie (`1/0` rencontré en substituant).
    Indef,
}

impl Fonc {
    pub fn nom(self) -> &'static str {
        match self {
            Fonc::Sin => "sin", Fonc::Cos => "cos", Fonc::Tan => "tan",
            Fonc::Asin => "asin", Fonc::Acos => "acos", Fonc::Atan => "atan",
            Fonc::Sinh => "sinh", Fonc::Cosh => "cosh", Fonc::Tanh => "tanh",
            Fonc::Asinh => "asinh", Fonc::Acosh => "acosh", Fonc::Atanh => "atanh",
            Fonc::Exp => "exp", Fonc::Ln => "ln", Fonc::Abs => "abs", Fonc::Signe => "signe",
            Fonc::Plancher => "plancher", Fonc::Plafond => "plafond",
        }
    }

    pub fn depuis_nom(nom: &str) -> Option<Fonc> {
        Some(match nom {
            "sin" | "sinus" => Fonc::Sin,
            "cos" | "cosinus" => Fonc::Cos,
            "tan" | "tangente" => Fonc::Tan,
            "asin" | "arcsin" => Fonc::Asin,
            "acos" | "arccos" => Fonc::Acos,
            "atan" | "arctan" => Fonc::Atan,
            "sinh" | "sh" => Fonc::Sinh,
            "cosh" | "ch" => Fonc::Cosh,
            "tanh" | "th" => Fonc::Tanh,
            "asinh" | "argsh" | "arcsinh" => Fonc::Asinh,
            "acosh" | "argch" | "arccosh" => Fonc::Acosh,
            "atanh" | "argth" | "arctanh" => Fonc::Atanh,
            "exp" => Fonc::Exp,
            "ln" => Fonc::Ln,
            "abs" | "absolu" => Fonc::Abs,
            "signe" => Fonc::Signe,
            "plancher" | "floor" | "partie_entiere" => Fonc::Plancher,
            "plafond" | "ceil" => Fonc::Plafond,
            _ => return None,
        })
    }

    /// Fonction impaire : f(-x) = -f(x).
    fn impaire(self) -> bool {
        matches!(self, Fonc::Sin | Fonc::Tan | Fonc::Asin | Fonc::Atan | Fonc::Sinh
            | Fonc::Tanh | Fonc::Asinh | Fonc::Atanh | Fonc::Signe)
    }

    /// Fonction paire : f(-x) = f(x).
    fn paire(self) -> bool {
        matches!(self, Fonc::Cos | Fonc::Cosh | Fonc::Abs)
    }

    /// Valeur approchée.
    pub fn reel(self, x: f64) -> f64 {
        match self {
            // Les mêmes que les programmes compilés (voir fari_commun::nombres).
            Fonc::Sin => fari_commun::nombres::sin(x),
            Fonc::Cos => fari_commun::nombres::cos(x),
            Fonc::Tan => fari_commun::nombres::tan(x),
            Fonc::Asin => fari_commun::nombres::asin(x),
            Fonc::Acos => fari_commun::nombres::acos(x),
            Fonc::Atan => fari_commun::nombres::atan(x),
            Fonc::Sinh => fari_commun::nombres::sinh(x),
            Fonc::Cosh => fari_commun::nombres::cosh(x),
            Fonc::Tanh => fari_commun::nombres::tanh(x),
            Fonc::Asinh => fari_commun::nombres::asinh(x),
            Fonc::Acosh => fari_commun::nombres::acosh(x),
            Fonc::Atanh => fari_commun::nombres::atanh(x),
            Fonc::Exp => fari_commun::nombres::exp(x),
            Fonc::Ln => fari_commun::nombres::ln(x),
            Fonc::Abs => x.abs(),
            Fonc::Signe => if x > 0.0 { 1.0 } else if x < 0.0 { -1.0 } else { 0.0 },
            Fonc::Plancher => fari_commun::nombres::plancher(x), Fonc::Plafond => fari_commun::nombres::plafond(x),
        }
    }

    /// Valeur complexe (valeur principale).
    pub fn complexe(self, z: num_complex::Complex64) -> num_complex::Complex64 {
        use num_complex::Complex64 as C;
        match self {
            Fonc::Sin => z.sin(), Fonc::Cos => z.cos(), Fonc::Tan => z.tan(),
            Fonc::Asin => z.asin(), Fonc::Acos => z.acos(), Fonc::Atan => z.atan(),
            Fonc::Sinh => z.sinh(), Fonc::Cosh => z.cosh(), Fonc::Tanh => z.tanh(),
            Fonc::Asinh => z.asinh(), Fonc::Acosh => z.acosh(), Fonc::Atanh => z.atanh(),
            Fonc::Exp => z.exp(), Fonc::Ln => z.ln(), Fonc::Abs => C::new(z.norm(), 0.0),
            Fonc::Signe => if z.norm() == 0.0 { C::new(0.0, 0.0) } else { z / z.norm() },
            Fonc::Plancher => C::new(z.re.floor(), z.im.floor()),
            Fonc::Plafond => C::new(z.re.ceil(), z.im.ceil()),
        }
    }
}

// ─── Nombres ─────────────────────────────────────────────────────────────

impl Nb {
    pub fn entier(n: i64) -> Nb { Nb::Q(BigRational::from_integer(BigInt::from(n))) }
    pub fn frac(n: i64, d: i64) -> Nb { Nb::Q(BigRational::new(BigInt::from(n), BigInt::from(d))) }

    pub fn f64(&self) -> f64 {
        match self { Nb::Q(q) => nombre::rationnel_vers_f64(q), Nb::F(f) => *f }
    }
    pub fn est_zero(&self) -> bool {
        match self { Nb::Q(q) => q.is_zero(), Nb::F(f) => *f == 0.0 }
    }
    pub fn est_un(&self) -> bool {
        match self { Nb::Q(q) => q.is_one(), Nb::F(f) => *f == 1.0 }
    }
    pub fn est_negatif(&self) -> bool {
        match self { Nb::Q(q) => q.is_negative(), Nb::F(f) => *f < 0.0 }
    }
    pub fn est_entier(&self) -> bool {
        match self { Nb::Q(q) => q.is_integer(), Nb::F(_) => false }
    }
    pub fn q(&self) -> Option<&BigRational> {
        match self { Nb::Q(q) => Some(q), Nb::F(_) => None }
    }
    pub fn entier_i64(&self) -> Option<i64> {
        match self { Nb::Q(q) if q.is_integer() => q.to_integer().to_i64(), _ => None }
    }
    pub fn oppose(&self) -> Nb {
        match self { Nb::Q(q) => Nb::Q(-q), Nb::F(f) => Nb::F(-f) }
    }
    pub fn plus(&self, o: &Nb) -> Nb {
        match (self, o) { (Nb::Q(a), Nb::Q(b)) => Nb::Q(a + b), _ => Nb::F(self.f64() + o.f64()) }
    }
    pub fn fois(&self, o: &Nb) -> Nb {
        match (self, o) { (Nb::Q(a), Nb::Q(b)) => Nb::Q(a * b), _ => Nb::F(self.f64() * o.f64()) }
    }
    pub fn inverse(&self) -> Option<Nb> {
        if self.est_zero() { return None; }
        Some(match self { Nb::Q(q) => Nb::Q(q.recip()), Nb::F(f) => Nb::F(1.0 / f) })
    }
    #[allow(clippy::should_implement_trait)]
    pub fn cmp(&self, o: &Nb) -> Ordering {
        match (self, o) {
            (Nb::Q(a), Nb::Q(b)) => a.cmp(b),
            _ => self.f64().partial_cmp(&o.f64()).unwrap_or(Ordering::Equal),
        }
    }
    pub fn egal(&self, o: &Nb) -> bool {
        match (self, o) {
            (Nb::Q(a), Nb::Q(b)) => a == b,
            (Nb::F(a), Nb::F(b)) => a == b || (a.is_nan() && b.is_nan()),
            _ => false,
        }
    }
    pub fn abs(&self) -> Nb {
        if self.est_negatif() { self.oppose() } else { self.clone() }
    }
    pub fn vers_valeur(&self) -> Value {
        match self { Nb::Q(q) => nombre::rationnel(q.clone()), Nb::F(f) => Value::Float(*f) }
    }
}

impl PartialEq for Sym {
    fn eq(&self, o: &Sym) -> bool {
        match (self, o) {
            (Sym::Nb(a), Sym::Nb(b)) => a.egal(b),
            (Sym::Var(a), Sym::Var(b)) => a == b,
            (Sym::Cst(a), Sym::Cst(b)) => a == b,
            (Sym::Somme(a), Sym::Somme(b)) | (Sym::Produit(a), Sym::Produit(b)) => a == b,
            (Sym::Puiss(a, b), Sym::Puiss(c, d)) => a == c && b == d,
            (Sym::Fn(f, a), Sym::Fn(g, b)) => f == g && a == b,
            (Sym::Egal(a, b), Sym::Egal(c, d)) => a == c && b == d,
            (Sym::Ineg(r, a, b), Sym::Ineg(s, c, d)) => r == s && a == c && b == d,
            (Sym::Indef, Sym::Indef) => true,
            _ => false,
        }
    }
}

// ─── Constructeurs simples ───────────────────────────────────────────────

pub fn n(i: i64) -> Sym { Sym::Nb(Nb::entier(i)) }
pub fn q(num: i64, den: i64) -> Sym { Sym::Nb(Nb::frac(num, den)) }
pub fn nq(q: BigRational) -> Sym { Sym::Nb(Nb::Q(q)) }
pub fn nf(f: f64) -> Sym { Sym::Nb(Nb::F(f)) }
pub fn var(nom: &str) -> Sym { Sym::Var(Arc::from(nom)) }
pub fn pi() -> Sym { Sym::Cst(Cst::Pi) }
pub fn zero() -> Sym { n(0) }
pub fn un() -> Sym { n(1) }

pub fn plus(a: Sym, b: Sym) -> Sym { somme(vec![a, b]) }
pub fn moins(a: Sym, b: Sym) -> Sym { somme(vec![a, oppose(b)]) }
pub fn fois(a: Sym, b: Sym) -> Sym { produit(vec![a, b]) }
pub fn oppose(a: Sym) -> Sym { produit(vec![n(-1), a]) }
pub fn divise(a: Sym, b: Sym) -> Sym { produit(vec![a, puissance(b, n(-1))]) }
pub fn carre(a: Sym) -> Sym { puissance(a, n(2)) }
pub fn racine(a: Sym) -> Sym { puissance(a, q(1, 2)) }
pub fn f(fonc: Fonc, a: Sym) -> Sym { fonction(fonc, a) }

impl Sym {
    pub fn est_nombre(&self) -> bool { matches!(self, Sym::Nb(_)) }
    pub fn nb(&self) -> Option<&Nb> { if let Sym::Nb(n) = self { Some(n) } else { None } }
    pub fn est_zero(&self) -> bool { matches!(self, Sym::Nb(n) if n.est_zero()) }
    pub fn est_un(&self) -> bool { matches!(self, Sym::Nb(n) if n.est_un()) }
    pub fn est_entier(&self, k: i64) -> bool { matches!(self, Sym::Nb(Nb::Q(q)) if q.is_integer() && q.to_integer() == BigInt::from(k)) }
    pub fn contient_indef(&self) -> bool {
        match self {
            Sym::Indef => true,
            Sym::Somme(v) | Sym::Produit(v) => v.iter().any(Sym::contient_indef),
            Sym::Puiss(a, b) | Sym::Egal(a, b) | Sym::Ineg(_, a, b) => a.contient_indef() || b.contient_indef(),
            Sym::Fn(_, a) => a.contient_indef(),
            Sym::Nb(Nb::F(f)) => !f.is_finite(),
            _ => false,
        }
    }

    /// Vrai si l'expression ne contient pas `x`.
    pub fn libre_de(&self, x: &Sym) -> bool {
        if self == x { return false; }
        match self {
            Sym::Somme(v) | Sym::Produit(v) => v.iter().all(|t| t.libre_de(x)),
            Sym::Puiss(a, b) | Sym::Egal(a, b) | Sym::Ineg(_, a, b) => a.libre_de(x) && b.libre_de(x),
            Sym::Fn(_, a) => a.libre_de(x),
            _ => true,
        }
    }

    /// Inconnues de l'expression, triées par nom.
    pub fn variables(&self) -> Vec<Arc<str>> {
        let mut v = Vec::new();
        self.collecter_variables(&mut v);
        v.sort();
        v.dedup();
        v
    }

    fn collecter_variables(&self, acc: &mut Vec<Arc<str>>) {
        match self {
            Sym::Var(n) => acc.push(n.clone()),
            Sym::Somme(v) | Sym::Produit(v) => v.iter().for_each(|t| t.collecter_variables(acc)),
            Sym::Puiss(a, b) | Sym::Egal(a, b) | Sym::Ineg(_, a, b) => { a.collecter_variables(acc); b.collecter_variables(acc); }
            Sym::Fn(_, a) => a.collecter_variables(acc),
            _ => {}
        }
    }

    /// Opérandes (vide pour un atome).
    pub fn operandes(&self) -> Vec<Sym> {
        match self {
            Sym::Somme(v) | Sym::Produit(v) => v.clone(),
            Sym::Puiss(a, b) | Sym::Egal(a, b) | Sym::Ineg(_, a, b) => vec![(**a).clone(), (**b).clone()],
            Sym::Fn(_, a) => vec![(**a).clone()],
            _ => vec![],
        }
    }

    /// Reconstruit le même genre de nœud avec d'autres opérandes (simplifié).
    pub fn avec(&self, ops: Vec<Sym>) -> Sym {
        match self {
            Sym::Somme(_) => somme(ops),
            Sym::Produit(_) => produit(ops),
            Sym::Puiss(..) => { let mut it = ops.into_iter(); puissance(it.next().unwrap_or_else(zero), it.next().unwrap_or_else(un)) }
            Sym::Egal(..) => { let mut it = ops.into_iter(); Sym::Egal(Box::new(it.next().unwrap_or_else(zero)), Box::new(it.next().unwrap_or_else(zero))) }
            Sym::Ineg(r, ..) => { let mut it = ops.into_iter(); Sym::Ineg(*r, Box::new(it.next().unwrap_or_else(zero)), Box::new(it.next().unwrap_or_else(zero))) }
            Sym::Fn(f, _) => fonction(*f, ops.into_iter().next().unwrap_or_else(zero)),
            autre => autre.clone(),
        }
    }

    /// Applique `f` à chaque opérande et resimplifie.
    pub fn transformer(&self, f: &mut impl FnMut(&Sym) -> Sym) -> Sym {
        match self {
            Sym::Somme(_) | Sym::Produit(_) | Sym::Puiss(..) | Sym::Egal(..) | Sym::Ineg(..) | Sym::Fn(..) => {
                let ops = self.operandes().iter().map(&mut *f).collect();
                self.avec(ops)
            }
            autre => autre.clone(),
        }
    }

    /// Remplace les nombres flottants pour lesquels `f` donne une valeur exacte.
    pub fn transformer_nombres(&self, f: &dyn Fn(f64) -> Option<BigRational>) -> Sym {
        match self {
            Sym::Nb(Nb::F(x)) => match f(*x) { Some(q) => nq(q), None => self.clone() },
            autre => autre.transformer(&mut |o| o.transformer_nombres(f)),
        }
    }

    /// Contient un nombre flottant (valeur approchée).
    pub fn contient_flottant(&self) -> bool {
        match self {
            Sym::Nb(Nb::F(_)) => true,
            Sym::Nb(_) | Sym::Var(_) | Sym::Cst(_) | Sym::Indef => false,
            autre => autre.operandes().iter().any(Sym::contient_flottant),
        }
    }

    /// Remplace `cible` par `par` partout, puis resimplifie.
    pub fn substituer(&self, cible: &Sym, par: &Sym) -> Sym {
        if self == cible { return par.clone(); }
        self.transformer(&mut |o| o.substituer(cible, par))
    }

    /// Taille de l'arbre (pour choisir la forme la plus simple).
    pub fn taille(&self) -> usize {
        match self {
            Sym::Somme(v) | Sym::Produit(v) => 1 + v.iter().map(Sym::taille).sum::<usize>(),
            Sym::Puiss(a, b) | Sym::Egal(a, b) | Sym::Ineg(_, a, b) => 1 + a.taille() + b.taille(),
            Sym::Fn(_, a) => 1 + a.taille(),
            Sym::Nb(Nb::Q(q)) if !q.is_integer() => 2,
            _ => 1,
        }
    }

    /// Coefficient numérique et reste : `3x²y` → (3, x²y).
    pub fn coefficient(&self) -> (Nb, Sym) {
        match self {
            Sym::Nb(n) => (n.clone(), un()),
            Sym::Produit(v) => match v.first() {
                Some(Sym::Nb(c)) => {
                    let reste = if v.len() == 2 { v[1].clone() } else { Sym::Produit(v[1..].to_vec()) };
                    (c.clone(), reste)
                }
                _ => (Nb::entier(1), self.clone()),
            },
            _ => (Nb::entier(1), self.clone()),
        }
    }

    /// Base et exposant : `x³` → (x, 3), `e^x` → (e, x), `y` → (y, 1).
    pub fn base_exposant(&self) -> (Sym, Sym) {
        match self {
            Sym::Puiss(b, e) => ((**b).clone(), (**e).clone()),
            Sym::Fn(Fonc::Exp, a) => (Sym::Cst(Cst::E), (**a).clone()),
            _ => (self.clone(), un()),
        }
    }

    /// Le terme est-il « négatif » à l'affichage (coefficient < 0) ?
    pub fn semble_negatif(&self) -> bool {
        match self {
            Sym::Nb(n) => n.est_negatif(),
            Sym::Produit(v) => matches!(v.first(), Some(Sym::Nb(n)) if n.est_negatif()),
            _ => false,
        }
    }

    /// Valeur approchée (complexe), avec les valeurs données aux inconnues.
    pub fn evaluer_c(&self, vars: &dyn Fn(&str) -> Option<num_complex::Complex64>) -> Option<num_complex::Complex64> {
        use num_complex::Complex64 as C;
        Some(match self {
            Sym::Nb(n) => C::new(n.f64(), 0.0),
            Sym::Var(nom) => vars(nom)?,
            Sym::Cst(Cst::Pi) => C::new(std::f64::consts::PI, 0.0),
            Sym::Cst(Cst::E) => C::new(std::f64::consts::E, 0.0),
            Sym::Cst(Cst::I) => C::new(0.0, 1.0),
            Sym::Somme(v) => v.iter().map(|t| t.evaluer_c(vars)).sum::<Option<C>>()?,
            Sym::Produit(v) => v.iter().map(|t| t.evaluer_c(vars)).product::<Option<C>>()?,
            Sym::Puiss(b, e) => {
                let (bb, ee) = (b.evaluer_c(vars)?, e.evaluer_c(vars)?);
                // Racine réelle d'un négatif pour un dénominateur impair.
                if bb.im == 0.0 && ee.im == 0.0 && bb.re < 0.0 {
                    if let Sym::Nb(Nb::Q(q)) = &**e {
                        if q.denom().is_odd() {
                            let m = (-bb.re).powf(ee.re);
                            return Some(C::new(if q.numer().is_odd() { -m } else { m }, 0.0));
                        }
                    }
                }
                if ee.im == 0.0 && ee.re.fract() == 0.0 && ee.re.abs() < 64.0 {
                    bb.powi(ee.re as i32)
                } else if bb.im == 0.0 && ee.im == 0.0 && bb.re >= 0.0 {
                    C::new(bb.re.powf(ee.re), 0.0)
                } else {
                    bb.powc(ee)
                }
            }
            Sym::Fn(f, a) => {
                let z = a.evaluer_c(vars)?;
                if z.im == 0.0 && (!matches!(f, Fonc::Ln | Fonc::Asin | Fonc::Acos | Fonc::Acosh | Fonc::Atanh) || f.reel(z.re).is_finite()) {
                    C::new(f.reel(z.re), 0.0)
                } else {
                    f.complexe(z)
                }
            }
            Sym::Egal(a, b) | Sym::Ineg(_, a, b) => a.evaluer_c(vars)? - b.evaluer_c(vars)?,
            Sym::Indef => return None,
        })
    }

    /// Valeur réelle approchée ; `None` si complexe ou si une inconnue manque.
    pub fn evaluer(&self, vars: &dyn Fn(&str) -> Option<f64>) -> Option<f64> {
        let c = self.evaluer_c(&|n| vars(n).map(|x| num_complex::Complex64::new(x, 0.0)))?;
        if c.im.abs() <= 1e-12 * c.re.abs().max(1.0) { Some(c.re) } else { None }
    }

    /// Valeur numérique si l'expression n'a pas d'inconnue.
    pub fn constante(&self) -> Option<num_complex::Complex64> {
        self.evaluer_c(&|_| None)
    }
}

// ─── Ordre canonique ─────────────────────────────────────────────────────

fn rang_cst(c: Cst) -> &'static str {
    match c { Cst::I => "i", Cst::E => "e", Cst::Pi => "π" }
}

/// Ordre total des expressions (forme canonique des sommes et produits).
pub fn ordre(u: &Sym, v: &Sym) -> Ordering {
    use Sym::*;
    match (u, v) {
        (Nb(a), Nb(b)) => a.cmp(b).then_with(|| matches!(a, self::Nb::F(_)).cmp(&matches!(b, self::Nb::F(_)))),
        (Nb(_), _) => Ordering::Less,
        (_, Nb(_)) => Ordering::Greater,
        (Indef, Indef) => Ordering::Equal,
        (Indef, _) => Ordering::Greater,
        (_, Indef) => Ordering::Less,
        (Cst(a), Cst(b)) => a.cmp(b),
        (Cst(_), Var(_)) => Ordering::Less,
        (Var(_), Cst(_)) => Ordering::Greater,
        (Var(a), Var(b)) => a.cmp(b),
        (Somme(a), Somme(b)) | (Produit(a), Produit(b)) => ordre_listes(a, b),
        (Puiss(b1, e1), Puiss(b2, e2)) => ordre(b1, b2).then_with(|| ordre(e1, e2)),
        (Fn(f, a), Fn(g, b)) => f.nom().cmp(g.nom()).then_with(|| ordre(a, b)),
        (Egal(a, b), Egal(c, d)) => ordre(a, c).then_with(|| ordre(b, d)),
        (Egal(..), _) => Ordering::Greater,
        (_, Egal(..)) => Ordering::Less,
        (Ineg(r, a, b), Ineg(s, c, d)) => r.cmp(s).then_with(|| ordre(a, c)).then_with(|| ordre(b, d)),
        (Ineg(..), _) => Ordering::Greater,
        (_, Ineg(..)) => Ordering::Less,
        (Produit(a), _) => ordre_listes(a, std::slice::from_ref(v)),
        (_, Produit(b)) => ordre_listes(std::slice::from_ref(u), b),
        (Puiss(b, e), _) => ordre(b, v).then_with(|| ordre(e, &un())),
        (_, Puiss(b, e)) => ordre(u, b).then_with(|| ordre(&un(), e)),
        (Somme(a), _) => ordre_listes(a, std::slice::from_ref(v)),
        (_, Somme(b)) => ordre_listes(std::slice::from_ref(u), b),
        (Fn(f, _), Var(s)) => if f.nom() == &**s { Ordering::Greater } else { f.nom().cmp(s) },
        (Var(s), Fn(f, _)) => if f.nom() == &**s { Ordering::Less } else { (**s).cmp(f.nom()) },
        (Fn(f, _), Cst(c)) => f.nom().cmp(rang_cst(*c)),
        (Cst(c), Fn(f, _)) => rang_cst(*c).cmp(f.nom()),
    }
}

/// Comparaison depuis la fin (le terme dominant décide d'abord).
fn ordre_listes(a: &[Sym], b: &[Sym]) -> Ordering {
    for (x, y) in a.iter().rev().zip(b.iter().rev()) {
        let o = ordre(x, y);
        if o != Ordering::Equal { return o; }
    }
    a.len().cmp(&b.len())
}

// ─── Simplification automatique ──────────────────────────────────────────

/// Somme simplifiée.
pub fn somme(termes: Vec<Sym>) -> Sym {
    let mut plats = Vec::with_capacity(termes.len());
    for t in termes {
        match t {
            Sym::Somme(v) => plats.extend(v),
            Sym::Indef => return Sym::Indef,
            t => plats.push(t),
        }
    }
    let mut constante = Nb::entier(0);
    let mut groupes: Vec<(Sym, Nb)> = Vec::new();
    for t in plats {
        match t {
            Sym::Nb(n) => constante = constante.plus(&n),
            t => {
                let (c, reste) = t.coefficient();
                groupes.push((reste, c));
            }
        }
    }
    // Regrouper les termes semblables : tri puis fusion des voisins égaux.
    groupes.sort_by(|a, b| ordre(&a.0, &b.0));
    let mut fusion: Vec<(Sym, Nb)> = Vec::with_capacity(groupes.len());
    for (reste, c) in groupes {
        match fusion.last_mut() {
            Some((r, acc)) if *r == reste => *acc = acc.plus(&c),
            _ => fusion.push((reste, c)),
        }
    }
    let mut resultat: Vec<Sym> = Vec::with_capacity(fusion.len() + 1);
    if !constante.est_zero() || matches!(constante, Nb::F(_)) && fusion.is_empty() {
        resultat.push(Sym::Nb(constante.clone()));
    }
    for (reste, c) in fusion {
        if c.est_zero() { continue; }
        let terme = if c.est_un() { reste } else { produit_brut(c, reste) };
        match terme {
            Sym::Somme(v) => resultat.extend(v),
            t => resultat.push(t),
        }
    }
    // Un réel (flottant) nul en tête n'apporte rien s'il y a d'autres termes.
    if resultat.len() > 1 {
        if let Some(Sym::Nb(c)) = resultat.first() {
            if c.est_zero() { resultat.remove(0); }
        }
    }
    resultat.sort_by(ordre);
    match resultat.len() {
        0 => Sym::Nb(if matches!(constante, Nb::F(_)) { Nb::F(0.0) } else { Nb::entier(0) }),
        1 => resultat.pop().unwrap_or_else(zero),
        _ => Sym::Somme(resultat),
    }
}

/// `c × reste` où `reste` est déjà simplifié et sans coefficient.
fn produit_brut(c: Nb, reste: Sym) -> Sym {
    match reste {
        Sym::Produit(mut v) => { v.insert(0, Sym::Nb(c)); Sym::Produit(v) }
        // Le coefficient se distribue sur une somme.
        Sym::Somme(v) => somme(v.into_iter().map(|t| produit(vec![Sym::Nb(c.clone()), t])).collect()),
        r => Sym::Produit(vec![Sym::Nb(c), r]),
    }
}

/// Produit simplifié.
pub fn produit(facteurs: Vec<Sym>) -> Sym {
    let mut coef = Nb::entier(1);
    let mut courant = facteurs;
    let mut res: Vec<Sym>;
    let mut tour = 0;
    loop {
        tour += 1;
        // Aplatir, multiplier les nombres, regrouper par base.
        let mut bases: Vec<(Sym, Vec<Sym>)> = Vec::new();
        let mut pile = courant;
        while let Some(t) = pile.pop() {
            match t {
                Sym::Produit(v) => pile.extend(v),
                Sym::Nb(nb) => coef = coef.fois(&nb),
                Sym::Indef => return Sym::Indef,
                t => {
                    let (b, e) = t.base_exposant();
                    match bases.iter_mut().find(|(x, _)| *x == b) {
                        Some((_, es)) => es.push(e),
                        None => bases.push((b, vec![e])),
                    }
                }
            }
        }
        if coef.est_zero() {
            return Sym::Nb(if matches!(coef, Nb::F(_)) { Nb::F(0.0) } else { Nb::entier(0) });
        }
        // Recombiner : une puissance peut redonner un nombre (x^0, i²) ou un
        // produit (8^(1/2) = 2·√2), qu'il faut regrouper à nouveau.
        let mut sortie = Vec::with_capacity(bases.len());
        let mut a_refaire = false;
        for (b, es) in bases {
            let e = if es.len() == 1 { es.into_iter().next().unwrap_or_else(un) } else { somme(es) };
            match puissance(b, e) {
                Sym::Nb(nb) => coef = coef.fois(&nb),
                Sym::Produit(v) => { a_refaire = true; sortie.extend(v); }
                Sym::Indef => return Sym::Indef,
                p => sortie.push(p),
            }
        }
        if a_refaire && tour < 4 {
            courant = sortie;
            continue;
        }
        res = Vec::with_capacity(sortie.len());
        for t in sortie {
            match t {
                Sym::Nb(nb) => coef = coef.fois(&nb),
                t => res.push(t),
            }
        }
        break;
    }
    if coef.est_zero() {
        return Sym::Nb(if matches!(coef, Nb::F(_)) { Nb::F(0.0) } else { Nb::entier(0) });
    }
    res.sort_by(ordre);
    if res.is_empty() { return Sym::Nb(coef); }
    if coef.est_un() && !matches!(coef, Nb::F(_)) {
        return if res.len() == 1 { res.pop().unwrap_or_else(un) } else { Sym::Produit(res) };
    }
    if res.len() == 1 {
        if let Sym::Somme(_) = res[0] {
            return produit_brut(coef, res.pop().unwrap_or_else(un));
        }
    }
    res.insert(0, Sym::Nb(coef));
    Sym::Produit(res)
}

/// Puissance simplifiée.
pub fn puissance(b: Sym, e: Sym) -> Sym {
    if matches!(b, Sym::Indef) || matches!(e, Sym::Indef) { return Sym::Indef; }
    if e.est_zero() { return un(); }
    if e.est_un() { return b; }
    if b.est_un() && !matches!(b, Sym::Nb(Nb::F(_))) { return un(); }
    if let Sym::Nb(nb) = &b {
        if nb.est_zero() {
            return match &e {
                Sym::Nb(x) if x.est_negatif() => Sym::Indef,
                Sym::Nb(_) => b,
                _ => Sym::Puiss(Box::new(b), Box::new(e)),
            };
        }
    }
    // e^x s'écrit exp(x).
    if let Sym::Cst(Cst::E) = b { return fonction(Fonc::Exp, e); }
    match (&b, &e) {
        (Sym::Nb(x), Sym::Nb(y)) => return puissance_nombres(x, y).unwrap_or_else(|| Sym::Puiss(Box::new(b.clone()), Box::new(e.clone()))),
        // i^n : 1, i, -1, -i.
        (Sym::Cst(Cst::I), Sym::Nb(Nb::Q(k))) if k.is_integer() => {
            let r = k.to_integer().mod_floor(&BigInt::from(4)).to_i64().unwrap_or(0);
            return match r { 0 => un(), 1 => Sym::Cst(Cst::I), 2 => n(-1), _ => produit(vec![n(-1), Sym::Cst(Cst::I)]) };
        }
        // (a^m)^n = a^(m·n) pour n entier ; (x^(2k))^(1/2k) = |x| (x réel).
        (Sym::Puiss(a, m), Sym::Nb(Nb::Q(k))) => {
            if k.is_integer() {
                return puissance((**a).clone(), produit(vec![(**m).clone(), e.clone()]));
            }
            if let Sym::Nb(Nb::Q(mq)) = &**m {
                if mq.is_integer() {
                    let prod = mq * k;
                    if mq.to_integer().is_even() && !a_signe_connu_positif(a) {
                        // (x²)^(1/2) = |x| ; (x⁴)^(1/2) = x² ; (x²)^(3/2) = |x|³
                        let abs_a = fonction(Fonc::Abs, (**a).clone());
                        return puissance(abs_a, nq(prod));
                    }
                    return puissance((**a).clone(), nq(prod));
                }
            }
        }
        // (e^a)^n = e^(a·n)
        (Sym::Fn(Fonc::Exp, a), _) => return fonction(Fonc::Exp, produit(vec![(**a).clone(), e.clone()])),
        // (a·b)^n = a^n · b^n pour n entier ; (c·x)^r = c^r · x^r pour c > 0.
        (Sym::Produit(fs), Sym::Nb(Nb::Q(k))) => {
            if k.is_integer() {
                return produit(fs.iter().map(|f| puissance(f.clone(), e.clone())).collect());
            }
            if let Some(Sym::Nb(c)) = fs.first() {
                if !c.est_negatif() {
                    let reste = if fs.len() == 2 { fs[1].clone() } else { Sym::Produit(fs[1..].to_vec()) };
                    return produit(vec![puissance(Sym::Nb(c.clone()), e.clone()), puissance(reste, e.clone())]);
                }
            }
        }
        // |x|^(2k) = x^(2k)
        (Sym::Fn(Fonc::Abs, a), Sym::Nb(Nb::Q(k))) if k.is_integer() && k.to_integer().is_even() => {
            return puissance((**a).clone(), e.clone());
        }
        _ => {}
    }
    Sym::Puiss(Box::new(b), Box::new(e))
}

/// Expression connue positive (pour les règles de puissances).
fn a_signe_connu_positif(a: &Sym) -> bool {
    match a {
        Sym::Nb(n) => !n.est_negatif(),
        Sym::Cst(Cst::Pi) | Sym::Cst(Cst::E) => true,
        Sym::Fn(Fonc::Exp | Fonc::Abs | Fonc::Cosh, _) => true,
        Sym::Puiss(_, e) => matches!(&**e, Sym::Nb(Nb::Q(q)) if q.is_integer() && q.to_integer().is_even()),
        _ => false,
    }
}

/// `x^y` pour deux nombres : exact si possible.
fn puissance_nombres(x: &Nb, y: &Nb) -> Option<Sym> {
    match (x, y) {
        (Nb::Q(a), Nb::Q(k)) if k.is_integer() => {
            let e = k.to_integer();
            let bits = a.numer().bits().max(a.denom().bits());
            let n = e.abs().to_u64().filter(|n| n.saturating_mul(bits) <= nombre::BITS_MAX)?;
            let p = num_traits::pow::Pow::pow(a, n);
            Some(nq(if e.is_negative() { p.recip() } else { p }))
        }
        (Nb::Q(a), Nb::Q(k)) => Some(puissance_rationnelle(a, k)),
        _ => {
            let (a, b) = (x.f64(), y.f64());
            if a < 0.0 && b.fract() != 0.0 {
                let c = num_complex::Complex64::new(a, 0.0).powf(b);
                return Some(plus(nf(c.re), fois(nf(c.im), Sym::Cst(Cst::I))));
            }
            Some(nf(a.powf(b)))
        }
    }
}

/// `a^(p/q)` exact : extrait les puissances q-ièmes parfaites et rend le
/// dénominateur rationnel (`(1/2)^(1/2)` → `√2/2`).
fn puissance_rationnelle(a: &BigRational, k: &BigRational) -> Sym {
    let (p, qd) = (k.numer().clone(), k.denom().clone());
    let Some(qd_u) = qd.to_u32().filter(|q| *q <= 64) else {
        return Sym::Puiss(Box::new(nq(a.clone())), Box::new(nq(k.clone())));
    };
    // Négatif : i·√|a| pour q = 2 ; racine réelle pour q impair.
    if a.is_negative() {
        let abs = puissance(nq(-a.clone()), nq(k.clone()));
        if qd_u % 2 == 1 {
            return if p.is_odd() { oppose(abs) } else { abs };
        }
        if qd_u == 2 {
            let i_p = puissance(Sym::Cst(Cst::I), Sym::Nb(Nb::Q(BigRational::from_integer(p.clone()))));
            return produit(vec![i_p, abs]);
        }
        return Sym::Puiss(Box::new(nq(a.clone())), Box::new(nq(k.clone())));
    }
    // a^(p/q) = a^m · a^(r/q) avec 0 ≤ r < q.
    let m = p.div_floor(&qd);
    let r = &p - &m * &qd;
    if m.abs().to_u64().is_none_or(|m| m.saturating_mul(a.numer().bits().max(a.denom().bits())) > nombre::BITS_MAX) {
        return Sym::Puiss(Box::new(nq(a.clone())), Box::new(nq(k.clone())));
    }
    let partie_entiere = num_traits::pow::Pow::pow(a, m.abs().to_u64().unwrap_or(0));
    let partie_entiere = if m.is_negative() { partie_entiere.recip() } else { partie_entiere };
    if r.is_zero() { return nq(partie_entiere); }
    let r_u = r.to_u32().unwrap_or(1);
    // (n/d)^(r/q) = (n^r · d^(q−r))^(1/q) / d
    let (num, den) = (a.numer().clone(), a.denom().clone());
    let interieur = num_traits::pow::Pow::pow(&num, r_u) * num_traits::pow::Pow::pow(&den, qd_u - r_u);
    let (sortie, reste) = extraire_puissance(&interieur, qd_u);
    let coef = partie_entiere * BigRational::new(sortie, den);
    if reste.is_one() { return nq(coef); }
    // Réduire l'indice si le reste est une puissance (r == q/g…) : 4^(1/4) → √2.
    let (reste, indice) = reduire_indice(reste, qd_u);
    let racine = Sym::Puiss(Box::new(nq(BigRational::from_integer(reste))), Box::new(q(1, indice as i64)));
    if coef.is_one() { racine } else { Sym::Produit(vec![nq(coef), racine]) }
}

/// `n = s^q · r` avec r sans puissance q-ième (facteurs premiers jusqu'à 10⁴,
/// puis test de puissance parfaite du reste).
pub fn extraire_puissance(n: &BigInt, q: u32) -> (BigInt, BigInt) {
    let mut sortie = BigInt::one();
    let mut reste = n.clone();
    let mut p = 2u32;
    while p < 10_000 && !reste.is_one() {
        let pb = BigInt::from(p);
        let pq = num_traits::pow::Pow::pow(&pb, q);
        while (&reste % &pq).is_zero() {
            reste /= &pq;
            sortie *= &pb;
        }
        if BigInt::from(p) * BigInt::from(p) > reste { break; }
        p += if p == 2 { 1 } else { 2 };
    }
    // Le reste est-il lui-même une puissance q-ième ?
    let r = reste.nth_root(q);
    if num_traits::pow::Pow::pow(&r, q) == reste {
        sortie *= r;
        reste = BigInt::one();
    }
    (sortie, reste)
}

/// `r^(1/q)` où r = s^d : `(s, q/d)` pour le plus grand d divisant q.
fn reduire_indice(r: BigInt, q: u32) -> (BigInt, u32) {
    for d in (2..=q).rev() {
        if !q.is_multiple_of(d) { continue; }
        let s = r.nth_root(d);
        if num_traits::pow::Pow::pow(&s, d) == r { return (s, q / d); }
    }
    (r, q)
}

/// `π·k` : coefficient rationnel k si l'expression est un multiple de π.
fn multiple_de_pi(a: &Sym) -> Option<BigRational> {
    match a {
        Sym::Cst(Cst::Pi) => Some(BigRational::one()),
        Sym::Produit(v) if v.len() == 2 => match (&v[0], &v[1]) {
            (Sym::Nb(Nb::Q(k)), Sym::Cst(Cst::Pi)) => Some(k.clone()),
            _ => None,
        },
        Sym::Nb(Nb::Q(k)) if k.is_zero() => Some(BigRational::zero()),
        _ => None,
    }
}

/// sin(k·π) exact pour k de dénominateur 1, 2, 3, 4, 6, 12.
fn sinus_remarquable(k: &BigRational) -> Option<Sym> {
    // Ramener dans [0, 2) puis utiliser les symétries.
    let deux = BigRational::from_integer(BigInt::from(2));
    let mut k = k.clone() - (k / &deux).floor() * &deux;
    let mut signe = 1;
    if k >= BigRational::one() { k -= BigRational::one(); signe = -signe; }
    if k > BigRational::new(1.into(), 2.into()) { k = BigRational::one() - k; }
    // k dans [0, 1/2]
    let d = k.denom().to_i64()?;
    let num = k.numer().to_i64()?;
    let v = match (num, d) {
        (0, _) => zero(),
        (1, 6) => q(1, 2),
        (1, 4) => divise(racine(n(2)), n(2)),
        (1, 3) => divise(racine(n(3)), n(2)),
        (1, 2) => un(),
        (1, 12) => divise(moins(racine(n(6)), racine(n(2))), n(4)),
        (5, 12) => divise(plus(racine(n(6)), racine(n(2))), n(4)),
        (1, 10) => divise(moins(racine(n(5)), un()), n(4)),
        (3, 10) => divise(plus(racine(n(5)), un()), n(4)),
        _ => return None,
    };
    Some(if signe < 0 { oppose(v) } else { v })
}

/// Fonction simplifiée.
pub fn fonction(fonc: Fonc, a: Sym) -> Sym {
    if matches!(a, Sym::Indef) { return Sym::Indef; }
    // Nombre approché : calcul direct.
    if let Sym::Nb(Nb::F(x)) = a {
        let r = fonc.reel(x);
        if r.is_finite() { return nf(r); }
        if r.is_nan() {
            let c = fonc.complexe(num_complex::Complex64::new(x, 0.0));
            if c.re.is_finite() && c.im.is_finite() {
                return plus(nf(c.re), fois(nf(c.im), Sym::Cst(Cst::I)));
            }
        }
        return Sym::Indef;
    }
    // Symétries : f(-x).
    if a.semble_negatif() && (fonc.impaire() || fonc.paire()) {
        let pos = oppose(a.clone());
        let v = fonction(fonc, pos);
        return if fonc.impaire() { oppose(v) } else { v };
    }
    let ent = |k: i64| a.est_entier(k);
    match fonc {
        Fonc::Sin | Fonc::Cos | Fonc::Tan => {
            if let Some(k) = multiple_de_pi(&a) {
                let s = sinus_remarquable(&k);
                let c = sinus_remarquable(&(k.clone() + BigRational::new(1.into(), 2.into())));
                match fonc {
                    Fonc::Sin => if let Some(s) = s { return s; },
                    Fonc::Cos => if let Some(c) = c { return c; },
                    _ => if let (Some(s), Some(c)) = (s, c) {
                        if c.est_zero() { return Sym::Indef; }
                        return divise(s, c);
                    },
                }
            }
            // sin(asin x) = x…
            if let Sym::Fn(g, x) = &a {
                match (fonc, g) {
                    (Fonc::Sin, Fonc::Asin) | (Fonc::Cos, Fonc::Acos) | (Fonc::Tan, Fonc::Atan) => return (**x).clone(),
                    _ => {}
                }
            }
        }
        Fonc::Asin if ent(0) => return zero(),
        Fonc::Asin if ent(1) => return divise(pi(), n(2)),
        Fonc::Asin if a == q(1, 2) => return divise(pi(), n(6)),
        Fonc::Acos if ent(1) => return zero(),
        Fonc::Acos if ent(0) => return divise(pi(), n(2)),
        Fonc::Acos if ent(-1) => return pi(),
        Fonc::Acos if a == q(1, 2) => return divise(pi(), n(3)),
        Fonc::Acos if a == q(-1, 2) => return produit(vec![q(2, 3), pi()]),
        Fonc::Atan if ent(0) => return zero(),
        Fonc::Atan if ent(1) => return divise(pi(), n(4)),
        Fonc::Sinh | Fonc::Tanh | Fonc::Asinh | Fonc::Atanh if ent(0) => return zero(),
        Fonc::Cosh if ent(0) => return un(),
        Fonc::Acosh if ent(1) => return zero(),
        Fonc::Exp => {
            if ent(0) { return un(); }
            if ent(1) { return Sym::Cst(Cst::E); }
            match &a {
                Sym::Fn(Fonc::Ln, x) => return (**x).clone(),
                // exp(c·ln(x)) = x^c
                Sym::Produit(v) if v.len() == 2 => {
                    if let (Sym::Nb(_), Sym::Fn(Fonc::Ln, x)) = (&v[0], &v[1]) {
                        return puissance((**x).clone(), v[0].clone());
                    }
                }
                _ => {}
            }
            // e^(iπ) = -1, e^(iπ/2) = i : exp(i·kπ) = cos(kπ) + i sin(kπ)
            if let Sym::Produit(v) = &a {
                if v.iter().any(|f| matches!(f, Sym::Cst(Cst::I))) {
                    let sans_i: Vec<Sym> = v.iter().filter(|f| !matches!(f, Sym::Cst(Cst::I))).cloned().collect();
                    let reste = produit(sans_i);
                    if let Some(k) = multiple_de_pi(&reste) {
                        if let (Some(s), Some(c)) = (sinus_remarquable(&k), sinus_remarquable(&(k + BigRational::new(1.into(), 2.into())))) {
                            return plus(c, fois(s, Sym::Cst(Cst::I)));
                        }
                    }
                }
            }
        }
        Fonc::Ln => {
            if ent(1) { return zero(); }
            if ent(0) { return Sym::Indef; }
            match &a {
                Sym::Cst(Cst::E) => return un(),
                Sym::Fn(Fonc::Exp, x) => return (**x).clone(),
                // ln(x^n) = n·ln(x) pour x > 0 connu, ou n impair.
                Sym::Puiss(b, e) if a_signe_connu_positif(b) => {
                    return produit(vec![(**e).clone(), fonction(Fonc::Ln, (**b).clone())]);
                }
                _ => {}
            }
        }
        Fonc::Abs => match &a {
            Sym::Nb(nb) => return Sym::Nb(nb.abs()),
            Sym::Fn(Fonc::Abs, _) => return a,
            x if a_signe_connu_positif(x) => return a,
            Sym::Produit(v) => {
                // |c·x| = |c|·|x|
                if let Some(Sym::Nb(c)) = v.first() {
                    let reste = if v.len() == 2 { v[1].clone() } else { Sym::Produit(v[1..].to_vec()) };
                    return produit(vec![Sym::Nb(c.abs()), fonction(Fonc::Abs, reste)]);
                }
            }
            _ => {}
        },
        Fonc::Signe => if let Sym::Nb(nb) = &a {
            return n(if nb.est_zero() { 0 } else if nb.est_negatif() { -1 } else { 1 });
        },
        Fonc::Plancher | Fonc::Plafond => if let Sym::Nb(Nb::Q(x)) = &a {
            return nq(BigRational::from_integer(if fonc == Fonc::Plancher { x.floor() } else { x.ceil() }.to_integer()));
        },
        _ => {}
    }
    Sym::Fn(fonc, Box::new(a))
}

// ─── Lien avec les valeurs Fari ──────────────────────────────────────────

/// Valeur Fari → expression (nombres compris).
pub fn depuis_valeur(v: &Value) -> Option<Sym> {
    Some(match v {
        Value::Sym(s) => (**s).clone(),
        Value::Int(_) | Value::Grand(_) | Value::Fraction(_) => nq(nombre::exact(v)?),
        Value::Float(f) => nf(*f),
        Value::Bool(b) => n(*b as i64),
        Value::Complexe(c) => {
            let re = if c.re.fract() == 0.0 && c.re.abs() < 1e15 { n(c.re as i64) } else { nf(c.re) };
            let im = if c.im.fract() == 0.0 && c.im.abs() < 1e15 { n(c.im as i64) } else { nf(c.im) };
            plus(re, fois(im, Sym::Cst(Cst::I)))
        }
        _ => return None,
    })
}

/// Expression → valeur Fari : un nombre si elle n'a plus d'inconnue ni de
/// constante, sinon une expression.
pub fn vers_valeur(s: Sym) -> Value {
    match s {
        Sym::Nb(n) => n.vers_valeur(),
        // a + b·i numérique → complexe.
        Sym::Cst(Cst::I) => nombre::complexe(0.0, 1.0),
        // Inéquation sans inconnue (après substitution) : vraie ou fausse.
        Sym::Ineg(r, a, b) if a.variables().is_empty() && b.variables().is_empty() && !a.contient_indef() && !b.contient_indef() => {
            let d = calcul::simplifier(&moins(*a.clone(), *b.clone()));
            let v = if d.est_zero() { Some(0.0) } else { d.constante().filter(|c| c.im == 0.0).map(|c| c.re) };
            match v {
                Some(v) => Value::Bool(r.verifiee(v)),
                None => Value::Sym(Arc::new(Sym::Ineg(r, a, b))),
            }
        }
        s => {
            if let Some((re, im)) = complexe_numerique(&s) {
                return nombre::complexe(re, im);
            }
            // Un calcul approché sans inconnue donne un nombre approché.
            if !matches!(s, Sym::Egal(..) | Sym::Ineg(..)) && s.contient_flottant() && s.variables().is_empty() {
                if let Some(c) = s.constante() {
                    return if c.im == 0.0 { Value::Float(c.re) } else { Value::Complexe(nombre::nettoyer(c)) };
                }
            }
            Value::Sym(Arc::new(s))
        }
    }
}

/// `a + b·i` avec a, b nombres : (a, b).
fn complexe_numerique(s: &Sym) -> Option<(f64, f64)> {
    let partie_i = |t: &Sym| -> Option<f64> {
        match t {
            Sym::Cst(Cst::I) => Some(1.0),
            Sym::Produit(v) if v.len() == 2 => match (&v[0], &v[1]) {
                (Sym::Nb(c), Sym::Cst(Cst::I)) => Some(c.f64()),
                _ => None,
            },
            _ => None,
        }
    };
    match s {
        Sym::Somme(v) if v.len() == 2 => match (&v[0], partie_i(&v[1])) {
            (Sym::Nb(a), Some(b)) => Some((a.f64(), b)),
            _ => None,
        },
        _ => partie_i(s).map(|b| (0.0, b)),
    }
}

/// Opération entre valeurs dont l'une au moins est une expression.
pub fn operer(op: &BinOp, a: &Value, b: &Value) -> Option<FariResult<Value>> {
    if !matches!(a, Value::Sym(_)) && !matches!(b, Value::Sym(_)) { return None; }
    let (x, y) = (depuis_valeur(a)?, depuis_valeur(b)?);
    let indef_avant = x.contient_indef() || y.contient_indef();
    let r = match op {
        BinOp::Add => plus(x, y),
        BinOp::Sub => moins(x, y),
        BinOp::Mul => fois(x, y),
        BinOp::Div => {
            if y.est_zero() { return Some(Err(FariError::new("Division par zéro."))); }
            divise(x, y)
        }
        BinOp::Pow => {
            if x.est_zero() && y.semble_negatif() { return Some(Err(FariError::new("Division par zéro (0 à une puissance négative)."))); }
            puissance(x, y)
        }
        BinOp::Eq => Sym::Egal(Box::new(x), Box::new(y)),
        BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => Sym::Ineg(Rel::depuis(op).unwrap_or(Rel::Inf), Box::new(x), Box::new(y)),
        BinOp::FloorDiv => fonction(Fonc::Plancher, divise(x, y)),
        BinOp::Mod => return Some(Err(FariError::new("« % » ne s'applique pas à une expression."))),
        _ => return None,
    };
    if r.contient_indef() && !indef_avant {
        return Some(Err(FariError::new("Expression non définie (division par zéro).")));
    }
    Some(Ok(vers_valeur(r)))
}

/// Égalité structurelle de deux expressions (après simplification).
pub fn egales(a: &Sym, b: &Sym) -> bool {
    if a == b { return true; }
    let d = calcul::developper(&moins(a.clone(), b.clone()));
    d.est_zero() || calcul::simplifier(&d).est_zero()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn x() -> Sym { var("x") }
    fn y() -> Sym { var("y") }

    #[test]
    fn termes_semblables() {
        assert_eq!(plus(x(), x()), fois(n(2), x()));
        assert_eq!(fois(x(), x()), carre(x()));
        assert_eq!(moins(plus(x(), un()), plus(x(), un())), zero());
        assert_eq!(fois(x(), puissance(x(), n(-1))), un());
    }

    #[test]
    fn racines_exactes() {
        assert_eq!(racine(n(4)), n(2));
        assert_eq!(racine(n(8)), fois(n(2), racine(n(2))));
        assert_eq!(racine(q(1, 4)), q(1, 2));
        assert_eq!(fois(racine(n(2)), racine(n(2))), n(2));
        assert_eq!(puissance(n(-8), q(1, 3)), n(-2));
        assert_eq!(racine(n(-4)), fois(n(2), Sym::Cst(Cst::I)));
        assert_eq!(puissance(n(4), q(1, 4)), racine(n(2)));
    }

    #[test]
    fn valeurs_remarquables() {
        assert_eq!(f(Fonc::Sin, divise(pi(), n(6))), q(1, 2));
        assert_eq!(f(Fonc::Cos, pi()), n(-1));
        assert_eq!(f(Fonc::Sin, pi()), zero());
        assert_eq!(f(Fonc::Cos, divise(pi(), n(4))), divise(racine(n(2)), n(2)));
        assert_eq!(f(Fonc::Exp, f(Fonc::Ln, x())), x());
        assert_eq!(f(Fonc::Ln, Sym::Cst(Cst::E)), un());
        assert_eq!(f(Fonc::Sin, oppose(x())), oppose(f(Fonc::Sin, x())));
        assert_eq!(f(Fonc::Cos, oppose(x())), f(Fonc::Cos, x()));
        assert_eq!(f(Fonc::Exp, produit(vec![Sym::Cst(Cst::I), pi()])), n(-1));
    }

    #[test]
    fn puissances() {
        assert_eq!(puissance(carre(x()), q(1, 2)), f(Fonc::Abs, x()));
        assert_eq!(puissance(fois(x(), y()), n(2)), fois(carre(x()), carre(y())));
        assert_eq!(puissance(Sym::Cst(Cst::I), n(2)), n(-1));
        assert_eq!(fois(f(Fonc::Exp, x()), f(Fonc::Exp, y())), f(Fonc::Exp, plus(x(), y())));
    }

    #[test]
    fn coefficient_distribue() {
        assert_eq!(fois(n(2), plus(x(), un())), plus(fois(n(2), x()), n(2)));
    }
}
