//! Mathématiques de Fari : tour des nombres exacts (entiers sans limite,
//! fractions, complexes), calcul symbolique, algèbre linéaire, analyse
//! numérique, probabilités, courbes.
//!
//! Les fonctions mathématiques passent par [`intercepter`], appelé en tête de
//! `builtins::call` : une fonction de ce module prend la main pour les noms
//! qu'il connaît (toujours, ou seulement quand un argument est d'un type
//! nouveau, pour garder le comportement des anciennes fonctions).

pub mod analyse;
mod api;
mod api_matrices;
mod api_sym;
pub mod courbes;
pub mod entiers;
pub mod fonctions;
pub mod matrice;
pub mod nombre;
pub mod intervalle;
pub mod precision;
pub mod proba;
pub mod sym;

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use crate::ast::{BinOp, Expr, Stmt};
use crate::error::{FariError, FariResult};
use crate::interpreter::Interpreter;
use crate::value::{FariFunc, FariList, Value, Verrou as _};
use sym::Sym;

pub(crate) fn err(msg: impl Into<String>) -> FariError { FariError::new(msg) }

// ─── Opérations ──────────────────────────────────────────────────────────

/// Opération arithmétique quand l'un des opérandes au moins est un nombre de
/// la tour, une expression ou une matrice ; `None` sinon.
pub fn operer(op: &BinOp, a: &Value, b: &Value) -> Option<FariResult<Value>> {
    if matches!(a, Value::Matrice(_)) || matches!(b, Value::Matrice(_)) {
        return matrice::operer(op, a, b);
    }
    if matches!(a, Value::Sym(_)) || matches!(b, Value::Sym(_)) {
        return sym::operer(op, a, b);
    }
    nombre::operer(op, a, b)
}

/// Comme [`operer`], avec une erreur si l'opération n'a pas de sens.
pub fn arith(op: &BinOp, a: &Value, b: &Value) -> FariResult<Value> {
    operer(op, a, b).unwrap_or_else(|| Err(err(format!(
        "Opération '{}' invalide entre {} et {}.", symbole_op(op), a.type_name(), b.type_name()))))
}

pub fn symbole_op(op: &BinOp) -> &'static str {
    match op {
        BinOp::Add => "+", BinOp::Sub => "-", BinOp::Mul => "*", BinOp::Div => "/",
        BinOp::FloorDiv => "//", BinOp::Mod => "%", BinOp::Pow => "**",
        BinOp::Eq => "=", BinOp::Ne => "!=", BinOp::Lt => "<", BinOp::Gt => ">",
        BinOp::Le => "<=", BinOp::Ge => ">=", BinOp::And => "et", BinOp::Or => "ou",
        BinOp::In => "in", BinOp::NotIn => "non in", BinOp::Croix => "×",
    }
}

/// Valeur d'un type apparu avec les maths (grand entier, fraction, complexe,
/// expression, matrice).
pub fn nouveau_type(v: &Value) -> bool {
    matches!(v, Value::Grand(_) | Value::Fraction(_) | Value::Complexe(_) | Value::Sym(_) | Value::Matrice(_))
}

/// `a == b` donne-t-il une équation (une expression à inconnues d'un côté) ?
pub fn equation_possible(a: &Value, b: &Value) -> bool {
    let inconnues = |v: &Value| matches!(v, Value::Sym(s) if !s.variables().is_empty());
    (inconnues(a) || inconnues(b)) && !matches!(a, Value::Str(_) | Value::Null | Value::List(_) | Value::Dict(_))
        && !matches!(b, Value::Str(_) | Value::Null | Value::List(_) | Value::Dict(_))
}

fn contient_nouveau_type(args: &[Value]) -> bool {
    args.iter().any(|a| nouveau_type(a) || match a {
        Value::List(l) => l.0.verrou().iter().any(nouveau_type),
        _ => false,
    })
}

/// Égalité de valeurs mathématiques (`None` si aucune ne l'est).
pub fn egal(a: &Value, b: &Value) -> Option<bool> {
    match (a, b) {
        (Value::Matrice(x), Value::Matrice(y)) => {
            if Arc::ptr_eq(&x.0, &y.0) { return Some(true); }
            let (x, y) = (x.0.verrou().clone(), y.0.verrou().clone());
            Some(matrice::egales(&x, &y))
        }
        (Value::Matrice(_), _) | (_, Value::Matrice(_)) => Some(false),
        (Value::Sym(_), _) | (_, Value::Sym(_)) => {
            let (x, y) = (sym::depuis_valeur(a)?, sym::depuis_valeur(b)?);
            Some(sym::egales(&x, &y))
        }
        _ => nombre::egal(a, b),
    }
}

