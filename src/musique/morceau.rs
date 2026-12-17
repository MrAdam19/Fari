//! Morceaux : pistes d'événements (notes, accords, percussions) placés en
//! temps exacts (fractions de noire), avec tempo, mesure, tonalité.

use std::sync::Arc;

use num_rational::Rational64;
use num_traits::{ToPrimitive, Zero};

use super::accord::Accord;
use super::gamme::Gamme;
use super::hauteur::Hauteur;
use super::intervalle::Intervalle;
use super::synthe::instrument::Instrument;

/// Temps musical en noires (1 = une noire), exact.
pub type Temps = Rational64;

pub fn t(n: i64, d: i64) -> Temps {
    Rational64::new(n, d)
}

pub fn t_entier(n: i64) -> Temps {
    Rational64::from_integer(n)
}

pub fn reel(t: Temps) -> f64 {
    t.to_f64().unwrap_or(0.0)
}

/// Temps fin (1/1 000 000 de noire) : calculs, pas de notation.
fn depuis_reel_fin(x: f64) -> Temps {
    Rational64::new((x * 1e6).round() as i64, 1_000_000)
}

/// Temps exact le plus proche d'un réel (grille de 1/960 de noire).
pub fn depuis_reel(x: f64) -> Temps {
    if (x * 3.0).fract().abs() < 1e-9 || (x * 3.0).fract().abs() > 1.0 - 1e-9 {
        return Rational64::new((x * 3.0).round() as i64, 3);
    }
    Rational64::new((x * 960.0).round() as i64, 960)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Articulation {
    pub staccato: bool,
    pub accent: bool,
    pub tenuto: bool,
    pub point_orgue: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Evenement {
    pub debut: Temps,
    pub duree: Temps,
    /// Hauteur (pour une percussion : la note MIDI de l'instrument, 36 = grosse caisse).
    pub note: Hauteur,
    /// Force (vélocité) de 0 à 1.
    pub force: f32,
    pub articulation: Articulation,
    /// Nuance écrite juste avant (« mf ») : partitions et exports.
    pub nuance: Option<String>,
    /// Syllabe chantée sur cette note.
    pub parole: Option<String>,
    /// Voix (partitions : 0 = voix du haut).
    pub voix: u8,
    /// Hauteur MIDI continue (glissando, vibrato…) : décalage en demi-tons.
    pub glissando: Option<f64>,
}

impl Evenement {
    pub fn new(debut: Temps, duree: Temps, note: Hauteur, force: f32) -> Self {
        Evenement { debut, duree, note, force, articulation: Articulation::default(), nuance: None, parole: None, voix: 0, glissando: None }
    }

    pub fn fin(&self) -> Temps {
        self.debut + self.duree
    }
}

#[derive(Clone, Debug)]
pub struct Piste {
    pub nom: String,
    pub instrument: Arc<Instrument>,
    /// Volume de la piste (1 = normal).
    pub volume: f64,
    /// Panoramique de -1 (gauche) à 1 (droite).
    pub pan: f64,
    pub evenements: Vec<Evenement>,
    /// Symboles d'accords affichés au-dessus de la portée (grilles).
    pub accords: Vec<(Temps, Accord)>,
    /// Effets de la piste, dans l'ordre : (nom, réglages).
    pub effets: Vec<super::synthe::effets::Reglage>,
    /// Clé imposée pour la partition (« sol », « fa », « ut3 », « ut4 », « percussion »).
    pub cle: Option<String>,
    pub muette: bool,
}

impl Piste {
    pub fn new(nom: &str, instrument: Arc<Instrument>) -> Self {
        Piste { nom: nom.to_string(), instrument, volume: 1.0, pan: 0.0, evenements: Vec::new(), accords: Vec::new(), effets: Vec::new(), cle: None, muette: false }
    }

    pub fn percussion(&self) -> bool {
        self.instrument.percussion
    }

    pub fn fin(&self) -> Temps {
        let e = self.evenements.iter().map(|e| e.fin()).max().unwrap_or_default();
        let a = self.accords.last().map(|(t, _)| *t).unwrap_or_default();
        e.max(a)
    }

    pub fn trier(&mut self) {
        self.evenements.sort_by(|a, b| a.debut.cmp(&b.debut).then(b.note.midi().cmp(&a.note.midi())));
        self.accords.sort_by_key(|a| a.0);
    }
}

#[derive(Clone, Debug)]
pub struct Morceau {
    pub titre: Option<String>,
    pub compositeur: Option<String>,
    /// Tempo de départ en noires par minute.
    pub tempo: f64,
    /// Changements de tempo (position, noires par minute), triés.
    pub tempos: Vec<(Temps, f64)>,
    /// Mesure de départ (4/4 = (4, 4)).
    pub mesure: (u32, u32),
    pub mesures: Vec<(Temps, (u32, u32))>,
    pub tonalite: Option<Gamme>,
    pub pistes: Vec<Piste>,
    /// Durée d'une mesure incomplète au début (levée).
    pub anacrouse: Temps,
    /// Longueur imposée (silences finaux compris) ; sinon la fin de la dernière note.
    pub longueur: Option<Temps>,
    /// Effets appliqués au mélange final.
    pub effets: Vec<super::synthe::effets::Reglage>,
    /// Points d'orgue : (début, durée) des notes tenues plus longtemps
    /// (le temps s'y écoule deux fois moins vite).
    pub points_orgue: Vec<(Temps, Temps)>,
}

/// Ralentissement sous un point d'orgue.
pub const POINT_ORGUE: f64 = 2.0;

impl Default for Morceau {
    fn default() -> Self {
        Morceau {
            titre: None,
            compositeur: None,
            tempo: 120.0,
            tempos: Vec::new(),
            mesure: (4, 4),
            mesures: Vec::new(),
            tonalite: None,
            pistes: Vec::new(),
            anacrouse: Temps::zero(),
            longueur: None,
            effets: Vec::new(),
            points_orgue: Vec::new(),
        }
    }
}

/// Durée d'une mesure en noires : 3/4 → 3, 6/8 → 3, 2/2 → 4.
pub fn duree_mesure(m: (u32, u32)) -> Temps {
    t(4 * m.0 as i64, m.1.max(1) as i64)
}

impl Morceau {
    pub fn fin(&self) -> Temps {
        let f = self.pistes.iter().map(|p| p.fin()).max().unwrap_or_default();
        match self.longueur {
            Some(l) => l.max(f),
            None => f,
        }
    }

    /// Tempo (noires par minute) à la position `p`.
    pub fn tempo_a(&self, p: Temps) -> f64 {
        let mut tempo = self.tempo;
        for (q, v) in &self.tempos {
            if *q <= p {
                tempo = *v;
            } else {
                break;
            }
        }
        tempo
    }

    /// Position en secondes d'un temps musical (tempo variable compris).
    pub fn secondes(&self, p: Temps) -> f64 {
        let mut s = 0.0;
        let mut pos = Temps::zero();
        let mut tempo = self.tempo;
        for (q, v) in &self.tempos {
            if *q >= p {
                break;
            }
            s += reel(*q - pos) * 60.0 / tempo;
            pos = *q;
            tempo = *v;
        }
        s += reel(p - pos) * 60.0 / tempo;
        // Points d'orgue : la partie déjà passée dure plus longtemps.
        for (debut, duree) in &self.points_orgue {
            if *debut < p {
                let fin = (*debut + *duree).min(p);
                s += reel(fin - *debut) * 60.0 / self.tempo_a(*debut) * (POINT_ORGUE - 1.0);
            }
        }
        s
    }

    /// Temps musical (en noires) d'une position en secondes (inverse de `secondes`).
    pub fn temps_de(&self, sec: f64) -> f64 {
        if sec <= 0.0 {
            return sec * self.tempo / 60.0;
        }
        // `secondes` est croissante : dichotomie.
        let (mut a, mut b) = (0.0f64, 1.0f64);
        while self.secondes(depuis_reel_fin(b)) < sec && b < 1e7 {
            b *= 2.0;
        }
        for _ in 0..60 {
            let m = (a + b) / 2.0;
            if self.secondes(depuis_reel_fin(m)) < sec {
                a = m;
            } else {
                b = m;
            }
        }
        (a + b) / 2.0
    }

    pub fn duree_secondes(&self) -> f64 {
        self.secondes(self.fin())
    }

    pub fn mesure_a(&self, p: Temps) -> (u32, u32) {
        let mut m = self.mesure;
        for (q, v) in &self.mesures {
            if *q <= p {
                m = *v;
            } else {
                break;
            }
        }
        m
    }

    /// Débuts des mesures jusqu'à `jusqua` (la levée compte comme mesure 0).
    pub fn barres(&self, jusqua: Temps) -> Vec<Temps> {
        let mut v = Vec::new();
        let mut p = self.anacrouse;
        if !self.anacrouse.is_zero() {
            v.push(Temps::zero());
        }
        loop {
            v.push(p);
            if p >= jusqua {
                break;
            }
            let d = duree_mesure(self.mesure_a(p));
            if d <= Temps::zero() {
                break;
            }
            p += d;
            if v.len() > 100_000 {
                break;
            }
        }
        v
    }

    pub fn nb_mesures(&self) -> usize {
        let fin = self.fin();
        let b = self.barres(fin);
        let mut n = b.iter().filter(|x| **x < fin).count();
        if !self.anacrouse.is_zero() && n > 0 {
            n -= 1;
        }
        n.max(if fin > Temps::zero() { 1 } else { 0 })
    }

    pub fn nb_notes(&self) -> usize {
        self.pistes.iter().map(|p| p.evenements.len()).sum()
    }

    /// Notes la plus grave et la plus aiguë (hors percussions).
    pub fn ambitus(&self) -> Option<(Hauteur, Hauteur)> {
        let notes = self.pistes.iter().filter(|p| !p.percussion()).flat_map(|p| p.evenements.iter().map(|e| e.note));
        let mut min: Option<Hauteur> = None;
        let mut max: Option<Hauteur> = None;
        for n in notes {
            if min.is_none_or(|m| n.midi_reel() < m.midi_reel()) {
                min = Some(n);
            }
            if max.is_none_or(|m| n.midi_reel() > m.midi_reel()) {
                max = Some(n);
            }
        }
        Some((min?, max?))
    }

    /// Décale tout de `d` (positif : plus tard).
    pub fn decaler(&mut self, d: Temps) {
        for p in &mut self.pistes {
            for e in &mut p.evenements {
                e.debut += d;
            }
            for a in &mut p.accords {
                a.0 += d;
            }
        }
        for x in &mut self.tempos {
            x.0 += d;
        }
        for x in &mut self.mesures {
            x.0 += d;
        }
        for x in &mut self.points_orgue {
            x.0 += d;
        }
        if let Some(l) = &mut self.longueur {
            *l += d;
        }
    }

    pub fn transposer(&self, i: &Intervalle) -> Morceau {
        let mut m = self.clone();
        for p in &mut m.pistes {
            if p.percussion() {
                continue;
            }
            for e in &mut p.evenements {
                e.note = i.appliquer(&e.note);
            }
            for a in &mut p.accords {
                a.1 = a.1.transposer(i);
            }
        }
        m.tonalite = m.tonalite.map(|g| g.transposer(i));
        m
    }

    /// Rétrograde : le morceau joué à l'envers.
    pub fn retrograde(&self) -> Morceau {
        let mut m = self.clone();
        let fin = self.fin();
        for p in &mut m.pistes {
            for e in &mut p.evenements {
                e.debut = fin - e.fin();
            }
            for a in &mut p.accords {
                a.0 = fin - a.0;
            }
            // Un symbole d'accord vaut jusqu'au suivant : on décale d'un cran.
            p.trier();
        }
        m.tempos.clear();
        m.points_orgue = self.points_orgue.iter().map(|(d, l)| (fin - *d - *l, *l)).collect();
        m
    }

    /// Miroir (renversement mélodique) autour d'une note.
    pub fn miroir(&self, axe: &Hauteur) -> Morceau {
        let mut m = self.clone();
        let axe = axe.placee();
        for p in &mut m.pistes {
            if p.percussion() {
                continue;
            }
            for e in &mut p.evenements {
                let i = Intervalle::entre(&axe, &e.note.placee());
                e.note = i.oppose().appliquer(&axe);
            }
            p.accords.clear();
        }
        m
    }

    /// Augmentation (k > 1) ou diminution (k < 1) des valeurs rythmiques.
    pub fn etirer(&self, k: Temps) -> Morceau {
        let mut m = self.clone();
        for p in &mut m.pistes {
            for e in &mut p.evenements {
                e.debut *= k;
                e.duree *= k;
            }
            for a in &mut p.accords {
                a.0 *= k;
            }
        }
        for x in &mut m.tempos {
            x.0 *= k;
        }
        for x in &mut m.mesures {
            x.0 *= k;
        }
        for x in &mut m.points_orgue {
            x.0 *= k;
            x.1 *= k;
        }
        m.longueur = m.longueur.map(|l| l * k);
        m.anacrouse *= k;
        m
    }

    /// Ajoute `autre` après la fin (en suivant les noms des pistes).
    pub fn enchainer(&self, autre: &Morceau) -> Morceau {
        let mut m = self.clone();
        let d = self.fin();
        let mut b = autre.clone();
        b.decaler(d);
        for p in b.pistes {
            match m.pistes.iter_mut().find(|q| q.nom == p.nom) {
                Some(q) => {
                    q.evenements.extend(p.evenements);
                    q.accords.extend(p.accords);
                }
                None => m.pistes.push(p),
            }
        }
        if (b.tempo - m.tempo_a(d)).abs() > 1e-9 {
            m.tempos.push((d, b.tempo));
        }
        m.tempos.extend(b.tempos);
        if b.mesure != m.mesure_a(d) {
            m.mesures.push((d, b.mesure));
        }
        m.mesures.extend(b.mesures);
        m.points_orgue.extend(b.points_orgue);
        m.longueur = Some(d + autre.fin());
        m
    }

    pub fn repeter(&self, n: usize) -> Morceau {
        let mut m = self.clone();
        for _ in 1..n.max(1) {
            m = m.enchainer(self);
        }
        if n == 0 {
            m.pistes.iter_mut().for_each(|p| p.evenements.clear());
            m.longueur = Some(Temps::zero());
        }
        m
    }

    /// Joue `autre` en même temps (ses pistes s'ajoutent).
    pub fn superposer(&self, autre: &Morceau) -> Morceau {
        let mut m = self.clone();
        for p in &autre.pistes {
            let mut p = p.clone();
            if m.pistes.iter().any(|q| q.nom == p.nom) {
                let mut k = 2;
                while m.pistes.iter().any(|q| q.nom == format!("{} {k}", p.nom)) {
                    k += 1;
                }
                p.nom = format!("{} {k}", p.nom);
            }
            m.pistes.push(p);
        }
        m.longueur = match (self.longueur, autre.longueur) {
            (None, None) => None,
            _ => Some(self.fin().max(autre.fin())),
        };
        if m.tonalite.is_none() {
            m.tonalite = autre.tonalite.clone();
        }
        m
    }

    /// Mesures `de` à `a` (numérotées à partir de 1, incluses).
    pub fn extraire(&self, de: usize, a: usize) -> Morceau {
        let fin = self.fin();
        let barres = self.barres(fin + duree_mesure(self.mesure_a(fin)) * t_entier(a as i64 + 2));
        let premiere = if self.anacrouse.is_zero() { 0 } else { 1 };
        let debut = barres.get(premiere + de.saturating_sub(1)).copied().unwrap_or(fin);
        let finale = barres.get(premiere + a).copied().unwrap_or(fin);
        let mut m = self.clone();
        for p in &mut m.pistes {
            p.evenements.retain(|e| e.debut >= debut && e.debut < finale);
            for e in &mut p.evenements {
                e.debut -= debut;
                if e.fin() > finale - debut {
                    e.duree = finale - debut - e.debut;
                }
            }
            p.accords.retain(|x| x.0 >= debut && x.0 < finale);
            for x in &mut p.accords {
                x.0 -= debut;
            }
        }
        m.tempo = self.tempo_a(debut);
        m.tempos = self.tempos.iter().filter(|x| x.0 > debut && x.0 < finale).map(|x| (x.0 - debut, x.1)).collect();
        m.mesure = self.mesure_a(debut);
        m.mesures = self.mesures.iter().filter(|x| x.0 > debut && x.0 < finale).map(|x| (x.0 - debut, x.1)).collect();
        m.points_orgue = self.points_orgue.iter().filter(|x| x.0 >= debut && x.0 < finale).map(|x| (x.0 - debut, x.1)).collect();
        m.anacrouse = Temps::zero();
        m.longueur = Some(finale - debut);
        m
    }

    /// Aligne débuts et durées sur une grille (en noires).
    pub fn quantifier(&self, grille: Temps) -> Morceau {
        let mut m = self.clone();
        if grille <= Temps::zero() {
            return m;
        }
        let q = |x: Temps| (x / grille).round() * grille;
        for p in &mut m.pistes {
            for e in &mut p.evenements {
                let d = q(e.debut);
                let f = q(e.fin()).max(d + grille);
                e.debut = d;
                e.duree = f - d;
            }
            for a in &mut p.accords {
                a.0 = q(a.0);
            }
        }
        m
    }

    /// Toutes les notes (pistes non muettes), triées par début.
    pub fn evenements(&self) -> Vec<(usize, &Evenement)> {
        let mut v: Vec<(usize, &Evenement)> = self.pistes.iter().enumerate().flat_map(|(i, p)| p.evenements.iter().map(move |e| (i, e))).collect();
        v.sort_by_key(|a| a.1.debut);
        v
    }

    pub fn resume(&self) -> String {
        let s = self.duree_secondes();
        let duree = if s >= 60.0 { format!("{} min {:02} s", (s / 60.0) as u64, (s % 60.0).round() as u64) } else { format!("{} s", super::fmt_nombre((s * 10.0).round() / 10.0)) };
        let titre = self.titre.as_ref().map(|t| format!(" « {t} »")).unwrap_or_default();
        let np = self.pistes.len();
        let nm = self.nb_mesures();
        format!("morceau{titre} ({np} piste{}, {nm} mesure{}, {duree})", if np > 1 { "s" } else { "" }, if nm > 1 { "s" } else { "" })
    }
}

/// Notes MIDI (General MIDI) des percussions, par nom.
pub const PERCUSSIONS: &[(&[&str], i32)] = &[
    (&["gc", "grosse_caisse", "kick", "bd", "k"], 36),
    (&["gc2", "grosse_caisse_2", "kick2"], 35),
    (&["rs", "cercle", "rimshot", "side_stick", "baguette"], 37),
    (&["cc", "caisse_claire", "snare", "sd", "s"], 38),
    (&["cl", "clap", "claquement", "mains", "handclap"], 39),
    (&["cc2", "caisse_claire_2", "snare2"], 40),
    (&["tb", "tom_basse", "tom_grave_2", "floor_tom", "lt2"], 41),
    (&["ch", "charleston", "charleston_ferme", "hh", "hihat", "hat", "h"], 42),
    (&["t3", "tom_grave", "low_tom", "lt"], 45),
    (&["cp", "charleston_pied", "pedal_hihat", "ph"], 44),
    (&["co", "charleston_ouvert", "oh", "open_hihat"], 46),
    (&["t2", "tom_medium", "mid_tom", "mt"], 47),
    (&["t1", "tom_aigu", "high_tom", "ht"], 50),
    (&["cr", "crash", "cymbale", "cymbale_crash"], 49),
    (&["ri", "ride", "cymbale_ride"], 51),
    (&["chi", "chinoise", "china"], 52),
    (&["cl_ride", "cloche_ride", "ride_bell", "rb"], 53),
    (&["ta", "tambourin", "tambourine"], 54),
    (&["sp", "splash"], 55),
    (&["cb", "cloche", "cowbell", "cloche_vache"], 56),
    (&["cr2", "crash2"], 57),
    (&["vs", "vibraslap"], 58),
    (&["ri2", "ride2"], 59),
    (&["bg", "bongo_aigu", "bongo"], 60),
    (&["bg2", "bongo_grave"], 61),
    (&["cg", "conga_aigue", "conga"], 63),
    (&["cg2", "conga_grave"], 64),
    (&["cg3", "conga_etouffee", "mute_conga"], 62),
    (&["tl", "timbale_aigue", "timbale"], 65),
    (&["tl2", "timbale_grave"], 66),
    (&["ag", "agogo"], 67),
    (&["ca", "cabasa"], 69),
    (&["sh", "shaker", "maracas"], 70),
    (&["wh", "sifflet", "whistle"], 71),
    (&["gu", "guiro"], 73),
    (&["cv", "claves"], 75),
    (&["wb", "wood_block", "bloc"], 76),
    (&["wb2", "wood_block_grave"], 77),
    (&["tri", "triangle"], 81),
    (&["tri2", "triangle_etouffe"], 80),
];

pub fn percussion_par_nom(nom: &str) -> Option<i32> {
    let n = crate::jeu::couleur::normaliser_nom(nom);
    PERCUSSIONS.iter().find(|(noms, _)| noms.contains(&n.as_str())).map(|(_, k)| *k)
}

pub fn nom_percussion(midi: i32) -> &'static str {
    PERCUSSIONS.iter().find(|(_, k)| *k == midi).map(|(n, _)| n[0]).unwrap_or("percussion")
}

pub fn nom_long_percussion(midi: i32) -> &'static str {
    PERCUSSIONS.iter().find(|(_, k)| *k == midi).map(|(n, _)| n[1]).unwrap_or("percussion")
}
