//! Arithmétique des entiers sans limite : primalité (Miller–Rabin),
//! factorisation (divisions puis rho de Pollard–Brent), PGCD, Bézout,
//! congruences, fonctions arithmétiques, combinatoire exacte.

use num_bigint::{BigInt, Sign};
use num_integer::{Integer, Roots};
use num_traits::{One, Signed, ToPrimitive, Zero};

// ─── Primalité ───────────────────────────────────────────────────────────

const PETITS_PREMIERS: [u64; 25] = [2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41, 43, 47, 53, 59, 61, 67, 71, 73, 79, 83, 89, 97];

fn mulmod_u128(a: u128, b: u128, m: u128) -> u128 {
    if m <= u64::MAX as u128 {
        return (a % m) * (b % m) % m;
    }
    // Multiplication paysanne pour éviter le débordement.
    let (mut a, mut b, mut r) = (a % m, b % m, 0u128);
    while b > 0 {
        if b & 1 == 1 { r = add_mod(r, a, m); }
        a = add_mod(a, a, m);
        b >>= 1;
    }
    r
}

fn add_mod(a: u128, b: u128, m: u128) -> u128 {
    let (s, deb) = a.overflowing_add(b);
    if deb || s >= m { s.wrapping_sub(m) } else { s }
}

fn powmod_u128(mut b: u128, mut e: u128, m: u128) -> u128 {
    let mut r = 1u128 % m;
    b %= m;
    while e > 0 {
        if e & 1 == 1 { r = mulmod_u128(r, b, m); }
        b = mulmod_u128(b, b, m);
        e >>= 1;
    }
    r
}

/// Miller–Rabin déterministe pour n < 3,3·10²⁴ (bases : 13 premiers nombres
/// premiers), donc exact pour tout u64 et la plupart des u128.
pub fn est_premier_u128(n: u128) -> bool {
    if n < 2 { return false; }
    for &p in &PETITS_PREMIERS {
        if n == p as u128 { return true; }
        if n.is_multiple_of(p as u128) { return false; }
    }
    let (mut d, mut s) = (n - 1, 0);
    while d % 2 == 0 { d /= 2; s += 1; }
    'temoin: for &a in &PETITS_PREMIERS[..13] {
        let mut x = powmod_u128(a as u128, d, n);
        if x == 1 || x == n - 1 { continue; }
        for _ in 1..s {
            x = mulmod_u128(x, x, n);
            if x == n - 1 { continue 'temoin; }
        }
        return false;
    }
    true
}

/// Primalité d'un entier quelconque : exacte jusqu'à 3,3·10²⁴, au-delà
/// Miller–Rabin à 40 bases (probabilité d'erreur < 10⁻²⁴).
pub fn est_premier(n: &BigInt) -> bool {
    if n.sign() != Sign::Plus { return false; }
    if let Some(u) = n.to_u128() {
        if u < 3_317_044_064_679_887_385_961_981 { return est_premier_u128(u); }
    }
    for &p in &PETITS_PREMIERS {
        if (n % p).is_zero() { return false; }
    }
    let un = BigInt::one();
    let n1 = n - &un;
    let mut d = n1.clone();
    let mut s = 0;
    while d.is_even() { d >>= 1; s += 1; }
    let mut temoins: Vec<BigInt> = PETITS_PREMIERS.iter().map(|&p| BigInt::from(p)).collect();
    // Témoins pseudo-aléatoires reproductibles.
    let mut graine = 0x9E3779B97F4A7C15u64;
    for _ in 0..15 {
        graine ^= graine << 13; graine ^= graine >> 7; graine ^= graine << 17;
        temoins.push(BigInt::from(graine) % (&n1 - 2u32) + 2u32);
    }
    'temoin: for a in temoins {
        let mut x = a.modpow(&d, n);
        if x == un || x == n1 { continue; }
        for _ in 1..s {
            x = x.modpow(&BigInt::from(2), n);
            if x == n1 { continue 'temoin; }
        }
        return false;
    }
    true
}

/// Plus petit premier > n.
pub fn premier_suivant(n: &BigInt) -> BigInt {
    let mut k = if n < &BigInt::from(2) { return BigInt::from(2) } else { n + 1u32 };
    if k.is_even() && k != BigInt::from(2) { k += 1u32; }
    while !est_premier(&k) { k += 2u32; }
    k
}

