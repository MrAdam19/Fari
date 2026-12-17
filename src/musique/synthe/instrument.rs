//! Instruments : un modèle de synthèse et ses réglages. Les 128
//! instruments General MIDI ont un nom français (« piano », « violon »,
//! « flute »…) et une synthèse adaptée à leur famille.

use std::sync::{Arc, OnceLock};

use super::dsp::{Adsr, Onde, TypeFiltre};
use super::effets::Reglage;
use super::echantillons::Banque;

#[derive(Clone, Debug)]
pub struct Osc {
    pub onde: Onde,
    /// Rapport de fréquence (2 = octave au-dessus).
    pub rapport: f32,
    /// Désaccord en cents.
    pub desaccord: f32,
    pub niveau: f32,
}

#[derive(Clone, Debug)]
pub struct FiltreP {
    pub type_: TypeFiltre,
    pub coupure: f32,
    pub resonance: f32,
    /// Ouverture par l'enveloppe du filtre, en octaves.
    pub env: f32,
    /// Suivi du clavier (1 : la coupure suit la note).
    pub suivi: f32,
}

/// Synthèse soustractive : oscillateurs → filtre → amplificateur.
#[derive(Clone, Debug)]
pub struct Patch {
    pub oscs: Vec<Osc>,
    pub unisson: u8,
    /// Écart total entre les voix à l'unisson (cents).
    pub etalement: f32,
    pub bruit: f32,
    pub filtre: Option<FiltreP>,
    pub amp: Adsr,
    pub env_filtre: Adsr,
    /// Vibrato : fréquence (Hz), profondeur (cents), délai (s).
    pub vibrato: [f32; 3],
    /// Trémolo : fréquence (Hz), profondeur (0–1).
    pub tremolo: [f32; 2],
    /// Souffle : bruit filtré autour de la note (vents).
    pub souffle: f32,
    /// Écart de hauteur à l'attaque (cents) et durée de son retour.
    pub hauteur_attaque: [f32; 2],
    /// Formants (voyelle chantée) : fréquence, gain.
    pub formants: Option<[[f32; 2]; 3]>,
    /// Effet de la force sur la brillance (0–1).
    pub force_brillance: f32,
}

impl Default for Patch {
    fn default() -> Self {
        Patch {
            oscs: vec![Osc { onde: Onde::Scie, rapport: 1.0, desaccord: 0.0, niveau: 1.0 }],
            unisson: 1,
            etalement: 0.0,
            bruit: 0.0,
            filtre: Some(FiltreP { type_: TypeFiltre::PasseBas, coupure: 2500.0, resonance: 0.1, env: 1.0, suivi: 0.5 }),
            amp: Adsr::new(0.01, 0.2, 0.7, 0.2),
            env_filtre: Adsr::new(0.01, 0.4, 0.3, 0.3),
            vibrato: [5.5, 0.0, 0.3],
            tremolo: [5.0, 0.0],
            souffle: 0.0,
            hauteur_attaque: [0.0, 0.05],
            formants: None,
            force_brillance: 0.5,
        }
    }
}

/// Corde pincée (Karplus-Strong étendu).
#[derive(Clone, Debug)]
pub struct Corde {
    pub brillance: f32,
    /// Durée de résonance (perte de 60 dB) d'un la 220 Hz.
    pub t60: f32,
    /// Point de pincement (0–0,5 de la longueur).
    pub position: f32,
    /// Résonance de la caisse (0–1).
    pub corps: f32,
    /// Durée d'extinction après le relâchement.
    pub relachement: f32,
    /// Saturation (guitare électrique).
    pub saturation: f32,
}

/// Piano : synthèse additive avec inharmonicité et double décroissance.
#[derive(Clone, Debug)]
pub struct Piano {
    pub brillance: f32,
    pub t60: f32,
    pub inharmonicite: f32,
    /// Désaccord entre les cordes d'une même note (cents) : honky-tonk.
    pub desaccord: f32,
    pub marteau: f32,
    /// Nombre maximal de partiels.
    pub partiels: usize,
}

/// Orgue : tirettes (16' 5⅓' 8' 4' 2⅔' 2' 1⅗' 1⅓' 1').
#[derive(Clone, Debug)]
pub struct Orgue {
    pub tirettes: [f32; 9],
    pub percussion: f32,
    pub leslie: f32,
    pub attaque: f32,
    pub relachement: f32,
    pub souffle: f32,
    pub clic: f32,
}

/// Modulation de fréquence (cloches, piano électrique, marimba…).
#[derive(Clone, Debug)]
pub struct Fm {
    pub rapport: f32,
    pub indice: f32,
    /// Durée de décroissance de l'indice (0 : constant).
    pub t60_indice: f32,
    pub rapport2: f32,
    pub indice2: f32,
    pub t60_indice2: f32,
    /// Décroissance du son (0 : son tenu, selon `amp`).
    pub t60: f32,
    pub amp: Adsr,
    pub tremolo: [f32; 2],
    /// Rapport de la porteuse (1 = la note).
    pub porteuse: f32,
}

#[derive(Clone, Debug)]
pub enum Modele {
    Synthe(Patch),
    Corde(Corde),
    Piano(Piano),
    Orgue(Orgue),
    Fm(Fm),
    Batterie,
    Echantillons(Arc<Banque>),
}

#[derive(Clone, Debug)]
pub struct Instrument {
    pub nom: String,
    /// Programme General MIDI (0–127), pour les fichiers MIDI.
    pub programme: u8,
    pub percussion: bool,
    pub modele: Modele,
    pub gain: f32,
    /// Volume demandé par l'utilisateur (1 = normal) : le niveau automatique
    /// ne le compense pas.
    pub volume: f32,
    /// Effets propres à l'instrument (saturation, réverbération…).
    pub effets: Vec<Reglage>,
    /// Étalement stéréo selon la hauteur (piano : graves à gauche).
    pub etalement: f32,
    /// Hauteur jouée décalée (en demi-tons) : instruments transpositeurs.
    pub octave: i32,
}

