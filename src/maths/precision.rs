//! Valeur approchée d'une expression constante avec autant de chiffres
//! qu'on veut (`approx(π, 100)`), en virgule fixe sur des entiers sans
//! limite : un réel x est représenté par l'entier x·10ᵖ.
//!
//! Chaque calcul est refait avec plus de chiffres de garde tant que les deux
//! derniers résultats ne s'accordent pas sur les chiffres demandés.

use num_bigint::BigInt;
use num_integer::Integer;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};

use super::sym::{Cst, Fonc, Nb, Sym};

/// Nombre de chiffres significatifs le plus grand accepté.
pub const CHIFFRES_MAX: usize = 20_000;

/// Les `n` premiers chiffres significatifs de `s` (constante), ou `None` si
/// l'expression a des inconnues ou une fonction non prise en charge.
pub fn chiffres(s: &Sym, n: usize) -> Option<String> {
    let n = n.clamp(1, CHIFFRES_MAX);
    let mut garde = 20u32;
    let mut precedent: Option<String> = None;
    for _ in 0..5 {
        let p = n as u32 + garde;
        let ctx = Ctx::new(p);
        let v = ctx.eval(s)?;
        let texte = ctx.formater(&v, n);
        if precedent.as_deref() == Some(texte.as_str()) { return Some(texte); }
        precedent = Some(texte);
        garde += 30 + garde / 2;
    }
    precedent
}

/// Complexe en virgule fixe.
#[derive(Clone)]
struct C { re: BigInt, im: BigInt }

impl C {
    fn reel(re: BigInt) -> C { C { re, im: BigInt::zero() } }
    fn est_reel(&self) -> bool { self.im.is_zero() }
}

struct Ctx { p: u32, s: BigInt }

/// Division arrondie au plus proche (b non nul).
fn div_arrondi(a: &BigInt, b: &BigInt) -> BigInt {
    let (a, b) = if b.is_negative() { (-a, -b) } else { (a.clone(), b.clone()) };
    let num: BigInt = a * 2 + &b;
    let den: BigInt = b * 2;
    num.div_floor(&den)
}

impl Ctx {
    fn new(p: u32) -> Ctx { Ctx { p, s: BigInt::from(10).pow(p) } }

    fn un(&self) -> BigInt { self.s.clone() }
    fn rationnel(&self, q: &BigRational) -> BigInt { div_arrondi(&(q.numer() * &self.s), q.denom()) }
    fn mul(&self, a: &BigInt, b: &BigInt) -> BigInt { div_arrondi(&(a * b), &self.s) }
    fn div(&self, a: &BigInt, b: &BigInt) -> Option<BigInt> {
        if b.is_zero() { None } else { Some(div_arrondi(&(a * &self.s), b)) }
    }
    fn racine(&self, a: &BigInt) -> Option<BigInt> {
        if a.is_negative() { None } else { Some((a * &self.s).sqrt()) }
    }
    /// Racine q-ième d'un réel positif.
    fn racine_n(&self, a: &BigInt, q: u32) -> Option<BigInt> {
        if a.is_negative() { return None; }
        Some((a * self.s.pow(q - 1)).nth_root(q))
    }

    // ─── Constantes ────────────────────────────────────────────────────

    /// atan(1/k) par sa série.
    fn atan_inverse(&self, k: u32) -> BigInt {
        let k2 = BigInt::from(k) * k;
        let mut terme = &self.s / k;
        let mut total = terme.clone();
        let mut j = 1u64;
        while !terme.is_zero() {
            terme = &terme / &k2;
            let t = &terme / (2 * j + 1);
            if j % 2 == 1 { total -= t; } else { total += t; }
            j += 1;
        }
        total
    }

    /// π par la formule de Machin.
    fn pi(&self) -> BigInt { self.atan_inverse(5) * 16 - self.atan_inverse(239) * 4 }

    fn ln2(&self) -> BigInt {
        // ln 2 = 2 atanh(1/3)
        self.atanh_serie(&(&self.s / 3)) * 2
    }

