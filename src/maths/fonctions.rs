//! Fonctions mathématiques sur toutes les valeurs : entiers, fractions,
//! réels, complexes, expressions, listes (terme à terme).
//!
//! Compatibilité : appliquées à un entier ou un réel, les fonctions classiques
//! (`sin(1)`, `racine(2)`, `exp(0)`) rendent un réel comme avant. Appliquées à
//! une valeur exacte symbolique (`sin(π/6)`, `racine(x)`), elles restent
//! exactes. Hors du domaine réel (`racine(-4)`, `ln(-1)`), elles rendent la
//! valeur principale complexe au lieu de `NaN`. L'opérateur `√` est exact
//! (`√8` vaut `2√2`, `√9` vaut 3).

use std::sync::{Arc, Mutex};

use num_bigint::BigInt;
use num_complex::Complex64;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};

use crate::error::{FariError, FariResult};
use crate::maths::nombre;
use crate::maths::sym::{self, Fonc, Sym};
use crate::value::{FariList, Value, Verrou as _};

fn err(msg: impl Into<String>) -> FariError { FariError::new(msg) }

fn liste(v: Vec<Value>) -> Value { Value::List(FariList(Arc::new(Mutex::new(v)))) }

/// Applique `f` à chaque élément d'une liste (récursivement), sinon à la valeur.
pub fn terme_a_terme(v: &Value, f: &dyn Fn(&Value) -> FariResult<Value>) -> FariResult<Value> {
    match v {
        Value::List(l) => {
            let elems = l.0.verrou().clone();
            let r: FariResult<Vec<Value>> = elems.iter().map(|e| terme_a_terme(e, f)).collect();
            Ok(liste(r?))
        }
        _ => f(v),
    }
}

/// Réel ou, hors domaine, valeur complexe principale.
fn reel_ou_complexe(fonc: Fonc, x: f64) -> Value {
    let r = fonc.reel(x);
    if r.is_nan() && !x.is_nan() {
        let z = fonc.complexe(Complex64::new(x, 0.0));
        if !z.re.is_nan() { return Value::Complexe(nombre::nettoyer(z)); }
    }
    Value::Float(r)
}

/// Fonction élémentaire appliquée à une valeur.
pub fn appliquer(fonc: Fonc, v: &Value) -> FariResult<Value> {
    terme_a_terme(v, &|v| appliquer_un(fonc, v))
}

fn appliquer_un(fonc: Fonc, v: &Value) -> FariResult<Value> {
    match v {
        Value::Sym(s) => {
            let r = sym::fonction(fonc, (**s).clone());
            if r.contient_indef() { return Err(err(format!("{}({}) n'est pas défini.", fonc.nom(), sym::affichage::afficher(s)))); }
            Ok(sym::vers_valeur(r))
        }
        Value::Complexe(z) => Ok(Value::Complexe(nombre::nettoyer(fonc.complexe(*z)))),
        Value::Int(_) | Value::Grand(_) | Value::Fraction(_) => match fonc {
            // Ces fonctions restent exactes sur les valeurs exactes.
            Fonc::Abs => Ok(nombre::absolu(v).unwrap_or(Value::Null)),
            Fonc::Signe => Ok(Value::Int(nombre::signe(v).unwrap_or(0))),
            Fonc::Plancher => Ok(nombre::arrondi_entier(v, nombre::Arrondi::Plancher).unwrap_or(Value::Null)),
            Fonc::Plafond => Ok(nombre::arrondi_entier(v, nombre::Arrondi::Plafond).unwrap_or(Value::Null)),
            _ => Ok(reel_ou_complexe(fonc, nombre::reel(v).unwrap_or(f64::NAN))),
        },
        Value::Float(x) => Ok(match fonc {
            Fonc::Plancher | Fonc::Plafond => nombre::arrondi_entier(v, if fonc == Fonc::Plancher { nombre::Arrondi::Plancher } else { nombre::Arrondi::Plafond }).unwrap_or(Value::Float(fonc.reel(*x))),
            Fonc::Signe => Value::Int(fonc.reel(*x) as i64),
            _ => reel_ou_complexe(fonc, *x),
        }),
        Value::Bool(b) => appliquer_un(fonc, &Value::Int(*b as i64)),
        Value::Matrice(_) => Err(err(format!("{}(matrice) : appliquer la fonction à chaque coefficient avec M.appliquer({}).", fonc.nom(), fonc.nom()))),
        autre => {
            if let Some(x) = autre.to_number() { return appliquer_un(fonc, &Value::Float(x)); }
            Err(err(format!("{}() : nombre attendu, reçu {}.", fonc.nom(), autre.type_name())))
        }
    }
}

