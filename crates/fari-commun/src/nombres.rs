//! Calculs sur les nombres communs à l'interpréteur et à la runtime des
//! programmes compilés (option `nombres`) : primalité, factorielle et
//! coefficients binomiaux exacts, fonction Γ, logarithme des entiers sans
//! limite, arrondi décimal. Chaque mode garde sa représentation des valeurs ;
//! ce qui est calculé ici l'est une seule fois, donc pareil dans les deux.

use num_bigint::{BigInt, Sign};
use num_integer::Integer;
use num_traits::{One, Signed, ToPrimitive, Zero};

// ─── Fonctions réelles ───────────────────────────────────────────────────

// Celles de musl, écrites en Rust (crate `libm`), pour l'interpréteur comme
// pour les programmes compilés, sur tous les systèmes. Celles de la
// bibliothèque du système diffèrent d'un système à l'autre (glibc, musl,
// MinGW, Apple) : avec elles, un même calcul pouvait changer au dernier
// chiffre entre les deux modes (l'interpréteur sous Linux prenait glibc, les
// programmes compilés musl), et MinGW se trompe pour les très grands
// arguments (`cos(2 ** 70)`). La racine carrée n'en fait pas partie : elle
// est exacte (arrondie au plus près) partout.

pub fn sin(x: f64) -> f64 {
    libm::sin(x)
}

pub fn cos(x: f64) -> f64 {
    libm::cos(x)
}

pub fn tan(x: f64) -> f64 {
    libm::tan(x)
}

pub fn asin(x: f64) -> f64 {
    libm::asin(x)
}

pub fn acos(x: f64) -> f64 {
    libm::acos(x)
}

pub fn atan(x: f64) -> f64 {
    libm::atan(x)
}

/// Angle de `(x, y)` : `atan2(y, x)`.
pub fn atan2(y: f64, x: f64) -> f64 {
    libm::atan2(y, x)
}

pub fn sinh(x: f64) -> f64 {
    libm::sinh(x)
}

pub fn cosh(x: f64) -> f64 {
    libm::cosh(x)
}

pub fn tanh(x: f64) -> f64 {
    libm::tanh(x)
}

pub fn asinh(x: f64) -> f64 {
    libm::asinh(x)
}

pub fn acosh(x: f64) -> f64 {
    libm::acosh(x)
}

pub fn atanh(x: f64) -> f64 {
    libm::atanh(x)
}

pub fn exp(x: f64) -> f64 {
    libm::exp(x)
}

/// Logarithme népérien.
pub fn ln(x: f64) -> f64 {
    libm::log(x)
}

pub fn log10(x: f64) -> f64 {
    libm::log10(x)
}

pub fn log2(x: f64) -> f64 {
    libm::log2(x)
}

/// Logarithme de `x` en base `b`, deux réels : `log10` et `log2` pour les
/// bases 10 et 2 (exacts sur leurs puissances : `log(1000.0)` vaut 3), sinon
/// `ln(x) / ln(b)`.
pub fn logarithme(x: f64, b: f64) -> f64 {
    if b == 10.0 {
        log10(x)
    } else if b == 2.0 {
        log2(x)
    } else {
        ln(x) / ln(b)
    }
}

/// `x ** y` entre réels (mêmes cas particuliers que `pow` en C).
pub fn puissance(x: f64, y: f64) -> f64 {
    libm::pow(x, y)
}

/// Racine cubique.
pub fn cbrt(x: f64) -> f64 {
    libm::cbrt(x)
}

// Arrondis vers un entier, ceux de musl aussi. `f64::round` de Rust appelle
// la fonction `round` du système : celle de mingw-w64 (Windows), liée dans
// l'exécutable, donne 1 pour 0.49999999999999994 (au lieu de 0). Plancher,
// plafond et troncature y sont justes, mais passent ici aussi : un seul
// calcul, les mêmes résultats partout.

