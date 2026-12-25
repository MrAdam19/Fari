//! Affichage des réels de Fari, sans `core::fmt`.
//!
//! Une seule règle pour l'interpréteur, la runtime des programmes compilés
//! et les programmes compilés sans runtime (« niveau 4 ») :
//!
//! - `∞`, `-∞`, et `NaN` (quel que soit son signe) ;
//! - un réel entier s'écrit avec tous ses chiffres exacts suivis de `.0`
//!   (`1e300` en a 301 ; `-0.0` garde son signe) ;
//! - sinon, le réel est arrondi exactement à 10 décimales (à égale
//!   distance, vers le chiffre pair), puis ses zéros de fin sont retirés ;
//!   l'écriture la plus courte qui se relit à l'identique le remplace si
//!   elle est plus courte (`2461222.9166666665`, pas `2461222.9166666666`) ;
//!   un résultat nul s'écrit `0.0` (sans signe), un résultat entier reçoit
//!   `.0` (`2.99999999999` s'affiche `3.0`).
//!
//! C'est exactement ce que donnaient `format!("{:.1}")`, `format!("{:.10}")`
//! et `format!("{}")` de Rust, qui restent l'oracle des tests. Le calcul
//! n'emploie que des entiers de 64 bits, des multiplications et des
//! décalages sur 128 bits (aucune division sur 128 bits) et un petit
//! nombre en base 10⁹ pour les grands réels entiers : il se transcrit tel
//! quel dans le code produit par `fari compiler`.
//!
//! Pourquoi l'écriture la plus courte ne se cherche qu'avec 9 décimales au
//! plus : elle ne remplace l'arrondi à 10 décimales que si elle a moins de
//! décimales que lui. Elle est à moins d'un demi-écart entre réels voisins
//! de la valeur exacte ; quand cet écart est inférieur à 10⁻¹⁰ (réels de
//! valeur absolue inférieure à 2¹⁹), l'arrondi à 10 décimales tombe donc
//! sur elle et elles ont la même longueur. Les tests le vérifient.

use alloc::string::String;

/// Taille du tampon suffisant pour tout réel : `-` puis 309 chiffres et `.0`.
pub const TAILLE_MAX: usize = 320;

const DIX_PUISSANCE_10: u64 = 10_000_000_000;
const MILLIARD: u64 = 1_000_000_000;

/// L'affichage de `f` (voir la règle en tête du module).
pub fn afficher(f: f64) -> String {
    let mut tampon = [0u8; TAILLE_MAX];
    let n = ecrire(f, &mut tampon);
    let mut s = String::with_capacity(n);
    // Seuls des chiffres ASCII, `-`, `.`, `NaN` et `∞` sont écrits.
    s.push_str(core::str::from_utf8(&tampon[..n]).unwrap_or("NaN"));
    s
}

