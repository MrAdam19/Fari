//! Tour des nombres de Fari : entiers sans limite, fractions exactes, réels
//! (flottants), complexes.
//!
//! - `Value::Int(i64)` reste le cas rapide. Un calcul qui déborde passe en
//!   `Value::Grand` (entier sans limite) au lieu de boucler (`2 ** 64` donnait
//!   0) ; un `Grand` qui retient dans `i64` redevient `Int`. Les deux ont le
//!   type « entier ».
//! - `Value::Fraction` : rationnel exact, jamais entier (`6/3` redevient
//!   l'entier 2), dénominateur positif.
//! - `Value::Float` : réel approché.
//! - `Value::Complexe` : parties réelle et imaginaire flottantes.
//!
//! Un calcul entre deux types prend le plus large : entier < fraction < réel
//! < complexe. `/` entre entiers reste une division décimale (`7 / 2` vaut
//! 3.5) ; elle est exacte dès qu'une fraction y entre.

use std::cmp::Ordering;
use std::sync::Arc;

use num_bigint::BigInt;
use num_complex::Complex64;
use num_integer::Integer;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero, FromPrimitive};

use crate::ast::BinOp;
use crate::error::{FariError, FariResult};
use crate::value::Value;

/// Taille maximale (en bits) d'un entier calculé par `**` : au-delà, le calcul
/// prendrait des minutes et des gigaoctets.
pub const BITS_MAX: u64 = 64_000_000;

// ─── Construction et normalisation ───────────────────────────────────────

/// Entier sans limite, rangé en `Int` s'il tient dans `i64`.
pub fn entier(n: BigInt) -> Value {
    match n.to_i64() {
        Some(i) => Value::Int(i),
        None => Value::Grand(Arc::new(n)),
    }
}

/// Rationnel exact : entier s'il l'est.
pub fn rationnel(q: BigRational) -> Value {
    if q.is_integer() { entier(q.to_integer()) } else { Value::Fraction(Arc::new(q)) }
}

/// Fraction `n/d` réduite ; erreur si `d` est nul.
pub fn fraction(n: BigInt, d: BigInt) -> FariResult<Value> {
    if d.is_zero() { return Err(FariError::new("Fraction : dénominateur nul (division par zéro).")); }
    Ok(rationnel(BigRational::new(n, d)))
}

/// Complexe ; reste complexe même si sa partie imaginaire est nulle.
pub fn complexe(re: f64, im: f64) -> Value {
    Value::Complexe(Complex64::new(re, im))
}

// ─── Lecture ─────────────────────────────────────────────────────────────

/// Rang dans la tour : 0 entier, 1 fraction, 2 réel, 3 complexe.
pub fn rang(v: &Value) -> Option<u8> {
    match v {
        Value::Int(_) | Value::Grand(_) => Some(0),
        Value::Fraction(_) => Some(1),
        Value::Float(_) => Some(2),
        Value::Complexe(_) => Some(3),
        _ => None,
    }
}

pub fn est_nombre(v: &Value) -> bool { rang(v).is_some() }

/// Nombre réel (pas complexe).
pub fn est_reel(v: &Value) -> bool { matches!(rang(v), Some(0..=2)) }

/// Nombre exact (entier ou fraction).
pub fn est_exact(v: &Value) -> bool { matches!(rang(v), Some(0 | 1)) }

pub fn est_entier(v: &Value) -> bool { matches!(v, Value::Int(_) | Value::Grand(_)) }

pub fn grand(v: &Value) -> Option<BigInt> {
    match v {
        Value::Int(n) => Some(BigInt::from(*n)),
        Value::Grand(n) => Some((**n).clone()),
        Value::Bool(b) => Some(BigInt::from(*b as i64)),
        _ => None,
    }
}

pub fn exact(v: &Value) -> Option<BigRational> {
    match v {
        Value::Int(n) => Some(BigRational::from_integer(BigInt::from(*n))),
        Value::Grand(n) => Some(BigRational::from_integer((**n).clone())),
        Value::Fraction(q) => Some((**q).clone()),
        _ => None,
    }
}

pub fn reel(v: &Value) -> Option<f64> {
    match v {
        Value::Int(n) => Some(*n as f64),
        Value::Grand(n) => Some(grand_vers_f64(n)),
        Value::Fraction(q) => Some(rationnel_vers_f64(q)),
        Value::Float(f) => Some(*f),
        Value::Bool(b) => Some(*b as i64 as f64),
        _ => None,
    }
}