/// Entier le plus proche, la moitié loin de zéro (`arrondir(x)`).
pub fn arrondi(x: f64) -> f64 {
    libm::round(x)
}

/// Plus grand entier inférieur ou égal (`plancher`).
pub fn plancher(x: f64) -> f64 {
    libm::floor(x)
}

/// Plus petit entier supérieur ou égal (`plafond`).
pub fn plafond(x: f64) -> f64 {
    libm::ceil(x)
}

/// Partie entière vers zéro (`troncature`).
pub fn troncature(x: f64) -> f64 {
    libm::trunc(x)
}

// ─── Primalité ───────────────────────────────────────────────────────────

pub const PETITS_PREMIERS: [u64; 25] = [2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41, 43, 47, 53, 59, 61, 67, 71, 73, 79, 83, 89, 97];

/// `a × b mod m` sans débordement.
pub fn mulmod_u128(a: u128, b: u128, m: u128) -> u128 {
    if m <= u64::MAX as u128 {
        return (a % m) * (b % m) % m;
    }
    // Multiplication paysanne pour éviter le débordement.
    let (mut a, mut b, mut r) = (a % m, b % m, 0u128);
    while b > 0 {
        if b & 1 == 1 {
            r = add_mod(r, a, m);
        }
        a = add_mod(a, a, m);
        b >>= 1;
    }
    r
}

/// `a + b mod m` (a, b < m) sans débordement.
pub fn add_mod(a: u128, b: u128, m: u128) -> u128 {
    let (s, deb) = a.overflowing_add(b);
    if deb || s >= m {
        s.wrapping_sub(m)
    } else {
        s
    }
}

fn powmod_u128(mut b: u128, mut e: u128, m: u128) -> u128 {
    let mut r = 1u128 % m;
    b %= m;
    while e > 0 {
        if e & 1 == 1 {
            r = mulmod_u128(r, b, m);
        }
        b = mulmod_u128(b, b, m);
        e >>= 1;
    }
    r
}

/// Miller–Rabin déterministe pour n < 3,3·10²⁴ (bases : 13 premiers nombres
/// premiers), donc exact pour tout u64 et la plupart des u128.
pub fn est_premier_u128(n: u128) -> bool {
    if n < 2 {
        return false;
    }
    for &p in &PETITS_PREMIERS {
        if n == p as u128 {
            return true;
        }
        if n.is_multiple_of(p as u128) {
            return false;
        }
    }
    let (mut d, mut s) = (n - 1, 0);
    while d % 2 == 0 {
        d /= 2;
        s += 1;
    }
    'temoin: for &a in &PETITS_PREMIERS[..13] {
        let mut x = powmod_u128(a as u128, d, n);
        if x == 1 || x == n - 1 {
            continue;
        }
        for _ in 1..s {
            x = mulmod_u128(x, x, n);
            if x == n - 1 {
                continue 'temoin;
            }
        }
        return false;
    }
    true
}

/// Primalité d'un entier quelconque : exacte jusqu'à 3,3·10²⁴, au-delà
/// Miller–Rabin à 40 bases (probabilité d'erreur < 10⁻²⁴).
pub fn est_premier(n: &BigInt) -> bool {
    if n.sign() != Sign::Plus {
        return false;
    }
    if let Some(u) = n.to_u128() {
        if u < 3_317_044_064_679_887_385_961_981 {
            return est_premier_u128(u);
        }
    }
    for &p in &PETITS_PREMIERS {
        if (n % p).is_zero() {
            return false;
        }
    }
    let un = BigInt::one();
    let n1 = n - &un;
    let mut d = n1.clone();
    let mut s = 0;
    while d.is_even() {
        d >>= 1;
        s += 1;
    }
    let mut temoins: Vec<BigInt> = PETITS_PREMIERS.iter().map(|&p| BigInt::from(p)).collect();
    // Témoins pseudo-aléatoires reproductibles.
    let mut graine = 0x9E3779B97F4A7C15u64;
    for _ in 0..15 {
        graine ^= graine << 13;
        graine ^= graine >> 7;
        graine ^= graine << 17;
        temoins.push(BigInt::from(graine) % (&n1 - 2u32) + 2u32);
    }
    'temoin: for a in temoins {
        let mut x = a.modpow(&d, n);
        if x == un || x == n1 {
            continue;
        }
        for _ in 1..s {
            x = x.modpow(&BigInt::from(2), n);
            if x == n1 {
                continue 'temoin;
            }
        }
        return false;
    }
    true
}