// ─── Racines ─────────────────────────────────────────────────────────────

/// `racine(x)` / `sqrt(x)` : réel pour un entier ou un réel positif
/// (compatibilité), complexe pour un négatif, exact pour une expression.
pub fn racine(v: &Value) -> FariResult<Value> {
    terme_a_terme(v, &|v| match v {
        Value::Sym(s) => Ok(sym::vers_valeur(sym::racine((**s).clone()))),
        Value::Complexe(z) => Ok(Value::Complexe(nombre::nettoyer(z.sqrt()))),
        _ => {
            let x = v.to_number().ok_or_else(|| err(format!("racine() : nombre attendu, reçu {}.", v.type_name())))?;
            if x < 0.0 { Ok(nombre::complexe(0.0, (-x).sqrt())) } else { Ok(Value::Float(x.sqrt())) }
        }
    })
}

/// `√x` : exacte (`√8` = 2√2, `√9` = 3, `√-4` = 2i), réelle pour un réel.
pub fn racine_valeur(v: &Value) -> FariResult<Value> { racine_n(v, 2) }

/// Racine n-ième : exacte pour une valeur exacte (racine réelle d'un négatif
/// si n est impair), approchée sinon.
pub fn racine_n(v: &Value, n: u32) -> FariResult<Value> {
    if n == 0 { return Err(err("Racine d'indice 0.")); }
    terme_a_terme(v, &|v| match v {
        Value::Int(_) | Value::Grand(_) | Value::Fraction(_) | Value::Sym(_) => {
            let s = sym::depuis_valeur(v).ok_or_else(|| err("racine : valeur exacte attendue"))?;
            let r = if n == 2 { sym::racine(s) } else if s.semble_negatif() && n % 2 == 1 && s.est_nombre() {
                sym::oppose(sym::puissance(sym::oppose(s), sym::q(1, n as i64)))
            } else {
                sym::puissance(s, sym::q(1, n as i64))
            };
            Ok(sym::vers_valeur(r))
        }
        Value::Float(x) => {
            let x = *x;
            if x >= 0.0 { Ok(Value::Float(if n == 2 { x.sqrt() } else if n == 3 { x.cbrt() } else { x.powf(1.0 / n as f64) })) }
            else if n % 2 == 1 { Ok(Value::Float(-(-x).powf(1.0 / n as f64))) }
            else { Ok(Value::Complexe(nombre::nettoyer(Complex64::new(x, 0.0).powf(1.0 / n as f64)))) }
        }
        Value::Complexe(z) => Ok(Value::Complexe(nombre::nettoyer(z.powf(1.0 / n as f64)))),
        autre => Err(err(format!("racine : nombre attendu, reçu {}.", autre.type_name()))),
    })
}

// ─── Logarithmes ─────────────────────────────────────────────────────────

