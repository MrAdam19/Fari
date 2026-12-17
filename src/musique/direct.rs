//! Jeu en direct : instrument joué note à note (clavier, MIDI, script),
//! boucles synchronisées (« live coding »), lecture des morceaux en flux.

use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

use super::hauteur::Hauteur;
use super::morceau::{self, Evenement, Morceau, Piste, Temps};
use super::synthe::instrument::Instrument;
use super::synthe::niveau::{gain_direct, Plafond};
use super::synthe::{limiter, Lecteur, PisteSon, TAUX};
use crate::jeu::son::Generateur;
use crate::value::Verrou;

// ─── Lecture d'un morceau ────────────────────────────────────────────────

/// Lance la lecture d'un morceau (en flux) ; rend l'identifiant de la voix.
pub fn jouer_morceau(m: &Morceau, depuis: f64, volume: f64, normaliser: bool) -> Result<u64, String> {
    let mut l = if normaliser { Lecteur::normalise(m) } else { Lecteur::new(m) };
    if depuis > 0.0 {
        l.sauter(depuis);
    }
    crate::jeu::son::jouer_produit(Box::new(move |b: &mut Vec<f32>| l.rendre(b)), volume, 0.0)
}

/// Attend la fin d'une voix (Ctrl+C l'arrête).
pub fn attendre(id: u64) {
    while crate::jeu::son::voix_en_cours(id) {
        if crate::interruption::demandee() {
            crate::jeu::son::arreter_voix(id, 0.05);
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

// ─── Instrument en direct ────────────────────────────────────────────────

struct EtatDirect {
    piste: PisteSon,
    plafond: Plafond,
    enfoncees: Vec<(i32, Hauteur)>,
    pedale: bool,
    tenues: Vec<i32>,
    temps: u64,
    /// Enregistrement : (début, note, force, fin) en secondes depuis le départ.
    notes: Vec<(f64, Hauteur, f32, Option<f64>)>,
    depart: Instant,
    ferme: bool,
}

pub struct Direct {
    nom: String,
    instrument: Arc<Instrument>,
    etat: Arc<Mutex<EtatDirect>>,
    volume: f64,
    voix: Mutex<Option<u64>>,
}

struct GenDirect(Arc<Mutex<EtatDirect>>);

impl Generateur for GenDirect {
    fn remplir(&mut self, sortie: &mut [f32]) -> bool {
        let mut e = self.0.verrou();
        let t = e.temps;
        e.piste.relacher_echues(t);
        e.piste.rendre_entrelace(sortie);
        for c in sortie.as_chunks_mut::<2>().0 {
            let p = e.plafond.gain(c[0], c[1]);
            *c = c.map(|x| limiter(x * p));
        }
        e.temps += (sortie.len() / 2) as u64;
        !(e.ferme && e.piste.actives() == 0)
    }
}

impl Direct {
    pub fn new(instrument: Arc<Instrument>, volume: f64) -> Arc<Direct> {
        let piste = PisteSon::new(instrument.clone(), gain_direct(&instrument), 0.0, &[], 120.0);
        let etat = Arc::new(Mutex::new(EtatDirect { piste, plafond: Plafond::default(), enfoncees: Vec::new(), pedale: false, tenues: Vec::new(), temps: 0, notes: Vec::new(), depart: Instant::now(), ferme: false }));
        let id = crate::jeu::son::jouer_generateur(Box::new(GenDirect(etat.clone())), volume);
        Arc::new(Direct { nom: instrument.nom.clone(), instrument, etat, volume, voix: Mutex::new(Some(id)) })
    }

    pub fn nom(&self) -> String {
        self.nom.clone()
    }

    pub fn instrument(&self) -> Arc<Instrument> {
        self.instrument.clone()
    }

    pub fn enfoncees(&self) -> Vec<Hauteur> {
        self.etat.verrou().enfoncees.iter().map(|x| x.1).collect()
    }

    /// Relance la voix du mélangeur si elle s'est arrêtée (après `fermer`).
    fn assurer_voix(&self) {
        let mut v = self.voix.verrou();
        let vivante = v.is_some_and(crate::jeu::son::voix_en_cours);
        if !vivante {
            self.etat.verrou().ferme = false;
            *v = Some(crate::jeu::son::jouer_generateur(Box::new(GenDirect(self.etat.clone())), self.volume));
        }
    }

    pub fn appuyer(&self, h: Hauteur, force: f32) {
        self.assurer_voix();
        let h = h.placee();
        let mut e = self.etat.verrou();
        let cle = h.midi();
        // Même touche encore tenue : on la relâche d'abord.
        if e.enfoncees.iter().any(|x| x.0 == cle) {
            e.piste.relacher(cle);
            e.enfoncees.retain(|x| x.0 != cle);
        }
        e.tenues.retain(|k| *k != cle);
        let freq = if e.piste.instr.percussion { 0.0 } else { h.frequence() as f32 };
        e.piste.demarrer(h.midi_reel() as f32, freq, force.clamp(0.0, 1.0), None);
        e.enfoncees.push((cle, h));
        let t = e.depart.elapsed().as_secs_f64();
        e.notes.push((t, h, force, None));
    }

    pub fn relacher(&self, h: Hauteur) {
        let cle = h.placee().midi();
        let mut e = self.etat.verrou();
        e.enfoncees.retain(|x| x.0 != cle);
        if e.pedale {
            e.tenues.push(cle);
        } else {
            e.piste.relacher(cle);
        }
        let t = e.depart.elapsed().as_secs_f64();
        if let Some(n) = e.notes.iter_mut().rev().find(|n| n.1.midi() == cle && n.3.is_none()) {
            n.3 = Some(t);
        }
    }

    /// Joue une note qui se relâche seule après `duree` secondes.
    pub fn jouer(&self, h: Hauteur, force: f32, duree: f64) {
        self.assurer_voix();
        let h = h.placee();
        let mut e = self.etat.verrou();
        let fin = e.temps + (duree.max(0.0) * TAUX as f64) as u64 + 480;
        let freq = if e.piste.instr.percussion { 0.0 } else { h.frequence() as f32 };
        e.piste.demarrer(h.midi_reel() as f32, freq, force.clamp(0.0, 1.0), Some(fin));
        let t = e.depart.elapsed().as_secs_f64();
        e.notes.push((t, h, force, Some(t + duree)));
    }

    pub fn pedale(&self, enfoncee: bool) {
        let mut e = self.etat.verrou();
        e.pedale = enfoncee;
        if !enfoncee {
            let tenues = std::mem::take(&mut e.tenues);
            for k in tenues {
                if !e.enfoncees.iter().any(|x| x.0 == k) {
                    e.piste.relacher(k);
                }
            }
        }
    }

    pub fn tout_relacher(&self) {
        let mut e = self.etat.verrou();
        e.piste.relacher_tout();
        e.enfoncees.clear();
        e.tenues.clear();
        let t = e.depart.elapsed().as_secs_f64();
        for n in e.notes.iter_mut().filter(|n| n.3.is_none()) {
            n.3 = Some(t);
        }
    }

    /// Les notes jouées depuis la création (ou le dernier `effacer`) : un morceau.
    pub fn enregistrement(&self, tempo: f64) -> Morceau {
        let e = self.etat.verrou();
        let maintenant = e.depart.elapsed().as_secs_f64();
        let premier = e.notes.first().map(|n| n.0).unwrap_or(0.0);
        let noire = 60.0 / tempo.max(1.0);
        let mut p = Piste::new(&self.instrument.nom, self.instrument.clone());
        for (debut, h, force, fin) in &e.notes {
            let d = (debut - premier) / noire;
            let l = (fin.unwrap_or(maintenant) - debut).max(0.02) / noire;
            p.evenements.push(Evenement::new(morceau::depuis_reel(d), morceau::depuis_reel(l), *h, *force));
        }
        p.trier();
        let mut m = Morceau { tempo, ..Morceau::default() };
        m.pistes.push(p);
        m
    }

    pub fn effacer(&self) {
        let mut e = self.etat.verrou();
        e.notes.clear();
        e.depart = Instant::now();
    }

    pub fn fermer(&self) {
        self.tout_relacher();
        self.etat.verrou().ferme = true;
    }
}

impl Drop for Direct {
    fn drop(&mut self) {
        self.fermer();
    }
}

// ─── Boucles en direct ───────────────────────────────────────────────────

struct Boucle {
    nom: String,
    morceau: Morceau,
    /// Remplaçant, pris au prochain tour.
    suivant: Option<Morceau>,
    /// Lecteur du tour en cours et images déjà rendues dans ce tour.
    lecteur: Option<(Lecteur, u64)>,
    longueur: u64,
    /// Début (images, horloge commune) du tour en cours.
    debut: u64,
    arret: bool,
    volume: f32,
}

struct EtatBoucles {
    boucles: Vec<Boucle>,
    /// Traînes des tours précédents (réverbération, notes tenues).
    traines: Vec<Lecteur>,
    horloge: u64,
    tempo: f64,
    temps_par_mesure: f64,
    voix: Option<u64>,
}

fn boucles() -> &'static Mutex<EtatBoucles> {
    static B: OnceLock<Mutex<EtatBoucles>> = OnceLock::new();
    B.get_or_init(|| Mutex::new(EtatBoucles { boucles: Vec::new(), traines: Vec::new(), horloge: 0, tempo: 120.0, temps_par_mesure: 4.0, voix: None }))
}

struct GenBoucles;

/// Rend un lecteur dans `sortie` à partir de l'image `decalage` ; `false` s'il a fini.
fn rendre_dans(l: &mut Lecteur, sortie: &mut [f32], decalage: usize, tmp: &mut Vec<f32>) -> bool {
    let n = sortie.len() / 2;
    if decalage >= n {
        return true;
    }
    tmp.clear();
    tmp.resize(2 * (n - decalage), 0.0);
    let encore = l.rendre(tmp);
    for (k, x) in tmp.iter().enumerate() {
        sortie[2 * decalage + k] += x;
    }
    encore
}

impl Generateur for GenBoucles {
    fn remplir(&mut self, sortie: &mut [f32]) -> bool {
        let mut b = boucles().verrou();
        let n = (sortie.len() / 2) as u64;
        let h0 = b.horloge;
        let mut tmp = Vec::new();
        let mut traines = std::mem::take(&mut b.traines);
        traines.retain_mut(|l| rendre_dans(l, sortie, 0, &mut tmp));
        for boucle in b.boucles.iter_mut() {
            let mut pos = 0u64;
            while pos < n {
                let maintenant = h0 + pos;
                if boucle.lecteur.is_none() {
                    if boucle.debut > maintenant {
                        // Pas encore son tour (départ sur la prochaine mesure).
                        pos = (boucle.debut - h0).min(n);
                        continue;
                    }
                    if boucle.arret {
                        break;
                    }
                    if let Some(m) = boucle.suivant.take() {
                        boucle.longueur = longueur_images(&m);
                        boucle.morceau = m;
                    }
                    boucle.lecteur = Some((Lecteur::new(&boucle.morceau), 0));
                }
                let (l, fait) = boucle.lecteur.as_mut().expect("lecteur");
                let reste = boucle.longueur.saturating_sub(*fait);
                let bout = reste.min(n - pos);
                if bout > 0 {
                    tmp.clear();
                    tmp.resize(2 * bout as usize, 0.0);
                    l.rendre(&mut tmp);
                    for (k, x) in tmp.iter().enumerate() {
                        sortie[2 * pos as usize + k] += x * boucle.volume;
                    }
                    *fait += bout;
                    pos += bout;
                }
                if *fait >= boucle.longueur {
                    // Fin du tour : la traîne continue à part, le tour suivant commence.
                    let (l, _) = boucle.lecteur.take().expect("lecteur");
                    traines.push(l);
                    boucle.debut = h0 + pos;
                }
            }
        }
        b.boucles.retain(|x| !(x.arret && x.lecteur.is_none()));
        b.traines = traines;
        b.horloge += n;
        for x in sortie.iter_mut() {
            *x = limiter(*x);
        }
        let continuer = !b.boucles.is_empty() || !b.traines.is_empty();
        if !continuer {
            b.voix = None;
        }
        continuer
    }
}

fn longueur_images(m: &Morceau) -> u64 {
    let fin = m.fin().max(morceau::duree_mesure(m.mesure));
    // Arrondi à la mesure supérieure : les boucles restent alignées.
    let mesure = morceau::duree_mesure(m.mesure);
    let k = (fin / mesure).ceil();
    let fin: Temps = k * mesure;
    (m.secondes(fin) * TAUX as f64).round() as u64
}

/// Crée ou remplace une boucle ; elle (re)part au début de la mesure suivante.
pub fn boucle(nom: &str, mut m: Morceau, volume: f64) -> Result<(), String> {
    let mut b = boucles().verrou();
    if b.boucles.is_empty() && b.voix.is_none() {
        b.horloge = 0;
        b.tempo = m.tempo;
        b.temps_par_mesure = morceau::reel(morceau::duree_mesure(m.mesure));
    }
    // Le tempo commun s'impose aux boucles (sauf réglage explicite différent).
    if (m.tempo - 120.0).abs() < 1e-9 {
        m.tempo = b.tempo;
    }
    let mesure = (b.temps_par_mesure * 60.0 / b.tempo * TAUX as f64).round().max(1.0) as u64;
    let prochaine = if b.voix.is_none() { 0 } else { b.horloge.div_ceil(mesure) * mesure + mesure / 50 };
    match b.boucles.iter_mut().find(|x| x.nom == nom) {
        Some(x) => {
            x.suivant = Some(m);
            x.arret = false;
            x.volume = volume as f32;
        }
        None => {
            let longueur = longueur_images(&m);
            b.boucles.push(Boucle { nom: nom.to_string(), morceau: m, suivant: None, lecteur: None, longueur, debut: prochaine, arret: false, volume: volume as f32 });
        }
    }
    if b.voix.is_none() {
        b.voix = Some(0);
        drop(b);
        let id = crate::jeu::son::jouer_generateur(Box::new(GenBoucles), 1.0);
        boucles().verrou().voix = Some(id);
    }
    Ok(())
}

/// Arrête une boucle à la fin de son tour (toutes si `None`) ; `tout_de_suite` coupe net.
pub fn arreter_boucle(nom: Option<&str>, tout_de_suite: bool) -> usize {
    let mut b = boucles().verrou();
    let mut n = 0;
    for x in b.boucles.iter_mut() {
        if nom.is_none_or(|nm| nm == x.nom) {
            x.arret = true;
            n += 1;
            if tout_de_suite {
                x.lecteur = None;
            }
        }
    }
    if tout_de_suite {
        b.boucles.retain(|x| !x.arret);
        if nom.is_none() {
            b.traines.clear();
        }
    }
    n
}

pub fn noms_boucles() -> Vec<String> {
    boucles().verrou().boucles.iter().filter(|x| !x.arret).map(|x| x.nom.clone()).collect()
}

pub fn tempo_boucles(t: Option<f64>) -> f64 {
    let mut b = boucles().verrou();
    if let Some(t) = t {
        b.tempo = t.clamp(1.0, 2000.0);
    }
    b.tempo
}

/// Morceau d'un métronome : `mesures` mesures, premier temps accentué.
pub fn metronome(tempo: f64, mesure: (u32, u32), mesures: usize) -> Morceau {
    let instr = super::synthe::instrument::batterie();
    let mut p = Piste::new("métronome", instr);
    let temps = mesure.0 as i64;
    let unite = morceau::t(4, mesure.1 as i64);
    for k in 0..(mesures as i64 * temps) {
        let fort = k % temps == 0;
        let note = Hauteur::depuis_midi(if fort { 76 } else { 77 }, false);
        p.evenements.push(Evenement::new(unite * k, unite / 2, note, if fort { 0.95 } else { 0.7 }));
    }
    Morceau { tempo, mesure, pistes: vec![p], longueur: Some(unite * (mesures as i64 * temps)), ..Morceau::default() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn longueur_arrondie_a_la_mesure() {
        let p = super::super::notation::lire("do ré mi", &Default::default()).unwrap();
        let mut m = Morceau::default();
        let mut piste = Piste::new("p", super::super::synthe::instrument::defaut());
        piste.evenements = p.evenements;
        m.pistes.push(piste);
        // 3 noires à 120 → une mesure de 4/4 = 2 s.
        assert_eq!(longueur_images(&m), 2 * TAUX as u64);
        let _ = crate::musique::synthe::rendre_tout(&metronome(120.0, (3, 4), 2), true);
    }
}