/// Plus grand premier < n (None si n ≤ 2).
pub fn premier_precedent(n: &BigInt) -> Option<BigInt> {
    if n <= &BigInt::from(2) { return None; }
    if n == &BigInt::from(3) { return Some(BigInt::from(2)); }
    let mut k = n - 1u32;
    if k.is_even() { k -= 1u32; }
    while !est_premier(&k) { k -= 2u32; }
    Some(k)
}

/// Crible d'Ératosthène : premiers ≤ n.
pub fn crible(n: usize) -> Vec<usize> {
    if n < 2 { return vec![]; }
    let mut est = vec![true; n + 1];
    est[0] = false;
    est[1] = false;
    let mut i = 2;
    while i * i <= n {
        if est[i] { let mut j = i * i; while j <= n { est[j] = false; j += i; } }
        i += 1;
    }
    est.iter().enumerate().filter(|(_, &p)| p).map(|(i, _)| i).collect()
}

/// n-ième nombre premier (n ≥ 1).
pub fn nieme_premier(n: usize) -> usize {
    if n == 0 { return 0; }
    // Borne de Rosser : p_n < n (ln n + ln ln n) pour n ≥ 6.
    let nf = n as f64;
    let borne = if n < 6 { 15 } else { (nf * (nf.ln() + nf.ln().ln())) as usize + 10 };
    crible(borne)[n - 1]
}

// ─── Factorisation ───────────────────────────────────────────────────────

fn pgcd_u128(mut a: u128, mut b: u128) -> u128 {
    while b != 0 { let t = a % b; a = b; b = t; }
    a
}

/// Rho de Pollard–Brent : un facteur non trivial de n composé.
fn rho_u128(n: u128) -> u128 {
    if n.is_multiple_of(2) { return 2; }
    let mut c = 1u128;
    loop {
        let f = |x: u128| add_mod(mulmod_u128(x, x, n), c, n);
        let (mut y, mut r, mut q, m) = (2u128, 1u64, 1u128, 128u64);
        let (mut g, mut x, mut ys) = (1u128, 0u128, 0u128);
        while g == 1 {
            x = y;
            for _ in 0..r { y = f(y); }
            let mut k = 0;
            while k < r && g == 1 {
                ys = y;
                for _ in 0..m.min(r - k) {
                    y = f(y);
                    q = mulmod_u128(q, x.abs_diff(y), n);
                }
                g = pgcd_u128(q, n);
                k += m;
            }
            r *= 2;
            if r > 1 << 26 { break; }
        }
        if g == n {
            loop {
                ys = f(ys);
                g = pgcd_u128(x.abs_diff(ys), n);
                if g > 1 { break; }
            }
        }
        if g != n && g > 1 { return g; }
        c += 1;
        if c > 50 { return n; }
    }
}

/// Facteurs premiers de n avec multiplicités, triés.
pub fn facteurs_u128(n: u128) -> Vec<(u128, u32)> {
    let mut res: Vec<(u128, u32)> = Vec::new();
    if n < 2 { return res; }
    let mut n = n;
    let ajouter = |p: u128, res: &mut Vec<(u128, u32)>| {
        match res.iter_mut().find(|(q, _)| *q == p) { Some((_, e)) => *e += 1, None => res.push((p, 1)) }
    };
    for p in 2u128..1000 {
        if p * p > n { break; }
        while n.is_multiple_of(p) { ajouter(p, &mut res); n /= p; }
    }
    let mut pile = if n > 1 { vec![n] } else { vec![] };
    while let Some(m) = pile.pop() {
        if m == 1 { continue; }
        if est_premier_u128(m) { ajouter(m, &mut res); continue; }
        // Carré parfait (rho y peine).
        let r = m.sqrt();
        if r * r == m { pile.push(r); pile.push(r); continue; }
        let d = rho_u128(m);
        if d == m || d == 1 { ajouter(m, &mut res); continue; }
        pile.push(d);
        pile.push(m / d);
    }
    res.sort();
    res
}

