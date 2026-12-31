//! Liaison génétique : vraisemblance d'un taux de recombinaison, et
//! fréquences d'haplotypes quand la phase est inconnue. Nombres purs : les
//! données sont vérifiées dans `familles.rs`.

use std::f64::consts::{LN_10, LN_2};

/// x·ln(y), avec 0·ln(0) = 0.
fn x_ln(x: f64, y: f64) -> f64 {
    if x == 0.0 { 0.0 } else { x * y.ln() }
}

/// Zéro de `f`, positive à gauche et négative à droite (ou l'inverse).
fn dichotomie(f: &dyn Fn(f64) -> f64, mut a: f64, mut b: f64) -> f64 {
    let monte = f(b) > 0.0;
    for _ in 0..200 {
        let m = 0.5 * (a + b);
        if m <= a || m >= b {
            break;
        }
        if (f(m) > 0.0) == monte { b = m } else { a = m }
    }
    0.5 * (a + b)
}

/// Enfants d'une famille, comptés en recombinants et non-recombinants. Sans
/// la phase, les deux comptes peuvent être échangés.
pub struct Famille {
    pub recombinants: f64,
    pub non_recombinants: f64,
    pub phase: bool,
}

impl Famille {
    pub fn meioses(&self) -> f64 {
        self.recombinants + self.non_recombinants
    }

    /// Un seul enfant sans la phase ne dit rien : tous les taux se valent.
    pub fn instruit(&self) -> bool {
        self.meioses() >= if self.phase { 1.0 } else { 2.0 }
    }

    /// Logarithmes de la vraisemblance dans chacune des deux phases.
    fn phases(&self, t: f64) -> (f64, f64) {
        let (r, n) = (self.recombinants, self.non_recombinants);
        (x_ln(r, t) + x_ln(n, 1.0 - t), x_ln(n, t) + x_ln(r, 1.0 - t))
    }

    /// log₁₀ L(θ)/L(½) ; −∞ quand θ = 0 et qu'une recombinaison a été vue.
    pub fn lod(&self, t: f64) -> f64 {
        let (a, b) = self.phases(t);
        let m = a.max(b);
        let l = if self.phase { a } else if m.is_finite() { m + (0.5 * ((a - m).exp() + (b - m).exp())).ln() } else { m };
        let lod = (l + self.meioses() * LN_2) / LN_10;
        if lod.abs() < 1e-12 { 0.0 } else { lod }
    }

    /// Dérivée de ln L(θ), pour 0 < θ ≤ ½.
    fn pente(&self, t: f64) -> f64 {
        let (r, n) = (self.recombinants, self.non_recombinants);
        let (pa, pb) = (r / t - n / (1.0 - t), n / t - r / (1.0 - t));
        if self.phase {
            return pa;
        }
        let (a, b) = self.phases(t);
        let m = a.max(b);
        let (a, b) = ((a - m).exp(), (b - m).exp());
        (a * pa + b * pb) / (a + b)
    }
}

pub fn lod(familles: &[Famille], t: f64) -> f64 {
    familles.iter().map(|f| f.lod(t)).sum()
}

/// Le taux le plus vraisemblable, de 0 à ½, et l'intervalle où le LOD perd
/// au plus une unité. Au moins une famille instruit.
pub fn maximum(familles: &[Famille]) -> (f64, (f64, f64)) {
    const PAS: usize = 2000;
    let mut grille: Vec<f64> = (0..=PAS).map(|i| 0.5 * i as f64 / PAS as f64).collect();
    // Avec beaucoup d'enfants, le sommet est plus étroit que la grille.
    for f in familles {
        let t = f.recombinants / f.meioses();
        grille.push(if f.phase { t.min(0.5) } else { t.min(1.0 - t) });
    }
    grille.sort_by(f64::total_cmp);
    grille.dedup();
    let lods: Vec<f64> = grille.iter().map(|t| lod(familles, *t)).collect();
    let i = (0..grille.len()).fold(0, |m, i| if lods[i] > lods[m] { i } else { m });
    let pente = |t: f64| familles.iter().map(|f| f.pente(t)).sum::<f64>();
    let voisins = (grille[i.saturating_sub(1)], grille[(i + 1).min(grille.len() - 1)]);
    let t = if i > 0 && voisins.0 < voisins.1 && pente(voisins.0.max(f64::MIN_POSITIVE)) > 0.0 && pente(voisins.1) < 0.0 {
        let t = dichotomie(&pente, voisins.0, voisins.1);
        if lod(familles, t) >= lods[i] { t } else { grille[i] }
    } else {
        grille[i]
    };
    let seuil = lod(familles, t) - 1.0;
    let ecart = |t: f64| lod(familles, t) - seuil;
    let bas = match grille.iter().position(|x| *x >= t || ecart(*x) >= 0.0) {
        Some(0) | None => 0.0,
        Some(k) => dichotomie(&ecart, grille[k - 1], grille[k].min(t)),
    };
    let haut = match grille.iter().rposition(|x| *x <= t || ecart(*x) >= 0.0) {
        Some(k) if k + 1 < grille.len() => dichotomie(&ecart, grille[k].max(t), grille[k + 1]),
        _ => 0.5,
    };
    (t, (bas, haut))
}

