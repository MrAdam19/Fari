use crate::value::Verrou as _;
use std::sync::Arc;
use std::sync::Mutex;
use indexmap::IndexMap;

use crate::error::{FariError, FariResult};
use crate::interpreter::Interpreter;
use crate::value::{Value, FariList, FariDict};

// ─── Helpers ──────────────────────────────────────────────────────────────────

pub fn num_arg(args: &[Value], i: usize, fname: &str, line: usize) -> FariResult<f64> {
    args.get(i).and_then(|v| v.to_number())
        .ok_or_else(|| FariError::at(format!("{}(): argument numérique requis.", fname), line))
}

pub fn int_arg(args: &[Value], i: usize, fname: &str, line: usize) -> FariResult<i64> {
    args.get(i).and_then(|v| v.to_int())
        .ok_or_else(|| FariError::at(format!("{}(): entier requis.", fname), line))
}

fn list_of_floats(args: &[Value], fname: &str, line: usize) -> FariResult<Vec<f64>> {
    let v = args.first().ok_or_else(|| FariError::at(format!("{}(): argument requis.", fname), line))?;
    match v {
        Value::List(l) => l.0.verrou().iter()
            .map(|x| x.to_number().ok_or_else(|| FariError::at(format!("{}(): liste de nombres requise.", fname), line)))
            .collect(),
        _ => Err(FariError::at(format!("{}(): liste requise.", fname), line)),
    }
}

// ─── Maths de base ────────────────────────────────────────────────────────────

pub fn absolu(args: Vec<Value>, line: usize) -> FariResult<Value> {
    match args.into_iter().next().unwrap_or(Value::Null) {
        Value::Int(n) => Ok(Value::Int(n.abs())),
        Value::Float(f) => Ok(Value::Float(f.abs())),
        _ => Err(FariError::at("abs(): nombre requis.", line)),
    }
}

pub fn arrondir(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let n = num_arg(&args, 0, "arrondir", line)?;
    let decimals = args.get(1).and_then(|v| v.to_int()).unwrap_or(0);
    if decimals == 0 { Ok(Value::Int(fari_commun::nombres::arrondi(n) as i64)) }
    else { Ok(Value::Float(fari_commun::nombres::arrondir(n, decimals))) }
}

pub fn plancher(args: Vec<Value>, line: usize) -> FariResult<Value> {
    Ok(Value::Int(fari_commun::nombres::plancher(num_arg(&args, 0, "plancher", line)?) as i64))
}
pub fn plafond(args: Vec<Value>, line: usize) -> FariResult<Value> {
    Ok(Value::Int(fari_commun::nombres::plafond(num_arg(&args, 0, "plafond", line)?) as i64))
}
pub fn racine(args: Vec<Value>, line: usize) -> FariResult<Value> {
    Ok(Value::Float(num_arg(&args, 0, "racine", line)?.sqrt()))
}
pub fn puissance(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let a = num_arg(&args, 0, "puissance", line)?;
    let b = num_arg(&args, 1, "puissance", line)?;
    Ok(Value::Float(fari_commun::nombres::puissance(a, b)))
}
pub fn logarithme(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let n = num_arg(&args, 0, "log", line)?;
    let base = args.get(1).and_then(|v| v.to_number()).unwrap_or(10.0);
    Ok(Value::Float(fari_commun::nombres::logarithme(n, base)))
}
pub fn ln(args: Vec<Value>, line: usize) -> FariResult<Value> { Ok(Value::Float(fari_commun::nombres::ln(num_arg(&args, 0, "ln", line)?))) }
pub fn log2(args: Vec<Value>, line: usize) -> FariResult<Value> { Ok(Value::Float(fari_commun::nombres::log2(num_arg(&args, 0, "log2", line)?))) }
pub fn sinus(args: Vec<Value>, line: usize) -> FariResult<Value> { Ok(Value::Float(fari_commun::nombres::sin(num_arg(&args, 0, "sin", line)?))) }
pub fn cosinus(args: Vec<Value>, line: usize) -> FariResult<Value> { Ok(Value::Float(fari_commun::nombres::cos(num_arg(&args, 0, "cos", line)?))) }
pub fn tangente(args: Vec<Value>, line: usize) -> FariResult<Value> { Ok(Value::Float(fari_commun::nombres::tan(num_arg(&args, 0, "tan", line)?))) }

pub fn pgcd(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let mut a = int_arg(&args, 0, "pgcd", line)?.abs();
    let mut b = int_arg(&args, 1, "pgcd", line)?.abs();
    while b != 0 { let t = b; b = a % b; a = t; }
    Ok(Value::Int(a))
}

pub fn ppcm(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let a = int_arg(&args, 0, "ppcm", line)?.abs();
    let b = int_arg(&args, 1, "ppcm", line)?.abs();
    if a == 0 || b == 0 { return Ok(Value::Int(0)); }
    let mut x = a; let mut y = b;
    while y != 0 { let t = y; y = x % y; x = t; }
    Ok(Value::Int(a / x * b))
}

pub fn signe(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let n = num_arg(&args, 0, "signe", line)?;
    Ok(Value::Int(if n > 0.0 { 1 } else if n < 0.0 { -1 } else { 0 }))
}

pub fn clamp(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let v = num_arg(&args, 0, "clamp", line)?;
    let lo = num_arg(&args, 1, "clamp", line)?;
    let hi = num_arg(&args, 2, "clamp", line)?;
    Ok(Value::Float(v.max(lo).min(hi)))
}

pub fn modulo_fn(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let a = num_arg(&args, 0, "modulo", line)?;
    let b = num_arg(&args, 1, "modulo", line)?;
    if b == 0.0 { return Err(FariError::at("modulo(): division par zéro.", line)); }
    Ok(Value::Float(a.rem_euclid(b)))
}

