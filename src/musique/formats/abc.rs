//! Notation ABC (2.1) : lecture et écriture.
//!
//! Lecture : en-têtes (X T C M L Q K V w), notes et altérations selon
//! l'armure, octaves ' et ,, durées, rythmes pointés > <, silences z x Z,
//! accords [CEG], liaisons, nolets (3 (p:q:r, ornements .HL!…!, nuances,
//! symboles d'accords "Am7", reprises |: :| et fins [1 [2, champs en ligne
//! [K:] [M:] [L:] [Q:] [V:], plusieurs voix, paroles w:, programmes MIDI.
//! Écriture : une voix ABC par voix de chaque piste, mêmes éléments.

use std::collections::HashMap;

use num_traits::{One, Signed, Zero};

use crate::musique::accord::{self, Accord};
use crate::musique::ecriture::{self, Alterations, Element};
use crate::musique::gamme::{self, Gamme};
use crate::musique::hauteur::Hauteur;
use crate::musique::morceau::{self, t, Articulation, Evenement, Morceau, Piste, Temps};
use crate::musique::synthe::instrument;

const LETTRES: [char; 7] = ['C', 'D', 'E', 'F', 'G', 'A', 'B'];

// ─── Écriture ────────────────────────────────────────────────────────────

/// Mode ABC d'une gamme (« », « m », « Dor »…) si elle est diatonique.
fn mode_abc(g: &Gamme) -> Option<&'static str> {
    let d: Vec<i32> = g.intervalles.iter().map(|i| i.demi_tons).collect();
    Some(match d.as_slice() {
        [0, 2, 4, 5, 7, 9, 11] => "",
        [0, 2, 3, 5, 7, 8, 10] => "m",
        [0, 2, 3, 5, 7, 9, 10] => "Dor",
        [0, 1, 3, 5, 7, 8, 10] => "Phr",
        [0, 2, 4, 6, 7, 9, 11] => "Lyd",
        [0, 2, 4, 5, 7, 9, 10] => "Mix",
        [0, 1, 3, 5, 6, 8, 10] => "Loc",
        // Mineurs harmonique et mélodique : armure de mineur.
        [0, 2, 3, 5, 7, 8, 11] | [0, 2, 3, 5, 7, 9, 11] => "m",
        _ => return None,
    })
}

fn nom_anglais(h: &Hauteur) -> String {
    let mut s = LETTRES[h.lettre as usize % 7].to_string();
    for _ in 0..h.alteration.max(0) {
        s.push('#');
    }
    for _ in 0..(-h.alteration).max(0) {
        s.push('b');
    }
    s
}

fn champ_k(m: &Morceau, percussion: bool) -> String {
    let mut k = match &m.tonalite {
        Some(g) => match mode_abc(g) {
            Some(mode) => format!("{}{}", nom_anglais(&g.tonique), mode),
            None => "C".into(),
        },
        None => "C".into(),
    };
    if percussion {
        k.push_str(" clef=perc");
    }
    k
}

/// Note ABC : altération (si nécessaire), lettre, octave.
fn note_abc(h: &Hauteur, alt: Option<i8>) -> String {
    let mut s = String::new();
    if let Some(a) = alt {
        match a {
            0 => s.push('='),
            a if a > 0 => s.push_str(&"^".repeat(a as usize)),
            a => s.push_str(&"_".repeat((-a) as usize)),
        }
    }
    let oct = h.octave.unwrap_or(4);
    let l = LETTRES[h.lettre as usize % 7];
    if oct >= 5 {
        s.push(l.to_ascii_lowercase());
        for _ in 5..oct {
            s.push('\'');
        }
    } else {
        s.push(l);
        for _ in oct..4 {
            s.push(',');
        }
    }
    s
}

/// Durée en unités `l` : « », « 2 », « / », « 3/2 »…
fn duree_abc(d: Temps, l: Temps) -> String {
    let r = (d / l).reduced();
    let (n, q) = (*r.numer(), *r.denom());
    match (n, q) {
        (1, 1) => String::new(),
        (n, 1) => n.to_string(),
        (1, 2) => "/".into(),
        (1, q) => format!("/{q}"),
        (n, q) => format!("{n}/{q}"),
    }
}

fn tempo_abc(bpm: f64) -> String {
    format!("1/4={}", crate::musique::fmt_nombre((bpm * 100.0).round() / 100.0))
}

fn nuance_abc(n: &str) -> Option<String> {
    let n = n.trim_end_matches('.');
    Some(match n {
        "ppp" | "pp" | "p" | "mp" | "mf" | "f" | "ff" | "fff" | "sfz" | "fp" => format!("!{n}!"),
        "cresc" => "!crescendo(!".into(),
        "dim" | "decresc" => "!diminuendo(!".into(),
        _ => return None,
    })
}

fn element_abc(e: &Element, l: Temps, alt: &mut Alterations, percussion: bool, liee_avant: &[i32]) -> String {
    let mut s = String::new();
    if let Some(n) = e.nuance.as_deref().and_then(nuance_abc) {
        s.push_str(&n);
    }
    if e.articulation.staccato {
        s.push('.');
    }
    if e.articulation.accent {
        s.push_str("!>!");
    }
    if e.articulation.tenuto {
        s.push_str("!tenuto!");
    }
    if e.articulation.point_orgue {
        s.push('H');
    }
    let d = duree_abc(e.figure.duree_ecrite(), l);
    if e.silence() {
        s.push(if e.invisible { 'x' } else { 'z' });
        s.push_str(&d);
        return s;
    }
    let notes: Vec<String> = e
        .notes
        .iter()
        .map(|h| {
            if percussion {
                note_abc(&Hauteur::depuis_midi(h.midi(), false), None)
            } else if liee_avant.contains(&h.midi()) && e.suite {
                alt.retenir(h);
                note_abc(h, None)
            } else {
                let a = alt.ecrire(h);
                note_abc(h, a)
            }
        })
        .map(|n| if e.lie { format!("{n}-") } else { n })
        .collect();
    if notes.len() == 1 {
        let n = &notes[0];
        // La liaison se met après la durée.
        let (corps, lie) = match n.strip_suffix('-') {
            Some(c) => (c.to_string(), "-"),
            None => (n.clone(), ""),
        };
        s.push_str(&corps);
        s.push_str(&d);
        s.push_str(lie);
    } else {
        s.push('[');
        for n in &notes {
            s.push_str(n.trim_end_matches('-'));
        }
        s.push(']');
        s.push_str(&d);
        if e.lie {
            s.push('-');
        }
    }
    s
}