/// Fréquences des haplotypes AB, Ab, aB, ab dans `n` chromosomes.
pub struct Haplotypes {
    pub p: [f64; 4],
    pub n: f64,
    /// Deux fois le gain de ln L par rapport à l'indépendance.
    pub gain: f64,
}

impl Haplotypes {
    pub fn allele_a(&self) -> f64 {
        self.p[0] + self.p[1]
    }

    pub fn allele_b(&self) -> f64 {
        self.p[0] + self.p[2]
    }

    /// D = p(AB)·p(ab) − p(Ab)·p(aB).
    pub fn d(&self) -> f64 {
        let d = self.p[0] * self.p[3] - self.p[1] * self.p[2];
        if d.abs() < 1e-14 { 0.0 } else { d }
    }

    /// |D| rapporté au plus grand que permettent les fréquences des allèles.
    pub fn d_prime(&self) -> f64 {
        let (a, b, d) = (self.allele_a(), self.allele_b(), self.d());
        let max = if d > 0.0 { (a * (1.0 - b)).min((1.0 - a) * b) } else { (a * b).min((1.0 - a) * (1.0 - b)) };
        (d.abs() / max).min(1.0)
    }

    pub fn r2(&self) -> f64 {
        let (a, b, d) = (self.allele_a(), self.allele_b(), self.d());
        (d * d / (a * (1.0 - a) * b * (1.0 - b))).min(1.0)
    }
}

/// Haplotypes comptés un par un. `n` > 0.
pub fn phase_connue(c: [f64; 4]) -> Haplotypes {
    let n: f64 = c.iter().sum();
    Haplotypes { p: c.map(|x| x / n), n, gain: 0.0 }
}

/// Haplotypes les plus vraisemblables. `c` : ceux que les génotypes montrent
/// sans doute possible ; `doubles` : les doubles hétérozygotes, AB/ab ou
/// Ab/aB. C'est la limite de l'algorithme EM (Excoffier et Slatkin, 1995),
/// cherchée directement : les fréquences des allèles étant connues, il ne
/// reste que celle d'AB. `None` : deux réponses aussi vraisemblables l'une
/// que l'autre. Les deux gènes varient.
pub fn phase_inconnue(c: [f64; 4], doubles: f64) -> Option<Haplotypes> {
    const PAS: usize = 4000;
    let n = c.iter().sum::<f64>() + 2.0 * doubles;
    let (a, b) = ((c[0] + c[1] + doubles) / n, (c[0] + c[2] + doubles) / n);
    let p = |x: f64| [x, a - x, b - x, 1.0 - a - b + x].map(|p| p.max(0.0));
    let ln_l = |x: f64| {
        let p = p(x);
        c.iter().zip(p).map(|(c, p)| x_ln(*c, p)).sum::<f64>() + x_ln(doubles, p[0] * p[3] + p[1] * p[2])
    };
    let pente = |x: f64| {
        let p = p(x);
        let part = |i: usize| if c[i] == 0.0 { 0.0 } else { c[i] / p[i] };
        let double = if doubles == 0.0 { 0.0 } else { doubles * (p[0] + p[3] - p[1] - p[2]) / (p[0] * p[3] + p[1] * p[2]) };
        part(0) - part(1) - part(2) + part(3) + double
    };
    let (bas, haut) = ((a + b - 1.0).max(0.0), a.min(b));
    let large = haut - bas;
    let grille: Vec<f64> = (0..=PAS).map(|i| bas + large * (i as f64 / PAS as f64).clamp(1e-12, 1.0 - 1e-12)).collect();
    let mut sommets = Vec::new();
    if pente(grille[0]) <= 0.0 {
        sommets.push(bas);
    }
    for w in grille.windows(2) {
        if pente(w[0]) > 0.0 && pente(w[1]) <= 0.0 {
            sommets.push(dichotomie(&pente, w[0], w[1]));
        }
    }
    if pente(grille[PAS]) > 0.0 {
        sommets.push(haut);
    }
    let mieux = sommets.iter().copied().max_by(|x, y| ln_l(*x).total_cmp(&ln_l(*y)))?;
    let marge = 1e-9 * (1.0 + ln_l(mieux).abs());
    if sommets.iter().any(|x| (x - mieux).abs() > 1e-6 && ln_l(mieux) - ln_l(*x) < marge) {
        return None;
    }
    Some(Haplotypes { p: p(mieux), n, gain: (2.0 * (ln_l(mieux) - ln_l(a * b))).max(0.0) })
}