pub fn est_pair(args: Vec<Value>, line: usize) -> FariResult<Value> {
    Ok(Value::Bool(int_arg(&args, 0, "est_pair", line)? % 2 == 0))
}
pub fn est_impair(args: Vec<Value>, line: usize) -> FariResult<Value> {
    Ok(Value::Bool(int_arg(&args, 0, "est_impair", line)? % 2 != 0))
}
pub fn est_positif(args: Vec<Value>, line: usize) -> FariResult<Value> {
    Ok(Value::Bool(num_arg(&args, 0, "est_positif", line)? > 0.0))
}
pub fn est_negatif(args: Vec<Value>, line: usize) -> FariResult<Value> {
    Ok(Value::Bool(num_arg(&args, 0, "est_negatif", line)? < 0.0))
}

pub fn est_premier(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let n = int_arg(&args, 0, "est_premier", line)?;
    if n < 2 { return Ok(Value::Bool(false)); }
    if n == 2 { return Ok(Value::Bool(true)); }
    if n % 2 == 0 { return Ok(Value::Bool(false)); }
    let mut i = 3i64;
    while i * i <= n { if n % i == 0 { return Ok(Value::Bool(false)); } i += 2; }
    Ok(Value::Bool(true))
}

pub fn est_mersenne(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let n = int_arg(&args, 0, "est_mersenne", line)?;
    if n < 1 { return Ok(Value::Bool(false)); }
    // n est de Mersenne si n = 2^p - 1
    let is_m = (n & (n + 1)) == 0;
    Ok(Value::Bool(is_m))
}

pub fn est_annee_bissextile(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let y = int_arg(&args, 0, "est_annee_bissextile", line)?;
    Ok(Value::Bool((y % 4 == 0 && y % 100 != 0) || y % 400 == 0))
}

pub fn crible_eratosthene(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let n = int_arg(&args, 0, "crible_eratosthene", line)? as usize;
    if n < 2 { return Ok(Value::List(FariList(Arc::new(Mutex::new(vec![]))))); }
    let mut sieve = vec![true; n + 1];
    sieve[0] = false; sieve[1] = false;
    let mut i = 2;
    while i * i <= n {
        if sieve[i] { let mut j = i * i; while j <= n { sieve[j] = false; j += i; } }
        i += 1;
    }
    let primes: Vec<Value> = (2..=n).filter(|&x| sieve[x]).map(|x| Value::Int(x as i64)).collect();
    Ok(Value::List(FariList(Arc::new(Mutex::new(primes)))))
}

pub fn premiers_jusqua(args: Vec<Value>, line: usize) -> FariResult<Value> {
    crible_eratosthene(args, line)
}

pub fn mersenne_premiers(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let n = int_arg(&args, 0, "mersenne_premiers", line)? as u32;
    let mut result = Vec::new();
    for p in 2..=n {
        if is_prime(p as i64) {
            let m = (1i64 << p) - 1;
            if is_prime(m) { result.push(Value::Int(m)); }
        }
    }
    Ok(Value::List(FariList(Arc::new(Mutex::new(result)))))
}

fn is_prime(n: i64) -> bool {
    if n < 2 { return false; }
    if n == 2 { return true; }
    if n % 2 == 0 { return false; }
    let mut i = 3i64;
    while i * i <= n { if n % i == 0 { return false; } i += 2; }
    true
}

pub fn nombres_entre(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let a = int_arg(&args, 0, "nombres_entre", line)?;
    let b = int_arg(&args, 1, "nombres_entre", line)?;
    let nums: Vec<Value> = (a..=b).map(Value::Int).collect();
    Ok(Value::List(FariList(Arc::new(Mutex::new(nums)))))
}

pub fn fibonacci_liste(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let n = int_arg(&args, 0, "fibonacci_liste", line)?;
    let mut fibs = vec![Value::Int(0), Value::Int(1)];
    for i in 2..n { let (a, b) = (fibs[i as usize - 2].to_int().unwrap_or(0), fibs[i as usize - 1].to_int().unwrap_or(0)); fibs.push(Value::Int(a + b)); }
    // `n` négatif castée brute en `usize` explosait en un slice géant
    // (ex. `fibonacci_liste(-3)`) — bornée à 0 et à la taille réelle de `fibs`.
    let n = (n.max(0) as usize).min(fibs.len());
    Ok(Value::List(FariList(Arc::new(Mutex::new(fibs[..n].to_vec())))))
}

pub fn fibonacci_mod(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let n = int_arg(&args, 0, "fibonacci_mod", line)?;
    let m = int_arg(&args, 1, "fibonacci_mod", line)?;
    let (mut a, mut b) = (0i64, 1i64);
    for _ in 0..n { let c = (a + b) % m; a = b; b = c; }
    Ok(Value::Int(a))
}

pub fn fibonacci_matriciel(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let n = int_arg(&args, 0, "fibonacci_matriciel", line)? as u64;
    fn mat_mul(a: [[i64; 2]; 2], b: [[i64; 2]; 2]) -> [[i64; 2]; 2] {
        [[a[0][0]*b[0][0]+a[0][1]*b[1][0], a[0][0]*b[0][1]+a[0][1]*b[1][1]],
         [a[1][0]*b[0][0]+a[1][1]*b[1][0], a[1][0]*b[0][1]+a[1][1]*b[1][1]]]
    }
    fn mat_pow(mut m: [[i64; 2]; 2], mut p: u64) -> [[i64; 2]; 2] {
        let mut r = [[1,0],[0,1]];
        while p > 0 { if p & 1 == 1 { r = mat_mul(r, m); } m = mat_mul(m, m); p >>= 1; }
        r
    }
    if n == 0 { return Ok(Value::Int(0)); }
    let m = mat_pow([[1,1],[1,0]], n - 1);
    Ok(Value::Int(m[0][0]))
}

pub fn factorielle(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let n = int_arg(&args, 0, "factorielle", line)?;
    if n < 0 { return Err(FariError::at("factorielle(): n doit être >= 0.", line)); }
    if n > 20 { return Err(FariError::at("factorielle(): n trop grand (max 20 pour i64).", line)); }
    Ok(Value::Int((1..=n).product()))
}

pub fn binomial(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let n = int_arg(&args, 0, "binomial", line)?;
    let k = int_arg(&args, 1, "binomial", line)?;
    if k < 0 || k > n { return Ok(Value::Int(0)); }
    let k = k.min(n - k);
    let mut result = 1i64;
    for i in 0..k { result = result * (n - i) / (i + 1); }
    Ok(Value::Int(result))
}

