//! Générateur pseudo-aléatoire commun à l'interpréteur et à la runtime des
//! programmes compilés : xoshiro256++, semé par SplitMix64. Avec la même
//! graine (`aleatoire_graine(n)`), les deux modes tirent la même suite, et
//! chaque tirage (entier dans un intervalle, réel, mélange…) est calculé ici
//! une seule fois.
//!
//! Ce n'est pas un générateur pour la cryptographie : mots de passe, clés et
//! identifiants uniques prennent le hasard du système.

use alloc::vec::Vec;
#[cfg(feature = "nombres")]
use crate::nombres::{cos, ln};

/// État du générateur (jamais entièrement nul).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hasard {
    s: [u64; 4],
}

/// Un pas de SplitMix64 : étale une graine quelconque sur 64 bits.
fn splitmix(x: &mut u64) -> u64 {
    *x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *x;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

impl Hasard {
    /// Générateur semé par `graine` : deux générateurs de même graine tirent
    /// la même suite.
    pub fn depuis_graine(graine: u64) -> Self {
        let mut x = graine;
        let mut s = [splitmix(&mut x), splitmix(&mut x), splitmix(&mut x), splitmix(&mut x)];
        if s == [0; 4] {
            s[0] = 1;
        }
        Hasard { s }
    }

    /// 64 bits pseudo-aléatoires.
    pub fn suivant(&mut self) -> u64 {
        let s = &mut self.s;
        let r = s[0].wrapping_add(s[3]).rotate_left(23).wrapping_add(s[0]);
        let t = s[1] << 17;
        s[2] ^= s[0];
        s[3] ^= s[1];
        s[1] ^= s[2];
        s[0] ^= s[3];
        s[2] ^= t;
        s[3] = s[3].rotate_left(45);
        r
    }

    /// Réel dans `[0, 1[` (53 bits de hasard, pas de 2⁻⁵³).
    pub fn reel(&mut self) -> f64 {
        (self.suivant() >> 11) as f64 * (1.0 / (1u64 << 53) as f64)
    }

    /// Entier dans `[0, n[`, sans biais (méthode de Lemire). `n` > 0.
    pub fn sous(&mut self, n: u64) -> u64 {
        assert!(n > 0, "Hasard::sous(0)");
        let mut m = (self.suivant() as u128) * (n as u128);
        if (m as u64) < n {
            let seuil = n.wrapping_neg() % n;
            while (m as u64) < seuil {
                m = (self.suivant() as u128) * (n as u128);
            }
        }
        (m >> 64) as u64
    }

    /// Entier dans `[a, b]`, bornes comprises. `a` ≤ `b`.
    pub fn entre(&mut self, a: i64, b: i64) -> i64 {
        assert!(a <= b, "Hasard::entre : a > b");
        let etendue = (b as u64).wrapping_sub(a as u64).wrapping_add(1);
        if etendue == 0 {
            // Tous les entiers de 64 bits.
            return self.suivant() as i64;
        }
        a.wrapping_add(self.sous(etendue) as i64)
    }

    /// Mélange sur place (Fisher–Yates) : toutes les permutations sont
    /// également probables.
    pub fn melanger<T>(&mut self, v: &mut [T]) {
        for i in (1..v.len()).rev() {
            let j = self.sous(i as u64 + 1) as usize;
            v.swap(i, j);
        }
    }

    /// `k` éléments distincts (par position) de `v`, dans un ordre
    /// aléatoire ; tous si `k` dépasse la longueur.
    pub fn echantillon<T: Clone>(&mut self, v: &[T], k: usize) -> Vec<T> {
        let mut copie = v.to_vec();
        let k = k.min(copie.len());
        for i in 0..k {
            let j = i + self.sous((copie.len() - i) as u64) as usize;
            copie.swap(i, j);
        }
        copie.truncate(k);
        copie
    }

    /// Réel dans `]0, 1]` (pour un logarithme).
    pub fn reel_non_nul(&mut self) -> f64 {
        1.0 - self.reel()
    }
}

/// Tirages selon une loi (calculs sur les réels : option `nombres`). Les
/// formules sont celles qu'avait l'interpréteur, opération par opération :
/// deux formules algébriquement égales n'arrondissent pas pareil ; `ln` et
/// `cos` sont ceux de `nombres` (le même code sur tous les systèmes).
#[cfg(feature = "nombres")]
impl Hasard {
    /// Loi normale par Box–Muller : `alea_normale(μ, σ)`.
    pub fn normale(&mut self, mu: f64, sigma: f64) -> f64 {
        let u1 = self.reel_non_nul();
        let u2 = self.reel();
        mu + sigma * (-2.0 * ln(u1)).sqrt() * cos(2.0 * core::f64::consts::PI * u2)
    }

    /// Loi normale par Box–Muller, l'écart ramené à la loi centrée réduite
    /// d'abord : `aleatoire_gaussien(μ, σ)`.
    pub fn gaussien(&mut self, mu: f64, sigma: f64) -> f64 {
        let u1 = self.reel_non_nul();
        let u2 = self.reel();
        let z = (-2.0 * ln(u1)).sqrt() * cos(2.0 * core::f64::consts::PI * u2);
        mu + sigma * z
    }

    /// Loi exponentielle de paramètre λ.
    pub fn exponentielle(&mut self, lambda: f64) -> f64 {
        -ln(self.reel_non_nul()) / lambda
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meme_graine_meme_suite() {
        let (mut a, mut b) = (Hasard::depuis_graine(42), Hasard::depuis_graine(42));
        for _ in 0..100 {
            assert_eq!(a.suivant(), b.suivant());
        }
        assert_ne!(Hasard::depuis_graine(1).suivant(), Hasard::depuis_graine(2).suivant());
    }

    #[test]
    fn suite_de_reference() {
        // Vecteur de référence de xoshiro256++ (état 1, 2, 3, 4).
        let mut h = Hasard { s: [1, 2, 3, 4] };
        let attendu = [41943041, 58720359, 3588806011781223, 3591011842654386, 9228616714210784205];
        assert_eq!(attendu.map(|_| h.suivant()), attendu);
        // SplitMix64 depuis 0, puis la suite figée de la graine 42 : elle ne
        // doit pas changer d'une version de Fari à l'autre.
        assert_eq!(splitmix(&mut 0), 0xE220_A839_7B1D_CDAF);
        let mut h = Hasard::depuis_graine(42);
        assert_eq!([h.suivant(), h.suivant()], [15021278609987233951, 5881210131331364753]);
    }

    #[test]
    fn bornes() {
        let mut h = Hasard::depuis_graine(7);
        for _ in 0..10_000 {
            let x = h.reel();
            assert!((0.0..1.0).contains(&x));
            let n = h.entre(-3, 3);
            assert!((-3..=3).contains(&n));
            assert!(h.sous(5) < 5);
        }
        assert_eq!(h.entre(4, 4), 4);
        let _ = h.entre(i64::MIN, i64::MAX);
        // Chaque valeur d'un petit intervalle sort.
        let mut vus = [false; 7];
        for _ in 0..1000 {
            vus[(h.entre(-3, 3) + 3) as usize] = true;
        }
        assert!(vus.iter().all(|v| *v));
    }

    #[test]
    fn melange_et_echantillon() {
        let mut h = Hasard::depuis_graine(3);
        let mut v: Vec<u32> = (0..20).collect();
        h.melanger(&mut v);
        let mut trie = v.clone();
        trie.sort();
        assert_eq!(trie, (0..20).collect::<Vec<_>>());
        let e = h.echantillon(&v, 5);
        assert_eq!(e.len(), 5);
        assert!(e.iter().all(|x| v.contains(x)));
        assert_eq!(h.echantillon(&v, 50).len(), 20);
    }

    #[cfg(feature = "nombres")]
    #[test]
    fn lois() {
        let mut h = Hasard::depuis_graine(11);
        assert!((0.0..=1.0).contains(&h.reel_non_nul()) && h.reel_non_nul() > 0.0);
        // Moyennes sur beaucoup de tirages.
        let n = 20_000;
        let m_normale = (0..n).map(|_| h.normale(5.0, 2.0)).sum::<f64>() / n as f64;
        let m_gauss = (0..n).map(|_| h.gaussien(-1.0, 0.5)).sum::<f64>() / n as f64;
        let m_expo = (0..n).map(|_| h.exponentielle(4.0)).sum::<f64>() / n as f64;
        assert!((m_normale - 5.0).abs() < 0.1, "{m_normale}");
        assert!((m_gauss + 1.0).abs() < 0.05, "{m_gauss}");
        assert!((m_expo - 0.25).abs() < 0.02, "{m_expo}");
        assert!((0..1000).all(|_| h.exponentielle(1.0) >= 0.0));
        // Même graine, mêmes tirages.
        let (mut a, mut b) = (Hasard::depuis_graine(5), Hasard::depuis_graine(5));
        assert_eq!(a.normale(0.0, 1.0).to_bits(), b.normale(0.0, 1.0).to_bits());
    }
}
