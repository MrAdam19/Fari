//! Niveau automatique : un instrument seul s'entend aussi bien qu'un ensemble.
//!
//! Chaque voix est rendue avec de la marge (`voix::NIVEAU`), pour que
//! plusieurs pistes s'additionnent sans saturer. Un instrument seul n'a pas
//! besoin de cette marge, et à nuance égale certains (hautbois, trompette
//! bouchée) sonnent bien plus bas que d'autres. On mesure donc la crête de
//! chaque instrument sur les notes qu'il joue, on estime la plus forte
//! superposition du morceau, et on en tire **un seul gain** pour tout le
//! morceau : pas de pompage, et les nuances, les volumes de piste et l'effet
//! `gain` gardent leur sens (ils ne comptent pas dans l'estimation). Un
//! ensemble déjà assez fort n'est pas modifié.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap, HashMap};
use std::sync::{Arc, Mutex, OnceLock, Weak};

use super::effets::{self, Effet, Reglage};
use super::instrument::Instrument;
use super::{NoteProg, PisteSon, TAUX};
use crate::musique::morceau::Morceau;
use crate::value::Verrou;

/// Crête visée à la nuance ordinaire : `fff` reste juste sous le plafond.
const CIBLE: f32 = 0.5;
/// En direct, on ne sait pas combien de notes viendront : un peu moins.
const CIBLE_DIRECT: f32 = 0.35;
/// Nuance ordinaire (mf) à laquelle les instruments sont mesurés.
const FORCE: f32 = 0.7;
/// Au-delà (+20 dB), on amplifierait surtout du souffle.
const GAIN_MAX: f32 = 10.0;
/// `n` notes égales ensemble ont une crête d'environ n^(1/1,6) fois celle
/// d'une seule (mesuré sur les 128 instruments : ×2 à trois, ×2,8 à six).
const EXPOSANT: f64 = 1.6;
/// Durée écoutée par note mesurée, en blocs de 1024 images (environ 0,5 s).
const BLOCS: usize = 24;

/// Plafond sans distorsion : le gain baisse dès que le son dépasserait 0,9,
/// puis revient en douceur.
pub struct Plafond(f32);

impl Default for Plafond {
    fn default() -> Self {
        Plafond(1.0)
    }
}

impl Plafond {
    const SEUIL: f32 = 0.9;

    /// Gain à appliquer à une image stéréo.
    #[inline]
    pub fn gain(&mut self, g: f32, d: f32) -> f32 {
        // Retour en 0,2 s environ.
        self.0 += (1.0 - self.0) * (1.0 / (0.2 * TAUX as f32));
        let crete = g.abs().max(d.abs());
        if crete * self.0 > Self::SEUIL {
            self.0 = Self::SEUIL / crete;
        }
        self.0
    }
}

/// Crête d'une note seule à la nuance ordinaire, effets compris.
fn mesurer(instr: &Arc<Instrument>, piste: &[Reglage], maitre: &[Reglage], tempo: f64, midi: f32, freq: f32) -> f32 {
    let instr = if instr.volume == 1.0 { instr.clone() } else { Arc::new(Instrument { volume: 1.0, ..(**instr).clone() }) };
    let mut p = PisteSon::new(instr, 1.0, 0.0, piste, tempo);
    let mut maitre: Vec<Box<dyn Effet>> = maitre.iter().filter_map(|r| effets::creer(r, tempo)).collect();
    p.demarrer(midi, freq, FORCE, None);
    let mut crete = 0.0f32;
    for bloc in 0..BLOCS {
        p.preparer(1024);
        p.rendre_voix(0, 1024);
        p.finir();
        for e in &mut maitre {
            e.traiter(&mut p.g, &mut p.d);
        }
        let c = p.g.iter().chain(&p.d).fold(0.0f32, |m, x| m.max(x.abs()));
        // Note frappée ou pincée : passé l'attaque, elle ne fait que s'éteindre.
        if bloc >= 4 && c < crete * 0.5 {
            break;
        }
        crete = crete.max(c);
    }
    crete
}