pub fn ecrire(m: &Morceau) -> String {
    let mut s = String::new();
    s.push_str("X:1\n");
    s.push_str(&format!("T:{}\n", m.titre.clone().unwrap_or_else(|| "Sans titre".into())));
    if let Some(c) = &m.compositeur {
        s.push_str(&format!("C:{c}\n"));
    }
    s.push_str(&format!("M:{}/{}\n", m.mesure.0, m.mesure.1));
    // Unité : croche, ou double croche si le morceau en est plein.
    let l = t(1, 2);
    s.push_str("L:1/8\n");
    s.push_str(&format!("Q:{}\n", tempo_abc(m.tempo)));
    // Voix : une par voix de chaque piste.
    let mut voix_abc: Vec<(usize, usize, String)> = Vec::new();
    let toutes: Vec<Vec<ecriture::Mesure>> = (0..m.pistes.len()).map(|i| ecriture::mesures(m, i)).collect();
    for (ip, mes) in toutes.iter().enumerate() {
        let nb = mes.iter().map(|x| x.voix.len()).max().unwrap_or(1);
        for iv in 0..nb {
            voix_abc.push((ip, iv, format!("{}", voix_abc.len() + 1)));
        }
    }
    if voix_abc.len() > 1 {
        // Les voix d'une même piste sur une portée.
        let mut score = Vec::new();
        for ip in 0..m.pistes.len() {
            let v: Vec<&str> = voix_abc.iter().filter(|x| x.0 == ip).map(|x| x.2.as_str()).collect();
            score.push(if v.len() > 1 { format!("({})", v.join(" ")) } else { v.join(" ") });
        }
        s.push_str(&format!("%%score {}\n", score.join(" ")));
    }
    for (ip, iv, id) in &voix_abc {
        let p = &m.pistes[*ip];
        let nom = if *iv == 0 { p.nom.clone() } else { String::new() };
        let mut v = format!("V:{id}");
        if !nom.is_empty() {
            v.push_str(&format!(" name=\"{}\" snm=\"{}\"", nom.replace('"', "'"), nom.chars().take(4).collect::<String>().replace('"', "'")));
        }
        if p.percussion() {
            v.push_str(" clef=perc");
        } else if let Some((bas, _)) = morceau_ambitus(p) {
            if bas.midi() < 55 && *iv == 0 || p.cle.as_deref() == Some("fa") {
                v.push_str(" clef=bass");
            }
        }
        s.push_str(&v);
        s.push('\n');
    }
    s.push_str(&format!("K:{}\n", champ_k(m, false)));
    for (ip, iv, id) in &voix_abc {
        let p = &m.pistes[*ip];
        let percussion = p.percussion();
        if voix_abc.len() > 1 {
            s.push_str(&format!("V:{id}\n"));
        }
        if percussion {
            s.push_str("%%MIDI channel 10\n");
        } else {
            s.push_str(&format!("%%MIDI program {}\n", p.instrument.programme));
        }
        let mut alt = Alterations::new(if percussion { None } else { m.tonalite.as_ref() });
        let mut ligne = String::new();
        let mut paroles: Vec<String> = Vec::new();
        let mut a_des_paroles = false;
        let mut liees: Vec<i32> = Vec::new();
        let mesures = &toutes[*ip];
        for (k, mes) in mesures.iter().enumerate() {
            alt.nouvelle_mesure();
            if mes.nouvelle_signature && k > 0 {
                ligne.push_str(&format!("[M:{}/{}] ", mes.signature.0, mes.signature.1));
            }
            if let (Some(tp), true) = (mes.tempo, k > 0) {
                ligne.push_str(&format!("[Q:{}] ", tempo_abc(tp)));
            }
            let Some(elements) = mes.voix.get(*iv) else {
                // Voix absente de cette mesure : silence invisible.
                ligne.push_str(&format!("x{} | ", duree_abc(mes.duree, l)));
                continue;
            };
            let mut nolet_reste = 0usize;
            for (ie, e) in elements.iter().enumerate() {
                if *iv == 0 {
                    for (debut, a) in &mes.accords {
                        if *debut == e.debut {
                            ligne.push_str(&format!("\"{}\"", a.symbole(true)));
                        }
                    }
                }
                if let Some((n, q)) = e.nolet_debut {
                    let r = elements[ie..].iter().position(|x| x.nolet_fin).map(|p| p + 1).unwrap_or(1);
                    ligne.push_str(&format!("({n}:{q}:{r}"));
                    nolet_reste = r;
                }
                ligne.push_str(&element_abc(e, l, &mut alt, percussion, &liees));
                liees = if e.lie { e.notes.iter().map(|h| h.midi()).collect() } else { Vec::new() };
                nolet_reste = nolet_reste.saturating_sub(1);
                // Espaces : entre les temps (ligature des croches dans le temps).
                let fin = e.debut + e.duree - mes.debut;
                let p = ecriture::pulsation(mes.signature);
                if nolet_reste == 0 && ((fin % p).is_zero() || e.figure.base <= 2) {
                    ligne.push(' ');
                }
                if !e.silence() && !e.suite {
                    match &e.parole {
                        Some(sy) => {
                            a_des_paroles = true;
                            paroles.push(sy.replace(' ', "~"));
                        }
                        None => paroles.push("*".into()),
                    }
                }
            }
            let derniere = k + 1 == mesures.len();
            ligne.push_str(if derniere { "|]" } else { "| " });
            if (k + 1) % 4 == 0 || derniere {
                s.push_str(ligne.trim_end());
                s.push('\n');
                if a_des_paroles {
                    let mut w = String::from("w:");
                    for sy in &paroles {
                        if sy.ends_with('-') {
                            w.push(' ');
                            w.push_str(sy);
                        } else if w.ends_with('-') {
                            w.push_str(sy);
                        } else {
                            w.push(' ');
                            w.push_str(sy);
                        }
                    }
                    s.push_str(&w);
                    s.push('\n');
                }
                ligne.clear();
                paroles.clear();
                a_des_paroles = false;
            }
        }
    }
    s
}

fn morceau_ambitus(p: &Piste) -> Option<(Hauteur, Hauteur)> {
    let min = p.evenements.iter().min_by_key(|e| e.note.midi())?;
    let max = p.evenements.iter().max_by_key(|e| e.note.midi())?;
    Some((min.note, max.note))
}

// ─── Lecture ─────────────────────────────────────────────────────────────

#[derive(Clone, Debug, Default)]
struct Mesure {
    evenements: Vec<Evenement>,
    accords: Vec<(Temps, Accord)>,
    debut: Temps,
    duree: Temps,
    reprise_debut: bool,
    reprise_fin: Option<u32>,
    volta: Option<Vec<u32>>,
    double: bool,
    tempos: Vec<(Temps, f64)>,
    signatures: Vec<(Temps, (u32, u32))>,
}

#[derive(Clone, Debug)]
struct Voix {
    nom: String,
    programme: Option<u8>,
    percussion: bool,
    mesures: Vec<Mesure>,
    pos: Temps,
    /// Indices (mesure, événement) des notes de la dernière ligne, pour w:.
    ligne: Vec<(usize, usize)>,
    /// Altérations de la mesure en cours : (lettre, octave) → altération.
    alterations: HashMap<(u8, i32), i8>,
    /// Notes liées en attente : midi → (mesure, événement).
    liees: HashMap<i32, (usize, usize)>,
    unite: Temps,
    armure: [i8; 7],
    signature: (u32, u32),
    transposition: i32,
}

