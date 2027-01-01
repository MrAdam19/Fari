//! Notation texte des morceaux.
//!
//! ```text
//! tempo:96 mesure:3/4 tonalite:sol_majeur
//! mf sol:1 la si | do4:2 si:1/2 la:1/2 | sol:3 |
//! [do mi sol]:2 [Sol7]:1 | 3(do:c ré mi) fa:2 |: la si :| do4:3@
//! ```
//!
//! - Notes : `do`, `ré`, `sib`, `fa#3`, `C4`, `Eb`… ; sans octave, la note
//!   se place au plus près de la précédente (moins d'une quinte) ; `'` monte
//!   d'une octave, `,` descend.
//! - Durées (en noires, collantes) : `:2`, `:1/2`, `:3/4`, `:½`, `:r` ronde,
//!   `:b` blanche, `:n` noire, `:c` croche, `:dc` double croche, `:tc`, `:qc`
//!   (ou `w h q e s t`), pointées : `:n.`, `:2.`.
//! - Silences : `-`, `_`, `r`, `z`, `silence` (avec durée : `-:2`).
//! - Accords : `[do mi sol]`, `<do mi sol>`, `do+mi+sol`, symbole : `[Sol7]`.
//! - Nolets : `3(do ré mi)` (3 pour 2), `5:4(…)` ; groupes répétés : `(…)*4`.
//! - Barres `|` (vérifiées), reprises `|: … :|`, `:|3` (trois fois), fins
//!   `[1 … :| [2 …`.
//! - Articulations : `!` staccato, `^` (ou `>`) accent, `=` tenuto, `@` point
//!   d'orgue, `~` liaison avec la note suivante.
//! - Nuances : `ppp pp p mp mf f ff fff sfz fp`, soufflets `cresc` `<`,
//!   `dim` `>` jusqu'à la nuance suivante.
//! - Réglages : `tempo:120` (`♩=120`), `mesure:6/8` (ou `6/8`),
//!   `tonalite:ré_mineur`, `octave:4`, `instrument:violon`, `titre:…`.
//! - Voix simultanées séparées par `//` ; commentaires après `%`.

use num_rational::Rational64;
use num_traits::{One, Zero};

use super::accord::{self, Accord};
use super::gamme::{self, Gamme};
use super::hauteur::{self, Hauteur};
use super::morceau::{duree_mesure, nom_percussion, percussion_par_nom, t, t_entier, Articulation, Evenement, Morceau, Temps};
use super::reglages;

#[derive(Clone, Debug)]
pub struct Options {
    pub percussion: bool,
    /// Octave scientifique de la première note écrite sans octave (4 : do3 français, C4).
    pub octave: i32,
    pub force: f32,
    pub mesure: (u32, u32),
}

impl Default for Options {
    fn default() -> Self {
        Options { percussion: false, octave: hauteur::OCTAVE_DEFAUT, force: 0.7, mesure: (4, 4) }
    }
}

/// Résultat de la lecture : une piste et les indications du morceau.
#[derive(Clone, Debug, Default)]
pub struct Partie {
    pub evenements: Vec<Evenement>,
    pub accords: Vec<(Temps, Accord)>,
    pub tempo: Option<f64>,
    pub tempos: Vec<(Temps, f64)>,
    pub mesure: Option<(u32, u32)>,
    pub mesures: Vec<(Temps, (u32, u32))>,
    pub tonalite: Option<Gamme>,
    pub anacrouse: Temps,
    pub instrument: Option<String>,
    pub titre: Option<String>,
    pub points_orgue: Vec<(Temps, Temps)>,
    /// Fin, silences finaux compris.
    pub fin: Temps,
}

impl Partie {
    /// Range les indications dans un morceau (sans toucher aux pistes).
    pub fn regler_morceau(&self, m: &mut Morceau) {
        if let Some(t) = self.tempo {
            m.tempo = t;
        }
        for x in &self.tempos {
            if !m.tempos.contains(x) {
                m.tempos.push(*x);
            }
        }
        m.tempos.sort_by_key(|a| a.0);
        if let Some(x) = self.mesure {
            m.mesure = x;
        }
        for x in &self.mesures {
            if !m.mesures.contains(x) {
                m.mesures.push(*x);
            }
        }
        m.mesures.sort_by_key(|a| a.0);
        if self.tonalite.is_some() {
            m.tonalite = self.tonalite.clone();
        }
        if self.anacrouse > m.anacrouse {
            m.anacrouse = self.anacrouse;
        }
        if self.titre.is_some() {
            m.titre = self.titre.clone();
        }
        for x in &self.points_orgue {
            if !m.points_orgue.contains(x) {
                m.points_orgue.push(*x);
            }
        }
        let fin = self.fin.max(m.longueur.unwrap_or_default());
        if fin > self.evenements.iter().map(|e| e.fin()).max().unwrap_or_default() {
            m.longueur = Some(fin);
        }
    }
}

// ─── Découpage ────────────────────────────────────────────────────────────

#[derive(Clone, Debug, PartialEq)]
enum J {
    Mot(String),
    /// `[`, `<`, `(`.
    Ouvre(char),
    /// `3(` : n notes dans le temps de m (m = 0 : valeur usuelle).
    Nolet(i64, i64),
    /// `]`, `>`, `)` et ce qui suit collé (« :2~ », « *3 »).
    Ferme(char, String),
    Barre(String),
    Voix,
}

