//! Probabilités : lois usuelles (densité/probabilité, fonction de
//! répartition, quantile, espérance, variance) et tirages aléatoires.
//!
//! Lois discrètes : binomiale, Poisson, géométrique, hypergéométrique,
//! uniforme discrète. Continues : normale, exponentielle, uniforme, Student,
//! khi², Fisher, gamma, bêta.

use crate::hasard;

use super::fonctions::{erfc, lgamma};

/// Termes à calculer pour P(a, x) ou Q(a, x) : près de x = a, il en faut
/// environ 9·√a pour que les suivants soient négligeables.
fn termes_gamma(a: f64) -> usize {
    1000 + (10.0 * a.sqrt()) as usize
}

/// Γ régularisée inférieure P(a, x).
pub fn gamma_inc(a: f64, x: f64) -> f64 {
    if x <= 0.0 { return 0.0; }
    if x.is_infinite() { return 1.0; }
    if a > 1e7 {
        // Ici les arrondis de a·ln(a) coûtent plus que l'approximation de
        // Wilson et Hilferty, dont l'erreur décroît comme 1/a.
        return normale_repartition((x / a).cbrt(), 1.0 - 1.0 / (9.0 * a), (1.0 / (9.0 * a)).sqrt());
    }
    if x < a + 1.0 {
        // Série
        let mut terme = 1.0 / a;
        let mut somme = terme;
        let mut n = a;
        for _ in 0..termes_gamma(a) {
            n += 1.0;
            terme *= x / n;
            somme += terme;
            if terme.abs() < somme.abs() * 1e-16 { break; }
        }
        (somme.ln() - x + a * x.ln() - lgamma(a)).exp()
    } else {
        1.0 - gamma_inc_sup(a, x)
    }
}

/// Γ régularisée supérieure Q(a, x) (fraction continue de Lentz).
fn gamma_inc_sup(a: f64, x: f64) -> f64 {
    let tiny = 1e-300;
    let mut b = x + 1.0 - a;
    let mut c = 1.0 / tiny;
    let mut d = 1.0 / b;
    let mut h = d;
    for i in 1..termes_gamma(a) {
        let an = -(i as f64) * (i as f64 - a);
        b += 2.0;
        d = an * d + b;
        if d.abs() < tiny { d = tiny; }
        c = b + an / c;
        if c.abs() < tiny { c = tiny; }
        d = 1.0 / d;
        let delta = d * c;
        h *= delta;
        if (delta - 1.0).abs() < 1e-16 { break; }
    }
    (-x + a * x.ln() - lgamma(a)).exp() * h
}

/// Bêta incomplète régularisée I_x(a, b).
pub fn beta_inc(a: f64, b: f64, x: f64) -> f64 {
    if x <= 0.0 { return 0.0; }
    if x >= 1.0 { return 1.0; }
    let ln_front = lgamma(a + b) - lgamma(a) - lgamma(b) + a * x.ln() + b * (1.0 - x).ln();
    if x < (a + 1.0) / (a + b + 2.0) {
        ln_front.exp() * beta_cf(a, b, x) / a
    } else {
        1.0 - (ln_front.exp() * beta_cf(b, a, 1.0 - x) / b)
    }
}

fn beta_cf(a: f64, b: f64, x: f64) -> f64 {
    let tiny = 1e-300;
    let (qab, qap, qam) = (a + b, a + 1.0, a - 1.0);
    let mut c = 1.0;
    let mut d = 1.0 - qab * x / qap;
    if d.abs() < tiny { d = tiny; }
    d = 1.0 / d;
    let mut h = d;
    for m in 1..1000 {
        let m = m as f64;
        let m2 = 2.0 * m;
        let aa = m * (b - m) * x / ((qam + m2) * (a + m2));
        d = 1.0 + aa * d;
        if d.abs() < tiny { d = tiny; }
        c = 1.0 + aa / c;
        if c.abs() < tiny { c = tiny; }
        d = 1.0 / d;
        h *= d * c;
        let aa = -(a + m) * (qab + m) * x / ((a + m2) * (qap + m2));
        d = 1.0 + aa * d;
        if d.abs() < tiny { d = tiny; }
        c = 1.0 + aa / c;
        if c.abs() < tiny { c = tiny; }
        d = 1.0 / d;
        let delta = d * c;
        h *= delta;
        if (delta - 1.0).abs() < 1e-16 { break; }
    }
    h
}

// ─── Normale ─────────────────────────────────────────────────────────────