// ─── Combinatoire ────────────────────────────────────────────────────────

/// n! exact (produit par moitiés).
pub fn factorielle(n: u64) -> BigInt {
    fn produit(a: u64, b: u64) -> BigInt {
        if b - a < 16 {
            return (a..=b).fold(BigInt::one(), |acc, k| acc * k);
        }
        let m = (a + b) / 2;
        produit(a, m) * produit(m + 1, b)
    }
    if n < 2 {
        BigInt::one()
    } else {
        produit(2, n)
    }
}

/// C(n, k) exact.
pub fn binomial(n: &BigInt, k: &BigInt) -> BigInt {
    if k.is_negative() {
        return BigInt::zero();
    }
    if n.is_negative() {
        // C(-n, k) = (-1)^k C(n + k - 1, k)
        let m = -n + k - 1u32;
        let b = binomial(&m, k);
        return if k.is_odd() { -b } else { b };
    }
    if k > n {
        return BigInt::zero();
    }
    let k = std::cmp::min(k.clone(), n - k);
    let mut r = BigInt::one();
    let mut i = BigInt::zero();
    while i < k {
        i += 1u32;
        r = r * (n - &k + &i) / &i;
    }
    r
}

// ─── Fonction Γ ──────────────────────────────────────────────────────────

pub const LANCZOS: [f64; 9] = [
    0.999_999_999_999_809_9,
    676.520_368_121_885_1,
    -1_259.139_216_722_402_8,
    771.323_428_777_653_1,
    -176.615_029_162_140_6,
    12.507_343_278_686_905,
    -0.138_571_095_265_720_12,
    9.984_369_578_019_572e-6,
    1.505_632_735_149_311_6e-7,
];

/// Γ(x) réel (Lanczos, réflexion pour x < 1/2).
pub fn gamma(x: f64) -> f64 {
    if x.is_nan() {
        return f64::NAN;
    }
    if x <= 0.0 && x.fract() == 0.0 {
        return f64::NAN;
    }
    if x < 0.5 {
        return std::f64::consts::PI / (sin(std::f64::consts::PI * x) * gamma(1.0 - x));
    }
    if x > 171.7 {
        return f64::INFINITY;
    }
    // Entiers : factorielle exacte en flottant.
    if x.fract() == 0.0 && x <= 30.0 {
        return (1..x as u64).map(|k| k as f64).product();
    }
    let x = x - 1.0;
    let mut a = LANCZOS[0];
    let t = x + 7.5;
    for (i, c) in LANCZOS.iter().enumerate().skip(1) {
        a += c / (x + i as f64);
    }
    (2.0 * std::f64::consts::PI).sqrt() * puissance(t, x + 0.5) * exp(-t) * a
}

/// ln|Γ(x)|.
pub fn lgamma(x: f64) -> f64 {
    if x <= 0.0 && x.fract() == 0.0 {
        return f64::INFINITY;
    }
    if x < 0.5 {
        return ln(std::f64::consts::PI / sin(std::f64::consts::PI * x).abs()) - lgamma(1.0 - x);
    }
    let x = x - 1.0;
    let mut a = LANCZOS[0];
    let t = x + 7.5;
    for (i, c) in LANCZOS.iter().enumerate().skip(1) {
        a += c / (x + i as f64);
    }
    0.5 * ln(2.0 * std::f64::consts::PI) + (x + 0.5) * ln(t) - t + ln(a)
}