    // ─── Fonctions réelles ─────────────────────────────────────────────

    fn exp(&self, x: &BigInt) -> BigInt {
        // exp(x) = exp(x/2ᵐ)^(2ᵐ), la série converge vite pour x/2ᵐ petit.
        let seuil = &self.s / 1000;
        let mut r = x.clone();
        let mut m = 0u32;
        while r.abs() > seuil {
            r = div_arrondi(&r, &BigInt::from(2));
            m += 1;
        }
        let mut somme = self.un();
        let mut terme = self.un();
        let mut k = 1u64;
        loop {
            terme = div_arrondi(&(self.mul(&terme, &r)), &BigInt::from(k));
            if terme.is_zero() { break; }
            somme += &terme;
            k += 1;
        }
        for _ in 0..m { somme = self.mul(&somme, &somme); }
        somme
    }

    fn atanh_serie(&self, z: &BigInt) -> BigInt {
        let z2 = self.mul(z, z);
        let mut puissance = z.clone();
        let mut total = z.clone();
        let mut j = 1u64;
        loop {
            puissance = self.mul(&puissance, &z2);
            let t = &puissance / (2 * j + 1);
            if t.is_zero() { break; }
            total += t;
            j += 1;
        }
        total
    }

    fn ln(&self, x: &BigInt) -> Option<BigInt> {
        if !x.is_positive() { return None; }
        // x = y·2ᵏ avec y dans [1/2, 1].
        let mut k = x.bits() as i64 - self.s.bits() as i64;
        let mut y = if k >= 0 { x >> (k as usize) } else { x << ((-k) as usize) };
        let moitie = &self.s / 2;
        while y > self.s { y >>= 1; k += 1; }
        while y < moitie { y <<= 1; k -= 1; }
        let z = self.div(&(&y - &self.s), &(&y + &self.s))?;
        Some(self.atanh_serie(&z) * 2 + self.ln2() * k)
    }

    fn atan(&self, x: &BigInt) -> BigInt {
        if x.is_zero() { return BigInt::zero(); }
        if x.is_negative() { return -self.atan(&-x); }
        if *x > self.s {
            // atan(x) = π/2 - atan(1/x)
            let inv = self.div(&self.s, x).unwrap_or_default();
            return self.pi() / 2 - self.atan(&inv);
        }
        // atan(x) = 2 atan(x / (1 + √(1 + x²))) jusqu'à x petit.
        let mut r = x.clone();
        let mut doublements = 0u32;
        let seuil = &self.s / 10;
        while r > seuil {
            let rac = self.racine(&(self.un() + self.mul(&r, &r))).unwrap_or_default();
            r = self.div(&r, &(self.un() + rac)).unwrap_or_default();
            doublements += 1;
        }
        let r2 = self.mul(&r, &r);
        let mut puissance = r.clone();
        let mut total = r.clone();
        let mut j = 1u64;
        loop {
            puissance = self.mul(&puissance, &r2);
            let t = &puissance / (2 * j + 1);
            if t.is_zero() { break; }
            if j % 2 == 1 { total -= t; } else { total += t; }
            j += 1;
        }
        total << doublements
    }

    /// (sin x, cos x)
    fn sin_cos(&self, x: &BigInt) -> (BigInt, BigInt) {
        // Réduction modulo 2π.
        let deux_pi = self.pi() * 2;
        let k = div_arrondi(x, &deux_pi);
        let r = x - deux_pi * k;
        let r2 = self.mul(&r, &r);
        let (mut sin, mut cos) = (r.clone(), self.un());
        let (mut ts, mut tc) = (r.clone(), self.un());
        let mut n = 1u64;
        loop {
            // tc = (-1)ⁿ r²ⁿ/(2n)!, ts = (-1)ⁿ r²ⁿ⁺¹/(2n+1)!
            tc = -div_arrondi(&self.mul(&tc, &r2), &BigInt::from((2 * n - 1) * (2 * n)));
            ts = -div_arrondi(&self.mul(&ts, &r2), &BigInt::from((2 * n) * (2 * n + 1)));
            if tc.is_zero() && ts.is_zero() { break; }
            cos += &tc;
            sin += &ts;
            n += 1;
        }
        (sin, cos)
    }