pub fn complexe_de(v: &Value) -> Option<Complex64> {
    match v {
        Value::Complexe(c) => Some(*c),
        _ => reel(v).map(|r| Complex64::new(r, 0.0)),
    }
}

pub fn grand_vers_f64(n: &BigInt) -> f64 {
    n.to_f64().unwrap_or(if n.is_negative() { f64::NEG_INFINITY } else { f64::INFINITY })
}

/// Valeur approchée d'un rationnel, juste même quand numérateur et
/// dénominateur dépassent tous deux les flottants.
pub fn rationnel_vers_f64(q: &BigRational) -> f64 {
    if let (Some(n), Some(d)) = (q.numer().to_f64(), q.denom().to_f64()) {
        if n.is_finite() && d.is_finite() { return n / d; }
    }
    // Décalage : garder ~64 bits significatifs du quotient.
    let bn = q.numer().bits() as i64;
    let bd = q.denom().bits() as i64;
    let decal = bn - bd - 64;
    let (n, d) = if decal > 0 {
        (q.numer().clone(), q.denom() << (decal as usize))
    } else {
        (q.numer() << ((-decal) as usize), q.denom().clone())
    };
    let quotient = (n / d).to_f64().unwrap_or(f64::NAN);
    quotient * 2f64.powi(decal.clamp(-2000, 2000) as i32)
}

/// Rationnel exact égal à un flottant fini (`0.1` → 3602879701896397/36028797018963968).
pub fn f64_vers_rationnel(f: f64) -> Option<BigRational> {
    BigRational::from_float(f)
}

/// Fraction la plus simple à `tol` près (fractions continues) : `0.1` → 1/10.
pub fn f64_vers_fraction_simple(f: f64, tol: f64) -> Option<BigRational> {
    if !f.is_finite() { return None; }
    let signe = if f < 0.0 { -1 } else { 1 };
    let x0 = f.abs();
    let (mut h0, mut h1) = (BigInt::zero(), BigInt::one());
    let (mut k0, mut k1) = (BigInt::one(), BigInt::zero());
    let mut x = x0;
    for _ in 0..64 {
        let a = x.floor();
        let ab = BigInt::from_f64(a)?;
        let h2 = &ab * &h1 + &h0;
        let k2 = &ab * &k1 + &k0;
        h0 = std::mem::replace(&mut h1, h2);
        k0 = std::mem::replace(&mut k1, k2);
        let approx = h1.to_f64().unwrap_or(f64::INFINITY) / k1.to_f64().unwrap_or(f64::INFINITY);
        if (approx - x0).abs() <= tol * x0.max(1.0) { break; }
        let reste = x - a;
        if reste < 1e-300 { break; }
        x = 1.0 / reste;
    }
    Some(BigRational::new(h1 * signe, k1))
}

// ─── Affichage ───────────────────────────────────────────────────────────

/// Réel comme Fari l'a toujours affiché : `2.0`, `0.3333333333`, `inf`.
pub fn fmt_reel(f: f64) -> String {
    if !f.is_finite() { return format!("{}", f); }
    if f.fract() == 0.0 {
        return if f.abs() < 1e16 { format!("{:.1}", f) } else { format!("{:e}", f) };
    }
    if f.abs() < 1e-5 {
        // Très petit : notation scientifique plutôt que « 0 ».
        let s = format!("{:.9e}", f);
        let (mant, exp) = s.split_once('e').unwrap_or((&s, "0"));
        let mant = mant.trim_end_matches('0').trim_end_matches('.');
        return format!("{}e{}", mant, exp);
    }
    // 10 décimales au plus, zéros de fin retirés.
    let s = format!("{:.10}", f);
    let s = s.trim_end_matches('0');
    let s = s.trim_end_matches('.');
    if s.is_empty() || s == "-" || s == "-0" { "0.0".to_string() } else { s.to_string() }
}

/// Partie de complexe : sans `.0` pour une valeur entière.
fn fmt_partie(x: f64) -> String {
    if x.is_finite() && x.fract() == 0.0 && x.abs() < 1e15 { format!("{}", x as i64) } else { fmt_reel(x) }
}