/// `mesurer`, retenu d'un morceau à l'autre quand l'instrument joue sans
/// effet ajouté.
fn crete_note(instr: &Arc<Instrument>, piste: &[Reglage], maitre: &[Reglage], tempo: f64, midi: f32, freq: f32) -> f32 {
    // La référence faible garde l'adresse réservée : pas de confusion possible
    // avec un autre instrument créé plus tard au même endroit.
    type Memoire = HashMap<(usize, i32), (Weak<Instrument>, f32)>;
    static MEMOIRE: OnceLock<Mutex<Memoire>> = OnceLock::new();
    if !piste.is_empty() || !maitre.is_empty() {
        return mesurer(instr, piste, maitre, tempo, midi, freq);
    }
    let memoire = MEMOIRE.get_or_init(Default::default);
    let cle = (Arc::as_ptr(instr) as usize, midi.round() as i32);
    if let Some((_, c)) = memoire.verrou().get(&cle) {
        return *c;
    }
    let c = mesurer(instr, piste, maitre, tempo, midi, freq);
    let mut m = memoire.verrou();
    if m.len() >= 4096 {
        m.retain(|_, (i, _)| i.strong_count() > 0);
    }
    m.insert(cle, (Arc::downgrade(instr), c));
    c
}

/// Les réglages de l'utilisateur, sans l'effet `gain` : s'il demande moins
/// fort, on ne le compense pas.
fn sans_gain(r: &[Reglage]) -> Vec<Reglage> {
    r.iter().filter(|r| effets::nom_canonique(&r.nom) != Some("gain")).cloned().collect()
}

/// Crête estimée de la plus forte superposition de notes.
fn superposition(notes: &[NoteProg], crete: impl Fn(&NoteProg) -> f32) -> f32 {
    let mut en_cours: BinaryHeap<Reverse<(u64, usize)>> = BinaryHeap::new();
    let parts: Vec<f64> = notes.iter().map(|n| (crete(n) as f64).powf(EXPOSANT)).collect();
    let (mut somme, mut max) = (0.0f64, 0.0f64);
    for (i, n) in notes.iter().enumerate() {
        while let Some(Reverse((fin, j))) = en_cours.peek().copied() {
            if fin > n.debut {
                break;
            }
            en_cours.pop();
            somme -= parts[j];
        }
        somme += parts[i];
        en_cours.push(Reverse((n.fin, i)));
        max = max.max(somme);
    }
    max.powf(1.0 / EXPOSANT) as f32
}

fn gain_pour(crete: f32, cible: f32) -> f32 {
    if crete > 1e-6 { (cible / crete).clamp(1.0, GAIN_MAX) } else { 1.0 }
}

/// Gain (1 à 10) qui amène le morceau à un niveau d'écoute normal.
pub fn gain_morceau(m: &Morceau, notes: &[NoteProg]) -> f32 {
    let maitre = sans_gain(&m.effets);
    let mut cretes: HashMap<(usize, i32), f32> = HashMap::new();
    let mut gain = 1.0;
    for (ip, p) in m.pistes.iter().enumerate() {
        // Les touches jouées par la piste, de la plus grave à la plus aiguë.
        let touches: BTreeMap<i32, &NoteProg> = notes.iter().filter(|n| n.piste == ip).map(|n| (n.midi.round() as i32, n)).collect();
        if touches.is_empty() {
            continue;
        }
        let effets = sans_gain(&p.effets);
        let mesure = |n: &NoteProg| crete_note(&p.instrument, &effets, &maitre, m.tempo, n.midi, n.freq);
        if p.percussion() {
            // Chaque touche est un instrument différent.
            cretes.extend(touches.iter().map(|(k, n)| ((ip, *k), mesure(n))));
        } else {
            // Grave, médium, aigu : la plus forte vaut pour toute la piste.
            let v: Vec<&NoteProg> = touches.values().copied().collect();
            let mut choix = vec![0, v.len() / 2, v.len() - 1];
            choix.dedup();
            let c = choix.into_iter().map(|i| mesure(v[i])).fold(0.0, f32::max);
            cretes.extend(touches.keys().map(|k| ((ip, *k), c)));
        }
        let crete = superposition(notes, |n| cretes.get(&(n.piste, n.midi.round() as i32)).copied().unwrap_or(0.0));
        gain = gain_pour(crete, CIBLE);
        if gain <= 1.0 {
            // Déjà assez fort : inutile de mesurer les autres pistes.
            break;
        }
    }
    gain
}

/// Gain d'un instrument joué en direct (clavier, MIDI, script).
pub fn gain_direct(instr: &Arc<Instrument>) -> f32 {
    let touches: &[i32] = if instr.percussion { &[36, 38, 42, 49] } else { &[48, 60, 72] };
    let crete = touches.iter().map(|k| crete_note(instr, &[], &[], 120.0, *k as f32, if instr.percussion { 0.0 } else { 440.0 * 2f32.powf((*k - 69) as f32 / 12.0) })).fold(0.0, f32::max);
    gain_pour(crete, CIBLE_DIRECT)
}