/// Facteurs premiers d'un entier quelconque (positif) avec multiplicités.
pub fn facteurs(n: &BigInt) -> Vec<(BigInt, u32)> {
    let n = n.abs();
    if let Some(u) = n.to_u128() {
        return facteurs_u128(u).into_iter().map(|(p, e)| (BigInt::from(p), e)).collect();
    }
    let mut res: Vec<(BigInt, u32)> = Vec::new();
    let ajouter = |p: BigInt, res: &mut Vec<(BigInt, u32)>| {
        match res.iter_mut().find(|(q, _)| *q == p) { Some((_, e)) => *e += 1, None => res.push((p, 1)) }
    };
    let mut m = n;
    for p in crible(100_000) {
        let pb = BigInt::from(p);
        while (&m % &pb).is_zero() { m /= &pb; ajouter(pb.clone(), &mut res); }
        if m.is_one() { break; }
    }
    let mut pile = if m > BigInt::one() { vec![m] } else { vec![] };
    while let Some(m) = pile.pop() {
        if let Some(u) = m.to_u128() {
            for (p, e) in facteurs_u128(u) { for _ in 0..e { ajouter(BigInt::from(p), &mut res); } }
            continue;
        }
        if est_premier(&m) { ajouter(m, &mut res); continue; }
        match rho_grand(&m) {
            Some(d) => { pile.push(&m / &d); pile.push(d); }
            None => ajouter(m, &mut res), // composé non factorisé (très grand)
        }
    }
    res.sort();
    res
}

fn rho_grand(n: &BigInt) -> Option<BigInt> {
    for c in 1u32..20 {
        let c = BigInt::from(c);
        let f = |x: &BigInt| (x * x + &c) % n;
        let (mut x, mut y, mut d) = (BigInt::from(2), BigInt::from(2), BigInt::one());
        let mut tours = 0u64;
        while d.is_one() {
            x = f(&x);
            y = f(&f(&y));
            d = (&x - &y).abs().gcd(n);
            tours += 1;
            if tours > 2_000_000 { break; }
        }
        if !d.is_one() && &d != n { return Some(d); }
    }
    None
}

/// Diviseurs positifs de n, triés.
pub fn diviseurs(n: &BigInt) -> Vec<BigInt> {
    if n.is_zero() { return vec![]; }
    let mut divs = vec![BigInt::one()];
    for (p, e) in facteurs(n) {
        let mut nouveaux = Vec::with_capacity(divs.len() * (e as usize + 1));
        for d in &divs {
            let mut pk = BigInt::one();
            for _ in 0..=e { nouveaux.push(d * &pk); pk *= &p; }
        }
        divs = nouveaux;
    }
    divs.sort();
    divs
}

// ─── Fonctions arithmétiques ─────────────────────────────────────────────

/// Indicatrice d'Euler φ(n).
pub fn phi(n: &BigInt) -> BigInt {
    if n.is_zero() { return BigInt::zero(); }
    let mut r = n.abs();
    for (p, _) in facteurs(n) { r = r / &p * (&p - 1u32); }
    r
}

/// Fonction de Möbius μ(n).
pub fn mobius(n: &BigInt) -> i64 {
    if n.is_zero() { return 0; }
    let f = facteurs(n);
    if f.iter().any(|(_, e)| *e > 1) { 0 } else if f.len().is_multiple_of(2) { 1 } else { -1 }
}

/// σ_k(n) : somme des puissances k-ièmes des diviseurs.
pub fn sigma(n: &BigInt, k: u32) -> BigInt {
    let mut r = BigInt::one();
    for (p, e) in facteurs(n) {
        let pk = num_traits::pow::Pow::pow(&p, k);
        let mut s = BigInt::one();
        let mut t = BigInt::one();
        for _ in 0..e { t *= &pk; s += &t; }
        r *= s;
    }
    r
}

/// Bézout : (g, u, v) avec a·u + b·v = g = pgcd(a, b) ≥ 0.
pub fn bezout(a: &BigInt, b: &BigInt) -> (BigInt, BigInt, BigInt) {
    let (mut r0, mut r1) = (a.clone(), b.clone());
    let (mut u0, mut u1) = (BigInt::one(), BigInt::zero());
    let (mut v0, mut v1) = (BigInt::zero(), BigInt::one());
    while !r1.is_zero() {
        let q = r0.div_floor(&r1);
        let r2 = &r0 - &q * &r1; r0 = std::mem::replace(&mut r1, r2);
        let u2 = &u0 - &q * &u1; u0 = std::mem::replace(&mut u1, u2);
        let v2 = &v0 - &q * &v1; v0 = std::mem::replace(&mut v1, v2);
    }
    if r0.is_negative() { (-r0, -u0, -v0) } else { (r0, u0, v0) }
}

