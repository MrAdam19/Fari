//! Une voix : une note jouée par un instrument, de l'attaque à l'extinction.

use std::f32::consts::PI;

use super::batterie::VoixBatterie;
use super::dsp::{saturer, Biquad, Decroissance, Enveloppe, Hasard, Oscillateur, Retard, Rotation, Svf, TypeBiquad, TypeFiltre, UnPole, Adsr, TAUX};
use super::echantillons::VoixEchantillon;
use super::instrument::{Corde, Fm, Instrument, Modele, Orgue, Patch, Piano};

/// Niveau de base d'une voix (plusieurs notes ensemble ne saturent pas).
const NIVEAU: f32 = 0.28;

pub struct Voix {
    /// Touche (note MIDI arrondie) : pour relâcher la bonne voix.
    pub cle: i32,
    pub midi: f32,
    pub force: f32,
    pub pan: f32,
    pub age: u64,
    pub relachee: bool,
    etat: Etat,
}

enum Etat {
    Synthe(Box<EtatSynthe>),
    Corde(Box<EtatCorde>),
    Piano(Box<EtatPiano>),
    Orgue(Box<EtatOrgue>),
    Fm(Box<EtatFm>),
    Batterie(Box<VoixBatterie>),
    Echantillon(Box<VoixEchantillon>),
}

impl Voix {
    /// `midi` : hauteur (fractionnaire) ; `freq` : fréquence accordée selon le tempérament.
    pub fn new(instr: &Instrument, midi: f32, freq: f32, force: f32, graine: u32) -> Self {
        let force = force.clamp(0.0, 1.0);
        let etat = match &instr.modele {
            Modele::Synthe(p) => Etat::Synthe(Box::new(EtatSynthe::new(p, freq, force, graine))),
            Modele::Corde(c) => Etat::Corde(Box::new(EtatCorde::new(c, freq, force, graine))),
            Modele::Piano(p) => Etat::Piano(Box::new(EtatPiano::new(p, midi, freq, force, graine))),
            Modele::Orgue(o) => Etat::Orgue(Box::new(EtatOrgue::new(o, freq, force, graine))),
            Modele::Fm(f) => Etat::Fm(Box::new(EtatFm::new(f, freq, force))),
            Modele::Batterie => Etat::Batterie(Box::new(VoixBatterie::new(midi.round() as i32, force, graine))),
            Modele::Echantillons(b) => Etat::Echantillon(Box::new(VoixEchantillon::new(b, midi, force))),
        };
        let pan = (instr.etalement * (midi - 64.0) / 36.0).clamp(-1.0, 1.0);
        Voix { cle: midi.round() as i32, midi, force, pan, age: 0, relachee: false, etat }
    }

    pub fn relacher(&mut self) {
        if self.relachee {
            return;
        }
        self.relachee = true;
        match &mut self.etat {
            Etat::Synthe(e) => {
                e.env.relacher();
                e.envf.relacher();
            }
            Etat::Corde(e) => e.relacher(),
            Etat::Piano(e) => e.relacher(),
            Etat::Orgue(e) => e.env.relacher(),
            Etat::Fm(e) => e.relacher(),
            Etat::Batterie(_) => {}
            Etat::Echantillon(e) => e.relacher(),
        }
    }

    /// Extinction rapide (voix volée, charleston étouffé).
    pub fn couper(&mut self) {
        self.relachee = true;
        match &mut self.etat {
            Etat::Synthe(e) => e.env.couper(0.01),
            Etat::Corde(e) => e.g = e.g.min(0.6),
            Etat::Piano(e) => e.etouffer(0.02),
            Etat::Orgue(e) => e.env.couper(0.01),
            Etat::Fm(e) => e.couper(),
            Etat::Batterie(b) => b.couper(),
            Etat::Echantillon(e) => e.couper(),
        }
    }

    pub fn est_batterie(&self) -> bool {
        matches!(self.etat, Etat::Batterie(_))
    }

