//! Briques de traitement du signal : oscillateurs à bande limitée,
//! enveloppes, filtres, lignes à retard, hasard reproductible.

use std::f32::consts::PI;

pub const TAUX: f32 = crate::jeu::son::TAUX as f32;

/// Générateur pseudo-aléatoire (xorshift32), reproductible.
#[derive(Clone, Debug)]
pub struct Hasard(pub u32);

impl Hasard {
    pub fn new(graine: u32) -> Self {
        Hasard(graine.wrapping_mul(0x9E37_79B9) | 1)
    }

    /// Valeur uniforme dans [-1, 1].
    #[inline]
    pub fn bruit(&mut self) -> f32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        (x as f32 / u32::MAX as f32) * 2.0 - 1.0
    }

    /// Valeur uniforme dans [0, 1].
    #[inline]
    pub fn unite(&mut self) -> f32 {
        self.bruit() * 0.5 + 0.5
    }
}

#[inline]
pub fn polyblep(t: f32, dt: f32) -> f32 {
    if t < dt {
        let x = t / dt;
        x + x - x * x - 1.0
    } else if t > 1.0 - dt {
        let x = (t - 1.0) / dt;
        x * x + x + x + 1.0
    } else {
        0.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Onde {
    Sinus,
    Triangle,
    Scie,
    Carre,
    /// Rectangle de rapport cyclique donné.
    Impulsion(f32),
    Bruit,
}

pub fn onde_par_nom(nom: &str) -> Option<Onde> {
    Some(match nom {
        "sinus" | "sine" | "sinusoide" => Onde::Sinus,
        "triangle" | "tri" => Onde::Triangle,
        "scie" | "dent_de_scie" | "saw" | "sawtooth" => Onde::Scie,
        "carre" | "square" => Onde::Carre,
        "impulsion" | "pulse" | "rectangle" => Onde::Impulsion(0.25),
        "bruit" | "noise" => Onde::Bruit,
        _ => return None,
    })
}

/// Oscillateur à bande limitée (PolyBLEP) ; la phase est dans [0, 1[.
#[derive(Clone, Debug)]
pub struct Oscillateur {
    pub onde: Onde,
    pub phase: f32,
    /// Intégrateur du triangle (carré intégré : sans repliement).
    tri: f32,
}

impl Oscillateur {
    pub fn new(onde: Onde, phase: f32) -> Self {
        let phase = phase.rem_euclid(1.0);
        // Le triangle intégré part de sa vraie valeur (sinon il est décentré).
        let tri = if phase < 0.5 { -1.0 + 4.0 * phase } else { 3.0 - 4.0 * phase };
        Oscillateur { onde, phase, tri }
    }

    /// Échantillon suivant à la fréquence `f` (Hz).
    #[inline]
    pub fn suivant(&mut self, f: f32, hasard: &mut Hasard) -> f32 {
        let dt = (f / TAUX).clamp(0.0, 0.49);
        let t = self.phase;
        let v = match self.onde {
            Onde::Sinus => (2.0 * PI * t).sin(),
            Onde::Scie => 2.0 * t - 1.0 - polyblep(t, dt),
            Onde::Carre => {
                let mut v = if t < 0.5 { 1.0 } else { -1.0 };
                v += polyblep(t, dt);
                v -= polyblep((t + 0.5).fract(), dt);
                v
            }
            Onde::Impulsion(c) => {
                let c = c.clamp(0.02, 0.98);
                let mut v = if t < c { 1.0 } else { -1.0 };
                v += polyblep(t, dt);
                v -= polyblep((t - c).rem_euclid(1.0), dt);
                // Sans composante continue.
                v - (2.0 * c - 1.0)
            }
            Onde::Triangle => {
                let mut sq = if t < 0.5 { 1.0 } else { -1.0 };
                sq += polyblep(t, dt);
                sq -= polyblep((t + 0.5).fract(), dt);
                // Intégration avec une fuite légère (reste centré).
                self.tri = dt * sq * 4.0 + (1.0 - 0.0005) * self.tri;
                self.tri
            }
            Onde::Bruit => hasard.bruit(),
        };
        self.phase += dt;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }
        v
    }
}

/// Oscillateur sinusoïdal par rotation (très économique, pas de `sin`).
#[derive(Clone, Copy, Debug)]
pub struct Rotation {
    pub re: f32,
    pub im: f32,
    cr: f32,
    ci: f32,
}

impl Rotation {
    pub fn new(f: f32, phase: f32) -> Self {
        let w = 2.0 * PI * f / TAUX;
        Rotation { re: phase.cos(), im: phase.sin(), cr: w.cos(), ci: w.sin() }
    }

    #[inline]
    pub fn suivant(&mut self) -> f32 {
        let re = self.re * self.cr - self.im * self.ci;
        let im = self.re * self.ci + self.im * self.cr;
        self.re = re;
        self.im = im;
        im
    }

    /// Recale l'amplitude (les erreurs d'arrondi s'accumulent sinon).
    pub fn normaliser(&mut self) {
        let n = (self.re * self.re + self.im * self.im).sqrt();
        if n > 0.0 {
            self.re /= n;
            self.im /= n;
        }
    }

    pub fn regler(&mut self, f: f32) {
        let w = 2.0 * PI * f / TAUX;
        self.cr = w.cos();
        self.ci = w.sin();
    }
}

// ─── Enveloppes ──────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Adsr {
    pub attaque: f32,
    pub declin: f32,
    pub maintien: f32,
    pub relachement: f32,
}

