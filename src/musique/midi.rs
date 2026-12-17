//! Fichiers MIDI standard (SMF, .mid) : écriture (format 1) et lecture
//! (formats 0, 1 et 2) : notes, tempo, mesures, armure, noms de pistes,
//! paroles, programmes, volume, panoramique, pédale de résonance.

use std::collections::HashMap;

use num_rational::Rational64;
use num_traits::Zero;

use super::gamme::{self, Gamme};
use super::hauteur::Hauteur;
use super::morceau::{self, Evenement, Morceau, Piste, Temps};
use super::synthe::instrument;

/// Divisions de la noire (ticks).
pub const DIVISION: i64 = 960;

fn vlq(mut x: u32, o: &mut Vec<u8>) {
    let mut pile = vec![(x & 0x7F) as u8];
    x >>= 7;
    while x > 0 {
        pile.push(((x & 0x7F) as u8) | 0x80);
        x >>= 7;
    }
    pile.reverse();
    o.extend(pile);
}

fn ticks(t: Temps) -> u32 {
    (t * DIVISION).round().to_integer().max(0) as u32
}

/// Événement MIDI d'une piste : (tick, ordre, octets).
type Ev = (u32, u8, Vec<u8>);

fn meta(kind: u8, donnees: &[u8]) -> Vec<u8> {
    let mut v = vec![0xFF, kind];
    vlq(donnees.len() as u32, &mut v);
    v.extend_from_slice(donnees);
    v
}

fn piste_octets(mut evts: Vec<Ev>) -> Vec<u8> {
    evts.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    let mut corps = Vec::new();
    let mut t = 0u32;
    for (tick, _, oct) in evts {
        vlq(tick - t, &mut corps);
        corps.extend(oct);
        t = tick;
    }
    corps.extend([0x00, 0xFF, 0x2F, 0x00]);
    let mut v = b"MTrk".to_vec();
    v.extend((corps.len() as u32).to_be_bytes());
    v.extend(corps);
    v
}

fn tempo_ev(tick: u32, bpm: f64) -> Ev {
    let us = (60_000_000.0 / bpm.max(1.0)).round().clamp(1.0, 16_777_215.0) as u32;
    (tick, 0, meta(0x51, &us.to_be_bytes()[1..]))
}