/// `log(x, base)` ; base 10 par défaut (comme avant).
pub fn logarithme(v: &Value, base: Option<&Value>) -> FariResult<Value> {
    let base = base.cloned().unwrap_or(Value::Int(10));
    terme_a_terme(v, &|v| {
        if matches!(v, Value::Sym(_)) || matches!(base, Value::Sym(_)) {
            let (x, b) = (sym::depuis_valeur(v).ok_or_else(|| err("log : nombre attendu"))?, sym::depuis_valeur(&base).ok_or_else(|| err("log : base invalide"))?);
            return Ok(sym::vers_valeur(sym::divise(sym::fonction(Fonc::Ln, x), sym::fonction(Fonc::Ln, b))));
        }
        // Logarithme entier exact : log(1000) = 3, log2(1024) = 10.
        if let (Some(x), Some(b)) = (nombre::grand(v).filter(|_| nombre::est_entier(v)), nombre::grand(&base).filter(|_| nombre::est_entier(&base))) {
            if x.is_positive() && b > BigInt::one() {
                let mut p = BigInt::one();
                let mut k = 0i64;
                while p < x { p *= &b; k += 1; }
                if p == x { return Ok(Value::Float(k as f64)); }
            }
        }
        match (v, &base) {
            (Value::Complexe(_), _) | (_, Value::Complexe(_)) => {
                let (z, b) = (nombre::complexe_de(v).unwrap_or_default(), nombre::complexe_de(&base).unwrap_or_default());
                Ok(Value::Complexe(nombre::nettoyer(z.ln() / b.ln())))
            }
            _ => {
                let x = grand_ln(v).ok_or_else(|| err(format!("log : nombre attendu, reçu {}.", v.type_name())))?;
                let b = grand_ln(&base).ok_or_else(|| err("log : base invalide"))?;
                if x.is_nan() {
                    let z = Complex64::new(v.to_number().unwrap_or(f64::NAN), 0.0).ln();
                    return Ok(Value::Complexe(nombre::nettoyer(z / b)));
                }
                Ok(Value::Float(x / b))
            }
        }
    })
}

/// ln d'un nombre réel, aussi pour les très grands entiers (au-delà de f64).
fn grand_ln(v: &Value) -> Option<f64> {
    match v {
        Value::Grand(n) if n.is_positive() => {
            let bits = n.bits();
            let decal = bits.saturating_sub(64);
            let tete: BigInt = &**n >> decal;
            Some(tete.to_f64()?.ln() + decal as f64 * std::f64::consts::LN_2)
        }
        Value::Fraction(q) => {
            let n = grand_ln(&nombre::entier(q.numer().abs()))?;
            let d = grand_ln(&nombre::entier(q.denom().clone()))?;
            if q.is_negative() { Some(f64::NAN) } else { Some(n - d) }
        }
        autre => {
            let x = autre.to_number()?;
            Some(if x < 0.0 { f64::NAN } else { x.ln() })
        }
    }
}

pub fn ln(v: &Value) -> FariResult<Value> {
    terme_a_terme(v, &|v| match v {
        Value::Grand(_) | Value::Fraction(_) => {
            let r = grand_ln(v).unwrap_or(f64::NAN);
            if r.is_nan() { appliquer_un(Fonc::Ln, v) } else { Ok(Value::Float(r)) }
        }
        _ => appliquer_un(Fonc::Ln, v),
    })
}

// ─── Fonctions spéciales ─────────────────────────────────────────────────

const LANCZOS: [f64; 9] = [
    0.999_999_999_999_809_9, 676.520_368_121_885_1, -1_259.139_216_722_402_8,
    771.323_428_777_653_1, -176.615_029_162_140_6, 12.507_343_278_686_905,
    -0.138_571_095_265_720_12, 9.984_369_578_019_572e-6, 1.505_632_735_149_311_6e-7,
];

/// Γ(x) réel (Lanczos, réflexion pour x < 1/2).
pub fn gamma(x: f64) -> f64 {
    if x.is_nan() { return f64::NAN; }
    if x <= 0.0 && x.fract() == 0.0 { return f64::NAN; }
    if x < 0.5 {
        return std::f64::consts::PI / ((std::f64::consts::PI * x).sin() * gamma(1.0 - x));
    }
    if x > 171.7 { return f64::INFINITY; }
    // Entiers : factorielle exacte en flottant.
    if x.fract() == 0.0 && x <= 30.0 {
        return (1..x as u64).map(|k| k as f64).product();
    }
    let x = x - 1.0;
    let mut a = LANCZOS[0];
    let t = x + 7.5;
    for (i, c) in LANCZOS.iter().enumerate().skip(1) { a += c / (x + i as f64); }
    (2.0 * std::f64::consts::PI).sqrt() * t.powf(x + 0.5) * (-t).exp() * a
}

