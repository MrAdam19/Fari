//! Fonctions mathématiques exposées aux scripts : nombres, arithmétique,
//! fonctions usuelles et spéciales, analyse numérique, probabilités.

use std::sync::{Arc, Mutex};

use indexmap::IndexMap;
use num_bigint::BigInt;
use num_complex::Complex64;
use num_integer::Integer;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};

use super::sym::{self, Fonc, Sym};
use super::{analyse, entiers, err, fonctions, liste, nombre, proba, Api, Fct, Quand};
use crate::ast::BinOp;
use crate::error::FariResult;
use crate::interpreter::Interpreter;
use crate::value::{FariDict, Value, Verrou as _};

type Entree = (&'static [&'static str], Api, Quand);

pub(super) static TABLE: &[Entree] = &[
    // Nombres
    (&["fraction"], fraction, Quand::Toujours),
    (&["numerateur"], numerateur, Quand::Toujours),
    (&["denominateur"], denominateur, Quand::Toujours),
    (&["exact"], exact, Quand::Toujours),
    (&["approx", "valeur_approchee"], approx, Quand::Toujours),
    (&["complexe"], complexe, Quand::Toujours),
    (&["re", "partie_reelle"], partie_reelle, Quand::Toujours),
    (&["im", "partie_imaginaire"], partie_imaginaire, Quand::Toujours),
    (&["conjugue", "conj"], conjugue, Quand::Toujours),
    (&["arg", "argument"], argument, Quand::Toujours),
    (&["module"], module, Quand::Toujours),
    (&["polaire"], polaire, Quand::Toujours),
    (&["forme_polaire"], forme_polaire, Quand::Toujours),
    (&["complexe_module"], module, Quand::NouveauxTypes),
    (&["complexe_argument"], argument, Quand::NouveauxTypes),
    (&["complexe_conjugue"], conjugue, Quand::NouveauxTypes),
    (&["complexe_reel"], partie_reelle, Quand::NouveauxTypes),
    (&["complexe_imaginaire", "complexe_imag"], partie_imaginaire, Quand::NouveauxTypes),
    (&["est_entier"], est_entier, Quand::Toujours),
    (&["est_nombre"], est_nombre, Quand::Toujours),
    (&["est_rationnel"], est_rationnel, Quand::Toujours),
    (&["est_complexe"], est_complexe, Quand::Toujours),
    (&["entier", "int", "en_nombre"], conv_entier, Quand::Si(conv_entier_si)),
    (&["reel", "float"], conv_reel, Quand::NouveauxTypes),
    // Réel comme avant (puissance(2, 10) = 1024.0) ; exact avec les nouveaux types.
    (&["puissance", "pow"], puissance, Quand::NouveauxTypes),
    (&["somme"], somme_serie, Quand::Si(somme_si)),
    (&["produit"], produit, Quand::Toujours),
    (&["moyenne"], moyenne_exacte, Quand::NouveauxTypes),
    // Arithmétique
    (&["est_premier"], est_premier, Quand::Toujours),
    (&["premier_suivant"], premier_suivant, Quand::Toujours),
    (&["premier_precedent"], premier_precedent, Quand::Toujours),
    (&["premiers"], premiers, Quand::Toujours),
    (&["nieme_premier"], nieme_premier, Quand::Toujours),
    (&["facteurs_premiers", "decomposition"], facteurs_premiers, Quand::Toujours),
    (&["diviseurs"], diviseurs, Quand::Toujours),
    (&["nombre_diviseurs"], nombre_diviseurs, Quand::Toujours),
    (&["somme_diviseurs", "sigma"], somme_diviseurs, Quand::Toujours),
    (&["phi", "euler_phi", "indicatrice_euler"], indicatrice, Quand::Toujours),
    (&["mobius"], mobius, Quand::Toujours),
    (&["pgcd", "gcd"], pgcd, Quand::Toujours),
    (&["ppcm", "lcm"], ppcm, Quand::Toujours),
    (&["bezout"], bezout, Quand::Toujours),
    (&["inverse_modulaire", "inverse_mod"], inverse_modulaire, Quand::Toujours),
    (&["puissance_modulaire", "puissance_mod"], puissance_modulaire, Quand::Toujours),
    (&["restes_chinois"], restes_chinois, Quand::Toujours),
    (&["jacobi", "jacobi_symbol", "legendre"], jacobi, Quand::Toujours),
    (&["ordre_multiplicatif"], ordre_multiplicatif, Quand::Toujours),
    (&["factorielle", "factorielle_math", "!"], factorielle, Quand::Toujours),
    (&["binomial", "combinaisons"], binomial, Quand::Toujours),
    (&["arrangements"], arrangements, Quand::Toujours),
    (&["fibonacci"], fibonacci, Quand::Toujours),
    (&["catalan"], catalan, Quand::Toujours),
    (&["partitions", "nombre_partitions"], partitions, Quand::Toujours),
    (&["stirling", "stirling2"], stirling2, Quand::Toujours),
    (&["bell"], bell, Quand::Toujours),
    (&["racine_entiere", "isqrt"], racine_entiere, Quand::Toujours),
    (&["chiffres"], chiffres, Quand::Toujours),
    (&["est_carre_parfait"], est_carre_parfait, Quand::Toujours),
    (&["valuation"], valuation, Quand::Toujours),
    (&["karatsuba"], karatsuba, Quand::Toujours),
    (&["bernoulli"], bernoulli, Quand::Toujours),
    // Fonctions usuelles
    (&["sin", "sinus"], f_sin, Quand::Toujours),
    (&["cos", "cosinus"], f_cos, Quand::Toujours),
    (&["tan", "tangente"], f_tan, Quand::Toujours),
    (&["asin", "arcsin"], f_asin, Quand::Toujours),
    (&["acos", "arccos"], f_acos, Quand::Toujours),
    (&["atan", "arctan"], f_atan, Quand::Toujours),
    (&["sinh"], f_sinh, Quand::Toujours),
    (&["cosh"], f_cosh, Quand::Toujours),
    (&["tanh"], f_tanh, Quand::Toujours),
    (&["asinh", "argsh"], f_asinh, Quand::Toujours),
    (&["acosh", "argch"], f_acosh, Quand::Toujours),
    (&["atanh", "argth"], f_atanh, Quand::Toujours),
    (&["exp"], f_exp, Quand::Toujours),
    (&["ln"], f_ln, Quand::Toujours),
    (&["log", "logarithme"], f_log, Quand::Toujours),
    (&["log10"], f_log10, Quand::Toujours),
    (&["log2"], f_log2, Quand::Toujours),
    (&["abs", "absolu"], f_abs, Quand::Toujours),
    (&["signe"], f_signe, Quand::Toujours),
    (&["plancher", "floor", "partie_entiere"], f_plancher, Quand::Toujours),
    (&["plafond", "ceil"], f_plafond, Quand::Toujours),
    (&["arrondir", "round"], f_arrondir, Quand::Toujours),
    (&["troncature"], f_troncature, Quand::Toujours),
    (&["partie_fractionnaire"], partie_fractionnaire, Quand::Toujours),
    (&["racine", "sqrt"], f_racine, Quand::Toujours),
    (&["√"], f_racine_exacte, Quand::Toujours),
    (&["cbrt", "racine_cubique", "∛"], f_cbrt, Quand::Toujours),
    (&["∜"], f_racine4, Quand::Toujours),
    (&["racine_n", "racine_nieme"], racine_n, Quand::Toujours),
    (&["cot", "cotan"], f_cot, Quand::Toujours),
    (&["sec"], f_sec, Quand::Toujours),
    (&["csc", "cosec"], f_csc, Quand::Toujours),
    (&["atan2"], atan2, Quand::Toujours),
    (&["hypot"], hypot, Quand::Toujours),
    (&["gamma"], f_gamma, Quand::Toujours),
    (&["lgamma", "ln_gamma"], f_lgamma, Quand::Toujours),
    (&["beta"], f_beta, Quand::Toujours),
    (&["erf"], f_erf, Quand::Toujours),
    (&["erfc"], f_erfc, Quand::Toujours),
    (&["zeta"], f_zeta, Quand::Toujours),
    (&["°"], f_degres_rad, Quand::Toujours),
    (&["radians"], f_degres_rad, Quand::NouveauxTypes),
    (&["degres"], f_rad_degres, Quand::NouveauxTypes),
    // Analyse numérique
    (&["derivee_numerique"], derivee_numerique, Quand::Toujours),
    (&["integrale_numerique"], integrale_numerique, Quand::Toujours),
    (&["resoudre_numerique", "zero"], resoudre_numerique, Quand::Toujours),
    (&["zeros"], zeros, Quand::Toujours),
    (&["newton", "newton_raphson"], newton, Quand::Toujours),
    (&["dichotomie"], dichotomie, Quand::Toujours),
    (&["bisection", "bisection_racine"], dichotomie, Quand::Si(premier_est_fonction)),
    (&["minimiser", "minimum_fonction"], minimiser, Quand::Toujours),
    (&["maximiser", "maximum_fonction"], maximiser, Quand::Toujours),
    (&["edo", "resoudre_edo"], edo, Quand::Toujours),
    (&["suite"], suite, Quand::Toujours),
    (&["spline"], spline, Quand::Toujours),
    (&["regression", "ajustement"], regression, Quand::Toujours),
    (&["regression_lineaire"], regression_lineaire, Quand::Toujours),
    // Probabilités
    (&["normale_densite"], normale_densite, Quand::Toujours),
    (&["normale_repartition"], normale_repartition, Quand::Toujours),
    (&["normale_quantile"], normale_quantile, Quand::Toujours),
    (&["normale_proba"], normale_proba, Quand::Toujours),
    (&["binomiale_proba"], binomiale_proba, Quand::Toujours),
    (&["binomiale_repartition"], binomiale_repartition, Quand::Toujours),
    (&["poisson_proba"], poisson_proba, Quand::Toujours),
    (&["poisson_repartition"], poisson_repartition, Quand::Toujours),
    (&["geometrique_proba"], geometrique_proba, Quand::Toujours),
    (&["geometrique_repartition"], geometrique_repartition, Quand::Toujours),
    (&["hypergeometrique_proba"], hypergeometrique_proba, Quand::Toujours),
    (&["exponentielle_densite"], exponentielle_densite, Quand::Toujours),
    (&["exponentielle_repartition"], exponentielle_repartition, Quand::Toujours),
    (&["uniforme_densite"], uniforme_densite, Quand::Toujours),
    (&["uniforme_repartition"], uniforme_repartition, Quand::Toujours),
    (&["student_densite"], student_densite, Quand::Toujours),
    (&["student_repartition"], student_repartition, Quand::Toujours),
    (&["student_quantile"], student_quantile, Quand::Toujours),
    (&["khi2_densite", "chi2_densite"], khi2_densite, Quand::Toujours),
    (&["khi2_repartition", "chi2_repartition"], khi2_repartition, Quand::Toujours),
    (&["khi2_quantile", "chi2_quantile"], khi2_quantile, Quand::Toujours),
    (&["fisher_densite"], fisher_densite, Quand::Toujours),
    (&["fisher_repartition"], fisher_repartition, Quand::Toujours),
    (&["gamma_densite"], gamma_densite, Quand::Toujours),
    (&["beta_densite"], beta_densite, Quand::Toujours),
    (&["alea_normale"], alea_normale, Quand::Toujours),
    (&["alea_exponentielle"], alea_exponentielle, Quand::Toujours),
    (&["alea_binomiale"], alea_binomiale, Quand::Toujours),
    (&["alea_poisson"], alea_poisson, Quand::Toujours),
    (&["alea_geometrique"], alea_geometrique, Quand::Toujours),
    (&["alea_uniforme"], alea_uniforme, Quand::Toujours),
    (&["esperance"], esperance, Quand::Toujours),
    (&["variance_loi"], variance_loi, Quand::Toujours),
    (&["quantile"], quantile, Quand::Toujours),
];