/// Écrit l'affichage de `f` au début de `sortie` et rend sa longueur.
pub fn ecrire(f: f64, sortie: &mut [u8; TAILLE_MAX]) -> usize {
    let bits = f.to_bits();
    let negatif = bits >> 63 != 0;
    let exposant = ((bits >> 52) & 0x7ff) as i32;
    let fraction = bits & ((1u64 << 52) - 1);
    let mut e = Ecrivain { sortie, n: 0 };

    if exposant == 0x7ff {
        if fraction != 0 {
            e.octets(b"NaN");
        } else {
            if negatif {
                e.octet(b'-');
            }
            e.octets("∞".as_bytes());
        }
        return e.n;
    }
    // Valeur exacte : m × 2^q, m entier de 53 bits au plus.
    let (m, q) = if exposant == 0 { (fraction, -1074) } else { (fraction | (1u64 << 52), exposant - 1075) };

    // Réel entier (zéro compris) : tous ses chiffres, puis « .0 ».
    let entier_exact = m == 0 || q >= 0 || (-q < 64 && m & ((1u64 << -q) - 1) == 0);
    if entier_exact {
        if negatif {
            e.octet(b'-');
        }
        if m == 0 {
            e.octet(b'0');
        } else if q < 0 {
            e.entier(m >> -q);
        } else if q <= 11 {
            e.entier(m << q);
        } else {
            e.grand_entier(m, q as u32);
        }
        e.octets(b".0");
        return e.n;
    }

    // Réel non entier : p ≥ 1 chiffres binaires après la virgule.
    let p = (-q) as u32;
    let (mut ent, frac) = if p < 64 { (m >> p, m & ((1u64 << p) - 1)) } else { (0, m) };

    // Arrondi exact à 10 décimales, égalité vers le pair :
    // d = arrondi(frac × 10¹⁰ / 2^p). frac × 10¹⁰ < 2⁸⁷ : au-delà de
    // p = 88, le quotient est inférieur à ½ et l'arrondi vaut 0.
    let mut d = 0u64;
    if p < 88 {
        let produit = frac as u128 * DIX_PUISSANCE_10 as u128;
        let quotient = (produit >> p) as u64;
        let reste = produit & ((1u128 << p) - 1);
        let moitie = 1u128 << (p - 1);
        d = if reste > moitie || (reste == moitie && quotient & 1 == 1) { quotient + 1 } else { quotient };
    }
    if d == DIX_PUISSANCE_10 {
        ent += 1;
        d = 0;
    }
    // Nombre de décimales après le retrait des zéros de fin.
    let mut decimales = 10u32;
    while decimales > 0 && d.is_multiple_of(10) {
        d /= 10;
        decimales -= 1;
    }

    if decimales == 0 {
        // « 0 » et « -0 » s'affichent « 0.0 » ; un entier reçoit « .0 ».
        if ent == 0 {
            e.octets(b"0.0");
        } else {
            if negatif {
                e.octet(b'-');
            }
            e.entier(ent);
            e.octets(b".0");
        }
        return e.n;
    }

    // L'écriture la plus courte, si elle a moins de décimales.
    if let Some((k, c)) = plus_courte(m, p, frac, decimales) {
        decimales = k;
        d = c;
    }
    if negatif {
        e.octet(b'-');
    }
    e.entier(ent);
    e.octet(b'.');
    e.chiffres(d, decimales);
    e.n
}

/// Cherche l'écriture la plus courte qui se relit à l'identique, avec
/// moins de `max` décimales (règle de `format!("{}")` : le moins de
/// chiffres possible, puis le plus proche de la valeur exacte, et vers le
/// haut à égale distance). Rend ses décimales `(k, c)` : `c` sur `k`
/// chiffres. Sa partie entière est celle de la valeur : aucun entier ne se
/// relit en un réel non entier.
fn plus_courte(m: u64, p: u32, frac: u64, max: u32) -> Option<(u32, u64)> {
    // Assez grand pour que l'écart entre voisins dépasse 10⁻¹⁰ (voir la
    // tête du module) ; borné pour que les calculs tiennent sur 128 bits.
    if max < 2 || p > 60 {
        return None;
    }
    // Unités de 2^-(p+2) : la valeur, et les demi-écarts jusqu'aux voisins
    // (celui du dessous est deux fois plus proche au début d'une puissance
    // de deux). Les bornes se relisent en la valeur si m est pair.
    let x = (frac as u128) << 2;
    let moins: u128 = if m == 1u64 << 52 { 1 } else { 2 };
    let plus: u128 = 2;
    let inclus = m & 1 == 0;
    let echelle = 1u128 << (p + 2);
    let mut puissance: u128 = 1;
    for k in 1..max {
        puissance *= 10;
        let a = x * puissance;
        let c = (a >> (p + 2)) as u64;
        let r = a & (echelle - 1);
        let (mm, pp) = (moins * puissance, plus * puissance);
        let bas = if inclus { r <= mm } else { r < mm };
        let haut = if inclus { echelle - r <= pp } else { echelle - r < pp };
        if bas || haut {
            let c = if haut && (!bas || 2 * r >= echelle) { c + 1 } else { c };
            return Some((k, c));
        }
    }
    None
}

struct Ecrivain<'a> {
    sortie: &'a mut [u8; TAILLE_MAX],
    n: usize,
}