    /// Ajoute la voix (mono) dans `sortie` ; `false` quand elle est éteinte.
    pub fn rendre(&mut self, instr: &Instrument, sortie: &mut [f32]) -> bool {
        self.age += sortie.len() as u64;
        let g = NIVEAU * instr.gain * instr.volume;
        let vivante = match &mut self.etat {
            Etat::Synthe(e) => e.rendre(instr, sortie, g),
            Etat::Corde(e) => e.rendre(sortie, g),
            Etat::Piano(e) => e.rendre(sortie, g),
            Etat::Orgue(e) => e.rendre(sortie, g),
            Etat::Fm(e) => e.rendre(sortie, g),
            Etat::Batterie(b) => {
                let mut tmp = [0.0f32; 512];
                let mut vivante = true;
                for bloc in sortie.chunks_mut(512) {
                    let t = &mut tmp[..bloc.len()];
                    t.fill(0.0);
                    vivante = b.rendre(t);
                    for (s, x) in bloc.iter_mut().zip(t.iter()) {
                        *s += x * g;
                    }
                }
                vivante
            }
            Etat::Echantillon(e) => {
                let mut tmp = vec![0.0f32; sortie.len()];
                let v = e.rendre(&mut tmp);
                for (s, x) in sortie.iter_mut().zip(tmp.iter()) {
                    *s += x * g * 1.6;
                }
                v
            }
        };
        vivante
    }
}

fn courbe_force(f: f32) -> f32 {
    f.powf(1.5)
}

// ─── Synthèse soustractive ───────────────────────────────────────────────

struct EtatSynthe {
    oscs: Vec<(Oscillateur, f32, f32)>,
    norme: f32,
    freq: f32,
    force: f32,
    filtre: Svf,
    env: Enveloppe,
    envf: Enveloppe,
    hasard: Hasard,
    t: f32,
    souffle: Svf,
    formants: Vec<(Svf, f32)>,
    compteur: u32,
    coupure: f32,
}

impl EtatSynthe {
    fn new(p: &Patch, freq: f32, force: f32, graine: u32) -> Self {
        let mut hasard = Hasard::new(graine);
        let u = p.unisson.max(1) as usize;
        let mut oscs = Vec::new();
        let mut somme = 0.0;
        for o in &p.oscs {
            for i in 0..u {
                let ecart = if u > 1 { -p.etalement / 2.0 + p.etalement * i as f32 / (u - 1) as f32 } else { 0.0 };
                let rapport = o.rapport * 2f32.powf((o.desaccord + ecart) / 1200.0);
                let phase = if u > 1 || p.oscs.len() > 1 { hasard.unite() } else { 0.0 };
                oscs.push((Oscillateur::new(o.onde, phase), rapport, o.niveau));
            }
            somme += o.niveau;
        }
        let norme = 1.0 / (somme.max(0.01) * (u as f32).sqrt());
        let formants = p.formants.map(|f| {
            f.iter()
                .map(|[fr, g]| {
                    let mut s = Svf::new();
                    s.regler(*fr, 0.75);
                    (s, *g)
                })
                .collect()
        });
        let mut souffle = Svf::new();
        souffle.regler(freq * 2.0, 0.5);
        EtatSynthe {
            oscs,
            norme,
            freq,
            force,
            filtre: Svf::new(),
            env: Enveloppe::new(p.amp),
            envf: Enveloppe::new(p.env_filtre),
            hasard,
            t: 0.0,
            souffle,
            formants: formants.unwrap_or_default(),
            compteur: 0,
            coupure: 1000.0,
        }
    }