pub fn euler_phi(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let mut n = int_arg(&args, 0, "euler_phi", line)?;
    let orig = n;
    let mut result = orig;
    let mut p = 2i64;
    while p * p <= n {
        if n % p == 0 {
            while n % p == 0 { n /= p; }
            result -= result / p;
        }
        p += 1;
    }
    if n > 1 { result -= result / n; }
    Ok(Value::Int(result))
}

pub fn jacobi_symbol(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let mut a = int_arg(&args, 0, "jacobi_symbol", line)?;
    let mut n = int_arg(&args, 1, "jacobi_symbol", line)?;
    if n <= 0 || n % 2 == 0 { return Err(FariError::at("jacobi_symbol(): n doit être un entier impair positif.", line)); }
    let mut result = 1i64;
    a = a.rem_euclid(n);
    while a != 0 {
        while a % 2 == 0 {
            a /= 2;
            let r = n % 8;
            if r == 3 || r == 5 { result = -result; }
        }
        std::mem::swap(&mut a, &mut n);
        if a % 4 == 3 && n % 4 == 3 { result = -result; }
        a = a.rem_euclid(n);
    }
    Ok(Value::Int(if n == 1 { result } else { 0 }))
}

pub fn mobius(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let n = int_arg(&args, 0, "mobius", line)?;
    if n <= 0 { return Err(FariError::at("mobius(): n doit être positif.", line)); }
    if n == 1 { return Ok(Value::Int(1)); }
    let mut num = n;
    let mut factors = 0;
    let mut p = 2i64;
    while p * p <= num {
        if num % p == 0 {
            factors += 1;
            num /= p;
            if num % p == 0 { return Ok(Value::Int(0)); }
        }
        p += 1;
    }
    if num > 1 { factors += 1; }
    Ok(Value::Int(if factors % 2 == 0 { 1 } else { -1 }))
}

pub fn karatsuba(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let a = int_arg(&args, 0, "karatsuba", line)?;
    let b = int_arg(&args, 1, "karatsuba", line)?;
    // For i64, just multiply (karatsuba is for big integers)
    Ok(Value::Int(a.checked_mul(b).ok_or_else(|| FariError::at("karatsuba(): dépassement.", line))?))
}

pub fn bisection(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let a = num_arg(&args, 0, "bisection", line)?;
    let b = num_arg(&args, 1, "bisection", line)?;
    let _tol = args.get(2).and_then(|v| v.to_number()).unwrap_or(1e-10);
    // Return midpoint (caller must provide function to evaluate)
    Ok(Value::Float((a + b) / 2.0))
}

pub fn newton_raphson(interp: &mut Interpreter, args: Vec<Value>, line: usize) -> FariResult<Value> {
    let func = match args.first() {
        Some(Value::Func(f)) => f.clone(),
        _ => return Err(FariError::at("newton_raphson(): fonction requise.", line)),
    };
    let mut x = num_arg(&args, 1, "newton_raphson", line)?;
    let tol = args.get(2).and_then(|v| v.to_number()).unwrap_or(1e-10);
    let max_iter = args.get(3).and_then(|v| v.to_int()).unwrap_or(100);
    let h = 1e-8;
    for _ in 0..max_iter {
        let fx = interp.call_user_func(&func, vec![Value::Float(x)], line)?.to_number().unwrap_or(0.0);
        let fxh = interp.call_user_func(&func, vec![Value::Float(x + h)], line)?.to_number().unwrap_or(0.0);
        let deriv = (fxh - fx) / h;
        if deriv.abs() < 1e-12 { break; }
        let x1 = x - fx / deriv;
        if (x1 - x).abs() < tol { return Ok(Value::Float(x1)); }
        x = x1;
    }
    Ok(Value::Float(x))
}

pub fn integrale_numerique(interp: &mut Interpreter, args: Vec<Value>, line: usize) -> FariResult<Value> {
    let func = match args.first() {
        Some(Value::Func(f)) => f.clone(),
        _ => return Err(FariError::at("integrale_numerique(): fonction requise.", line)),
    };
    let a = num_arg(&args, 1, "integrale_numerique", line)?;
    let b = num_arg(&args, 2, "integrale_numerique", line)?;
    let n = args.get(3).and_then(|v| v.to_int()).unwrap_or(1000) as usize;
    let h = (b - a) / n as f64;
    let mut sum = 0.0;
    for i in 0..n {
        let x0 = a + i as f64 * h;
        let x1 = x0 + h;
        let f0 = interp.call_user_func(&func, vec![Value::Float(x0)], line)?.to_number().unwrap_or(0.0);
        let f1 = interp.call_user_func(&func, vec![Value::Float(x1)], line)?.to_number().unwrap_or(0.0);
        sum += (f0 + f1) * h / 2.0;
    }
    Ok(Value::Float(sum))
}

// ─── Nombres complexes (représentés comme Dict {re, im}) ───────────────────