impl Adsr {
    pub const fn new(attaque: f32, declin: f32, maintien: f32, relachement: f32) -> Self {
        Adsr { attaque, declin, maintien, relachement }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    Attaque,
    Declin,
    Maintien,
    Relachement,
    Fini,
}

/// Enveloppe ADSR à courbes exponentielles (attaque presque linéaire).
#[derive(Clone, Debug)]
pub struct Enveloppe {
    pub r: Adsr,
    phase: Phase,
    pub valeur: f32,
    k_att: f32,
    k_dec: f32,
    k_rel: f32,
}

fn coef(duree: f32) -> f32 {
    if duree <= 0.0 { 1.0 } else { 1.0 - (-1.0 / (duree * TAUX)).exp() }
}

impl Enveloppe {
    pub fn new(r: Adsr) -> Self {
        // Constantes « temps pour atteindre ~99 % » : durée / 4,6.
        Enveloppe {
            r,
            phase: if r.attaque <= 0.0 { Phase::Declin } else { Phase::Attaque },
            valeur: if r.attaque <= 0.0 { 1.0 } else { 0.0 },
            k_att: coef(r.attaque / 1.6),
            k_dec: coef(r.declin / 4.6),
            k_rel: coef(r.relachement / 4.6),
        }
    }

    pub fn relacher(&mut self) {
        if self.phase != Phase::Fini {
            self.phase = Phase::Relachement;
        }
    }

    /// Relâchement forcé, plus rapide (voix volée).
    pub fn couper(&mut self, duree: f32) {
        self.k_rel = coef(duree / 4.6);
        self.relacher();
    }

    pub fn fini(&self) -> bool {
        self.phase == Phase::Fini
    }

    pub fn relachee(&self) -> bool {
        matches!(self.phase, Phase::Relachement | Phase::Fini)
    }

    #[inline]
    pub fn suivant(&mut self) -> f32 {
        match self.phase {
            Phase::Attaque => {
                // Vise 1,3 pour une montée presque droite, plafonnée à 1.
                self.valeur += (1.3 - self.valeur) * self.k_att;
                if self.valeur >= 1.0 {
                    self.valeur = 1.0;
                    self.phase = Phase::Declin;
                }
            }
            Phase::Declin => {
                self.valeur += (self.r.maintien - self.valeur) * self.k_dec;
                if (self.valeur - self.r.maintien).abs() < 1e-4 {
                    self.valeur = self.r.maintien;
                    self.phase = Phase::Maintien;
                }
            }
            Phase::Maintien => {
                if self.r.maintien <= 1e-4 {
                    self.phase = Phase::Fini;
                }
            }
            Phase::Relachement => {
                self.valeur -= self.valeur * self.k_rel;
                if self.valeur < 1e-4 {
                    self.valeur = 0.0;
                    self.phase = Phase::Fini;
                }
            }
            Phase::Fini => self.valeur = 0.0,
        }
        self.valeur
    }
}

/// Décroissance exponentielle simple (instruments percussifs).
#[derive(Clone, Copy, Debug)]
pub struct Decroissance {
    pub valeur: f32,
    k: f32,
}

impl Decroissance {
    /// `t60` : temps pour perdre 60 dB.
    pub fn new(depart: f32, t60: f32) -> Self {
        Decroissance { valeur: depart, k: if t60 <= 0.0 { 0.0 } else { (-6.9078 / (t60 * TAUX)).exp() } }
    }

    pub fn regler(&mut self, t60: f32) {
        self.k = if t60 <= 0.0 { 0.0 } else { (-6.9078 / (t60 * TAUX)).exp() };
    }

    #[inline]
    pub fn suivant(&mut self) -> f32 {
        let v = self.valeur;
        self.valeur *= self.k;
        v
    }
}

// ─── Filtres ─────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TypeFiltre {
    PasseBas,
    PasseHaut,
    PasseBande,
    Coupe,
}