    fn rendre(&mut self, instr: &Instrument, sortie: &mut [f32], gain: f32) -> bool {
        let Modele::Synthe(p) = &instr.modele else { return false };
        let dt = 1.0 / TAUX;
        let amp_force = courbe_force(self.force) * gain;
        let brillance = 2f32.powf(p.force_brillance * (self.force - 0.6) * 2.0);
        for s in sortie.iter_mut() {
            let e = self.env.suivant();
            if self.env.fini() {
                return false;
            }
            let ef = self.envf.suivant();
            // Hauteur : vibrato (après son délai) et écart d'attaque.
            let mut cents = 0.0;
            if p.vibrato[1] > 0.0 {
                let entree = ((self.t - p.vibrato[2]) / 0.3).clamp(0.0, 1.0);
                cents += p.vibrato[1] * entree * (2.0 * PI * p.vibrato[0] * self.t).sin();
            }
            if p.hauteur_attaque[0] != 0.0 {
                cents += p.hauteur_attaque[0] * (-self.t / p.hauteur_attaque[1].max(0.001)).exp();
            }
            let f = self.freq * 2f32.powf(cents / 1200.0);
            let mut x = 0.0;
            for (o, r, n) in &mut self.oscs {
                x += o.suivant(f * *r, &mut self.hasard) * *n;
            }
            x *= self.norme;
            if p.bruit > 0.0 {
                x += self.hasard.bruit() * p.bruit;
            }
            if let Some(fp) = &p.filtre {
                if self.compteur.is_multiple_of(16) {
                    let suivi = (self.freq / 261.63).powf(fp.suivi);
                    self.coupure = fp.coupure * suivi * brillance * 2f32.powf(fp.env * ef);
                    self.filtre.regler(self.coupure, fp.resonance);
                }
                x = self.filtre.traiter(x, fp.type_);
            }
            if !self.formants.is_empty() {
                let mut y = 0.0;
                for (fl, g) in &mut self.formants {
                    y += fl.traiter(x, TypeFiltre::PasseBande) * *g;
                }
                x = y * 2.2;
            }
            if p.souffle > 0.0 {
                x += self.souffle.traiter(self.hasard.bruit(), TypeFiltre::PasseBande) * p.souffle * 3.0;
            }
            let trem = if p.tremolo[1] > 0.0 { 1.0 - p.tremolo[1] * (0.5 + 0.5 * (2.0 * PI * p.tremolo[0] * self.t).sin()) } else { 1.0 };
            *s += x * e * trem * amp_force;
            self.t += dt;
            self.compteur = self.compteur.wrapping_add(1);
        }
        true
    }
}

// ─── Corde pincée (Karplus-Strong) ──────────────────────────────────────

struct EtatCorde {
    ligne: Retard,
    d: f32,
    b: f32,
    g: f32,
    g_rel: f32,
    prec: f32,
    corps: [Biquad; 2],
    corps_niveau: f32,
    dc: UnPole,
    saturation: f32,
    relachee: bool,
    silence: u32,
    amp: f32,
}

impl EtatCorde {
    fn new(c: &Corde, freq: f32, force: f32, graine: u32) -> Self {
        let periode = (TAUX / freq.max(20.0)).max(2.0);
        let n = periode.ceil() as usize;
        let mut ligne = Retard::new(n + 8);
        let mut h = Hasard::new(graine);
        // Excitation : bruit adouci selon la brillance et la force.
        let a = (0.12 + 0.88 * c.brillance * (0.45 + 0.55 * force)).clamp(0.05, 1.0);
        let mut lp = 0.0f32;
        let mut ex: Vec<f32> = (0..n)
            .map(|_| {
                lp += (h.bruit() - lp) * a;
                lp
            })
            .collect();
        // Point de pincement : filtre en peigne.
        let k = ((c.position.clamp(0.02, 0.5) * periode) as usize).max(1);
        let orig = ex.clone();
        for i in 0..n {
            ex[i] = orig[i] - orig[(i + n - k) % n];
        }
        let moyenne = ex.iter().sum::<f32>() / n as f32;
        let max = ex.iter().fold(0.0f32, |m, x| m.max((x - moyenne).abs())).max(1e-6);
        for x in &ex {
            ligne.ecrire((x - moyenne) / max);
        }
        let b = (0.5 - 0.32 * c.brillance).clamp(0.12, 0.5);
        let t60 = (c.t60 * (220.0 / freq).powf(0.45)).clamp(0.05, 40.0);
        let r = 10f32.powf(-3.0 / (t60 * TAUX));
        let r_rel = 10f32.powf(-3.0 / (c.relachement.max(0.01) * TAUX));
        EtatCorde {
            ligne,
            d: periode - b,
            b,
            g: r.powf(periode),
            g_rel: r_rel.powf(periode),
            prec: 0.0,
            corps: [Biquad::new(TypeBiquad::PasseBande, 110.0, 1.5), Biquad::new(TypeBiquad::PasseBande, 240.0, 1.8)],
            corps_niveau: c.corps,
            dc: UnPole::new(15.0),
            saturation: c.saturation,
            relachee: false,
            silence: 0,
            amp: courbe_force(force) * 1.1,
        }
    }

    fn relacher(&mut self) {
        self.relachee = true;
        self.g = self.g.min(self.g_rel);
    }