/// Comparaison `<` de valeurs mathématiques réelles.
pub fn inferieur(a: &Value, b: &Value) -> Option<FariResult<bool>> {
    if matches!(a, Value::Sym(_)) || matches!(b, Value::Sym(_)) {
        let num = |v: &Value| -> Option<f64> {
            match v {
                Value::Sym(s) => s.constante().filter(|c| c.im == 0.0).map(|c| c.re),
                autre => nombre::reel(autre),
            }
        };
        return Some(match (num(a), num(b)) {
            (Some(x), Some(y)) => {
                // Égalité exacte (π < π) : différence nulle après simplification.
                if let Some(true) = egal(a, b) { Ok(false) } else { Ok(x < y) }
            }
            _ => Err(err(format!("Comparaison impossible : {} et {} ne sont pas des nombres réels connus.", a.to_display(), b.to_display()))),
        });
    }
    if matches!(a, Value::Matrice(_)) || matches!(b, Value::Matrice(_)) {
        return Some(Err(err("Les matrices ne se comparent pas avec < ou >.")));
    }
    nombre::comparer(a, b).map(|r| r.map(|o| o == std::cmp::Ordering::Less))
}

// ─── Fonctions passées en argument ───────────────────────────────────────

/// Fonction reçue en argument : fonction Fari, expression (d'une ou
/// plusieurs inconnues) ou nombre (fonction constante).
#[derive(Clone)]
pub enum Fct {
    Valeur(Value),
    Expr(Sym, Vec<Arc<str>>),
}

impl Fct {
    /// `vars` : ordre des inconnues d'une expression (par défaut, ses
    /// variables par ordre alphabétique).
    pub fn depuis(v: &Value, vars: Option<Vec<Arc<str>>>) -> FariResult<Fct> {
        match v {
            Value::Func(_) | Value::Instance(_) => Ok(Fct::Valeur(v.clone())),
            Value::Sym(s) => {
                let s = match &**s { Sym::Egal(g, d) => sym::moins((**g).clone(), (**d).clone()), autre => autre.clone() };
                let vars = vars.unwrap_or_else(|| s.variables());
                Ok(Fct::Expr(s, vars))
            }
            autre if nombre::est_nombre(autre) => Ok(Fct::Expr(sym::depuis_valeur(autre).unwrap_or_else(sym::zero), vars.unwrap_or_default())),
            autre => Err(err(format!("Fonction ou expression attendue, reçu {}.", autre.type_name()))),
        }
    }

    pub fn appeler(&self, interp: &mut Interpreter, args: Vec<Value>) -> FariResult<Value> {
        match self {
            Fct::Valeur(f) => interp.call_value(f.clone(), args, 0),
            Fct::Expr(s, vars) => substituer_ordre(s, vars, &args),
        }
    }

    /// Valeur réelle en `x` (NaN hors du domaine).
    pub fn reel(&self, interp: &mut Interpreter, x: f64) -> FariResult<f64> {
        match self {
            Fct::Expr(s, vars) => {
                let nom = vars.first().cloned();
                Ok(s.evaluer(&|v| (Some(v) == nom.as_deref()).then_some(x)).unwrap_or(f64::NAN))
            }
            Fct::Valeur(f) => {
                let r = interp.call_value(f.clone(), vec![Value::Float(x)], 0)?;
                valeur_reelle(&r)
            }
        }
    }

    /// Valeur réelle en plusieurs variables.
    pub fn reels(&self, interp: &mut Interpreter, xs: &[f64]) -> FariResult<f64> {
        match self {
            Fct::Expr(s, vars) => Ok(s.evaluer(&|v| vars.iter().position(|w| &**w == v).and_then(|i| xs.get(i).copied())).unwrap_or(f64::NAN)),
            Fct::Valeur(f) => {
                let r = interp.call_value(f.clone(), xs.iter().map(|&x| Value::Float(x)).collect(), 0)?;
                valeur_reelle(&r)
            }
        }
    }

    /// Fonction à valeurs vectorielles (systèmes d'équations différentielles).
    pub fn vecteur(&self, interp: &mut Interpreter, args: Vec<Value>) -> FariResult<Vec<f64>> {
        let r = self.appeler(interp, args)?;
        match &r {
            Value::List(_) | Value::Matrice(_) => {
                let elems = elements(&r).unwrap_or_default();
                elems.iter().map(valeur_reelle).collect()
            }
            autre => Ok(vec![valeur_reelle(autre)?]),
        }
    }

