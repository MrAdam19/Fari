//! Batterie synthétisée : chaque note General MIDI du canal 10 a son son
//! (grosse caisse, caisse claire, charleston, toms, cymbales, percussions).

use super::dsp::{Biquad, Decroissance, Hasard, Svf, TypeBiquad, TypeFiltre, TAUX};
use std::f32::consts::PI;

/// Rapports « métalliques » (cymbales, charleston) : carrés inharmoniques.
const METAL: [f32; 6] = [205.3, 304.4, 369.6, 522.7, 540.0, 800.0];

#[derive(Clone, Debug)]
enum Sorte {
    /// Sinus à hauteur descendante + clic (grosse caisse, toms, congas…).
    Peau { f0: f32, f1: f32, t_hauteur: f32, bruit: f32, coupure_bruit: f32 },
    /// Caisse claire : deux sinus + bruit filtré.
    CaisseClaire { ton: f32 },
    /// Métal : carrés inharmoniques + bruit, passe-haut.
    Metal { base: f32, coupure: f32, bruit: f32 },
    /// Bruit filtré (maracas, tambourin, clap).
    Bruit { coupure: f32, bande: bool, rafales: u8 },
    /// Sinus bien définis (cloche, claves, triangle, agogo, bois).
    Tonal { freqs: [f32; 3], niveaux: [f32; 3] },
}

#[derive(Clone, Debug)]
pub struct VoixBatterie {
    pub note: i32,
    sorte: Sorte,
    env: Decroissance,
    env2: Decroissance,
    t: f32,
    phases: [f32; 6],
    hasard: Hasard,
    filtre: Svf,
    filtre2: Biquad,
    gain: f32,
    duree: f32,
    coupee: bool,
}

