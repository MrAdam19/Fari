//! Effets audio stéréo : réverbération, écho, chorus, flanger, phaser,
//! saturation, compresseur, filtre, égaliseur, trémolo, panoramique
//! automatique, bitcrusher, limiteur.

use crate::musique::api::Noms;
use super::dsp::{db, saturer, Biquad, Retard, Svf, TypeBiquad, TypeFiltre, UnPole, TAUX};
use std::f32::consts::PI;

/// Un effet et ses réglages, tel qu'écrit dans le script.
#[derive(Clone, Debug, PartialEq)]
pub struct Reglage {
    pub nom: String,
    pub params: Vec<(String, f64)>,
}

impl Reglage {
    pub fn new(nom: &str, params: &[(&str, f64)]) -> Self {
        Reglage { nom: nom.to_string(), params: params.iter().map(|(k, v)| (k.to_string(), *v)).collect() }
    }

    pub fn get(&self, noms: &[&str], defaut: f64) -> f64 {
        noms.iter().find_map(|n| self.params.iter().find(|(k, _)| k == n).map(|(_, v)| *v)).unwrap_or(defaut)
    }

    pub fn texte(&self) -> String {
        let p: Vec<String> = self.params.iter().map(|(k, v)| format!("{k}: {}", crate::musique::fmt_nombre(*v))).collect();
        if p.is_empty() { self.nom.clone() } else { format!("{} ({})", self.nom, p.join(", ")) }
    }
}

pub const NOMS: &str = "reverb, echo, chorus, flanger, phaser, saturation, compresseur, filtre, wah, egaliseur, tremolo, auto_pan, bitcrusher, limiteur, gain";

/// Nom canonique d'un effet.
pub fn nom_canonique(nom: &str) -> Option<&'static str> {
    Some(match crate::jeu::couleur::normaliser_nom(nom).as_str() {
        "reverb" | "reverberation" | "reverbe" | "salle" | "hall" => "reverb",
        "echo" | "delai" | "delay" | "retard" => "echo",
        "chorus" | "choeur_effet" => "chorus",
        "flanger" | "flange" => "flanger",
        "phaser" | "phasing" | "dephaseur" => "phaser",
        "saturation" | "distorsion" | "distortion" | "overdrive" | "fuzz" => "saturation",
        "compresseur" | "compression" | "compressor" => "compresseur",
        "filtre" | "filter" => "filtre",
        "wah" | "wah_wah" | "wahwah" => "wah",
        "egaliseur" | "eq" | "equaliseur" | "equalizer" => "egaliseur",
        "tremolo" => "tremolo",
        "auto_pan" | "autopan" | "panoramique" => "auto_pan",
        "bitcrusher" | "lofi" | "lo_fi" | "crusher" => "bitcrusher",
        "limiteur" | "limiter" => "limiteur",
        "gain" | "volume" => "gain",
        _ => return None,
    })
}

/// Réglages de chaque effet (nom canonique), tels que `creer` les lit.
pub fn reglages(nom: &str) -> Noms {
    const MELANGE: &[&str] = &["melange", "mix", "quantite"];
    const RETOUR: &[&str] = &["retour", "feedback"];
    const VITESSE: &[&str] = &["vitesse", "frequence"];
    const COUPURE: &[&str] = &["coupure", "frequence"];
    match nom {
        "reverb" => &[&["taille", "piece"], &["amortissement", "amorti"], &["largeur"], &["predelai", "pre_delai"], MELANGE],
        "echo" => &[&["temps", "duree", "secondes"], &["noires", "temps_noires", "temps_musical"], &["retour", "feedback", "repetitions"], &["ping_pong", "pingpong"], &["filtre", "coupure"], MELANGE],
        "chorus" => &[VITESSE, &["profondeur"], MELANGE],
        "flanger" | "phaser" => &[VITESSE, &["profondeur"], RETOUR, MELANGE],
        "saturation" => &[&["gain", "attaque", "drive"], &["tonalite", "ton", "coupure"], MELANGE],
        "compresseur" => &[&["seuil"], &["rapport", "ratio"], &["attaque"], &["relachement"], &["gain", "compensation"]],
        "filtre" => &[&["type"], &["passe_haut"], COUPURE, &["resonance"], &["vitesse"], &["profondeur"]],
        "wah" => &[COUPURE, &["resonance"], &["vitesse"], &["profondeur"]],
        "egaliseur" => &[&["graves", "basses"], &["mediums", "medium"], &["aigus"]],
        "tremolo" | "auto_pan" => &[VITESSE, &["profondeur"]],
        "bitcrusher" => &[&["bits"], &["reduction", "sous_echantillonnage"], MELANGE],
        "limiteur" => &[&["seuil"]],
        "gain" => &[&["db", "gain", "decibels"]],
        _ => &[],
    }
}