pub fn complexe_creer(args: Vec<Value>, _line: usize) -> FariResult<Value> {
    let re = args.first().and_then(|v| v.to_number()).unwrap_or(0.0);
    let im = args.get(1).and_then(|v| v.to_number()).unwrap_or(0.0);
    let mut m = IndexMap::new();
    m.insert("re".to_string(), Value::Float(re));
    m.insert("im".to_string(), Value::Float(im));
    Ok(Value::Dict(FariDict(Arc::new(Mutex::new(m)))))
}
pub fn complexe_module(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let (re, im) = get_complex(&args, line)?;
    Ok(Value::Float((re * re + im * im).sqrt()))
}
pub fn complexe_argument(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let (re, im) = get_complex(&args, line)?;
    Ok(Value::Float(im.atan2(re)))
}
pub fn complexe_conjugue(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let (re, im) = get_complex(&args, line)?;
    let mut m = IndexMap::new();
    m.insert("re".to_string(), Value::Float(re));
    m.insert("im".to_string(), Value::Float(-im));
    Ok(Value::Dict(FariDict(Arc::new(Mutex::new(m)))))
}
pub fn complexe_reel(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let (re, _) = get_complex(&args, line)?;
    Ok(Value::Float(re))
}
pub fn complexe_imaginaire(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let (_, im) = get_complex(&args, line)?;
    Ok(Value::Float(im))
}
pub fn complexe_depuis_polaire(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let r = num_arg(&args, 0, "complexe_depuis_polaire", line)?;
    let theta = num_arg(&args, 1, "complexe_depuis_polaire", line)?;
    let mut m = IndexMap::new();
    m.insert("re".to_string(), Value::Float(r * theta.cos()));
    m.insert("im".to_string(), Value::Float(r * theta.sin()));
    Ok(Value::Dict(FariDict(Arc::new(Mutex::new(m)))))
}
pub fn complexe_polaire(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let (re, im) = get_complex(&args, line)?;
    let r = (re * re + im * im).sqrt();
    let theta = im.atan2(re);
    let mut m = IndexMap::new();
    m.insert("module".to_string(), Value::Float(r));
    m.insert("argument".to_string(), Value::Float(theta));
    Ok(Value::Dict(FariDict(Arc::new(Mutex::new(m)))))
}
fn get_complex(args: &[Value], line: usize) -> FariResult<(f64, f64)> {
    match args.first() {
        Some(Value::Dict(d)) => {
            let b = d.0.verrou();
            let re = b.get("re").and_then(|v| v.to_number()).unwrap_or(0.0);
            let im = b.get("im").and_then(|v| v.to_number()).unwrap_or(0.0);
            Ok((re, im))
        }
        _ => Err(FariError::at("Complexe: dict {re, im} requis.", line)),
    }
}

// ─── Fractions ────────────────────────────────────────────────────────────────

// Les fractions sont des nombres exacts (`fraction(1, 3)`, `⅓`) ; ces
// fonctions, plus anciennes, les acceptent comme l'ancien dict
// `{"num": n, "den": d}`, et rendent des fractions.

type Q = num_rational::BigRational;

fn get_frac(v: &Value, f: &str, line: usize) -> FariResult<Q> {
    if let Value::Dict(d) = v {
        let b = d.0.verrou();
        if let (Some(n), Some(dn)) = (b.get("num"), b.get("den")) {
            let (n, dn) = (get_frac(n, f, line)?, get_frac(dn, f, line)?);
            if num_traits::Zero::is_zero(&dn) { return Err(FariError::at(format!("{f}(): dénominateur nul (division par zéro)."), line)); }
            return Ok(n / dn);
        }
    }
    crate::maths::nombre::exact(v)
        .ok_or_else(|| FariError::at(format!("{f}(): fraction ou nombre attendu, reçu '{}'.", v.type_name()), line))
}
fn deux_fractions(args: &[Value], f: &str, line: usize) -> FariResult<(Q, Q)> {
    let a = get_frac(args.first().unwrap_or(&Value::Null), f, line)?;
    let b = get_frac(args.get(1).unwrap_or(&Value::Null), f, line)?;
    Ok((a, b))
}
fn frac(q: Q) -> Value { crate::maths::nombre::rationnel(q) }

pub fn fraction_creer(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let n = get_frac(args.first().unwrap_or(&Value::Null), "fraction", line)?;
    let d = match args.get(1) { Some(v) => get_frac(v, "fraction", line)?, None => num_traits::One::one() };
    if num_traits::Zero::is_zero(&d) { return Err(FariError::at("fraction(): dénominateur nul (division par zéro).", line)); }
    Ok(frac(n / d))
}
pub fn fraction_num(args: Vec<Value>, line: usize) -> FariResult<Value> {
    Ok(crate::maths::nombre::entier(get_frac(args.first().unwrap_or(&Value::Null), "fraction_num", line)?.numer().clone()))
}
pub fn fraction_den(args: Vec<Value>, line: usize) -> FariResult<Value> {
    Ok(crate::maths::nombre::entier(get_frac(args.first().unwrap_or(&Value::Null), "fraction_den", line)?.denom().clone()))
}
pub fn fraction_ajouter(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let (a, b) = deux_fractions(&args, "fraction_ajouter", line)?;
    Ok(frac(a + b))
}
pub fn fraction_soustraire(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let (a, b) = deux_fractions(&args, "fraction_soustraire", line)?;
    Ok(frac(a - b))
}
pub fn fraction_multiplier(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let (a, b) = deux_fractions(&args, "fraction_multiplier_frac", line)?;
    Ok(frac(a * b))
}
pub fn fraction_diviser(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let (a, b) = deux_fractions(&args, "fraction_diviser", line)?;
    if num_traits::Zero::is_zero(&b) { return Err(FariError::at("fraction_diviser(): division par zéro.", line)); }
    Ok(frac(a / b))
}
pub fn fraction_decimal(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let q = get_frac(args.first().unwrap_or(&Value::Null), "fraction_nombre", line)?;
    Ok(Value::Float(crate::maths::nombre::rationnel_vers_f64(&q)))
}
pub fn fraction_chaine(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let q = get_frac(args.first().unwrap_or(&Value::Null), "fraction_texte", line)?;
    Ok(Value::Str(format!("{}/{}", q.numer(), q.denom())))
}

// ─── Précision décimale ───────────────────────────────────────────────────────

pub fn decimal_set_prec(args: Vec<Value>, _line: usize) -> FariResult<Value> {
    // Rust uses f64 natively — return the value with precision info
    let n = args.first().and_then(|v| v.to_number()).unwrap_or(0.0);
    let prec = args.get(1).and_then(|v| v.to_int()).unwrap_or(10) as usize;
    Ok(Value::Str(format!("{:.prec$}", n, prec = prec)))
}

// ─── Polynômes ────────────────────────────────────────────────────────────────