/// Coefficients C(x, y) de réels : exp(ln Γ(x+1) − ln Γ(y+1) − ln Γ(x−y+1)).
pub fn binomial_reel(x: f64, y: f64) -> f64 {
    exp(lgamma(x + 1.0) - lgamma(y + 1.0) - lgamma(x - y + 1.0))
}

// ─── Logarithmes et arrondis ─────────────────────────────────────────────

/// ln d'un entier strictement positif, aussi au-delà des flottants (les 64
/// premiers bits, puis le décalage).
pub fn ln_grand(n: &BigInt) -> Option<f64> {
    if !n.is_positive() {
        return None;
    }
    let bits = n.bits();
    let decal = bits.saturating_sub(64);
    let tete: BigInt = n >> decal;
    Some(ln(tete.to_f64()?) + decal as f64 * std::f64::consts::LN_2)
}

/// Logarithme entier exact : `k` si x = bᵏ (x > 0, b > 1), sinon `None`
/// (`log(1000)` vaut exactement 3).
pub fn log_exact(x: &BigInt, b: &BigInt) -> Option<i64> {
    if !x.is_positive() || *b <= BigInt::one() {
        return None;
    }
    let mut p = BigInt::one();
    let mut k = 0i64;
    while p < *x {
        p *= b;
        k += 1;
    }
    (p == *x).then_some(k)
}

/// Arrondi d'un réel à `chiffres` chiffres après la virgule (avant, s'il
/// est négatif) : `arrondir(x, n)` avec n ≠ 0.
pub fn arrondir(x: f64, chiffres: i64) -> f64 {
    let f = 10f64.powi(chiffres as i32);
    arrondi(x * f) / f
}

