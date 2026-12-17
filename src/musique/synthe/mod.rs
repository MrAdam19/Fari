//! Synthétiseur : du morceau au son. Le même lecteur sert à l'écoute (en
//! flux, dans un fil à part), aux fichiers audio (rendu complet) et au jeu
//! en direct (notes envoyées pendant qu'il joue).

pub mod batterie;
pub mod dsp;
pub mod echantillons;
pub mod effets;
pub mod instrument;
pub mod niveau;
pub mod voix;

use std::sync::Arc;

use effets::Effet;
use instrument::Instrument;
use niveau::Plafond;
use voix::Voix;

use super::morceau::Morceau;

pub const TAUX: u32 = crate::jeu::son::TAUX;
const POLYPHONIE: usize = 64;

/// Une piste qui joue : son instrument, ses voix, ses effets.
pub struct PisteSon {
    pub instr: Arc<Instrument>,
    voix: Vec<(Voix, Option<u64>)>,
    pub volume: f32,
    pub pan: f32,
    effets: Vec<Box<dyn Effet>>,
    pub g: Vec<f32>,
    pub d: Vec<f32>,
    tmp: Vec<f32>,
    graine: u32,
    queue: f32,
}

impl PisteSon {
    pub fn new(instr: Arc<Instrument>, volume: f32, pan: f32, reglages: &[effets::Reglage], tempo: f64) -> Self {
        let effets: Vec<Box<dyn Effet>> = instr.effets.iter().chain(reglages.iter()).filter_map(|r| effets::creer(r, tempo)).collect();
        let queue = effets.iter().map(|e| e.queue()).fold(0.0, f32::max);
        PisteSon { instr, voix: Vec::new(), volume, pan, effets, g: Vec::new(), d: Vec::new(), tmp: Vec::new(), graine: 1, queue }
    }

    /// Joue une note ; `fin` : moment (en échantillons) de son relâchement.
    pub fn demarrer(&mut self, midi: f32, freq: f32, force: f32, fin: Option<u64>) {
        let cle = midi.round() as i32;
        if self.instr.percussion {
            for (v, _) in &mut self.voix {
                if batterie::etouffe(cle, v.cle) {
                    v.couper();
                }
            }
        }
        if self.voix.len() >= POLYPHONIE {
            // On vole la plus ancienne voix relâchée, sinon la plus ancienne.
            let i = self.voix.iter().enumerate().filter(|(_, v)| v.0.relachee).max_by_key(|(_, v)| v.0.age).or_else(|| self.voix.iter().enumerate().max_by_key(|(_, v)| v.0.age)).map(|(i, _)| i);
            if let Some(i) = i {
                self.voix.remove(i);
            }
        }
        self.graine = self.graine.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        self.voix.push((Voix::new(&self.instr, midi + 12.0 * self.instr.octave as f32, freq * 2f32.powi(self.instr.octave), force, self.graine), fin));
    }

    pub fn relacher(&mut self, cle: i32) {
        for (v, f) in &mut self.voix {
            if v.cle - 12 * self.instr.octave == cle && !v.relachee && f.is_none() {
                v.relacher();
            }
        }
    }

    pub fn relacher_tout(&mut self) {
        for (v, _) in &mut self.voix {
            v.relacher();
        }
    }

    pub fn actives(&self) -> usize {
        self.voix.len()
    }

    fn preparer(&mut self, n: usize) {
        self.g.clear();
        self.g.resize(n, 0.0);
        self.d.clear();
        self.d.resize(n, 0.0);
        if self.tmp.len() < n {
            self.tmp.resize(n, 0.0);
        }
    }

    /// Rend `sortie.len() / 2` images (stéréo entrelacé, ajoutées) : voix,
    /// effets, volume et panoramique. Pour le jeu en direct.
    pub fn rendre_entrelace(&mut self, sortie: &mut [f32]) {
        let n = sortie.len() / 2;
        self.preparer(n);
        self.rendre_voix(0, n);
        self.finir();
        for k in 0..n {
            sortie[2 * k] += self.g[k];
            sortie[2 * k + 1] += self.d[k];
        }
    }

    /// Relâche les voix dont la fin est atteinte au temps `t`.
    pub fn relacher_echues(&mut self, t: u64) {
        for (v, f) in &mut self.voix {
            if let Some(fin) = f {
                if *fin <= t && !v.relachee {
                    v.relacher();
                }
            }
        }
    }

    /// Prochain relâchement programmé après `t`.
    fn prochaine_fin(&self, t: u64) -> Option<u64> {
        self.voix.iter().filter(|(v, _)| !v.relachee).filter_map(|(_, f)| *f).filter(|f| *f > t).min()
    }