impl Instrument {
    pub fn modele_nom(&self) -> &'static str {
        match self.modele {
            Modele::Synthe(_) => "synthe",
            Modele::Corde(_) => "corde",
            Modele::Piano(_) => "piano",
            Modele::Orgue(_) => "orgue",
            Modele::Fm(_) => "fm",
            Modele::Batterie => "batterie",
            Modele::Echantillons(_) => "echantillons",
        }
    }
}

// ─── Constructeurs abrégés ───────────────────────────────────────────────

fn osc(onde: Onde, rapport: f32, desaccord: f32, niveau: f32) -> Osc {
    Osc { onde, rapport, desaccord, niveau }
}

fn pb(coupure: f32, resonance: f32, env: f32, suivi: f32) -> Option<FiltreP> {
    Some(FiltreP { type_: TypeFiltre::PasseBas, coupure, resonance, env, suivi })
}

fn corde(brillance: f32, t60: f32, position: f32, corps: f32) -> Modele {
    Modele::Corde(Corde { brillance, t60, position, corps, relachement: 0.12, saturation: 0.0 })
}

fn fm(rapport: f32, indice: f32, t60_indice: f32, t60: f32) -> Fm {
    Fm { rapport, indice, t60_indice, rapport2: 0.0, indice2: 0.0, t60_indice2: 0.0, t60, amp: Adsr::new(0.002, 0.0, 1.0, 0.3), tremolo: [0.0, 0.0], porteuse: 1.0 }
}

fn orgue(tirettes: [f32; 9], percussion: f32, leslie: f32) -> Orgue {
    Orgue { tirettes, percussion, leslie, attaque: 0.005, relachement: 0.04, souffle: 0.0, clic: 0.5 }
}

/// Voyelles chantées : formants (fréquence, gain).
const VOYELLE_A: [[f32; 2]; 3] = [[800.0, 1.0], [1150.0, 0.5], [2900.0, 0.25]];
const VOYELLE_O: [[f32; 2]; 3] = [[450.0, 1.0], [800.0, 0.35], [2830.0, 0.1]];
const VOYELLE_OU: [[f32; 2]; 3] = [[325.0, 1.0], [700.0, 0.25], [2530.0, 0.08]];

fn cordes_frottees(attaque: f32, coupure: f32, vibrato: f32) -> Patch {
    Patch {
        oscs: vec![osc(Onde::Scie, 1.0, 0.0, 1.0), osc(Onde::Scie, 1.0, 7.0, 0.6)],
        filtre: pb(coupure, 0.15, 0.6, 0.6),
        amp: Adsr::new(attaque, 0.3, 0.85, 0.35),
        env_filtre: Adsr::new(attaque * 1.5, 0.5, 0.6, 0.4),
        vibrato: [5.6, vibrato, 0.25],
        souffle: 0.04,
        force_brillance: 0.7,
        ..Patch::default()
    }
}

fn cuivre(coupure: f32, attaque: f32, onde: Onde) -> Patch {
    Patch {
        oscs: vec![osc(onde, 1.0, 0.0, 1.0), osc(Onde::Scie, 1.0, 4.0, 0.4)],
        filtre: pb(coupure, 0.2, 1.6, 0.8),
        amp: Adsr::new(attaque, 0.15, 0.85, 0.15),
        env_filtre: Adsr::new(attaque * 1.8, 0.35, 0.55, 0.2),
        vibrato: [5.0, 9.0, 0.4],
        hauteur_attaque: [-30.0, 0.04],
        souffle: 0.03,
        force_brillance: 0.9,
        ..Patch::default()
    }
}

fn anche(onde: Onde, coupure: f32, souffle: f32) -> Patch {
    Patch {
        oscs: vec![osc(onde, 1.0, 0.0, 1.0)],
        filtre: pb(coupure, 0.25, 0.8, 0.7),
        amp: Adsr::new(0.03, 0.1, 0.9, 0.12),
        env_filtre: Adsr::new(0.04, 0.3, 0.6, 0.15),
        vibrato: [5.2, 12.0, 0.35],
        souffle,
        force_brillance: 0.8,
        ..Patch::default()
    }
}

fn flute(onde: Onde, souffle: f32, vibrato: f32) -> Patch {
    Patch {
        oscs: vec![osc(onde, 1.0, 0.0, 1.0), osc(Onde::Sinus, 2.0, 0.0, 0.12)],
        filtre: pb(3500.0, 0.0, 0.3, 0.6),
        amp: Adsr::new(0.05, 0.1, 0.9, 0.12),
        env_filtre: Adsr::new(0.05, 0.2, 0.8, 0.2),
        vibrato: [5.0, vibrato, 0.3],
        souffle,
        hauteur_attaque: [-15.0, 0.05],
        force_brillance: 0.5,
        ..Patch::default()
    }
}

fn nappe(oscs: Vec<Osc>, attaque: f32, coupure: f32, unisson: u8) -> Patch {
    Patch {
        oscs,
        unisson,
        etalement: 18.0,
        filtre: pb(coupure, 0.2, 0.8, 0.4),
        amp: Adsr::new(attaque, 0.8, 0.8, 1.2),
        env_filtre: Adsr::new(attaque * 1.5, 1.5, 0.5, 1.2),
        vibrato: [4.5, 3.0, 0.6],
        force_brillance: 0.3,
        ..Patch::default()
    }
}

fn lead(oscs: Vec<Osc>, coupure: f32, resonance: f32) -> Patch {
    Patch {
        oscs,
        filtre: pb(coupure, resonance, 1.2, 0.7),
        amp: Adsr::new(0.005, 0.2, 0.8, 0.15),
        env_filtre: Adsr::new(0.005, 0.3, 0.5, 0.2),
        vibrato: [5.5, 8.0, 0.35],
        force_brillance: 0.6,
        ..Patch::default()
    }
}

fn reverb(quantite: f64) -> Reglage {
    Reglage::new("reverb", &[("melange", quantite), ("taille", 0.75)])
}