pub trait Effet: Send {
    fn traiter(&mut self, g: &mut [f32], d: &mut [f32]);
    /// Durée de la traîne après la fin du son (secondes).
    fn queue(&self) -> f32 {
        0.0
    }
}

/// Crée l'effet décrit (tempo : pour les échos en temps musicaux).
pub fn creer(r: &Reglage, tempo: f64) -> Option<Box<dyn Effet>> {
    let melange = r.get(&["melange", "mix", "quantite"], -1.0) as f32;
    let m = |defaut: f32| if melange < 0.0 { defaut } else { melange.clamp(0.0, 1.0) };
    Some(match nom_canonique(&r.nom)? {
        "reverb" => Box::new(Reverb::new(
            r.get(&["taille", "piece"], 0.7) as f32,
            r.get(&["amortissement", "amorti"], 0.5) as f32,
            m(0.3),
            r.get(&["largeur"], 1.0) as f32,
            r.get(&["predelai", "pre_delai"], 0.0) as f32,
        )),
        "echo" => {
            let noires = r.get(&["noires", "temps_noires", "temps_musical"], -1.0);
            let temps = if noires > 0.0 { noires * 60.0 / tempo.max(1.0) } else { r.get(&["temps", "duree", "secondes"], 0.3) };
            Box::new(Echo::new(temps as f32, r.get(&["retour", "feedback", "repetitions"], 0.4) as f32, m(0.3), r.get(&["ping_pong", "pingpong"], 0.0) > 0.5, r.get(&["filtre", "coupure"], 5000.0) as f32))
        }
        "chorus" => Box::new(Modulation::new(r.get(&["vitesse", "frequence"], 0.8) as f32, r.get(&["profondeur"], 3.0) as f32, 12.0, 0.0, m(0.4))),
        "flanger" => Box::new(Modulation::new(r.get(&["vitesse", "frequence"], 0.25) as f32, r.get(&["profondeur"], 2.0) as f32, 1.0, r.get(&["retour", "feedback"], 0.6) as f32, m(0.5))),
        "phaser" => Box::new(Phaser::new(r.get(&["vitesse", "frequence"], 0.4) as f32, r.get(&["profondeur"], 0.8) as f32, r.get(&["retour", "feedback"], 0.5) as f32, m(0.5))),
        "saturation" => Box::new(Saturation::new(r.get(&["gain", "attaque", "drive"], 4.0) as f32, r.get(&["tonalite", "ton", "coupure"], 5000.0) as f32, m(1.0))),
        "compresseur" => Box::new(Compresseur::new(
            r.get(&["seuil"], -18.0) as f32,
            r.get(&["rapport", "ratio"], 4.0) as f32,
            r.get(&["attaque"], 0.005) as f32,
            r.get(&["relachement"], 0.15) as f32,
            r.get(&["gain", "compensation"], 0.0) as f32,
        )),
        "filtre" => {
            let t = r.params.iter().find(|(k, _)| k == "passe_haut").map(|_| TypeFiltre::PasseHaut).unwrap_or(match r.get(&["type"], 0.0) as i32 {
                1 => TypeFiltre::PasseHaut,
                2 => TypeFiltre::PasseBande,
                3 => TypeFiltre::Coupe,
                _ => TypeFiltre::PasseBas,
            });
            Box::new(Filtre::new(t, r.get(&["coupure", "frequence"], 1000.0) as f32, r.get(&["resonance"], 0.2) as f32, r.get(&["vitesse"], 0.0) as f32, r.get(&["profondeur"], 0.0) as f32))
        }
        "wah" => Box::new(Filtre::new(TypeFiltre::PasseBande, r.get(&["coupure", "frequence"], 900.0) as f32, r.get(&["resonance"], 0.75) as f32, r.get(&["vitesse"], 1.5) as f32, r.get(&["profondeur"], 1.5) as f32)),
        "egaliseur" => Box::new(Egaliseur::new(r.get(&["graves", "basses"], 0.0) as f32, r.get(&["mediums", "medium"], 0.0) as f32, r.get(&["aigus"], 0.0) as f32)),
        "tremolo" => Box::new(Tremolo { vitesse: r.get(&["vitesse", "frequence"], 5.0) as f32, profondeur: r.get(&["profondeur"], 0.5) as f32, phase: 0.0, pan: false }),
        "auto_pan" => Box::new(Tremolo { vitesse: r.get(&["vitesse", "frequence"], 0.5) as f32, profondeur: r.get(&["profondeur"], 0.8) as f32, phase: 0.0, pan: true }),
        "bitcrusher" => Box::new(Bitcrusher { bits: r.get(&["bits"], 8.0) as f32, reduction: r.get(&["reduction", "sous_echantillonnage"], 4.0).max(1.0) as f32, compteur: 0.0, tenu: [0.0; 2], melange: m(1.0) }),
        "limiteur" => Box::new(Limiteur::new(r.get(&["seuil"], -1.0) as f32)),
        "gain" => Box::new(Gain(db(r.get(&["db", "gain", "decibels"], 0.0) as f32))),
        _ => return None,
    })
}