    fn reelle(&self, f: Fonc, x: &BigInt) -> Option<BigInt> {
        let un = self.un();
        Some(match f {
            Fonc::Sin => self.sin_cos(x).0,
            Fonc::Cos => self.sin_cos(x).1,
            Fonc::Tan => {
                let (s, c) = self.sin_cos(x);
                self.div(&s, &c)?
            }
            Fonc::Atan => self.atan(x),
            Fonc::Asin | Fonc::Acos => {
                if x.abs() > un { return None; }
                let asin = if x.abs() == un {
                    if x.is_negative() { -self.pi() / 2 } else { self.pi() / 2 }
                } else {
                    let r = self.racine(&(&un - self.mul(x, x)))?;
                    self.atan(&self.div(x, &r)?)
                };
                if f == Fonc::Asin { asin } else { self.pi() / 2 - asin }
            }
            Fonc::Exp => self.exp(x),
            Fonc::Ln => self.ln(x)?,
            Fonc::Sinh => (self.exp(x) - self.exp(&-x)) / 2,
            Fonc::Cosh => (self.exp(x) + self.exp(&-x)) / 2,
            Fonc::Tanh => {
                let (a, b) = (self.exp(x), self.exp(&-x));
                self.div(&(&a - &b), &(a + b))?
            }
            Fonc::Asinh => self.ln(&(x + self.racine(&(self.mul(x, x) + &un))?))?,
            Fonc::Acosh => {
                if *x < un { return None; }
                self.ln(&(x + self.racine(&(self.mul(x, x) - &un))?))?
            }
            Fonc::Atanh => {
                if x.abs() >= un { return None; }
                self.ln(&self.div(&(&un + x), &(&un - x))?)? / 2
            }
            Fonc::Abs => x.abs(),
            Fonc::Signe => x.signum() * &un,
            Fonc::Plancher => x.div_floor(&self.s) * &self.s,
            Fonc::Plafond => x.div_ceil(&self.s) * &self.s,
        })
    }

    // ─── Complexes ─────────────────────────────────────────────────────

    fn cmul(&self, a: &C, b: &C) -> C {
        C {
            re: self.mul(&a.re, &b.re) - self.mul(&a.im, &b.im),
            im: self.mul(&a.re, &b.im) + self.mul(&a.im, &b.re),
        }
    }

    fn cinv(&self, a: &C) -> Option<C> {
        let n = self.mul(&a.re, &a.re) + self.mul(&a.im, &a.im);
        Some(C { re: self.div(&a.re, &n)?, im: -self.div(&a.im, &n)? })
    }

    fn cexp(&self, a: &C) -> C {
        let m = self.exp(&a.re);
        if a.im.is_zero() { return C::reel(m); }
        let (s, c) = self.sin_cos(&a.im);
        C { re: self.mul(&m, &c), im: self.mul(&m, &s) }
    }

    fn cln(&self, a: &C) -> Option<C> {
        if a.est_reel() && a.re.is_positive() { return Some(C::reel(self.ln(&a.re)?)); }
        let module = self.racine(&(self.mul(&a.re, &a.re) + self.mul(&a.im, &a.im)))?;
        Some(C { re: self.ln(&module)?, im: self.arg(a)? })
    }

    /// Argument dans ]-π, π].
    fn arg(&self, a: &C) -> Option<BigInt> {
        if a.re.is_zero() && a.im.is_zero() { return None; }
        if a.re.is_zero() {
            return Some(if a.im.is_positive() { self.pi() / 2 } else { -self.pi() / 2 });
        }
        let t = self.atan(&self.div(&a.im, &a.re)?);
        Some(if a.re.is_positive() { t } else if a.im.is_negative() { t - self.pi() } else { t + self.pi() })
    }