/// ln|Γ(x)|.
pub fn lgamma(x: f64) -> f64 {
    if x <= 0.0 && x.fract() == 0.0 { return f64::INFINITY; }
    if x < 0.5 {
        return (std::f64::consts::PI / (std::f64::consts::PI * x).sin().abs()).ln() - lgamma(1.0 - x);
    }
    let x = x - 1.0;
    let mut a = LANCZOS[0];
    let t = x + 7.5;
    for (i, c) in LANCZOS.iter().enumerate().skip(1) { a += c / (x + i as f64); }
    0.5 * (2.0 * std::f64::consts::PI).ln() + (x + 0.5) * t.ln() - t + a.ln()
}

/// Γ(z) complexe (Lanczos).
pub fn gamma_c(z: Complex64) -> Complex64 {
    use std::f64::consts::PI;
    if z.re < 0.5 {
        return Complex64::new(PI, 0.0) / ((z * PI).sin() * gamma_c(Complex64::new(1.0, 0.0) - z));
    }
    let z = z - 1.0;
    let mut a = Complex64::new(LANCZOS[0], 0.0);
    let t = z + 7.5;
    for (i, c) in LANCZOS.iter().enumerate().skip(1) { a += c / (z + i as f64); }
    (2.0 * PI).sqrt() * t.powc(z + 0.5) * (-t).exp() * a
}

pub fn beta(a: f64, b: f64) -> f64 { (lgamma(a) + lgamma(b) - lgamma(a + b)).exp() * gamma_signe(a) * gamma_signe(b) * gamma_signe(a + b) }

fn gamma_signe(x: f64) -> f64 {
    if x > 0.0 || (x.floor() as i64) % 2 == 0 { 1.0 } else { -1.0 }
}

/// Fonction d'erreur (précision ~1e-15 : série puis fraction continue).
pub fn erf(x: f64) -> f64 {
    if x.is_nan() { return f64::NAN; }
    if x < 0.0 { return -erf(-x); }
    if x < 2.5 {
        // Série de Taylor : erf x = 2/√π Σ (-1)^n x^(2n+1) / (n! (2n+1))
        let mut terme = x;
        let mut somme = x;
        let x2 = x * x;
        for n in 1..200 {
            terme *= -x2 / n as f64;
            let t = terme / (2 * n + 1) as f64;
            somme += t;
            if t.abs() < 1e-17 * somme.abs() { break; }
        }
        2.0 / std::f64::consts::PI.sqrt() * somme
    } else {
        1.0 - erfc(x)
    }
}

/// 1 − erf(x), précise pour les grands x (fraction continue de Lentz).
pub fn erfc(x: f64) -> f64 {
    if x < 2.5 { return 1.0 - erf(x); }
    // erfc x = e^(-x²)/√π · 1/(x + 1/2/(x + 1/(x + 3/2/(x + …))))
    let tiny = 1e-300;
    let mut f = x;
    let mut c = x;
    let mut d = 0.0;
    for n in 1..300 {
        let a = n as f64 / 2.0;
        d = x + a * d;
        if d.abs() < tiny { d = tiny; }
        c = x + a / c;
        if c.abs() < tiny { c = tiny; }
        d = 1.0 / d;
        let delta = c * d;
        f *= delta;
        if (delta - 1.0).abs() < 1e-16 { break; }
    }
    (-x * x).exp() / std::f64::consts::PI.sqrt() / f
}

/// Nombres de Bernoulli exacts (B₁ = −1/2).
pub fn bernoulli(n: usize) -> BigRational {
    let mut b: Vec<BigRational> = Vec::with_capacity(n + 1);
    for m in 0..=n {
        let mut s = BigRational::zero();
        let mut binom = BigInt::one(); // C(m+1, k)
        for (k, bk) in b.iter().enumerate() {
            s += BigRational::from_integer(binom.clone()) * bk;
            binom = binom * BigInt::from(m + 1 - k) / BigInt::from(k + 1);
        }
        let bm = if m == 0 { BigRational::one() } else { -s / BigRational::from_integer(BigInt::from(m + 1)) };
        b.push(bm);
    }
    b.pop().unwrap_or_else(BigRational::zero)
}