// ─── Réverbération (Freeverb) ────────────────────────────────────────────

struct Peigne {
    r: Retard,
    n: usize,
    filtre: f32,
}

impl Peigne {
    #[inline]
    fn traiter(&mut self, x: f32, retour: f32, amorti: f32) -> f32 {
        let y = self.r.lire_entier(self.n);
        self.filtre = y * (1.0 - amorti) + self.filtre * amorti;
        self.r.ecrire(x + self.filtre * retour);
        y
    }
}

struct PasseTout {
    r: Retard,
    n: usize,
}

impl PasseTout {
    #[inline]
    fn traiter(&mut self, x: f32) -> f32 {
        let b = self.r.lire_entier(self.n);
        self.r.ecrire(x + b * 0.5);
        b - x
    }
}

pub struct Reverb {
    peignes: [Vec<Peigne>; 2],
    passes: [Vec<PasseTout>; 2],
    retour: f32,
    amorti: f32,
    melange: f32,
    largeur: f32,
    predelai: Retard,
    n_pre: usize,
}

impl Reverb {
    pub fn new(taille: f32, amortissement: f32, melange: f32, largeur: f32, predelai: f32) -> Self {
        let k = TAUX / 44_100.0;
        let peignes_44 = [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617];
        let passes_44 = [556, 441, 341, 225];
        let mk = |ecart: usize| -> (Vec<Peigne>, Vec<PasseTout>) {
            (
                peignes_44.iter().map(|&n| { let n = ((n + ecart) as f32 * k) as usize; Peigne { r: Retard::new(n + 2), n, filtre: 0.0 } }).collect(),
                passes_44.iter().map(|&n| { let n = ((n + ecart) as f32 * k) as usize; PasseTout { r: Retard::new(n + 2), n } }).collect(),
            )
        };
        let (pg, ag) = mk(0);
        let (pd, ad) = mk(23);
        let n_pre = (predelai.clamp(0.0, 0.5) * TAUX) as usize;
        Reverb {
            peignes: [pg, pd],
            passes: [ag, ad],
            retour: taille.clamp(0.0, 1.0) * 0.28 + 0.7,
            amorti: amortissement.clamp(0.0, 1.0) * 0.4,
            melange: melange.clamp(0.0, 1.0),
            largeur: largeur.clamp(0.0, 1.0),
            predelai: Retard::new(n_pre + 2),
            n_pre,
        }
    }
}