pub fn fmt_complexe(c: &Complex64) -> String {
    let (re, im) = (c.re, c.im);
    let im_txt = |v: f64| if v == 1.0 { "i".to_string() } else { format!("{}i", fmt_partie(v)) };
    // Partie imaginaire nulle (i² = -1) : le réel seul.
    if im == 0.0 { return fmt_partie(re); }
    if re == 0.0 {
        return if im == -1.0 { "-i".to_string() } else { im_txt(im) };
    }
    if im < 0.0 || (im == 0.0 && im.is_sign_negative()) {
        format!("{} - {}", fmt_partie(re), im_txt(-im))
    } else if im.is_nan() {
        format!("{} + NaN i", fmt_partie(re))
    } else {
        format!("{} + {}", fmt_partie(re), im_txt(im))
    }
}

pub fn fmt_fraction(q: &BigRational) -> String {
    format!("{}/{}", q.numer(), q.denom())
}

// ─── Opérations ──────────────────────────────────────────────────────────

fn err(msg: impl Into<String>) -> FariError { FariError::new(msg) }

/// Opération arithmétique entre deux nombres ; `None` si l'un des deux n'en est
/// pas un (texte, liste… : l'appelant garde son comportement).
/// Littéral exact du code source : « 123…» ou « n/d » (signe admis).
pub fn litteral(s: &str) -> FariResult<Value> {
    let lire = |t: &str| t.parse::<BigInt>().map_err(|_| err(format!("Nombre invalide : « {s} »")));
    match s.split_once('/') {
        Some((n, d)) => fraction(lire(n)?, lire(d)?),
        None => Ok(entier(lire(s)?)),
    }
}

pub fn operer(op: &BinOp, a: &Value, b: &Value) -> Option<FariResult<Value>> {
    let (ra, rb) = (rang(a)?, rang(b)?);
    Some(match ra.max(rb) {
        0 => operer_entiers(op, a, b),
        1 => operer_rationnels(op, exact(a)?, exact(b)?),
        2 => operer_reels(op, reel(a)?, reel(b)?, a, b),
        _ => operer_complexes(op, complexe_de(a)?, complexe_de(b)?),
    })
}

fn operer_entiers(op: &BinOp, a: &Value, b: &Value) -> FariResult<Value> {
    if let (Value::Int(x), Value::Int(y)) = (a, b) {
        let (x, y) = (*x, *y);
        let rapide = match op {
            BinOp::Add => x.checked_add(y).map(Value::Int),
            BinOp::Sub => x.checked_sub(y).map(Value::Int),
            BinOp::Mul => x.checked_mul(y).map(Value::Int),
            BinOp::Div => {
                if y == 0 { return Err(err("Division par zéro.")); }
                return Ok(Value::Float(x as f64 / y as f64));
            }
            BinOp::FloorDiv => {
                if y == 0 { return Err(err("Division entière par zéro.")); }
                x.checked_div_euclid(y).map(|_| Value::Int(Integer::div_floor(&x, &y)))
            }
            BinOp::Mod => {
                if y == 0 { return Err(err("Modulo par zéro.")); }
                x.checked_rem_euclid(y).map(|_| Value::Int(x.mod_floor(&y)))
            }
            BinOp::Pow => {
                if y < 0 {
                    if x == 0 { return Err(err("Division par zéro (0 à une puissance négative).")); }
                    return Ok(Value::Float(fari_commun::nombres::puissance(x as f64, y as f64)));
                }
                u32::try_from(y).ok().and_then(|e| x.checked_pow(e)).map(Value::Int)
            }
            _ => return Err(err("Opération inconnue sur des entiers.")),
        };
        if let Some(v) = rapide { return Ok(v); }
    }
    // Cas général (ou débordement) : entiers sans limite.
    let (x, y) = (grand(a).unwrap_or_default(), grand(b).unwrap_or_default());
    Ok(match op {
        BinOp::Add => entier(x + y),
        BinOp::Sub => entier(x - y),
        BinOp::Mul => entier(x * y),
        BinOp::Div => {
            if y.is_zero() { return Err(err("Division par zéro.")); }
            Value::Float(rationnel_vers_f64(&BigRational::new(x, y)))
        }
        BinOp::FloorDiv => {
            if y.is_zero() { return Err(err("Division entière par zéro.")); }
            entier(x.div_floor(&y))
        }
        BinOp::Mod => {
            if y.is_zero() { return Err(err("Modulo par zéro.")); }
            entier(x.mod_floor(&y))
        }
        BinOp::Pow => puissance_entiere(&x, &y)?,
        _ => return Err(err("Opération inconnue sur des entiers.")),
    })
}