/// ζ(s) réel (s ≠ 1) : Euler–Maclaurin, réflexion pour s < 1/2.
pub fn zeta(s: f64) -> f64 {
    use std::f64::consts::PI;
    if s == 1.0 { return f64::INFINITY; }
    if s < 0.5 {
        if s.fract() == 0.0 && s < 0.0 && (s as i64) % 2 == 0 { return 0.0; }
        return 2f64.powf(s) * PI.powf(s - 1.0) * (PI * s / 2.0).sin() * gamma(1.0 - s) * zeta(1.0 - s);
    }
    let n = 20usize;
    let mut somme: f64 = (1..n).map(|k| (k as f64).powf(-s)).sum();
    let nf = n as f64;
    somme += nf.powf(1.0 - s) / (s - 1.0) + 0.5 * nf.powf(-s);
    // Termes de Bernoulli : B_2k/(2k)! · s(s+1)…(s+2k−2) · N^(−s−2k+1)
    let mut produit = s;
    let mut fact = 2.0;
    for k in 1..=10usize {
        let b = nombre::rationnel_vers_f64(&bernoulli(2 * k));
        somme += b / fact * produit * nf.powf(-s - 2.0 * k as f64 + 1.0);
        produit *= (s + 2.0 * k as f64 - 1.0) * (s + 2.0 * k as f64);
        fact *= (2 * k + 1) as f64 * (2 * k + 2) as f64;
    }
    somme
}

/// ζ(2n) exact : (−1)^(n+1) B₂ₙ (2π)^(2n) / (2 (2n)!).
pub fn zeta_pair(n: u32) -> Sym {
    let b = bernoulli(2 * n as usize);
    let mut fact = BigInt::one();
    for k in 1..=(2 * n) { fact *= k; }
    let signe = if n % 2 == 1 { 1 } else { -1 };
    let coef = BigRational::from_integer(BigInt::from(signe)) * b * BigRational::from_integer(BigInt::from(2).pow(2 * n))
        / BigRational::from_integer(BigInt::from(2) * fact);
    sym::fois(sym::nq(coef), sym::puissance(sym::pi(), sym::n(2 * n as i64)))
}

/// `x!` : factorielle exacte pour un entier naturel, Γ(x + 1) sinon.
pub fn factorielle(v: &Value) -> FariResult<Value> {
    terme_a_terme(v, &|v| match v {
        Value::Int(_) | Value::Grand(_) => {
            let n = nombre::grand(v).unwrap_or_default();
            if n.is_negative() { return Err(err("Factorielle d'un entier négatif.")); }
            let n = n.to_u64().filter(|n| *n <= 20_000_000).ok_or_else(|| err("Factorielle trop grande."))?;
            Ok(nombre::entier(crate::maths::entiers::factorielle(n)))
        }
        Value::Complexe(z) => Ok(Value::Complexe(gamma_c(z + 1.0))),
        Value::Sym(s) if s.constante().is_none() => Err(err("Factorielle d'une expression non numérique.")),
        autre => {
            let x = autre.to_number().ok_or_else(|| err(format!("Factorielle : nombre attendu, reçu {}.", autre.type_name())))?;
            if x < 0.0 && x.fract() == 0.0 { return Err(err("Factorielle d'un entier négatif.")); }
            Ok(Value::Float(gamma(x + 1.0)))
        }
    })
}

/// `x°` : degrés → radians (exact pour une valeur exacte : 30° = π/6).
pub fn degres_vers_radians(v: &Value) -> FariResult<Value> {
    terme_a_terme(v, &|v| match v {
        Value::Int(_) | Value::Grand(_) | Value::Fraction(_) | Value::Sym(_) => {
            let s = sym::depuis_valeur(v).ok_or_else(|| err("° : nombre attendu"))?;
            Ok(sym::vers_valeur(sym::divise(sym::fois(s, sym::pi()), sym::n(180))))
        }
        autre => {
            let x = autre.to_number().ok_or_else(|| err(format!("° : nombre attendu, reçu {}.", autre.type_name())))?;
            Ok(Value::Float(x.to_radians()))
        }
    })
}