/// Nom français (et autres noms) des 128 programmes General MIDI.
pub const NOMS_GM: [&[&str]; 128] = [
    &["piano", "piano_acoustique", "grand_piano", "acoustic_grand_piano"],
    &["piano_brillant", "bright_piano"],
    &["piano_electroacoustique", "electric_grand_piano"],
    &["piano_bastringue", "honky_tonk", "honkytonk"],
    &["piano_electrique", "rhodes", "electric_piano", "piano_electrique_1"],
    &["piano_electrique_2", "dx7", "electric_piano_2"],
    &["clavecin", "harpsichord"],
    &["clavinet", "clavi"],
    &["celesta"],
    &["glockenspiel", "carillon"],
    &["boite_a_musique", "music_box"],
    &["vibraphone", "vibes"],
    &["marimba"],
    &["xylophone"],
    &["cloches_tubulaires", "cloches", "tubular_bells"],
    &["tympanon", "dulcimer"],
    &["orgue", "orgue_hammond", "drawbar_organ", "orgue_a_tirettes"],
    &["orgue_percussif", "percussive_organ"],
    &["orgue_rock", "rock_organ"],
    &["orgue_eglise", "orgue_d_eglise", "grand_orgue", "church_organ"],
    &["harmonium", "orgue_a_anches", "reed_organ"],
    &["accordeon", "accordion"],
    &["harmonica"],
    &["bandoneon", "tango_accordion"],
    &["guitare", "guitare_classique", "guitare_nylon", "nylon_guitar"],
    &["guitare_folk", "guitare_acier", "steel_guitar"],
    &["guitare_jazz", "jazz_guitar"],
    &["guitare_electrique", "guitare_claire", "clean_guitar"],
    &["guitare_etouffee", "muted_guitar"],
    &["guitare_saturee", "overdrive_guitar"],
    &["guitare_distorsion", "distortion_guitar"],
    &["harmoniques_guitare", "guitar_harmonics"],
    &["contrebasse_jazz", "basse_acoustique", "acoustic_bass"],
    &["basse", "basse_doigts", "basse_electrique", "electric_bass", "fingered_bass"],
    &["basse_mediator", "picked_bass"],
    &["basse_fretless", "fretless"],
    &["basse_slap", "slap_bass", "slap"],
    &["basse_slap_2", "slap_bass_2"],
    &["basse_synthe", "synth_bass"],
    &["basse_synthe_2", "synth_bass_2"],
    &["violon", "violin"],
    &["alto", "viola"],
    &["violoncelle", "cello"],
    &["contrebasse", "contrabass"],
    &["cordes_tremolo", "tremolo_strings"],
    &["pizzicato", "cordes_pizzicato", "pizzicato_strings"],
    &["harpe", "harp"],
    &["timbales", "timpani"],
    &["cordes", "ensemble_cordes", "orchestre_cordes", "strings", "string_ensemble"],
    &["cordes_lentes", "string_ensemble_2"],
    &["cordes_synthe", "synth_strings"],
    &["cordes_synthe_2", "synth_strings_2"],
    &["choeur", "choeur_aah", "voix", "choir", "choir_aahs"],
    &["voix_oh", "voix_ooh", "voice_oohs"],
    &["voix_synthe", "synth_voice"],
    &["coup_orchestre", "orchestra_hit"],
    &["trompette", "trumpet"],
    &["trombone"],
    &["tuba"],
    &["trompette_bouchee", "muted_trumpet", "sourdine"],
    &["cor", "cor_d_harmonie", "french_horn", "horn"],
    &["cuivres", "section_cuivres", "brass", "brass_section"],
    &["cuivres_synthe", "synth_brass"],
    &["cuivres_synthe_2", "synth_brass_2"],
    &["saxophone_soprano", "sax_soprano", "soprano_sax"],
    &["saxophone", "saxophone_alto", "sax", "sax_alto", "alto_sax"],
    &["saxophone_tenor", "sax_tenor", "tenor_sax"],
    &["saxophone_baryton", "sax_baryton", "baritone_sax"],
    &["hautbois", "oboe"],
    &["cor_anglais", "english_horn"],
    &["basson", "bassoon"],
    &["clarinette", "clarinet"],
    &["piccolo"],
    &["flute", "flute_traversiere"],
    &["flute_a_bec", "recorder"],
    &["flute_de_pan", "pan_flute"],
    &["bouteille", "blown_bottle"],
    &["shakuhachi"],
    &["sifflement", "whistle"],
    &["ocarina"],
    &["synthe_carre", "lead_carre", "square_lead", "chiptune"],
    &["synthe_scie", "lead_scie", "saw_lead", "synthe"],
    &["calliope", "calliope_lead"],
    &["chiff", "chiff_lead"],
    &["charang", "charang_lead"],
    &["synthe_voix", "voice_lead"],
    &["synthe_quintes", "fifths_lead"],
    &["synthe_basse_lead", "bass_lead"],
    &["nappe_new_age", "new_age_pad", "nappe_fantaisie"],
    &["nappe", "nappe_chaude", "warm_pad", "pad"],
    &["polysynthe", "polysynth"],
    &["nappe_choeur", "choir_pad"],
    &["nappe_archet", "bowed_pad"],
    &["nappe_metallique", "metallic_pad"],
    &["nappe_halo", "halo_pad"],
    &["nappe_balayage", "sweep_pad"],
    &["pluie", "rain"],
    &["bande_son", "soundtrack"],
    &["cristal", "crystal"],
    &["atmosphere"],
    &["brillance", "brightness"],
    &["gobelins", "goblins"],
    &["echos", "echoes"],
    &["science_fiction", "sci_fi"],
    &["sitar"],
    &["banjo"],
    &["shamisen"],
    &["koto"],
    &["kalimba", "sanza"],
    &["cornemuse", "bagpipe"],
    &["violon_folk", "fiddle"],
    &["shehnai", "shanai"],
    &["clochette", "tinkle_bell"],
    &["agogo_melodique", "agogo"],
    &["steel_drum", "steel_drums", "pan_caraibe"],
    &["bloc_de_bois", "woodblock"],
    &["taiko"],
    &["tom_melodique", "melodic_tom"],
    &["tom_synthe", "synth_drum"],
    &["cymbale_inversee", "reverse_cymbal"],
    &["bruit_de_frette", "guitar_fret_noise"],
    &["respiration", "breath_noise"],
    &["vagues", "bord_de_mer", "seashore"],
    &["oiseau", "bird_tweet"],
    &["telephone", "sonnerie"],
    &["helicoptere", "helicopter"],
    &["applaudissements", "applause"],
    &["coup_de_feu", "gunshot"],
];