impl Effet for Reverb {
    fn traiter(&mut self, g: &mut [f32], d: &mut [f32]) {
        let sec = 1.0 - self.melange * 0.5;
        let humide = self.melange * 3.0;
        let w1 = humide * (self.largeur / 2.0 + 0.5);
        let w2 = humide * ((1.0 - self.largeur) / 2.0);
        for i in 0..g.len() {
            let mut entree = (g[i] + d[i]) * 0.015;
            if self.n_pre > 0 {
                self.predelai.ecrire(entree);
                entree = self.predelai.lire_entier(self.n_pre);
            }
            let mut s = [0.0f32; 2];
            for c in 0..2 {
                let mut acc = 0.0;
                for p in &mut self.peignes[c] {
                    acc += p.traiter(entree, self.retour, self.amorti);
                }
                for a in &mut self.passes[c] {
                    acc = a.traiter(acc);
                }
                s[c] = acc;
            }
            g[i] = g[i] * sec + s[0] * w1 + s[1] * w2;
            d[i] = d[i] * sec + s[1] * w1 + s[0] * w2;
        }
    }

    fn queue(&self) -> f32 {
        1.0 + 5.0 * (self.retour - 0.7) / 0.28
    }
}

// ─── Écho ─────────────────────────────────────────────────────────────────

pub struct Echo {
    r: [Retard; 2],
    n: f32,
    retour: f32,
    melange: f32,
    ping_pong: bool,
    filtres: [UnPole; 2],
}

impl Echo {
    pub fn new(temps: f32, retour: f32, melange: f32, ping_pong: bool, coupure: f32) -> Self {
        let n = (temps.clamp(0.001, 4.0) * TAUX).max(1.0);
        Echo {
            r: [Retard::new(n as usize + 4), Retard::new(n as usize + 4)],
            n,
            retour: retour.clamp(0.0, 0.97),
            melange: melange.clamp(0.0, 1.0),
            ping_pong,
            filtres: [UnPole::new(coupure), UnPole::new(coupure)],
        }
    }
}

impl Effet for Echo {
    fn traiter(&mut self, g: &mut [f32], d: &mut [f32]) {
        for i in 0..g.len() {
            let eg = self.r[0].lire(self.n);
            let ed = self.r[1].lire(self.n);
            let fg = self.filtres[0].bas(eg);
            let fd = self.filtres[1].bas(ed);
            if self.ping_pong {
                // L'entrée (mono) part à gauche, puis rebondit d'un côté à l'autre.
                self.r[0].ecrire((g[i] + d[i]) * 0.5 + fd * self.retour);
                self.r[1].ecrire(fg * self.retour);
            } else {
                self.r[0].ecrire(g[i] + fg * self.retour);
                self.r[1].ecrire(d[i] + fd * self.retour);
            }
            g[i] += eg * self.melange;
            d[i] += ed * self.melange;
        }
    }

    fn queue(&self) -> f32 {
        let n = if self.retour > 0.0 { (0.001f32).ln() / self.retour.ln() } else { 1.0 };
        (n.min(40.0) + 1.0) * self.n / TAUX
    }
}

// ─── Chorus / flanger ────────────────────────────────────────────────────

pub struct Modulation {
    r: [Retard; 2],
    vitesse: f32,
    profondeur: f32,
    centre: f32,
    retour: f32,
    melange: f32,
    phase: f32,
    prec: [f32; 2],
}

impl Modulation {
    /// `profondeur`, `centre` en millisecondes.
    pub fn new(vitesse: f32, profondeur: f32, centre: f32, retour: f32, melange: f32) -> Self {
        let n = ((centre + profondeur + 5.0) * 0.001 * TAUX) as usize + 4;
        Modulation { r: [Retard::new(n), Retard::new(n)], vitesse, profondeur, centre, retour: retour.clamp(-0.95, 0.95), melange, phase: 0.0, prec: [0.0; 2] }
    }
}