#[cfg(test)]
mod tests {
    use super::super::{instrument, rendre_tout, Lecteur};
    use super::*;
    use crate::musique::morceau::Piste;
    use crate::musique::notation;

    fn piste(texte: &str, nom: &str) -> Piste {
        let mut p = Piste::new(nom, instrument::par_nom(nom).unwrap());
        p.evenements = notation::lire(texte, &Default::default()).unwrap().evenements;
        p
    }

    fn morceau(pistes: Vec<Piste>) -> Morceau {
        Morceau { tempo: 240.0, pistes, ..Morceau::default() }
    }

    fn crete(x: &[f32]) -> f32 {
        x.iter().fold(0.0, |m, v| m.max(v.abs()))
    }

    #[test]
    fn un_instrument_seul_s_entend() {
        // Du plus faible (trompette bouchée) au plus fort (saxophone) : le
        // même niveau, à peu de chose près.
        for nom in ["piano", "trompette bouchee", "hautbois", "violon", "guitare", "flute", "saxophone"] {
            let m = morceau(vec![piste("do3:1 mi sol do4", nom)]);
            let (avant, apres) = (crete(&rendre_tout(&m, false)), crete(&rendre_tout(&m, true)));
            assert!((0.35..=0.9).contains(&apres), "{nom} : {avant} → {apres}");
            assert!(apres > avant, "{nom} : {avant} → {apres}");
        }
    }

    #[test]
    fn nuances_et_volumes_gardent_leur_sens() {
        let gain = |m: &Morceau| Lecteur::normalise(m).gain;
        let m = morceau(vec![piste("do3:1 mi sol do4", "piano")]);
        let normal = gain(&m);
        assert!(normal > 2.0, "{normal}");
        // Plus doux, piste baissée, effet gain : le gain du morceau est le même.
        assert_eq!(gain(&morceau(vec![piste("pp do3:1 mi sol do4", "piano")])), normal);
        let mut baisse = m.clone();
        baisse.pistes[0].volume = 0.5;
        assert_eq!(gain(&baisse), normal);
        let rapport = crete(&rendre_tout(&baisse, true)) / crete(&rendre_tout(&m, true));
        assert!((rapport - 0.5).abs() < 0.02, "{rapport}");
        let mut effet = m.clone();
        effet.effets.push(Reglage::new("gain", &[("db", -12.0)]));
        assert!((gain(&effet) - normal).abs() < 0.01 * normal);
        let mut discret = m.clone();
        discret.pistes[0].instrument = Arc::new(Instrument { volume: 0.3, ..(*instrument::defaut()).clone() });
        assert!((gain(&discret) - normal).abs() < 0.01 * normal);
    }

    #[test]
    fn un_ensemble_ne_change_pas() {
        let m = morceau(vec![piste("[do3 mi sol]:2 [fa la do4]", "saxophone"), piste("do2:1 sol do sol", "basse"), piste("do2:1 ré do ré", "batterie")]);
        assert_eq!(Lecteur::normalise(&m).gain, 1.0);
        assert_eq!(rendre_tout(&m, true), rendre_tout(&m, false));
    }

    #[test]
    fn un_accord_trop_fort_ne_sature_pas() {
        let m = morceau(vec![piste("[do2 sol2 do3 mi sol do4]:4", "saxophone baryton")]);
        for normaliser in [false, true] {
            let c = crete(&rendre_tout(&m, normaliser));
            assert!((0.85..=0.9001).contains(&c), "{c}");
        }
    }

    #[test]
    fn le_plafond_tient_sans_deformer() {
        let mut p = Plafond::default();
        let mut max = 0.0f32;
        for k in 0..TAUX {
            let x = 3.0 * (k as f32 * 0.05).sin();
            max = max.max((x * p.gain(x, x)).abs());
        }
        assert!(max <= 0.9001, "{max}");
        // En dessous du seuil, rien ne change.
        let mut p = Plafond::default();
        assert_eq!(p.gain(0.5, -0.8), 1.0);
    }

    #[test]
    fn en_direct_aussi() {
        for nom in ["piano", "hautbois", "saxophone", "batterie"] {
            let g = gain_direct(&instrument::par_nom(nom).unwrap());
            assert!((1.0..=GAIN_MAX).contains(&g), "{nom} : {g}");
        }
        assert!(gain_direct(&instrument::defaut()) > 1.5);
    }
}