impl VoixBatterie {
    pub fn new(note: i32, force: f32, graine: u32) -> Self {
        use Sorte::*;
        let (sorte, t60, t60_2, gain) = match note {
            35 | 36 => (Peau { f0: 160.0, f1: 48.0, t_hauteur: 0.045, bruit: 0.25, coupure_bruit: 3000.0 }, 0.5, 0.02, 1.4),
            37 => (Tonal { freqs: [420.0, 1700.0, 2600.0], niveaux: [1.0, 0.6, 0.3] }, 0.06, 0.02, 0.8),
            38 | 40 => (CaisseClaire { ton: if note == 38 { 185.0 } else { 210.0 } }, 0.12, 0.22, 1.0),
            39 => (Bruit { coupure: 1300.0, bande: true, rafales: 4 }, 0.25, 0.0, 1.3),
            41 | 43 | 45 | 47 | 48 | 50 => {
                let f = match note { 41 => 82.0, 43 => 98.0, 45 => 112.0, 47 => 132.0, 48 => 150.0, _ => 175.0 };
                (Peau { f0: f * 1.6, f1: f, t_hauteur: 0.08, bruit: 0.12, coupure_bruit: 2500.0 }, 0.55, 0.03, 1.1)
            }
            42 => (Metal { base: 1.0, coupure: 7000.0, bruit: 0.6 }, 0.06, 0.04, 0.55),
            44 => (Metal { base: 1.0, coupure: 6500.0, bruit: 0.4 }, 0.09, 0.05, 0.45),
            46 => (Metal { base: 1.0, coupure: 6500.0, bruit: 0.6 }, 0.55, 0.4, 0.5),
            49 | 57 => (Metal { base: 1.4, coupure: 4000.0, bruit: 1.0 }, 1.8, 1.2, 0.5),
            51 | 59 => (Metal { base: 1.8, coupure: 5000.0, bruit: 0.35 }, 1.6, 0.8, 0.35),
            52 => (Metal { base: 1.1, coupure: 3000.0, bruit: 1.2 }, 1.4, 0.8, 0.5),
            53 => (Tonal { freqs: [2350.0, 3410.0, 5120.0], niveaux: [1.0, 0.6, 0.3] }, 1.2, 0.0, 0.4),
            55 => (Metal { base: 2.0, coupure: 6000.0, bruit: 1.0 }, 0.6, 0.4, 0.45),
            54 => (Bruit { coupure: 7000.0, bande: false, rafales: 2 }, 0.2, 0.0, 0.6),
            56 => (Tonal { freqs: [540.0, 800.0, 1620.0], niveaux: [1.0, 0.8, 0.2] }, 0.28, 0.0, 0.5),
            58 => (Bruit { coupure: 3000.0, bande: true, rafales: 12 }, 0.8, 0.0, 0.5),
            60 | 61 => {
                let f = if note == 60 { 400.0 } else { 300.0 };
                (Peau { f0: f * 1.15, f1: f, t_hauteur: 0.02, bruit: 0.05, coupure_bruit: 3000.0 }, 0.18, 0.01, 0.9)
            }
            62..=64 => {
                let f = match note { 62 => 330.0, 63 => 300.0, _ => 215.0 };
                (Peau { f0: f * 1.1, f1: f, t_hauteur: 0.03, bruit: 0.06, coupure_bruit: 2500.0 }, if note == 62 { 0.08 } else { 0.3 }, 0.01, 0.9)
            }
            65 | 66 => {
                let f = if note == 65 { 520.0 } else { 390.0 };
                (Peau { f0: f * 1.2, f1: f, t_hauteur: 0.02, bruit: 0.3, coupure_bruit: 6000.0 }, 0.35, 0.05, 0.8)
            }
            67 | 68 => (Tonal { freqs: if note == 67 { [900.0, 2520.0, 4100.0] } else { [600.0, 1680.0, 2740.0] }, niveaux: [1.0, 0.4, 0.15] }, 0.35, 0.0, 0.5),
            69 | 70 => (Bruit { coupure: 8000.0, bande: false, rafales: 1 }, if note == 69 { 0.08 } else { 0.06 }, 0.0, 0.5),
            71 | 72 => (Tonal { freqs: [2400.0, 2410.0, 4800.0], niveaux: [1.0, 0.5, 0.1] }, if note == 71 { 0.2 } else { 0.6 }, 0.0, 0.3),
            73 | 74 => (Bruit { coupure: 2500.0, bande: true, rafales: if note == 73 { 6 } else { 14 } }, if note == 73 { 0.15 } else { 0.4 }, 0.0, 0.6),
            75 => (Tonal { freqs: [2500.0, 6200.0, 0.0], niveaux: [1.0, 0.2, 0.0] }, 0.05, 0.0, 0.6),
            76 | 77 => (Tonal { freqs: if note == 76 { [1180.0, 2950.0, 0.0] } else { [880.0, 2200.0, 0.0] }, niveaux: [1.0, 0.3, 0.0] }, 0.07, 0.0, 0.7),
            78 | 79 => (Peau { f0: 900.0, f1: if note == 78 { 600.0 } else { 1100.0 }, t_hauteur: 0.06, bruit: 0.0, coupure_bruit: 1000.0 }, 0.12, 0.0, 0.6),
            80 | 81 => (Tonal { freqs: [4000.0, 5800.0, 8300.0], niveaux: [1.0, 0.5, 0.3] }, if note == 80 { 0.12 } else { 1.8 }, 0.0, 0.25),
            _ => (Bruit { coupure: 3000.0, bande: true, rafales: 1 }, 0.1, 0.0, 0.5),
        };
        let mut filtre = Svf::new();
        let mut filtre2 = Biquad::default();
        match &sorte {
            Metal { coupure, .. } => filtre.regler(*coupure, 0.1),
            Bruit { coupure, bande, .. } => filtre.regler(*coupure, if *bande { 0.4 } else { 0.0 }),
            CaisseClaire { .. } => {
                filtre.regler(4500.0, 0.1);
                filtre2 = Biquad::new(TypeBiquad::PasseHaut, 1200.0, 0.7);
            }
            Peau { coupure_bruit, .. } => filtre.regler(*coupure_bruit, 0.0),
            Tonal { .. } => {}
        }
        // Plus fort : un peu plus long et plus brillant.
        let k = 0.8 + 0.4 * force;
        VoixBatterie {
            note,
            sorte,
            env: Decroissance::new(1.0, t60 * k),
            env2: Decroissance::new(1.0, t60_2 * k),
            t: 0.0,
            phases: [0.0; 6],
            hasard: Hasard::new(graine.wrapping_add(note as u32 * 7919)),
            filtre,
            filtre2,
            gain: gain * force.powf(1.4),
            duree: t60 * k * 1.1 + 0.05,
            coupee: false,
        }
    }

    /// Étouffée (charleston fermé sur un charleston ouvert).
    pub fn couper(&mut self) {
        if !self.coupee {
            self.coupee = true;
            self.env.regler(0.03);
            self.env2.regler(0.03);
            self.duree = self.duree.min(self.t + 0.05);
        }
    }