    fn rendre(&mut self, sortie: &mut [f32], gain: f32) -> bool {
        let mut energie = 0.0f32;
        for s in sortie.iter_mut() {
            let y = self.ligne.lire(self.d.max(1.0));
            let f = (1.0 - self.b) * y + self.b * self.prec;
            self.prec = y;
            self.ligne.ecrire(f * self.g);
            let mut x = y;
            if self.corps_niveau > 0.0 {
                x += self.corps_niveau * (self.corps[0].traiter(y) * 0.9 + self.corps[1].traiter(y) * 0.6);
            }
            if self.saturation > 0.0 {
                x = saturer(x * (1.0 + 6.0 * self.saturation)) / (1.0 + 2.0 * self.saturation);
            }
            x = self.dc.haut(x);
            energie = energie.max(x.abs());
            *s += x * self.amp * gain;
        }
        if energie < 2e-4 {
            self.silence += 1;
        } else {
            self.silence = 0;
        }
        self.silence < 3
    }
}

// ─── Piano additif ───────────────────────────────────────────────────────

struct Partiel {
    r1: Rotation,
    r2: Rotation,
    a: f32,
    rapide: Decroissance,
    lente: Decroissance,
}

struct EtatPiano {
    partiels: Vec<Partiel>,
    marteau: Decroissance,
    marteau_f: UnPole,
    hasard: Hasard,
    etouffoir: bool,
    compteur: u32,
    amp: f32,
    marteau_niveau: f32,
}

impl EtatPiano {
    fn new(p: &Piano, midi: f32, freq: f32, force: f32, graine: u32) -> Self {
        let mut h = Hasard::new(graine);
        let b = 3.5e-5 * 1.05f32.powf(midi - 21.0) * p.inharmonicite;
        let t60_base = 14.0 * 2f32.powf(-(midi - 21.0) / 20.0) * p.t60;
        let pente = 1.75 - 0.9 * (force * p.brillance).clamp(0.0, 1.0);
        let mut partiels = Vec::new();
        let mut somme = 0.0;
        for k in 1..=p.partiels.max(1) {
            let kf = k as f32;
            // Partiels étirés, fondamentale juste.
            let f = kf * freq * ((1.0 + b * kf * kf) / (1.0 + b)).sqrt();
            if f > TAUX * 0.45 {
                break;
            }
            // Le marteau frappe vers 1/8 de la corde : certains partiels faiblissent.
            let peigne = (PI * kf * 0.12).sin().abs().max(0.08);
            let a = peigne / kf.powf(pente);
            somme += a;
            let t60 = t60_base / (1.0 + 0.18 * (kf - 1.0));
            // Deux cordes par note, désaccordées d'un rien : battements.
            let ecart = (0.4 + p.desaccord) * (0.5 + 0.5 * h.unite());
            let f1 = f * 2f32.powf(ecart / 2400.0);
            let f2 = f * 2f32.powf(-ecart / 2400.0);
            let phase = h.unite() * 2.0 * PI;
            partiels.push(Partiel {
                r1: Rotation::new(f1, phase),
                r2: Rotation::new(f2, phase + 0.3),
                a,
                rapide: Decroissance::new(0.62, t60 * 0.22),
                lente: Decroissance::new(0.38, t60 * 1.4),
            });
        }
        let norme = 1.0 / somme.max(0.1);
        for pa in &mut partiels {
            pa.a *= norme;
        }
        EtatPiano {
            partiels,
            marteau: Decroissance::new(1.0, 0.03),
            marteau_f: UnPole::new(800.0 + 3500.0 * force),
            hasard: h,
            etouffoir: midi < 89.0,
            compteur: 0,
            amp: courbe_force(force) * 1.3,
            marteau_niveau: p.marteau * 0.25 * force,
        }
    }

    fn relacher(&mut self) {
        if self.etouffoir {
            self.etouffer(0.25);
        }
    }

    fn etouffer(&mut self, t60: f32) {
        for p in &mut self.partiels {
            p.rapide.regler(t60);
            p.lente.regler(t60 * 1.3);
        }
    }