    /// Forme symbolique : l'expression, ou la fonction Fari appelée sur des
    /// inconnues (`None` si elle ne s'y prête pas).
    pub fn symbolique(&self, interp: &mut Interpreter, nb_vars: usize) -> Option<(Sym, Vec<Arc<str>>)> {
        match self {
            Fct::Expr(s, vars) => Some((s.clone(), vars.clone())),
            Fct::Valeur(Value::Func(f)) => {
                let noms: Vec<Arc<str>> = f.params.iter().take(nb_vars.max(1)).map(|p| Arc::from(p.as_str())).collect();
                let args = noms.iter().map(|n| Value::Sym(Arc::new(Sym::Var(n.clone())))).collect();
                let r = interp.call_value(Value::Func(f.clone()), args, 0).ok()?;
                let s = sym::depuis_valeur(&r)?;
                Some((s, noms))
            }
            _ => None,
        }
    }
}

/// Nombre réel d'une valeur (expression constante comprise).
pub fn valeur_reelle(v: &Value) -> FariResult<f64> {
    match v {
        Value::Sym(s) => match s.constante() {
            Some(c) if c.im.abs() <= 1e-12 * c.re.abs().max(1.0) => Ok(c.re),
            Some(_) => Ok(f64::NAN),
            None => Err(err(format!("Nombre attendu, reçu l'expression {}.", sym::affichage::afficher(s)))),
        },
        Value::Complexe(c) => Ok(if c.im == 0.0 { c.re } else { f64::NAN }),
        Value::Null => Ok(f64::NAN),
        autre => autre.to_number().ok_or_else(|| err(format!("Nombre attendu, reçu {}.", autre.type_name()))),
    }
}

/// Remplace les inconnues `vars` (dans l'ordre) par `args`.
pub fn substituer_ordre(s: &Sym, vars: &[Arc<str>], args: &[Value]) -> FariResult<Value> {
    if args.len() > vars.len() && !vars.is_empty() {
        return Err(err(format!("Trop de valeurs : l'expression a {} inconnue(s) ({}).", vars.len(), vars.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(", "))));
    }
    let mut r = s.clone();
    for (v, a) in vars.iter().zip(args) {
        let par = sym::depuis_valeur(a).ok_or_else(|| err(format!("Valeur à substituer invalide ({}).", a.type_name())))?;
        r = r.substituer(&Sym::Var(v.clone()), &par);
    }
    if r.contient_indef() { return Err(err("Valeur non définie (division par zéro).")); }
    Ok(sym::vers_valeur(r))
}

/// Éléments d'une liste ou d'un vecteur.
pub fn elements(v: &Value) -> Option<Vec<Value>> {
    match v {
        Value::List(l) => Some(l.0.verrou().clone()),
        Value::Matrice(m) => Some(m.0.verrou().d.clone()),
        _ => None,
    }
}

pub fn liste(v: Vec<Value>) -> Value { Value::List(FariList(Arc::new(Mutex::new(v)))) }

// ─── Valeur appelable : expression ───────────────────────────────────────

/// `f(2)` quand `f` est une expression : substitution de ses inconnues
/// (ordre alphabétique) ; `f({"x": 2})` : par nom.
pub fn appeler_expression(s: &Sym, args: Vec<Value>) -> FariResult<Value> {
    if let [Value::Dict(d)] = args.as_slice() {
        let d = d.0.verrou().clone();
        let mut r = s.clone();
        for (k, v) in d {
            let par = sym::depuis_valeur(&v).ok_or_else(|| err(format!("Valeur à substituer invalide pour {k}.")))?;
            r = r.substituer(&sym::var(&k), &par);
        }
        if r.contient_indef() { return Err(err("Valeur non définie (division par zéro).")); }
        return Ok(sym::vers_valeur(r));
    }
    let (s, vars) = match s {
        Sym::Egal(g, d) => (Sym::Egal(g.clone(), d.clone()), s.variables()),
        autre => (autre.clone(), autre.variables()),
    };
    substituer_ordre(&s, &vars, &args)
}

// ─── Fonctions prédéfinies comme valeurs ─────────────────────────────────