/// Inverse de a modulo m.
pub fn inverse_modulaire(a: &BigInt, m: &BigInt) -> Option<BigInt> {
    let (g, u, _) = bezout(a, m);
    g.is_one().then(|| u.mod_floor(&m.abs()))
}

/// Restes chinois : x ≡ rᵢ (mod mᵢ), modules quelconques. (x, ppcm) ou None
/// si le système est incompatible.
pub fn restes_chinois(restes: &[BigInt], modules: &[BigInt]) -> Option<(BigInt, BigInt)> {
    let mut x = BigInt::zero();
    let mut m = BigInt::one();
    for (r, mi) in restes.iter().zip(modules) {
        let mi = mi.abs();
        if mi.is_zero() { return None; }
        let (g, u, _) = bezout(&m, &mi);
        let diff = r - &x;
        if !(&diff % &g).is_zero() { return None; }
        let l = &m / &g * &mi;
        x = (&x + &m * (&diff / &g * u)).mod_floor(&l);
        m = l;
    }
    Some((x, m))
}

/// Symbole de Jacobi (a/n), n impair positif.
pub fn jacobi(a: &BigInt, n: &BigInt) -> Option<i64> {
    if n.sign() != Sign::Plus || n.is_even() { return None; }
    let mut a = a.mod_floor(n);
    let mut n = n.clone();
    let mut r = 1;
    while !a.is_zero() {
        while a.is_even() {
            a >>= 1;
            let m8 = (&n % 8u32).to_u32().unwrap_or(0);
            if m8 == 3 || m8 == 5 { r = -r; }
        }
        std::mem::swap(&mut a, &mut n);
        if (&a % 4u32).to_u32() == Some(3) && (&n % 4u32).to_u32() == Some(3) { r = -r; }
        a = a.mod_floor(&n);
    }
    Some(if n.is_one() { r } else { 0 })
}

/// Ordre multiplicatif de a modulo m (None si a et m ne sont pas premiers entre eux).
pub fn ordre_multiplicatif(a: &BigInt, m: &BigInt) -> Option<BigInt> {
    if !a.gcd(m).is_one() { return None; }
    let p = phi(m);
    let mut ordre = p.clone();
    for (q, _) in facteurs(&p) {
        while (&ordre % &q).is_zero() && a.modpow(&(&ordre / &q), m).is_one() { ordre /= &q; }
    }
    Some(ordre)
}

// ─── Combinatoire exacte ─────────────────────────────────────────────────

/// n! exact (produit en arbre, rapide pour les grands n).
pub fn factorielle(n: u64) -> BigInt {
    fn produit(a: u64, b: u64) -> BigInt {
        if b - a < 16 { return (a..=b).fold(BigInt::one(), |acc, k| acc * k); }
        let m = (a + b) / 2;
        produit(a, m) * produit(m + 1, b)
    }
    if n < 2 { BigInt::one() } else { produit(2, n) }
}

/// C(n, k) exact.
pub fn binomial(n: &BigInt, k: &BigInt) -> BigInt {
    if k.is_negative() { return BigInt::zero(); }
    if n.is_negative() {
        // C(-n, k) = (-1)^k C(n + k - 1, k)
        let m = -n + k - 1u32;
        let b = binomial(&m, k);
        return if k.is_odd() { -b } else { b };
    }
    if k > n { return BigInt::zero(); }
    let k = std::cmp::min(k.clone(), n - k);
    let mut r = BigInt::one();
    let mut i = BigInt::zero();
    while i < k {
        i += 1u32;
        r = r * (n - &k + &i) / &i;
    }
    r
}

/// Arrangements A(n, k) = n!/(n−k)!.
pub fn arrangements(n: &BigInt, k: &BigInt) -> BigInt {
    if k.is_negative() || k > n { return BigInt::zero(); }
    let mut r = BigInt::one();
    let mut i = BigInt::zero();
    while &i < k { r *= n - &i; i += 1u32; }
    r
}

/// n-ième nombre de Fibonacci exact (doublement), F(0) = 0, F(-n) = (-1)^(n+1) F(n).
pub fn fibonacci(n: i64) -> BigInt {
    fn paire(n: u64) -> (BigInt, BigInt) {
        if n == 0 { return (BigInt::zero(), BigInt::one()); }
        let (a, b) = paire(n / 2);
        let c = &a * (&b * 2u32 - &a);
        let d = &a * &a + &b * &b;
        if n.is_multiple_of(2) { (c, d) } else { let s = &c + &d; (d, s) }
    }
    let f = paire(n.unsigned_abs()).0;
    if n < 0 && n % 2 == 0 { -f } else { f }
}