pub fn normale_densite(x: f64, mu: f64, sigma: f64) -> f64 {
    let z = (x - mu) / sigma;
    (-0.5 * z * z).exp() / (sigma * (2.0 * std::f64::consts::PI).sqrt())
}

pub fn normale_repartition(x: f64, mu: f64, sigma: f64) -> f64 {
    0.5 * erfc(-(x - mu) / (sigma * std::f64::consts::SQRT_2))
}

/// Quantile de la loi normale centrée réduite (Wichura, AS241, ~1e-16).
/// Coefficients recopiés tels que publiés.
#[allow(clippy::inconsistent_digit_grouping, clippy::excessive_precision)]
pub fn normale_quantile_std(p: f64) -> f64 {
    if p <= 0.0 { return f64::NEG_INFINITY; }
    if p >= 1.0 { return f64::INFINITY; }
    let q = p - 0.5;
    if q.abs() <= 0.425 {
        let r = 0.180625 - q * q;
        return q * (((((((r * 2509.080_928_730_122_7 + 33430.575_583_588_128) * r + 67265.770_927_008_7) * r
            + 45921.953_931_549_87) * r + 13731.693_765_509_461) * r + 1971.590_950_306_551_3) * r
            + 133.141_667_891_784_38) * r + 3.387_132_872_796_366_5)
            / (((((((r * 5226.495_278_852_545 + 28729.085_735_721_943) * r + 39307.895_800_092_71) * r
            + 21213.794_301_586_597) * r + 5394.196_021_424_751) * r + 687.187_007_492_057_9) * r
            + 42.313_330_701_600_91) * r + 1.0);
    }
    let r = if q < 0.0 { p } else { 1.0 - p };
    let r = (-r.ln()).sqrt();
    let val = if r <= 5.0 {
        let r = r - 1.6;
        (((((((r * 7.745_450_142_783_414e-4 + 0.022_723_844_989_269_184) * r + 0.241_780_725_177_450_6) * r
            + 1.270_458_252_452_368_4) * r + 3.647_848_324_763_204_5) * r + 5.769_497_221_460_691) * r
            + 4.630_337_846_156_546) * r + 1.423_437_110_749_683_5)
            / (((((((r * 1.050_750_071_644_416_9e-9 + 5.475_938_084_995_345e-4) * r + 0.015_198_666_563_616_457) * r
            + 0.148_103_976_427_480_08) * r + 0.689_767_334_985_1) * r + 1.676_384_830_183_803_8) * r
            + 2.053_191_626_637_759) * r + 1.0)
    } else {
        let r = r - 5.0;
        (((((((r * 2.010_334_399_292_288_1e-7 + 2.711_555_568_743_487_6e-5) * r + 0.001_242_660_947_388_078_4) * r
            + 0.026_532_189_526_576_124) * r + 0.296_560_571_828_504_9) * r + 1.784_826_539_917_291_3) * r
            + 5.463_784_911_164_114) * r + 6.657_904_643_501_103)
            / (((((((r * 2.044_263_103_389_939_7e-15 + 1.421_511_758_316_446e-7) * r + 1.846_318_317_510_054_8e-5) * r
            + 7.868_691_311_456_133e-4) * r + 0.014_875_361_290_850_615) * r + 0.136_929_880_922_735_8) * r
            + 0.599_832_206_555_888) * r + 1.0)
    };
    if q < 0.0 { -val } else { val }
}

// ─── Discrètes ───────────────────────────────────────────────────────────

fn ln_binomial(n: f64, k: f64) -> f64 { lgamma(n + 1.0) - lgamma(k + 1.0) - lgamma(n - k + 1.0) }

pub fn binomiale_proba(k: i64, n: i64, p: f64) -> f64 {
    if k < 0 || k > n { return 0.0; }
    if p == 0.0 { return if k == 0 { 1.0 } else { 0.0 }; }
    if p == 1.0 { return if k == n { 1.0 } else { 0.0 }; }
    (ln_binomial(n as f64, k as f64) + k as f64 * p.ln() + (n - k) as f64 * (1.0 - p).ln()).exp()
}

pub fn binomiale_repartition(k: i64, n: i64, p: f64) -> f64 {
    if k < 0 { return 0.0; }
    if k >= n { return 1.0; }
    // P(X ≤ k) = I_(1−p)(n − k, k + 1)
    beta_inc((n - k) as f64, (k + 1) as f64, 1.0 - p)
}