    fn rendre(&mut self, sortie: &mut [f32], gain: f32) -> bool {
        let g = self.amp * gain;
        for s in sortie.iter_mut() {
            let mut x = 0.0;
            for p in &mut self.partiels {
                let v = (p.r1.suivant() + p.r2.suivant()) * 0.5;
                x += v * p.a * (p.rapide.suivant() + p.lente.suivant());
            }
            if self.marteau.valeur > 1e-4 {
                x += self.marteau_f.bas(self.hasard.bruit()) * self.marteau.suivant() * self.marteau_niveau;
            }
            *s += x * g;
            self.compteur = self.compteur.wrapping_add(1);
            if self.compteur.is_multiple_of(2048) {
                for p in &mut self.partiels {
                    p.r1.normaliser();
                    p.r2.normaliser();
                }
            }
        }
        self.partiels.retain(|p| p.lente.valeur + p.rapide.valeur > 2e-5);
        !self.partiels.is_empty()
    }
}

// ─── Orgue ───────────────────────────────────────────────────────────────

const HARMONIQUES_ORGUE: [f32; 9] = [0.5, 1.5, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 8.0];

struct EtatOrgue {
    rangs: Vec<(Rotation, f32)>,
    percussion: Option<(Rotation, Decroissance)>,
    env: Enveloppe,
    clic: Decroissance,
    souffle: Svf,
    souffle_niveau: f32,
    chiff: Decroissance,
    hasard: Hasard,
    leslie: f32,
    t: f32,
    amp: f32,
    compteur: u32,
}

impl EtatOrgue {
    fn new(o: &Orgue, freq: f32, force: f32, graine: u32) -> Self {
        let mut h = Hasard::new(graine);
        let mut rangs = Vec::new();
        let mut somme = 0.0;
        for (i, &t) in o.tirettes.iter().enumerate() {
            if t <= 0.0 {
                continue;
            }
            let f = freq * HARMONIQUES_ORGUE[i];
            if f > TAUX * 0.45 {
                continue;
            }
            // Chaque cran de tirette : environ 3 dB.
            let a = 10f32.powf(-3.0 * (8.0 - t.min(8.0)) / 20.0);
            somme += a;
            rangs.push((Rotation::new(f, h.unite() * 2.0 * PI), a));
        }
        let norme = 1.0 / somme.max(0.5).sqrt() / somme.max(0.5).sqrt().max(1.0);
        for r in &mut rangs {
            r.1 *= norme;
        }
        let percussion = (o.percussion > 0.0).then(|| (Rotation::new(freq * 3.0, 0.0), Decroissance::new(o.percussion * 0.6, 0.5)));
        let mut souffle = Svf::new();
        souffle.regler(freq * 2.0, 0.6);
        EtatOrgue {
            rangs,
            percussion,
            env: Enveloppe::new(Adsr::new(o.attaque, 0.0, 1.0, o.relachement)),
            clic: Decroissance::new(o.clic * 0.5, 0.006),
            souffle,
            souffle_niveau: o.souffle,
            chiff: Decroissance::new(if o.souffle > 0.0 { 1.0 } else { 0.0 }, 0.12),
            hasard: h,
            leslie: o.leslie,
            t: 0.0,
            amp: 0.75 + 0.25 * force,
            compteur: 0,
        }
    }

    fn rendre(&mut self, sortie: &mut [f32], gain: f32) -> bool {
        let dt = 1.0 / TAUX;
        for s in sortie.iter_mut() {
            let e = self.env.suivant();
            if self.env.fini() {
                return false;
            }
            let mut x = 0.0;
            for (r, a) in &mut self.rangs {
                x += r.suivant() * *a;
            }
            if let Some((r, d)) = &mut self.percussion {
                x += r.suivant() * d.suivant();
            }
            if self.clic.valeur > 1e-4 {
                x += self.hasard.bruit() * self.clic.suivant();
            }
            if self.souffle_niveau > 0.0 {
                let b = self.souffle.traiter(self.hasard.bruit(), TypeFiltre::PasseBande);
                x += b * self.souffle_niveau * (1.0 + 4.0 * self.chiff.suivant());
            }
            if self.leslie > 0.0 {
                x *= 1.0 - 0.12 * self.leslie * (0.5 + 0.5 * (2.0 * PI * 6.7 * self.t).sin());
            }
            *s += x * e * self.amp * gain;
            self.t += dt;
            self.compteur = self.compteur.wrapping_add(1);
            if self.compteur.is_multiple_of(4096) {
                for (r, _) in &mut self.rangs {
                    r.normaliser();
                }
            }
        }
        true
    }
}

// ─── FM ──────────────────────────────────────────────────────────────────