    fn puissance_entiere(&self, b: &C, k: &BigInt) -> Option<C> {
        let mut e = k.abs().to_u64()?;
        let mut base = b.clone();
        let mut r = C::reel(self.un());
        while e > 0 {
            if e & 1 == 1 { r = self.cmul(&r, &base); }
            base = self.cmul(&base, &base);
            e >>= 1;
        }
        if k.is_negative() { self.cinv(&r) } else { Some(r) }
    }

    fn puissance(&self, b: &C, e: &Sym) -> Option<C> {
        if let Sym::Nb(Nb::Q(q)) = e {
            if q.is_integer() { return self.puissance_entiere(b, q.numer()); }
            // Base réelle positive (ou négative, racine impaire) : racine exacte.
            let q_den = q.denom().to_u32()?;
            if b.est_reel() && (b.re.is_positive() || q_den % 2 == 1) {
                let p = self.puissance_entiere(b, q.numer())?;
                let r = self.racine_n(&p.re.abs(), q_den)?;
                return Some(C::reel(if p.re.is_negative() { -r } else { r }));
            }
        }
        // Cas général : exp(e·ln b).
        let e = self.eval(e)?;
        if b.re.is_zero() && b.im.is_zero() {
            return if e.re.is_positive() { Some(C::reel(BigInt::zero())) } else { None };
        }
        let l = self.cln(b)?;
        Some(self.cexp(&self.cmul(&e, &l)))
    }

    fn eval(&self, s: &Sym) -> Option<C> {
        Some(match s {
            Sym::Nb(Nb::Q(q)) => C::reel(self.rationnel(q)),
            Sym::Nb(Nb::F(f)) => C::reel(self.rationnel(&BigRational::from_float(*f)?)),
            Sym::Cst(Cst::Pi) => C::reel(self.pi()),
            Sym::Cst(Cst::E) => C::reel(self.exp(&self.un())),
            Sym::Cst(Cst::I) => C { re: BigInt::zero(), im: self.un() },
            Sym::Somme(v) => {
                let mut t = C::reel(BigInt::zero());
                for x in v {
                    let y = self.eval(x)?;
                    t.re += y.re;
                    t.im += y.im;
                }
                t
            }
            Sym::Produit(v) => {
                let mut t = C::reel(self.un());
                for x in v { t = self.cmul(&t, &self.eval(x)?); }
                t
            }
            Sym::Puiss(b, e) => {
                let b = self.eval(b)?;
                self.puissance(&b, e)?
            }
            Sym::Fn(f, a) => {
                let x = self.eval(a)?;
                match f {
                    Fonc::Exp => self.cexp(&x),
                    Fonc::Ln => self.cln(&x)?,
                    Fonc::Abs if !x.est_reel() => C::reel(self.racine(&(self.mul(&x.re, &x.re) + self.mul(&x.im, &x.im)))?),
                    _ if x.est_reel() => C::reel(self.reelle(*f, &x.re)?),
                    _ => return None,
                }
            }
            Sym::Var(_) | Sym::Egal(..) | Sym::Ineg(..) | Sym::Indef => return None,
        })
    }

    // ─── Écriture ──────────────────────────────────────────────────────

    /// `n` chiffres significatifs d'un complexe (partie imaginaire omise si
    /// elle est nulle à la précision du calcul).
    fn formater(&self, v: &C, n: usize) -> String {
        // Parties plus petites que 10^(p-10) fois l'autre : bruit de calcul.
        let negligeable = |x: &BigInt, devant: &BigInt| {
            x.abs() * BigInt::from(10).pow(self.p.saturating_sub(n as u32 + 5).max(10)) <= devant.abs().max(BigInt::one())
                || x.abs() < BigInt::from(10).pow(5)
        };
        let im_nul = v.im.is_zero() || negligeable(&v.im, &v.re.abs().max(self.s.clone()));
        let re_nul = v.re.is_zero() || (!im_nul && negligeable(&v.re, &v.im.abs().max(self.s.clone())))
            || (im_nul && v.re.abs() < BigInt::from(10).pow(5));
        match (re_nul, im_nul) {
            (true, true) => "0".to_string(),
            (_, true) => self.decimal(&v.re, n),
            (true, false) => format!("{}i", self.decimal(&v.im, n)),
            (false, false) => {
                let im = self.decimal(&v.im.abs(), n);
                let signe = if v.im.is_negative() { "-" } else { "+" };
                format!("{} {} {}i", self.decimal(&v.re, n), signe, im)
            }
        }
    }