fn decouper(texte: &str) -> Vec<(J, usize)> {
    let cs: Vec<char> = texte.chars().collect();
    let mut v: Vec<(J, usize)> = Vec::new();
    let (mut i, mut ligne, mut chevrons) = (0usize, 1usize, 0i32);
    let fin_mot = |c: char, chevrons: i32| c.is_whitespace() || "[]()|".contains(c) || (chevrons > 0 && c == '>');
    while i < cs.len() {
        let c = cs[i];
        if c == '\n' {
            ligne += 1;
            i += 1;
            continue;
        }
        if c.is_whitespace() || c == ',' && i > 0 && cs[i - 1].is_whitespace() && cs.get(i + 1).is_none_or(|d| d.is_whitespace()) {
            i += 1;
            continue;
        }
        if c == '%' {
            while i < cs.len() && cs[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if c == '/' && cs.get(i + 1) == Some(&'/') {
            v.push((J::Voix, ligne));
            i += 2;
            continue;
        }
        if c == '|' || (c == ':' && matches!(cs.get(i + 1), Some('|') | Some(':'))) {
            let mut s = String::new();
            while i < cs.len() && (cs[i] == '|' || cs[i] == ':' || (cs[i] == ']' && s.ends_with('|'))) {
                s.push(cs[i]);
                i += 1;
            }
            while i < cs.len() && cs[i].is_ascii_digit() {
                s.push(cs[i]);
                i += 1;
            }
            v.push((J::Barre(s), ligne));
            continue;
        }
        if c == '[' && cs.get(i + 1).is_some_and(|d| d.is_ascii_digit()) {
            let mut s = String::from("[");
            i += 1;
            while i < cs.len() && cs[i].is_ascii_digit() {
                s.push(cs[i]);
                i += 1;
            }
            v.push((J::Barre(s), ligne));
            continue;
        }
        if c == '[' {
            v.push((J::Ouvre('['), ligne));
            i += 1;
            continue;
        }
        if c == '<' && cs.get(i + 1).is_some_and(|d| d.is_alphabetic()) {
            chevrons += 1;
            v.push((J::Ouvre('<'), ligne));
            i += 1;
            continue;
        }
        if c == '(' {
            // « 3( » ou « 5:4( » collés : un nolet.
            let colle = i > 0 && !cs[i - 1].is_whitespace();
            if colle {
                if let Some((J::Mot(m), _)) = v.last() {
                    let (a, b) = m.split_once(':').unwrap_or((m.as_str(), "0"));
                    if let (Ok(n), Ok(d)) = (a.parse::<i64>(), b.parse::<i64>()) {
                        v.pop();
                        v.push((J::Nolet(n, d), ligne));
                        i += 1;
                        continue;
                    }
                }
            }
            v.push((J::Ouvre('('), ligne));
            i += 1;
            continue;
        }
        if c == ']' || c == ')' || (c == '>' && chevrons > 0) {
            if c == '>' {
                chevrons -= 1;
            }
            i += 1;
            let mut s = String::new();
            while i < cs.len() && !fin_mot(cs[i], chevrons) && !(cs[i] == '/' && cs.get(i + 1) == Some(&'/')) {
                s.push(cs[i]);
                i += 1;
            }
            v.push((J::Ferme(c, s), ligne));
            continue;
        }
        let mut s = String::new();
        while i < cs.len() && !fin_mot(cs[i], chevrons) {
            if (cs[i] == '/' && cs.get(i + 1) == Some(&'/')) || cs[i] == '%' {
                break;
            }
            // « 3( » : le nombre reste seul pour devenir un nolet.
            s.push(cs[i]);
            i += 1;
        }
        if s.is_empty() {
            i += 1;
            continue;
        }
        v.push((J::Mot(s), ligne));
    }
    v
}

// ─── Durées ──────────────────────────────────────────────────────────────

/// Lit une durée en tête de `s` (« 2 », « 1/2 », « n. », « dc », « ½ ») ;
/// rend la durée et le reste.
pub fn lire_duree(s: &str) -> Option<(Temps, &str)> {
    let noms: [(&str, Temps); 22] = [
        ("ronde", t_entier(4)),
        ("blanche", t_entier(2)),
        ("noire", t_entier(1)),
        ("quadruple_croche", t(1, 16)),
        ("triple_croche", t(1, 8)),
        ("double_croche", t(1, 4)),
        ("croche", t(1, 2)),
        ("qc", t(1, 16)),
        ("tc", t(1, 8)),
        ("dc", t(1, 4)),
        ("r", t_entier(4)),
        ("b", t_entier(2)),
        ("n", t_entier(1)),
        ("c", t(1, 2)),
        ("w", t_entier(4)),
        ("h", t_entier(2)),
        ("q", t_entier(1)),
        ("e", t(1, 2)),
        ("s", t(1, 4)),
        ("t", t(1, 8)),
        ("x", t(1, 16)),
        ("carree", t_entier(8)),
    ];
    let unicode: [(char, Temps); 7] = [('½', t(1, 2)), ('¼', t(1, 4)), ('¾', t(3, 4)), ('⅓', t(1, 3)), ('⅔', t(2, 3)), ('⅛', t(1, 8)), ('⅜', t(3, 8))];
    let (mut d, mut reste) = if let Some((_, v)) = unicode.iter().find(|(c, _)| s.starts_with(*c)) {
        (*v, &s[s.chars().next()?.len_utf8()..])
    } else if s.starts_with(|c: char| c.is_ascii_digit()) {
        let n = s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
        let ent: i64 = s[..n].parse().ok()?;
        let r = &s[n..];
        if r.starts_with('.') && r[1..].starts_with(|c: char| c.is_ascii_digit()) {
            // Décimal : « 1.5 ».
            let m = 1 + r[1..].find(|c: char| !c.is_ascii_digit()).unwrap_or(r.len() - 1);
            let x: f64 = s[..n + m].parse().ok()?;
            (super::morceau::depuis_reel(x), &r[m..])
        } else if let Some(r2) = r.strip_prefix('/') {
            let m = r2.find(|c: char| !c.is_ascii_digit()).unwrap_or(r2.len());
            let den: i64 = r2[..m].parse().ok()?;
            if den == 0 {
                return None;
            }
            (Rational64::new(ent, den), &r2[m..])
        } else {
            (t_entier(ent), r)
        }
    } else {
        let bas = s.to_lowercase();
        let (nom, v) = noms.iter().find(|(nom, _)| bas.starts_with(nom) && !bas[nom.len()..].starts_with(char::is_alphabetic))?;
        (*v, &s[nom.len()..])
    };
    // Points : chacun ajoute la moitié du précédent.
    let mut ajout = d / 2;
    while let Some(r) = reste.strip_prefix('.') {
        d += ajout;
        ajout /= 2;
        reste = r;
    }
    if d <= Temps::zero() {
        return None;
    }
    Some((d, reste))
}

/// Écrit une durée : nom usuel si possible (« n », « c. »), sinon fraction.
pub fn ecrire_duree(d: Temps) -> String {
    let noms = [(t_entier(4), "r"), (t_entier(2), "b"), (t_entier(1), "n"), (t(1, 2), "c"), (t(1, 4), "dc"), (t(1, 8), "tc"), (t(1, 16), "qc")];
    for (v, n) in noms {
        if d == v {
            return n.to_string();
        }
        if d == v * t(3, 2) {
            return format!("{n}.");
        }
        if d == v * t(7, 4) {
            return format!("{n}..");
        }
    }
    if d.is_integer() { d.to_integer().to_string() } else { format!("{}/{}", d.numer(), d.denom()) }
}

// ─── Nuances ─────────────────────────────────────────────────────────────

pub const NUANCES: [(&str, f32); 10] = [("pppp", 0.12), ("ppp", 0.2), ("pp", 0.3), ("p", 0.42), ("mp", 0.55), ("mf", 0.68), ("f", 0.8), ("ff", 0.9), ("fff", 0.97), ("ffff", 1.0)];

pub fn force_nuance(n: &str) -> Option<f32> {
    NUANCES.iter().find(|(x, _)| *x == n).map(|(_, f)| *f)
}

/// Nuance la plus proche d'une force.
pub fn nuance_de(force: f32) -> &'static str {
    NUANCES.iter().min_by(|a, b| (a.1 - force).abs().total_cmp(&(b.1 - force).abs())).map(|x| x.0).unwrap_or("mf")
}

// ─── Lecture ─────────────────────────────────────────────────────────────

enum Cadre {
    Groupe { pos: Temps, idx: usize, idx_accords: usize },
    Nolet { ancien: Temps },
}

struct Lecteur<'a> {
    o: &'a Options,
    p: Partie,
    pos: Temps,
    duree: Temps,
    rapport: Temps,
    reference: Option<Hauteur>,
    force: f32,
    nuance: Option<String>,
    soufflet: Option<(usize, Temps, f32, bool)>,
    accent_suivant: Option<f32>,
    liees: Vec<usize>,
    debut_mesure: Temps,
    mesure: (u32, u32),
    num_mesure: usize,
    premiere_barre: bool,
    reprise: (Temps, usize, usize),
    volta: Option<(Temps, usize, usize)>,
    pile: Vec<Cadre>,
    ligne: usize,
    voix: u8,
    anglais_octave: bool,
    /// Changements de mesure de la première voix, suivis par les autres.
    heritees: Vec<(Temps, (u32, u32))>,
}

type R<T> = Result<T, String>;

impl<'a> Lecteur<'a> {
    fn new(o: &'a Options, voix: u8) -> Self {
        Lecteur {
            o,
            p: Partie::default(),
            pos: Temps::zero(),
            duree: Temps::one(),
            rapport: Temps::one(),
            reference: None,
            force: o.force,
            nuance: None,
            soufflet: None,
            accent_suivant: None,
            liees: Vec::new(),
            debut_mesure: Temps::zero(),
            mesure: o.mesure,
            num_mesure: 1,
            premiere_barre: true,
            reprise: (Temps::zero(), 0, 0),
            volta: None,
            pile: Vec::new(),
            ligne: 1,
            voix,
            anglais_octave: reglages::anglais(),
            heritees: Vec::new(),
        }
    }