// ─── Arguments ───────────────────────────────────────────────────────────

pub(super) fn arg<'a>(a: &'a [Value], i: usize, quoi: &str) -> FariResult<&'a Value> {
    a.get(i).ok_or_else(|| err(format!("argument {} manquant ({quoi}).", i + 1)))
}

pub(super) fn reel(a: &[Value], i: usize, quoi: &str) -> FariResult<f64> {
    let v = arg(a, i, quoi)?;
    super::valeur_reelle(v).map_err(|_| err(format!("argument {} : nombre réel attendu ({quoi}), reçu {}.", i + 1, v.type_name())))
}

pub(super) fn reel_ou(a: &[Value], i: usize, defaut: f64) -> FariResult<f64> {
    match a.get(i) {
        None | Some(Value::Null) => Ok(defaut),
        Some(_) => reel(a, i, "nombre"),
    }
}

pub(super) fn grand(a: &[Value], i: usize, quoi: &str) -> FariResult<BigInt> {
    let v = arg(a, i, quoi)?;
    match v {
        Value::Float(f) if f.fract() == 0.0 && f.is_finite() => Ok(BigInt::from(*f as i64)),
        Value::Sym(s) => match s.nb() {
            Some(sym::Nb::Q(q)) if q.is_integer() => Ok(q.to_integer()),
            _ => Err(err(format!("argument {} : entier attendu ({quoi}).", i + 1))),
        },
        _ => nombre::grand(v).filter(|_| !matches!(v, Value::Bool(_))).ok_or_else(|| err(format!("argument {} : entier attendu ({quoi}), reçu {}.", i + 1, v.type_name()))),
    }
}

pub(super) fn petit(a: &[Value], i: usize, quoi: &str) -> FariResult<i64> {
    grand(a, i, quoi)?.to_i64().ok_or_else(|| err(format!("argument {} : entier trop grand ({quoi}).", i + 1)))
}

pub(super) fn naturel(a: &[Value], i: usize, quoi: &str, max: u64) -> FariResult<u64> {
    let n = grand(a, i, quoi)?;
    if n.is_negative() { return Err(err(format!("argument {} : entier positif attendu ({quoi}).", i + 1))); }
    n.to_u64().filter(|n| *n <= max).ok_or_else(|| err(format!("argument {} : entier trop grand ({quoi}, au plus {max}).", i + 1)))
}

pub(super) fn reels_liste(v: &Value, quoi: &str) -> FariResult<Vec<f64>> {
    let e = super::elements(v).ok_or_else(|| err(format!("liste de nombres attendue ({quoi}).")))?;
    e.iter().map(super::valeur_reelle).collect()
}

pub(super) fn options(a: &[Value], i: usize) -> IndexMap<String, Value> {
    match a.get(i) {
        Some(Value::Dict(d)) => d.0.verrou().clone(),
        _ => IndexMap::new(),
    }
}

pub(super) fn dict(paires: Vec<(&str, Value)>) -> Value {
    let m: IndexMap<String, Value> = paires.into_iter().map(|(k, v)| (k.to_string(), v)).collect();
    Value::Dict(FariDict(Arc::new(Mutex::new(m))))
}

fn vg(n: BigInt) -> Value { nombre::entier(n) }

fn premier_est_fonction(a: &[Value]) -> bool {
    matches!(a.first(), Some(Value::Func(_) | Value::Sym(_)))
}

fn conv_entier_si(a: &[Value]) -> bool {
    match a.first() {
        Some(Value::Str(s)) => s.trim().parse::<i64>().is_err() && nombre::lire_entier(s.trim()).is_some(),
        Some(v) => super::nouveau_type(v),
        None => false,
    }
}

// ─── Nombres ─────────────────────────────────────────────────────────────

fn fraction(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let x = arg(a, 0, "fraction(n, d)")?;
    if let Some(d) = a.get(1) {
        let (n, d) = (vers_exact(x)?, vers_exact(d)?);
        if d.is_zero() { return Err(err("dénominateur nul (division par zéro).")); }
        return Ok(nombre::rationnel(n / d));
    }
    match x {
        Value::Str(s) => {
            let s = s.trim();
            if let Some((n, d)) = s.split_once('/') {
                let n = nombre::lire_entier(n.trim()).and_then(|v| nombre::grand(&v)).ok_or_else(|| err(format!("« {s} » n'est pas une fraction.")))?;
                let d = nombre::lire_entier(d.trim()).and_then(|v| nombre::grand(&v)).ok_or_else(|| err(format!("« {s} » n'est pas une fraction.")))?;
                return nombre::fraction(n, d);
            }
            let f: f64 = s.parse().map_err(|_| err(format!("« {s} » n'est pas un nombre.")))?;
            decimal_exact(s).map(nombre::rationnel).ok_or_else(|| err("nombre invalide")).or_else(|_| Ok(nombre::rationnel(nombre::f64_vers_rationnel(f).unwrap_or_default())))
        }
        _ => Ok(nombre::rationnel(vers_exact(x)?)),
    }
}

/// « 0.1 » écrit en décimal → 1/10 exactement.
fn decimal_exact(s: &str) -> Option<BigRational> {
    let s = s.trim();
    let (mant, exp) = match s.find(['e', 'E']) {
        Some(i) => (&s[..i], s[i + 1..].parse::<i32>().ok()?),
        None => (s, 0),
    };
    let (ent, frac) = mant.split_once('.').unwrap_or((mant, ""));
    let chiffres = format!("{ent}{frac}");
    let n: BigInt = chiffres.parse().ok()?;
    let e = exp - frac.len() as i32;
    let p = BigInt::from(10).pow(e.unsigned_abs());
    Some(if e >= 0 { BigRational::from_integer(n * p) } else { BigRational::new(n, p) })
}

/// Valeur exacte d'un nombre (un réel devient la fraction la plus simple
/// qui lui est égale à la précision des flottants).
fn vers_exact(v: &Value) -> FariResult<BigRational> {
    match v {
        Value::Float(f) => {
            if !f.is_finite() { return Err(err("nombre infini ou indéfini.")); }
            Ok(nombre::f64_vers_fraction_simple(*f, 1e-15 * f.abs().max(1e-300)).or_else(|| nombre::f64_vers_rationnel(*f)).unwrap_or_default())
        }
        Value::Sym(s) => match s.nb() {
            Some(sym::Nb::Q(q)) => Ok(q.clone()),
            Some(sym::Nb::F(f)) => vers_exact(&Value::Float(*f)),
            None => Err(err(format!("{} n'est pas un nombre rationnel.", v.to_display()))),
        },
        Value::Str(s) => decimal_exact(s).ok_or_else(|| err(format!("« {s} » n'est pas un nombre."))),
        autre => nombre::exact(autre).ok_or_else(|| err(format!("nombre exact attendu, reçu {}.", autre.type_name()))),
    }
}

fn numerateur(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let v = arg(a, 0, "numerateur(x)")?;
    match v {
        Value::Sym(s) => Ok(sym::vers_valeur(sym::calcul::numer_denom(&sym::calcul::reduire(s)).0)),
        _ => Ok(vg(vers_exact(v)?.numer().clone())),
    }
}

fn denominateur(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let v = arg(a, 0, "denominateur(x)")?;
    match v {
        Value::Sym(s) => Ok(sym::vers_valeur(sym::calcul::numer_denom(&sym::calcul::reduire(s)).1)),
        _ => Ok(vg(vers_exact(v)?.denom().clone())),
    }
}

fn exact(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    fonctions::terme_a_terme(arg(a, 0, "exact(x)")?, &|v| match v {
        Value::Sym(s) => {
            let r = s.transformer_nombres(&|f| nombre::f64_vers_fraction_simple(f, 1e-12 * f.abs().max(1e-300)));
            Ok(sym::vers_valeur(r))
        }
        Value::Complexe(z) => Ok(sym::vers_valeur(sym::resoudre::complexe_sym(*z))),
        Value::Float(f) => {
            // π, e, √2… reconnus ? On s'en tient aux rationnels simples.
            Ok(nombre::rationnel(vers_exact(&Value::Float(*f))?))
        }
        autre => Ok(autre.clone()),
    })
}

/// Valeur approchée (réel ou complexe) d'un nombre, d'une expression sans
/// inconnue, d'une liste ou d'une matrice.
pub(super) fn approx_valeur(v: &Value) -> FariResult<Value> {
    match v {
        Value::Matrice(m) => {
            let mut m = m.0.verrou().clone();
            for c in m.d.iter_mut() { *c = approx_valeur(c)?; }
            Ok(m.en_valeur())
        }
        Value::List(l) => {
            let e = l.0.verrou().clone();
            Ok(liste(e.iter().map(approx_valeur).collect::<FariResult<_>>()?))
        }
        Value::Sym(s) => {
            if let Sym::Egal(..) | Sym::Ineg(..) = &**s {
                return Ok(Value::Sym(Arc::new(s.transformer(&mut approx_sym))));
            }
            match s.constante() {
                Some(c) => Ok(if c.im == 0.0 { Value::Float(c.re) } else { Value::Complexe(nombre::nettoyer(c)) }),
                None => Ok(sym::vers_valeur(approx_sym(s))),
            }
        }
        Value::Int(_) | Value::Grand(_) | Value::Fraction(_) => Ok(Value::Float(nombre::reel(v).unwrap_or(f64::NAN))),
        autre => Ok(autre.clone()),
    }
}