/// Modèle de synthèse d'un programme General MIDI.
fn modele_gm(p: u8) -> (Modele, f32, Vec<Reglage>, f32) {
    use Onde::*;
    let s = |x: Patch| Modele::Synthe(x);
    let (m, gain, effets, etalement): (Modele, f32, Vec<Reglage>, f32) = match p {
        0 => (Modele::Piano(Piano { brillance: 0.55, t60: 1.0, inharmonicite: 1.0, desaccord: 0.0, marteau: 0.5, partiels: 22 }), 1.0, vec![reverb(0.12)], 0.6),
        1 => (Modele::Piano(Piano { brillance: 0.8, t60: 0.85, inharmonicite: 1.0, desaccord: 0.0, marteau: 0.7, partiels: 24 }), 1.0, vec![reverb(0.1)], 0.6),
        2 => (Modele::Piano(Piano { brillance: 0.7, t60: 0.7, inharmonicite: 0.6, desaccord: 0.3, marteau: 0.4, partiels: 18 }), 1.0, vec![Reglage::new("chorus", &[("melange", 0.25)])], 0.4),
        3 => (Modele::Piano(Piano { brillance: 0.7, t60: 0.8, inharmonicite: 1.0, desaccord: 9.0, marteau: 0.6, partiels: 20 }), 1.0, vec![], 0.5),
        4 => {
            let mut f = fm(1.0, 1.6, 0.9, 2.6);
            f.rapport2 = 14.0;
            f.indice2 = 1.4;
            f.t60_indice2 = 0.12;
            f.tremolo = [4.5, 0.18];
            (Modele::Fm(f), 1.0, vec![Reglage::new("chorus", &[("melange", 0.2)])], 0.5)
        }
        5 => {
            let mut f = fm(1.0, 2.2, 0.6, 2.0);
            f.rapport2 = 7.0;
            f.indice2 = 1.8;
            f.t60_indice2 = 0.08;
            (Modele::Fm(f), 1.0, vec![Reglage::new("chorus", &[("melange", 0.35)])], 0.5)
        }
        6 => (Modele::Corde(Corde { brillance: 0.95, t60: 1.6, position: 0.09, corps: 0.5, relachement: 0.06, saturation: 0.0 }), 0.9, vec![reverb(0.15)], 0.4),
        7 => (Modele::Corde(Corde { brillance: 1.0, t60: 0.7, position: 0.06, corps: 0.0, relachement: 0.03, saturation: 0.15 }), 0.9, vec![], 0.0),
        8 => (Modele::Fm(fm(4.0, 1.2, 0.3, 1.8)), 0.8, vec![reverb(0.2)], 0.0),
        9 => (Modele::Fm(Fm { porteuse: 1.0, ..fm(3.5, 1.0, 0.2, 2.2) }), 0.7, vec![reverb(0.2)], 0.0),
        10 => (Modele::Fm(fm(5.0, 1.4, 0.25, 1.4)), 0.7, vec![reverb(0.25)], 0.0),
        11 => (Modele::Fm(Fm { tremolo: [5.5, 0.35], ..fm(4.0, 0.9, 0.4, 3.5) }), 0.8, vec![reverb(0.2)], 0.0),
        12 => (Modele::Fm(fm(4.0, 2.2, 0.08, 0.6)), 1.0, vec![reverb(0.12)], 0.0),
        13 => (Modele::Fm(fm(3.0, 2.5, 0.05, 0.4)), 0.9, vec![reverb(0.12)], 0.0),
        14 => (Modele::Fm(Fm { rapport2: 2.76, indice2: 1.2, t60_indice2: 2.0, ..fm(3.5, 2.5, 1.5, 5.0) }), 0.7, vec![reverb(0.25)], 0.0),
        15 => (corde(0.85, 2.0, 0.1, 0.2), 0.8, vec![reverb(0.15)], 0.0),
        16 => (Modele::Orgue(orgue([8.0, 8.0, 8.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0], 0.0, 0.6)), 0.6, vec![reverb(0.1)], 0.0),
        17 => (Modele::Orgue(orgue([8.0, 0.0, 8.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0], 0.8, 0.5)), 0.65, vec![reverb(0.1)], 0.0),
        18 => (Modele::Orgue(orgue([8.0, 8.0, 8.0, 8.0, 0.0, 0.0, 0.0, 0.0, 8.0], 0.0, 1.0)), 0.5, vec![Reglage::new("saturation", &[("gain", 2.0), ("melange", 0.5)])], 0.0),
        19 => (
            Modele::Orgue(Orgue { tirettes: [6.0, 0.0, 8.0, 7.0, 4.0, 6.0, 0.0, 3.0, 5.0], percussion: 0.0, leslie: 0.0, attaque: 0.06, relachement: 0.25, souffle: 0.08, clic: 0.0 }),
            0.5,
            vec![Reglage::new("reverb", &[("melange", 0.45), ("taille", 0.95)])],
            0.3,
        ),
        20 => (s(anche(Impulsion(0.2), 2200.0, 0.03)), 0.6, vec![reverb(0.1)], 0.0),
        21 | 23 => (
            s(Patch {
                oscs: vec![osc(Scie, 1.0, 0.0, 0.8), osc(Impulsion(0.3), 1.0, 12.0, 0.7), osc(Scie, 2.0, -8.0, 0.25)],
                filtre: pb(3000.0, 0.2, 0.5, 0.6),
                amp: Adsr::new(0.03, 0.1, 0.9, 0.1),
                vibrato: [5.0, 0.0, 0.0],
                tremolo: [6.0, if p == 21 { 0.08 } else { 0.0 }],
                ..Patch::default()
            }),
            0.5,
            vec![],
            0.0,
        ),
        22 => (s(Patch { vibrato: [5.5, 18.0, 0.25], ..anche(Impulsion(0.15), 2500.0, 0.08) }), 0.55, vec![], 0.0),
        24 => (corde(0.45, 3.0, 0.18, 0.7), 1.0, vec![reverb(0.12)], 0.0),
        25 => (corde(0.75, 4.0, 0.12, 0.6), 0.95, vec![reverb(0.12)], 0.0),
        26 => (corde(0.4, 2.5, 0.22, 0.2), 1.0, vec![reverb(0.08)], 0.0),
        27 => (corde(0.7, 4.0, 0.15, 0.0), 0.9, vec![Reglage::new("chorus", &[("melange", 0.2)]), reverb(0.1)], 0.0),
        28 => (Modele::Corde(Corde { brillance: 0.5, t60: 0.25, position: 0.12, corps: 0.0, relachement: 0.03, saturation: 0.0 }), 1.0, vec![], 0.0),
        29 => (
            Modele::Corde(Corde { brillance: 0.75, t60: 6.0, position: 0.15, corps: 0.0, relachement: 0.08, saturation: 0.0 }),
            0.7,
            vec![Reglage::new("saturation", &[("gain", 6.0), ("tonalite", 3500.0)]), reverb(0.1)],
            0.0,
        ),
        30 => (
            Modele::Corde(Corde { brillance: 0.8, t60: 8.0, position: 0.15, corps: 0.0, relachement: 0.08, saturation: 0.0 }),
            0.6,
            vec![Reglage::new("saturation", &[("gain", 18.0), ("tonalite", 3000.0)]), reverb(0.1)],
            0.0,
        ),
        31 => (Modele::Fm(fm(2.0, 0.3, 0.5, 2.0)), 0.6, vec![reverb(0.2)], 0.0),
        32 => (corde(0.25, 1.6, 0.2, 0.5), 1.4, vec![], 0.0),
        33 => (corde(0.35, 2.2, 0.18, 0.0), 1.4, vec![], 0.0),
        34 => (corde(0.6, 2.0, 0.08, 0.0), 1.3, vec![], 0.0),
        35 => (s(Patch { oscs: vec![osc(Triangle, 1.0, 0.0, 1.0), osc(Sinus, 2.0, 0.0, 0.2)], filtre: pb(900.0, 0.3, 0.8, 0.5), amp: Adsr::new(0.02, 0.4, 0.7, 0.15), hauteur_attaque: [-20.0, 0.06], ..Patch::default() }), 1.3, vec![], 0.0),
        36 | 37 => (Modele::Corde(Corde { brillance: 0.95, t60: 1.2, position: 0.05, corps: 0.0, relachement: 0.05, saturation: 0.1 }), 1.2, vec![], 0.0),
        38 => (s(Patch { oscs: vec![osc(Scie, 1.0, 0.0, 1.0), osc(Carre, 0.5, 0.0, 0.5)], filtre: pb(300.0, 0.55, 3.5, 0.3), amp: Adsr::new(0.003, 0.3, 0.6, 0.08), env_filtre: Adsr::new(0.002, 0.2, 0.0, 0.1), force_brillance: 0.8, ..Patch::default() }), 1.0, vec![], 0.0),
        39 => (s(Patch { oscs: vec![osc(Scie, 1.0, 0.0, 1.0), osc(Scie, 1.0, 10.0, 0.8)], filtre: pb(500.0, 0.4, 2.5, 0.3), amp: Adsr::new(0.003, 0.4, 0.7, 0.1), env_filtre: Adsr::new(0.002, 0.35, 0.2, 0.1), ..Patch::default() }), 0.9, vec![], 0.0),
        40 | 110 => (s(cordes_frottees(0.08, 3200.0, 14.0)), 0.7, vec![reverb(0.2)], 0.0),
        41 => (s(cordes_frottees(0.09, 2600.0, 12.0)), 0.7, vec![reverb(0.2)], 0.0),
        42 => (s(cordes_frottees(0.1, 1800.0, 11.0)), 0.75, vec![reverb(0.2)], 0.0),
        43 => (s(cordes_frottees(0.12, 1100.0, 8.0)), 0.85, vec![reverb(0.2)], 0.0),
        44 => (s(Patch { tremolo: [12.0, 0.55], ..cordes_frottees(0.05, 2800.0, 4.0) }), 0.7, vec![reverb(0.25)], 0.0),
        45 => (corde(0.5, 0.5, 0.25, 0.6), 1.0, vec![reverb(0.25)], 0.0),
        46 => (corde(0.6, 5.0, 0.25, 0.4), 0.9, vec![reverb(0.3)], 0.0),
        47 => (
            s(Patch { oscs: vec![osc(Sinus, 1.0, 0.0, 1.0), osc(Sinus, 1.5, 0.0, 0.3), osc(Sinus, 2.0, 0.0, 0.25)], bruit: 0.15, filtre: pb(900.0, 0.1, 1.5, 0.5), amp: Adsr::new(0.002, 1.2, 0.0, 0.8), env_filtre: Adsr::new(0.001, 0.15, 0.0, 0.3), hauteur_attaque: [40.0, 0.08], ..Patch::default() }),
            1.0,
            vec![reverb(0.3)],
            0.0,
        ),
        48 => (s(Patch { unisson: 3, etalement: 14.0, ..cordes_frottees(0.15, 2600.0, 6.0) }), 0.6, vec![reverb(0.35)], 0.5),
        49 => (s(Patch { unisson: 3, etalement: 12.0, ..cordes_frottees(0.45, 2000.0, 5.0) }), 0.6, vec![reverb(0.4)], 0.5),
        50 | 51 => (s(nappe(vec![osc(Scie, 1.0, 0.0, 1.0), osc(Scie, 1.0, 9.0, 0.8)], if p == 50 { 0.2 } else { 0.5 }, 2200.0, 3)), 0.5, vec![Reglage::new("chorus", &[("melange", 0.3)]), reverb(0.3)], 0.5),
        52 | 53 | 54 | 85 | 91 => {
            let f = match p { 53 => VOYELLE_OU, 52 | 91 => VOYELLE_A, _ => VOYELLE_O };
            (
                s(Patch {
                    oscs: vec![osc(Scie, 1.0, 0.0, 1.0), osc(Impulsion(0.4), 1.0, 6.0, 0.5)],
                    unisson: 3,
                    etalement: 16.0,
                    filtre: pb(4000.0, 0.0, 0.2, 0.5),
                    amp: Adsr::new(if p == 91 { 0.6 } else { 0.2 }, 0.3, 0.9, 0.5),
                    vibrato: [5.2, 15.0, 0.35],
                    formants: Some(f),
                    souffle: 0.05,
                    ..Patch::default()
                }),
                1.1,
                vec![reverb(0.4)],
                0.4,
            )
        }
        55 => (s(Patch { oscs: vec![osc(Scie, 1.0, 0.0, 1.0), osc(Scie, 1.5, 0.0, 0.7), osc(Scie, 2.0, 0.0, 0.6)], unisson: 2, etalement: 15.0, bruit: 0.2, filtre: pb(6000.0, 0.1, 1.0, 0.0), amp: Adsr::new(0.002, 0.25, 0.0, 0.3), env_filtre: Adsr::new(0.001, 0.2, 0.0, 0.2), ..Patch::default() }), 0.5, vec![reverb(0.3)], 0.0),
        56 => (s(cuivre(2200.0, 0.025, Scie)), 0.6, vec![reverb(0.12)], 0.0),
        57 => (s(cuivre(1400.0, 0.04, Scie)), 0.65, vec![reverb(0.12)], 0.0),
        58 => (s(cuivre(700.0, 0.05, Scie)), 0.8, vec![reverb(0.12)], 0.0),
        59 => (s(Patch { filtre: Some(FiltreP { type_: TypeFiltre::PasseBande, coupure: 1500.0, resonance: 0.4, env: 0.6, suivi: 0.8 }), ..cuivre(1500.0, 0.03, Impulsion(0.3)) }), 0.9, vec![reverb(0.12)], 0.0),
        60 => (s(Patch { vibrato: [5.0, 5.0, 0.5], ..cuivre(900.0, 0.06, Triangle) }), 0.8, vec![reverb(0.25)], 0.0),
        61 => (s(Patch { unisson: 3, etalement: 12.0, ..cuivre(2000.0, 0.03, Scie) }), 0.5, vec![reverb(0.2)], 0.4),
        62 | 63 => (s(Patch { unisson: 2, etalement: 14.0, vibrato: [5.0, 0.0, 0.0], ..cuivre(1600.0, 0.02, Scie) }), 0.55, vec![Reglage::new("chorus", &[("melange", 0.25)])], 0.3),
        64 => (s(anche(Impulsion(0.4), 3200.0, 0.06)), 0.65, vec![reverb(0.12)], 0.0),
        65 => (s(anche(Impulsion(0.35), 2600.0, 0.07)), 0.65, vec![reverb(0.12)], 0.0),
        66 => (s(anche(Impulsion(0.32), 1900.0, 0.08)), 0.7, vec![reverb(0.12)], 0.0),
        67 => (s(anche(Impulsion(0.3), 1300.0, 0.08)), 0.75, vec![reverb(0.12)], 0.0),
        68 => (s(Patch { filtre: Some(FiltreP { type_: TypeFiltre::PasseBande, coupure: 1300.0, resonance: 0.5, env: 0.4, suivi: 0.6 }), ..anche(Impulsion(0.2), 1500.0, 0.04) }), 1.1, vec![reverb(0.15)], 0.0),
        69 => (s(Patch { filtre: Some(FiltreP { type_: TypeFiltre::PasseBande, coupure: 900.0, resonance: 0.45, env: 0.4, suivi: 0.6 }), ..anche(Impulsion(0.2), 1000.0, 0.04) }), 1.1, vec![reverb(0.15)], 0.0),
        70 => (s(Patch { filtre: Some(FiltreP { type_: TypeFiltre::PasseBande, coupure: 500.0, resonance: 0.4, env: 0.4, suivi: 0.5 }), ..anche(Impulsion(0.25), 600.0, 0.05) }), 1.2, vec![reverb(0.15)], 0.0),
        71 => (s(anche(Carre, 1800.0, 0.05)), 0.6, vec![reverb(0.15)], 0.0),
        72 => (s(flute(Sinus, 0.06, 10.0)), 0.8, vec![reverb(0.2)], 0.0),
        73 => (s(flute(Triangle, 0.08, 12.0)), 0.8, vec![reverb(0.2)], 0.0),
        74 => (s(flute(Triangle, 0.05, 2.0)), 0.8, vec![reverb(0.15)], 0.0),
        75 => (s(flute(Sinus, 0.2, 8.0)), 0.8, vec![reverb(0.3)], 0.0),
        76 => (s(flute(Sinus, 0.3, 4.0)), 0.8, vec![reverb(0.3)], 0.0),
        77 => (s(Patch { hauteur_attaque: [-60.0, 0.12], ..flute(Sinus, 0.25, 16.0) }), 0.8, vec![reverb(0.3)], 0.0),
        78 => (s(flute(Sinus, 0.03, 18.0)), 0.7, vec![reverb(0.2)], 0.0),
        79 => (s(flute(Sinus, 0.07, 6.0)), 0.85, vec![reverb(0.2)], 0.0),
        80 => (s(lead(vec![osc(Carre, 1.0, 0.0, 1.0)], 5000.0, 0.1)), 0.45, vec![], 0.0),
        81 => (s(lead(vec![osc(Scie, 1.0, 0.0, 1.0), osc(Scie, 1.0, 8.0, 0.8)], 3500.0, 0.25)), 0.45, vec![], 0.0),
        82 => (s(flute(Sinus, 0.15, 20.0)), 0.7, vec![], 0.0),
        83 => (s(Patch { bruit: 0.2, ..lead(vec![osc(Impulsion(0.25), 1.0, 0.0, 1.0)], 3000.0, 0.2) }), 0.5, vec![], 0.0),
        84 => (s(lead(vec![osc(Scie, 1.0, 0.0, 1.0), osc(Carre, 1.0, 5.0, 0.6)], 2500.0, 0.3)), 0.35, vec![Reglage::new("saturation", &[("gain", 5.0)])], 0.0),
        86 => (s(lead(vec![osc(Scie, 1.0, 0.0, 1.0), osc(Scie, 1.5, 0.0, 0.8)], 3000.0, 0.2)), 0.4, vec![], 0.0),
        87 => (s(lead(vec![osc(Scie, 1.0, 0.0, 1.0), osc(Carre, 0.5, 0.0, 0.8)], 1800.0, 0.35)), 0.45, vec![], 0.0),
        88 => (s(nappe(vec![osc(Triangle, 1.0, 0.0, 1.0), osc(Sinus, 2.0, 0.0, 0.4), osc(Sinus, 3.0, 0.0, 0.2)], 0.4, 3000.0, 2)), 0.6, vec![Reglage::new("chorus", &[("melange", 0.35)]), reverb(0.45)], 0.5),
        89 => (s(nappe(vec![osc(Scie, 1.0, 0.0, 1.0), osc(Triangle, 1.0, 7.0, 0.8)], 0.5, 1400.0, 3)), 0.6, vec![Reglage::new("chorus", &[("melange", 0.3)]), reverb(0.4)], 0.5),
        90 => (s(nappe(vec![osc(Scie, 1.0, 0.0, 1.0), osc(Impulsion(0.3), 1.0, 10.0, 0.7)], 0.02, 2600.0, 2)), 0.5, vec![Reglage::new("chorus", &[("melange", 0.25)])], 0.4),
        92 => (s(nappe(vec![osc(Scie, 1.0, 0.0, 1.0)], 0.6, 1600.0, 3)), 0.55, vec![reverb(0.5)], 0.5),
        93 => (s(nappe(vec![osc(Impulsion(0.15), 1.0, 0.0, 1.0), osc(Scie, 2.01, 0.0, 0.4)], 0.3, 3500.0, 2)), 0.5, vec![Reglage::new("phaser", &[("melange", 0.5)]), reverb(0.4)], 0.5),
        94 => (s(nappe(vec![osc(Triangle, 1.0, 0.0, 1.0), osc(Sinus, 2.0, 0.0, 0.5)], 0.8, 2500.0, 3)), 0.6, vec![reverb(0.6)], 0.5),
        95 => (s(Patch { env_filtre: Adsr::new(2.5, 2.0, 0.6, 1.5), ..nappe(vec![osc(Scie, 1.0, 0.0, 1.0), osc(Scie, 1.0, 12.0, 1.0)], 0.4, 600.0, 3) }), 0.5, vec![reverb(0.5)], 0.5),
        96..=103 => {
            let base = match p {
                96 => nappe(vec![osc(Sinus, 1.0, 0.0, 1.0), osc(Sinus, 3.0, 0.0, 0.4)], 0.01, 4000.0, 1),
                97 => nappe(vec![osc(Scie, 1.0, 0.0, 1.0), osc(Sinus, 2.0, 0.0, 0.5)], 0.3, 2000.0, 3),
                98 => nappe(vec![osc(Sinus, 1.0, 0.0, 1.0), osc(Sinus, 4.0, 0.0, 0.5), osc(Sinus, 7.0, 0.0, 0.3)], 0.005, 8000.0, 1),
                99 => nappe(vec![osc(Triangle, 1.0, 0.0, 1.0), osc(Scie, 1.0, 10.0, 0.5)], 0.2, 2500.0, 2),
                100 => nappe(vec![osc(Scie, 1.0, 0.0, 1.0), osc(Scie, 2.0, 5.0, 0.7)], 0.1, 6000.0, 2),
                101 => nappe(vec![osc(Impulsion(0.2), 1.0, 0.0, 1.0)], 0.8, 900.0, 3),
                102 => nappe(vec![osc(Sinus, 1.0, 0.0, 1.0), osc(Triangle, 2.0, 0.0, 0.5)], 0.05, 3000.0, 1),
                _ => nappe(vec![osc(Scie, 1.0, 0.0, 1.0), osc(Carre, 1.5, 0.0, 0.6)], 0.4, 1200.0, 2),
            };
            (s(base), 0.5, vec![Reglage::new("echo", &[("temps", 0.375), ("retour", 0.45), ("melange", 0.3)]), reverb(0.5)], 0.4)
        }
        104 => (Modele::Corde(Corde { brillance: 1.0, t60: 3.0, position: 0.04, corps: 0.3, relachement: 0.2, saturation: 0.25 }), 0.8, vec![reverb(0.2)], 0.0),
        105 => (corde(0.95, 0.9, 0.08, 0.8), 0.9, vec![], 0.0),
        106 => (corde(0.9, 0.8, 0.06, 0.6), 0.9, vec![reverb(0.1)], 0.0),
        107 => (corde(0.8, 1.8, 0.1, 0.5), 0.9, vec![reverb(0.2)], 0.0),
        108 => (Modele::Fm(fm(4.2, 1.8, 0.1, 0.9)), 1.0, vec![reverb(0.2)], 0.0),
        109 => (s(Patch { oscs: vec![osc(Scie, 1.0, 0.0, 1.0), osc(Impulsion(0.3), 0.5, 0.0, 0.5)], filtre: pb(2500.0, 0.3, 0.3, 0.7), amp: Adsr::new(0.04, 0.1, 0.95, 0.08), souffle: 0.05, ..Patch::default() }), 0.45, vec![reverb(0.2)], 0.0),
        111 => (s(anche(Impulsion(0.2), 2800.0, 0.08)), 0.6, vec![reverb(0.15)], 0.0),
        112 => (Modele::Fm(fm(5.6, 1.5, 0.3, 2.5)), 0.6, vec![reverb(0.3)], 0.0),
        113 => (Modele::Fm(fm(2.7, 2.0, 0.08, 0.5)), 0.8, vec![], 0.0),
        114 => (Modele::Fm(fm(2.0, 1.5, 0.15, 1.2)), 0.8, vec![reverb(0.15)], 0.0),
        115 => (Modele::Fm(fm(2.4, 1.6, 0.02, 0.15)), 1.0, vec![], 0.0),
        116..=118 => (
            s(Patch { oscs: vec![osc(Sinus, 1.0, 0.0, 1.0)], bruit: if p == 116 { 0.4 } else { 0.15 }, filtre: pb(1500.0, 0.1, 1.0, 0.5), amp: Adsr::new(0.001, 0.6, 0.0, 0.4), env_filtre: Adsr::new(0.001, 0.1, 0.0, 0.1), hauteur_attaque: [if p == 118 { 1200.0 } else { 300.0 }, 0.12], ..Patch::default() }),
            1.0,
            vec![reverb(0.2)],
            0.0,
        ),
        119 => (s(Patch { oscs: vec![osc(Bruit, 1.0, 0.0, 1.0)], filtre: Some(FiltreP { type_: TypeFiltre::PasseHaut, coupure: 3000.0, resonance: 0.2, env: 0.0, suivi: 0.0 }), amp: Adsr::new(1.5, 0.05, 0.0, 0.05), ..Patch::default() }), 0.4, vec![reverb(0.3)], 0.0),
        120 => (s(Patch { oscs: vec![osc(Bruit, 1.0, 0.0, 1.0)], filtre: Some(FiltreP { type_: TypeFiltre::PasseBande, coupure: 2500.0, resonance: 0.5, env: 1.0, suivi: 0.3 }), amp: Adsr::new(0.005, 0.15, 0.0, 0.05), ..Patch::default() }), 0.7, vec![], 0.0),
        121 => (s(Patch { oscs: vec![osc(Bruit, 1.0, 0.0, 1.0)], filtre: Some(FiltreP { type_: TypeFiltre::PasseBande, coupure: 1200.0, resonance: 0.3, env: 0.5, suivi: 0.5 }), amp: Adsr::new(0.2, 0.3, 0.6, 0.4), ..Patch::default() }), 0.7, vec![], 0.0),
        122 => (s(Patch { oscs: vec![osc(Bruit, 1.0, 0.0, 1.0)], filtre: pb(900.0, 0.1, 2.0, 0.0), amp: Adsr::new(1.2, 1.0, 0.7, 1.8), env_filtre: Adsr::new(1.5, 1.5, 0.3, 1.5), tremolo: [0.15, 0.5], ..Patch::default() }), 0.6, vec![reverb(0.3)], 0.0),
        123 => (s(Patch { oscs: vec![osc(Sinus, 1.0, 0.0, 1.0)], filtre: None, amp: Adsr::new(0.005, 0.08, 0.3, 0.05), vibrato: [18.0, 300.0, 0.0], hauteur_attaque: [700.0, 0.05], ..Patch::default() }), 0.5, vec![reverb(0.2)], 0.0),
        124 => (s(Patch { oscs: vec![osc(Carre, 1.0, 0.0, 1.0), osc(Carre, 1.25, 0.0, 1.0)], filtre: pb(3000.0, 0.0, 0.0, 0.0), amp: Adsr::new(0.002, 0.0, 1.0, 0.02), tremolo: [20.0, 1.0], ..Patch::default() }), 0.3, vec![], 0.0),
        125 => (s(Patch { oscs: vec![osc(Bruit, 1.0, 0.0, 1.0)], filtre: pb(500.0, 0.3, 0.0, 0.0), amp: Adsr::new(0.3, 0.1, 0.9, 0.5), tremolo: [22.0, 0.8], ..Patch::default() }), 0.9, vec![], 0.0),
        126 => (s(Patch { oscs: vec![osc(Bruit, 1.0, 0.0, 1.0)], filtre: Some(FiltreP { type_: TypeFiltre::PasseBande, coupure: 1800.0, resonance: 0.1, env: 0.0, suivi: 0.0 }), amp: Adsr::new(0.5, 0.3, 0.8, 1.0), tremolo: [13.0, 0.6], ..Patch::default() }), 0.6, vec![reverb(0.4)], 0.0),
        127 => (s(Patch { oscs: vec![osc(Bruit, 1.0, 0.0, 1.0)], filtre: pb(2000.0, 0.0, 2.0, 0.0), amp: Adsr::new(0.001, 0.25, 0.0, 0.1), env_filtre: Adsr::new(0.001, 0.08, 0.0, 0.1), ..Patch::default() }), 1.2, vec![reverb(0.3)], 0.0),
        _ => (s(lead(vec![osc(Scie, 1.0, 0.0, 1.0)], 2500.0, 0.2)), 0.5, vec![], 0.0),
    };
    (m, gain, effets, etalement)
}