/// Fonctions d'une variable utilisables comme valeurs (`tracer(sin, 0, π)`).
pub fn fonction_valeur(nom: &str) -> Option<Value> {
    const UNAIRES: &[&str] = &[
        "sin", "cos", "tan", "asin", "acos", "atan", "arcsin", "arccos", "arctan",
        "sinh", "cosh", "tanh", "asinh", "acosh", "atanh", "exp", "ln", "log", "log2", "log10",
        "racine", "sqrt", "abs", "absolu", "signe", "plancher", "plafond", "cot", "sec", "csc",
        "gamma", "lgamma", "erf", "erfc", "zeta", "factorielle", "cbrt", "racine_cubique",
        "sinus", "cosinus", "tangente",
    ];
    if !UNAIRES.contains(&nom) { return None; }
    static CACHE: OnceLock<Mutex<HashMap<String, Value>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let mut c = cache.verrou();
    Some(c.entry(nom.to_string()).or_insert_with(|| {
        Value::Func(Arc::new(FariFunc {
            name: nom.to_string(),
            params: vec!["x".to_string()],
            param_types: vec![None],
            defaults: Default::default(),
            body: vec![Stmt::Return {
                value: Some(Expr::Call { name: nom.to_string(), args: vec![Expr::Ident("x".to_string())], line: 0 }),
                line: 0,
            }],
            captured: Default::default(),
            ret_type: None,
            module: None,
        }))
    }).clone())
}

/// Constante mathématique nommée (utilisée quand aucune variable ne porte ce nom).
pub fn constante(nom: &str) -> Option<Value> {
    Some(match nom {
        "π" | "pi" => Value::Sym(Arc::new(sym::pi())),
        "e" => Value::Sym(Arc::new(sym::Sym::Cst(sym::Cst::E))),
        "τ" | "tau" => Value::Sym(Arc::new(sym::fois(sym::n(2), sym::pi()))),
        "φ" | "phi" => sym::vers_valeur(sym::divise(sym::plus(sym::un(), sym::racine(sym::n(5))), sym::n(2))),
        "i" => nombre::complexe(0.0, 1.0),
        "∞" | "infini" => Value::Float(f64::INFINITY),
        _ => return None,
    })
}

// ─── Aiguillage des fonctions ────────────────────────────────────────────

pub(crate) type Api = fn(&mut Interpreter, &[Value]) -> FariResult<Value>;

/// Quand une fonction de ce module prend la main sur un nom existant.
#[derive(Clone, Copy)]
pub(crate) enum Quand {
    Toujours,
    /// Seulement si un argument est d'un type nouveau (fraction, expression…).
    NouveauxTypes,
    Si(fn(&[Value]) -> bool),
}

fn table() -> &'static HashMap<&'static str, (Api, Quand)> {
    static T: OnceLock<HashMap<&'static str, (Api, Quand)>> = OnceLock::new();
    T.get_or_init(|| {
        let mut t = HashMap::new();
        for (noms, f, q) in api::TABLE.iter().chain(api_sym::TABLE).chain(api_matrices::TABLE).chain(courbes::TABLE).chain(intervalle::TABLE) {
            for n in *noms { t.insert(*n, (*f, *q)); }
        }
        t
    })
}

/// Appel d'une fonction mathématique : `None` si ce module ne la prend pas.
pub fn intercepter(interp: &mut Interpreter, nom: &str, args: &[Value], line: usize) -> Option<FariResult<Value>> {
    let (f, quand) = table().get(nom)?;
    let prendre = match quand {
        Quand::Toujours => true,
        Quand::NouveauxTypes => contient_nouveau_type(args),
        Quand::Si(c) => c(args),
    };
    if !prendre { return None; }
    Some(f(interp, args).map_err(|mut e| {
        if e.line.is_none() && line > 0 { e.line = Some(line); }
        if !e.message.contains(nom) && !nom.chars().all(|c| !c.is_alphanumeric()) && e.line == Some(line) && !e.message.starts_with(nom) {
            e.message = format!("{nom} : {}", e.message);
        }
        e
    }))
}

/// Méthode sur une valeur mathématique : `x.f(a, b)` vaut `f(x, a, b)`.
pub fn methode(interp: &mut Interpreter, obj: Value, nom: &str, args: Vec<Value>, line: usize) -> FariResult<Value> {
    let nom_fn = match nom {
        "T" | "transposer" => "transposee",
        "inverser" => "inverse",
        "liste" | "en_liste" | "vers_liste" => "en_liste",
        autre => autre,
    };
    let mut tous = vec![obj.clone()];
    tous.extend(args);
    if let Some((f, _)) = table().get(nom_fn) {
        return f(interp, &tous).map_err(|mut e| { if e.line.is_none() && line > 0 { e.line = Some(line); } e });
    }
    Err(FariError::at(format!("Méthode '.{}()' indisponible sur '{}'.", nom, obj.type_name()), line))
}

/// Noms des fonctions mathématiques (complétion, `noms()` des prédéfinies).
pub fn noms() -> Vec<&'static str> {
    let mut v: Vec<&'static str> = table().keys().copied().filter(|n| n.chars().all(|c| c.is_alphanumeric() || c == '_')).collect();
    v.sort_unstable();
    v
}