/// n-ième nombre de Catalan.
pub fn catalan(n: u64) -> BigInt {
    binomial(&BigInt::from(2 * n), &BigInt::from(n)) / (n + 1)
}

/// Nombre de partitions de n (récurrence d'Euler, n ≤ 100 000).
pub fn partitions(n: usize) -> BigInt {
    let mut p = vec![BigInt::zero(); n + 1];
    p[0] = BigInt::one();
    for i in 1..=n {
        let mut s = BigInt::zero();
        let mut k: i64 = 1;
        loop {
            let g1 = (k * (3 * k - 1) / 2) as usize;
            if g1 > i { break; }
            let signe = if k % 2 == 1 { 1 } else { -1 };
            let terme = &p[i - g1];
            if signe > 0 { s += terme } else { s -= terme }
            let g2 = (k * (3 * k + 1) / 2) as usize;
            if g2 <= i {
                let terme = &p[i - g2];
                if signe > 0 { s += terme } else { s -= terme }
            }
            k += 1;
        }
        p[i] = s;
    }
    p[n].clone()
}

/// Nombres de Stirling de seconde espèce S(n, k).
pub fn stirling2(n: usize, k: usize) -> BigInt {
    if k > n { return BigInt::zero(); }
    let mut ligne = vec![BigInt::zero(); k + 1];
    ligne[0] = BigInt::one();
    for i in 1..=n {
        for j in (1..=k.min(i)).rev() {
            ligne[j] = &ligne[j] * j + &ligne[j - 1];
        }
        ligne[0] = BigInt::zero();
    }
    ligne[k].clone()
}

/// Nombre de Bell B(n).
pub fn bell(n: usize) -> BigInt {
    (0..=n).map(|k| stirling2(n, k)).sum()
}

/// Racine entière ⌊√n⌋ (n ≥ 0) et ⌊n^(1/k)⌋.
pub fn racine_entiere(n: &BigInt, k: u32) -> BigInt { n.nth_root(k) }

/// Chiffres de n en base b (du plus fort au plus faible).
pub fn chiffres(n: &BigInt, base: u32) -> Vec<u32> {
    if n.is_zero() { return vec![0]; }
    n.abs().to_radix_be(base).1.into_iter().map(u32::from).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn b(n: i64) -> BigInt { BigInt::from(n) }

    #[test]
    fn primalite() {
        assert!(est_premier_u128(2));
        assert!(!est_premier_u128(1));
        assert!(est_premier_u128(1_000_000_007));
        assert!(!est_premier_u128(561)); // Carmichael
        assert!(est_premier(&b(2).pow(127u32).checked_sub(&b(1)).unwrap()));
        assert!(!est_premier(&(b(2).pow(128u32) + 1)));
    }

    #[test]
    fn factorisation() {
        assert_eq!(facteurs_u128(360), vec![(2, 3), (3, 2), (5, 1)]);
        assert_eq!(facteurs_u128(600851475143), vec![(71, 1), (839, 1), (1471, 1), (6857, 1)]);
        let n = b(1_000_000_007) * b(998_244_353);
        assert_eq!(facteurs(&n), vec![(b(998_244_353), 1), (b(1_000_000_007), 1)]);
    }

    #[test]
    fn congruences() {
        assert_eq!(inverse_modulaire(&b(3), &b(11)), Some(b(4)));
        assert_eq!(restes_chinois(&[b(2), b(3), b(2)], &[b(3), b(5), b(7)]), Some((b(23), b(105))));
        assert_eq!(bezout(&b(240), &b(46)).0, b(2));
    }

    #[test]
    fn combinatoire() {
        assert_eq!(factorielle(25).to_string(), "15511210043330985984000000");
        assert_eq!(binomial(&b(50), &b(25)).to_string(), "126410606437752");
        assert_eq!(fibonacci(100).to_string(), "354224848179261915075");
        assert_eq!(partitions(100).to_string(), "190569292");
        assert_eq!(catalan(10), b(16796));
        assert_eq!(bell(5), b(52));
        assert_eq!(phi(&b(36)), b(12));
    }
}