/// Instrument General MIDI `p` (0–127).
pub fn gm(p: u8) -> Arc<Instrument> {
    static CACHE: OnceLock<Vec<Arc<Instrument>>> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            (0..128u8)
                .map(|p| {
                    let (modele, gain, effets, etalement) = modele_gm(p);
                    Arc::new(Instrument { nom: NOMS_GM[p as usize][0].to_string(), programme: p, percussion: false, modele, gain, volume: 1.0, effets, etalement, octave: 0 })
                })
                .collect()
        })[p as usize & 127]
        .clone()
}

pub fn batterie() -> Arc<Instrument> {
    static B: OnceLock<Arc<Instrument>> = OnceLock::new();
    B.get_or_init(|| {
        Arc::new(Instrument {
            nom: "batterie".into(),
            programme: 0,
            percussion: true,
            modele: Modele::Batterie,
            gain: 1.0,
            volume: 1.0,
            effets: vec![Reglage::new("reverb", &[("melange", 0.08), ("taille", 0.4)])],
            etalement: 0.0,
            octave: 0,
        })
    })
    .clone()
}

pub fn defaut() -> Arc<Instrument> {
    gm(0)
}

/// Instrument par nom (« piano », « violon », « batterie »…) ou numéro General MIDI.
pub fn par_nom(nom: &str) -> Option<Arc<Instrument>> {
    let n = crate::jeu::couleur::normaliser_nom(nom);
    if matches!(n.as_str(), "batterie" | "drums" | "percussions" | "percussion" | "kit" | "drum_kit") {
        return Some(batterie());
    }
    if let Ok(k) = n.parse::<u8>() {
        return (k < 128).then(|| gm(k));
    }
    NOMS_GM.iter().position(|noms| noms.contains(&n.as_str())).map(|p| gm(p as u8))
}

pub fn noms() -> Vec<&'static str> {
    let mut v: Vec<&'static str> = NOMS_GM.iter().map(|n| n[0]).collect();
    v.push("batterie");
    v
}