/// Expression avec ses constantes remplacées par des valeurs approchées.
fn approx_sym(s: &Sym) -> Sym {
    if s.variables().is_empty() {
        if let Some(c) = s.constante() {
            return if c.im == 0.0 { sym::nf(c.re) } else { sym::plus(sym::nf(c.re), sym::fois(sym::nf(c.im), Sym::Cst(sym::Cst::I))) };
        }
    }
    match s {
        Sym::Nb(sym::Nb::Q(q)) if !q.is_integer() => sym::nf(nombre::rationnel_vers_f64(q)),
        _ => s.transformer(&mut |e| approx_sym(e)),
    }
}

/// `approx(x)` : valeur réelle (ou complexe) approchée ; `approx(x, n)` :
/// le texte des `n` premiers chiffres significatifs, calculés exactement
/// (`approx(π, 100)`).
fn approx(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let x = arg(a, 0, "approx(x)")?;
    let Some(n) = a.get(1) else { return approx_valeur(x) };
    let n = n.to_int().filter(|n| *n >= 1).ok_or_else(|| err("approx(x, n) : n, nombre de chiffres, entier ≥ 1 attendu."))?;
    if n as usize > super::precision::CHIFFRES_MAX {
        return Err(err(format!("approx(x, n) : au plus {} chiffres.", super::precision::CHIFFRES_MAX)));
    }
    fonctions::terme_a_terme(x, &|v| {
        if let Some(s) = sym::depuis_valeur(v) {
            if let Some(t) = super::precision::chiffres(&s, n as usize) { return Ok(Value::Str(t)); }
        }
        // Inconnues ou fonction hors de portée : valeur approchée ordinaire.
        approx_valeur(v)
    })
}

fn complexe(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let re = arg(a, 0, "complexe(re, im)")?;
    let im = a.get(1).cloned().unwrap_or(Value::Int(0));
    if matches!(re, Value::Sym(_)) || matches!(im, Value::Sym(_)) {
        let (r, i) = (sym::depuis_valeur(re).ok_or_else(|| err("partie réelle invalide"))?, sym::depuis_valeur(&im).ok_or_else(|| err("partie imaginaire invalide"))?);
        return Ok(sym::vers_valeur(sym::plus(r, sym::fois(i, Sym::Cst(sym::Cst::I)))));
    }
    Ok(nombre::complexe(reel(a, 0, "partie réelle")?, super::valeur_reelle(&im)?))
}

/// Parties réelle et imaginaire d'une valeur (exactes pour une expression).
fn parties(v: &Value) -> FariResult<(Value, Value)> {
    match v {
        Value::Complexe(z) => Ok((Value::Float(z.re), Value::Float(z.im))),
        Value::Sym(s) => {
            let e = sym::calcul::developper(s);
            let i = Sym::Cst(sym::Cst::I);
            let im = sym::poly::coefficients(&e, &i).map(|c| c.get(1).cloned().unwrap_or_else(sym::zero));
            match im {
                Some(im) => {
                    let re = sym::calcul::simplifier(&sym::moins(e.clone(), sym::fois(im.clone(), i)));
                    Ok((sym::vers_valeur(re), sym::vers_valeur(im)))
                }
                None => {
                    let c = s.constante().ok_or_else(|| err("expression non numérique"))?;
                    Ok((Value::Float(c.re), Value::Float(c.im)))
                }
            }
        }
        Value::Dict(d) => {
            // Ancien format {re, im}
            let d = d.0.verrou();
            Ok((d.get("re").cloned().unwrap_or(Value::Int(0)), d.get("im").cloned().unwrap_or(Value::Int(0))))
        }
        autre if nombre::est_reel(autre) => Ok((autre.clone(), Value::Int(0))),
        autre => Err(err(format!("nombre attendu, reçu {}.", autre.type_name()))),
    }
}

fn partie_reelle(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    fonctions::terme_a_terme(arg(a, 0, "re(z)")?, &|v| Ok(parties(v)?.0))
}

fn partie_imaginaire(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    fonctions::terme_a_terme(arg(a, 0, "im(z)")?, &|v| Ok(parties(v)?.1))
}

fn conjugue(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    fonctions::terme_a_terme(arg(a, 0, "conjugue(z)")?, &|v| match v {
        Value::Complexe(z) => Ok(Value::Complexe(z.conj())),
        Value::Sym(s) => Ok(sym::vers_valeur(s.substituer(&Sym::Cst(sym::Cst::I), &sym::oppose(Sym::Cst(sym::Cst::I))))),
        autre => Ok(autre.clone()),
    })
}

fn argument(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    fonctions::terme_a_terme(arg(a, 0, "arg(z)")?, &|v| match v {
        Value::Complexe(z) => {
            // Arguments remarquables exacts (multiples de π/4).
            let c = z.arg() / std::f64::consts::FRAC_PI_4;
            if (c - c.round()).abs() < 1e-12 && (z.re.abs() - z.im.abs()).abs() < 1e-12 * z.norm() || z.re == 0.0 || z.im == 0.0 {
                return Ok(sym::vers_valeur(sym::fois(sym::q(c.round() as i64, 4), sym::pi())));
            }
            Ok(Value::Float(z.arg()))
        }
        Value::Sym(s) => {
            let (re, im) = parties(v)?;
            let (re, im) = (sym::depuis_valeur(&re).unwrap_or_else(sym::zero), sym::depuis_valeur(&im).unwrap_or_else(sym::zero));
            if im.est_zero() {
                return match sym::resoudre::positif(&re) {
                    Some(true) => Ok(Value::Int(0)),
                    Some(false) => Ok(Value::Sym(Arc::new(sym::pi()))),
                    None => Err(err(format!("argument de {} : signe inconnu.", sym::affichage::afficher(s)))),
                };
            }
            if re.est_zero() {
                return match sym::resoudre::positif(&im) {
                    Some(true) => Ok(sym::vers_valeur(sym::divise(sym::pi(), sym::n(2)))),
                    Some(false) => Ok(sym::vers_valeur(sym::divise(sym::pi(), sym::n(-2)))),
                    None => Err(err("argument : signe inconnu.")),
                };
            }
            let c = s.constante().ok_or_else(|| err("argument d'une expression non numérique"))?;
            Ok(Value::Float(c.arg()))
        }
        autre => {
            let x = super::valeur_reelle(autre)?;
            Ok(if x < 0.0 { Value::Sym(Arc::new(sym::pi())) } else { Value::Int(0) })
        }
    })
}

fn module(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    fonctions::terme_a_terme(arg(a, 0, "module(z)")?, &|v| match v {
        Value::Sym(_) => {
            let (re, im) = parties(v)?;
            let (re, im) = (sym::depuis_valeur(&re).unwrap_or_else(sym::zero), sym::depuis_valeur(&im).unwrap_or_else(sym::zero));
            if im.est_zero() { return Ok(sym::vers_valeur(sym::fonction(Fonc::Abs, re))); }
            Ok(sym::vers_valeur(sym::calcul::simplifier(&sym::racine(sym::plus(sym::carre(re), sym::carre(im))))))
        }
        Value::Complexe(z) => {
            // Module exact quand les parties sont entières : |3 + 4i| = 5.
            if z.re.fract() == 0.0 && z.im.fract() == 0.0 && z.re.abs() < 1e7 && z.im.abs() < 1e7 {
                let n2 = (z.re * z.re + z.im * z.im) as i64;
                return Ok(sym::vers_valeur(sym::racine(sym::n(n2))));
            }
            Ok(Value::Float(z.norm()))
        }
        Value::Dict(_) => {
            let (re, im) = parties(v)?;
            Ok(Value::Float(super::valeur_reelle(&re)?.hypot(super::valeur_reelle(&im)?)))
        }
        autre => Ok(nombre::absolu(autre).ok_or_else(|| err(format!("nombre attendu, reçu {}.", autre.type_name())))?),
    })
}

fn polaire(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let r = arg(a, 0, "polaire(r, θ)")?;
    let t = arg(a, 1, "polaire(r, θ)")?;
    if matches!(r, Value::Sym(_)) || matches!(t, Value::Sym(_)) {
        let (rs, ts) = (sym::depuis_valeur(r).ok_or_else(|| err("module invalide"))?, sym::depuis_valeur(t).ok_or_else(|| err("angle invalide"))?);
        let z = sym::fois(rs, sym::plus(sym::fonction(Fonc::Cos, ts.clone()), sym::fois(Sym::Cst(sym::Cst::I), sym::fonction(Fonc::Sin, ts))));
        return Ok(sym::vers_valeur(sym::calcul::developper(&z)));
    }
    let (r, t) = (reel(a, 0, "module")?, reel(a, 1, "angle")?);
    Ok(Value::Complexe(nombre::nettoyer(Complex64::from_polar(r, t))))
}

fn forme_polaire(i: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    Ok(liste(vec![module(i, a)?, argument(i, a)?]))
}

fn est_entier(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    Ok(Value::Bool(match a.first() {
        Some(Value::Int(_) | Value::Grand(_)) => true,
        Some(Value::Sym(s)) => matches!(s.nb(), Some(sym::Nb::Q(q)) if q.is_integer()),
        _ => false,
    }))
}

/// Nombre de toute sorte : entier, réel, fraction, complexe, constante
/// exacte (`√2`, `π`) ; pas une expression à inconnues.
fn est_nombre(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    Ok(Value::Bool(match a.first() {
        Some(Value::Sym(s)) => s.variables().is_empty() && !matches!(**s, Sym::Egal(..) | Sym::Ineg(..)),
        Some(v) => nombre::est_nombre(v),
        None => false,
    }))
}

fn est_rationnel(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    Ok(Value::Bool(matches!(a.first(), Some(Value::Int(_) | Value::Grand(_) | Value::Fraction(_)))))
}

fn est_complexe(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    Ok(Value::Bool(matches!(a.first(), Some(Value::Complexe(_)))))
}

fn conv_entier(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let v = arg(a, 0, "entier(x)")?;
    match v {
        Value::Str(s) => nombre::lire_entier(s.trim()).ok_or_else(|| err(format!("« {s} » n'est pas un entier."))),
        Value::Sym(s) => {
            let c = s.constante().ok_or_else(|| err(format!("{} n'est pas un nombre.", sym::affichage::afficher(s))))?;
            // Partie entière exacte si possible (troncature vers 0).
            Ok(nombre::arrondi_entier(&Value::Float(c.re), nombre::Arrondi::Tronque).unwrap_or(Value::Int(0)))
        }
        Value::Complexe(_) => Err(err("un complexe ne se convertit pas en entier.")),
        autre => nombre::arrondi_entier(autre, nombre::Arrondi::Tronque).ok_or_else(|| err("conversion impossible.")),
    }
}