impl Voix {
    fn new(nom: &str, unite: Temps, armure: [i8; 7], signature: (u32, u32)) -> Self {
        Voix {
            nom: nom.to_string(),
            programme: None,
            percussion: false,
            mesures: vec![Mesure::default()],
            pos: Temps::zero(),
            ligne: Vec::new(),
            alterations: HashMap::new(),
            liees: HashMap::new(),
            unite,
            armure,
            signature,
            transposition: 0,
        }
    }

    fn mesure(&mut self) -> &mut Mesure {
        self.mesures.last_mut().expect("mesure")
    }

    fn barre(&mut self) {
        let pos = self.pos;
        let m = self.mesure();
        m.duree = pos - m.debut;
        let vide = m.duree.is_zero() && m.evenements.is_empty();
        if !vide {
            self.mesures.push(Mesure { debut: pos, ..Default::default() });
        }
        self.alterations.clear();
    }
}

/// Signature « 4/4 », « C », « C| », « 2+3/8 », « none ».
fn lire_m(v: &str) -> Option<(u32, u32)> {
    let v = v.trim();
    match v {
        "C" => return Some((4, 4)),
        "C|" => return Some((2, 2)),
        "none" | "" => return Some((4, 4)),
        _ => {}
    }
    let (n, d) = v.split_once('/')?;
    let n: u32 = n.trim().trim_matches(['(', ')']).split('+').map(|x| x.trim().parse::<u32>().ok()).sum::<Option<u32>>()?;
    let d: u32 = d.trim().parse().ok()?;
    (n > 0 && d > 0).then_some((n, d))
}

fn lire_fraction(v: &str) -> Option<Temps> {
    let v = v.trim();
    match v.split_once('/') {
        Some((a, b)) => {
            let a: i64 = a.trim().parse().ok()?;
            let b: i64 = b.trim().parse().ok()?;
            (b > 0).then(|| t(a, b))
        }
        None => v.parse::<i64>().ok().map(Temps::from_integer),
    }
}

/// Tempo en noires par minute : « 1/4=120 », « 3/8=60 », « 120 », « "Allegro" 1/4=132 ».
fn lire_q(v: &str, unite: Temps) -> Option<f64> {
    let mut v = v.to_string();
    while let Some(a) = v.find('"') {
        let b = v[a + 1..].find('"').map(|b| a + 1 + b + 1).unwrap_or(v.len());
        v.replace_range(a..b, "");
    }
    let v = v.trim();
    if v.is_empty() {
        return None;
    }
    match v.split_once('=') {
        Some((gauche, bpm)) => {
            let bpm: f64 = bpm.trim().parse().ok()?;
            // Plusieurs valeurs « 1/4 1/8=… » : additionnées.
            let mut total = Temps::zero();
            for x in gauche.split_whitespace() {
                total += match x {
                    "C" => t(1, 4),
                    _ => lire_fraction(x)?,
                };
            }
            if total.is_zero() {
                total = unite;
            }
            Some(bpm * morceau::reel(total * 4))
        }
        None => {
            let bpm: f64 = v.parse().ok()?;
            Some(bpm * morceau::reel(unite * 4))
        }
    }
}

/// Champ K: armure (altérations par lettre), tonalité, percussion.
fn lire_k(v: &str) -> ([i8; 7], Option<Gamme>, bool) {
    let mut armure = [0i8; 7];
    let mut percussion = false;
    let mots: Vec<&str> = v.split_whitespace().collect();
    let mut ton = None;
    let mut i = 0;
    if let Some(premier) = mots.first() {
        if *premier == "none" || premier.starts_with("clef=") {
            i = if *premier == "none" { 1 } else { 0 };
        } else if *premier == "HP" || *premier == "Hp" {
            armure[3] = 1;
            armure[0] = 1;
            i = 1;
        } else {
            // Tonique : lettre, # ou b, puis le mode (éventuellement collé).
            let p = *premier;
            let mut cs = p.chars();
            let lettre = cs.next().unwrap_or('C');
            let mut tonique = String::from(lettre);
            let reste: String = cs.collect();
            let mut mode = reste.as_str();
            if let Some(r) = mode.strip_prefix('#') {
                tonique.push('#');
                mode = r;
            } else if let Some(r) = mode.strip_prefix('b') {
                tonique.push('b');
                mode = r;
            }
            i = 1;
            if mode.is_empty() {
                if let Some(m2) = mots.get(1) {
                    if m2.len() >= 3 && !m2.starts_with(['^', '_', '=']) && !m2.contains('=') {
                        mode = m2;
                        i = 2;
                    }
                }
            }
            let mode_l = mode.to_lowercase();
            let nom_type = match &mode_l[..mode_l.len().min(3)] {
                "" | "maj" | "ion" => "majeur",
                "m" | "min" | "aeo" => "mineur",
                "dor" => "dorien",
                "phr" => "phrygien",
                "lyd" => "lydien",
                "mix" => "mixolydien",
                "loc" => "locrien",
                _ if mode_l.starts_with('m') => "mineur",
                _ => "majeur",
            };
            if let (Some((h, _)), Some(tt)) = (crate::musique::hauteur::lire_prefixe_sans_octave(&tonique), gamme::type_par_nom(nom_type)) {
                let g = Gamme::new(h.sans_octave(), tt);
                for n in g.armure() {
                    armure[n.lettre as usize % 7] = n.alteration;
                }
                ton = Some(g);
            }
        }
    }
    // Altérations explicites, « exp » (armure donnée en entier), clé.
    for m in &mots[i..] {
        if *m == "exp" {
            armure = [0; 7];
            continue;
        }
        if let Some(c) = m.strip_prefix("clef=") {
            percussion = c.starts_with("perc");
            continue;
        }
        if *m == "perc" {
            percussion = true;
            continue;
        }
        let alt: i8 = if m.starts_with("^^") { 2 } else if m.starts_with('^') { 1 } else if m.starts_with("__") { -2 } else if m.starts_with('_') { -1 } else if m.starts_with('=') { 0 } else { continue };
        if let Some(l) = m.trim_start_matches(['^', '_', '=']).chars().next() {
            if let Some(k) = LETTRES.iter().position(|x| *x == l.to_ascii_uppercase()) {
                armure[k] = alt;
            }
        }
    }
    (armure, ton, percussion)
}

struct Lecteur<'a> {
    c: Vec<char>,
    i: usize,
    _texte: &'a str,
}

impl Lecteur<'_> {
    fn voir(&self) -> Option<char> {
        self.c.get(self.i).copied()
    }
    fn voir_a(&self, k: usize) -> Option<char> {
        self.c.get(self.i + k).copied()
    }
    fn prendre(&mut self) -> Option<char> {
        let c = self.voir();
        self.i += 1;
        c
    }
    fn nombre(&mut self) -> Option<i64> {
        let d = self.i;
        while self.voir().is_some_and(|c| c.is_ascii_digit()) {
            self.i += 1;
        }
        if d == self.i { None } else { self.c[d..self.i].iter().collect::<String>().parse().ok() }
    }
    /// Durée : « 2 », « / », « // », « 3/2 », « /4 ».
    fn duree(&mut self) -> Temps {
        let n = self.nombre().unwrap_or(1);
        let mut d = Temps::from_integer(n.max(0));
        while self.voir() == Some('/') {
            self.i += 1;
            match self.nombre() {
                Some(q) if q > 0 => d /= q,
                _ => d /= 2,
            }
        }
        d
    }
}