pub fn type_filtre(nom: &str) -> Option<TypeFiltre> {
    Some(match nom {
        "passe_bas" | "bas" | "lowpass" | "lp" | "pb" => TypeFiltre::PasseBas,
        "passe_haut" | "haut" | "highpass" | "hp" | "ph" => TypeFiltre::PasseHaut,
        "passe_bande" | "bande" | "bandpass" | "bp" => TypeFiltre::PasseBande,
        "coupe_bande" | "notch" | "rejecteur" => TypeFiltre::Coupe,
        _ => return None,
    })
}

/// Filtre à variables d'état « TPT » (Zavalishin / Simper) : stable même
/// modulé vite, résonance réglable.
#[derive(Clone, Debug, Default)]
pub struct Svf {
    ic1: f32,
    ic2: f32,
    g: f32,
    k: f32,
    a1: f32,
    a2: f32,
    a3: f32,
}

impl Svf {
    pub fn new() -> Self {
        let mut f = Svf::default();
        f.regler(1000.0, 0.0);
        f
    }

    /// `resonance` de 0 (Q = 0,5) à 1 (très résonant).
    #[inline]
    pub fn regler(&mut self, coupure: f32, resonance: f32) {
        let fc = coupure.clamp(10.0, TAUX * 0.45);
        self.g = (PI * fc / TAUX).tan();
        let q = 0.5 + resonance.clamp(0.0, 0.995) * 19.5;
        self.k = 1.0 / q;
        self.a1 = 1.0 / (1.0 + self.g * (self.g + self.k));
        self.a2 = self.g * self.a1;
        self.a3 = self.g * self.a2;
    }

    #[inline]
    pub fn traiter(&mut self, x: f32, t: TypeFiltre) -> f32 {
        let v3 = x - self.ic2;
        let v1 = self.a1 * self.ic1 + self.a2 * v3;
        let v2 = self.ic2 + self.a2 * self.ic1 + self.a3 * v3;
        self.ic1 = 2.0 * v1 - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;
        match t {
            TypeFiltre::PasseBas => v2,
            TypeFiltre::PasseBande => v1 * self.k,
            TypeFiltre::PasseHaut => x - self.k * v1 - v2,
            TypeFiltre::Coupe => x - self.k * v1,
        }
    }

    pub fn vider(&mut self) {
        self.ic1 = 0.0;
        self.ic2 = 0.0;
    }
}

/// Biquad (formules RBJ) : égaliseurs en plateau et en cloche.
#[derive(Clone, Debug, Default)]
pub struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

#[derive(Clone, Copy, Debug)]
pub enum TypeBiquad {
    PasseBas,
    PasseHaut,
    PasseBande,
    Cloche(f32),
    PlateauBas(f32),
    PlateauHaut(f32),
}

impl Biquad {
    pub fn new(t: TypeBiquad, f: f32, q: f32) -> Self {
        let mut b = Biquad::default();
        b.regler(t, f, q);
        b
    }