pub fn poly_creer(args: Vec<Value>, line: usize) -> FariResult<Value> {
    // Polynôme représenté comme liste de coefficients [a0, a1, a2, ...] = a0 + a1*x + a2*x^2
    match args.into_iter().next() {
        Some(v @ Value::List(_)) => Ok(v),
        _ => Err(FariError::at("poly_creer(): liste de coefficients requise.", line)),
    }
}
pub fn poly_evaluer(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let coeffs = match args.first() {
        Some(Value::List(l)) => l.0.verrou().iter().map(|v| v.to_number().unwrap_or(0.0)).collect::<Vec<_>>(),
        _ => return Err(FariError::at("poly_evaluer(): polynôme (liste) requis.", line)),
    };
    let x = num_arg(&args, 1, "poly_evaluer", line)?;
    let result: f64 = coeffs.iter().enumerate().map(|(i, &c)| c * x.powi(i as i32)).sum();
    Ok(Value::Float(result))
}
pub fn poly_deriver(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let coeffs = match args.first() {
        Some(Value::List(l)) => l.0.verrou().iter().map(|v| v.to_number().unwrap_or(0.0)).collect::<Vec<_>>(),
        _ => return Err(FariError::at("poly_deriver(): polynôme (liste) requis.", line)),
    };
    if coeffs.is_empty() { return Ok(Value::List(FariList(Arc::new(Mutex::new(vec![]))))); }
    let deriv: Vec<Value> = coeffs[1..].iter().enumerate().map(|(i, &c)| Value::Float(c * (i + 1) as f64)).collect();
    Ok(Value::List(FariList(Arc::new(Mutex::new(deriv)))))
}
pub fn poly_ajouter(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let a = match args.first() {
        Some(Value::List(l)) => l.0.verrou().iter().map(|v| v.to_number().unwrap_or(0.0)).collect::<Vec<_>>(),
        _ => return Err(FariError::at("poly_ajouter(): liste requise.", line)),
    };
    let b = match args.get(1) {
        Some(Value::List(l)) => l.0.verrou().iter().map(|v| v.to_number().unwrap_or(0.0)).collect::<Vec<_>>(),
        _ => return Err(FariError::at("poly_ajouter(): liste requise.", line)),
    };
    let len = a.len().max(b.len());
    let result: Vec<Value> = (0..len).map(|i| Value::Float(a.get(i).copied().unwrap_or(0.0) + b.get(i).copied().unwrap_or(0.0))).collect();
    Ok(Value::List(FariList(Arc::new(Mutex::new(result)))))
}
pub fn poly_multiplier(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let a = match args.first() {
        Some(Value::List(l)) => l.0.verrou().iter().map(|v| v.to_number().unwrap_or(0.0)).collect::<Vec<_>>(),
        _ => return Err(FariError::at("poly_multiplier(): liste requise.", line)),
    };
    let b = match args.get(1) {
        Some(Value::List(l)) => l.0.verrou().iter().map(|v| v.to_number().unwrap_or(0.0)).collect::<Vec<_>>(),
        _ => return Err(FariError::at("poly_multiplier(): liste requise.", line)),
    };
    let mut result = vec![0.0f64; a.len() + b.len() - 1];
    for (i, &ai) in a.iter().enumerate() {
        for (j, &bj) in b.iter().enumerate() { result[i + j] += ai * bj; }
    }
    Ok(Value::List(FariList(Arc::new(Mutex::new(result.into_iter().map(Value::Float).collect())))))
}
pub fn poly_racines(args: Vec<Value>, line: usize) -> FariResult<Value> {
    // Only for degree 1 and 2
    let coeffs = match args.first() {
        Some(Value::List(l)) => l.0.verrou().iter().map(|v| v.to_number().unwrap_or(0.0)).collect::<Vec<_>>(),
        _ => return Err(FariError::at("poly_racines(): liste requise.", line)),
    };
    match coeffs.len() {
        2 => { // a + bx = 0 -> x = -a/b
            let x = -coeffs[0] / coeffs[1];
            Ok(Value::List(FariList(Arc::new(Mutex::new(vec![Value::Float(x)])))))
        }
        3 => { // a + bx + cx^2 = 0
            let (a, b, c) = (coeffs[0], coeffs[1], coeffs[2]);
            let delta = b * b - 4.0 * a * c;
            if delta < 0.0 { return Ok(Value::List(FariList(Arc::new(Mutex::new(vec![]))))); }
            let x1 = (-b + delta.sqrt()) / (2.0 * c);
            let x2 = (-b - delta.sqrt()) / (2.0 * c);
            Ok(Value::List(FariList(Arc::new(Mutex::new(vec![Value::Float(x1), Value::Float(x2)])))))
        }
        _ => Err(FariError::at("poly_racines(): degrés 1 et 2 seulement.", line)),
    }
}
pub fn poly_vers_texte(args: Vec<Value>, _line: usize) -> FariResult<Value> {
    let coeffs = match args.first() {
        Some(Value::List(l)) => l.0.verrou().iter().map(|v| v.to_number().unwrap_or(0.0)).collect::<Vec<_>>(),
        _ => return Ok(Value::Str("[]".to_string())),
    };
    let terms: Vec<String> = coeffs.iter().enumerate()
        .filter(|(_, &c)| c != 0.0)
        .map(|(i, &c)| match i {
            0 => format!("{}", c),
            1 => format!("{}x", c),
            _ => format!("{}x^{}", c, i),
        }).collect();
    Ok(Value::Str(if terms.is_empty() { "0".to_string() } else { terms.join(" + ") }))
}

// ─── Statistiques ─────────────────────────────────────────────────────────────

pub fn moyenne(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let nums = list_of_floats(&args, "moyenne", line)?;
    if nums.is_empty() { return Err(FariError::at("moyenne(): liste vide.", line)); }
    Ok(Value::Float(nums.iter().sum::<f64>() / nums.len() as f64))
}

pub fn mediane(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let mut nums = list_of_floats(&args, "mediane", line)?;
    if nums.is_empty() { return Err(FariError::at("mediane(): liste vide.", line)); }
    nums.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = nums.len();
    Ok(Value::Float(if n % 2 == 0 { (nums[n/2-1] + nums[n/2]) / 2.0 } else { nums[n/2] }))
}