fn nuance_de(dec: &str) -> Option<&'static str> {
    Some(match dec {
        "pppp" => "pppp",
        "ppp" => "ppp",
        "pp" => "pp",
        "p" => "p",
        "mp" => "mp",
        "mf" => "mf",
        "f" => "f",
        "ff" => "ff",
        "fff" => "fff",
        "ffff" => "ffff",
        "sfz" => "sfz",
        "fp" => "fp",
        "crescendo(" | "<(" => "cresc.",
        "diminuendo(" | ">(" => "dim.",
        _ => return None,
    })
}

/// Lit un morceau ABC (le premier morceau du fichier, ou le n-ième « X: »).
pub fn lire(texte: &str) -> Result<Morceau, String> {
    lire_numero(texte, None)
}

pub fn lire_numero(texte: &str, numero: Option<usize>) -> Result<Morceau, String> {
    // Choix du morceau : de « X:n » au suivant.
    let lignes: Vec<&str> = texte.lines().collect();
    let debuts: Vec<usize> = lignes.iter().enumerate().filter(|(_, l)| l.starts_with("X:")).map(|(i, _)| i).collect();
    let (a, b) = match (debuts.is_empty(), numero) {
        (true, _) => (0, lignes.len()),
        (false, None) => (debuts[0], debuts.get(1).copied().unwrap_or(lignes.len())),
        (false, Some(n)) => {
            let k = debuts
                .iter()
                .position(|&i| lignes[i][2..].trim().parse::<usize>().ok() == Some(n))
                .or_else(|| (n >= 1 && n <= debuts.len()).then(|| n - 1))
                .ok_or_else(|| format!("pas de morceau X:{n} dans ce fichier ({} morceaux)", debuts.len()))?;
            (debuts[k], debuts.get(k + 1).copied().unwrap_or(lignes.len()))
        }
    };
    let mut m = Morceau::default();
    let mut unite: Option<Temps> = None;
    let mut signature = (4u32, 4u32);
    let mut armure = [0i8; 7];
    let mut percussion_globale = false;
    let mut tempo_brut: Option<String> = None;
    let mut voix: Vec<Voix> = Vec::new();
    let mut courante = 0usize;
    let mut en_tete = true;
    let mut programme_global: Option<u8> = None;
    let mut infos_voix: HashMap<String, (String, bool)> = HashMap::new();
    let mut ids: Vec<String> = Vec::new();
    // Une ligne finie par « \ » continue sur la suivante.
    let mut texte_lignes: Vec<String> = Vec::new();
    let mut tampon = String::new();
    for l in &lignes[a..b] {
        let sans_commentaire = if l.starts_with("%%") { l.to_string() } else { couper_commentaire(l) };
        if let Some(x) = sans_commentaire.trim_end().strip_suffix('\\') {
            tampon.push_str(x);
            continue;
        }
        tampon.push_str(&sans_commentaire);
        texte_lignes.push(std::mem::take(&mut tampon));
    }
    if !tampon.is_empty() {
        texte_lignes.push(tampon);
    }
    let unite_de = |u: Option<Temps>, s: (u32, u32)| -> Temps {
        u.unwrap_or_else(|| if (s.0 as f64 / s.1 as f64) < 0.75 { t(1, 4) } else { t(1, 2) })
    };
    let mut triolet: Option<(Temps, usize)> = None;
    for brute in &texte_lignes {
        let ligne = brute.trim_end();
        if ligne.trim().is_empty() {
            continue;
        }
        if let Some(d) = ligne.strip_prefix("%%") {
            let mots: Vec<&str> = d.split_whitespace().collect();
            if mots.first() == Some(&"MIDI") {
                match (mots.get(1).copied(), mots.get(2).and_then(|x| x.parse::<i64>().ok())) {
                    (Some("program"), Some(p)) => {
                        // « %%MIDI program [canal] n »
                        let p = mots.get(3).and_then(|x| x.parse::<i64>().ok()).unwrap_or(p);
                        let p = p.clamp(0, 127) as u8;
                        if en_tete || voix.is_empty() {
                            programme_global = Some(p);
                        } else {
                            voix[courante].programme = Some(p);
                        }
                    }
                    (Some("channel"), Some(10)) => {
                        if en_tete || voix.is_empty() {
                            percussion_globale = true;
                        } else {
                            voix[courante].percussion = true;
                        }
                    }
                    _ => {}
                }
            }
            continue;
        }
        let b0 = ligne.as_bytes();
        let champ = b0.len() >= 2 && b0[1] == b':' && b0[0].is_ascii_alphabetic() && !(b0[0] == b'|' );
        if champ && !matches!(b0[0], b'|') {
            let (k, v) = (b0[0] as char, ligne[2..].trim());
            match k {
                'X' => {}
                'T' => {
                    // « Sans titre » : ce que Fari écrit faute de titre.
                    if m.titre.is_none() && !v.is_empty() && v != "Sans titre" {
                        m.titre = Some(v.to_string());
                    }
                }
                'C' => m.compositeur = Some(v.to_string()),
                'M' => {
                    if let Some(s) = lire_m(v) {
                        signature = s;
                        if en_tete {
                            m.mesure = s;
                        } else if let Some(vx) = voix.get_mut(courante) {
                            vx.signature = s;
                            let pos = vx.pos;
                            vx.mesure().signatures.push((pos, s));
                        }
                    }
                }
                'L' => {
                    if let Some(u) = lire_fraction(v) {
                        let u = u * 4;
                        unite = Some(u);
                        if let Some(vx) = voix.get_mut(courante).filter(|_| !en_tete) {
                            vx.unite = u;
                        }
                    }
                }
                'Q' => {
                    if en_tete {
                        tempo_brut = Some(v.to_string());
                    } else if let Some(bpm) = lire_q(v, unite_de(unite, signature)) {
                        if let Some(vx) = voix.get_mut(courante) {
                            let pos = vx.pos;
                            vx.mesure().tempos.push((pos, bpm));
                        }
                    }
                }
                'K' => {
                    let (a2, ton, perc) = lire_k(v);
                    armure = a2;
                    if en_tete {
                        m.tonalite = ton;
                        percussion_globale |= perc;
                        en_tete = false;
                        if let Some(q) = &tempo_brut {
                            if let Some(bpm) = lire_q(q, unite_de(unite, signature)) {
                                m.tempo = bpm;
                            }
                        }
                    } else if let Some(vx) = voix.get_mut(courante) {
                        vx.armure = a2;
                        vx.percussion |= perc;
                    }
                }
                'V' => {
                    let mut mots = v.split_whitespace();
                    let id = mots.next().unwrap_or("1").to_string();
                    let reste: String = mots.collect::<Vec<_>>().join(" ");
                    let nom = attribut(&reste, &["name", "nm"]).unwrap_or_default();
                    let perc = attribut(&reste, &["clef"]).is_some_and(|c| c.starts_with("perc")) || reste.split_whitespace().any(|w| w == "perc");
                    if en_tete {
                        infos_voix.insert(id.clone(), (nom.clone(), perc));
                        if !ids.contains(&id) {
                            ids.push(id);
                        }
                        continue;
                    }
                    let k = match ids.iter().position(|x| *x == id) {
                        Some(k) if k < voix.len() => k,
                        _ => {
                            if !ids.contains(&id) {
                                ids.push(id.clone());
                            }
                            let (n0, p0) = infos_voix.get(&id).cloned().unwrap_or_default();
                            let mut nv = Voix::new(if nom.is_empty() { &n0 } else { &nom }, unite_de(unite, signature), armure, signature);
                            nv.percussion = percussion_globale || p0 || perc;
                            nv.programme = programme_global;
                            // Créer les voix déclarées dans l'ordre.
                            while voix.len() < ids.iter().position(|x| *x == id).unwrap_or(0) {
                                let idp = ids[voix.len()].clone();
                                let (np, pp) = infos_voix.get(&idp).cloned().unwrap_or_default();
                                let mut v2 = Voix::new(&np, unite_de(unite, signature), armure, signature);
                                v2.percussion = percussion_globale || pp;
                                v2.programme = programme_global;
                                voix.push(v2);
                            }
                            voix.push(nv);
                            voix.len() - 1
                        }
                    };
                    if !nom.is_empty() {
                        voix[k].nom = nom;
                    }
                    voix[k].percussion |= perc;
                    courante = k;
                }
                'w' => {
                    if let Some(vx) = voix.get_mut(courante) {
                        poser_paroles(vx, v);
                    }
                }
                _ => {}
            }
            continue;
        }
        if en_tete {
            // Corps sans K: : on commence quand même.
            en_tete = false;
            if let Some(q) = &tempo_brut {
                if let Some(bpm) = lire_q(q, unite_de(unite, signature)) {
                    m.tempo = bpm;
                }
            }
        }
        if voix.is_empty() {
            let id = ids.first().cloned().unwrap_or_else(|| "1".into());
            let (n0, p0) = infos_voix.get(&id).cloned().unwrap_or_default();
            let mut v = Voix::new(&n0, unite_de(unite, signature), armure, signature);
            v.percussion = percussion_globale || p0;
            v.programme = programme_global;
            if ids.is_empty() {
                ids.push(id);
            }
            voix.push(v);
            courante = 0;
        }
        voix[courante].ligne.clear();
        lire_ligne(ligne, &mut voix, &mut courante, &ids, &infos_voix, unite_de(unite, signature), &mut triolet)?;
    }
    if voix.is_empty() {
        return Err("aucune note dans ce texte ABC".into());
    }
    // Mesures finales, reprises jouées, pistes.
    let mut anacrouse = None;
    for (iv, mut v) in voix.into_iter().enumerate() {
        v.barre();
        let pos = v.pos;
        if let Some(der) = v.mesures.last_mut() {
            if der.evenements.is_empty() && der.debut == pos {
                v.mesures.pop();
            }
        }
        if iv == 0 {
            if let Some(premiere) = v.mesures.first() {
                let d = morceau::duree_mesure(m.mesure);
                if premiere.duree < d && premiere.duree > Temps::zero() && v.mesures.len() > 1 {
                    anacrouse = Some(premiere.duree);
                }
            }
        }
        let ordre = ordre_de_jeu(&v.mesures);
        let instr = if v.percussion { instrument::batterie() } else { instrument::gm(v.programme.unwrap_or(0)) };
        let nom = if v.nom.is_empty() { if v.percussion { "batterie".to_string() } else { instr.nom.clone() } } else { v.nom.clone() };
        let mut p = Piste::new(&nom, instr);
        let mut pos = Temps::zero();
        for &k in &ordre {
            let mes = &v.mesures[k];
            for e in &mes.evenements {
                let mut e = e.clone();
                e.debut = e.debut - mes.debut + pos;
                p.evenements.push(e);
            }
            for (x, a) in &mes.accords {
                p.accords.push((*x - mes.debut + pos, a.clone()));
            }
            if iv == 0 {
                for (x, bpm) in &mes.tempos {
                    if !(x.is_zero() && pos.is_zero()) {
                        m.tempos.push((*x - mes.debut + pos, *bpm));
                    } else {
                        m.tempo = *bpm;
                    }
                }
                for (x, s) in &mes.signatures {
                    m.mesures.push((*x - mes.debut + pos, *s));
                }
            }
            pos += mes.duree;
        }
        p.trier();
        if iv == 0 {
            m.longueur = Some(pos);
        }
        if !p.evenements.is_empty() || iv == 0 {
            m.pistes.push(p);
        }
    }
    m.anacrouse = anacrouse.unwrap_or_default();
    m.mesures.dedup_by(|a, b| a.1 == b.1);
    if m.mesures.first().is_some_and(|x| x.0.is_zero()) {
        m.mesure = m.mesures.remove(0).1;
    }
    Ok(m)
}