/// Écrit un morceau en MIDI (format 1, 960 divisions par noire).
pub fn ecrire(m: &Morceau) -> Vec<u8> {
    let mut chef: Vec<Ev> = Vec::new();
    if let Some(t) = &m.titre {
        chef.push((0, 0, meta(0x03, t.as_bytes())));
    }
    if let Some(c) = &m.compositeur {
        chef.push((0, 0, meta(0x02, c.as_bytes())));
    }
    // Tempo, avec les points d'orgue rendus en ralentissements.
    let mut tempos: Vec<(Temps, f64)> = vec![(Temps::zero(), m.tempo)];
    tempos.extend(m.tempos.iter().copied());
    for (d, l) in &m.points_orgue {
        let t0 = m.tempo_a(*d);
        let t1 = m.tempo_a(*d + *l);
        tempos.push((*d, t0 / morceau::POINT_ORGUE));
        tempos.push((*d + *l, t1));
    }
    tempos.sort_by_key(|a| a.0);
    for (t, bpm) in tempos {
        chef.push(tempo_ev(ticks(t), bpm));
    }
    let signature = |(n, d): (u32, u32)| -> Vec<u8> { meta(0x58, &[n.min(255) as u8, d.max(1).trailing_zeros() as u8, 24, 8]) };
    chef.push((0, 0, signature(m.mesure)));
    for (t, x) in &m.mesures {
        chef.push((ticks(*t), 0, signature(*x)));
    }
    if let Some(g) = &m.tonalite {
        let q = g.quintes().clamp(-7, 7) as i8;
        chef.push((0, 0, meta(0x59, &[q as u8, g.mineure() as u8])));
    }
    let mut fichier = b"MThd".to_vec();
    fichier.extend(6u32.to_be_bytes());
    fichier.extend(1u16.to_be_bytes());
    fichier.extend(((m.pistes.len() + 1) as u16).to_be_bytes());
    fichier.extend((DIVISION as u16).to_be_bytes());
    fichier.extend(piste_octets(chef));
    let mut canal_suivant = 0u8;
    for p in &m.pistes {
        let canal = if p.percussion() {
            9
        } else {
            let c = canal_suivant;
            canal_suivant = (canal_suivant + 1) % 15;
            if c >= 9 { c + 1 } else { c }
        };
        let mut evts: Vec<Ev> = vec![(0, 0, meta(0x03, p.nom.as_bytes()))];
        if !p.percussion() {
            evts.push((0, 1, vec![0xC0 | canal, p.instrument.programme & 0x7F]));
        }
        evts.push((0, 1, vec![0xB0 | canal, 7, (p.volume * 100.0).round().clamp(0.0, 127.0) as u8]));
        evts.push((0, 1, vec![0xB0 | canal, 10, (64.0 + p.pan * 63.0).round().clamp(0.0, 127.0) as u8]));
        for e in &p.evenements {
            let note = e.note.midi().clamp(0, 127) as u8;
            let vel = (e.force * 127.0).round().clamp(1.0, 127.0) as u8;
            let d = ticks(e.debut);
            let f = ticks(e.fin()).max(d + 1);
            if let Some(s) = &e.parole {
                evts.push((d, 2, meta(0x05, s.as_bytes())));
            }
            evts.push((d, 3, vec![0x90 | canal, note, vel]));
            // Les fins avant les débuts au même instant (notes répétées).
            evts.push((f, 1, vec![0x80 | canal, note, 64]));
        }
        fichier.extend(piste_octets(evts));
    }
    fichier
}

// ─── Lecture ─────────────────────────────────────────────────────────────

/// Note lue : (début, fin, note, vélocité, parole), en tics.
type NoteLue = (u64, u64, u8, u8, Option<String>);

/// Note commencée : (début, vélocité, parole).
type NoteOuverte = (u64, u8, Option<String>);

struct Lu {
    /// (piste, canal) → notes.
    notes: HashMap<(usize, u8), Vec<NoteLue>>,
    programmes: HashMap<(usize, u8), u8>,
    volumes: HashMap<(usize, u8), u8>,
    pans: HashMap<(usize, u8), u8>,
    noms: HashMap<usize, String>,
    tempos: Vec<(u64, f64)>,
    mesures: Vec<(u64, (u32, u32))>,
    armure: Option<(i8, bool)>,
    titre: Option<String>,
    auteur: Option<String>,
}

fn lire_vlq(b: &[u8], i: &mut usize) -> Result<u32, String> {
    let mut x = 0u32;
    for _ in 0..4 {
        let c = *b.get(*i).ok_or("fichier MIDI tronqué")?;
        *i += 1;
        x = (x << 7) | (c & 0x7F) as u32;
        if c & 0x80 == 0 {
            return Ok(x);
        }
    }
    Err("nombre de longueur variable invalide".into())
}

fn texte(b: &[u8]) -> String {
    match std::str::from_utf8(b) {
        Ok(s) => s.trim().to_string(),
        // Vieux fichiers : Latin-1.
        Err(_) => b.iter().map(|&c| c as char).collect::<String>().trim().to_string(),
    }
}