    /// Rend les voix sur les images `a..b` du bloc.
    fn rendre_voix(&mut self, a: usize, b: usize) {
        let instr = self.instr.clone();
        let tmp = &mut self.tmp[..b - a];
        let mut i = 0;
        while i < self.voix.len() {
            tmp.fill(0.0);
            let (v, _) = &mut self.voix[i];
            let vivante = v.rendre(&instr, tmp);
            let (pg, pd) = ((1.0 - v.pan).min(1.0), (1.0 + v.pan).min(1.0));
            for k in 0..tmp.len() {
                self.g[a + k] += tmp[k] * pg;
                self.d[a + k] += tmp[k] * pd;
            }
            if vivante {
                i += 1;
            } else {
                self.voix.remove(i);
            }
        }
    }

    /// Effets, volume et panoramique de la piste.
    fn finir(&mut self) {
        for e in &mut self.effets {
            e.traiter(&mut self.g, &mut self.d);
        }
        let (pg, pd) = ((1.0 - self.pan).min(1.0) * self.volume, (1.0 + self.pan).min(1.0) * self.volume);
        self.g.iter_mut().for_each(|x| *x *= pg);
        self.d.iter_mut().for_each(|x| *x *= pd);
    }
}

/// Une note programmée (temps en échantillons).
#[derive(Clone, Debug)]
pub struct NoteProg {
    pub debut: u64,
    pub fin: u64,
    pub piste: usize,
    pub midi: f32,
    pub freq: f32,
    pub force: f32,
}

/// Lecteur d'un morceau.
pub struct Lecteur {
    notes: Vec<NoteProg>,
    prochaine: usize,
    pistes: Vec<PisteSon>,
    maitre: Vec<Box<dyn Effet>>,
    /// Gain du morceau entier (voir `niveau`), tenu sous le plafond.
    gain: f32,
    plafond: Plafond,
    pub temps: u64,
    fin: u64,
    queue: u64,
    silence: u64,
}

/// Les notes d'un morceau, en échantillons, prêtes à jouer.
pub fn programmer(m: &Morceau) -> Vec<NoteProg> {
    let taux = TAUX as f64;
    let mut v = Vec::new();
    for (ip, p) in m.pistes.iter().enumerate() {
        if p.muette {
            continue;
        }
        for e in &p.evenements {
            let debut = m.secondes(e.debut);
            let mut fin = m.secondes(e.fin());
            let duree = fin - debut;
            if e.articulation.staccato {
                fin = debut + duree * 0.45;
            } else if !e.articulation.tenuto && !p.percussion() {
                fin = debut + duree - (duree * 0.04).min(0.03);
            }
            let mut force = e.force;
            if e.articulation.accent {
                force = (force * 1.3).min(1.0);
            }
            let (midi, freq) = if p.percussion() {
                (e.note.midi() as f32, 0.0)
            } else {
                (e.note.midi_reel() as f32 + e.glissando.unwrap_or(0.0) as f32, e.note.frequence() as f32 * 2f32.powf(e.glissando.unwrap_or(0.0) as f32 / 12.0))
            };
            v.push(NoteProg { debut: (debut * taux).round() as u64, fin: ((fin * taux).round() as u64).max((debut * taux).round() as u64 + 1), piste: ip, midi, freq, force });
        }
    }
    v.sort_by_key(|n| (n.debut, n.piste));
    v
}

impl Lecteur {
    /// Lecteur au niveau d'écoute normal : un instrument seul est remonté.
    pub fn normalise(m: &Morceau) -> Self {
        let mut l = Self::new(m);
        l.gain = niveau::gain_morceau(m, &l.notes);
        l
    }

    /// Lecteur au niveau de mélange (avec la marge de chaque voix).
    pub fn new(m: &Morceau) -> Self {
        let notes = programmer(m);
        let pistes: Vec<PisteSon> = m.pistes.iter().map(|p| PisteSon::new(p.instrument.clone(), p.volume as f32, p.pan as f32, &p.effets, m.tempo)).collect();
        let maitre: Vec<Box<dyn Effet>> = m.effets.iter().filter_map(|r| effets::creer(r, m.tempo)).collect();
        let queue = pistes.iter().map(|p| p.queue).chain(maitre.iter().map(|e| e.queue())).fold(1.0f32, f32::max);
        let fin = (m.duree_secondes() * TAUX as f64).round() as u64;
        Lecteur { notes, prochaine: 0, pistes, maitre, gain: 1.0, plafond: Plafond::default(), temps: 0, fin, queue: (queue.min(12.0) * TAUX as f32) as u64, silence: 0 }
    }

    pub fn duree_secondes(&self) -> f64 {
        self.fin as f64 / TAUX as f64
    }