/// `x ** y` exact pour `y ≥ 0` ; réel pour `y < 0` (comme `2 ** -1` = 0.5).
fn puissance_entiere(x: &BigInt, y: &BigInt) -> FariResult<Value> {
    if y.is_negative() {
        if x.is_zero() { return Err(err("Division par zéro (0 à une puissance négative).")); }
        return Ok(Value::Float(fari_commun::nombres::puissance(grand_vers_f64(x), grand_vers_f64(y))));
    }
    // Bases qui ne grandissent pas.
    if x.is_zero() { return Ok(Value::Int(if y.is_zero() { 1 } else { 0 })); }
    if x.is_one() { return Ok(Value::Int(1)); }
    if *x == BigInt::from(-1) { return Ok(Value::Int(if y.is_even() { 1 } else { -1 })); }
    let e = y.to_u64().filter(|e| e.saturating_mul(x.bits()) <= BITS_MAX)
        .ok_or_else(|| err(format!("Puissance trop grande : le résultat dépasserait {} chiffres.", BITS_MAX * 3 / 10)))?;
    Ok(entier(num_traits::pow::Pow::pow(x, e)))
}

fn operer_rationnels(op: &BinOp, x: BigRational, y: BigRational) -> FariResult<Value> {
    Ok(match op {
        BinOp::Add => rationnel(x + y),
        BinOp::Sub => rationnel(x - y),
        BinOp::Mul => rationnel(x * y),
        BinOp::Div => {
            if y.is_zero() { return Err(err("Division par zéro.")); }
            rationnel(x / y)
        }
        BinOp::FloorDiv => {
            if y.is_zero() { return Err(err("Division entière par zéro.")); }
            entier((x / y).floor().to_integer())
        }
        BinOp::Mod => {
            if y.is_zero() { return Err(err("Modulo par zéro.")); }
            let q = (&x / &y).floor();
            rationnel(x - y * q)
        }
        BinOp::Pow => {
            if y.is_integer() {
                let e = y.to_integer();
                if x.is_zero() && e.is_negative() { return Err(err("Division par zéro (0 à une puissance négative).")); }
                let n = e.abs().to_u64().filter(|n| n.saturating_mul(x.numer().bits().max(x.denom().bits())) <= BITS_MAX)
                    .ok_or_else(|| err("Puissance trop grande."))?;
                let p = num_traits::pow::Pow::pow(&x, n);
                rationnel(if e.is_negative() { p.recip() } else { p })
            } else {
                return operer_reels(op, rationnel_vers_f64(&x), rationnel_vers_f64(&y), &Value::Null, &Value::Null);
            }
        }
        _ => return Err(err("Opération inconnue sur des fractions.")),
    })
}

fn operer_reels(op: &BinOp, x: f64, y: f64, a: &Value, b: &Value) -> FariResult<Value> {
    Ok(Value::Float(match op {
        BinOp::Add => x + y,
        BinOp::Sub => x - y,
        BinOp::Mul => x * y,
        BinOp::Div => {
            if y == 0.0 { return Err(err("Division par zéro.")); }
            x / y
        }
        BinOp::FloorDiv => {
            if y == 0.0 { return Err(err("Division entière par zéro.")); }
            let q = (x / y).floor();
            // Comme avant : un entier quand il tient.
            return Ok(if q.abs() < 9.2e18 { Value::Int(q as i64) } else { Value::Float(q) });
        }
        BinOp::Mod => {
            if y == 0.0 { return Err(err("Modulo par zéro.")); }
            let r = x % y;
            if r != 0.0 && (r < 0.0) != (y < 0.0) { r + y } else { r }
        }
        BinOp::Pow => {
            if x == 0.0 && y < 0.0 { return Err(err("Division par zéro (0 à une puissance négative).")); }
            // Base négative, exposant non entier : valeur principale complexe.
            if x < 0.0 && y.fract() != 0.0 && y.is_finite() {
                let _ = (a, b);
                let c = Complex64::new(x, 0.0).powf(y);
                return Ok(Value::Complexe(nettoyer(c)));
            }
            fari_commun::nombres::puissance(x, y)
        }
        _ => return Err(err("Opération inconnue sur des réels.")),
    }))
}

/// Efface les résidus d'arrondi (`1e-17`) d'une partie quand l'autre est grande.
pub fn nettoyer(c: Complex64) -> Complex64 {
    let echelle = c.re.abs().max(c.im.abs());
    let net = |x: f64| if x.abs() < echelle * 1e-15 { 0.0 } else { x };
    Complex64::new(net(c.re), net(c.im))
}