fn couper_commentaire(l: &str) -> String {
    // « % » hors des chaînes "…" ; « \% » est un pourcent.
    let mut s = String::new();
    let mut dans = false;
    let mut prec = ' ';
    for c in l.chars() {
        if c == '"' {
            dans = !dans;
        }
        if c == '%' && !dans && prec != '\\' {
            break;
        }
        s.push(c);
        prec = c;
    }
    s
}

fn attribut(texte: &str, cles: &[&str]) -> Option<String> {
    for cle in cles {
        let motif = format!("{cle}=");
        let mut debut = 0;
        while let Some(i) = texte[debut..].find(&motif) {
            let i = debut + i;
            // Début de mot.
            if i == 0 || texte[..i].ends_with(' ') {
                let r = &texte[i + motif.len()..];
                if let Some(r) = r.strip_prefix('"') {
                    return Some(r.split('"').next().unwrap_or("").to_string());
                }
                return Some(r.split_whitespace().next().unwrap_or("").to_string());
            }
            debut = i + motif.len();
        }
    }
    None
}

/// Paroles « w: » sur les notes de la dernière ligne de la voix.
fn poser_paroles(v: &mut Voix, texte: &str) {
    let mut syllabes: Vec<Option<String>> = Vec::new();
    let mut mot = String::new();
    let mut chars = texte.chars().peekable();
    let pousser = |mot: &mut String, syllabes: &mut Vec<Option<String>>, suffixe: &str| {
        if !mot.is_empty() {
            syllabes.push(Some(format!("{}{suffixe}", mot.replace('~', " "))));
            mot.clear();
        }
    };
    while let Some(c) = chars.next() {
        match c {
            ' ' | '\t' => pousser(&mut mot, &mut syllabes, ""),
            '-' => {
                if mot.is_empty() {
                    // « - » seul : la syllabe précédente continue (note sans syllabe).
                    syllabes.push(None);
                } else {
                    pousser(&mut mot, &mut syllabes, "-");
                }
            }
            '_' => {
                pousser(&mut mot, &mut syllabes, "");
                syllabes.push(None);
            }
            '*' => {
                pousser(&mut mot, &mut syllabes, "");
                syllabes.push(None);
            }
            '|' => pousser(&mut mot, &mut syllabes, ""),
            '\\' => {
                if let Some(n) = chars.next() {
                    mot.push(n);
                }
            }
            c => mot.push(c),
        }
    }
    pousser(&mut mot, &mut syllabes, "");
    let notes = v.ligne.clone();
    for ((im, ie), sy) in notes.iter().zip(syllabes) {
        if let Some(s) = sy {
            if let Some(e) = v.mesures.get_mut(*im).and_then(|m| m.evenements.get_mut(*ie)) {
                e.parole = Some(s);
            }
        }
    }
}