pub fn lire(octets: &[u8]) -> Result<Morceau, String> {
    if octets.len() < 14 || &octets[0..4] != b"MThd" {
        // RIFF-MIDI (.rmi) : le SMF est dans le bloc « data ».
        if octets.len() > 20 && &octets[0..4] == b"RIFF" && &octets[8..12] == b"RMID" {
            if let Some(p) = octets.windows(4).position(|w| w == b"MThd") {
                return lire(&octets[p..]);
            }
        }
        return Err("ce n'est pas un fichier MIDI (en-tête MThd absent)".into());
    }
    let n_pistes = u16::from_be_bytes([octets[10], octets[11]]) as usize;
    let division = u16::from_be_bytes([octets[12], octets[13]]);
    if division & 0x8000 != 0 {
        return Err("fichiers MIDI à temps SMPTE non pris en charge".into());
    }
    let division = division.max(1) as i64;
    let mut lu = Lu { notes: HashMap::new(), programmes: HashMap::new(), volumes: HashMap::new(), pans: HashMap::new(), noms: HashMap::new(), tempos: Vec::new(), mesures: Vec::new(), armure: None, titre: None, auteur: None };
    let mut i = 8 + u32::from_be_bytes([octets[4], octets[5], octets[6], octets[7]]) as usize;
    let mut piste = 0usize;
    while i + 8 <= octets.len() && piste < n_pistes.max(1) + 64 {
        let id = &octets[i..i + 4];
        let n = u32::from_be_bytes([octets[i + 4], octets[i + 5], octets[i + 6], octets[i + 7]]) as usize;
        let fin = (i + 8 + n).min(octets.len());
        if id == b"MTrk" {
            lire_piste(&octets[i + 8..fin], piste, &mut lu)?;
            piste += 1;
        }
        i = i + 8 + n;
    }
    // Construction du morceau.
    let t = |tick: u64| -> Temps { Rational64::new(tick as i64, division) };
    let mut m = Morceau::default();
    lu.tempos.sort_by_key(|x| x.0);
    for (k, (tick, bpm)) in lu.tempos.iter().enumerate() {
        if *tick == 0 || k == 0 && *tick < division as u64 / 4 {
            m.tempo = *bpm;
        } else if m.tempos.last().is_none_or(|x| (x.1 - bpm).abs() > 1e-6) {
            m.tempos.push((t(*tick), *bpm));
        }
    }
    lu.mesures.sort_by_key(|x| x.0);
    for (tick, s) in &lu.mesures {
        if *tick == 0 {
            m.mesure = *s;
        } else if m.mesures.last().map(|x| x.1).unwrap_or(m.mesure) != *s {
            m.mesures.push((t(*tick), *s));
        }
    }
    let bemols = lu.armure.is_some_and(|(q, _)| q < 0);
    if let Some((q, mineur)) = lu.armure {
        let tonique = gamme::tonique_de_quintes(q as i32, mineur);
        m.tonalite = Some(Gamme::new(tonique.sans_octave(), gamme::type_par_nom(if mineur { "mineur" } else { "majeur" }).expect("type")));
    }
    m.titre = lu.titre.clone();
    m.compositeur = lu.auteur.clone();
    let mut cles: Vec<(usize, u8)> = lu.notes.keys().copied().collect();
    cles.sort();
    let plusieurs_canaux: HashMap<usize, usize> = cles.iter().fold(HashMap::new(), |mut h, (p, _)| {
        *h.entry(*p).or_default() += 1;
        h
    });
    for cle in cles {
        let notes = &lu.notes[&cle];
        if notes.is_empty() {
            continue;
        }
        let percussion = cle.1 == 9;
        let instr = if percussion { instrument::batterie() } else { instrument::gm(*lu.programmes.get(&cle).unwrap_or(&0)) };
        let mut nom = lu.noms.get(&cle.0).cloned().filter(|n| !n.is_empty()).unwrap_or_else(|| instr.nom.clone());
        if plusieurs_canaux.get(&cle.0).copied().unwrap_or(0) > 1 {
            nom = format!("{nom} ({})", instr.nom);
        }
        let mut p = Piste::new(&nom, instr);
        if let Some(v) = lu.volumes.get(&cle) {
            p.volume = *v as f64 / 100.0;
        }
        if let Some(v) = lu.pans.get(&cle) {
            p.pan = ((*v as f64 - 64.0) / 63.0).clamp(-1.0, 1.0);
        }
        for (d, f, note, vel, parole) in notes {
            let h = if percussion { Hauteur::depuis_midi(*note as i32, false) } else if lu.armure.is_some() { Hauteur::depuis_midi(*note as i32, bemols) } else { Hauteur::depuis_midi_usuel(*note as i32) };
            let mut e = Evenement::new(t(*d), t((*f).max(d + 1)) - t(*d), h, *vel as f32 / 127.0);
            e.parole = parole.clone();
            p.evenements.push(e);
        }
        p.trier();
        m.pistes.push(p);
    }
    if m.tonalite.is_none() && m.nb_notes() > 0 {
        // Sans armure : la tonalité la plus probable, pour l'orthographe.
        if let Some(g) = super::analyse::tonalite(&m) {
            let b = g.quintes() < 0;
            for p in m.pistes.iter_mut().filter(|p| !p.percussion()) {
                for e in &mut p.evenements {
                    e.note = Hauteur::depuis_midi(e.note.midi(), b);
                }
            }
        }
    }
    Ok(m)
}