    /// Avance jusqu'à `secondes` sans produire de son (lecture à partir d'un point).
    pub fn sauter(&mut self, secondes: f64) {
        let t = (secondes.max(0.0) * TAUX as f64) as u64;
        while self.prochaine < self.notes.len() && self.notes[self.prochaine].debut < t {
            self.prochaine += 1;
        }
        self.temps = t;
    }

    /// Remplit `sortie` (stéréo entrelacé) ; `false` quand tout est fini.
    pub fn rendre(&mut self, sortie: &mut [f32]) -> bool {
        let n = sortie.len() / 2;
        for p in &mut self.pistes {
            p.preparer(n);
        }
        let mut i = 0;
        while i < n {
            let t = self.temps + i as u64;
            while self.prochaine < self.notes.len() && self.notes[self.prochaine].debut <= t {
                let note = self.notes[self.prochaine].clone();
                self.pistes[note.piste].demarrer(note.midi, note.freq, note.force, Some(note.fin));
                self.prochaine += 1;
            }
            for p in &mut self.pistes {
                p.relacher_echues(t);
            }
            let mut j = n;
            if self.prochaine < self.notes.len() {
                j = j.min((self.notes[self.prochaine].debut - self.temps) as usize);
            }
            for p in &self.pistes {
                if let Some(f) = p.prochaine_fin(t) {
                    j = j.min((f - self.temps) as usize);
                }
            }
            let j = j.max(i + 1).min(n);
            for p in &mut self.pistes {
                p.rendre_voix(i, j);
            }
            i = j;
        }
        let (mut g, mut d) = (vec![0.0f32; n], vec![0.0f32; n]);
        for p in &mut self.pistes {
            p.finir();
            for k in 0..n {
                g[k] += p.g[k];
                d[k] += p.d[k];
            }
        }
        for e in &mut self.maitre {
            e.traiter(&mut g, &mut d);
        }
        for (g, d) in g.iter_mut().zip(d.iter_mut()) {
            let x = self.gain * self.plafond.gain(*g * self.gain, *d * self.gain);
            *g *= x;
            *d *= x;
        }
        let mut crete = 0.0f32;
        for k in 0..n {
            sortie[2 * k] = limiter(g[k]);
            sortie[2 * k + 1] = limiter(d[k]);
            crete = crete.max(g[k].abs()).max(d[k].abs());
        }
        self.temps += n as u64;
        let notes_finies = self.prochaine >= self.notes.len() && self.pistes.iter().all(|p| p.actives() == 0);
        if notes_finies && self.temps >= self.fin {
            if crete < 1e-4 {
                self.silence += n as u64;
            } else {
                self.silence = 0;
            }
            // Fin : traîne des effets éteinte (ou assez longue).
            if self.silence >= TAUX as u64 / 4 || self.temps >= self.fin + self.queue {
                return false;
            }
        }
        true
    }
}

/// Limiteur doux au-delà de 0,9 (le mélangeur du son en ajoute un autre).
#[inline]
pub fn limiter(x: f32) -> f32 {
    if x.abs() <= 0.9 { x } else { x.signum() * (0.9 + 0.1 * ((x.abs() - 0.9) / 0.1).tanh()) }
}

/// Rend tout un morceau en stéréo 48 kHz (fichiers audio, `son_de`), au
/// niveau d'écoute normal ou, sans `normaliser`, au niveau de mélange.
pub fn rendre_tout(m: &Morceau, normaliser: bool) -> Vec<f32> {
    rendre_volume(m, normaliser, 1.0)
}

/// Comme `rendre_tout`, à un volume donné (1 : inchangé). Il s'applique avant
/// le plafond : même au-dessus de 1, le son ne sature pas.
pub fn rendre_volume(m: &Morceau, normaliser: bool, volume: f64) -> Vec<f32> {
    let mut l = if normaliser { Lecteur::normalise(m) } else { Lecteur::new(m) };
    l.gain *= volume.clamp(0.0, 4.0) as f32;
    let mut sortie = Vec::with_capacity(((l.duree_secondes() + 2.0) * TAUX as f64 * 2.0) as usize);
    let mut bloc = vec![0.0f32; 2 * 1024];
    let max = (l.duree_secondes() + 30.0) * TAUX as f64;
    loop {
        let encore = l.rendre(&mut bloc);
        sortie.extend_from_slice(&bloc);
        if !encore || (sortie.len() / 2) as f64 > max {
            break;
        }
    }
    // Pas de silence inutile à la fin.
    let mut fin = sortie.len() / 2;
    let minimum = (l.duree_secondes() * TAUX as f64) as usize;
    while fin > minimum && sortie[2 * fin - 1].abs() < 1e-5 && sortie[2 * fin - 2].abs() < 1e-5 {
        fin -= 1;
    }
    sortie.truncate(2 * fin);
    sortie
}