fn ordre_de_jeu(mesures: &[Mesure]) -> Vec<usize> {
    let r: Vec<super::Reprise> = mesures
        .iter()
        .map(|m| super::Reprise { debut: m.reprise_debut, fin: m.reprise_fin, volta: m.volta.clone(), double: m.double })
        .collect();
    super::ordre_de_jeu(&r)
}

#[allow(clippy::too_many_arguments)]
fn lire_ligne(ligne: &str, voix: &mut Vec<Voix>, courante: &mut usize, ids: &[String], infos: &HashMap<String, (String, bool)>, unite_defaut: Temps, triolet: &mut Option<(Temps, usize)>) -> Result<(), String> {
    let mut l = Lecteur { c: ligne.chars().collect(), i: 0, _texte: ligne };
    let mut articulation = Articulation::default();
    let mut nuance: Option<String> = None;
    let mut accord_symbole: Option<Accord> = None;
    // Rythme pointé en attente pour la note suivante.
    let mut facteur_suivant: Option<Temps> = None;
    let mut derniere: Option<(usize, usize, usize)> = None; // (mesure, premier événement, nb)
    while let Some(c) = l.voir() {
        match c {
            ' ' | '\t' | '`' | '$' | 'y' => {
                l.i += 1;
            }
            '"' => {
                l.i += 1;
                let mut s = String::new();
                while let Some(x) = l.prendre() {
                    if x == '"' {
                        break;
                    }
                    s.push(x);
                }
                if !s.starts_with(['^', '_', '<', '>', '@']) {
                    accord_symbole = accord::lire(s.split(['(', ' ']).next().unwrap_or(&s));
                }
            }
            '!' | '+' => {
                // Ornement « !…! » ; « + » ancien style.
                let fin_c = c;
                let d = l.i;
                l.i += 1;
                let mut s = String::new();
                let mut ferme = false;
                while let Some(x) = l.prendre() {
                    if x == fin_c {
                        ferme = true;
                        break;
                    }
                    s.push(x);
                }
                if !ferme {
                    l.i = d + 1;
                    continue;
                }
                match s.as_str() {
                    "staccato" | "." => articulation.staccato = true,
                    ">" | "accent" | "emphasis" => articulation.accent = true,
                    "tenuto" => articulation.tenuto = true,
                    "fermata" | "invertedfermata" => articulation.point_orgue = true,
                    autre => {
                        if let Some(n) = nuance_de(autre) {
                            nuance = Some(n.to_string());
                        }
                    }
                }
            }
            '.' => {
                articulation.staccato = true;
                l.i += 1;
            }
            'H' => {
                articulation.point_orgue = true;
                l.i += 1;
            }
            'L' => {
                articulation.accent = true;
                l.i += 1;
            }
            '~' | 'T' | 'M' | 'P' | 'S' | 'O' | 'R' | 'J' | 'u' | 'v' => {
                l.i += 1;
            }
            '{' => {
                // Appogiatures : ignorées (sans durée).
                while let Some(x) = l.prendre() {
                    if x == '}' {
                        break;
                    }
                }
            }
            '(' => {
                l.i += 1;
                if l.voir().is_some_and(|x| x.is_ascii_digit()) {
                    let p = l.nombre().unwrap_or(3);
                    let mut q = None;
                    let mut r = None;
                    if l.voir() == Some(':') {
                        l.i += 1;
                        q = l.nombre();
                        if l.voir() == Some(':') {
                            l.i += 1;
                            r = l.nombre();
                        }
                    }
                    let v = &voix[*courante];
                    let compose = v.signature.1 == 8 && v.signature.0.is_multiple_of(3);
                    let q = q.unwrap_or(match p {
                        2 | 4 | 8 => 3,
                        3 | 6 => 2,
                        _ => {
                            if compose {
                                3
                            } else {
                                2
                            }
                        }
                    });
                    *triolet = Some((t(q, p.max(1)), r.unwrap_or(p).max(1) as usize));
                }
            }
            ')' => {
                l.i += 1;
            }
            '[' => {
                // Champ en ligne [K:…], fin [1, ou accord [CEG].
                if l.voir_a(1).is_some_and(|x| x.is_ascii_alphabetic()) && l.voir_a(2) == Some(':') {
                    let k = l.voir_a(1).unwrap_or(' ');
                    l.i += 3;
                    let mut v = String::new();
                    while let Some(x) = l.prendre() {
                        if x == ']' {
                            break;
                        }
                        v.push(x);
                    }
                    champ_en_ligne(k, v.trim(), voix, courante, ids, infos, unite_defaut);
                    continue;
                }
                if l.voir_a(1).is_some_and(|x| x.is_ascii_digit()) {
                    l.i += 1;
                    let fins = lire_fins(&mut l);
                    voix[*courante].mesure().volta = Some(fins);
                    continue;
                }
                if l.voir_a(1) == Some('|') {
                    // « [| » : barre épaisse.
                    l.i += 2;
                    voix[*courante].barre();
                    voix[*courante].mesures.last_mut().expect("mesure").double = false;
                    continue;
                }
                l.i += 1;
                let mut notes = Vec::new();
                let mut d_int = None;
                let mut liees_int = Vec::new();
                while let Some(x) = l.voir() {
                    if x == ']' {
                        l.i += 1;
                        break;
                    }
                    if x == '-' {
                        l.i += 1;
                        if let Some(&n) = notes.last() {
                            liees_int.push(n);
                        }
                        continue;
                    }
                    match lire_note(&mut l, &mut voix[*courante]) {
                        Some((h, d)) => {
                            if d_int.is_none() {
                                d_int = Some(d);
                            }
                            notes.push(h);
                        }
                        None => {
                            l.i += 1;
                        }
                    }
                }
                let d_ext = l.duree();
                let mut d = d_int.unwrap_or(Temps::one()) * d_ext;
                let lie = l.voir() == Some('-');
                if lie {
                    l.i += 1;
                }
                d = appliquer_rythme(&mut l, d, &mut facteur_suivant, triolet);
                let v = &mut voix[*courante];
                derniere = Some(ajouter(v, &notes, d * v.unite, &mut articulation, &mut nuance, &mut accord_symbole, lie, &liees_int));
            }
            '|' | ':' => {
                lire_barre(&mut l, &mut voix[*courante]);
            }
            '>' | '<' => {
                // Rythme pointé entre deux notes : ajuste la précédente.
                let mut n = 0;
                while l.voir() == Some(c) {
                    n += 1;
                    l.i += 1;
                }
                let k = (1..=n).fold(Temps::zero(), |s, j| s + t(1, 1 << j));
                let (long, court) = (Temps::one() + k, Temps::one() - k);
                let (avant, apres) = if c == '>' { (long, court) } else { (court, long) };
                if let Some((im, ie, nb)) = derniere {
                    let v = &mut voix[*courante];
                    let mut delta = Temps::zero();
                    if let Some(mes) = v.mesures.get_mut(im) {
                        for e in mes.evenements.iter_mut().skip(ie).take(nb) {
                            let nd = e.duree * avant;
                            delta = nd - e.duree;
                            e.duree = nd;
                        }
                    }
                    v.pos += delta;
                }
                facteur_suivant = Some(apres);
            }
            'z' | 'x' | 'Z' | 'X' => {
                l.i += 1;
                let mut d = l.duree();
                let v = &mut voix[*courante];
                if c == 'Z' || c == 'X' {
                    // Mesures entières de silence.
                    let n = d.to_integer().max(1);
                    let dm = morceau::duree_mesure(v.signature);
                    for k in 0..n {
                        v.pos += dm;
                        if k + 1 < n {
                            v.barre();
                        }
                    }
                    continue;
                }
                d = appliquer_rythme(&mut l, d, &mut facteur_suivant, triolet);
                let v = &mut voix[*courante];
                v.pos += d * v.unite;
                articulation = Articulation::default();
            }
            '\\' => {
                l.i += 1;
            }
            _ => {
                let debut = l.i;
                match lire_note(&mut l, &mut voix[*courante]) {
                    Some((h, d)) => {
                        let lie = l.voir() == Some('-');
                        if lie {
                            l.i += 1;
                        }
                        let d = appliquer_rythme(&mut l, d, &mut facteur_suivant, triolet);
                        let v = &mut voix[*courante];
                        derniere = Some(ajouter(v, &[h], d * v.unite, &mut articulation, &mut nuance, &mut accord_symbole, lie, &[]));
                    }
                    None => {
                        l.i = debut + 1;
                    }
                }
            }
        }
    }
    Ok(())
}