impl Effet for Modulation {
    fn traiter(&mut self, g: &mut [f32], d: &mut [f32]) {
        let k = 0.001 * TAUX;
        for i in 0..g.len() {
            self.phase = (self.phase + self.vitesse / TAUX).fract();
            let lfo = |p: f32| (2.0 * PI * p).sin();
            let dg = (self.centre + self.profondeur * 0.5 * (1.0 + lfo(self.phase))) * k;
            let dd = (self.centre + self.profondeur * 0.5 * (1.0 + lfo(self.phase + 0.25))) * k;
            self.r[0].ecrire(g[i] + self.prec[0] * self.retour);
            self.r[1].ecrire(d[i] + self.prec[1] * self.retour);
            let mg = self.r[0].lire(dg.max(1.0));
            let md = self.r[1].lire(dd.max(1.0));
            self.prec = [mg, md];
            g[i] = g[i] * (1.0 - self.melange * 0.5) + mg * self.melange;
            d[i] = d[i] * (1.0 - self.melange * 0.5) + md * self.melange;
        }
    }
}

// ─── Phaser ───────────────────────────────────────────────────────────────

pub struct Phaser {
    etats: [[f32; 6]; 2],
    vitesse: f32,
    profondeur: f32,
    retour: f32,
    melange: f32,
    phase: f32,
    prec: [f32; 2],
}

impl Phaser {
    pub fn new(vitesse: f32, profondeur: f32, retour: f32, melange: f32) -> Self {
        Phaser { etats: [[0.0; 6]; 2], vitesse, profondeur: profondeur.clamp(0.0, 1.0), retour: retour.clamp(-0.95, 0.95), melange, phase: 0.0, prec: [0.0; 2] }
    }
}

impl Effet for Phaser {
    fn traiter(&mut self, g: &mut [f32], d: &mut [f32]) {
        for i in 0..g.len() {
            self.phase = (self.phase + self.vitesse / TAUX).fract();
            for c in 0..2 {
                let lfo = 0.5 + 0.5 * (2.0 * PI * (self.phase + c as f32 * 0.25)).sin();
                // Balayage de 200 Hz à ~3 kHz.
                let f = 200.0 * 2f32.powf(lfo * self.profondeur * 4.0);
                let t = (PI * f / TAUX).tan();
                let a = (t - 1.0) / (t + 1.0);
                let x = if c == 0 { g[i] } else { d[i] };
                let mut y = x + self.prec[c] * self.retour;
                for s in &mut self.etats[c] {
                    let sortie = a * y + *s;
                    *s = y - a * sortie;
                    y = sortie;
                }
                self.prec[c] = y;
                let r = x * (1.0 - self.melange * 0.5) + y * self.melange * 0.5;
                if c == 0 { g[i] = r } else { d[i] = r }
            }
        }
    }
}

// ─── Saturation ───────────────────────────────────────────────────────────

pub struct Saturation {
    gain: f32,
    melange: f32,
    tons: [UnPole; 2],
    dc: [UnPole; 2],
}

impl Saturation {
    pub fn new(gain: f32, tonalite: f32, melange: f32) -> Self {
        Saturation { gain: gain.max(0.1), melange, tons: [UnPole::new(tonalite), UnPole::new(tonalite)], dc: [UnPole::new(20.0), UnPole::new(20.0)] }
    }
}

impl Effet for Saturation {
    fn traiter(&mut self, g: &mut [f32], d: &mut [f32]) {
        let compense = 1.0 / (1.0 + self.gain.ln().max(0.0) * 0.5);
        for (c, buf) in [g, d].into_iter().enumerate() {
            for x in buf.iter_mut() {
                // Asymétrie légère : harmoniques paires, comme un ampli à lampes.
                let e = *x * self.gain + 0.05;
                let s = (e.tanh() - 0.05f32.tanh()) * compense;
                let s = self.dc[c].haut(self.tons[c].bas(s));
                *x = *x * (1.0 - self.melange) + s * self.melange;
            }
        }
    }
}