    /// Écriture décimale de x/10ᵖ avec `n` chiffres significatifs.
    fn decimal(&self, x: &BigInt, n: usize) -> String {
        let signe = if x.is_negative() { "-" } else { "" };
        let d = x.abs().to_string();
        // x = 0.d × 10^(len - p) en notation « 0,d ».
        let mut exp10 = d.len() as i64 - self.p as i64;
        let mut chiffres: Vec<u8> = d.bytes().map(|b| b - b'0').collect();
        if chiffres.len() > n {
            let arrondir = chiffres[n] >= 5;
            chiffres.truncate(n);
            if arrondir {
                let mut i = n;
                loop {
                    if i == 0 { chiffres.insert(0, 1); chiffres.truncate(n); exp10 += 1; break; }
                    i -= 1;
                    if chiffres[i] == 9 { chiffres[i] = 0; } else { chiffres[i] += 1; break; }
                }
            }
        }
        // Zéros de fin inutiles.
        while chiffres.len() > 1 && chiffres.last() == Some(&0) && (chiffres.len() as i64) > exp10 { chiffres.pop(); }
        let texte: String = chiffres.iter().map(|c| (b'0' + c) as char).collect();
        if (-6..=(n as i64).max(21)).contains(&exp10) {
            if exp10 <= 0 {
                format!("{signe}0.{}{}", "0".repeat((-exp10) as usize), texte)
            } else if exp10 as usize >= texte.len() {
                format!("{signe}{}{}", texte, "0".repeat(exp10 as usize - texte.len()))
            } else {
                let (a, b) = texte.split_at(exp10 as usize);
                format!("{signe}{a}.{b}")
            }
        } else {
            let (a, b) = texte.split_at(1);
            let b = if b.is_empty() { String::new() } else { format!(".{b}") };
            format!("{signe}{a}{b}e{}", exp10 - 1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::maths::sym::{self, fonction};

    #[test]
    fn constantes() {
        assert_eq!(chiffres(&sym::pi(), 50).unwrap(), "3.1415926535897932384626433832795028841971693993751");
        assert_eq!(chiffres(&Sym::Cst(Cst::E), 30).unwrap(), "2.71828182845904523536028747135");
        assert_eq!(chiffres(&sym::racine(sym::n(2)), 40).unwrap(), "1.41421356237309504880168872420969807857");
        assert_eq!(chiffres(&fonction(Fonc::Ln, sym::n(2)), 25).unwrap(), "0.6931471805599453094172321");
    }

    #[test]
    fn fonctions() {
        // sin(1), atan(1)·4 = π, e^(iπ) = -1
        assert_eq!(chiffres(&fonction(Fonc::Sin, sym::n(1)), 20).unwrap(), "0.84147098480789650665");
        assert_eq!(chiffres(&sym::fois(sym::n(4), fonction(Fonc::Atan, sym::n(1))), 30).unwrap(), "3.14159265358979323846264338328");
        let e_i_pi = fonction(Fonc::Exp, sym::fois(Sym::Cst(Cst::I), sym::pi()));
        assert_eq!(chiffres(&e_i_pi, 20).unwrap(), "-1");
        assert_eq!(chiffres(&sym::n(1000), 3).unwrap(), "1000");
        assert_eq!(chiffres(&sym::q(1, 3), 5).unwrap(), "0.33333");
        assert_eq!(chiffres(&sym::puissance(sym::n(10), sym::n(-30)), 3).unwrap(), "1e-30");
    }
}