fn appliquer_rythme(l: &mut Lecteur, d: Temps, facteur: &mut Option<Temps>, triolet: &mut Option<(Temps, usize)>) -> Temps {
    let _ = l;
    let mut d = d;
    if let Some(f) = facteur.take() {
        d *= f;
    }
    if let Some((k, n)) = triolet.as_mut() {
        d *= *k;
        *n -= 1;
        if *n == 0 {
            *triolet = None;
        }
    }
    d
}

fn lire_fins(l: &mut Lecteur) -> Vec<u32> {
    // « 1 », « 1,3 », « 1-3 ».
    let mut v = Vec::new();
    while let Some(a) = l.nombre() {
        if l.voir() == Some('-') {
            l.i += 1;
            let b = l.nombre().unwrap_or(a);
            for k in a..=b {
                v.push(k as u32);
            }
        } else {
            v.push(a as u32);
        }
        if l.voir() == Some(',') {
            l.i += 1;
            continue;
        }
        break;
    }
    if v.is_empty() {
        v.push(1);
    }
    v
}

fn lire_barre(l: &mut Lecteur, v: &mut Voix) {
    // Barres : | || |] [| |: :| :: :|: |1 :|2 …
    let mut s = String::new();
    while let Some(c) = l.voir() {
        if matches!(c, '|' | ':' | ']') || (c == '[' && s.ends_with('|') && l.voir_a(1).is_some_and(|x| !x.is_ascii_digit())) {
            // « |] » oui, mais pas « |[K:… » ni « |[1 ».
            if c == ']' && !s.ends_with('|') {
                break;
            }
            if c == '[' {
                break;
            }
            s.push(c);
            l.i += 1;
        } else {
            break;
        }
    }
    let fin_reprise = s.starts_with(':');
    let debut_reprise = s.ends_with(':') && s.contains('|') || s == "::";
    let double = s.contains("||") || s.contains("|]") || s.contains("[|");
    if s == ":" {
        // « : » seul (hors barre) : ignoré.
        return;
    }
    if fin_reprise {
        let n = s.chars().take_while(|c| *c == ':').count() as u32;
        v.mesure().reprise_fin = Some(if n > 1 { n + 1 } else { 0 });
    }
    if double {
        v.mesure().double = true;
    }
    v.barre();
    if debut_reprise || s == "::" || s == ":|:" || s == ":||:" {
        v.mesure().reprise_debut = true;
    }
    // Fin alternative juste après la barre : « |1 », « :|2 ».
    if l.voir().is_some_and(|c| c.is_ascii_digit()) {
        let fins = lire_fins(l);
        v.mesure().volta = Some(fins);
    } else if l.voir() == Some('[') && l.voir_a(1).is_some_and(|c| c.is_ascii_digit()) {
        l.i += 1;
        let fins = lire_fins(l);
        v.mesure().volta = Some(fins);
    }
}

fn champ_en_ligne(k: char, v: &str, voix: &mut Vec<Voix>, courante: &mut usize, ids: &[String], infos: &HashMap<String, (String, bool)>, unite_defaut: Temps) {
    match k {
        'K' => {
            let (a, _, perc) = lire_k(v);
            if let Some(vx) = voix.get_mut(*courante) {
                vx.armure = a;
                vx.percussion |= perc;
            }
        }
        'M' => {
            if let (Some(s), Some(vx)) = (lire_m(v), voix.get_mut(*courante)) {
                vx.signature = s;
                let pos = vx.pos;
                vx.mesure().signatures.push((pos, s));
            }
        }
        'L' => {
            if let (Some(u), Some(vx)) = (lire_fraction(v), voix.get_mut(*courante)) {
                vx.unite = u * 4;
            }
        }
        'Q' => {
            if let Some(vx) = voix.get_mut(*courante) {
                if let Some(bpm) = lire_q(v, vx.unite) {
                    let pos = vx.pos;
                    vx.mesure().tempos.push((pos, bpm));
                }
            }
        }
        'V' => {
            let id = v.split_whitespace().next().unwrap_or("1");
            if let Some(k) = ids.iter().position(|x| x == id).filter(|k| *k < voix.len()) {
                *courante = k;
            } else {
                let (n0, p0) = infos.get(id).cloned().unwrap_or_default();
                let base = voix.first().map(|x| (x.armure, x.signature)).unwrap_or(([0; 7], (4, 4)));
                let mut nv = Voix::new(&n0, unite_defaut, base.0, base.1);
                nv.percussion = p0;
                voix.push(nv);
                *courante = voix.len() - 1;
            }
        }
        _ => {}
    }
}