fn operer_complexes(op: &BinOp, x: Complex64, y: Complex64) -> FariResult<Value> {
    Ok(Value::Complexe(match op {
        BinOp::Add => x + y,
        BinOp::Sub => x - y,
        BinOp::Mul => x * y,
        BinOp::Div => {
            if y.is_zero() { return Err(err("Division par zéro.")); }
            x / y
        }
        BinOp::Pow => {
            if x.is_zero() {
                if y.re > 0.0 { Complex64::new(0.0, 0.0) }
                else if y.is_zero() { Complex64::new(1.0, 0.0) }
                else { return Err(err("Division par zéro (0 à une puissance négative).")); }
            } else if y.im == 0.0 && y.re.fract() == 0.0 && y.re.abs() <= 1024.0 {
                // Puissance entière : multiplications exactes (i² = -1 tout rond).
                let mut r = Complex64::new(1.0, 0.0);
                let mut base = if y.re < 0.0 { x.inv() } else { x };
                let mut n = y.re.abs() as u32;
                while n > 0 {
                    if n & 1 == 1 { r *= base; }
                    base *= base;
                    n >>= 1;
                }
                r
            } else {
                nettoyer(x.powc(y))
            }
        }
        BinOp::FloorDiv | BinOp::Mod => return Err(err("« // » et « % » ne s'appliquent pas aux complexes.")),
        _ => return Err(err("Opération inconnue sur des complexes.")),
    }))
}

/// `-x` pour un nombre.
pub fn oppose(v: &Value) -> Option<Value> {
    Some(match v {
        Value::Int(n) => n.checked_neg().map(Value::Int).unwrap_or_else(|| entier(-BigInt::from(*n))),
        Value::Grand(n) => entier(-(**n).clone()),
        Value::Fraction(q) => Value::Fraction(Arc::new(-(**q).clone())),
        Value::Float(f) => Value::Float(-f),
        Value::Complexe(c) => Value::Complexe(-c),
        _ => return None,
    })
}

/// Égalité numérique ; `None` si l'un des deux n'est pas un nombre.
pub fn egal(a: &Value, b: &Value) -> Option<bool> {
    let (ra, rb) = (rang(a)?, rang(b)?);
    Some(match ra.max(rb) {
        0 => grand(a) == grand(b),
        1 => exact(a) == exact(b),
        2 => reel(a) == reel(b),
        _ => complexe_de(a) == complexe_de(b),
    })
}

/// Comparaison de deux réels ; `None` si l'un n'est pas un nombre réel.
pub fn comparer(a: &Value, b: &Value) -> Option<FariResult<Ordering>> {
    let (ra, rb) = (rang(a)?, rang(b)?);
    if ra == 3 || rb == 3 {
        return Some(Err(err("Les nombres complexes ne se comparent pas (< >) : comparer leurs modules.")));
    }
    Some(Ok(match ra.max(rb) {
        0 => grand(a)?.cmp(&grand(b)?),
        1 => exact(a)?.cmp(&exact(b)?),
        _ => {
            let (x, y) = (reel(a)?, reel(b)?);
            // Comparaison exacte réel ↔ exact quand le réel est fini.
            match (ra, rb, x.is_finite() && y.is_finite()) {
                (0 | 1, 2, true) => exact(a)?.cmp(&f64_vers_rationnel(y)?),
                (2, 0 | 1, true) => f64_vers_rationnel(x)?.cmp(&exact(b)?),
                _ => x.partial_cmp(&y).unwrap_or(Ordering::Equal),
            }
        }
    }))
}

/// Valeur absolue (module pour un complexe).
pub fn absolu(v: &Value) -> Option<Value> {
    Some(match v {
        Value::Int(n) => n.checked_abs().map(Value::Int).unwrap_or_else(|| entier(BigInt::from(*n).abs())),
        Value::Grand(n) => entier(n.abs()),
        Value::Fraction(q) => Value::Fraction(Arc::new(q.abs())),
        Value::Float(f) => Value::Float(f.abs()),
        Value::Complexe(c) => Value::Float(c.norm()),
        _ => return None,
    })
}