impl Ecrivain<'_> {
    fn octet(&mut self, o: u8) {
        self.sortie[self.n] = o;
        self.n += 1;
    }

    fn octets(&mut self, o: &[u8]) {
        for &x in o {
            self.octet(x);
        }
    }

    /// Un entier, sans zéros devant.
    fn entier(&mut self, mut v: u64) {
        let mut tmp = [0u8; 20];
        let mut i = 20;
        loop {
            i -= 1;
            tmp[i] = b'0' + (v % 10) as u8;
            v /= 10;
            if v == 0 {
                break;
            }
        }
        self.octets(&tmp[i..]);
    }

    /// Les `n` derniers chiffres de `v`, zéros devant compris.
    fn chiffres(&mut self, mut v: u64, n: u32) {
        let mut tmp = [0u8; 20];
        let mut i = 20;
        for _ in 0..n {
            i -= 1;
            tmp[i] = b'0' + (v % 10) as u8;
            v /= 10;
        }
        self.octets(&tmp[i..]);
    }

    /// m × 2^q en entier exact (jusqu'à 309 chiffres), en base 10⁹.
    fn grand_entier(&mut self, m: u64, mut q: u32) {
        let mut tranches = [0u64; 36];
        tranches[0] = m % MILLIARD;
        tranches[1] = m / MILLIARD;
        let mut n = if tranches[1] == 0 { 1 } else { 2 };
        while q > 0 {
            // Une tranche (< 2³⁰) fois 2²⁹, plus la retenue : moins de 2⁶⁰.
            let s = if q > 29 { 29 } else { q };
            q -= s;
            let mut retenue = 0u64;
            for t in tranches.iter_mut().take(n) {
                let v = (*t << s) + retenue;
                *t = v % MILLIARD;
                retenue = v / MILLIARD;
            }
            while retenue > 0 {
                tranches[n] = retenue % MILLIARD;
                retenue /= MILLIARD;
                n += 1;
            }
        }
        self.entier(tranches[n - 1]);
        for i in (0..n - 1).rev() {
            self.chiffres(tranches[i], 9);
        }
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use std::format;
    use std::string::{String, ToString};
    use std::vec::Vec;

    /// L'ancien affichage, par `core::fmt` : l'oracle.
    fn ancien(f: f64) -> String {
        if f.is_infinite() {
            return if f > 0.0 { "∞".to_string() } else { "-∞".to_string() };
        }
        if !f.is_finite() {
            return format!("{}", f);
        }
        if f.fract() == 0.0 {
            return format!("{:.1}", f);
        }
        let s = format!("{:.10}", f);
        let s = s.trim_end_matches('0');
        let s = s.trim_end_matches('.');
        let court = format!("{}", f);
        let s = if !court.contains(['e', 'E']) && court.len() < s.len() { court.as_str() } else { s };
        if s.is_empty() || s == "-" || s == "-0" {
            "0.0".to_string()
        } else if s.contains('.') {
            s.to_string()
        } else {
            format!("{s}.0")
        }
    }

    fn verifier(x: f64) {
        let (a, b) = (afficher(x), ancien(x));
        assert_eq!(a, b, "{x:?} (bits {:#018x})", x.to_bits());
    }

    /// Générateur pseudo-aléatoire reproductible (xorshift64*).
    struct Hasard(u64);
    impl Hasard {
        fn suivant(&mut self) -> u64 {
            self.0 ^= self.0 >> 12;
            self.0 ^= self.0 << 25;
            self.0 ^= self.0 >> 27;
            self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
        }
    }

    /// Un réel tiré au hasard ; `forme` choisit la famille.
    fn tirer(h: &mut Hasard, forme: u64) -> f64 {
        let r = h.suivant();
        let signe = (r >> 63) << 63;
        let mantisse = h.suivant() & ((1u64 << 52) - 1);
        match forme % 8 {
            // Bits quelconques (NaN et ∞ compris).
            0 => f64::from_bits(h.suivant()),
            // Exposants usuels : 2⁻⁴⁰ à 2⁶⁰.
            1 | 2 => f64::from_bits(signe | ((1023 - 40 + r % 101) << 52) | mantisse),
            // Là où l'écriture courte peut gagner : 2¹⁹ à 2⁵².
            3 => f64::from_bits(signe | ((1023 + 19 + r % 33) << 52) | mantisse),
            // Égalité à la 10e décimale : c / 2¹¹, c impair.
            4 => {
                let bits_ent = r % 42;
                let c = (h.suivant() & ((1u64 << (bits_ent + 11)) - 1)) | 1;
                let x = c as f64 / 2048.0;
                if signe != 0 { -x } else { x }
            }
            // Égalité possible pour l'écriture courte : I + c / 2^t, t petit.
            5 => {
                let t = 1 + r % 8;
                let i = h.suivant() >> (64 - (52 - t));
                let c = h.suivant() & ((1u64 << t) - 1);
                let x = i as f64 + c as f64 / (1u64 << t) as f64;
                if signe != 0 { -x } else { x }
            }
            // Décimaux usuels : n / 10^k.
            6 => {
                let n = (h.suivant() % 10_000_000_000) as f64;
                let x = n / [1.0, 10.0, 100.0, 1e3, 1e4, 1e5, 1e6, 1e7, 1e9, 1e12][(r % 10) as usize];
                if signe != 0 { -x } else { x }
            }
            // Réels entiers et presque entiers, grands compris.
            _ => f64::from_bits(signe | ((1023 + 40 + r % 984) << 52) | (mantisse & !0xff)),
        }
    }

    #[test]
    fn exemples() {
        for (x, t) in [
            (2.0, "2.0"), (3.5, "3.5"), (0.1 + 0.2, "0.3"), (1.0 / 3.0, "0.3333333333"),
            (-0.5, "-0.5"), (1e20, "100000000000000000000.0"), (f64::INFINITY, "∞"),
            (f64::NEG_INFINITY, "-∞"), (f64::NAN, "NaN"), (-f64::NAN, "NaN"),
            (2461222.9166666665, "2461222.9166666665"), (1e-12, "0.0"), (-1e-12, "0.0"),
            (2.99999999999, "3.0"), (0.0, "0.0"), (-0.0, "-0.0"), (0.00048828125, "0.0004882812"),
            (0.00146484375, "0.0014648438"), (1125899906842624.0 + 0.25, "1125899906842624.3"),
            (1e21, "1000000000000000000000.0"), (1e-7, "0.0000001"), (1.0 / 7.0 * 1e15, "142857142857142.84"),
            (9.99999999999, "10.0"), (-9.99999999999, "-10.0"),
        ] {
            assert_eq!(afficher(x), t, "{x:?}");
        }
    }

    #[test]
    fn cas_limites() {
        let mut xs: Vec<f64> = Vec::new();
        let voisins = |x: f64, xs: &mut Vec<f64>| {
            let b = x.to_bits();
            for d in 0..4u64 {
                xs.push(f64::from_bits(b.wrapping_add(d)));
                xs.push(f64::from_bits(b.wrapping_sub(d)));
            }
        };
        for k in -1074..1024 {
            voisins(2f64.powi(k), &mut xs);
        }
        for k in -330..310 {
            voisins(format!("1e{k}").parse().unwrap(), &mut xs);
            voisins(format!("5e{k}").parse().unwrap(), &mut xs);
        }
        for x in [
            f64::MAX, f64::MIN_POSITIVE, f64::EPSILON, 5e-324, 1e-10, 5e-11, 0.5e-10, 1.5e-10, 524288.0,
            4503599627370496.0, 9007199254740992.0, 9223372036854775808.0, 18446744073709551616.0, 0.1, 0.7,
        ] {
            voisins(x, &mut xs);
        }
        for i in 1..=100_000u64 {
            xs.push(i as f64 / 7.0);
            xs.push(i as f64 / 3.0);
            xs.push(i as f64 / 1000.0);
            xs.push((2 * i - 1) as f64 / 2048.0);
            xs.push(1125899906842624.0 + (i % 4) as f64 / 4.0 + i as f64);
        }
        for x in xs {
            verifier(x);
            verifier(-x);
        }
    }

    #[test]
    fn au_hasard() {
        let mut h = Hasard(0x5eed_f4a1);
        for i in 0..400_000u64 {
            verifier(tirer(&mut h, i));
        }
    }

    /// Le grand balayage, en version optimisée et sur deux fils :
    /// `FARI_REELS=n cargo test -p fari-commun --release reel -- --ignored`.
    #[test]
    #[ignore]
    fn grand_balayage() {
        let n: u64 = std::env::var("FARI_REELS").ok().and_then(|v| v.parse().ok()).unwrap_or(100_000_000);
        let fils: Vec<_> = (0..2u64)
            .map(|f| {
                std::thread::spawn(move || {
                    let mut h = Hasard(0x0123_4567_89ab_cdef ^ (f + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15));
                    for i in 0..n / 2 {
                        verifier(tirer(&mut h, i));
                    }
                })
            })
            .collect();
        for f in fils {
            f.join().unwrap();
        }
    }
}