/// Note ABC : altérations, lettre, octave, durée (relative à l'unité).
fn lire_note(l: &mut Lecteur, v: &mut Voix) -> Option<(Hauteur, Temps)> {
    let debut = l.i;
    let mut alt: Option<i8> = None;
    loop {
        match l.voir()? {
            '^' => {
                alt = Some(alt.unwrap_or(0).max(0) + 1);
                l.i += 1;
            }
            '_' => {
                alt = Some(alt.unwrap_or(0).min(0) - 1);
                l.i += 1;
            }
            '=' => {
                alt = Some(0);
                l.i += 1;
            }
            _ => break,
        }
    }
    let c = l.voir()?;
    let (lettre, mut octave) = match c {
        'A'..='G' => (LETTRES.iter().position(|x| *x == c)? as u8, 4),
        'a'..='g' => (LETTRES.iter().position(|x| *x == c.to_ascii_uppercase())? as u8, 5),
        _ => {
            l.i = debut;
            return None;
        }
    };
    l.i += 1;
    loop {
        match l.voir() {
            Some('\'') => {
                octave += 1;
                l.i += 1;
            }
            Some(',') => {
                octave -= 1;
                l.i += 1;
            }
            _ => break,
        }
    }
    let d = l.duree();
    let cle = (lettre, octave);
    let alteration = match alt {
        Some(a) => {
            v.alterations.insert(cle, a);
            a
        }
        None => v.alterations.get(&cle).copied().unwrap_or(v.armure[lettre as usize]),
    };
    let mut h = Hauteur { lettre, alteration, octave: Some(octave), cents: 0.0 };
    if v.transposition != 0 {
        h = Hauteur::depuis_midi(h.midi() + v.transposition, false);
    }
    Some((h, d))
}

#[allow(clippy::too_many_arguments)]
fn ajouter(v: &mut Voix, notes: &[Hauteur], d: Temps, art: &mut Articulation, nuance: &mut Option<String>, symbole: &mut Option<Accord>, lie: bool, liees_int: &[Hauteur]) -> (usize, usize, usize) {
    let pos = v.pos;
    let im = v.mesures.len() - 1;
    if let Some(a) = symbole.take() {
        v.mesure().accords.push((pos, a));
    }
    let force = nuance.as_deref().and_then(crate::musique::notation::force_nuance).unwrap_or(0.7);
    let premier = v.mesures[im].evenements.len();
    let mut nb = 0;
    let mut nouvelles_liees: HashMap<i32, (usize, usize)> = HashMap::new();
    for (k, h) in notes.iter().enumerate() {
        let midi = h.midi();
        // Suite d'une note liée : on allonge la première.
        if let Some((jm, je)) = v.liees.remove(&midi) {
            if let Some(e) = v.mesures.get_mut(jm).and_then(|m| m.evenements.get_mut(je)) {
                if e.fin() == pos {
                    e.duree += d;
                    if lie || liees_int.iter().any(|x| x.midi() == midi) {
                        nouvelles_liees.insert(midi, (jm, je));
                    }
                    continue;
                }
            }
        }
        let mut e = Evenement::new(pos, d, *h, force);
        e.articulation = *art;
        if k == 0 {
            e.nuance = nuance.clone();
        }
        let ie = v.mesures[im].evenements.len();
        v.mesures[im].evenements.push(e);
        nb += 1;
        v.ligne.push((im, ie));
        if lie || liees_int.iter().any(|x| x.midi() == midi) {
            nouvelles_liees.insert(midi, (im, ie));
        }
    }
    v.liees = nouvelles_liees;
    v.pos += d;
    *art = Articulation::default();
    *nuance = None;
    let _ = d.is_positive();
    (im, premier, nb)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn noms(m: &Morceau, piste: usize) -> Vec<String> {
        m.pistes[piste].evenements.iter().map(|e| format!("{}:{}", e.note.nom(false), e.duree)).collect()
    }

    #[test]
    fn lecture_simple() {
        let m = lire("X:1\nT:Au clair de la lune\nM:4/4\nL:1/4\nQ:1/4=100\nK:C\nCCCD|E2D2|CEDD|C4|]\nw:Au clair de la lu-ne mon a-mi Pier-rot\n").unwrap();
        assert_eq!(m.titre.as_deref(), Some("Au clair de la lune"));
        assert_eq!(m.tempo, 100.0);
        assert_eq!(noms(&m, 0)[..5], ["do3:1", "do3:1", "do3:1", "ré3:1", "mi3:2"]);
        assert_eq!(m.pistes[0].evenements[4].parole.as_deref(), Some("lu-"));
        assert_eq!(m.pistes[0].evenements[5].parole.as_deref(), Some("ne"));
    }

    #[test]
    fn armure_alterations_et_rythmes() {
        let m = lire("X:1\nM:6/8\nL:1/8\nK:D\nF G ^G =F | A>B c2- c/c/ | (3def z3 |]").unwrap();
        let n = noms(&m, 0);
        assert_eq!(n[0], "fa#3:1/2");
        assert_eq!(n[2], "sol#3:1/2");
        assert_eq!(n[3], "fa3:1/2");
        assert_eq!(n[4], "la3:3/4");
        assert_eq!(n[5], "si3:1/4");
        assert_eq!(n[6], "do#4:5/4");
        assert_eq!(n[8], "ré4:1/3");
    }

    #[test]
    fn reprises_et_fins() {
        let m = lire("X:1\nL:1/4\nK:C\n|:C4|[1D4:|[2E4|]").unwrap();
        assert_eq!(noms(&m, 0), ["do3:4", "ré3:4", "do3:4", "mi3:4"]);
        let m = lire("X:1\nL:1/4\nK:C\nG4|:C4|D4:|E4|]").unwrap();
        assert_eq!(noms(&m, 0), ["sol3:4", "do3:4", "ré3:4", "do3:4", "ré3:4", "mi3:4"]);
    }

    #[test]
    fn accords_et_voix() {
        let m = lire("X:1\nL:1/4\nV:1 name=\"Chant\"\nV:2 name=\"Basse\" clef=bass\nK:G\nV:1\n\"G\"[GBd]2 \"D7\"A2|\nV:2\nG,,4|\n").unwrap();
        assert_eq!(m.pistes.len(), 2);
        assert_eq!(m.pistes[0].nom, "Chant");
        assert_eq!(m.pistes[0].evenements.len(), 4);
        assert_eq!(m.pistes[0].accords.len(), 2);
        assert_eq!(m.pistes[1].evenements[0].note.nom(false), "sol1");
    }

    #[test]
    fn ecriture_relue() {
        let p = crate::musique::notation::lire("tempo:90 mesure:3/4 tonalite:ré_majeur fa#:1 sol la | si:2 do#4:1 | 3(ré:1/2 mi fa#) sol:1 la | ré3:3 |", &Default::default()).unwrap();
        let mut m = Morceau::default();
        let mut piste = Piste::new("flûte", instrument::gm(73));
        piste.evenements = p.evenements.clone();
        m.pistes.push(piste);
        p.regler_morceau(&mut m);
        let texte = ecrire(&m);
        assert!(texte.contains("K:D"), "{texte}");
        assert!(texte.contains("(3:2:3"), "{texte}");
        let m2 = lire(&texte).unwrap();
        assert_eq!(noms(&m2, 0), noms(&m, 0), "{texte}");
        assert_eq!(m2.tempo, 90.0);
        assert_eq!(m2.mesure, (3, 4));
        assert_eq!(m2.pistes[0].instrument.programme, 73);
    }
}