pub fn variance(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let nums = list_of_floats(&args, "variance", line)?;
    if nums.len() < 2 { return Err(FariError::at("variance(): au moins 2 valeurs requises.", line)); }
    let mean = nums.iter().sum::<f64>() / nums.len() as f64;
    let var = nums.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (nums.len() - 1) as f64;
    Ok(Value::Float(var))
}

pub fn ecart_type(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let v = variance(args, line)?;
    Ok(Value::Float(v.to_number().unwrap_or(0.0).sqrt()))
}

pub fn correlation(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let xs = list_of_floats(&args, "correlation", line)?;
    let ys = match args.get(1) {
        Some(Value::List(l)) => l.0.verrou().iter().map(|v| v.to_number().unwrap_or(0.0)).collect::<Vec<_>>(),
        _ => return Err(FariError::at("correlation(): deux listes requises.", line)),
    };
    let n = xs.len().min(ys.len()) as f64;
    let mx = xs.iter().sum::<f64>() / n;
    let my = ys.iter().sum::<f64>() / n;
    let num: f64 = xs.iter().zip(ys.iter()).map(|(x, y)| (x - mx) * (y - my)).sum();
    let dx: f64 = xs.iter().map(|x| (x - mx).powi(2)).sum::<f64>().sqrt();
    let dy: f64 = ys.iter().map(|y| (y - my).powi(2)).sum::<f64>().sqrt();
    Ok(Value::Float(if dx * dy == 0.0 { 0.0 } else { num / (dx * dy) }))
}

pub fn covariance(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let xs = list_of_floats(&args, "covariance", line)?;
    let ys = match args.get(1) {
        Some(Value::List(l)) => l.0.verrou().iter().map(|v| v.to_number().unwrap_or(0.0)).collect::<Vec<_>>(),
        _ => return Err(FariError::at("covariance(): deux listes requises.", line)),
    };
    let n = xs.len().min(ys.len()) as f64;
    let mx = xs.iter().sum::<f64>() / n;
    let my = ys.iter().sum::<f64>() / n;
    let cov: f64 = xs.iter().zip(ys.iter()).map(|(x, y)| (x - mx) * (y - my)).sum::<f64>() / (n - 1.0);
    Ok(Value::Float(cov))
}

pub fn quartiles(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let mut nums = list_of_floats(&args, "quartiles", line)?;
    if nums.is_empty() { return Err(FariError::at("quartiles(): liste vide.", line)); }
    nums.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = nums.len();
    let q1 = nums[n / 4];
    let q2 = if n % 2 == 0 { (nums[n/2-1] + nums[n/2]) / 2.0 } else { nums[n/2] };
    let q3 = nums[3 * n / 4];
    let mut m = IndexMap::new();
    m.insert("q1".to_string(), Value::Float(q1));
    m.insert("q2".to_string(), Value::Float(q2));
    m.insert("q3".to_string(), Value::Float(q3));
    m.insert("iqr".to_string(), Value::Float(q3 - q1));
    Ok(Value::Dict(FariDict(Arc::new(Mutex::new(m)))))
}

pub fn mode_stat(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let nums = list_of_floats(&args, "mode_stat", line)?;
    if nums.is_empty() { return Err(FariError::at("mode_stat(): liste vide.", line)); }
    let mut counts: IndexMap<String, (f64, usize)> = IndexMap::new();
    for &n in &nums {
        let k = format!("{}", n);
        let e = counts.entry(k).or_insert((n, 0));
        e.1 += 1;
    }
    let mode = counts.values().max_by_key(|v| v.1).map(|v| v.0).unwrap_or(nums[0]);
    Ok(Value::Float(mode))
}

pub fn stat_modes(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let nums = list_of_floats(&args, "stat_modes", line)?;
    let mut counts: std::collections::HashMap<String, (f64, usize)> = std::collections::HashMap::new();
    for &n in &nums { let k = format!("{}", n); let e = counts.entry(k).or_insert((n, 0)); e.1 += 1; }
    let max_count = counts.values().map(|v| v.1).max().unwrap_or(0);
    let modes: Vec<Value> = counts.values().filter(|v| v.1 == max_count).map(|v| Value::Float(v.0)).collect();
    Ok(Value::List(FariList(Arc::new(Mutex::new(modes)))))
}

pub fn somme(args: Vec<Value>, _line: usize) -> FariResult<Value> {
    let items = match args.first() {
        Some(Value::List(l)) => l.0.verrou().clone(),
        _ => args,
    };
    let mut acc = Value::Int(0);
    for v in items { acc = acc.add(&v)?; }
    Ok(acc)
}

pub fn minimum(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let _items = match args.first() {
        Some(Value::List(l)) => l.0.verrou().clone(),
        _ => args.clone(),
    };
    let items = if args.len() == 1 { match args.first() { Some(Value::List(l)) => l.0.verrou().clone(), _ => args } } else { args };
    items.into_iter().reduce(|a, b| if matches!(a.compare_lt(&b), Ok(true)) { a } else { b })
        .ok_or_else(|| FariError::at("min(): séquence vide.", line))
}

pub fn maximum(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let items = if args.len() == 1 { match args.first() { Some(Value::List(l)) => l.0.verrou().clone(), _ => args } } else { args };
    items.into_iter().reduce(|a, b| if matches!(b.compare_lt(&a), Ok(true)) { a } else { b })
        .ok_or_else(|| FariError::at("max(): séquence vide.", line))
}

pub fn regression_lineaire(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let xs = list_of_floats(&args, "regression_lineaire", line)?;
    let ys = match args.get(1) {
        Some(Value::List(l)) => l.0.verrou().iter().map(|v| v.to_number().unwrap_or(0.0)).collect::<Vec<_>>(),
        _ => return Err(FariError::at("regression_lineaire(): deux listes requises.", line)),
    };
    let n = xs.len().min(ys.len()) as f64;
    let sum_x: f64 = xs.iter().sum();
    let sum_y: f64 = ys.iter().sum();
    let sum_xy: f64 = xs.iter().zip(ys.iter()).map(|(x, y)| x * y).sum();
    let sum_xx: f64 = xs.iter().map(|x| x * x).sum();
    let slope = (n * sum_xy - sum_x * sum_y) / (n * sum_xx - sum_x * sum_x);
    let intercept = (sum_y - slope * sum_x) / n;
    let mut m = IndexMap::new();
    m.insert("pente".to_string(), Value::Float(slope));
    m.insert("intercept".to_string(), Value::Float(intercept));
    Ok(Value::Dict(FariDict(Arc::new(Mutex::new(m)))))
}