    fn erreur(&self, mot: &str, msg: impl AsRef<str>) -> String {
        format!("mesure {} (ligne {}), « {mot} » : {}", self.num_mesure, self.ligne, msg.as_ref())
    }

    /// Place une note sans octave au plus près de la référence.
    fn placer(&mut self, mut h: Hauteur, marques: i32) -> Hauteur {
        if h.octave.is_none() {
            h.octave = Some(match self.reference {
                None => self.o.octave,
                Some(r) => {
                    let rr = r.rang();
                    let mut best = r.octave.unwrap_or(self.o.octave);
                    let mut ecart = i32::MAX;
                    for o in best - 1..=best + 1 {
                        let d = (h.lettre as i32 + 7 * o - rr).abs();
                        if d < ecart {
                            ecart = d;
                            best = o;
                        }
                    }
                    best
                }
            });
        }
        h.octave = h.octave.map(|o| o + marques);
        h
    }

    /// Lit une note (« sol# », « do4' », « C#5 ») ; rend la hauteur et le reste.
    fn lire_note<'s>(&mut self, mot: &'s str, relative: bool) -> R<Option<(Hauteur, &'s str)>> {
        if self.o.percussion {
            let fin = mot.find([':', '!', '^', '>', '=', '@', '~']).unwrap_or(mot.len());
            if let Some(k) = percussion_par_nom(&mot[..fin]) {
                return Ok(Some((Hauteur::depuis_midi(k, false), &mot[fin..])));
            }
            if let Ok(k) = mot[..fin].parse::<i32>() {
                if (0..128).contains(&k) {
                    return Ok(Some((Hauteur::depuis_midi(k, false), &mot[fin..])));
                }
            }
        }
        let Some((h, reste)) = hauteur::lire_prefixe(mot) else { return Ok(None) };
        // Octave en chiffres : l'usage de la langue du nom (déjà converti).
        let mut marques = 0;
        let mut r = reste;
        loop {
            if let Some(x) = r.strip_prefix('\'') {
                marques += 1;
                r = x;
            } else if let Some(x) = r.strip_prefix(',') {
                marques -= 1;
                r = x;
            } else {
                break;
            }
        }
        if !r.is_empty() && !r.starts_with([':', '!', '^', '>', '=', '@', '~', '.']) {
            return Ok(None);
        }
        let h = if relative { self.placer(h, marques) } else { h.placee() };
        Ok(Some((h, r)))
    }

    /// Lit la suite d'une note : « :2. ! ~ ».
    fn lire_suffixe(&mut self, mot: &str, s: &str) -> R<(Option<Temps>, Articulation, bool)> {
        let mut r = s;
        let mut duree = None;
        if let Some(x) = r.strip_prefix(':') {
            let (d, reste) = lire_duree(x).ok_or_else(|| self.erreur(mot, "durée illisible (exemples : :2, :1/2, :n, :c, :b.)"))?;
            duree = Some(d);
            r = reste;
        }
        let mut a = Articulation::default();
        let mut lie = false;
        for c in r.chars() {
            match c {
                '!' => a.staccato = true,
                '^' | '>' => a.accent = true,
                '=' => a.tenuto = true,
                '@' => a.point_orgue = true,
                '~' => lie = true,
                _ => return Err(self.erreur(mot, format!("signe « {c} » inattendu (articulations : ! staccato, ^ accent, = tenuto, @ point d'orgue, ~ liaison)"))),
            }
        }
        Ok((duree, a, lie))
    }

    fn ajouter(&mut self, notes: Vec<Hauteur>, duree: Option<Temps>, art: Articulation, lie: bool) {
        if let Some(d) = duree {
            self.duree = d;
        }
        let d = self.duree * self.rapport;
        let mut force = self.force;
        if let Some(a) = self.accent_suivant.take() {
            force = a;
        }
        let mut nouveaux = Vec::new();
        let mut nuance = self.nuance.take();
        for h in notes {
            let prec = self.liees.iter().copied().find(|&i| {
                let e = &self.p.evenements[i];
                e.note.midi_reel() == h.midi_reel() && e.fin() == self.pos
            });
            match prec {
                Some(i) => {
                    self.p.evenements[i].duree += d;
                    nouveaux.push(i);
                }
                None => {
                    let mut e = Evenement::new(self.pos, d, h, force);
                    e.articulation = art;
                    e.voix = self.voix;
                    e.nuance = nuance.take();
                    self.p.evenements.push(e);
                    nouveaux.push(self.p.evenements.len() - 1);
                }
            }
        }
        if art.point_orgue {
            self.p.points_orgue.push((self.pos, d));
        }
        self.liees = if lie { nouveaux } else { Vec::new() };
        self.pos += d;
    }

    fn silence(&mut self, duree: Option<Temps>) {
        if let Some(d) = duree {
            self.duree = d;
        }
        self.liees.clear();
        self.pos += self.duree * self.rapport;
    }

    /// Nouvelle nuance : termine le soufflet en cours.
    fn regler_force(&mut self, f: f32) {
        if let Some((i0, p0, f0, _)) = self.soufflet.take() {
            let duree = self.pos - p0;
            if duree > Temps::zero() {
                for e in &mut self.p.evenements[i0..] {
                    let k = super::morceau::reel((e.debut - p0) / duree) as f32;
                    e.force = f0 + (f - f0) * k.clamp(0.0, 1.0);
                }
            }
        }
        self.force = f;
    }

    fn barre(&mut self, b: &str) -> R<()> {
        if b.starts_with('[') {
            // Fin alternative : « [1 » marque où commence la première.
            if b == "[1" {
                self.volta = Some((self.pos, self.p.evenements.len(), self.p.accords.len()));
            }
            return Ok(());
        }
        if !self.pile.is_empty() {
            return Err(self.erreur(b, "barre de mesure à l'intérieur d'un groupe ou d'un nolet"));
        }
        // Vérification de la mesure.
        let attendu = duree_mesure(self.mesure);
        let ecoule = self.pos - self.debut_mesure;
        if self.premiere_barre && ecoule < attendu && ecoule > Temps::zero() {
            self.p.anacrouse = ecoule;
        } else if ecoule != attendu && !ecoule.is_zero() {
            let f = |x: Temps| if x.is_integer() { x.to_integer().to_string() } else { super::fmt_nombre(super::morceau::reel(x)) };
            return Err(format!(
                "mesure {} (ligne {}) : {} temps au lieu de {} (mesure {}/{}){}",
                self.num_mesure,
                self.ligne,
                f(ecoule),
                f(attendu),
                self.mesure.0,
                self.mesure.1,
                if ecoule > attendu { " — trop longue" } else { " — incomplète" }
            ));
        }
        self.premiere_barre = false;
        self.debut_mesure = self.pos;
        self.suivre_mesure();
        if !ecoule.is_zero() {
            self.num_mesure += 1;
        }
        let corps = b.trim_end_matches(|c: char| c.is_ascii_digit());
        let chiffres = &b[corps.len()..];
        let fin_reprise = corps.starts_with(":|") || corps.starts_with("::");
        let debut_reprise = corps.ends_with("|:") || corps.ends_with("::");
        if fin_reprise {
            let fois: usize = if chiffres.is_empty() { 2 } else { chiffres.parse().unwrap_or(2) };
            let (p0, i0, a0) = self.reprise;
            let (p1, i1, a1) = self.volta.take().unwrap_or((self.pos, self.p.evenements.len(), self.p.accords.len()));
            let longueur = p1 - p0;
            let evts: Vec<Evenement> = self.p.evenements[i0..i1].to_vec();
            let accs: Vec<(Temps, Accord)> = self.p.accords[a0..a1].to_vec();
            let orgues: Vec<(Temps, Temps)> = self.p.points_orgue.iter().filter(|x| x.0 >= p0 && x.0 < p1).copied().collect();
            for _ in 1..fois.max(1) {
                let decal = self.pos - p0;
                for e in &evts {
                    let mut e = e.clone();
                    e.debut += decal;
                    self.p.evenements.push(e);
                }
                for (q, a) in &accs {
                    self.p.accords.push((*q + decal, a.clone()));
                }
                for (q, l) in &orgues {
                    self.p.points_orgue.push((*q + decal, *l));
                }
                self.pos += longueur;
                self.num_mesure += (super::morceau::reel(longueur / duree_mesure(self.mesure)).round() as usize).max(1);
            }
            self.debut_mesure = self.pos;
            self.suivre_mesure();
            self.liees.clear();
            self.reprise = (self.pos, self.p.evenements.len(), self.p.accords.len());
        }
        if debut_reprise {
            self.reprise = (self.pos, self.p.evenements.len(), self.p.accords.len());
        }
        if !fin_reprise && !chiffres.is_empty() && chiffres == "1" {
            self.volta = Some((self.pos, self.p.evenements.len(), self.p.accords.len()));
        }
        Ok(())
    }

    fn directive(&mut self, cle: &str, val: &str, mot: &str) -> R<bool> {
        let cle = crate::jeu::couleur::normaliser_nom(cle);
        match cle.as_str() {
            "tempo" | "bpm" | "q" | "♩" | "mouvement" => {
                let v: f64 = val.trim_start_matches(['=', ':']).replace(',', ".").parse().map_err(|_| self.erreur(mot, "tempo illisible (ex. tempo:120)"))?;
                if !(1.0..=2000.0).contains(&v) {
                    return Err(self.erreur(mot, "tempo hors limites (1 à 2000 noires par minute)"));
                }
                if self.pos.is_zero() && self.p.tempos.is_empty() {
                    self.p.tempo = Some(v);
                } else {
                    self.p.tempos.retain(|x| x.0 != self.pos);
                    self.p.tempos.push((self.pos, v));
                }
            }
            "mesure" | "m" | "metrique" | "chiffrage" => {
                let m = lire_mesure(val).ok_or_else(|| self.erreur(mot, "mesure illisible (ex. mesure:3/4)"))?;
                self.changer_mesure(m);
            }
            "tonalite" | "ton" | "k" | "clef_de" | "cle_de" | "gamme" => {
                let g = gamme::lire(&val.replace('_', " ")).ok_or_else(|| self.erreur(mot, "tonalité illisible (ex. tonalite:ré_mineur, tonalite:Sol)"))?;
                self.p.tonalite = Some(g);
            }
            "octave" | "o" => {
                let o: i32 = val.parse().map_err(|_| self.erreur(mot, "octave illisible (ex. octave:4)"))?;
                let o = if self.anglais_octave { o } else { o + 1 };
                // La prochaine note sans octave se place dans cette octave.
                self.reference = Some(Hauteur::new(3, 0, Some(o)));
            }
            "instrument" | "i" | "son" => self.p.instrument = Some(val.replace('_', " ")),
            "titre" | "t" => self.p.titre = Some(val.replace('_', " ")),
            "force" | "velocite" | "volume" => {
                let v: f64 = val.replace(',', ".").parse().map_err(|_| self.erreur(mot, "force illisible (0 à 1, ou 1 à 127)"))?;
                let f = if v > 1.0 { v / 127.0 } else { v };
                self.regler_force(f.clamp(0.0, 1.0) as f32);
            }
            "duree" | "l" => {
                let (d, r) = lire_duree(val).ok_or_else(|| self.erreur(mot, "durée illisible"))?;
                if !r.is_empty() {
                    return Err(self.erreur(mot, "durée illisible"));
                }
                self.duree = d;
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// Une autre voix suit les changements de mesure de la première.
    fn suivre_mesure(&mut self) {
        if let Some(&(_, m)) = self.heritees.iter().find(|(t, _)| *t == self.pos) {
            self.mesure = m;
        }
    }

    fn changer_mesure(&mut self, m: (u32, u32)) {
        if self.pos.is_zero() {
            self.p.mesure = Some(m);
        } else {
            self.p.mesures.retain(|x| x.0 != self.pos);
            self.p.mesures.push((self.pos, m));
        }
        self.mesure = m;
    }

    /// Un mot isolé : note, silence, nuance, réglage…
    fn mot(&mut self, mot: &str) -> R<()> {
        // Réglages « cle:valeur » (« tempo:120 », « ♩=120 »).
        if let Some(v) = mot.strip_prefix('♩') {
            let v = v.trim_start_matches(['=', ':']);
            return self.directive("tempo", v, mot).map(|_| ());
        }
        if let Some((c, v)) = mot.split_once([':', '=']) {
            if !c.is_empty() && self.directive(c, v, mot)? {
                return Ok(());
            }
        }
        if let Some(m) = lire_mesure(mot) {
            if mot.contains('/') {
                self.changer_mesure(m);
                return Ok(());
            }
        }
        let bas = mot.to_lowercase();
        if let Some(f) = force_nuance(mot) {
            self.regler_force(f);
            self.nuance = Some(mot.to_string());
            return Ok(());
        }
        match bas.as_str() {
            "sfz" | "sf" | "sffz" | "fz" | "rfz" | "rf" => {
                self.accent_suivant = Some((self.force + 0.25).min(1.0));
                self.nuance = Some(mot.to_string());
                return Ok(());
            }
            "fp" | "sfp" => {
                self.accent_suivant = Some(0.85);
                self.nuance = Some(mot.to_string());
                self.regler_force(0.42);
                return Ok(());
            }
            "<" | "cresc" | "cresc." | "crescendo" => {
                self.regler_force(self.force);
                self.soufflet = Some((self.p.evenements.len(), self.pos, self.force, true));
                self.nuance = Some("cresc.".into());
                return Ok(());
            }
            ">" | "dim" | "dim." | "decresc" | "decresc." | "diminuendo" | "decrescendo" => {
                self.regler_force(self.force);
                self.soufflet = Some((self.p.evenements.len(), self.pos, self.force, false));
                self.nuance = Some("dim.".into());
                return Ok(());
            }
            "~" => {
                // Liaison isolée : la dernière note se prolonge.
                let n = self.p.evenements.len();
                let fin = self.pos;
                self.liees = (0..n).filter(|&i| self.p.evenements[i].fin() == fin).collect();
                return Ok(());
            }
            _ => {}
        }
        // Silences.
        for s in ["silence", "-", "_", "r", "z"] {
            if let Some(reste) = bas.strip_prefix(s) {
                if reste.is_empty() || reste.starts_with(':') {
                    let (d, _, _) = self.lire_suffixe(mot, &mot[s.len()..])?;
                    self.silence(d);
                    return Ok(());
                }
            }
        }
        // Notes (éventuellement « do+mi+sol »).
        let parties: Vec<&str> = if mot.contains('+') && !mot.starts_with('+') { mot.split('+').collect() } else { vec![mot] };
        let mut notes = Vec::new();
        let mut suffixe = "";
        for (k, p) in parties.iter().enumerate() {
            let Some((h, r)) = self.lire_note(p, true)? else {
                return Err(self.erreur(
                    mot,
                    if self.o.percussion { "percussion inconnue (gc, cc, ch, co, cr, ri, t1, t2, t3, cl, tambourin…)" } else { "note inconnue (do ré mi fa sol la si, C D E F G A B, avec # ou b et l'octave)" },
                ));
            };
            if k + 1 < parties.len() && !r.is_empty() {
                return Err(self.erreur(mot, "dans « do+mi+sol », la durée se met à la fin"));
            }
            if !self.o.percussion {
                self.reference = Some(h);
            }
            notes.push(h);
            suffixe = r;
        }
        if notes.len() > 1 && !self.o.percussion {
            // Après un accord, la référence est sa première note.
            self.reference = Some(notes[0]);
        }
        let (d, a, lie) = self.lire_suffixe(mot, suffixe)?;
        self.ajouter(notes, d, a, lie);
        Ok(())
    }

    /// Accord entre crochets ou chevrons.
    fn accord(&mut self, mots: &[String], suffixe: &str) -> R<()> {
        let texte = mots.join(" ");
        if mots.len() == 1 && !self.o.percussion {
            // Un seul mot : un symbole d'accord (« [Sol7] », « [Rém/Fa:2] »).
            let (sym, dur) = match mots[0].split_once(':') {
                Some((a, b)) => (a, format!(":{b}")),
                None => (mots[0].as_str(), String::new()),
            };
            if let Some(a) = accord::lire(sym) {
                let notes = disposer(&a, self.o.octave);
                self.p.accords.push((self.pos, a));
                let suf = if suffixe.is_empty() { dur } else { suffixe.to_string() };
                let (d, art, lie) = self.lire_suffixe(&texte, &suf)?;
                self.ajouter(notes, d, art, lie);
                return Ok(());
            }
        }
        let mut notes = Vec::new();
        for m in mots {
            let Some((h, r)) = self.lire_note(m, true)? else {
                return Err(self.erreur(m, "note inconnue dans l'accord"));
            };
            if !r.is_empty() {
                return Err(self.erreur(m, "dans un accord, la durée se met après le crochet : [do mi sol]:2"));
            }
            if !self.o.percussion {
                self.reference = Some(h);
            }
            notes.push(h);
        }
        if notes.is_empty() {
            return Err(self.erreur("[]", "accord vide"));
        }
        if !self.o.percussion {
            self.reference = Some(notes[0]);
        }
        let (d, a, lie) = self.lire_suffixe(&texte, suffixe)?;
        self.ajouter(notes, d, a, lie);
        Ok(())
    }

    fn fermer_groupe(&mut self, suffixe: &str) -> R<()> {
        match self.pile.pop() {
            Some(Cadre::Nolet { ancien }) => {
                self.rapport = ancien;
                if !suffixe.is_empty() {
                    return Err(self.erreur(suffixe, "rien n'est attendu après un nolet"));
                }
            }
            Some(Cadre::Groupe { pos, idx, idx_accords }) => {
                let s = suffixe.trim_start_matches(['*', 'x', '×']);
                let fois: usize = if suffixe.is_empty() {
                    1
                } else {
                    s.parse().map_err(|_| self.erreur(suffixe, "après un groupe : *n pour le répéter (ex. (do ré)*4)"))?
                };
                let longueur = self.pos - pos;
                let evts: Vec<Evenement> = self.p.evenements[idx..].to_vec();
                let accs: Vec<(Temps, Accord)> = self.p.accords[idx_accords..].to_vec();
                for k in 1..fois {
                    let decal = longueur * t_entier(k as i64);
                    for e in &evts {
                        let mut e = e.clone();
                        e.debut += decal;
                        self.p.evenements.push(e);
                    }
                    for (q, a) in &accs {
                        self.p.accords.push((*q + decal, a.clone()));
                    }
                }
                if fois == 0 {
                    self.p.evenements.truncate(idx);
                    self.p.accords.truncate(idx_accords);
                    self.pos = pos;
                } else {
                    self.pos = pos + longueur * t_entier(fois as i64);
                }
                self.liees.clear();
            }
            None => return Err(self.erreur(")", "parenthèse fermante sans ouvrante")),
        }
        Ok(())
    }

    fn lire(mut self, jetons: &[(J, usize)]) -> R<Partie> {
        let mut i = 0;
        while i < jetons.len() {
            let (j, ligne) = &jetons[i];
            self.ligne = *ligne;
            match j {
                J::Mot(m) => self.mot(m)?,
                J::Barre(b) => self.barre(b)?,
                J::Voix => unreachable!(),
                J::Ouvre('(') => self.pile.push(Cadre::Groupe { pos: self.pos, idx: self.p.evenements.len(), idx_accords: self.p.accords.len() }),
                J::Nolet(n, m) => {
                    let n = *n;
                    if !(2..=64).contains(&n) {
                        return Err(self.erreur(&n.to_string(), "nolet de 2 à 64 notes"));
                    }
                    let m = if *m > 0 { *m } else { nolet_usuel(n) };
                    self.pile.push(Cadre::Nolet { ancien: self.rapport });
                    self.rapport *= Rational64::new(m, n);
                }
                J::Ouvre(c) => {
                    let fermant = if *c == '[' { ']' } else { '>' };
                    let mut mots = Vec::new();
                    i += 1;
                    loop {
                        match jetons.get(i) {
                            Some((J::Mot(m), _)) => mots.push(m.clone()),
                            Some((J::Ferme(f, s), _)) if *f == fermant => {
                                self.accord(&mots, s)?;
                                break;
                            }
                            _ => return Err(self.erreur(&format!("{c}{}", mots.join(" ")), format!("accord non fermé (« {fermant} » attendu)"))),
                        }
                        i += 1;
                    }
                }
                J::Ferme(')', s) => self.fermer_groupe(s)?,
                J::Ferme(c, _) => return Err(self.erreur(&c.to_string(), "fermeture sans ouverture")),
            }
            i += 1;
        }
        if !self.pile.is_empty() {
            return Err(self.erreur("(", "parenthèse non fermée"));
        }
        // Soufflet resté ouvert : jusqu'à deux nuances plus loin.
        if let Some((_, _, f0, cresc)) = self.soufflet {
            let f = if cresc { (f0 + 0.25).min(1.0) } else { (f0 - 0.25).max(0.1) };
            self.regler_force(f);
        }
        // Dernière mesure : sert de vérification si elle est complète, sinon libre.
        self.p.fin = self.pos;
        self.p.tempos.sort_by_key(|a| a.0);
        self.p.mesures.sort_by_key(|a| a.0);
        Ok(self.p)
    }
}

/// n notes « dans le temps de » combien ? (3 → 2, 5 → 4, 2 → 3…)
pub fn nolet_usuel(n: i64) -> i64 {
    match n {
        2 => 3,
        3 => 2,
        4 => 3,
        5..=7 => 4,
        8 => 6,
        _ => {
            let mut p = 1;
            while p * 2 < n {
                p *= 2;
            }
            p
        }
    }
}

/// « 3/4 », « 6/8 », « C » (4/4), « C| » (2/2).
pub fn lire_mesure(s: &str) -> Option<(u32, u32)> {
    match s.trim() {
        "C" | "c" => return Some((4, 4)),
        "C|" | "c|" => return Some((2, 2)),
        _ => {}
    }
    let (a, b) = s.trim().split_once('/')?;
    let a: u32 = a.trim().parse().ok()?;
    let b: u32 = b.trim().parse().ok()?;
    if a == 0 || a > 64 || !matches!(b, 1 | 2 | 4 | 8 | 16 | 32 | 64) {
        return None;
    }
    Some((a, b))
}

/// Disposition d'un accord autour d'une octave : fondamentale entre fa et mi.
pub fn disposer(a: &Accord, octave: i32) -> Vec<Hauteur> {
    let mut a = a.clone();
    let f = a.fondamentale;
    let o = if f.lettre >= 3 { octave - 1 } else { octave };
    a.fondamentale = f.avec_octave(o);
    a.basse = a.basse.map(|b| b.sans_octave());
    a.notes_placees()
}

/// Lit un texte en notation (voix séparées par `//`).
pub fn lire(texte: &str, o: &Options) -> Result<Partie, String> {
    let jetons = decouper(texte);
    let voix: Vec<&[(J, usize)]> = jetons.split(|(j, _)| *j == J::Voix).collect();
    let mut resultat: Option<Partie> = None;
    // Les voix suivantes prennent la mesure de la première (et ses changements).
    let mut o_suite: Option<Options> = None;
    let mut heritees: Vec<(Temps, (u32, u32))> = Vec::new();
    for (k, v) in voix.iter().enumerate() {
        let mut lecteur = Lecteur::new(o_suite.as_ref().unwrap_or(o), k as u8);
        lecteur.heritees = heritees.clone();
        let p = lecteur.lire(v).map_err(|e| if voix.len() > 1 { format!("voix {} : {e}", k + 1) } else { e })?;
        if k == 0 {
            let mut o2 = o.clone();
            if let Some(m) = p.mesure {
                o2.mesure = m;
            }
            o_suite = Some(o2);
            heritees = p.mesures.clone();
        }
        resultat = Some(match resultat {
            None => p,
            Some(mut r) => {
                r.evenements.extend(p.evenements);
                r.accords.extend(p.accords);
                r.tempo = r.tempo.or(p.tempo);
                r.mesure = r.mesure.or(p.mesure);
                r.tonalite = r.tonalite.or(p.tonalite);
                r.instrument = r.instrument.or(p.instrument);
                r.titre = r.titre.or(p.titre);
                r.anacrouse = r.anacrouse.max(p.anacrouse);
                r.points_orgue.extend(p.points_orgue);
                for x in p.tempos {
                    if !r.tempos.iter().any(|y| y.0 == x.0) {
                        r.tempos.push(x);
                    }
                }
                for x in p.mesures {
                    if !r.mesures.iter().any(|y| y.0 == x.0) {
                        r.mesures.push(x);
                    }
                }
                r.fin = r.fin.max(p.fin);
                r
            }
        });
    }
    let mut r = resultat.unwrap_or_default();
    r.evenements.sort_by(|a, b| a.debut.cmp(&b.debut).then(a.voix.cmp(&b.voix)).then(b.note.midi().cmp(&a.note.midi())));
    r.accords.sort_by_key(|a| a.0);
    r.tempos.sort_by_key(|a| a.0);
    r.mesures.sort_by_key(|a| a.0);
    r.points_orgue.sort_by_key(|a| a.0);
    r.points_orgue.dedup();
    Ok(r)
}

// ─── Grilles d'accords ───────────────────────────────────────────────────

/// Lit une grille : « Do Lam | Fa Sol7 », « Do:2 Lam:2 », « Do / / / | % ».
/// Sans barre, chaque accord dure une mesure ; dans une mesure, les accords
/// sans durée se partagent le temps qui reste.
pub fn lire_grille(texte: &str, o: &Options) -> Result<Partie, String> {
    let mut p = Partie::default();
    let mut lect = Lecteur::new(o, 0);
    // Par mesure : (accord, durée écrite, texte d'origine).
    type Case = (Option<Accord>, Option<Temps>, String);
    let mut mesures: Vec<Vec<Case>> = vec![Vec::new()];
    let avec_barres = texte.contains('|');
    for (ligne_no, ligne) in texte.lines().enumerate() {
        lect.ligne = ligne_no + 1;
        let ligne = ligne.split("%%").next().unwrap_or("");
        for mot in ligne.split_whitespace() {
            let mut mot = mot;
            // Barres collées : « Do| », « |Fa ».
            while let Some(r) = mot.strip_prefix('|') {
                if !mesures.last().is_some_and(|m| m.is_empty()) {
                    mesures.push(Vec::new());
                }
                mot = r;
            }
            let mut fin_barre = false;
            while let Some(r) = mot.strip_suffix('|') {
                fin_barre = true;
                mot = r;
            }
            let mot = mot.trim_matches(':');
            if !mot.is_empty() {
                if let Some((c, v)) = mot.split_once([':', '=']) {
                    if lect.directive(c, v, mot)? {
                        continue;
                    }
                }
                if let Some(m) = lire_mesure(mot).filter(|_| mot.contains('/') && !mot.starts_with(|c: char| c.is_alphabetic())) {
                    lect.mesure = m;
                    if p.mesure.is_none() {
                        p.mesure = Some(m);
                    }
                    continue;
                }
                if matches!(mot, "/" | "." | "-") {
                    // Le même accord, un temps de plus (l'accord seul compte pour un temps).
                    let n = mesures.len();
                    let cible = if avec_barres || n < 2 || !mesures[n - 1].is_empty() { n - 1 } else { n - 2 };
                    match mesures[cible].last_mut() {
                        Some(x) => x.1 = Some(x.1.unwrap_or(Temps::one()) + Temps::one()),
                        None => mesures[cible].push((None, Some(Temps::one()), "/".into())),
                    }
                    continue;
                }
                let courante = mesures.last_mut().expect("mesure");
                match mot {
                    "%" => courante.push((None, None, "%".into())),
                    "nc" | "NC" | "N.C." | "n.c." | "∅" | "silence" => courante.push((None, None, "nc".into())),
                    _ => {
                        let (sym, d) = match mot.rsplit_once(':') {
                            Some((a, b)) if lire_duree(b).is_some_and(|(_, r)| r.is_empty()) => (a, lire_duree(b).map(|x| x.0)),
                            _ => (mot, None),
                        };
                        let a = accord::lire(sym).ok_or_else(|| lect.erreur(mot, "accord illisible (ex. Do, Lam, Sol7, Rém7b5, F#m/A)"))?;
                        courante.push((Some(a), d, sym.to_string()));
                    }
                }
                if !avec_barres {
                    mesures.push(Vec::new());
                }
            }
            if fin_barre && !mesures.last().is_some_and(|m| m.is_empty()) {
                mesures.push(Vec::new());
            }
        }
    }
    let force = lect.force;
    let lp = lect.p;
    p.tempo = lp.tempo;
    p.tonalite = lp.tonalite;
    p.instrument = lp.instrument;
    p.titre = lp.titre;
    if p.mesure.is_none() {
        p.mesure = lp.mesure;
    }
    let mesure = p.mesure.unwrap_or(o.mesure);
    let longueur_mesure = duree_mesure(mesure);
    let mut pos = Temps::zero();
    let mut precedente: Vec<(Option<Accord>, Temps)> = Vec::new();
    let mut voix_prec: Vec<Hauteur> = Vec::new();
    for m in mesures.into_iter().filter(|m| !m.is_empty()) {
        let items: Vec<(Option<Accord>, Temps)> = if m.len() == 1 && m[0].2 == "%" {
            precedente.clone()
        } else {
            let fixe: Temps = m.iter().filter_map(|x| x.1).sum();
            let libres = m.iter().filter(|x| x.1.is_none()).count();
            let reste = if avec_barres { (longueur_mesure - fixe).max(Temps::zero()) } else { longueur_mesure };
            let part = if libres > 0 { reste / t_entier(libres as i64) } else { Temps::zero() };
            let mut v = Vec::new();
            for (a, d, s) in m {
                let a = if s == "%" { precedente.last().and_then(|x| x.0.clone()) } else { a };
                let d = d.unwrap_or(part);
                if s == "/" && v.is_empty() {
                    // Une barre oblique en début de mesure : l'accord d'avant continue.
                    v.push((precedente.last().and_then(|x| x.0.clone()), d));
                } else {
                    v.push((a, d));
                }
            }
            v
        };
        for (a, d) in &items {
            if let Some(a) = a {
                p.accords.push((pos, a.clone()));
                let notes = enchainer_voix(a, &voix_prec, o.octave);
                voix_prec = notes.clone();
                // La basse, une octave sous la fondamentale (ou la basse écrite).
                let b = a.basse.unwrap_or(a.fondamentale).sans_octave();
                let mut basse = b.avec_octave(o.octave - 2);
                while basse.midi() < 36 {
                    basse = basse.avec_octave(basse.octave.unwrap_or(2) + 1);
                }
                while basse.midi() > 52 {
                    basse = basse.avec_octave(basse.octave.unwrap_or(3) - 1);
                }
                let mut e = Evenement::new(pos, *d, basse, force);
                e.voix = 1;
                p.evenements.push(e);
                for h in notes {
                    p.evenements.push(Evenement::new(pos, *d, h, force * 0.9));
                }
            }
            pos += *d;
        }
        precedente = items;
    }
    p.fin = pos;
    Ok(p)
}

/// Disposition d'un accord la plus proche de la précédente (conduite des voix).
pub fn enchainer_voix(a: &Accord, prec: &[Hauteur], octave: i32) -> Vec<Hauteur> {
    let base = {
        let mut a2 = a.clone();
        a2.basse = None;
        disposer(&a2, octave)
    };
    if prec.is_empty() {
        return base;
    }
    let n = base.len();
    let mut meilleur = base.clone();
    let mut cout = i32::MAX;
    let centre = prec.iter().map(|h| h.midi()).sum::<i32>() / prec.len() as i32;
    for renv in 0..n {
        for decal in [-1, 0, 1] {
            let mut a2 = a.clone();
            a2.basse = None;
            a2.renversement = renv as u8;
            a2.fondamentale = a.fondamentale.avec_octave(base[0].octave.unwrap_or(octave) + decal);
            let v = a2.notes_placees();
            // Pas trop grave ni trop aigu.
            let bas = v.first().map(|h| h.midi()).unwrap_or(60);
            let haut = v.last().map(|h| h.midi()).unwrap_or(60);
            if bas < 50 || haut > 84 {
                continue;
            }
            let c: i32 = v.iter().map(|h| prec.iter().map(|q| (q.midi() - h.midi()).abs()).min().unwrap_or(0)).sum::<i32>() + (v.iter().map(|h| h.midi()).sum::<i32>() / n as i32 - centre).abs();
            if c < cout {
                cout = c;
                meilleur = v;
            }
        }
    }
    meilleur
}

// ─── Écriture ────────────────────────────────────────────────────────────

/// Écrit une piste en notation (relecture exacte, octaves explicites).
pub fn ecrire_piste(m: &Morceau, piste: usize, entete: bool) -> String {
    let anglais = reglages::anglais();
    let Some(p) = m.pistes.get(piste) else { return String::new() };
    let mut s = String::new();
    if entete {
        let mut e = Vec::new();
        if let Some(t) = &m.titre {
            e.push(format!("titre:{}", t.replace(' ', "_")));
        }
        if (m.tempo - 120.0).abs() > 1e-9 {
            e.push(format!("tempo:{}", super::fmt_nombre(m.tempo)));
        }
        if m.mesure != (4, 4) {
            e.push(format!("mesure:{}/{}", m.mesure.0, m.mesure.1));
        }
        if let Some(g) = &m.tonalite {
            e.push(format!("tonalite:{}", g.nom().replace(' ', "_")));
        }
        if !e.is_empty() {
            s.push_str(&e.join(" "));
            s.push('\n');
        }
    }
    // Répartition en voix : notes simultanées de même durée = accord ;
    // chevauchements = voix supplémentaire.
    let mut voix: Vec<Vec<Vec<&Evenement>>> = Vec::new();
    let mut evts: Vec<&Evenement> = p.evenements.iter().collect();
    evts.sort_by(|a, b| a.voix.cmp(&b.voix).then(a.debut.cmp(&b.debut)).then(a.note.midi().cmp(&b.note.midi())));
    for e in evts {
        let mut place = false;
        for v in voix.iter_mut() {
            let dernier = v.last().expect("groupe");
            let d0 = dernier[0];
            if d0.voix == e.voix && d0.debut == e.debut && d0.duree == e.duree {
                v.last_mut().expect("groupe").push(e);
                place = true;
                break;
            }
            if d0.voix == e.voix && d0.fin() <= e.debut {
                v.push(vec![e]);
                place = true;
                break;
            }
        }
        if !place {
            voix.push(vec![vec![e]]);
        }
    }
    if voix.is_empty() {
        voix.push(Vec::new());
    }
    let fin = m.fin();
    let barres: Vec<Temps> = m.barres(fin).into_iter().filter(|b| *b > Temps::zero()).collect();
    let mut textes = Vec::new();
    for v in &voix {
        let mut morceaux: Vec<String> = Vec::new();
        let mut duree_courante = Temps::one();
        let mut pos = Temps::zero();
        let mut b = 0;
        let mut mesures_ligne = 0;
        let mut ecrire = |morceaux: &mut Vec<String>, debut: Temps, d: Temps, contenu: &dyn Fn(bool, &mut Temps, Temps) -> String| {
            // Découpe aux barres de mesure (liaisons pour les notes).
            let mut x = debut;
            let fin = debut + d;
            while x < fin {
                while b < barres.len() && barres[b] <= x {
                    if barres[b] > Temps::zero() {
                        morceaux.push("|".into());
                        mesures_ligne += 1;
                        if mesures_ligne % 4 == 0 {
                            morceaux.push("\n".into());
                        }
                    }
                    b += 1;
                }
                let bord = if b < barres.len() { barres[b].min(fin) } else { fin };
                let bout = bord - x;
                morceaux.push(contenu(bord < fin, &mut duree_courante, bout));
                x = bord;
            }
        };
        for groupe in v {
            let e0 = groupe[0];
            if e0.debut > pos {
                let d = e0.debut - pos;
                ecrire(&mut morceaux, pos, d, &|_: bool, dc: &mut Temps, d: Temps| {
                    let mut t = String::from("-");
                    if d != *dc {
                        t.push(':');
                        t.push_str(&ecrire_duree(d));
                        *dc = d;
                    }
                    t
                });
            }
            // La nuance précède la note, après la barre de mesure éventuelle.
            let nuance = std::cell::Cell::new(groupe.iter().find_map(|e| e.nuance.clone()).map(|n| match n.as_str() {
                "cresc." => "cresc".to_string(),
                "dim." => "dim".to_string(),
                _ => n,
            }));
            let noms: Vec<String> = groupe
                .iter()
                .map(|e| if p.percussion() { nom_percussion(e.note.midi()).to_string() } else { e.note.nom(anglais) })
                .collect();
            let art = e0.articulation;
            ecrire(&mut morceaux, e0.debut, e0.duree, &|suite: bool, dc: &mut Temps, d: Temps| {
                let mut t = nuance.take().map(|n| n + " ").unwrap_or_default();
                t.push_str(&if noms.len() == 1 { noms[0].clone() } else { format!("[{}]", noms.join(" ")) });
                if d != *dc {
                    t.push(':');
                    t.push_str(&ecrire_duree(d));
                    *dc = d;
                }
                if art.staccato {
                    t.push('!');
                }
                if art.accent {
                    t.push('^');
                }
                if art.tenuto {
                    t.push('=');
                }
                if art.point_orgue {
                    t.push('@');
                }
                if suite {
                    t.push('~');
                }
                t
            });
            pos = e0.fin();
        }
        // Silences jusqu'à la fin.
        if pos < fin {
            ecrire(&mut morceaux, pos, fin - pos, &|_: bool, dc: &mut Temps, d: Temps| {
                let mut t = String::from("-");
                if d != *dc {
                    t.push(':');
                    t.push_str(&ecrire_duree(d));
                    *dc = d;
                }
                t
            });
        }
        let mut texte = String::new();
        for m in morceaux {
            if m == "\n" {
                texte.push('\n');
                continue;
            }
            if !texte.is_empty() && !texte.ends_with('\n') {
                texte.push(' ');
            }
            texte.push_str(&m);
        }
        textes.push(texte.trim_end().to_string());
    }
    // Plusieurs voix : la même mesure de départ (anacrouse comprise) pour chacune.
    s.push_str(&textes.join("\n//\n"));
    s
}

/// Écrit tout un morceau : une piste par ligne « nom: notation ».
pub fn ecrire(m: &Morceau) -> String {
    if m.pistes.len() == 1 {
        return ecrire_piste(m, 0, true);
    }
    let mut s = String::new();
    for i in 0..m.pistes.len() {
        if i > 0 {
            s.push_str("\n\n");
        }
        s.push_str(&format!("% {}\n", m.pistes[i].nom));
        s.push_str(&ecrire_piste(m, i, i == 0));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn notes(p: &Partie) -> Vec<String> {
        p.evenements.iter().map(|e| format!("{}:{}", e.note.nom(false), ecrire_duree(e.duree))).collect()
    }

    #[test]
    fn melodie_simple_et_octaves_relatives() {
        let p = lire("do ré mi fa sol la si do", &Options::default()).unwrap();
        let n: Vec<String> = p.evenements.iter().map(|e| e.note.nom(false)).collect();
        assert_eq!(n.join(" "), "do3 ré3 mi3 fa3 sol3 la3 si3 do4");
        let p = lire("do mi sol do' sol, mi do", &Options::default()).unwrap();
        let n: Vec<String> = p.evenements.iter().map(|e| e.note.nom(false)).collect();
        assert_eq!(n.join(" "), "do3 mi3 sol3 do5 sol3 mi3 do3");
        let p = lire("C4 E G C5 B", &Options::default()).unwrap();
        let n: Vec<String> = p.evenements.iter().map(|e| e.note.nom(true)).collect();
        assert_eq!(n.join(" "), "C4 E4 G4 C5 B4");
    }

    #[test]
    fn durees_collantes_points_et_fractions() {
        let p = lire("do:2 ré mi:1/2 fa sol:n. la:c si:dc do:½", &Options::default()).unwrap();
        assert_eq!(notes(&p).join(" "), "do3:b ré3:b mi3:c fa3:c sol3:n. la3:c si3:dc do4:c");
        assert_eq!(p.fin, t(2 + 2, 1) + t(1, 2) * 2 + t(3, 2) + t(1, 2) + t(1, 4) + t(1, 2));
    }

    #[test]
    fn barres_et_anacrouse() {
        let p = lire("mesure:3/4 sol | do:2 mi:1 | sol:3 |", &Options::default()).unwrap();
        assert_eq!(p.anacrouse, t_entier(1));
        assert_eq!(p.mesure, Some((3, 4)));
        let e = lire("do ré mi | fa sol | la", &Options::default()).unwrap_err();
        assert!(e.contains("mesure 2") && e.contains("2 temps au lieu de 4"), "{e}");
    }

    #[test]
    fn accords_nolets_groupes_reprises() {
        let p = lire("[do mi sol]:2 [Sol7]:2", &Options::default()).unwrap();
        assert_eq!(p.evenements.len(), 3 + 4);
        assert_eq!(p.accords.len(), 1);
        assert_eq!(p.accords[0].1.symbole(false), "Sol7");
        let p = lire("3(do:1/2 ré mi) fa:1", &Options::default()).unwrap();
        assert_eq!(p.evenements[1].debut, t(1, 3));
        assert_eq!(p.evenements[3].debut, t_entier(1));
        let p = lire("(do ré)*3 mi", &Options::default()).unwrap();
        assert_eq!(p.evenements.len(), 7);
        assert_eq!(p.evenements[6].debut, t_entier(6));
        let p = lire("|: do ré mi fa :| sol:4", &Options::default()).unwrap();
        assert_eq!(p.evenements.len(), 9);
        assert_eq!(p.evenements[8].debut, t_entier(8));
        let p = lire("|: do ré mi fa | [1 sol:4 :| [2 la:4 |", &Options::default()).unwrap();
        let n: Vec<String> = p.evenements.iter().map(|e| e.note.nom_classe(false)).collect();
        assert_eq!(n.join(" "), "do ré mi fa sol do ré mi fa la");
    }

    #[test]
    fn liaisons_nuances_articulations() {
        let p = lire("p do:2~ do:1 ré!^ < mi fa sol f la@", &Options::default()).unwrap();
        assert_eq!(p.evenements[0].duree, t_entier(3));
        assert_eq!(p.evenements[0].nuance.as_deref(), Some("p"));
        assert!(p.evenements[1].articulation.staccato && p.evenements[1].articulation.accent);
        let forces: Vec<f32> = p.evenements.iter().map(|e| e.force).collect();
        assert!(forces[2] < forces[3] && forces[3] < forces[4] && forces[4] < forces[5], "{forces:?}");
        assert_eq!(p.points_orgue.len(), 1);
    }

    #[test]
    fn voix_suivant_la_mesure_de_la_premiere() {
        let p = lire("mesure:3/4 do3:3 | mesure:2/4 ré:2 | mi:2 // la2:3 | si:2 | do3:1 ré |", &Options::default()).unwrap();
        assert_eq!(p.evenements.len(), 7);
        assert_eq!(p.mesure, Some((3, 4)));
        assert!(lire("mesure:3/4 do3:3 // la2:4 |", &Options::default()).is_err());
    }

    #[test]
    fn percussions_et_voix() {
        let o = Options { percussion: true, ..Options::default() };
        let p = lire("gc:1/2 ch cc ch gc+ch", &o).unwrap();
        let k: Vec<i32> = p.evenements.iter().map(|e| e.note.midi()).collect();
        assert_eq!(k, vec![36, 42, 38, 42, 42, 36]);
        let p = lire("do:4 // mi:2 ré", &Options::default()).unwrap();
        assert_eq!(p.evenements.len(), 3);
        assert_eq!(p.evenements.iter().filter(|e| e.voix == 1).count(), 2);
    }

    #[test]
    fn grille_et_conduite_des_voix() {
        let p = lire_grille("Do Lam | Fa Sol7", &Options::default()).unwrap();
        assert_eq!(p.accords.len(), 4);
        assert_eq!(p.accords[1].0, t_entier(2));
        assert_eq!(p.fin, t_entier(8));
        let p = lire_grille("Do Fa Sol Do", &Options::default()).unwrap();
        assert_eq!(p.accords[3].0, t_entier(12));
        let p = lire_grille("Do / Lam / | % ", &Options::default()).unwrap();
        assert_eq!(p.accords.len(), 4);
    }

    #[test]
    fn ecriture_relue() {
        let texte = "tempo:90 mesure:3/4 sol | do4:2 mi:1/2 ré | do:3@ |";
        let p = lire(texte, &Options::default()).unwrap();
        let mut m = Morceau::default();
        let mut piste = super::super::morceau::Piste::new("piano", super::super::synthe::instrument::defaut());
        piste.evenements = p.evenements.clone();
        m.pistes.push(piste);
        p.regler_morceau(&mut m);
        let ecrit = ecrire(&m);
        let p2 = lire(&ecrit, &Options::default()).unwrap_or_else(|e| panic!("{e}\n{ecrit}"));
        assert_eq!(notes(&p), notes(&p2), "{ecrit}");
        assert_eq!(p2.tempo, Some(90.0));
    }
}