pub fn poisson_proba(k: i64, lambda: f64) -> f64 {
    if k < 0 { return 0.0; }
    if lambda == 0.0 { return if k == 0 { 1.0 } else { 0.0 }; }
    (k as f64 * lambda.ln() - lambda - lgamma(k as f64 + 1.0)).exp()
}

pub fn poisson_repartition(k: i64, lambda: f64) -> f64 {
    if k < 0 { return 0.0; }
    // P(X ≤ k) = Q(k + 1, λ)
    1.0 - gamma_inc((k + 1) as f64, lambda)
}

pub fn geometrique_proba(k: i64, p: f64) -> f64 {
    if k < 1 { 0.0 } else { (1.0 - p).powi((k - 1) as i32) * p }
}

pub fn geometrique_repartition(k: i64, p: f64) -> f64 {
    if k < 1 { 0.0 } else { 1.0 - (1.0 - p).powi(k as i32) }
}

/// Hypergéométrique : k succès en n tirages sans remise dans N objets dont K succès.
pub fn hypergeometrique_proba(k: i64, n_tot: i64, k_succes: i64, n: i64) -> f64 {
    if k < 0 || k > k_succes || k > n || n - k > n_tot - k_succes { return 0.0; }
    (ln_binomial(k_succes as f64, k as f64) + ln_binomial((n_tot - k_succes) as f64, (n - k) as f64) - ln_binomial(n_tot as f64, n as f64)).exp()
}

// ─── Continues ───────────────────────────────────────────────────────────

pub fn student_densite(t: f64, nu: f64) -> f64 {
    (lgamma((nu + 1.0) / 2.0) - lgamma(nu / 2.0)).exp() / (nu * std::f64::consts::PI).sqrt() * (1.0 + t * t / nu).powf(-(nu + 1.0) / 2.0)
}

pub fn student_repartition(t: f64, nu: f64) -> f64 {
    let x = nu / (nu + t * t);
    let demi = 0.5 * beta_inc(nu / 2.0, 0.5, x);
    if t > 0.0 { 1.0 - demi } else { demi }
}

pub fn khi2_densite(x: f64, k: f64) -> f64 {
    if x < 0.0 { return 0.0; }
    if x == 0.0 { return if k == 2.0 { 0.5 } else if k < 2.0 { f64::INFINITY } else { 0.0 }; }
    ((k / 2.0 - 1.0) * x.ln() - x / 2.0 - (k / 2.0) * 2f64.ln() - lgamma(k / 2.0)).exp()
}

pub fn khi2_repartition(x: f64, k: f64) -> f64 { if x <= 0.0 { 0.0 } else { gamma_inc(k / 2.0, x / 2.0) } }

/// P(X > x) pour le khi-deux à k degrés de liberté : juste même quand elle
/// est minuscule, ce que 1 − répartition ne donne pas.
pub fn khi2_survie(x: f64, k: f64) -> f64 {
    let (a, x) = (k / 2.0, x / 2.0);
    if x <= 0.0 { 1.0 } else if x < a + 1.0 || a > 1e7 { 1.0 - gamma_inc(a, x) } else { gamma_inc_sup(a, x) }
}

pub fn fisher_repartition(x: f64, d1: f64, d2: f64) -> f64 {
    if x <= 0.0 { 0.0 } else { beta_inc(d1 / 2.0, d2 / 2.0, d1 * x / (d1 * x + d2)) }
}

/// P(F > x) : juste même quand elle est minuscule.
pub fn fisher_survie(x: f64, d1: f64, d2: f64) -> f64 {
    if x <= 0.0 { 1.0 } else { beta_inc(d2 / 2.0, d1 / 2.0, d2 / (d1 * x + d2)) }
}

pub fn fisher_densite(x: f64, d1: f64, d2: f64) -> f64 {
    if x <= 0.0 { return 0.0; }
    let ln = 0.5 * (d1 * (d1 * x).ln() + d2 * d2.ln() - (d1 + d2) * (d1 * x + d2).ln()) - x.ln()
        - (lgamma(d1 / 2.0) + lgamma(d2 / 2.0) - lgamma((d1 + d2) / 2.0));
    ln.exp()
}

pub fn gamma_densite(x: f64, k: f64, theta: f64) -> f64 {
    if x < 0.0 { 0.0 } else { ((k - 1.0) * x.ln() - x / theta - lgamma(k) - k * theta.ln()).exp() }
}

pub fn beta_densite(x: f64, a: f64, b: f64) -> f64 {
    if !(0.0..=1.0).contains(&x) { 0.0 } else { ((a - 1.0) * x.ln() + (b - 1.0) * (1.0 - x).ln() - (lgamma(a) + lgamma(b) - lgamma(a + b))).exp() }
}