    pub fn regler(&mut self, t: TypeBiquad, f: f32, q: f32) {
        let w = 2.0 * PI * f.clamp(5.0, TAUX * 0.49) / TAUX;
        let (s, c) = w.sin_cos();
        let q = q.max(0.05);
        let alpha = s / (2.0 * q);
        let (b0, b1, b2, a0, a1, a2) = match t {
            TypeBiquad::PasseBas => ((1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0, 1.0 + alpha, -2.0 * c, 1.0 - alpha),
            TypeBiquad::PasseHaut => ((1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0, 1.0 + alpha, -2.0 * c, 1.0 - alpha),
            TypeBiquad::PasseBande => (alpha, 0.0, -alpha, 1.0 + alpha, -2.0 * c, 1.0 - alpha),
            TypeBiquad::Cloche(db) => {
                let a = 10f32.powf(db / 40.0);
                (1.0 + alpha * a, -2.0 * c, 1.0 - alpha * a, 1.0 + alpha / a, -2.0 * c, 1.0 - alpha / a)
            }
            TypeBiquad::PlateauBas(db) => {
                let a = 10f32.powf(db / 40.0);
                let r = 2.0 * a.sqrt() * alpha;
                (
                    a * ((a + 1.0) - (a - 1.0) * c + r),
                    2.0 * a * ((a - 1.0) - (a + 1.0) * c),
                    a * ((a + 1.0) - (a - 1.0) * c - r),
                    (a + 1.0) + (a - 1.0) * c + r,
                    -2.0 * ((a - 1.0) + (a + 1.0) * c),
                    (a + 1.0) + (a - 1.0) * c - r,
                )
            }
            TypeBiquad::PlateauHaut(db) => {
                let a = 10f32.powf(db / 40.0);
                let r = 2.0 * a.sqrt() * alpha;
                (
                    a * ((a + 1.0) + (a - 1.0) * c + r),
                    -2.0 * a * ((a - 1.0) + (a + 1.0) * c),
                    a * ((a + 1.0) + (a - 1.0) * c - r),
                    (a + 1.0) - (a - 1.0) * c + r,
                    2.0 * ((a - 1.0) - (a + 1.0) * c),
                    (a + 1.0) - (a - 1.0) * c - r,
                )
            }
        };
        self.b0 = b0 / a0;
        self.b1 = b1 / a0;
        self.b2 = b2 / a0;
        self.a1 = a1 / a0;
        self.a2 = a2 / a0;
    }

    #[inline]
    pub fn traiter(&mut self, x: f32) -> f32 {
        // Forme directe transposée II.
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

/// Filtre à un pôle (passe-bas) : lissage, amortissement.
#[derive(Clone, Copy, Debug, Default)]
pub struct UnPole {
    pub y: f32,
    pub a: f32,
}

impl UnPole {
    pub fn new(coupure: f32) -> Self {
        let mut f = UnPole::default();
        f.regler(coupure);
        f
    }

    pub fn regler(&mut self, coupure: f32) {
        self.a = 1.0 - (-2.0 * PI * coupure.clamp(1.0, TAUX * 0.49) / TAUX).exp();
    }

    #[inline]
    pub fn bas(&mut self, x: f32) -> f32 {
        self.y += (x - self.y) * self.a;
        self.y
    }

    #[inline]
    pub fn haut(&mut self, x: f32) -> f32 {
        x - self.bas(x)
    }
}

// ─── Lignes à retard ─────────────────────────────────────────────────────

#[derive(Clone, Debug)]
pub struct Retard {
    tampon: Vec<f32>,
    pos: usize,
}

impl Retard {
    pub fn new(longueur: usize) -> Self {
        Retard { tampon: vec![0.0; longueur.max(2)], pos: 0 }
    }

    pub fn longueur(&self) -> usize {
        self.tampon.len()
    }

    #[inline]
    pub fn ecrire(&mut self, x: f32) {
        self.tampon[self.pos] = x;
        self.pos += 1;
        if self.pos == self.tampon.len() {
            self.pos = 0;
        }
    }

    /// Valeur d'il y a `d` échantillons (1 = la dernière écrite),
    /// interpolée linéairement.
    #[inline]
    pub fn lire(&self, d: f32) -> f32 {
        let n = self.tampon.len();
        let d = d.clamp(1.0, (n - 1) as f32);
        let i = d.floor();
        let t = d - i;
        let a = self.tampon[(self.pos + n - i as usize) % n];
        let b = self.tampon[(self.pos + n - i as usize - 1) % n];
        a + (b - a) * t
    }

    #[inline]
    pub fn lire_entier(&self, d: usize) -> f32 {
        let n = self.tampon.len();
        self.tampon[(self.pos + n - d.clamp(1, n)) % n]
    }

    pub fn vider(&mut self) {
        self.tampon.iter_mut().for_each(|x| *x = 0.0);
    }
}

/// Saturation douce.
#[inline]
pub fn saturer(x: f32) -> f32 {
    if x.abs() < 1.0 { x * (1.5 - 0.5 * x * x) } else { x.signum() }
}

/// Décibels → gain.
pub fn db(x: f32) -> f32 {
    10f32.powf(x / 20.0)
}

pub fn midi_vers_freq(m: f32) -> f32 {
    440.0 * 2f32.powf((m - 69.0) / 12.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oscillateurs_bornes() {
        let mut h = Hasard::new(1);
        for onde in [Onde::Sinus, Onde::Scie, Onde::Carre, Onde::Triangle, Onde::Impulsion(0.3), Onde::Bruit] {
            let mut o = Oscillateur::new(onde, 0.0);
            let mut max = 0.0f32;
            let mut somme = 0.0f32;
            for _ in 0..48_000 {
                let v = o.suivant(220.0, &mut h);
                max = max.max(v.abs());
                somme += v;
            }
            assert!(max <= 1.6 && max > 0.3, "{onde:?} {max}");
            assert!((somme / 48_000.0).abs() < 0.2, "{onde:?} non centré");
        }
    }

    #[test]
    fn enveloppe_complete() {
        let mut e = Enveloppe::new(Adsr::new(0.01, 0.1, 0.5, 0.2));
        for _ in 0..(0.5 * TAUX) as usize {
            e.suivant();
        }
        assert!((e.valeur - 0.5).abs() < 0.01);
        e.relacher();
        for _ in 0..(0.4 * TAUX) as usize {
            e.suivant();
        }
        assert!(e.fini());
    }

    #[test]
    fn filtre_passe_bas_attenue() {
        let mut f = Svf::new();
        f.regler(500.0, 0.0);
        let mut o = Rotation::new(5000.0, 0.0);
        let mut max = 0.0f32;
        for i in 0..48_000 {
            let y = f.traiter(o.suivant(), TypeFiltre::PasseBas);
            if i > 1000 {
                max = max.max(y.abs());
            }
        }
        assert!(max < 0.05, "{max}");
    }
}