pub fn stat_fmean(args: Vec<Value>, line: usize) -> FariResult<Value> { moyenne(args, line) }

pub fn stat_geometric_mean(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let nums = list_of_floats(&args, "stat_geometric_mean", line)?;
    if nums.is_empty() { return Err(FariError::at("stat_geometric_mean(): liste vide.", line)); }
    let product: f64 = nums.iter().product();
    Ok(Value::Float(product.powf(1.0 / nums.len() as f64)))
}

pub fn stat_harmonic_mean(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let nums = list_of_floats(&args, "stat_harmonic_mean", line)?;
    if nums.is_empty() { return Err(FariError::at("stat_harmonic_mean(): liste vide.", line)); }
    let sum_inv: f64 = nums.iter().map(|x| 1.0 / x).sum();
    Ok(Value::Float(nums.len() as f64 / sum_inv))
}

pub fn test_hypothese(args: Vec<Value>, line: usize) -> FariResult<Value> {
    // t-test simple
    let xs = list_of_floats(&args, "test_hypothese", line)?;
    let mu = num_arg(&args, 1, "test_hypothese", line).unwrap_or(0.0);
    let n = xs.len() as f64;
    let mean = xs.iter().sum::<f64>() / n;
    let var = xs.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1.0);
    let t = (mean - mu) / (var / n).sqrt();
    let mut m = IndexMap::new();
    m.insert("t".to_string(), Value::Float(t));
    m.insert("moyenne".to_string(), Value::Float(mean));
    m.insert("n".to_string(), Value::Float(n));
    Ok(Value::Dict(FariDict(Arc::new(Mutex::new(m)))))
}

pub fn softmax(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let nums = list_of_floats(&args, "softmax", line)?;
    let max = nums.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    let exps: Vec<f64> = nums.iter().map(|x| (x - max).exp()).collect();
    let sum: f64 = exps.iter().sum();
    let result: Vec<Value> = exps.iter().map(|x| Value::Float(x / sum)).collect();
    Ok(Value::List(FariList(Arc::new(Mutex::new(result)))))
}

pub fn normaliser(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let nums = list_of_floats(&args, "normaliser", line)?;
    let norm: f64 = nums.iter().map(|x| x * x).sum::<f64>().sqrt();
    if norm == 0.0 { return Ok(args.into_iter().next().unwrap_or(Value::Null)); }
    let result: Vec<Value> = nums.iter().map(|x| Value::Float(x / norm)).collect();
    Ok(Value::List(FariList(Arc::new(Mutex::new(result)))))
}

pub fn similitude_cosinus(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let xs = list_of_floats(&args, "similitude_cosinus", line)?;
    let ys = match args.get(1) {
        Some(Value::List(l)) => l.0.verrou().iter().map(|v| v.to_number().unwrap_or(0.0)).collect::<Vec<_>>(),
        _ => return Err(FariError::at("similitude_cosinus(): deux listes requises.", line)),
    };
    let dot: f64 = xs.iter().zip(ys.iter()).map(|(x, y)| x * y).sum();
    let nx: f64 = xs.iter().map(|x| x * x).sum::<f64>().sqrt();
    let ny: f64 = ys.iter().map(|y| y * y).sum::<f64>().sqrt();
    Ok(Value::Float(if nx * ny == 0.0 { 0.0 } else { dot / (nx * ny) }))
}

pub fn produit_scalaire(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let xs = list_of_floats(&args, "produit_scalaire", line)?;
    let ys = match args.get(1) {
        Some(Value::List(l)) => l.0.verrou().iter().map(|v| v.to_number().unwrap_or(0.0)).collect::<Vec<_>>(),
        _ => return Err(FariError::at("produit_scalaire(): deux listes requises.", line)),
    };
    Ok(Value::Float(xs.iter().zip(ys.iter()).map(|(x, y)| x * y).sum()))
}

pub fn norme_matrice(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let nums = list_of_floats(&args, "norme_matrice", line)?;
    Ok(Value::Float(nums.iter().map(|x| x * x).sum::<f64>().sqrt()))
}

// ─── Conversions ──────────────────────────────────────────────────────────────

pub fn conv_entier(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let v = args.into_iter().next().unwrap_or(Value::Null);
    match &v {
        Value::Int(n) => Ok(Value::Int(*n)),
        Value::Float(f) => Ok(Value::Int(*f as i64)),
        Value::Bool(b) => Ok(Value::Int(if *b { 1 } else { 0 })),
        Value::Str(s) => s.trim().parse::<i64>()
            .or_else(|_| s.trim().parse::<f64>().map(|f| f as i64))
            .map(Value::Int)
            .map_err(|_| FariError::at(format!("entier(): impossible de convertir '{}'.", s), line)),
        _ => Err(FariError::at("entier(): conversion impossible.", line)),
    }
}

pub fn conv_reel(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let v = args.into_iter().next().unwrap_or(Value::Null);
    match &v {
        Value::Float(f) => Ok(Value::Float(*f)),
        Value::Int(n) => Ok(Value::Float(*n as f64)),
        Value::Bool(b) => Ok(Value::Float(if *b { 1.0 } else { 0.0 })),
        Value::Str(s) => s.trim().parse::<f64>().map(Value::Float)
            .map_err(|_| FariError::at(format!("reel(): impossible de convertir '{}'.", s), line)),
        _ => Err(FariError::at("reel(): conversion impossible.", line)),
    }
}