    /// Ajoute le son (mono) ; `false` quand la voix est finie.
    pub fn rendre(&mut self, sortie: &mut [f32]) -> bool {
        let dt = 1.0 / TAUX;
        for s in sortie.iter_mut() {
            let v = match &self.sorte {
                Sorte::Peau { f0, f1, t_hauteur, bruit, .. } => {
                    let f = f1 + (f0 - f1) * (-self.t / t_hauteur).exp();
                    self.phases[0] = (self.phases[0] + f * dt).fract();
                    let ton = (2.0 * PI * self.phases[0]).sin() * self.env.suivant();
                    let b = self.filtre.traiter(self.hasard.bruit(), TypeFiltre::PasseBas) * self.env2.suivant() * bruit;
                    ton + b
                }
                Sorte::CaisseClaire { ton } => {
                    self.phases[0] = (self.phases[0] + ton * dt).fract();
                    self.phases[1] = (self.phases[1] + ton * 1.78 * dt).fract();
                    let t = ((2.0 * PI * self.phases[0]).sin() + 0.6 * (2.0 * PI * self.phases[1]).sin()) * 0.6 * self.env.suivant();
                    let b = self.filtre2.traiter(self.filtre.traiter(self.hasard.bruit(), TypeFiltre::PasseBas)) * self.env2.suivant() * 1.3;
                    t + b
                }
                Sorte::Metal { base, bruit, .. } => {
                    let mut acc = 0.0;
                    for (i, r) in METAL.iter().enumerate() {
                        self.phases[i] = (self.phases[i] + r * base * 1.7 * dt).fract();
                        acc += if self.phases[i] < 0.5 { 1.0 } else { -1.0 };
                    }
                    let x = acc / 6.0 + self.hasard.bruit() * bruit;
                    let h = self.filtre.traiter(x, TypeFiltre::PasseHaut);
                    h * (0.7 * self.env.suivant() + 0.3 * self.env2.suivant())
                }
                Sorte::Bruit { bande, rafales, .. } => {
                    // Clap, guiro : rafales espacées de ~10 ms.
                    let n = *rafales as f32;
                    let enveloppe = if n > 1.0 && self.t < 0.011 * (n - 1.0) {
                        let p = (self.t / 0.011).fract();
                        (-p * 25.0).exp()
                    } else {
                        self.env.suivant()
                    };
                    let t = if *bande { TypeFiltre::PasseBande } else { TypeFiltre::PasseHaut };
                    self.filtre.traiter(self.hasard.bruit(), t) * enveloppe * if *bande { 2.0 } else { 1.0 }
                }
                Sorte::Tonal { freqs, niveaux } => {
                    let mut acc = 0.0;
                    for i in 0..3 {
                        if freqs[i] > 0.0 {
                            self.phases[i] = (self.phases[i] + freqs[i] * dt).fract();
                            acc += (2.0 * PI * self.phases[i]).sin() * niveaux[i];
                        }
                    }
                    acc * self.env.suivant() * 0.6
                }
            };
            // Petit clic d'attaque (bâton sur la peau).
            let clic = if self.t < 0.002 { self.hasard.bruit() * (1.0 - self.t / 0.002) * 0.3 } else { 0.0 };
            *s += (v + clic) * self.gain;
            self.t += dt;
        }
        self.t < self.duree
    }
}

/// Le charleston fermé (42) ou au pied (44) étouffe l'ouvert (46).
pub fn etouffe(nouvelle: i32, ancienne: i32) -> bool {
    matches!(nouvelle, 42 | 44) && ancienne == 46
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toutes_les_percussions_sonnent_et_finissent() {
        for note in 27..=87 {
            let mut v = VoixBatterie::new(note, 0.8, 1);
            let mut buf = vec![0.0f32; 4800];
            let mut max = 0.0f32;
            let mut vivante = true;
            for _ in 0..200 {
                buf.iter_mut().for_each(|x| *x = 0.0);
                vivante = v.rendre(&mut buf);
                max = buf.iter().fold(max, |m, x| m.max(x.abs()));
                if !vivante {
                    break;
                }
            }
            assert!(!vivante, "note {note} ne finit pas");
            assert!(max > 0.01 && max < 3.0, "note {note} : {max}");
        }
    }
}