/// Signe : -1, 0 ou 1.
pub fn signe(v: &Value) -> Option<i64> {
    Some(match v {
        Value::Int(n) => n.signum(),
        Value::Grand(n) => if n.is_negative() { -1 } else { 1 },
        Value::Fraction(q) => if q.is_negative() { -1 } else { 1 },
        Value::Float(f) => if *f > 0.0 { 1 } else if *f < 0.0 { -1 } else { 0 },
        _ => return None,
    })
}

pub fn est_zero(v: &Value) -> bool {
    match v {
        Value::Int(n) => *n == 0,
        Value::Float(f) => *f == 0.0,
        Value::Complexe(c) => c.is_zero(),
        _ => false,
    }
}

/// Arrondi vers un entier selon `mode` : plancher, plafond, plus proche, tronqué.
pub fn arrondi_entier(v: &Value, mode: Arrondi) -> Option<Value> {
    Some(match v {
        Value::Int(_) | Value::Grand(_) => v.clone(),
        Value::Fraction(q) => entier(match mode {
            Arrondi::Plancher => q.floor(),
            Arrondi::Plafond => q.ceil(),
            Arrondi::Proche => q.round(),
            Arrondi::Tronque => q.trunc(),
        }.to_integer()),
        Value::Float(f) => {
            let r = match mode {
                Arrondi::Plancher => fari_commun::nombres::plancher(*f),
                Arrondi::Plafond => fari_commun::nombres::plafond(*f),
                Arrondi::Proche => fari_commun::nombres::arrondi(*f),
                Arrondi::Tronque => fari_commun::nombres::troncature(*f),
            };
            if !r.is_finite() { return Some(Value::Float(r)); }
            match fari_commun::nombres::entier_de_reel(r) { Ok(n) => Value::Int(n), Err(n) => entier(n) }
        }
        _ => return None,
    })
}

#[derive(Clone, Copy)]
pub enum Arrondi { Plancher, Plafond, Proche, Tronque }

/// Lit un entier écrit en base 10 (littéral trop grand pour `i64`).
pub fn lire_entier(texte: &str) -> Option<Value> {
    let propre: String = texte.chars().filter(|c| *c != '_').collect();
    propre.parse::<BigInt>().ok().map(entier)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn i(n: i64) -> Value { Value::Int(n) }

    #[test]
    fn debordement_passe_en_grand() {
        let v = operer(&BinOp::Add, &i(i64::MAX), &i(1)).unwrap().unwrap();
        assert_eq!(v.to_display(), "9223372036854775808");
        let v = operer(&BinOp::Pow, &i(2), &i(64)).unwrap().unwrap();
        assert_eq!(v.to_display(), "18446744073709551616");
        // Et revient en Int.
        let w = operer(&BinOp::Sub, &v, &v).unwrap().unwrap();
        assert!(matches!(w, Value::Int(0)));
    }

    #[test]
    fn fractions_exactes() {
        let tiers = fraction(BigInt::from(1), BigInt::from(3)).unwrap();
        let sixieme = fraction(BigInt::from(1), BigInt::from(6)).unwrap();
        assert_eq!(operer(&BinOp::Add, &tiers, &sixieme).unwrap().unwrap().to_display(), "1/2");
        assert!(matches!(operer(&BinOp::Mul, &tiers, &i(3)).unwrap().unwrap(), Value::Int(1)));
    }

    #[test]
    fn division_entiere_reste_decimale() {
        assert_eq!(operer(&BinOp::Div, &i(7), &i(2)).unwrap().unwrap().to_display(), "3.5");
    }

    #[test]
    fn complexes() {
        let c = complexe(0.0, 1.0);
        assert_eq!(operer(&BinOp::Mul, &c, &c).unwrap().unwrap().to_display(), "-1");
        assert_eq!(fmt_complexe(&Complex64::new(3.0, -2.0)), "3 - 2i");
        assert_eq!(fmt_complexe(&Complex64::new(0.0, -1.0)), "-i");
    }

    #[test]
    fn rationnel_vers_f64_enorme() {
        let q = BigRational::new(BigInt::from(10).pow(400u32), BigInt::from(3) * BigInt::from(10).pow(399u32));
        assert!((rationnel_vers_f64(&q) - 10.0 / 3.0).abs() < 1e-12);
    }

    #[test]
    fn fraction_simple() {
        assert_eq!(f64_vers_fraction_simple(0.1, 1e-12).unwrap(), BigRational::new(1.into(), 10.into()));
        assert_eq!(f64_vers_fraction_simple(-0.75, 1e-12).unwrap(), BigRational::new((-3).into(), 4.into()));
    }
}