pub fn conv_liste(args: Vec<Value>, line: usize) -> FariResult<Value> {
    match args.into_iter().next().unwrap_or(Value::Null) {
        Value::List(l) => Ok(Value::List(l)),
        Value::Str(s) => {
            let chars: Vec<Value> = s.chars().map(|c| Value::Str(c.to_string())).collect();
            Ok(Value::List(FariList(Arc::new(Mutex::new(chars)))))
        }
        Value::Dict(d) => {
            let keys: Vec<Value> = d.0.verrou().keys().cloned().map(Value::Str).collect();
            Ok(Value::List(FariList(Arc::new(Mutex::new(keys)))))
        }
        Value::Set(s) => {
            let vals: Vec<Value> = s.0.verrou().values().cloned().collect();
            Ok(Value::List(FariList(Arc::new(Mutex::new(vals)))))
        }
        _ => Err(FariError::at("liste(): itérable requis.", line)),
    }
}

pub fn longueur(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let v = args.into_iter().next().ok_or_else(|| FariError::at("longueur(): argument requis.", line))?;
    let n = match &v {
        Value::Str(s) => s.chars().count(),
        Value::List(l) => l.0.verrou().len(),
        Value::Dict(d) => d.0.verrou().len(),
        Value::Set(s) => s.0.verrou().len(),
        Value::Queue(q) => q.0.verrou().len(),
        Value::Stack(s) => s.0.verrou().len(),
        Value::Bytes(b) => b.len(),
        Value::Matrice(m) => crate::maths::matrice::longueur(m),
        _ => return Err(FariError::at(format!("longueur(): '{}' n'a pas de longueur.", v.type_name()), line)),
    };
    Ok(Value::Int(n as i64))
}

pub fn type_asserter(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let v = args.first().ok_or_else(|| FariError::at("type_asserter(): argument requis.", line))?;
    let expected = args.get(1).map(|v| v.to_display()).unwrap_or_default();
    if v.type_name() != expected {
        return Err(FariError::at(format!("type_asserter(): attendu '{}', obtenu '{}'.", expected, v.type_name()), line));
    }
    Ok(Value::Bool(true))
}

// ─── Opérations bits ──────────────────────────────────────────────────────────

pub fn bit_et(args: Vec<Value>, line: usize) -> FariResult<Value> {
    Ok(Value::Int(int_arg(&args, 0, "bit_et", line)? & int_arg(&args, 1, "bit_et", line)?))
}
pub fn bit_ou(args: Vec<Value>, line: usize) -> FariResult<Value> {
    Ok(Value::Int(int_arg(&args, 0, "bit_ou", line)? | int_arg(&args, 1, "bit_ou", line)?))
}
pub fn bit_xor(args: Vec<Value>, line: usize) -> FariResult<Value> {
    Ok(Value::Int(int_arg(&args, 0, "bit_xor", line)? ^ int_arg(&args, 1, "bit_xor", line)?))
}
pub fn bit_non(args: Vec<Value>, line: usize) -> FariResult<Value> {
    Ok(Value::Int(!int_arg(&args, 0, "bit_non", line)?))
}
// `pos` négatif ou >= 64 fait paniquer `<<`/`>>` en debug (« attempt to shift
// left with overflow ») et donne un résultat silencieusement faux en release
// (masqué modulo 64 par la sémantique de décalage de Rust) — `.rem_euclid(64)`
// borne toujours `pos` dans une plage valide, y compris pour un `pos` négatif.
fn borner_pos(pos: i64) -> u32 {
    pos.rem_euclid(64) as u32
}
pub fn bit_gauche(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let n = int_arg(&args, 0, "bit_gauche", line)?;
    let pos = int_arg(&args, 1, "bit_gauche", line)?;
    Ok(Value::Int(n << borner_pos(pos)))
}
pub fn bit_droite(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let n = int_arg(&args, 0, "bit_droite", line)?;
    let pos = int_arg(&args, 1, "bit_droite", line)?;
    Ok(Value::Int(n >> borner_pos(pos)))
}
pub fn bit_mettre(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let n = int_arg(&args, 0, "bit_mettre", line)?;
    let pos = int_arg(&args, 1, "bit_mettre", line)?;
    Ok(Value::Int(n | (1 << borner_pos(pos))))
}
pub fn bit_effacer(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let n = int_arg(&args, 0, "bit_effacer", line)?;
    let pos = int_arg(&args, 1, "bit_effacer", line)?;
    Ok(Value::Int(n & !(1 << borner_pos(pos))))
}
pub fn bit_teste(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let n = int_arg(&args, 0, "bit_teste", line)?;
    let pos = int_arg(&args, 1, "bit_teste", line)?;
    Ok(Value::Bool((n >> borner_pos(pos)) & 1 == 1))
}
pub fn bit_inverser(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let n = int_arg(&args, 0, "bit_inverser", line)?;
    let pos = int_arg(&args, 1, "bit_inverser", line)?;
    Ok(Value::Int(n ^ (1 << borner_pos(pos))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fibonacci_liste_n_negatif_ne_panique_pas() {
        let r = fibonacci_liste(vec![Value::Int(-3)], 0).expect("ne doit pas paniquer");
        let Value::List(l) = r else { panic!("attendu une liste") };
        assert!(l.0.verrou().is_empty());
    }

    #[test]
    fn fibonacci_liste_n_normal_ok() {
        let r = fibonacci_liste(vec![Value::Int(5)], 0).expect("valide");
        let Value::List(l) = r else { panic!("attendu une liste") };
        let vals: Vec<i64> = l.0.verrou().iter().filter_map(|v| v.to_int()).collect();
        assert_eq!(vals, vec![0, 1, 1, 2, 3]);
    }

    #[test]
    fn borner_pos_gere_les_positions_hors_plage() {
        assert_eq!(borner_pos(100), 36); // 100 % 64
        assert_eq!(borner_pos(-1), 63);  // rem_euclid, jamais négatif
        assert_eq!(borner_pos(0), 0);
    }

    #[test]
    fn bit_gauche_position_hors_plage_ne_panique_pas() {
        // Panique en debug avant correction (« attempt to shift left with
        // overflow ») ; masquage silencieusement faux en release.
        let r = bit_gauche(vec![Value::Int(1), Value::Int(100)], 0).expect("ne doit pas paniquer");
        assert!(matches!(r, Value::Int(_)));
    }
}