fn conv_reel(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let v = arg(a, 0, "reel(x)")?;
    match v {
        Value::Complexe(z) if z.im == 0.0 => Ok(Value::Float(z.re)),
        Value::Complexe(_) => Err(err("un complexe de partie imaginaire non nulle n'est pas réel.")),
        autre => Ok(Value::Float(super::valeur_reelle(autre)?)),
    }
}

fn puissance(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    super::arith(&BinOp::Pow, arg(a, 0, "puissance(a, b)")?, arg(a, 1, "puissance(a, b)")?)
}

/// `produit(liste)` ou `produit(f, a, b)` / `produit(expr, k, a, b)`.
fn produit(i: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    if premier_est_fonction(a) { return serie(i, a, BinOp::Mul); }
    let items = match a {
        [v @ (Value::List(_) | Value::Matrice(_))] => super::elements(v).unwrap_or_default(),
        _ => a.to_vec(),
    };
    let mut acc = Value::Int(1);
    for v in &items { acc = super::arith(&BinOp::Mul, &acc, v)?; }
    Ok(acc)
}

/// `somme(f, a, b)` (série) ou `somme(v)` d'un vecteur, d'une matrice.
fn somme_si(a: &[Value]) -> bool {
    premier_est_fonction(a) || matches!(a.first(), Some(Value::Matrice(_)))
}

fn somme_serie(i: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    if let [m @ Value::Matrice(_)] = a {
        let mut acc = Value::Int(0);
        for v in &super::elements(m).unwrap_or_default() { acc = super::arith(&BinOp::Add, &acc, v)?; }
        return Ok(acc);
    }
    serie(i, a, BinOp::Add)
}

/// Somme ou produit d'une suite : `somme(f, a, b)` (f fonction) ou
/// `somme(expr, k, a, b)` ; exacte, et sous forme close si `b` est une
/// inconnue ou ∞ quand c'est possible.
fn serie(interp: &mut Interpreter, a: &[Value], op: BinOp) -> FariResult<Value> {
    let nom = if op == BinOp::Add { "somme" } else { "produit" };
    let (expr, k, debut, fin) = match &a[0] {
        Value::Sym(s) if a.len() >= 4 => {
            let k = var_de(&a[1]).ok_or_else(|| err(format!("{nom}(expr, k, a, b) : k doit être une inconnue.")))?;
            ((**s).clone(), k, a[2].clone(), a[3].clone())
        }
        Value::Sym(s) => {
            let vars = s.variables();
            if vars.len() != 1 { return Err(err(format!("{nom}(expr, k, a, b) : préciser l'indice k."))); }
            ((**s).clone(), Sym::Var(vars[0].clone()), arg(a, 1, "début")?.clone(), arg(a, 2, "fin")?.clone())
        }
        f => {
            let fct = Fct::depuis(f, None)?;
            let debut = arg(a, 1, "début")?.clone();
            let fin = arg(a, 2, "fin")?.clone();
            match fct.symbolique(interp, 1) {
                Some((s, vars)) if !vars.is_empty() => (s, Sym::Var(vars[0].clone()), debut, fin),
                _ => {
                    // Fonction non symbolique : sommation numérique terme à terme.
                    let (d, f) = (petit(a, 1, "début")?, petit(a, 2, "fin")?);
                    let mut acc = Value::Int(if op == BinOp::Add { 0 } else { 1 });
                    for k in d..=f {
                        let t = fct.appeler(interp, vec![Value::Int(k)])?;
                        acc = super::arith(&op, &acc, &t)?;
                    }
                    return Ok(acc);
                }
            }
        }
    };
    let infini = |v: &Value| matches!(v, Value::Float(f) if f.is_infinite() && *f > 0.0);
    // Bornes entières : calcul exact terme à terme.
    if let (Some(d), Some(f)) = (entier_de(&debut), entier_de(&fin)) {
        if f - d > 10_000_000 { return Err(err(format!("{nom} : trop de termes."))); }
        let mut acc = sym::n(if op == BinOp::Add { 0 } else { 1 });
        let mut termes = Vec::new();
        for i in d..=f {
            let t = expr.substituer(&k, &sym::n(i));
            if t.contient_indef() { return Err(err(format!("{nom} : terme non défini pour {} = {i}.", sym::affichage::afficher(&k)))); }
            termes.push(t);
            if termes.len() >= 256 {
                let paquet = std::mem::take(&mut termes);
                acc = if op == BinOp::Add { sym::somme(vec![acc, sym::somme(paquet)]) } else { sym::produit(vec![acc, sym::produit(paquet)]) };
            }
        }
        acc = if op == BinOp::Add { sym::somme(vec![acc, sym::somme(termes)]) } else { sym::produit(vec![acc, sym::produit(termes)]) };
        return Ok(sym::vers_valeur(sym::calcul::simplifier(&acc)));
    }
    if op == BinOp::Add {
        let d = sym::depuis_valeur(&debut).ok_or_else(|| err("somme : début invalide"))?;
        if infini(&fin) {
            if let Some(s) = sym::calcul::somme_infinie(&expr, &k, &d) { return Ok(sym::vers_valeur(s)); }
            // Numérique
            let mut f = |x: f64| -> FariResult<f64> { Ok(expr.evaluer(&|v| (Sym::Var(Arc::from(v)) == k).then_some(x)).unwrap_or(f64::NAN)) };
            let d = entier_de(&debut).ok_or_else(|| err("somme infinie : début entier attendu"))?;
            return Ok(Value::Float(somme_numerique(&mut f, d)?));
        }
        let n = sym::depuis_valeur(&fin).ok_or_else(|| err("somme : fin invalide"))?;
        if let Some(s) = sym::calcul::somme_close(&expr, &k, &d, &n) { return Ok(sym::vers_valeur(s)); }
        return Err(err("somme : pas de forme close trouvée pour cette somme."));
    }
    Err(err("produit : bornes entières attendues."))
}

/// Somme numérique d'une série convergente.
fn somme_numerique(f: &mut dyn FnMut(f64) -> FariResult<f64>, debut: i64) -> FariResult<f64> {
    // Sommation de Kahan, arrêt quand les termes deviennent négligeables ; les
    // séries alternées sont accélérées par la moyenne de deux sommes partielles.
    let mut s = 0.0f64;
    let mut c = 0.0f64;
    let mut petits = 0;
    let mut precedent = 0.0;
    for k in debut..debut + 10_000_000 {
        let t = f(k as f64)?;
        if !t.is_finite() { return Err(err(format!("somme : terme non défini pour k = {k}."))); }
        let y = t - c;
        let u = s + y;
        c = (u - s) - y;
        precedent = s;
        s = u;
        if t.abs() <= 1e-17 * s.abs().max(1e-300) { petits += 1; if petits > 20 { return Ok(s); } } else { petits = 0; }
    }
    let _ = precedent;
    Err(err("somme : la série converge trop lentement (ou diverge)."))
}

fn entier_de(v: &Value) -> Option<i64> {
    match v {
        Value::Int(n) => Some(*n),
        Value::Float(f) if f.fract() == 0.0 && f.abs() < 9e15 => Some(*f as i64),
        Value::Sym(s) => s.nb().and_then(sym::Nb::entier_i64),
        _ => None,
    }
}

pub(super) fn var_de(v: &Value) -> Option<Sym> {
    match v {
        Value::Sym(s) if matches!(**s, Sym::Var(_)) => Some((**s).clone()),
        Value::Str(s) if !s.is_empty() => Some(sym::var(s)),
        _ => None,
    }
}

fn moyenne_exacte(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let e = match a {
        [v @ Value::List(_)] => super::elements(v).unwrap_or_default(),
        _ => a.to_vec(),
    };
    if e.is_empty() { return Err(err("liste vide.")); }
    let mut s = Value::Int(0);
    for v in &e { s = super::arith(&BinOp::Add, &s, v)?; }
    let n = Value::Int(e.len() as i64);
    if nombre::est_exact(&s) {
        return Ok(nombre::rationnel(nombre::exact(&s).unwrap_or_default() / nombre::exact(&n).unwrap_or_else(BigRational::one)));
    }
    super::arith(&BinOp::Div, &s, &n)
}

// ─── Arithmétique ────────────────────────────────────────────────────────

fn est_premier(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    Ok(Value::Bool(entiers::est_premier(&grand(a, 0, "est_premier(n)")?)))
}

fn premier_suivant(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    Ok(vg(entiers::premier_suivant(&grand(a, 0, "premier_suivant(n)")?)))
}

fn premier_precedent(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    entiers::premier_precedent(&grand(a, 0, "premier_precedent(n)")?).map(vg).ok_or_else(|| err("aucun nombre premier avant 2."))
}

/// `premiers(n)` : premiers ≤ n ; `premiers(a, b)` : premiers de [a, b].
fn premiers(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (debut, fin) = if a.len() >= 2 { (petit(a, 0, "début")?, petit(a, 1, "fin")?) } else { (2, petit(a, 0, "premiers(n)")?) };
    if fin < 2 || fin < debut { return Ok(liste(vec![])); }
    if fin > 200_000_000 {
        if fin - debut > 10_000_000 { return Err(err("intervalle trop grand.")); }
        let mut r = Vec::new();
        let mut p = entiers::premier_suivant(&BigInt::from(debut - 1));
        while p <= BigInt::from(fin) { r.push(vg(p.clone())); p = entiers::premier_suivant(&p); }
        return Ok(liste(r));
    }
    Ok(liste(entiers::crible(fin as usize).into_iter().filter(|&p| p as i64 >= debut).map(|p| Value::Int(p as i64)).collect()))
}

fn nieme_premier(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let n = naturel(a, 0, "nieme_premier(n)", 50_000_000)?;
    if n == 0 { return Err(err("le premier nombre premier est nieme_premier(1) = 2.")); }
    Ok(Value::Int(entiers::nieme_premier(n as usize) as i64))
}

fn facteurs_premiers(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let n = grand(a, 0, "facteurs_premiers(n)")?;
    if n.is_zero() { return Err(err("0 n'a pas de décomposition en facteurs premiers.")); }
    Ok(liste(entiers::facteurs(&n.abs()).into_iter().map(|(p, k)| liste(vec![vg(p), Value::Int(k as i64)])).collect()))
}