fn lire_piste(b: &[u8], piste: usize, lu: &mut Lu) -> Result<(), String> {
    let mut i = 0;
    let mut tick: u64 = 0;
    let mut statut: u8 = 0;
    // Notes en cours : (canal, note) → (début, vélocité, parole).
    let mut ouvertes: HashMap<(u8, u8), Vec<NoteOuverte>> = HashMap::new();
    let mut pedale: [bool; 16] = [false; 16];
    let mut tenues: Vec<(u8, u8, u64, u8, Option<String>)> = Vec::new();
    let mut parole: Option<String> = None;
    let fermer = |lu: &mut Lu, canal: u8, note: u8, debut: u64, fin: u64, vel: u8, parole: Option<String>| {
        lu.notes.entry((piste, canal)).or_default().push((debut, fin, note, vel, parole));
    };
    while i < b.len() {
        tick += lire_vlq(b, &mut i)? as u64;
        let mut c = *b.get(i).ok_or("piste MIDI tronquée")?;
        if c & 0x80 != 0 {
            i += 1;
            if c < 0xF0 {
                statut = c;
            }
        } else {
            // Statut courant (running status).
            c = statut;
        }
        match c {
            0xFF => {
                let kind = *b.get(i).ok_or("méta-événement tronqué")?;
                i += 1;
                let n = lire_vlq(b, &mut i)? as usize;
                let d = b.get(i..i + n).ok_or("méta-événement tronqué")?;
                i += n;
                match kind {
                    0x03 if !d.is_empty() => {
                        let nom = texte(d);
                        if piste == 0 && lu.titre.is_none() {
                            lu.titre = Some(nom.clone());
                        }
                        lu.noms.insert(piste, nom);
                    }
                    0x02 => lu.auteur = Some(texte(d)),
                    0x05 => parole = Some(texte(d)),
                    0x51 if n == 3 => {
                        let us = ((d[0] as u32) << 16) | ((d[1] as u32) << 8) | d[2] as u32;
                        lu.tempos.push((tick, (60_000_000.0 / us.max(1) as f64 * 1000.0).round() / 1000.0));
                    }
                    0x58 if n >= 2 => lu.mesures.push((tick, (d[0] as u32, 1u32 << d[1].min(6)))),
                    0x59 if n >= 2 => {
                        if lu.armure.is_none() {
                            lu.armure = Some((d[0] as i8, d[1] != 0));
                        }
                    }
                    0x2F => break,
                    _ => {}
                }
            }
            0xF0 | 0xF7 => {
                let n = lire_vlq(b, &mut i)? as usize;
                i += n;
            }
            _ => {
                let canal = c & 0x0F;
                let donnees = match c & 0xF0 {
                    0xC0 | 0xD0 => 1,
                    0x80 | 0x90 | 0xA0 | 0xB0 | 0xE0 => 2,
                    _ => return Err(format!("octet d'état MIDI inattendu {c:#04x}")),
                };
                let d = b.get(i..i + donnees).ok_or("événement MIDI tronqué")?;
                i += donnees;
                match c & 0xF0 {
                    0x90 if d[1] > 0 => {
                        ouvertes.entry((canal, d[0])).or_default().push((tick, d[1], parole.take()));
                    }
                    0x80 | 0x90 => {
                        if let Some(v) = ouvertes.get_mut(&(canal, d[0])) {
                            if !v.is_empty() {
                                let (debut, vel, p) = v.remove(0);
                                if pedale[canal as usize] {
                                    tenues.push((canal, d[0], debut, vel, p));
                                } else {
                                    fermer(lu, canal, d[0], debut, tick, vel, p);
                                }
                            }
                        }
                    }
                    0xB0 => match d[0] {
                        7 => {
                            lu.volumes.entry((piste, canal)).or_insert(d[1]);
                        }
                        10 => {
                            lu.pans.entry((piste, canal)).or_insert(d[1]);
                        }
                        64 => {
                            let bas = d[1] >= 64;
                            if !bas && pedale[canal as usize] {
                                let (a_fermer, reste): (Vec<_>, Vec<_>) = tenues.drain(..).partition(|x| x.0 == canal);
                                tenues = reste;
                                for (cn, note, debut, vel, p) in a_fermer {
                                    fermer(lu, cn, note, debut, tick, vel, p);
                                }
                            }
                            pedale[canal as usize] = bas;
                        }
                        _ => {}
                    },
                    0xC0 => {
                        lu.programmes.entry((piste, canal)).or_insert(d[0]);
                    }
                    _ => {}
                }
            }
        }
    }
    // Notes jamais relâchées : jusqu'à la fin de la piste.
    for ((canal, note), v) in ouvertes {
        for (debut, vel, p) in v {
            fermer(lu, canal, note, debut, tick.max(debut + 1), vel, p);
        }
    }
    for (canal, note, debut, vel, p) in tenues {
        fermer(lu, canal, note, debut, tick.max(debut + 1), vel, p);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aller_retour() {
        let p = super::super::notation::lire("tempo:90 mesure:3/4 tonalite:fa_majeur sol | la:2 sib:1/2 do4:1/2 | fa3:3 |", &Default::default()).unwrap();
        let mut m = Morceau::default();
        let mut piste = Piste::new("chant", instrument::gm(73));
        piste.evenements = p.evenements.clone();
        piste.evenements[0].parole = Some("Au".into());
        m.pistes.push(piste);
        p.regler_morceau(&mut m);
        m.titre = Some("Essai".into());
        let o = ecrire(&m);
        let m2 = lire(&o).unwrap();
        assert_eq!(m2.tempo, 90.0);
        assert_eq!(m2.mesure, (3, 4));
        assert_eq!(m2.tonalite.as_ref().map(|g| g.nom()), Some("fa majeur".to_string()));
        assert_eq!(m2.titre.as_deref(), Some("Essai"));
        assert_eq!(m2.pistes.len(), 1);
        assert_eq!(m2.pistes[0].nom, "chant");
        assert_eq!(m2.pistes[0].instrument.programme, 73);
        let a: Vec<(Temps, Temps, String)> = m.pistes[0].evenements.iter().map(|e| (e.debut, e.duree, e.note.nom(false))).collect();
        let b: Vec<(Temps, Temps, String)> = m2.pistes[0].evenements.iter().map(|e| (e.debut, e.duree, e.note.nom(false))).collect();
        assert_eq!(a, b);
        assert_eq!(m2.pistes[0].evenements[0].parole.as_deref(), Some("Au"));
    }

    #[test]
    fn batterie_sur_le_canal_10() {
        let p = super::super::notation::lire("gc ch cc ch", &super::super::notation::Options { percussion: true, ..Default::default() }).unwrap();
        let mut m = Morceau::default();
        let mut piste = Piste::new("batterie", instrument::batterie());
        piste.evenements = p.evenements;
        m.pistes.push(piste);
        let m2 = lire(&ecrire(&m)).unwrap();
        assert!(m2.pistes[0].percussion());
        assert_eq!(m2.pistes[0].evenements.len(), 4);
    }
}