/// Entier d'un réel déjà arrondi et fini : sur 64 bits s'il y tient, sinon
/// sans limite.
pub fn entier_de_reel(r: f64) -> Result<i64, BigInt> {
    if r.abs() < 9.2e18 {
        Ok(r as i64)
    } else {
        Err(num_traits::FromPrimitive::from_f64(r).unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn primalite() {
        assert!(est_premier(&BigInt::from(97)));
        assert!(!est_premier(&BigInt::from(1)));
        assert!(!est_premier(&BigInt::from(-7)));
        let grand: BigInt = "1000000000000000000000000000057".parse().unwrap();
        assert!(est_premier(&grand));
        assert!(!est_premier(&(grand * 3u32)));
    }

    #[test]
    fn combinatoire() {
        assert_eq!(factorielle(20).to_string(), "2432902008176640000");
        assert_eq!(binomial(&BigInt::from(50), &BigInt::from(25)).to_string(), "126410606437752");
        assert_eq!(binomial(&BigInt::from(-3), &BigInt::from(2)), BigInt::from(6));
        assert!((gamma(5.0) - 24.0).abs() < 1e-9);
        assert!((gamma(0.5) - std::f64::consts::PI.sqrt()).abs() < 1e-13);
    }

    #[test]
    fn logarithmes_et_arrondis() {
        let n: BigInt = BigInt::from(10).pow(400);
        assert_eq!(log_exact(&n, &BigInt::from(10)), Some(400));
        assert_eq!(log_exact(&BigInt::from(999), &BigInt::from(10)), None);
        assert!((ln_grand(&n).unwrap() - 921.034_037_197_618_3).abs() < 1e-9);
        assert_eq!(arrondir(2.675, 2), 2.68);
        assert_eq!(arrondir(1234.5, -2), 1200.0);
        assert_eq!(entier_de_reel(3.0), Ok(3));
        assert_eq!(entier_de_reel(1e20), Err(BigInt::from(100_000_000_000_000_000_000u128)));
    }

    /// Au bit près (zéros signés compris), sur tous les systèmes : sous
    /// Windows, `f64::round` de mingw-w64 donne 1 pour 0.49999999999999994.
    #[test]
    fn arrondis_cas_limites() {
        let sous_demi = 0.499_999_999_999_999_94;
        let grand = 4_503_599_627_370_495.5; // 2⁵² − ½ : le dernier demi exact
        let min = 5e-324;
        let inf = f64::INFINITY;
        // x, plancher, plafond, troncature, arrondi
        let cas: [(f64, f64, f64, f64, f64); 24] = [
            (0.0, 0.0, 0.0, 0.0, 0.0),
            (-0.0, -0.0, -0.0, -0.0, -0.0),
            (sous_demi, 0.0, 1.0, 0.0, 0.0),
            (-sous_demi, -1.0, -0.0, -0.0, -0.0),
            (0.5, 0.0, 1.0, 0.0, 1.0),
            (-0.5, -1.0, -0.0, -0.0, -1.0),
            (0.500_000_000_000_000_1, 0.0, 1.0, 0.0, 1.0),
            (1.5, 1.0, 2.0, 1.0, 2.0),
            (2.5, 2.0, 3.0, 2.0, 3.0),
            (-2.5, -3.0, -2.0, -2.0, -3.0),
            (1.499_999_999_999_999_8, 1.0, 2.0, 1.0, 1.0),
            (0.999_999_999_999_999_9, 0.0, 1.0, 0.0, 1.0),
            (-0.999_999_999_999_999_9, -1.0, -0.0, -0.0, -1.0),
            (grand, grand - 0.5, grand + 0.5, grand - 0.5, grand + 0.5),
            (-grand, -grand - 0.5, -grand + 0.5, -grand + 0.5, -grand - 0.5),
            (4_503_599_627_370_497.0, 4_503_599_627_370_497.0, 4_503_599_627_370_497.0, 4_503_599_627_370_497.0, 4_503_599_627_370_497.0),
            (min, 0.0, 1.0, 0.0, 0.0),
            (-min, -1.0, -0.0, -0.0, -0.0),
            (f64::MIN_POSITIVE, 0.0, 1.0, 0.0, 0.0),
            (1e300, 1e300, 1e300, 1e300, 1e300),
            (-1e300, -1e300, -1e300, -1e300, -1e300),
            (123_456.5, 123_456.0, 123_457.0, 123_456.0, 123_457.0),
            (inf, inf, inf, inf, inf),
            (-inf, -inf, -inf, -inf, -inf),
        ];
        for (x, p, f, t, a) in cas {
            for (nom, obtenu, attendu) in [("plancher", plancher(x), p), ("plafond", plafond(x), f), ("troncature", troncature(x), t), ("arrondi", arrondi(x), a)] {
                assert_eq!(obtenu.to_bits(), attendu.to_bits(), "{nom}({x:e}) = {obtenu:e}, attendu {attendu:e}");
            }
        }
        for g in [plancher, plafond, troncature, arrondi] {
            assert!(g(f64::NAN).is_nan());
        }
        // Avec des chiffres : x × 10ⁿ arrondi, puis divisé.
        assert_eq!(arrondir(0.049_999_999_999_999_996, 1).to_bits(), 0.0f64.to_bits());
        assert_eq!(arrondir(-0.049_999_999_999_999_996, 1).to_bits(), (-0.0f64).to_bits());
        assert_eq!(arrondir(1.005, 2), 1.0); // 1.005 × 100 = 100.49999999999999
        assert_eq!(arrondir(-2.675, 2), -2.68);
        assert_eq!(arrondir(0.125, 2), 0.13);
        assert_eq!(arrondir(-0.125, 2), -0.13);
        assert_eq!(arrondir(sous_demi, 0), 0.0);
        assert_eq!(arrondir(1e300, 2), 1e300);
        assert!(arrondir(1.0, 400).is_nan()); // 10⁴⁰⁰ : ∞, et ∞ / ∞
    }
}