/// Quantile par inversion numérique (Brent) d'une répartition continue croissante.
pub fn quantile_numerique(cdf: &dyn Fn(f64) -> f64, p: f64, mut a: f64, mut b: f64) -> f64 {
    if p <= 0.0 { return a; }
    if p >= 1.0 { return b; }
    // Élargir l'intervalle si besoin.
    let mut k = 0;
    while cdf(a) > p && k < 200 { a = if a < 0.0 { a * 2.0 } else { a - 1.0 }; k += 1; }
    while cdf(b) < p && k < 400 { b = if b > 0.0 { b * 2.0 } else { b + 1.0 }; k += 1; }
    super::analyse::brent(&|x| cdf(x) - p, a, b, 1e-15, 300).unwrap_or(f64::NAN)
}

// ─── Tirages ─────────────────────────────────────────────────────────────

pub fn tirer_normale(mu: f64, sigma: f64) -> f64 {
    hasard::avec(|h| h.normale(mu, sigma))
}

pub fn tirer_exponentielle(lambda: f64) -> f64 {
    hasard::avec(|h| h.exponentielle(lambda))
}

pub fn tirer_binomiale(n: i64, p: f64) -> i64 {
    if n <= 1000 {
        (0..n).filter(|_| hasard::reel() < p).count() as i64
    } else {
        // Inversion de la répartition à partir de la normale approchée.
        let u = hasard::reel();
        let mut k = (n as f64 * p + (n as f64 * p * (1.0 - p)).sqrt() * normale_quantile_std(u)).round().clamp(0.0, n as f64) as i64;
        while k > 0 && binomiale_repartition(k - 1, n, p) >= u { k -= 1; }
        while k < n && binomiale_repartition(k, n, p) < u { k += 1; }
        k
    }
}

pub fn tirer_poisson(lambda: f64) -> i64 {
    if lambda < 30.0 {
        let l = (-lambda).exp();
        let mut k = 0;
        let mut p = 1.0;
        loop {
            p *= hasard::reel();
            if p <= l { return k; }
            k += 1;
        }
    }
    let u = hasard::reel();
    let mut k = (lambda + lambda.sqrt() * normale_quantile_std(u)).round().max(0.0) as i64;
    while k > 0 && poisson_repartition(k - 1, lambda) >= u { k -= 1; }
    while poisson_repartition(k, lambda) < u { k += 1; }
    k
}

pub fn tirer_geometrique(p: f64) -> i64 {
    let u = hasard::reel_non_nul();
    if p >= 1.0 { 1 } else { (u.ln() / (1.0 - p).ln()).ceil().max(1.0) as i64 }
}