/// `factoriser(360)` → 2³·3²·5 (expression gardée factorisée).
pub(super) fn factoriser_entier(n: &BigInt) -> Value {
    if n.abs() <= BigInt::one() { return vg(n.clone()); }
    let mut facteurs = Vec::new();
    if n.is_negative() { facteurs.push(sym::n(-1)); }
    for (p, k) in entiers::facteurs(&n.abs()) {
        let p = sym::nq(BigRational::from_integer(p));
        facteurs.push(if k == 1 { p } else { Sym::Puiss(Box::new(p), Box::new(sym::n(k as i64))) });
    }
    if facteurs.len() == 1 && !matches!(facteurs[0], Sym::Puiss(..)) { return vg(n.clone()); }
    Value::Sym(Arc::new(Sym::Produit(facteurs)))
}

fn diviseurs(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let n = grand(a, 0, "diviseurs(n)")?;
    if n.is_zero() { return Err(err("0 a une infinité de diviseurs.")); }
    Ok(liste(entiers::diviseurs(&n.abs()).into_iter().map(vg).collect()))
}

fn nombre_diviseurs(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    Ok(vg(entiers::sigma(&grand(a, 0, "nombre_diviseurs(n)")?.abs(), 0)))
}

fn somme_diviseurs(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let k = if a.len() > 1 { naturel(a, 1, "puissance", 1000)? as u32 } else { 1 };
    Ok(vg(entiers::sigma(&grand(a, 0, "somme_diviseurs(n)")?.abs(), k)))
}

fn indicatrice(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let n = grand(a, 0, "phi(n)")?;
    if !n.is_positive() { return Err(err("phi(n) : n ≥ 1 attendu.")); }
    Ok(vg(entiers::phi(&n)))
}

fn mobius(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let n = grand(a, 0, "mobius(n)")?;
    if !n.is_positive() { return Err(err("mobius(n) : n ≥ 1 attendu.")); }
    Ok(Value::Int(entiers::mobius(&n)))
}

fn tous(a: &[Value]) -> Vec<Value> {
    match a {
        [v @ (Value::List(_) | Value::Matrice(_))] => super::elements(v).unwrap_or_default(),
        _ => a.to_vec(),
    }
}

fn pgcd(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let v = tous(a);
    if v.iter().any(|x| matches!(x, Value::Sym(_))) { return super::api_sym::pgcd_polynomes(&v, false); }
    if v.iter().any(|x| matches!(x, Value::Fraction(_))) {
        // pgcd de rationnels : pgcd des numérateurs / ppcm des dénominateurs.
        let qs: Vec<BigRational> = v.iter().map(vers_exact).collect::<FariResult<_>>()?;
        let n = qs.iter().fold(BigInt::zero(), |acc, q| acc.gcd(q.numer()));
        let d = qs.iter().fold(BigInt::one(), |acc, q| acc.lcm(q.denom()));
        return Ok(nombre::rationnel(BigRational::new(n, d)));
    }
    let mut g = BigInt::zero();
    for (i, _) in v.iter().enumerate() { g = g.gcd(&grand(&v, i, "pgcd")?); }
    Ok(vg(g))
}

fn ppcm(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let v = tous(a);
    if v.iter().any(|x| matches!(x, Value::Sym(_))) { return super::api_sym::pgcd_polynomes(&v, true); }
    let mut l = BigInt::one();
    for (i, _) in v.iter().enumerate() {
        let x = grand(&v, i, "ppcm")?;
        if x.is_zero() { return Ok(Value::Int(0)); }
        l = l.lcm(&x);
    }
    Ok(vg(l))
}

fn bezout(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (u, v, d) = entiers::bezout(&grand(a, 0, "bezout(a, b)")?, &grand(a, 1, "bezout(a, b)")?);
    Ok(liste(vec![vg(u), vg(v), vg(d)]))
}

fn inverse_modulaire(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (x, m) = (grand(a, 0, "inverse_modulaire(a, m)")?, grand(a, 1, "inverse_modulaire(a, m)")?);
    entiers::inverse_modulaire(&x, &m).map(vg).ok_or_else(|| err(format!("{x} n'est pas inversible modulo {m}.")))
}

fn puissance_modulaire(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (b, e, m) = (grand(a, 0, "base")?, grand(a, 1, "exposant")?, grand(a, 2, "module")?);
    if m.is_zero() { return Err(err("module nul.")); }
    let r = if e.is_negative() {
        let inv = entiers::inverse_modulaire(&b, &m).ok_or_else(|| err("base non inversible pour un exposant négatif."))?;
        inv.modpow(&(-e), &m.abs())
    } else {
        b.mod_floor(&m.abs()).modpow(&e, &m.abs())
    };
    Ok(vg(r))
}

fn restes_chinois(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let r = super::elements(arg(a, 0, "restes")?).ok_or_else(|| err("liste des restes attendue."))?;
    let m = super::elements(arg(a, 1, "modules")?).ok_or_else(|| err("liste des modules attendue."))?;
    if r.len() != m.len() { return Err(err("autant de restes que de modules attendus.")); }
    let r: Vec<BigInt> = (0..r.len()).map(|i| grand(&r, i, "reste")).collect::<FariResult<_>>()?;
    let m: Vec<BigInt> = (0..m.len()).map(|i| grand(&m, i, "module")).collect::<FariResult<_>>()?;
    let (x, n) = entiers::restes_chinois(&r, &m).ok_or_else(|| err("système de congruences sans solution."))?;
    Ok(liste(vec![vg(x), vg(n)]))
}

fn jacobi(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (x, n) = (grand(a, 0, "a")?, grand(a, 1, "n")?);
    entiers::jacobi(&x, &n).map(Value::Int).ok_or_else(|| err("le symbole de Jacobi demande n impair positif."))
}

fn ordre_multiplicatif(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (x, m) = (grand(a, 0, "a")?, grand(a, 1, "m")?);
    entiers::ordre_multiplicatif(&x, &m).map(vg).ok_or_else(|| err(format!("{x} n'est pas inversible modulo {m}.")))
}

fn factorielle(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    fonctions::factorielle(arg(a, 0, "factorielle(n)")?)
}

fn binomial(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (n, k) = (arg(a, 0, "n")?, arg(a, 1, "k")?);
    if matches!(n, Value::Sym(_)) {
        // C(n, k) symbolique : n(n−1)…(n−k+1)/k!
        let k = naturel(a, 1, "k", 1000)?;
        let ns = sym::depuis_valeur(n).ok_or_else(|| err("n invalide"))?;
        let mut p = sym::un();
        for i in 0..k { p = sym::fois(p, sym::moins(ns.clone(), sym::n(i as i64))); }
        return Ok(sym::vers_valeur(sym::divise(p, sym::nq(BigRational::from_integer(entiers::factorielle(k))))));
    }
    if !nombre::est_entier(n) || !nombre::est_entier(k) {
        let (x, y) = (reel(a, 0, "n")?, reel(a, 1, "k")?);
        return Ok(Value::Float((fonctions::lgamma(x + 1.0) - fonctions::lgamma(y + 1.0) - fonctions::lgamma(x - y + 1.0)).exp()));
    }
    Ok(vg(entiers::binomial(&grand(a, 0, "n")?, &grand(a, 1, "k")?)))
}

fn arrangements(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    Ok(vg(entiers::arrangements(&grand(a, 0, "n")?, &grand(a, 1, "k")?)))
}

fn fibonacci(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let n = petit(a, 0, "fibonacci(n)")?;
    if n.abs() > 100_000_000 { return Err(err("indice trop grand.")); }
    Ok(vg(entiers::fibonacci(n)))
}