struct EtatFm {
    pc: f32,
    pm: f32,
    pm2: f32,
    fc: f32,
    fm: f32,
    fm2: f32,
    indice: Decroissance,
    indice2: Decroissance,
    indice_fixe: bool,
    i1: f32,
    i2: f32,
    decroissance: Option<Decroissance>,
    env: Enveloppe,
    tremolo: [f32; 2],
    t: f32,
    amp: f32,
    relachee: bool,
}

impl EtatFm {
    fn new(f: &Fm, freq: f32, force: f32) -> Self {
        let brillance = 0.5 + 0.7 * force;
        let t60 = if f.t60 > 0.0 { (f.t60 * (440.0 / freq).powf(0.35)).clamp(0.05, 30.0) } else { 0.0 };
        EtatFm {
            pc: 0.0,
            pm: 0.0,
            pm2: 0.0,
            fc: freq * f.porteuse,
            fm: freq * f.rapport,
            fm2: freq * f.rapport2,
            indice: Decroissance::new(f.indice * brillance, f.t60_indice),
            indice2: Decroissance::new(f.indice2 * brillance, f.t60_indice2),
            indice_fixe: f.t60_indice <= 0.0,
            i1: f.indice * brillance,
            i2: f.indice2 * brillance,
            decroissance: (t60 > 0.0).then(|| Decroissance::new(1.0, t60)),
            env: Enveloppe::new(f.amp),
            tremolo: f.tremolo,
            t: 0.0,
            amp: courbe_force(force) * 1.2,
            relachee: false,
        }
    }

    fn relacher(&mut self) {
        self.relachee = true;
        self.env.relacher();
        if let Some(d) = &mut self.decroissance {
            d.regler(0.35);
        }
    }

    fn couper(&mut self) {
        self.env.couper(0.01);
        if let Some(d) = &mut self.decroissance {
            d.regler(0.02);
        }
    }

    fn rendre(&mut self, sortie: &mut [f32], gain: f32) -> bool {
        let dt = 1.0 / TAUX;
        let tau = 2.0 * PI;
        for s in sortie.iter_mut() {
            let e = self.env.suivant();
            if self.env.fini() {
                return false;
            }
            let d = match &mut self.decroissance {
                Some(d) => {
                    let v = d.suivant();
                    if v < 1e-4 {
                        return false;
                    }
                    v
                }
                None => 1.0,
            };
            let i1 = if self.indice_fixe { self.i1 } else { self.indice.suivant() };
            let i2 = if self.fm2 > 0.0 { if self.i2 > 0.0 { self.indice2.suivant() } else { 0.0 } } else { 0.0 };
            self.pm = (self.pm + self.fm * dt).fract();
            self.pm2 = (self.pm2 + self.fm2 * dt).fract();
            self.pc = (self.pc + self.fc * dt).fract();
            let modulation = i1 * (tau * self.pm).sin() + i2 * (tau * self.pm2).sin();
            let mut x = (tau * self.pc + modulation).sin();
            if self.tremolo[1] > 0.0 {
                x *= 1.0 - self.tremolo[1] * (0.5 + 0.5 * (tau * self.tremolo[0] * self.t).sin());
            }
            *s += x * e * d * self.amp * gain;
            self.t += dt;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::musique::synthe::instrument;

    /// Chaque instrument General MIDI sonne, reste borné, et s'éteint après relâchement.
    #[test]
    fn tous_les_instruments() {
        for p in 0..128u8 {
            let instr = instrument::gm(p);
            let mut v = Voix::new(&instr, 60.0, 261.63, 0.8, 7);
            let mut buf = vec![0.0f32; 480];
            let mut max = 0.0f32;
            for _ in 0..50 {
                buf.fill(0.0);
                v.rendre(&instr, &mut buf);
                max = buf.iter().fold(max, |m, x| m.max(x.abs()));
            }
            v.relacher();
            let mut finie = false;
            for _ in 0..2000 {
                buf.fill(0.0);
                if !v.rendre(&instr, &mut buf) {
                    finie = true;
                    break;
                }
            }
            assert!(max > 0.005, "{} ({p}) muet : {max}", instr.nom);
            assert!(max < 1.5, "{} ({p}) trop fort : {max}", instr.nom);
            assert!(finie, "{} ({p}) ne s'éteint pas", instr.nom);
            assert!(buf.iter().all(|x| x.is_finite()));
        }
    }
}