// ─── Compresseur ──────────────────────────────────────────────────────────

pub struct Compresseur {
    seuil: f32,
    rapport: f32,
    att: f32,
    rel: f32,
    gain: f32,
    niveau: f32,
}

impl Compresseur {
    pub fn new(seuil: f32, rapport: f32, attaque: f32, relachement: f32, gain: f32) -> Self {
        Compresseur {
            seuil,
            rapport: rapport.max(1.0),
            att: 1.0 - (-1.0 / (attaque.max(0.0001) * TAUX)).exp(),
            rel: 1.0 - (-1.0 / (relachement.max(0.001) * TAUX)).exp(),
            gain: db(gain),
            niveau: 0.0,
        }
    }
}

impl Effet for Compresseur {
    fn traiter(&mut self, g: &mut [f32], d: &mut [f32]) {
        for i in 0..g.len() {
            let x = g[i].abs().max(d[i].abs());
            let k = if x > self.niveau { self.att } else { self.rel };
            self.niveau += (x - self.niveau) * k;
            let niv_db = 20.0 * self.niveau.max(1e-6).log10();
            let reduc = if niv_db > self.seuil { (niv_db - self.seuil) * (1.0 - 1.0 / self.rapport) } else { 0.0 };
            let a = db(-reduc) * self.gain;
            g[i] *= a;
            d[i] *= a;
        }
    }
}

// ─── Filtre (et wah) ──────────────────────────────────────────────────────

pub struct Filtre {
    f: [Svf; 2],
    t: TypeFiltre,
    coupure: f32,
    resonance: f32,
    vitesse: f32,
    profondeur: f32,
    phase: f32,
    compteur: u32,
}

impl Filtre {
    pub fn new(t: TypeFiltre, coupure: f32, resonance: f32, vitesse: f32, profondeur: f32) -> Self {
        let mut f = [Svf::new(), Svf::new()];
        f[0].regler(coupure, resonance);
        f[1].regler(coupure, resonance);
        Filtre { f, t, coupure, resonance, vitesse, profondeur, phase: 0.0, compteur: 0 }
    }
}

impl Effet for Filtre {
    fn traiter(&mut self, g: &mut [f32], d: &mut [f32]) {
        for i in 0..g.len() {
            if self.vitesse > 0.0 && self.profondeur > 0.0 {
                self.phase = (self.phase + self.vitesse / TAUX).fract();
                if self.compteur.is_multiple_of(16) {
                    let c = self.coupure * 2f32.powf(self.profondeur * (2.0 * PI * self.phase).sin());
                    self.f[0].regler(c, self.resonance);
                    self.f[1].regler(c, self.resonance);
                }
                self.compteur = self.compteur.wrapping_add(1);
            }
            g[i] = self.f[0].traiter(g[i], self.t);
            d[i] = self.f[1].traiter(d[i], self.t);
        }
    }
}

// ─── Égaliseur 3 bandes ───────────────────────────────────────────────────

pub struct Egaliseur {
    b: [[Biquad; 3]; 2],
}

impl Egaliseur {
    pub fn new(graves: f32, mediums: f32, aigus: f32) -> Self {
        let mk = || [Biquad::new(TypeBiquad::PlateauBas(graves), 200.0, 0.7), Biquad::new(TypeBiquad::Cloche(mediums), 1000.0, 0.8), Biquad::new(TypeBiquad::PlateauHaut(aigus), 4000.0, 0.7)];
        Egaliseur { b: [mk(), mk()] }
    }
}

impl Effet for Egaliseur {
    fn traiter(&mut self, g: &mut [f32], d: &mut [f32]) {
        for i in 0..g.len() {
            for b in &mut self.b[0] {
                g[i] = b.traiter(g[i]);
            }
            for b in &mut self.b[1] {
                d[i] = b.traiter(d[i]);
            }
        }
    }
}

// ─── Trémolo, panoramique automatique ─────────────────────────────────────