/// Radians → degrés (exact pour un multiple de π).
pub fn radians_vers_degres(v: &Value) -> FariResult<Value> {
    terme_a_terme(v, &|v| match v {
        Value::Sym(s) => Ok(sym::vers_valeur(sym::divise(sym::fois((**s).clone(), sym::n(180)), sym::pi()))),
        autre => {
            let x = autre.to_number().ok_or_else(|| err(format!("degres : nombre attendu, reçu {}.", autre.type_name())))?;
            Ok(Value::Float(x.to_degrees()))
        }
    })
}

/// Fonction numérique simple appliquée terme à terme.
pub fn numerique(v: &Value, nom: &str, f: fn(f64) -> f64) -> FariResult<Value> {
    terme_a_terme(v, &|v| {
        let x = v.to_number().ok_or_else(|| err(format!("{nom} : nombre réel attendu, reçu {}.", v.type_name())))?;
        Ok(Value::Float(f(x)))
    })
}

/// Arrondi à `n` chiffres après la virgule (exact pour les fractions).
pub fn arrondir(v: &Value, chiffres: i64) -> FariResult<Value> {
    terme_a_terme(v, &|v| match v {
        Value::Int(_) | Value::Grand(_) => Ok(v.clone()),
        Value::Fraction(q) => {
            if chiffres == 0 { return Ok(nombre::arrondi_entier(v, nombre::Arrondi::Proche).unwrap_or(Value::Null)); }
            let p = BigRational::from_integer(BigInt::from(10).pow(chiffres.unsigned_abs() as u32));
            let r = if chiffres > 0 { (&**q * &p).round() / &p } else { (&**q / &p).round() * &p };
            Ok(Value::Float(nombre::rationnel_vers_f64(&r)))
        }
        Value::Complexe(z) => {
            let f = 10f64.powi(chiffres as i32);
            Ok(Value::Complexe(Complex64::new((z.re * f).round() / f, (z.im * f).round() / f)))
        }
        autre => {
            let x = autre.to_number().ok_or_else(|| err(format!("arrondir : nombre attendu, reçu {}.", autre.type_name())))?;
            if chiffres == 0 { return Ok(nombre::arrondi_entier(&Value::Float(x), nombre::Arrondi::Proche).unwrap_or(Value::Float(x.round()))); }
            let f = 10f64.powi(chiffres as i32);
            Ok(Value::Float((x * f).round() / f))
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speciales() {
        assert!((gamma(5.0) - 24.0).abs() < 1e-9);
        assert!((gamma(0.5) - std::f64::consts::PI.sqrt()).abs() < 1e-13);
        assert!((erf(1.0) - 0.842_700_792_949_714_9).abs() < 1e-15);
        assert!((erfc(3.0) - 2.209_049_699_858_544e-5).abs() < 1e-18);
        assert!((zeta(2.0) - std::f64::consts::PI.powi(2) / 6.0).abs() < 1e-13);
        assert!((zeta(3.0) - 1.202_056_903_159_594_3).abs() < 1e-13);
        assert_eq!(bernoulli(2), BigRational::new(1.into(), 6.into()));
        assert_eq!(bernoulli(12), BigRational::new((-691).into(), 2730.into()));
        assert_eq!(sym::affichage::afficher(&zeta_pair(1)), "π²/6");
    }

    #[test]
    fn racines() {
        assert_eq!(racine_valeur(&Value::Int(8)).unwrap().to_display(), "2√2");
        assert_eq!(racine_valeur(&Value::Int(9)).unwrap().to_display(), "3");
        assert_eq!(racine_n(&Value::Int(-27), 3).unwrap().to_display(), "-3");
        assert_eq!(racine(&Value::Int(-4)).unwrap().to_display(), "2i");
        assert_eq!(racine(&Value::Int(16)).unwrap().to_display(), "4.0");
    }
}