fn catalan(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> { Ok(vg(entiers::catalan(naturel(a, 0, "catalan(n)", 1_000_000)?))) }
fn partitions(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> { Ok(vg(entiers::partitions(naturel(a, 0, "partitions(n)", 200_000)? as usize))) }
fn stirling2(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    Ok(vg(entiers::stirling2(naturel(a, 0, "n", 5000)? as usize, naturel(a, 1, "k", 5000)? as usize)))
}
fn bell(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> { Ok(vg(entiers::bell(naturel(a, 0, "bell(n)", 5000)? as usize))) }

fn racine_entiere(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let n = grand(a, 0, "racine_entiere(n)")?;
    let k = if a.len() > 1 { naturel(a, 1, "indice", 1_000_000)? as u32 } else { 2 };
    if k == 0 { return Err(err("indice nul.")); }
    if n.is_negative() && k % 2 == 0 { return Err(err("racine paire d'un nombre négatif.")); }
    Ok(vg(entiers::racine_entiere(&n, k)))
}

fn chiffres(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let n = grand(a, 0, "chiffres(n)")?;
    let base = if a.len() > 1 { naturel(a, 1, "base", 1 << 31)? as u32 } else { 10 };
    if base < 2 { return Err(err("base ≥ 2 attendue.")); }
    Ok(liste(entiers::chiffres(&n.abs(), base).into_iter().map(|c| Value::Int(c as i64)).collect()))
}

fn est_carre_parfait(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let n = grand(a, 0, "est_carre_parfait(n)")?;
    if n.is_negative() { return Ok(Value::Bool(false)); }
    let r = n.sqrt();
    Ok(Value::Bool(&r * &r == n))
}

fn valuation(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (mut n, p) = (grand(a, 0, "n")?, grand(a, 1, "p")?);
    if n.is_zero() { return Ok(Value::Float(f64::INFINITY)); }
    if p <= BigInt::one() { return Err(err("p ≥ 2 attendu.")); }
    let mut k = 0;
    while (&n % &p).is_zero() { n /= &p; k += 1; }
    Ok(Value::Int(k))
}

fn karatsuba(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    Ok(vg(grand(a, 0, "a")? * grand(a, 1, "b")?))
}

fn bernoulli(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    Ok(nombre::rationnel(fonctions::bernoulli(naturel(a, 0, "bernoulli(n)", 3000)? as usize)))
}

// ─── Fonctions usuelles ──────────────────────────────────────────────────

fn un(a: &[Value]) -> FariResult<&Value> { arg(a, 0, "x") }

macro_rules! fonc {
    ($nom:ident, $f:expr) => {
        fn $nom(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> { fonctions::appliquer($f, un(a)?) }
    };
}
fonc!(f_sin, Fonc::Sin);
fonc!(f_cos, Fonc::Cos);
fonc!(f_tan, Fonc::Tan);
fonc!(f_asin, Fonc::Asin);
fonc!(f_acos, Fonc::Acos);
fonc!(f_atan, Fonc::Atan);
fonc!(f_sinh, Fonc::Sinh);
fonc!(f_cosh, Fonc::Cosh);
fonc!(f_tanh, Fonc::Tanh);
fonc!(f_asinh, Fonc::Asinh);
fonc!(f_acosh, Fonc::Acosh);
fonc!(f_atanh, Fonc::Atanh);
fonc!(f_exp, Fonc::Exp);
fonc!(f_abs, Fonc::Abs);
fonc!(f_signe, Fonc::Signe);
fonc!(f_plancher, Fonc::Plancher);
fonc!(f_plafond, Fonc::Plafond);

fn f_ln(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> { fonctions::ln(un(a)?) }
fn f_log(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> { fonctions::logarithme(un(a)?, a.get(1)) }
fn f_log10(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> { fonctions::logarithme(un(a)?, Some(&Value::Int(10))) }
fn f_log2(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> { fonctions::logarithme(un(a)?, Some(&Value::Int(2))) }
fn f_racine(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> { fonctions::racine(un(a)?) }
fn f_racine_exacte(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> { fonctions::racine_valeur(un(a)?) }
fn f_cbrt(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> { fonctions::racine_n(un(a)?, 3) }
fn f_racine4(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> { fonctions::racine_n(un(a)?, 4) }
fn racine_n(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let n = naturel(a, 1, "indice", 1_000_000)? as u32;
    fonctions::racine_n(un(a)?, n)
}

fn f_arrondir(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let n = a.get(1).and_then(|v| v.to_int()).unwrap_or(0);
    fonctions::arrondir(un(a)?, n)
}

fn f_troncature(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    fonctions::terme_a_terme(un(a)?, &|v| match v {
        Value::Sym(_) => Ok(nombre::arrondi_entier(&Value::Float(super::valeur_reelle(v)?), nombre::Arrondi::Tronque).unwrap_or(Value::Null)),
        autre => nombre::arrondi_entier(autre, nombre::Arrondi::Tronque).ok_or_else(|| err("nombre réel attendu.")),
    })
}

fn partie_fractionnaire(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    fonctions::terme_a_terme(un(a)?, &|v| {
        let p = fonctions::appliquer(Fonc::Plancher, v)?;
        super::arith(&BinOp::Sub, v, &p)
    })
}

fn inverse_de(v: &Value, f: Fonc) -> FariResult<Value> {
    let x = fonctions::appliquer(f, v)?;
    fonctions::terme_a_terme(&x, &|x| super::arith(&BinOp::Div, &Value::Int(1), x).or_else(|_| Ok(Value::Float(f64::INFINITY))))
}
fn f_cot(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    if let Value::Sym(s) = un(a)? { return Ok(sym::vers_valeur(sym::divise(sym::fonction(Fonc::Cos, (**s).clone()), sym::fonction(Fonc::Sin, (**s).clone())))); }
    inverse_de(un(a)?, Fonc::Tan)
}
fn f_sec(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> { inverse_de(un(a)?, Fonc::Cos) }
fn f_csc(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> { inverse_de(un(a)?, Fonc::Sin) }

fn atan2(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    Ok(Value::Float(fari_commun::nombres::atan2(reel(a, 0, "y")?, reel(a, 1, "x")?)))
}

fn hypot(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let v = tous(a);
    if v.iter().all(|x| nombre::est_exact(x) || matches!(x, Value::Sym(_))) {
        let mut s = sym::zero();
        for x in &v { s = sym::plus(s, sym::carre(sym::depuis_valeur(x).unwrap_or_else(sym::zero))); }
        return Ok(sym::vers_valeur(sym::racine(s)));
    }
    Ok(Value::Float(v.iter().map(super::valeur_reelle).collect::<FariResult<Vec<f64>>>()?.iter().fold(0.0f64, |acc, x| acc.hypot(*x))))
}

fn f_gamma(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    fonctions::terme_a_terme(un(a)?, &|v| match v {
        Value::Int(_) | Value::Grand(_) => {
            let n: BigInt = nombre::grand(v).unwrap_or_default();
            if !n.is_positive() { return Err(err("Γ n'est pas définie en 0 ni aux entiers négatifs.")); }
            fonctions::factorielle(&vg(n - 1))
        }
        Value::Fraction(q) if q.denom() == &BigInt::from(2) => {
            // Γ(n + 1/2) = (2n)! / (4ⁿ n!) √π
            let n2: BigInt = q.numer() - BigInt::from(1); // 2n
            if n2.is_negative() { return Ok(Value::Float(fonctions::gamma(nombre::rationnel_vers_f64(q)))); }
            let moitie: BigInt = &n2 / BigInt::from(2);
            let n = moitie.to_u64().filter(|n| *n < 100_000).ok_or_else(|| err("argument trop grand"))?;
            let num = entiers::factorielle(2 * n);
            let den = BigInt::from(4).pow(n as u32) * entiers::factorielle(n);
            Ok(sym::vers_valeur(sym::fois(sym::nq(BigRational::new(num, den)), sym::racine(sym::pi()))))
        }
        Value::Complexe(z) => Ok(Value::Complexe(fonctions::gamma_c(*z))),
        autre => Ok(Value::Float(fonctions::gamma(super::valeur_reelle(autre)?))),
    })
}

fn f_lgamma(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> { fonctions::numerique(un(a)?, "lgamma", fonctions::lgamma) }
fn f_erf(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> { fonctions::numerique(un(a)?, "erf", fonctions::erf) }
fn f_erfc(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> { fonctions::numerique(un(a)?, "erfc", fonctions::erfc) }
fn f_beta(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> { Ok(Value::Float(fonctions::beta(reel(a, 0, "a")?, reel(a, 1, "b")?))) }

fn f_zeta(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    fonctions::terme_a_terme(un(a)?, &|v| {
        if let Value::Int(n) = v {
            if *n == 1 { return Err(err("ζ(1) diverge (série harmonique).")); }
            if *n > 0 && n % 2 == 0 && *n <= 200 { return Ok(sym::vers_valeur(fonctions::zeta_pair((*n / 2) as u32))); }
            if *n == 0 { return Ok(nombre::rationnel(BigRational::new((-1).into(), 2.into()))); }
            if *n < 0 && *n >= -200 {
                // ζ(−n) = (−1)ⁿ Bₙ₊₁/(n + 1)
                let m = (-n) as usize;
                let b = fonctions::bernoulli(m + 1);
                let signe = if m.is_multiple_of(2) { 1 } else { -1 };
                return Ok(nombre::rationnel(-b * BigRational::from_integer(BigInt::from(signe)) / BigRational::from_integer(BigInt::from(m + 1)) * BigRational::from_integer(BigInt::from(-1))));
            }
        }
        Ok(Value::Float(fonctions::zeta(super::valeur_reelle(v)?)))
    })
}

fn f_degres_rad(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> { fonctions::degres_vers_radians(un(a)?) }
fn f_rad_degres(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> { fonctions::radians_vers_degres(un(a)?) }

// ─── Analyse numérique ───────────────────────────────────────────────────

/// Fonction d'une variable réelle : fonction Fari, expression, ou équation.
pub(super) fn fonction_reelle(v: &Value) -> FariResult<Fct> {
    let f = Fct::depuis(v, None)?;
    if let Fct::Expr(_, vars) = &f {
        if vars.len() > 1 { return Err(err(format!("fonction d'une variable attendue ; l'expression a les inconnues {}.", vars.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(", ")))); }
    }
    Ok(f)
}

fn derivee_numerique(i: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let f = fonction_reelle(arg(a, 0, "f")?)?;
    let x = reel(a, 1, "x")?;
    let ordre = if a.len() > 2 { naturel(a, 2, "ordre", 4)? as u32 } else { 1 };
    Ok(Value::Float(analyse::derivee(&mut |t| f.reel(i, t), x, ordre.max(1))?))
}

fn integrale_numerique(i: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let f = fonction_reelle(arg(a, 0, "f")?)?;
    let (b0, b1) = (reel(a, 1, "a")?, reel(a, 2, "b")?);
    let tol = options(a, 3).get("tolerance").and_then(|v| v.to_number()).unwrap_or(1e-12);
    Ok(Value::Float(analyse::integrale(&mut |t| f.reel(i, t), b0, b1, tol)?))
}

/// `resoudre_numerique(f, a, b)` (changement de signe) ou `(f, x0)` (Newton).
fn resoudre_numerique(i: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let f = fonction_reelle(arg(a, 0, "f")?)?;
    if a.len() >= 3 && !matches!(a[2], Value::Dict(_)) {
        let (x0, x1) = (reel(a, 1, "a")?, reel(a, 2, "b")?);
        if let Some(r) = analyse::brent_res(&mut |t| f.reel(i, t), x0, x1, 1e-15, 300)? { return Ok(Value::Float(r)); }
        // Pas de changement de signe aux bornes : chercher à l'intérieur.
        let z = analyse::zeros(&mut |t| f.reel(i, t), x0, x1, 400)?;
        return z.first().map(|r| Value::Float(*r)).ok_or_else(|| err(format!("aucun zéro trouvé dans [{}, {}].", nombre::fmt_reel(x0), nombre::fmt_reel(x1))));
    }
    let x0 = reel_ou(a, 1, 0.0)?;
    Ok(Value::Float(analyse::newton(&mut |t| f.reel(i, t), x0, 1e-15, 200)?))
}

/// `zeros(f, a, b)` : zéros d'une fonction ; `zeros(l, c)` : matrice nulle.
pub(super) fn zeros(i: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    if !premier_est_fonction(a) { return super::api_matrices::zeros(i, a); }
    let f = fonction_reelle(arg(a, 0, "f")?)?;
    let (x0, x1) = (reel(a, 1, "a")?, reel(a, 2, "b")?);
    let n = options(a, 3).get("points").and_then(|v| v.to_int()).unwrap_or(1000).clamp(10, 1_000_000) as usize;
    let z = analyse::zeros(&mut |t| f.reel(i, t), x0, x1, n)?;
    Ok(liste(z.into_iter().map(|r| Value::Float(if r.abs() < 1e-14 { 0.0 } else { r })).collect()))
}

fn newton(i: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let f = fonction_reelle(arg(a, 0, "f")?)?;
    let x0 = reel_ou(a, 1, 1.0)?;
    Ok(Value::Float(analyse::newton(&mut |t| f.reel(i, t), x0, 1e-15, 200)?))
}

fn dichotomie(i: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let f = fonction_reelle(arg(a, 0, "f")?)?;
    let (x0, x1) = (reel(a, 1, "a")?, reel(a, 2, "b")?);
    let tol = reel_ou(a, 3, 1e-15)?;
    analyse::brent_res(&mut |t| f.reel(i, t), x0, x1, tol, 500)?
        .map(Value::Float)
        .ok_or_else(|| err("f(a) et f(b) doivent être de signes contraires."))
}

fn extremum(interp: &mut Interpreter, a: &[Value], signe: f64) -> FariResult<Value> {
    let f = Fct::depuis(arg(a, 0, "f")?, None)?;
    match (a.get(1), a.get(2)) {
        (Some(Value::List(_) | Value::Matrice(_)), _) => {
            let x0 = reels_liste(&a[1], "point de départ")?;
            let (x, v) = analyse::nelder_mead(&mut |p| Ok(signe * f.reels(interp, p)?), &x0, 1e-14, 20_000)?;
            Ok(dict(vec![("x", liste(x.into_iter().map(Value::Float).collect())), ("valeur", Value::Float(signe * v))]))
        }
        (Some(_), Some(_)) => {
            let (x0, x1) = (reel(a, 1, "a")?, reel(a, 2, "b")?);
            let (x, v) = analyse::minimum(&mut |t| Ok(signe * f.reel(interp, t)?), x0, x1)?;
            Ok(dict(vec![("x", Value::Float(x)), ("valeur", Value::Float(signe * v))]))
        }
        _ => Err(err("minimiser(f, a, b) sur un intervalle, ou minimiser(f, [x0, y0, …]) depuis un point.")),
    }
}

fn minimiser(i: &mut Interpreter, a: &[Value]) -> FariResult<Value> { extremum(i, a, 1.0) }
fn maximiser(i: &mut Interpreter, a: &[Value]) -> FariResult<Value> { extremum(i, a, -1.0) }

/// `edo(f, t0, y0, t1, options)` : y' = f(t, y), y réel ou vecteur.
/// Renvoie `{"t": [...], "y": [...]}` ; option `"points"` pour des instants régulièrement espacés.
fn edo(interp: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let f = Fct::depuis(arg(a, 0, "f(t, y)")?, None)?;
    let t0 = reel(a, 1, "t0")?;
    let y0v = arg(a, 2, "y0")?;
    let vectoriel = matches!(y0v, Value::List(_) | Value::Matrice(_));
    let y0 = if vectoriel { reels_liste(y0v, "y0")? } else { vec![reel(a, 2, "y0")?] };
    let t1 = reel(a, 3, "t1")?;
    let o = options(a, 4);
    let tol = o.get("tolerance").and_then(|v| v.to_number()).unwrap_or(1e-9);
    let points = o.get("points").and_then(|v| v.to_int());
    let pas_max = points.map(|p| (t1 - t0).abs() / p.max(1) as f64);
    let (ts, ys) = analyse::dormand_prince(&mut |t, y| {
        let yv = if vectoriel { liste(y.iter().map(|v| Value::Float(*v)).collect()) } else { Value::Float(y[0]) };
        f.vecteur(interp, vec![Value::Float(t), yv])
    }, t0, &y0, t1, tol, pas_max)?;
    // Rééchantillonnage régulier (interpolation linéaire sur les pas fins) si demandé.
    let (ts, ys) = match points {
        Some(p) if p > 0 => {
            let p = p as usize;
            let mut t2 = Vec::with_capacity(p + 1);
            let mut y2 = Vec::with_capacity(p + 1);
            let mut j = 0;
            for k in 0..=p {
                let t = t0 + (t1 - t0) * k as f64 / p as f64;
                while j + 2 < ts.len() && (ts[j + 1] - t) * (t1 - t0).signum() < 0.0 { j += 1; }
                let (ta, tb) = (ts[j], ts[(j + 1).min(ts.len() - 1)]);
                let u = if tb != ta { (t - ta) / (tb - ta) } else { 0.0 };
                y2.push((0..y0.len()).map(|c| ys[j][c] + u * (ys[(j + 1).min(ys.len() - 1)][c] - ys[j][c])).collect::<Vec<f64>>());
                t2.push(t);
            }
            (t2, y2)
        }
        _ => (ts, ys),
    };
    let yv: Vec<Value> = ys.into_iter().map(|y| if vectoriel { liste(y.into_iter().map(Value::Float).collect()) } else { Value::Float(y[0]) }).collect();
    Ok(dict(vec![("t", liste(ts.into_iter().map(Value::Float).collect())), ("y", liste(yv))]))
}

/// `suite(f, u0, n)` : [u0, u1, …, un] avec u(k+1) = f(u(k)).
fn suite(interp: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let f = Fct::depuis(arg(a, 0, "f")?, None)?;
    let mut u = arg(a, 1, "u0")?.clone();
    let n = naturel(a, 2, "n", 10_000_000)?;
    let mut r = Vec::with_capacity(n as usize + 1);
    r.push(u.clone());
    for _ in 0..n {
        u = f.appeler(interp, vec![u])?;
        r.push(u.clone());
    }
    Ok(liste(r))
}

/// `spline(xs, ys, x)` : spline cubique naturelle évaluée en x (nombre ou liste).
fn spline(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let xs = reels_liste(arg(a, 0, "xs")?, "xs")?;
    let ys = reels_liste(arg(a, 1, "ys")?, "ys")?;
    if xs.len() != ys.len() || xs.len() < 2 { return Err(err("xs et ys de même longueur (au moins 2) attendus.")); }
    if xs.windows(2).any(|w| w[1] <= w[0]) { return Err(err("les abscisses doivent être strictement croissantes.")); }
    let m = analyse::spline_naturelle(&xs, &ys);
    fonctions::terme_a_terme(arg(a, 2, "x")?, &|v| Ok(Value::Float(analyse::spline_eval(&xs, &ys, &m, super::valeur_reelle(v)?))))
}

/// `regression(xs, ys, degré)` : polynôme des moindres carrés (expression en x).
fn regression(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let xs = reels_liste(arg(a, 0, "xs")?, "xs")?;
    let ys = reels_liste(arg(a, 1, "ys")?, "ys")?;
    if xs.len() != ys.len() { return Err(err("xs et ys de même longueur attendus.")); }
    let d = if a.len() > 2 { naturel(a, 2, "degré", 50)? as usize } else { 1 };
    let c = analyse::moindres_carres(&xs, &ys, d).ok_or_else(|| err("pas assez de points distincts pour ce degré."))?;
    let x = sym::var("x");
    let p = sym::somme(c.iter().enumerate().map(|(k, ck)| sym::fois(sym::nf(*ck), sym::puissance(x.clone(), sym::n(k as i64)))).collect());
    Ok(sym::vers_valeur(p))
}

/// `regression_lineaire(xs, ys)` : {"a", "b", "r2"} pour y = a·x + b.
fn regression_lineaire(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let xs = reels_liste(arg(a, 0, "xs")?, "xs")?;
    let ys = reels_liste(arg(a, 1, "ys")?, "ys")?;
    if xs.len() != ys.len() || xs.len() < 2 { return Err(err("xs et ys de même longueur (au moins 2) attendus.")); }
    let c = analyse::moindres_carres(&xs, &ys, 1).ok_or_else(|| err("abscisses toutes égales."))?;
    let my = ys.iter().sum::<f64>() / ys.len() as f64;
    let sst: f64 = ys.iter().map(|y| (y - my).powi(2)).sum();
    let sse: f64 = xs.iter().zip(&ys).map(|(x, y)| (y - c[0] - c[1] * x).powi(2)).sum();
    let r2 = if sst == 0.0 { 1.0 } else { 1.0 - sse / sst };
    // + 0.0 : pas de « -0.0 » affiché.
    Ok(dict(vec![("a", Value::Float(c[1] + 0.0)), ("b", Value::Float(c[0] + 0.0)), ("r2", Value::Float(r2 + 0.0))]))
}

// ─── Probabilités ────────────────────────────────────────────────────────

fn proba_arg(a: &[Value], i: usize) -> FariResult<f64> {
    let p = reel(a, i, "probabilité")?;
    if !(0.0..=1.0).contains(&p) { return Err(err("une probabilité est comprise entre 0 et 1.")); }
    Ok(p)
}

fn positif(a: &[Value], i: usize, quoi: &str) -> FariResult<f64> {
    let v = reel(a, i, quoi)?;
    if v <= 0.0 { return Err(err(format!("{quoi} doit être strictement positif."))); }
    Ok(v)
}

/// Applique `f` à x (nombre ou liste).
fn sur_x(a: &[Value], f: &dyn Fn(f64) -> f64) -> FariResult<Value> {
    fonctions::terme_a_terme(arg(a, 0, "x")?, &|v| Ok(Value::Float(f(super::valeur_reelle(v)?))))
}

fn normale_params(a: &[Value], i: usize) -> FariResult<(f64, f64)> {
    let mu = reel_ou(a, i, 0.0)?;
    let s = reel_ou(a, i + 1, 1.0)?;
    if s <= 0.0 { return Err(err("l'écart type σ doit être strictement positif.")); }
    Ok((mu, s))
}

fn normale_densite(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (m, s) = normale_params(a, 1)?;
    sur_x(a, &|x| proba::normale_densite(x, m, s))
}
fn normale_repartition(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (m, s) = normale_params(a, 1)?;
    sur_x(a, &|x| proba::normale_repartition(x, m, s))
}
fn normale_quantile(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (m, s) = normale_params(a, 1)?;
    let p = proba_arg(a, 0)?;
    Ok(Value::Float(m + s * proba::normale_quantile_std(p)))
}
fn normale_proba(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (x0, x1) = (reel(a, 0, "a")?, reel(a, 1, "b")?);
    let (m, s) = normale_params(a, 2)?;
    Ok(Value::Float(proba::normale_repartition(x1, m, s) - proba::normale_repartition(x0, m, s)))
}

/// Probabilité exacte (p rationnel) : `Some(p)`, `None` si p est un réel.
fn proba_exacte(a: &[Value], i: usize) -> FariResult<Option<BigRational>> {
    let p = arg(a, i, "p")?;
    if !nombre::est_exact(p) { return Ok(None); }
    let pq = nombre::exact(p).unwrap_or_default();
    if pq.is_negative() || pq > BigRational::one() { return Err(err("une probabilité est comprise entre 0 et 1.")); }
    Ok(Some(pq))
}

/// C(n, k) pᵏ (1 − p)ⁿ⁻ᵏ exact.
fn binomiale_terme(k: i64, n: i64, p: &BigRational) -> BigRational {
    let c = BigRational::from_integer(entiers::binomial(&BigInt::from(n), &BigInt::from(k)));
    c * num_traits::pow::Pow::pow(p, k as u64) * num_traits::pow::Pow::pow(&(BigRational::one() - p), (n - k) as u64)
}

fn binomiale_proba(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (k, n) = (petit(a, 0, "k")?, petit(a, 1, "n")?);
    // Valeur exacte si p l'est.
    if let Some(p) = proba_exacte(a, 2)? {
        if !(0..=n).contains(&k) { return Ok(Value::Int(0)); }
        if n <= 100_000 { return Ok(nombre::rationnel(binomiale_terme(k, n, &p))); }
    }
    Ok(Value::Float(proba::binomiale_proba(k, n, proba_arg(a, 2)?)))
}
fn binomiale_repartition(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (k, n) = (petit(a, 0, "k")?, petit(a, 1, "n")?);
    if let Some(p) = proba_exacte(a, 2)? {
        if k < 0 { return Ok(Value::Int(0)); }
        if k >= n { return Ok(Value::Int(1)); }
        if n <= 5_000 {
            let s = (0..=k).fold(BigRational::zero(), |acc, j| acc + binomiale_terme(j, n, &p));
            return Ok(nombre::rationnel(s));
        }
    }
    Ok(Value::Float(proba::binomiale_repartition(k, n, proba_arg(a, 2)?)))
}
fn poisson_proba(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    Ok(Value::Float(proba::poisson_proba(petit(a, 0, "k")?, positif(a, 1, "λ")?)))
}
fn poisson_repartition(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    Ok(Value::Float(proba::poisson_repartition(petit(a, 0, "k")?, positif(a, 1, "λ")?)))
}
fn geometrique_proba(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let k = petit(a, 0, "k")?;
    // (1 − p)ᵏ⁻¹ p, exact si p l'est.
    if let Some(p) = proba_exacte(a, 1)? {
        if k < 1 { return Ok(Value::Int(0)); }
        if k <= 100_000 { return Ok(nombre::rationnel(num_traits::pow::Pow::pow(&(BigRational::one() - &p), (k - 1) as u64) * p)); }
    }
    Ok(Value::Float(proba::geometrique_proba(k, proba_arg(a, 1)?)))
}
fn geometrique_repartition(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    Ok(Value::Float(proba::geometrique_repartition(petit(a, 0, "k")?, proba_arg(a, 1)?)))
}
/// P(X = k) en tirant n parmi N dont K « succès » : C(K, k)·C(N−K, n−k)/C(N, n), exact.
fn hypergeometrique_proba(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (k, nn, kk, n) = (petit(a, 0, "k")?, petit(a, 1, "N")?, petit(a, 2, "K")?, petit(a, 3, "n")?);
    if nn < 0 || kk < 0 || n < 0 || kk > nn || n > nn { return Err(err("hypergeometrique_proba(k, N, K, n) : 0 ≤ K ≤ N et 0 ≤ n ≤ N attendus.")); }
    if k < 0 || k > kk || k > n || n - k > nn - kk { return Ok(Value::Int(0)); }
    if nn > 1_000_000 { return Ok(Value::Float(proba::hypergeometrique_proba(k, nn, kk, n))); }
    let c = |a: i64, b: i64| entiers::binomial(&BigInt::from(a), &BigInt::from(b));
    nombre::fraction(c(kk, k) * c(nn - kk, n - k), c(nn, n))
}
fn exponentielle_densite(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let l = positif(a, 1, "λ")?;
    sur_x(a, &|x| if x < 0.0 { 0.0 } else { l * (-l * x).exp() })
}
fn exponentielle_repartition(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let l = positif(a, 1, "λ")?;
    sur_x(a, &|x| if x < 0.0 { 0.0 } else { -(-l * x).exp_m1() })
}
fn uniforme_densite(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (lo, hi) = (reel_ou(a, 1, 0.0)?, reel_ou(a, 2, 1.0)?);
    if hi <= lo { return Err(err("b > a attendu.")); }
    sur_x(a, &|x| if (lo..=hi).contains(&x) { 1.0 / (hi - lo) } else { 0.0 })
}
fn uniforme_repartition(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (lo, hi) = (reel_ou(a, 1, 0.0)?, reel_ou(a, 2, 1.0)?);
    if hi <= lo { return Err(err("b > a attendu.")); }
    sur_x(a, &|x| ((x - lo) / (hi - lo)).clamp(0.0, 1.0))
}
fn student_densite(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let n = positif(a, 1, "degrés de liberté")?;
    sur_x(a, &|t| proba::student_densite(t, n))
}
fn student_repartition(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let n = positif(a, 1, "degrés de liberté")?;
    sur_x(a, &|t| proba::student_repartition(t, n))
}
fn student_quantile(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (p, n) = (proba_arg(a, 0)?, positif(a, 1, "degrés de liberté")?);
    Ok(Value::Float(proba::quantile_numerique(&|t| proba::student_repartition(t, n), p, -10.0, 10.0)))
}
fn khi2_densite(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let k = positif(a, 1, "degrés de liberté")?;
    sur_x(a, &|x| proba::khi2_densite(x, k))
}
fn khi2_repartition(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let k = positif(a, 1, "degrés de liberté")?;
    sur_x(a, &|x| proba::khi2_repartition(x, k))
}
fn khi2_quantile(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (p, k) = (proba_arg(a, 0)?, positif(a, 1, "degrés de liberté")?);
    Ok(Value::Float(proba::quantile_numerique(&|x| proba::khi2_repartition(x, k), p, 0.0, k + 10.0 * k.sqrt() + 10.0)))
}
fn fisher_densite(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (d1, d2) = (positif(a, 1, "d1")?, positif(a, 2, "d2")?);
    sur_x(a, &|x| proba::fisher_densite(x, d1, d2))
}
fn fisher_repartition(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (d1, d2) = (positif(a, 1, "d1")?, positif(a, 2, "d2")?);
    sur_x(a, &|x| proba::fisher_repartition(x, d1, d2))
}
fn gamma_densite(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (k, t) = (positif(a, 1, "forme k")?, reel_ou(a, 2, 1.0)?);
    sur_x(a, &|x| proba::gamma_densite(x, k, t))
}
fn beta_densite(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (p, q) = (positif(a, 1, "α")?, positif(a, 2, "β")?);
    sur_x(a, &|x| proba::beta_densite(x, p, q))
}

/// Tirage simple, ou liste de `n` tirages (dernier argument entier optionnel).
fn tirages(n: Option<i64>, f: &mut dyn FnMut() -> Value) -> FariResult<Value> {
    match n {
        None => Ok(f()),
        Some(n) if (0..=50_000_000).contains(&n) => Ok(liste((0..n).map(|_| f()).collect())),
        Some(_) => Err(err("nombre de tirages invalide.")),
    }
}

fn alea_normale(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (m, s) = normale_params(a, 0)?;
    tirages(a.get(2).and_then(|v| v.to_int()), &mut || Value::Float(proba::tirer_normale(m, s)))
}
fn alea_exponentielle(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let l = positif(a, 0, "λ")?;
    tirages(a.get(1).and_then(|v| v.to_int()), &mut || Value::Float(proba::tirer_exponentielle(l)))
}
fn alea_binomiale(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (n, p) = (petit(a, 0, "n")?, proba_arg(a, 1)?);
    tirages(a.get(2).and_then(|v| v.to_int()), &mut || Value::Int(proba::tirer_binomiale(n, p)))
}
fn alea_poisson(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let l = positif(a, 0, "λ")?;
    tirages(a.get(1).and_then(|v| v.to_int()), &mut || Value::Int(proba::tirer_poisson(l)))
}
fn alea_geometrique(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let p = proba_arg(a, 0)?;
    if p == 0.0 { return Err(err("p > 0 attendu.")); }
    tirages(a.get(1).and_then(|v| v.to_int()), &mut || Value::Int(proba::tirer_geometrique(p)))
}
fn alea_uniforme(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (lo, hi) = (reel_ou(a, 0, 0.0)?, reel_ou(a, 1, 1.0)?);
    tirages(a.get(2).and_then(|v| v.to_int()), &mut || Value::Float(lo + (hi - lo) * crate::hasard::reel()))
}

/// `esperance(valeurs, probas)` (exacte si les données le sont).
fn esperance(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (xs, ps) = loi(a)?;
    let mut e = Value::Int(0);
    for (x, p) in xs.iter().zip(&ps) { e = super::arith(&BinOp::Add, &e, &super::arith(&BinOp::Mul, x, p)?)?; }
    Ok(e)
}

fn variance_loi(i: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let (xs, ps) = loi(a)?;
    let e = esperance(i, a)?;
    let mut v = Value::Int(0);
    for (x, p) in xs.iter().zip(&ps) {
        let d = super::arith(&BinOp::Sub, x, &e)?;
        v = super::arith(&BinOp::Add, &v, &super::arith(&BinOp::Mul, &super::arith(&BinOp::Mul, &d, &d)?, p)?)?;
    }
    Ok(v)
}

fn loi(a: &[Value]) -> FariResult<(Vec<Value>, Vec<Value>)> {
    let xs = super::elements(arg(a, 0, "valeurs")?).ok_or_else(|| err("liste des valeurs attendue."))?;
    let ps = super::elements(arg(a, 1, "probabilités")?).ok_or_else(|| err("liste des probabilités attendue."))?;
    if xs.len() != ps.len() { return Err(err("autant de valeurs que de probabilités attendues.")); }
    let mut total = Value::Int(0);
    for p in &ps { total = super::arith(&BinOp::Add, &total, p)?; }
    let t = super::valeur_reelle(&total)?;
    if (t - 1.0).abs() > 1e-9 { return Err(err(format!("la somme des probabilités vaut {} au lieu de 1.", total.to_display()))); }
    Ok((xs, ps))
}

/// `quantile(liste, p)` : quantile empirique (interpolation linéaire).
fn quantile(_: &mut Interpreter, a: &[Value]) -> FariResult<Value> {
    let mut xs = reels_liste(arg(a, 0, "liste")?, "liste")?;
    if xs.is_empty() { return Err(err("liste vide.")); }
    let p = proba_arg(a, 1)?;
    xs.sort_by(|x, y| x.partial_cmp(y).unwrap_or(std::cmp::Ordering::Equal));
    let h = (xs.len() - 1) as f64 * p;
    let (i, f) = (h.floor() as usize, h - h.floor());
    let v = if i + 1 < xs.len() { xs[i] + f * (xs[i + 1] - xs[i]) } else { xs[i] };
    Ok(Value::Float(v))
}