/// P(T > t) pour la loi de Student décentrée : T = (Z + `decentrage`) / S,
/// où Z est normale et S² un khi-deux divisé par ses degrés de liberté.
/// Moyenne de Φ(décentrage − t·s) sur la loi de S (Simpson).
pub fn student_decentre_survie(t: f64, nu: f64, decentrage: f64) -> f64 {
    const PAS: usize = 4000;
    let largeur = 12.0 / (2.0 * nu).sqrt();
    let (debut, fin) = ((1.0 - largeur).max(0.0), 1.0 + largeur);
    let (mut somme, mut total) = (0.0, 0.0);
    for i in 0..=PAS {
        let ecart = debut - 1.0 + (fin - debut) * i as f64 / PAS as f64;
        // Densité de S à une constante près ; 0 en s = 0 dès que ν > 1.
        let ln = if nu == 1.0 { 0.0 } else { (nu - 1.0) * ecart.ln_1p() };
        let poids = (ln - nu * ecart * (1.0 + ecart / 2.0)).exp() * if i == 0 || i == PAS { 1.0 } else if i % 2 == 1 { 4.0 } else { 2.0 };
        total += poids;
        somme += poids * normale_repartition(decentrage - t * (1.0 + ecart), 0.0, 1.0);
    }
    somme / total
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Près de x = a, la série a besoin de plus en plus de termes : arrêtée
    /// trop tôt, elle donnait 0.34 au lieu de 0.50 pour a = 10⁶. Référence :
    /// P(a, a) = 1/2 + 1/(3·√(2πa)) + O(a^(−3/2)).
    #[test]
    fn gamma_incomplete_grands_parametres() {
        for a in [1e4, 1e5, 1e6, 0.99e7, 1.01e7, 1e9, 1e12] {
            let attendu = 0.5 + 1.0 / (3.0 * (2.0 * std::f64::consts::PI * a).sqrt());
            assert!((gamma_inc(a, a) - attendu).abs() < 1e-7, "P({a}, {a}) = {}", gamma_inc(a, a));
            // Juste au-dessus de a + 1 : l'autre développement.
            let (sous, sur) = (gamma_inc(a, a + 0.999), gamma_inc(a, a + 1.001));
            assert!(sous <= sur && sur - sous < 1e-4, "raccord en {a} : {sous} puis {sur}");
        }
        // Les deux méthodes, de part et d'autre du seuil, à z = −3 et z = 3.
        for z in [-3.0, 3.0] {
            let p = |a: f64| gamma_inc(a, a + z * a.sqrt() + (z * z - 1.0) / 3.0);
            assert!((p(0.999_999e7) - p(1.000_001e7)).abs() < 1e-7, "z = {z}");
        }
    }

    /// Queues de distribution : références calculées à 30 chiffres (mpmath).
    #[test]
    fn queues_minuscules() {
        let proche = |x: f64, attendu: f64| assert!((x / attendu - 1.0).abs() < 1e-11, "{x} au lieu de {attendu}");
        for (x, k, attendu) in [(0.5, 1.0, 0.479_500_122_186_953_5), (3.84, 1.0, 0.050_043_521_248_705_1), (100.0, 1.0, 1.523_970_604_832_105e-23), (1000.0, 3.0, 1.799_420_876_531_447_7e-216), (2.0, 40.0, 1.0), (700.0, 40.0, 1.876_267_576_832_959_6e-121)] {
            proche(khi2_survie(x, k), attendu);
        }
        for (x, a, b, attendu) in [(0.5, 2.0, 12.0, 0.618_624_851_325_171_6), (9.59, 2.0, 12.0, 0.003_249_606_772_460_634), (500.0, 3.0, 20.0, 5.720_958_909_263_186e-19), (1e6, 1.0, 30.0, 2.072_003_483_111_733e-69), (1e-3, 5.0, 7.0, 0.999_999_852_300_230_7)] {
            proche(fisher_survie(x, a, b), attendu);
        }
        assert_eq!((khi2_survie(0.0, 3.0), fisher_survie(0.0, 2.0, 5.0)), (1.0, 1.0));
    }

    #[test]
    fn lois() {
        assert!((normale_repartition(1.96, 0.0, 1.0) - 0.975_002_104_851_780_1).abs() < 1e-12);
        assert!((normale_quantile_std(0.975) - 1.959_963_984_540_054).abs() < 1e-12);
        assert!((binomiale_proba(3, 10, 0.5) - 0.117_187_5).abs() < 1e-14);
        let s: f64 = (0..=4).map(|k| binomiale_proba(k, 10, 0.3)).sum();
        assert!((binomiale_repartition(4, 10, 0.3) - s).abs() < 1e-12);
        let s: f64 = (0..=3).map(|k| poisson_proba(k, 2.5)).sum();
        assert!((poisson_repartition(3, 2.5) - s).abs() < 1e-12);
        assert!((student_repartition(2.0, 10.0) - 0.963_305_982_614_406_6).abs() < 1e-10);
        assert!((khi2_repartition(3.84, 1.0) - 0.949_956_478_751_294_9).abs() < 1e-10);
    }

    /// Recalculé avec mpmath (intégrale à 30 chiffres).
    #[test]
    fn student_decentre() {
        for (t, nu, decentrage, attendu) in [
            (2.0, 10.0, 1.0, 0.19238843747),
            (2.0, 10.0, -1.0, 0.00330248576663),
            (4.302652729911275, 2.0, 2.0, 0.218004474528),
            (12.706204736432095, 1.0, 3.0, 0.186108074243),
            (1.98, 100.0, 2.5, 0.698436402421),
            (1.96, 5000.0, 0.0, 0.0250256261459),
        ] {
            let p = student_decentre_survie(t, nu, decentrage);
            assert!((p - attendu).abs() < 1e-9, "t = {t}, ν = {nu}, δ = {decentrage} : {p} au lieu de {attendu}");
        }
        // Sans décentrage : la loi de Student ordinaire.
        for nu in [1.0, 2.0, 5.0, 40.0, 1e4] {
            assert!((student_decentre_survie(1.7, nu, 0.0) - (1.0 - student_repartition(1.7, nu))).abs() < 1e-8, "ν = {nu}");
        }
    }
}