pub struct Tremolo {
    vitesse: f32,
    profondeur: f32,
    phase: f32,
    pan: bool,
}

impl Effet for Tremolo {
    fn traiter(&mut self, g: &mut [f32], d: &mut [f32]) {
        for i in 0..g.len() {
            self.phase = (self.phase + self.vitesse / TAUX).fract();
            let s = (2.0 * PI * self.phase).sin();
            if self.pan {
                let p = s * self.profondeur.clamp(0.0, 1.0);
                g[i] *= (1.0 - p).min(1.0);
                d[i] *= (1.0 + p).min(1.0);
            } else {
                let a = 1.0 - self.profondeur.clamp(0.0, 1.0) * (0.5 + 0.5 * s);
                g[i] *= a;
                d[i] *= a;
            }
        }
    }
}

// ─── Bitcrusher ───────────────────────────────────────────────────────────

pub struct Bitcrusher {
    bits: f32,
    reduction: f32,
    compteur: f32,
    tenu: [f32; 2],
    melange: f32,
}

impl Effet for Bitcrusher {
    fn traiter(&mut self, g: &mut [f32], d: &mut [f32]) {
        let niveaux = 2f32.powf(self.bits.clamp(1.0, 24.0) - 1.0);
        for i in 0..g.len() {
            self.compteur += 1.0;
            if self.compteur >= self.reduction {
                self.compteur -= self.reduction;
                self.tenu = [(g[i] * niveaux).round() / niveaux, (d[i] * niveaux).round() / niveaux];
            }
            g[i] = g[i] * (1.0 - self.melange) + self.tenu[0] * self.melange;
            d[i] = d[i] * (1.0 - self.melange) + self.tenu[1] * self.melange;
        }
    }
}

// ─── Limiteur, gain ───────────────────────────────────────────────────────

pub struct Limiteur {
    seuil: f32,
    gain: f32,
}

impl Limiteur {
    pub fn new(seuil_db: f32) -> Self {
        Limiteur { seuil: db(seuil_db.min(0.0)), gain: 1.0 }
    }
}

impl Effet for Limiteur {
    fn traiter(&mut self, g: &mut [f32], d: &mut [f32]) {
        let rel = 1.0 - (-1.0 / (0.08 * TAUX)).exp();
        for i in 0..g.len() {
            let x = g[i].abs().max(d[i].abs()) * self.gain;
            if x > self.seuil {
                self.gain = self.seuil / g[i].abs().max(d[i].abs()).max(1e-9);
            } else {
                self.gain += (1.0 - self.gain) * rel;
            }
            g[i] = saturer(g[i] * self.gain / self.seuil.max(1e-6)) * self.seuil;
            d[i] = saturer(d[i] * self.gain / self.seuil.max(1e-6)) * self.seuil;
        }
    }
}

pub struct Gain(f32);

impl Effet for Gain {
    fn traiter(&mut self, g: &mut [f32], d: &mut [f32]) {
        g.iter_mut().chain(d.iter_mut()).for_each(|x| *x *= self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tous_les_effets_restent_finis() {
        for nom in NOMS.split(", ") {
            let mut e = creer(&Reglage::new(nom, &[]), 120.0).unwrap_or_else(|| panic!("{nom}"));
            let mut g: Vec<f32> = (0..9600).map(|i| (i as f32 * 0.05).sin() * 0.5).collect();
            let mut d = g.clone();
            e.traiter(&mut g, &mut d);
            assert!(g.iter().chain(d.iter()).all(|x| x.is_finite() && x.abs() < 4.0), "{nom}");
        }
    }

    #[test]
    fn echo_repete() {
        let mut e = Echo::new(0.1, 0.5, 1.0, false, 20_000.0);
        let mut g = vec![0.0f32; 9600];
        g[0] = 1.0;
        let mut d = g.clone();
        e.traiter(&mut g, &mut d);
        assert!(g[4800] > 0.8, "premier écho à 0,1 s : {}", g[4800]);
        assert!(g[9600 - 1].abs() < 0.01);
    }
}
