//! LilyPond (.ly) : écriture d'une partition complète, et lecture d'un
//! large sous-ensemble du langage : \relative, \fixed, notes en néerlandais,
//! français ou anglais (\language), durées, points, liaisons, accords < >,
//! \tuplet et \times, \repeat volta / unfold avec \alternative, silences
//! r R s, \time, \key, \tempo, \partial, nuances, articulations, voix
//! << { } \\ { } >>, \new Staff / Voice / DrumStaff / ChordNames, variables,
//! \addlyrics, \chordmode, \drummode, instruments MIDI.

use std::collections::HashMap;

use num_traits::{One, Zero};

use crate::musique::accord::{self, Accord};
use crate::musique::ecriture::{self, Element};
use crate::musique::gamme::{self, Gamme};
use crate::musique::hauteur::Hauteur;
use crate::musique::morceau::{self, t, Articulation, Evenement, Morceau, Piste, Temps};
use crate::musique::synthe::instrument;

/// Instruments MIDI de LilyPond (ordre General MIDI).
pub const INSTRUMENTS_MIDI: [&str; 128] = [
    "acoustic grand", "bright acoustic", "electric grand", "honky-tonk", "electric piano 1", "electric piano 2", "harpsichord", "clav",
    "celesta", "glockenspiel", "music box", "vibraphone", "marimba", "xylophone", "tubular bells", "dulcimer",
    "drawbar organ", "percussive organ", "rock organ", "church organ", "reed organ", "accordion", "harmonica", "concertina",
    "acoustic guitar (nylon)", "acoustic guitar (steel)", "electric guitar (jazz)", "electric guitar (clean)", "electric guitar (muted)", "overdriven guitar", "distorted guitar", "guitar harmonics",
    "acoustic bass", "electric bass (finger)", "electric bass (pick)", "fretless bass", "slap bass 1", "slap bass 2", "synth bass 1", "synth bass 2",
    "violin", "viola", "cello", "contrabass", "tremolo strings", "pizzicato strings", "orchestral harp", "timpani",
    "string ensemble 1", "string ensemble 2", "synthstrings 1", "synthstrings 2", "choir aahs", "voice oohs", "synth voice", "orchestra hit",
    "trumpet", "trombone", "tuba", "muted trumpet", "french horn", "brass section", "synthbrass 1", "synthbrass 2",
    "soprano sax", "alto sax", "tenor sax", "baritone sax", "oboe", "english horn", "bassoon", "clarinet",
    "piccolo", "flute", "recorder", "pan flute", "blown bottle", "shakuhachi", "whistle", "ocarina",
    "lead 1 (square)", "lead 2 (sawtooth)", "lead 3 (calliope)", "lead 4 (chiff)", "lead 5 (charang)", "lead 6 (voice)", "lead 7 (fifths)", "lead 8 (bass+lead)",
    "pad 1 (new age)", "pad 2 (warm)", "pad 3 (polysynth)", "pad 4 (choir)", "pad 5 (bowed)", "pad 6 (metallic)", "pad 7 (halo)", "pad 8 (sweep)",
    "fx 1 (rain)", "fx 2 (soundtrack)", "fx 3 (crystal)", "fx 4 (atmosphere)", "fx 5 (brightness)", "fx 6 (goblins)", "fx 7 (echoes)", "fx 8 (sci-fi)",
    "sitar", "banjo", "shamisen", "koto", "kalimba", "bagpipe", "fiddle", "shanai",
    "tinkle bell", "agogo", "steel drums", "woodblock", "taiko drum", "melodic tom", "synth drum", "reverse cymbal",
    "guitar fret noise", "breath noise", "seashore", "bird tweet", "telephone ring", "helicopter", "applause", "gunshot",
];

/// Percussions de \drummode : (nom court, nom long, note MIDI).
const BATTERIE: &[(&str, &str, i32)] = &[
    ("bda", "acousticbassdrum", 35), ("bd", "bassdrum", 36), ("ss", "sidestick", 37), ("sna", "acousticsnare", 38), ("sn", "snare", 38),
    ("hc", "handclap", 39), ("sne", "electricsnare", 40), ("tomfl", "lowfloortom", 41), ("hhc", "closedhihat", 42), ("hh", "hihat", 42),
    ("tomfh", "highfloortom", 43), ("hhp", "pedalhihat", 44), ("toml", "lowtom", 45), ("hho", "openhihat", 46), ("hhho", "halfopenhihat", 46),
    ("tomml", "lowmidtom", 47), ("tommh", "himidtom", 48), ("cymca", "crashcymbala", 49), ("cymc", "crashcymbal", 49), ("tomh", "hightom", 50),
    ("cymra", "ridecymbala", 51), ("cymr", "ridecymbal", 51), ("cymch", "chinesecymbal", 52), ("rb", "ridebell", 53), ("tamb", "tambourine", 54),
    ("cyms", "splashcymbal", 55), ("cb", "cowbell", 56), ("cymcb", "crashcymbalb", 57), ("vibs", "vibraslap", 58), ("cymrb", "ridecymbalb", 59),
    ("boh", "hibongo", 60), ("bol", "lobongo", 61), ("cghm", "mutehiconga", 62), ("cgho", "openhiconga", 63), ("cgl", "loconga", 64),
    ("timh", "hitimbale", 65), ("timl", "lotimbale", 66), ("agh", "hiagogo", 67), ("agl", "loagogo", 68), ("cab", "cabasa", 69),
    ("mar", "maracas", 70), ("whs", "shortwhistle", 71), ("whl", "longwhistle", 72), ("guis", "shortguiro", 73), ("guil", "longguiro", 74),
    ("cl", "claves", 75), ("wbh", "hiwoodblock", 76), ("wbl", "lowoodblock", 77), ("cuim", "mutecuica", 78), ("cuio", "opencuica", 79),
    ("trim", "mutetriangle", 80), ("tri", "opentriangle", 81),
];

// ─── Écriture ────────────────────────────────────────────────────────────

const NOMS_NL: [&str; 7] = ["c", "d", "e", "f", "g", "a", "b"];

fn hauteur_ly(h: &Hauteur) -> String {
    let mut s = NOMS_NL[h.lettre as usize % 7].to_string();
    for _ in 0..h.alteration.max(0) {
        s.push_str("is");
    }
    for _ in 0..(-h.alteration).max(0) {
        // ees → es, aes → as.
        if s == "e" || s == "a" {
            s.push('s');
        } else {
            s.push_str("es");
        }
    }
    let o = h.octave.unwrap_or(4) - 3;
    for _ in 0..o.max(0) {
        s.push('\'');
    }
    for _ in 0..(-o).max(0) {
        s.push(',');
    }
    s
}

fn duree_ly(f: &ecriture::Figure) -> String {
    let mut s = if f.base < 0 { "\\breve".to_string() } else { (1i64 << f.base).to_string() };
    for _ in 0..f.points {
        s.push('.');
    }
    s
}

fn mode_ly(g: &Gamme) -> &'static str {
    let d: Vec<i32> = g.intervalles.iter().map(|i| i.demi_tons).collect();
    match d.as_slice() {
        [0, 2, 3, 5, 7, 8, 10] | [0, 2, 3, 5, 7, 8, 11] | [0, 2, 3, 5, 7, 9, 11] => "\\minor",
        [0, 2, 3, 5, 7, 9, 10] => "\\dorian",
        [0, 1, 3, 5, 7, 8, 10] => "\\phrygian",
        [0, 2, 4, 6, 7, 9, 11] => "\\lydian",
        [0, 2, 4, 5, 7, 9, 10] => "\\mixolydian",
        [0, 1, 3, 5, 6, 8, 10] => "\\locrian",
        _ => "\\major",
    }
}

fn nom_batterie(midi: i32) -> &'static str {
    BATTERIE.iter().find(|x| x.2 == midi && x.0 != "sna" && x.0 != "hhc").map(|x| x.0).unwrap_or("sn")
}

fn element_ly(e: &Element, percussion: bool) -> String {
    let d = duree_ly(&e.figure);
    let mut s = if e.silence() {
        if e.invisible { format!("s{d}") } else { format!("r{d}") }
    } else {
        let noms: Vec<String> = e.notes.iter().map(|h| if percussion { nom_batterie(h.midi()).to_string() } else { hauteur_ly(h) }).collect();
        if noms.len() == 1 { format!("{}{d}", noms[0]) } else { format!("<{}>{d}", noms.join(" ")) }
    };
    if e.lie {
        s.push('~');
    }
    if e.articulation.staccato {
        s.push_str("-.");
    }
    if e.articulation.accent {
        s.push_str("->");
    }
    if e.articulation.tenuto {
        s.push_str("--");
    }
    if e.articulation.point_orgue {
        s.push_str("\\fermata");
    }
    if let Some(n) = &e.nuance {
        let n = n.trim_end_matches('.');
        match n {
            "ppp" | "pp" | "p" | "mp" | "mf" | "f" | "ff" | "fff" | "sfz" | "fp" => s.push_str(&format!("\\{n}")),
            "cresc" => s.push_str("\\<"),
            "dim" | "decresc" => s.push_str("\\>"),
            _ => {}
        }
    }
    s
}

/// Accord en \chordmode : « c:m7 », « g:7/b ».
fn accord_ly(a: &Accord) -> String {
    let mut s = hauteur_ly(&a.fondamentale.sans_octave());
    let s0 = s.trim_end_matches(['\'', ',']).to_string();
    s = s0;
    let suffixe = a.type_accord().map(|t| t.suffixe).unwrap_or("");
    let m = match suffixe {
        "" => "",
        "m" => ":m",
        "7" => ":7",
        "maj7" => ":maj7",
        "m7" => ":m7",
        "dim" => ":dim",
        "dim7" => ":dim7",
        "aug" => ":aug",
        "m7b5" => ":m7.5-",
        "sus4" => ":sus4",
        "sus2" => ":sus2",
        "6" => ":6",
        "m6" => ":m6",
        "9" => ":9",
        "maj9" => ":maj9",
        "m9" => ":m9",
        "11" => ":11",
        "13" => ":13",
        "add9" => ":5.9",
        "7sus4" => ":7sus4",
        "mmaj7" => ":m7+",
        _ => {
            // Autres : par la tierce.
            if a.intervalles.iter().any(|i| i.demi_tons == 3) { ":m" } else { "" }
        }
    };
    s.push_str(m);
    if let Some(b) = a.basse {
        let nb = hauteur_ly(&b.sans_octave());
        s.push('/');
        s.push_str(nb.trim_end_matches(['\'', ',']));
    }
    s
}

/// Durée quelconque (en noires) en LilyPond : figure exacte ou valeur multipliée.
fn duree_libre(d: Temps) -> String {
    if let Some(f) = ecriture::figure_de(d).filter(|f| f.nolet.is_none()) {
        return duree_ly(&f);
    }
    let r = (d / 4).reduced();
    format!("1*{}/{}", r.numer(), r.denom())
}

pub fn ecrire(m: &Morceau) -> String {
    let mut s = String::from("\\version \"2.24.0\"\n\\language \"nederlands\"\n\n");
    s.push_str("\\header {\n");
    s.push_str(&format!("  title = \"{}\"\n", m.titre.clone().unwrap_or_default().replace('"', "\\\"")));
    if let Some(c) = &m.compositeur {
        s.push_str(&format!("  composer = \"{}\"\n", c.replace('"', "\\\"")));
    }
    s.push_str("  tagline = \"Fari\"\n}\n\n");
    let mut staves = Vec::new();
    for (ip, p) in m.pistes.iter().enumerate() {
        let mesures = ecriture::mesures(m, ip);
        let percussion = p.percussion();
        let nb = mesures.iter().map(|x| x.voix.len()).max().unwrap_or(1);
        let mut voix_txt = Vec::new();
        let mut paroles: Vec<String> = Vec::new();
        for iv in 0..nb {
            let mut v = String::new();
            for (k, mes) in mesures.iter().enumerate() {
                if k == 0 && iv == 0 && !percussion {
                    if let Some(g) = &m.tonalite {
                        v.push_str(&format!("\\key {} {} ", hauteur_ly(&g.tonique.sans_octave()).trim_end_matches(['\'', ',']), mode_ly(g)));
                    }
                }
                if mes.nouvelle_signature && iv == 0 {
                    v.push_str(&format!("\\time {}/{} ", mes.signature.0, mes.signature.1));
                }
                if k == 0 && iv == 0 && !m.anacrouse.is_zero() {
                    v.push_str(&format!("\\partial {} ", duree_libre(m.anacrouse)));
                }
                if let (Some(tp), 0) = (mes.tempo, iv) {
                    v.push_str(&format!("\\tempo 4 = {} ", crate::musique::fmt_nombre(tp.round())));
                }
                match mes.voix.get(iv) {
                    Some(els) => {
                        for e in els {
                            if let Some((n, q)) = e.nolet_debut {
                                v.push_str(&format!("\\tuplet {n}/{q} {{ "));
                            }
                            v.push_str(&element_ly(e, percussion));
                            if e.nolet_fin {
                                v.push_str(" }");
                            }
                            v.push(' ');
                            if iv == 0 && !e.silence() && !e.suite {
                                paroles.push(match &e.parole {
                                    Some(sy) => match sy.strip_suffix('-') {
                                        Some(debut) => format!("{} --", ly_texte(debut)),
                                        None => ly_texte(sy),
                                    },
                                    None => "_".into(),
                                });
                            }
                        }
                    }
                    None => v.push_str(&format!("s{} ", duree_libre(mes.duree))),
                }
                let derniere = k + 1 == mesures.len();
                v.push_str(if derniere { "\\bar \"|.\"" } else { "|" });
                v.push_str(if (k + 1) % 4 == 0 { "\n    " } else { " " });
            }
            voix_txt.push(v);
        }
        let nom = p.nom.replace('"', "'");
        let midi = if percussion { "drums".to_string() } else { INSTRUMENTS_MIDI[p.instrument.programme as usize % 128].to_string() };
        let bas = p.evenements.iter().map(|e| e.note.midi()).sum::<i32>() < 55 * p.evenements.len().max(1) as i32;
        let cle = if percussion { "" } else if p.cle.as_deref() == Some("fa") || bas { "\\clef bass " } else { "" };
        let contenu = if voix_txt.len() == 1 {
            format!("{{\n    {cle}{}\n  }}", voix_txt[0].trim_end())
        } else {
            let voix: Vec<String> = voix_txt.iter().map(|v| format!("{{ {} }}", v.trim_end())).collect();
            format!("{{\n    {cle}<< {} >>\n  }}", voix.join(" \\\\\n    "))
        };
        let (contexte, mode) = if percussion { ("DrumStaff", "\\drummode ") } else { ("Staff", "") };
        let mut st = format!("  \\new {contexte} \\with {{ instrumentName = \"{nom}\" midiInstrument = \"{midi}\" }} {mode}{contenu}\n");
        if paroles.iter().any(|x| x != "_") {
            st.push_str(&format!("  \\addlyrics {{ {} }}\n", paroles.join(" ")));
        }
        // Symboles d'accords de la piste.
        if !p.accords.is_empty() {
            let mut c = String::from("  \\new ChordNames \\chordmode { ");
            let mut pos = Temps::zero();
            let fin = m.fin();
            for (k, (x, a)) in p.accords.iter().enumerate() {
                if *x > pos {
                    c.push_str(&format!("s{} ", duree_libre(*x - pos)));
                }
                let suivant = p.accords.get(k + 1).map(|y| y.0).unwrap_or(fin).max(*x + t(1, 4));
                // « racine durée [:suffixe] [/basse] ».
                let a_ly = accord_ly(a);
                let (corps, basse) = match a_ly.split_once('/') {
                    Some((n, b)) => (n.to_string(), format!("/{b}")),
                    None => (a_ly.clone(), String::new()),
                };
                let (racine, suffixe) = match corps.split_once(':') {
                    Some((r, s2)) => (r.to_string(), format!(":{s2}")),
                    None => (corps.clone(), String::new()),
                };
                c.push_str(&format!("{racine}{}{suffixe}{basse} ", duree_libre(suivant - *x)));
                pos = suivant;
            }
            c.push_str("}\n");
            staves.insert(0, c);
        }
        staves.push(st);
    }
    s.push_str("\\score {\n  <<\n");
    for st in staves {
        s.push_str(&st);
    }
    s.push_str("  >>\n  \\layout { }\n  \\midi { }\n}\n");
    s
}

fn ly_texte(s: &str) -> String {
    if s.chars().all(|c| c.is_alphabetic() || c == '\'') && !s.is_empty() {
        s.to_string()
    } else {
        format!("\"{}\"", s.replace('"', "\\\""))
    }
}

// ─── Lecture : jetons ────────────────────────────────────────────────────

#[derive(Clone, Debug, PartialEq)]
enum J {
    Mot(String),
    Commande(String),
    Texte(String),
    Nombre(String),
    Ouvre,
    Ferme,
    OuvreSimul,
    FermeSimul,
    OuvreAccord,
    FermeAccord,
    SepVoix,
    Egal,
    Symbole(String),
}

fn decouper(texte: &str) -> Vec<J> {
    let c: Vec<char> = texte.chars().collect();
    let mut v = Vec::new();
    let mut i = 0;
    while i < c.len() {
        let x = c[i];
        match x {
            '%' => {
                if c.get(i + 1) == Some(&'{') {
                    i += 2;
                    while i + 1 < c.len() && !(c[i] == '%' && c[i + 1] == '}') {
                        i += 1;
                    }
                    i += 2;
                } else {
                    while i < c.len() && c[i] != '\n' {
                        i += 1;
                    }
                }
            }
            c0 if c0.is_whitespace() => i += 1,
            '"' => {
                i += 1;
                let mut s = String::new();
                while i < c.len() && c[i] != '"' {
                    if c[i] == '\\' && i + 1 < c.len() {
                        i += 1;
                    }
                    s.push(c[i]);
                    i += 1;
                }
                i += 1;
                v.push(J::Texte(s));
            }
            '{' => {
                v.push(J::Ouvre);
                i += 1;
            }
            '}' => {
                v.push(J::Ferme);
                i += 1;
            }
            '<' if c.get(i + 1) == Some(&'<') => {
                v.push(J::OuvreSimul);
                i += 2;
            }
            '>' if c.get(i + 1) == Some(&'>') => {
                v.push(J::FermeSimul);
                i += 2;
            }
            '<' => {
                v.push(J::OuvreAccord);
                i += 1;
            }
            '>' => {
                v.push(J::FermeAccord);
                i += 1;
            }
            '\\' => {
                if c.get(i + 1) == Some(&'\\') {
                    v.push(J::SepVoix);
                    i += 2;
                    continue;
                }
                i += 1;
                let mut s = String::new();
                // \< \> \! \( \) : commandes d'un signe.
                if i < c.len() && !c[i].is_alphabetic() {
                    s.push(c[i]);
                    i += 1;
                } else {
                    while i < c.len() && (c[i].is_alphanumeric() || c[i] == '-' && c.get(i + 1).is_some_and(|y| y.is_alphabetic())) {
                        s.push(c[i]);
                        i += 1;
                    }
                }
                v.push(J::Commande(s));
            }
            '=' => {
                v.push(J::Egal);
                i += 1;
            }
            '#' => {
                // Expression Scheme : un seul jeton (une chaîne reste une chaîne).
                i += 1;
                if c.get(i) == Some(&'"') {
                    continue;
                }
                if c.get(i) == Some(&'\'') || c.get(i) == Some(&'`') {
                    i += 1;
                }
                if c.get(i) == Some(&'(') {
                    let mut n = 0;
                    while i < c.len() {
                        match c[i] {
                            '(' => n += 1,
                            ')' => {
                                n -= 1;
                                if n == 0 {
                                    i += 1;
                                    break;
                                }
                            }
                            _ => {}
                        }
                        i += 1;
                    }
                } else {
                    while i < c.len() && !c[i].is_whitespace() && !matches!(c[i], '}' | '{' | ')') {
                        i += 1;
                    }
                }
                v.push(J::Symbole("#".into()));
            }
            c0 if c0.is_ascii_digit() => {
                let mut s = String::new();
                while i < c.len() && (c[i].is_ascii_digit() || c[i] == '.' || c[i] == '/' && c.get(i + 1).is_some_and(|y| y.is_ascii_digit())) {
                    s.push(c[i]);
                    i += 1;
                }
                v.push(J::Nombre(s));
            }
            c0 if c0.is_alphabetic() => {
                let mut s = String::new();
                while i < c.len() && (c[i].is_alphabetic() || c[i] == '-' && c.get(i + 1).is_some_and(|y| y.is_alphabetic()) && !s.is_empty() && s.chars().any(|z| z.is_uppercase())) {
                    s.push(c[i]);
                    i += 1;
                }
                v.push(J::Mot(s));
            }
            _ => {
                // Signes : ' , ~ ( ) [ ] | . * - _ ^ ! ? : …
                let mut s = String::from(x);
                if matches!(x, '-' | '_' | '^') {
                    if let Some(&y) = c.get(i + 1) {
                        if matches!(y, '.' | '>' | '-' | '^' | '+' | '!' | '_') {
                            s.push(y);
                            i += 1;
                        }
                    }
                }
                v.push(J::Symbole(s));
                i += 1;
            }
        }
    }
    v
}

// ─── Lecture : interprétation ────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq)]
enum Langue {
    Neerlandais,
    Francais,
    Anglais,
    Italien,
    Allemand,
}

/// Nom de note LilyPond → (lettre, altération).
fn nom_note(mot: &str, langue: Langue) -> Option<(u8, i8)> {
    let m = mot;
    let (base, reste): (u8, &str) = match langue {
        Langue::Francais | Langue::Italien => {
            let bas = m.to_lowercase();
            let table: [(&str, u8); 8] = [("sol", 4), ("do", 0), ("ré", 1), ("re", 1), ("mi", 2), ("fa", 3), ("la", 5), ("si", 6)];
            let (n, l) = table.iter().find(|(n, _)| bas.starts_with(n))?;
            (*l, &m[m.char_indices().nth(n.chars().count()).map(|x| x.0).unwrap_or(m.len())..])
        }
        _ => {
            let l = match m.chars().next()? {
                'c' => 0,
                'd' => 1,
                'e' => 2,
                'f' => 3,
                'g' => 4,
                'a' => 5,
                'b' if langue != Langue::Allemand => 6,
                'h' if langue == Langue::Allemand => 6,
                'b' => 6,
                _ => return None,
            };
            (l, &m[1..])
        }
    };
    let mut alt: i8 = if langue == Langue::Allemand && m == "b" { -1 } else { 0 };
    let mut r = reste;
    while !r.is_empty() {
        let (d, n) = match langue {
            Langue::Neerlandais | Langue::Allemand => {
                if r.starts_with("is") {
                    (1, 2)
                } else if r.starts_with("es") {
                    (-1, 2)
                } else if r.starts_with('s') && (base == 2 || base == 5) {
                    (-1, 1)
                } else if r.starts_with("ih") || r.starts_with("eh") {
                    (0, 2)
                } else {
                    return None;
                }
            }
            Langue::Francais | Langue::Italien => {
                if r.starts_with("dd") || r.starts_with('x') {
                    (2, if r.starts_with('x') { 1 } else { 2 })
                } else if r.starts_with('d') || r.starts_with('#') {
                    (1, 1)
                } else if r.starts_with("bb") {
                    (-2, 2)
                } else if r.starts_with('b') {
                    (-1, 1)
                } else {
                    return None;
                }
            }
            Langue::Anglais => {
                if r.starts_with("-sharpsharp") {
                    (2, 11)
                } else if r.starts_with("-sharp") {
                    (1, 6)
                } else if r.starts_with("-flatflat") {
                    (-2, 9)
                } else if r.starts_with("-flat") {
                    (-1, 5)
                } else if r.starts_with('x') {
                    (2, 1)
                } else if r.starts_with('s') {
                    (1, 1)
                } else if r.starts_with('f') {
                    (-1, 1)
                } else {
                    return None;
                }
            }
        };
        alt += d;
        r = &r[n.min(r.len())..];
    }
    Some((base, alt))
}

#[derive(Clone)]
struct Etat {
    langue: Langue,
    /// Référence du mode relatif (None : absolu).
    relatif: Option<Hauteur>,
    /// Octave du mode \fixed (None : absolu c = do2).
    fixe: Option<i32>,
    duree: Temps,
    piste: usize,
    voix: u8,
    transposition: i32,
    batterie: bool,
    accords_mode: bool,
    paroles_mode: bool,
}

struct Pistes {
    pistes: Vec<Piste>,
    /// Notes (piste, index) dans l'ordre, pour \addlyrics.
    dernieres_notes: Vec<(usize, usize)>,
    accords: Vec<(Temps, Accord)>,
    tempo: Option<f64>,
    tempos: Vec<(Temps, f64)>,
    mesure: Option<(u32, u32)>,
    mesures: Vec<(Temps, (u32, u32))>,
    tonalite: Option<Gamme>,
    anacrouse: Temps,
    titre: Option<String>,
    compositeur: Option<String>,
    variables: HashMap<String, Vec<J>>,
    dernier_accord: Vec<Hauteur>,
    liees: Vec<(usize, usize)>,
    nuance: Option<String>,
}

struct Lecteur<'a> {
    j: &'a [J],
    i: usize,
}

impl<'a> Lecteur<'a> {
    fn voir(&self) -> Option<&'a J> {
        self.j.get(self.i)
    }
    fn prendre(&mut self) -> Option<&'a J> {
        let x = self.j.get(self.i);
        self.i += 1;
        x
    }
    /// Saute un bloc { … } (avec imbrications).
    fn sauter_bloc(&mut self) {
        if self.voir() != Some(&J::Ouvre) {
            return;
        }
        let mut n = 0;
        while let Some(x) = self.prendre() {
            match x {
                J::Ouvre => n += 1,
                J::Ferme => {
                    n -= 1;
                    if n == 0 {
                        return;
                    }
                }
                _ => {}
            }
        }
    }
    /// Jetons d'un bloc { … } ou << … >> (sans les accolades extérieures).
    fn bloc(&mut self) -> Vec<J> {
        let (ouvre, ferme) = match self.voir() {
            Some(J::Ouvre) => (J::Ouvre, J::Ferme),
            Some(J::OuvreSimul) => (J::OuvreSimul, J::FermeSimul),
            _ => return Vec::new(),
        };
        self.i += 1;
        let mut n = 1;
        let mut v = Vec::new();
        while let Some(x) = self.prendre() {
            if *x == ouvre {
                n += 1;
            } else if *x == ferme {
                n -= 1;
                if n == 0 {
                    break;
                }
            }
            v.push(x.clone());
        }
        v
    }
}

/// Lit une hauteur (nom + octaves + ! ? =…) en tenant compte du mode.
fn lire_hauteur(l: &mut Lecteur, mot: &str, e: &mut Etat, mettre_a_jour: bool) -> Option<Hauteur> {
    let (lettre, alt) = nom_note(mot, e.langue)?;
    let mut octaves = 0i32;
    while let Some(J::Symbole(s)) = l.voir() {
        match s.as_str() {
            "'" => octaves += 1,
            "," => octaves -= 1,
            "!" | "?" => {}
            _ => break,
        }
        l.i += 1;
    }
    // Contrôle d'octave « = ' » : la hauteur est donnée absolument.
    let mut controle: Option<i32> = None;
    if l.voir() == Some(&J::Egal) {
        if let Some(J::Symbole(s)) = l.j.get(l.i + 1) {
            if s == "'" || s == "," {
                l.i += 1;
                let mut o = 0;
                while let Some(J::Symbole(s)) = l.voir() {
                    match s.as_str() {
                        "'" => o += 1,
                        "," => o -= 1,
                        _ => break,
                    }
                    l.i += 1;
                }
                controle = Some(o);
            }
        } else if matches!(l.j.get(l.i + 1), Some(J::Mot(_)) | Some(J::Nombre(_)) | Some(J::Ferme) | None) {
            l.i += 1;
            controle = Some(0);
        }
    }
    let octave = if let Some(o) = controle {
        3 + o
    } else if let Some(r) = e.relatif {
        // La plus proche de la précédente (à moins d'une quarte), puis ' et ,.
        // Position diatonique la plus proche (une quarte au plus).
        let pr = r.octave.unwrap_or(4) * 7 + r.lettre as i32;
        let mut p = r.octave.unwrap_or(4) * 7 + lettre as i32;
        while p - pr > 3 {
            p -= 7;
        }
        while pr - p > 3 {
            p += 7;
        }
        p.div_euclid(7) + octaves
    } else if let Some(f) = e.fixe {
        f + octaves
    } else {
        3 + octaves
    };
    let h = Hauteur { lettre, alteration: alt, octave: Some(octave), cents: 0.0 };
    if mettre_a_jour && e.relatif.is_some() {
        e.relatif = Some(h);
    }
    Some(h)
}

/// Durée : « 4 », « 8. », « \breve », « 2*3/4 ». None si absente.
fn lire_duree(l: &mut Lecteur) -> Option<Temps> {
    let mut d = match l.voir() {
        Some(J::Nombre(n)) => {
            let (corps, _) = n.split_once('/').unwrap_or((n, ""));
            let base: String = corps.chars().take_while(|c| c.is_ascii_digit()).collect();
            let points = corps.chars().filter(|c| *c == '.').count();
            let b: i64 = base.parse().ok()?;
            if b == 0 || (b & (b - 1)) != 0 {
                return None;
            }
            l.i += 1;
            let mut d = t(4, b);
            let mut x = d;
            for _ in 0..points {
                x /= 2;
                d += x;
            }
            d
        }
        Some(J::Commande(c)) if c == "breve" || c == "longa" => {
            l.i += 1;
            Temps::from_integer(if c == "breve" { 8 } else { 16 })
        }
        _ => return None,
    };
    // Points séparés (« 4 . ») et multiplicateurs « *3/4 », « *2 ».
    while let Some(J::Symbole(s)) = l.voir() {
        if s == "." {
            d = d * 3 / 2;
            l.i += 1;
        } else if s == "*" {
            l.i += 1;
            if let Some(J::Nombre(n)) = l.voir() {
                let k = match n.split_once('/') {
                    Some((a, b)) => t(a.parse().unwrap_or(1), b.parse().unwrap_or(1).max(1)),
                    None => Temps::from_integer(n.parse().unwrap_or(1)),
                };
                d *= k;
                l.i += 1;
            }
        } else {
            break;
        }
    }
    Some(d)
}

/// Articulations, nuances, liaison après une note.
fn lire_suffixes(l: &mut Lecteur, art: &mut Articulation, nuance: &mut Option<String>) -> bool {
    let mut lie = false;
    loop {
        match l.voir() {
            Some(J::Symbole(s)) => {
                match s.as_str() {
                    "~" => lie = true,
                    "-." | "^." | "_." => art.staccato = true,
                    "->" | "^>" | "_>" => art.accent = true,
                    "--" | "^-" | "_-" => art.tenuto = true,
                    "-!" | "^!" | "_!" => art.staccato = true,
                    "-^" | "-+" | "-_" | "^^" | "^+" | "_^" | "__" => {}
                    "(" | ")" | "[" | "]" | ":" => {}
                    "-" | "^" | "_" => {
                        // Direction avant une commande (« -\fermata », « ^"texte" »).
                        l.i += 1;
                        continue;
                    }
                    _ => break,
                }
                l.i += 1;
                if s == ":" {
                    // Trémolo « c4:16 » : la durée qui suit est ignorée.
                    if matches!(l.voir(), Some(J::Nombre(_))) {
                        l.i += 1;
                    }
                }
            }
            Some(J::Commande(c)) => {
                match c.as_str() {
                    "fermata" | "shortfermata" | "longfermata" | "verylongfermata" => art.point_orgue = true,
                    "staccato" | "staccatissimo" => art.staccato = true,
                    "accent" | "marcato" => art.accent = true,
                    "tenuto" | "portato" => art.tenuto = true,
                    "ppppp" | "pppp" | "ppp" | "pp" | "p" | "mp" | "mf" | "f" | "ff" | "fff" | "ffff" | "sfz" | "fp" | "sf" | "sff" | "rfz" => *nuance = Some(c.clone()),
                    "<" | "cresc" => *nuance = Some("cresc.".into()),
                    ">" | "decresc" | "dim" => *nuance = Some("dim.".into()),
                    "!" | "(" | ")" | "trill" | "prall" | "mordent" | "turn" | "upbow" | "downbow" | "open" | "stopped" | "flageolet" | "espressivo" | "arpeggio" | "glissando" | "laissezVibrer" | "repeatTie" | "startTrillSpan" | "stopTrillSpan" | "sustainOn" | "sustainOff" | "breathe" | "segno" | "coda" | "snappizzicato" | "thumb" | "lheel" | "rheel" | "ltoe" | "rtoe" | "harmonic" | "noBeam" => {}
                    "markup" => {
                        l.i += 1;
                        if l.voir() == Some(&J::Ouvre) {
                            l.sauter_bloc();
                        } else {
                            l.i += 1;
                        }
                        continue;
                    }
                    "tweak" => {
                        l.i += 3;
                        continue;
                    }
                    _ => break,
                }
                l.i += 1;
            }
            Some(J::Texte(_)) if l.i > 0 && matches!(l.j.get(l.i - 1), Some(J::Symbole(s)) if s == "^" || s == "_" || s == "-") => {
                l.i += 1;
            }
            _ => break,
        }
    }
    lie
}

impl Pistes {
    fn piste(&mut self, i: usize) -> &mut Piste {
        while self.pistes.len() <= i {
            let n = self.pistes.len() + 1;
            self.pistes.push(Piste::new(&format!("portée {n}"), instrument::defaut()));
        }
        &mut self.pistes[i]
    }

    fn noter(&mut self, e: &Etat, pos: Temps, notes: &[Hauteur], d: Temps, art: Articulation, lie: bool) {
        let force = self.nuance.as_deref().and_then(crate::musique::notation::force_nuance).unwrap_or(0.7);
        let nuance = self.nuance.take();
        let mut nouvelles = Vec::new();
        let anciennes = std::mem::take(&mut self.liees);
        let ip = if e.piste == usize::MAX { 0 } else { e.piste };
        for (k, h) in notes.iter().enumerate() {
            let mut h = *h;
            if e.transposition != 0 {
                h = Hauteur::depuis_midi(h.midi() + e.transposition, e.transposition < 0);
            }
            // Suite d'une note liée.
            if let Some(&(jp, je)) = anciennes.iter().find(|(jp, je)| *jp == ip && self.pistes.get(*jp).and_then(|p| p.evenements.get(*je)).is_some_and(|x| x.note.midi() == h.midi() && x.fin() == pos)) {
                self.pistes[jp].evenements[je].duree += d;
                if lie {
                    nouvelles.push((jp, je));
                }
                continue;
            }
            let mut ev = Evenement::new(pos, d, h, force);
            ev.articulation = art;
            ev.voix = e.voix;
            if k == 0 {
                ev.nuance = nuance.clone();
            }
            let p = self.piste(ip);
            p.evenements.push(ev);
            let je = p.evenements.len() - 1;
            if k == 0 {
                self.dernieres_notes.push((ip, je));
            }
            if lie {
                nouvelles.push((ip, je));
            }
        }
        self.liees = nouvelles;
    }
}

/// Interprète une suite de jetons à partir de `pos` ; rend la fin.
fn musique(l: &mut Lecteur, e: &mut Etat, p: &mut Pistes, pos: Temps, profondeur: usize) -> Temps {
    let mut pos = pos;
    if profondeur > 200 {
        return pos;
    }
    while let Some(j) = l.voir() {
        match j {
            J::Ferme | J::FermeSimul => break,
            J::Ouvre => {
                let bloc = l.bloc();
                let mut l2 = Lecteur { j: &bloc, i: 0 };
                pos = musique(&mut l2, e, p, pos, profondeur + 1);
            }
            J::OuvreSimul => {
                let bloc = l.bloc();
                pos = simultane(&bloc, e, p, pos, profondeur);
            }
            J::SepVoix => {
                l.i += 1;
            }
            J::OuvreAccord => {
                l.i += 1;
                let mut notes = Vec::new();
                let mut e2 = e.clone();
                let premier_ref = e.relatif;
                let mut premiere: Option<Hauteur> = None;
                while let Some(x) = l.voir() {
                    match x {
                        J::FermeAccord => {
                            l.i += 1;
                            break;
                        }
                        J::Mot(m) => {
                            l.i += 1;
                            let m = m.clone();
                            if e.batterie {
                                if let Some(n) = BATTERIE.iter().find(|b| b.0 == m || b.1 == m) {
                                    notes.push(Hauteur::depuis_midi(n.2, false));
                                }
                                continue;
                            }
                            if let Some(h) = lire_hauteur(l, &m, &mut e2, true) {
                                if premiere.is_none() {
                                    premiere = Some(h);
                                }
                                notes.push(h);
                            }
                        }
                        _ => {
                            l.i += 1;
                        }
                    }
                }
                if premier_ref.is_some() {
                    e.relatif = premiere.or(premier_ref);
                }
                let d = lire_duree(l).unwrap_or(e.duree);
                e.duree = d;
                let mut art = Articulation::default();
                let mut nuance = None;
                let lie = lire_suffixes(l, &mut art, &mut nuance);
                if nuance.is_some() {
                    p.nuance = nuance;
                }
                p.dernier_accord = notes.clone();
                p.noter(e, pos, &notes, d, art, lie);
                pos += d;
            }
            J::Mot(m) => {
                let m = m.clone();
                l.i += 1;
                if e.paroles_mode {
                    continue;
                }
                match m.as_str() {
                    "r" | "s" | "R" => {
                        let d = lire_duree(l).unwrap_or(e.duree);
                        e.duree = d;
                        let mut art = Articulation::default();
                        let mut nuance = None;
                        lire_suffixes(l, &mut art, &mut nuance);
                        if nuance.is_some() {
                            p.nuance = nuance;
                        }
                        pos += d;
                        p.liees.clear();
                    }
                    "q" => {
                        let d = lire_duree(l).unwrap_or(e.duree);
                        e.duree = d;
                        let mut art = Articulation::default();
                        let mut nuance = None;
                        let lie = lire_suffixes(l, &mut art, &mut nuance);
                        let notes = p.dernier_accord.clone();
                        p.noter(e, pos, &notes, d, art, lie);
                        pos += d;
                    }
                    _ if e.accords_mode => {
                        // \chordmode : « c1 », « g:7 », « a2:m7/e ».
                        let (lettre, alt) = match nom_note(&m, e.langue) {
                            Some(x) => x,
                            None => continue,
                        };
                        let d = lire_duree(l).unwrap_or(e.duree);
                        e.duree = d;
                        let mut suffixe = String::new();
                        let mut basse: Option<Hauteur> = None;
                        if let Some(J::Symbole(s)) = l.voir() {
                            if s == ":" {
                                l.i += 1;
                                while let Some(x) = l.voir() {
                                    match x {
                                        J::Mot(w) => suffixe.push_str(w),
                                        J::Nombre(n) => suffixe.push_str(n),
                                        J::Symbole(s) if s == "." || s == "+" || s == "-" || s == "^" => suffixe.push_str(s),
                                        _ => break,
                                    }
                                    l.i += 1;
                                }
                            }
                        }
                        if let Some(J::Symbole(s)) = l.voir() {
                            if s == "/" {
                                l.i += 1;
                                if let Some(J::Mot(b)) = l.voir() {
                                    if let Some((lb, ab)) = nom_note(b, e.langue) {
                                        basse = Some(Hauteur { lettre: lb, alteration: ab, octave: None, cents: 0.0 });
                                    }
                                    l.i += 1;
                                }
                            }
                        }
                        let racine = Hauteur { lettre, alteration: alt, octave: None, cents: 0.0 };
                        let suff = match suffixe.as_str() {
                            "" => "",
                            "m" => "m",
                            "7" => "7",
                            "maj7" | "maj" => "maj7",
                            "m7" => "m7",
                            "dim" => "dim",
                            "dim7" => "dim7",
                            "aug" => "aug",
                            "m7.5-" => "m7b5",
                            "sus4" | "sus" => "sus4",
                            "sus2" => "sus2",
                            "6" => "6",
                            "m6" => "m6",
                            "9" => "9",
                            "maj9" => "maj9",
                            "m9" => "m9",
                            "11" => "11",
                            "13" => "13",
                            "5.9" | "add9" => "add9",
                            "m7+" => "mmaj7",
                            "7sus4" => "7sus4",
                            autre => autre,
                        };
                        let nom = format!("{}{}", racine.nom_lettre_anglaise(), suff);
                        if let Some(mut a) = accord::lire(&nom).or_else(|| accord::lire(&racine.nom_lettre_anglaise())) {
                            a.basse = basse;
                            if m != "s" && m != "r" {
                                p.accords.push((pos, a));
                            }
                        }
                        pos += d;
                    }
                    _ if e.batterie => {
                        let note = BATTERIE.iter().find(|b| b.0 == m || b.1 == m).map(|b| b.2);
                        let d = lire_duree(l).unwrap_or(e.duree);
                        e.duree = d;
                        let mut art = Articulation::default();
                        let mut nuance = None;
                        let lie = lire_suffixes(l, &mut art, &mut nuance);
                        if nuance.is_some() {
                            p.nuance = nuance;
                        }
                        if let Some(n) = note {
                            p.noter(e, pos, &[Hauteur::depuis_midi(n, false)], d, art, lie);
                        }
                        pos += d;
                    }
                    _ => {
                        let Some(h) = lire_hauteur(l, &m, e, true) else { continue };
                        let d = lire_duree(l).unwrap_or(e.duree);
                        e.duree = d;
                        let mut art = Articulation::default();
                        let mut nuance = None;
                        let lie = lire_suffixes(l, &mut art, &mut nuance);
                        if nuance.is_some() {
                            p.nuance = nuance;
                        }
                        p.dernier_accord = vec![h];
                        p.noter(e, pos, &[h], d, art, lie);
                        pos += d;
                    }
                }
            }
            J::Commande(c) => {
                let c = c.clone();
                l.i += 1;
                pos = commande(&c, l, e, p, pos, profondeur);
            }
            J::Symbole(_) | J::Nombre(_) | J::Texte(_) | J::Egal | J::FermeAccord => {
                // Suffixes isolés, barres « | », etc.
                let mut art = Articulation::default();
                let mut nuance = None;
                let avant = l.i;
                lire_suffixes(l, &mut art, &mut nuance);
                if nuance.is_some() {
                    p.nuance = nuance;
                }
                if art.point_orgue {
                    if let Some(&(ip, ie)) = p.dernieres_notes.last() {
                        p.pistes[ip].evenements[ie].articulation.point_orgue = true;
                    }
                }
                if l.i == avant {
                    l.i += 1;
                }
            }
        }
    }
    pos
}

/// << A B >> ou << A \\ B >> : tout part de `pos`.
fn simultane(bloc: &[J], e: &mut Etat, p: &mut Pistes, pos: Temps, profondeur: usize) -> Temps {
    // Découpe aux « \\ » de premier niveau : voix d'une même portée.
    let mut parts: Vec<Vec<J>> = vec![Vec::new()];
    let mut n = 0i32;
    for j in bloc {
        match j {
            J::Ouvre | J::OuvreSimul => n += 1,
            J::Ferme | J::FermeSimul => n -= 1,
            _ => {}
        }
        if *j == J::SepVoix && n == 0 {
            parts.push(Vec::new());
        } else {
            parts.last_mut().expect("partie").push(j.clone());
        }
    }
    let mut fin = pos;
    let separees = parts.len() > 1;
    for (k, part) in parts.iter().enumerate() {
        // Sans « \\ » : chaque expression de premier niveau commence en même temps.
        let mut l = Lecteur { j: part, i: 0 };
        let mut e2 = e.clone();
        if separees {
            e2.voix = e.voix + k as u8;
        }
        let mut sous = 0u8;
        while l.voir().is_some() {
            let debut = l.i;
            let mut e3 = e2.clone();
            if !separees {
                e3.voix = e2.voix + sous;
            }
            let f = expression(&mut l, &mut e3, p, pos, profondeur + 1);
            fin = fin.max(f);
            if l.i == debut {
                l.i += 1;
            }
            // Les réglages globaux (langue) restent ; la durée aussi.
            e.langue = e3.langue;
            sous = sous.saturating_add(1);
        }
    }
    fin
}

/// Une expression musicale (pour << >> sans \\).
fn expression(l: &mut Lecteur, e: &mut Etat, p: &mut Pistes, pos: Temps, profondeur: usize) -> Temps {
    match l.voir() {
        Some(J::Ouvre) => {
            let bloc = l.bloc();
            let mut l2 = Lecteur { j: &bloc, i: 0 };
            musique(&mut l2, e, p, pos, profondeur + 1)
        }
        Some(J::OuvreSimul) => {
            let bloc = l.bloc();
            simultane(&bloc, e, p, pos, profondeur + 1)
        }
        Some(J::Commande(c)) => {
            let c = c.clone();
            l.i += 1;
            commande(&c, l, e, p, pos, profondeur)
        }
        _ => {
            // Une note isolée : lue avec le reste comme une suite.
            let debut = l.i;
            let mut l2 = Lecteur { j: &l.j[debut..], i: 0 };
            let f = musique(&mut l2, e, p, pos, profondeur + 1);
            l.i = debut + l2.i.max(1);
            f
        }
    }
}

/// Commandes LilyPond (\relative, \new, \repeat…).
fn commande(c: &str, l: &mut Lecteur, e: &mut Etat, p: &mut Pistes, pos: Temps, profondeur: usize) -> Temps {
    let mut pos = pos;
    match c {
        "relative" => {
            // \relative [hauteur] musique ; sans hauteur : do central (f).
            let mut e2 = e.clone();
            e2.relatif = Some(Hauteur { lettre: 3, alteration: 0, octave: Some(3), cents: 0.0 });
            if let Some(J::Mot(m)) = l.voir() {
                let m = m.clone();
                l.i += 1;
                let mut e_abs = e.clone();
                e_abs.relatif = None;
                e_abs.fixe = None;
                if let Some(h) = lire_hauteur(l, &m, &mut e_abs, false) {
                    e2.relatif = Some(h);
                }
            }
            e2.fixe = None;
            pos = expression(l, &mut e2, p, pos, profondeur + 1);
            e.duree = e2.duree;
            e.langue = e2.langue;
        }
        "fixed" => {
            let mut e2 = e.clone();
            if let Some(J::Mot(m)) = l.voir() {
                let m = m.clone();
                l.i += 1;
                let mut e_abs = e.clone();
                e_abs.relatif = None;
                e_abs.fixe = None;
                if let Some(h) = lire_hauteur(l, &m, &mut e_abs, false) {
                    e2.fixe = h.octave;
                }
            }
            e2.relatif = None;
            pos = expression(l, &mut e2, p, pos, profondeur + 1);
            e.duree = e2.duree;
        }
        "absolute" => {
            let mut e2 = e.clone();
            e2.relatif = None;
            e2.fixe = None;
            pos = expression(l, &mut e2, p, pos, profondeur + 1);
        }
        "transpose" => {
            let mut e_abs = e.clone();
            e_abs.relatif = None;
            e_abs.fixe = None;
            let mut hs = Vec::new();
            for _ in 0..2 {
                if let Some(J::Mot(m)) = l.voir() {
                    let m = m.clone();
                    l.i += 1;
                    if let Some(h) = lire_hauteur(l, &m, &mut e_abs, false) {
                        hs.push(h);
                    }
                }
            }
            let mut e2 = e.clone();
            if hs.len() == 2 {
                e2.transposition += hs[1].midi() - hs[0].midi();
            }
            pos = expression(l, &mut e2, p, pos, profondeur + 1);
        }
        "new" | "context" => {
            // \new Staff [= "nom"] [\with { … }] musique
            let contexte = match l.prendre() {
                Some(J::Mot(m)) => m.clone(),
                _ => String::new(),
            };
            let mut nom: Option<String> = None;
            if l.voir() == Some(&J::Egal) {
                l.i += 1;
                if let Some(J::Texte(s)) | Some(J::Mot(s)) = l.voir() {
                    nom = Some(s.clone());
                    l.i += 1;
                }
            }
            let mut midi: Option<String> = None;
            let mut nom_instrument: Option<String> = None;
            if let Some(J::Commande(w)) = l.voir() {
                if w == "with" {
                    l.i += 1;
                    let bloc = l.bloc();
                    let mut k = 0;
                    while k + 2 < bloc.len() + 1 {
                        if let (Some(J::Mot(cle)), Some(J::Egal), Some(J::Texte(v))) = (bloc.get(k), bloc.get(k + 1), bloc.get(k + 2)) {
                            match cle.as_str() {
                                "midiInstrument" => midi = Some(v.clone()),
                                "instrumentName" => nom_instrument = Some(v.clone()),
                                _ => {}
                            }
                        }
                        k += 1;
                    }
                }
            }
            let mut e2 = e.clone();
            match contexte.as_str() {
                "Staff" | "DrumStaff" | "RhythmicStaff" | "TabStaff" | "Voice" | "DrumVoice" | "Devnull" if contexte != "Voice" || e.piste == usize::MAX => {
                    let ip = p.pistes.iter().position(|x| x.evenements.is_empty() && x.nom.starts_with("portée")).unwrap_or(p.pistes.len());
                    let percu = contexte.starts_with("Drum");
                    let piste = p.piste(ip);
                    if percu {
                        piste.instrument = instrument::batterie();
                        piste.nom = "batterie".into();
                    }
                    if let Some(mi) = &midi {
                        if let Some(k) = INSTRUMENTS_MIDI.iter().position(|x| x == mi) {
                            piste.instrument = instrument::gm(k as u8);
                            piste.nom = piste.instrument.nom.clone();
                        } else if mi == "drums" {
                            piste.instrument = instrument::batterie();
                        }
                    }
                    if let Some(n) = nom_instrument.or(nom) {
                        piste.nom = n;
                    }
                    e2.piste = ip;
                    e2.voix = 0;
                    e2.batterie = percu || e.batterie;
                }
                "Voice" | "DrumVoice" | "NullVoice" => {
                    // Voix de la portée en cours.
                    e2.voix = e.voix;
                }
                "ChordNames" | "FretBoards" => {
                    e2.accords_mode = true;
                }
                "Lyrics" => {
                    e2.paroles_mode = true;
                }
                _ => {
                    // PianoStaff, GrandStaff, StaffGroup, ChoirStaff… : conteneurs.
                }
            }
            if contexte == "Lyrics" {
                // \new Lyrics \lyricsto "voix" { … } : paroles sur les dernières notes.
                let lus = lire_paroles_bloc(l, p);
                let _ = lus;
                return pos;
            }
            pos = expression(l, &mut e2, p, pos, profondeur + 1);
            e.langue = e2.langue;
        }
        "with" => {
            l.sauter_bloc();
        }
        "drummode" | "drums" => {
            let mut e2 = e.clone();
            e2.batterie = true;
            if c == "drums" || e.piste == usize::MAX {
                let ip = p.pistes.len();
                let piste = p.piste(ip);
                piste.instrument = instrument::batterie();
                piste.nom = "batterie".into();
                e2.piste = ip;
            } else if let Some(piste) = p.pistes.get_mut(e.piste) {
                piste.instrument = instrument::batterie();
            }
            pos = expression(l, &mut e2, p, pos, profondeur + 1);
        }
        "chordmode" | "chords" => {
            let mut e2 = e.clone();
            e2.accords_mode = true;
            let _ = expression(l, &mut e2, p, pos, profondeur + 1);
            // Les accords ne prennent pas de temps dans la musique.
        }
        "lyricmode" | "lyrics" => {
            let _ = lire_paroles_bloc(l, p);
        }
        "addlyrics" => {
            lire_paroles_bloc(l, p);
        }
        "lyricsto" => {
            if matches!(l.voir(), Some(J::Texte(_)) | Some(J::Mot(_))) {
                l.i += 1;
            }
            lire_paroles_bloc(l, p);
        }
        "repeat" => {
            let genre = match l.prendre() {
                Some(J::Mot(m)) => m.clone(),
                _ => "volta".into(),
            };
            let n = match l.voir() {
                Some(J::Nombre(n)) => {
                    l.i += 1;
                    n.parse::<usize>().unwrap_or(2).clamp(1, 1000)
                }
                _ => 2,
            };
            // Corps : rejoué n fois (les fins alternatives à leur place).
            let debut_corps = l.i;
            let corps: Vec<J> = match l.voir() {
                Some(J::Ouvre) | Some(J::OuvreSimul) => {
                    let ouvert = l.voir() == Some(&J::OuvreSimul);
                    let b = l.bloc();
                    if ouvert {
                        let mut v = vec![J::OuvreSimul];
                        v.extend(b);
                        v.push(J::FermeSimul);
                        v
                    } else {
                        let mut v = vec![J::Ouvre];
                        v.extend(b);
                        v.push(J::Ferme);
                        v
                    }
                }
                _ => {
                    l.i = debut_corps + 1;
                    l.j[debut_corps..l.i].to_vec()
                }
            };
            let mut alternatives: Vec<Vec<J>> = Vec::new();
            if let Some(J::Commande(a)) = l.voir() {
                if a == "alternative" {
                    l.i += 1;
                    let bloc = l.bloc();
                    let mut l2 = Lecteur { j: &bloc, i: 0 };
                    while l2.voir().is_some() {
                        if l2.voir() == Some(&J::Ouvre) {
                            let b = l2.bloc();
                            let mut v = vec![J::Ouvre];
                            v.extend(b);
                            v.push(J::Ferme);
                            alternatives.push(v);
                        } else if let Some(J::Commande(v)) = l2.voir() {
                            if v == "volta" {
                                // \volta 1,2 { … } (LilyPond 2.24).
                                l2.i += 1;
                                while matches!(l2.voir(), Some(J::Nombre(_)) | Some(J::Symbole(_))) {
                                    l2.i += 1;
                                }
                            } else {
                                l2.i += 1;
                            }
                        } else {
                            l2.i += 1;
                        }
                    }
                }
            }
            let _ = genre;
            for k in 0..n {
                let mut l2 = Lecteur { j: &corps, i: 0 };
                pos = expression(&mut l2, e, p, pos, profondeur + 1);
                if !alternatives.is_empty() {
                    // Fins : la première pour les premiers passages, chacune
                    // ensuite dans l'ordre.
                    let na = alternatives.len();
                    let idx = if n >= na { (k + na).saturating_sub(n).min(na - 1) } else { k.min(na - 1) };
                    let mut l3 = Lecteur { j: &alternatives[idx], i: 0 };
                    pos = expression(&mut l3, e, p, pos, profondeur + 1);
                }
            }
        }
        "tuplet" | "times" => {
            // \tuplet 3/2 [durée] musique ; \times 2/3 musique.
            let fraction = match l.prendre() {
                Some(J::Nombre(n)) => n.clone(),
                _ => "3/2".into(),
            };
            let (a, b) = fraction.split_once('/').map(|(a, b)| (a.parse::<i64>().unwrap_or(3), b.parse::<i64>().unwrap_or(2))).unwrap_or((3, 2));
            let k = if c == "tuplet" { t(b, a.max(1)) } else { t(a, b.max(1)) };
            // Durée de groupement facultative.
            if matches!(l.voir(), Some(J::Nombre(_))) && !matches!(l.j.get(l.i + 1), Some(J::Mot(_))) {
                l.i += 1;
            }
            let avant = p.pistes.iter().map(|x| x.evenements.len()).collect::<Vec<_>>();
            let accords_avant = p.accords.len();
            let fin = expression(l, e, p, pos, profondeur + 1);
            // Compression des notes ajoutées.
            for (ip, piste) in p.pistes.iter_mut().enumerate() {
                let n0 = avant.get(ip).copied().unwrap_or(0);
                for ev in piste.evenements.iter_mut().skip(n0) {
                    ev.debut = pos + (ev.debut - pos) * k;
                    ev.duree *= k;
                }
            }
            for x in p.accords.iter_mut().skip(accords_avant) {
                x.0 = pos + (x.0 - pos) * k;
            }
            pos += (fin - pos) * k;
        }
        "grace" | "acciaccatura" | "appoggiatura" | "slashedGrace" | "afterGrace" => {
            // Notes d'agrément : sans durée.
            let avant = p.pistes.iter().map(|x| x.evenements.len()).collect::<Vec<_>>();
            let mut e2 = e.clone();
            let _ = expression(l, &mut e2, p, pos, profondeur + 1);
            for (ip, piste) in p.pistes.iter_mut().enumerate() {
                let n0 = avant.get(ip).copied().unwrap_or(0);
                piste.evenements.truncate(n0);
            }
            if e.relatif.is_some() {
                e.relatif = e2.relatif;
            }
        }
        "time" => {
            if let Some(J::Nombre(n)) = l.voir() {
                if let Some((a, b)) = n.split_once('/') {
                    if let (Ok(a), Ok(b)) = (a.parse::<u32>(), b.parse::<u32>()) {
                        if pos.is_zero() {
                            p.mesure = Some((a, b));
                        } else {
                            p.mesures.push((pos, (a, b)));
                        }
                    }
                }
                l.i += 1;
            }
        }
        "key" => {
            if let Some(J::Mot(m)) = l.voir() {
                let m = m.clone();
                l.i += 1;
                let mode = match l.voir() {
                    Some(J::Commande(x)) => {
                        let x = x.clone();
                        l.i += 1;
                        x
                    }
                    _ => "major".into(),
                };
                if let Some((lettre, alt)) = nom_note(&m, e.langue) {
                    let ton = Hauteur { lettre, alteration: alt, octave: None, cents: 0.0 };
                    let nom = match mode.as_str() {
                        "minor" | "aeolian" => "mineur",
                        "dorian" => "dorien",
                        "phrygian" => "phrygien",
                        "lydian" => "lydien",
                        "mixolydian" => "mixolydien",
                        "locrian" => "locrien",
                        _ => "majeur",
                    };
                    if p.tonalite.is_none() {
                        if let Some(tt) = gamme::type_par_nom(nom) {
                            p.tonalite = Some(Gamme::new(ton, tt));
                        }
                    }
                }
            }
        }
        "tempo" => {
            // \tempo "Texte" 4 = 120 ; \tempo 4. = 60 ; \tempo "Allegro".
            if matches!(l.voir(), Some(J::Texte(_))) {
                l.i += 1;
            }
            if let Some(d) = lire_duree(l) {
                if l.voir() == Some(&J::Egal) {
                    l.i += 1;
                    if let Some(J::Nombre(n)) = l.voir() {
                        let bpm: f64 = n.split('-').next().unwrap_or("120").parse().unwrap_or(120.0);
                        l.i += 1;
                        // Fourchette « 120-132 » : la première valeur.
                        if let Some(J::Symbole(s)) = l.voir() {
                            if s == "-" {
                                l.i += 2;
                            }
                        }
                        let noires = bpm * morceau::reel(d);
                        if pos.is_zero() && p.tempo.is_none() {
                            p.tempo = Some(noires);
                        } else {
                            p.tempos.push((pos, noires));
                        }
                    }
                }
            }
        }
        "partial" => {
            if let Some(d) = lire_duree(l) {
                p.anacrouse = d;
            }
        }
        "clef" | "bar" | "mark" | "label" | "language" | "set" | "unset" | "override" | "revert" | "once" | "omit" | "hide" | "tag" | "keepWithTag" | "removeWithTag" | "include" | "version" | "instrumentSwitch" | "ottava" | "numericTimeSignature" | "defaultTimeSignature" | "compressMMRests" | "accidentalStyle" => {
            match c {
                "language" => {
                    if let Some(J::Texte(s)) = l.voir() {
                        e.langue = match s.as_str() {
                            "français" | "francais" => Langue::Francais,
                            "english" => Langue::Anglais,
                            "italiano" | "espanol" | "español" | "portugues" | "catalan" => Langue::Italien,
                            "deutsch" | "norsk" | "suomi" | "svenska" => Langue::Allemand,
                            _ => Langue::Neerlandais,
                        };
                        l.i += 1;
                    }
                }
                "set" => {
                    // \set Staff.midiInstrument = "violin"
                    let mut cle = String::new();
                    while let Some(x) = l.voir() {
                        match x {
                            J::Mot(m) => cle.push_str(m),
                            J::Symbole(s) if s == "." => cle.push('.'),
                            _ => break,
                        }
                        l.i += 1;
                    }
                    if l.voir() == Some(&J::Egal) {
                        l.i += 1;
                        let val = match l.voir() {
                            Some(J::Texte(s)) => Some(s.clone()),
                            Some(J::Commande(m)) if m == "markup" => {
                                l.i += 1;
                                l.sauter_bloc();
                                None
                            }
                            _ => None,
                        };
                        if val.is_some() {
                            l.i += 1;
                        }
                        if let Some(v) = val {
                            if cle.ends_with("midiInstrument") {
                                if let Some(k) = INSTRUMENTS_MIDI.iter().position(|x| *x == v) {
                                    let ip = if e.piste == usize::MAX { 0 } else { e.piste };
                                    let piste = p.piste(ip);
                                    piste.instrument = instrument::gm(k as u8);
                                }
                            } else if cle.ends_with("instrumentName") {
                                let ip = if e.piste == usize::MAX { 0 } else { e.piste };
                                p.piste(ip).nom = v;
                            }
                        }
                    }
                }
                "override" | "revert" | "once" | "omit" | "hide" | "unset" => {
                    // Jusqu'à « = valeur » ou fin du chemin de propriété.
                    while let Some(x) = l.voir() {
                        match x {
                            J::Mot(_) | J::Symbole(_) | J::Texte(_) => l.i += 1,
                            J::Egal => {
                                l.i += 2;
                                break;
                            }
                            _ => break,
                        }
                        if c != "override" && !matches!(l.voir(), Some(J::Symbole(s)) if s == ".") {
                            break;
                        }
                    }
                }
                "tag" | "keepWithTag" | "removeWithTag" => {
                    l.i += 1;
                }
                "instrumentSwitch" | "clef" | "bar" | "mark" | "label" | "include" | "version" | "ottava" | "accidentalStyle" => {
                    if !matches!(l.voir(), Some(J::Ouvre) | Some(J::Commande(_))) {
                        l.i += 1;
                    } else if c == "mark" {
                        if let Some(J::Commande(m)) = l.voir() {
                            if m == "markup" {
                                l.i += 1;
                                l.sauter_bloc();
                            } else {
                                l.i += 1;
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        "header" => {
            let bloc = l.bloc();
            let mut k = 0;
            while k + 2 < bloc.len() + 1 {
                if let (Some(J::Mot(cle)), Some(J::Egal), Some(J::Texte(v))) = (bloc.get(k), bloc.get(k + 1), bloc.get(k + 2)) {
                    match cle.as_str() {
                        "title" => p.titre = Some(v.clone()),
                        "composer" => p.compositeur = Some(v.clone()),
                        _ => {}
                    }
                }
                k += 1;
            }
        }
        "layout" | "midi" | "paper" => {
            l.sauter_bloc();
        }
        "score" | "book" | "bookpart" => {
            pos = expression(l, e, p, pos, profondeur + 1);
        }
        "markup" | "markuplist" => {
            if l.voir() == Some(&J::Ouvre) {
                l.sauter_bloc();
            } else {
                l.i += 1;
            }
        }
        "voiceOne" | "voiceTwo" | "voiceThree" | "voiceFour" | "oneVoice" => {
            e.voix = match c {
                "voiceTwo" => 1,
                "voiceThree" => 2,
                "voiceFour" => 3,
                _ => 0,
            };
        }
        "fermata" => {
            if let Some(&(ip, ie)) = p.dernieres_notes.last() {
                p.pistes[ip].evenements[ie].articulation.point_orgue = true;
            }
        }
        autre => {
            // Variable définie plus haut, sinon nuance ou commande sans argument.
            if let Some(corps) = p.variables.get(autre).cloned() {
                let mut l2 = Lecteur { j: &corps, i: 0 };
                let mut e2 = e.clone();
                let fin = expression(&mut l2, &mut e2, p, pos, profondeur + 1);
                // Une variable de réglages (\global) ne dure pas.
                pos = fin.max(pos);
                e.duree = e2.duree;
                if e.relatif.is_some() {
                    e.relatif = e2.relatif;
                }
            } else if matches!(autre, "ppppp" | "pppp" | "ppp" | "pp" | "p" | "mp" | "mf" | "f" | "ff" | "fff" | "ffff" | "sfz" | "fp") {
                if let Some(&(ip, ie)) = p.dernieres_notes.last() {
                    let force = crate::musique::notation::force_nuance(autre).unwrap_or(0.7);
                    let ev = &mut p.pistes[ip].evenements[ie];
                    ev.nuance = Some(autre.to_string());
                    ev.force = force;
                }
            }
        }
    }
    pos
}

/// Paroles d'un bloc : syllabes posées sur les notes lues jusque-là
/// (après la dernière pose).
fn lire_paroles_bloc(l: &mut Lecteur, p: &mut Pistes) -> usize {
    let bloc = match l.voir() {
        Some(J::Ouvre) => l.bloc(),
        Some(J::Commande(c)) if c == "lyricmode" => {
            l.i += 1;
            l.bloc()
        }
        _ => return 0,
    };
    let mut syllabes: Vec<Option<String>> = Vec::new();
    let mut k = 0;
    while k < bloc.len() {
        match &bloc[k] {
            J::Mot(m) => syllabes.push(Some(m.clone())),
            J::Texte(s) => syllabes.push(Some(s.clone())),
            J::Symbole(s) if s == "--" => {
                if let Some(Some(x)) = syllabes.last_mut() {
                    x.push('-');
                }
            }
            J::Symbole(s) if s == "_" => syllabes.push(None),
            J::Symbole(s) if s == "__" => {}
            J::Nombre(_) => {}
            J::Commande(_) => {}
            _ => {}
        }
        k += 1;
    }
    let notes: Vec<(usize, usize)> = std::mem::take(&mut p.dernieres_notes);
    let n = syllabes.len().min(notes.len());
    for ((ip, ie), s) in notes.iter().zip(syllabes) {
        if let Some(s) = s {
            if let Some(ev) = p.pistes.get_mut(*ip).and_then(|x| x.evenements.get_mut(*ie)) {
                ev.parole = Some(s);
            }
        }
    }
    n
}

pub fn lire(texte: &str) -> Result<Morceau, String> {
    let jetons = decouper(texte);
    let mut p = Pistes {
        pistes: Vec::new(),
        dernieres_notes: Vec::new(),
        accords: Vec::new(),
        tempo: None,
        tempos: Vec::new(),
        mesure: None,
        mesures: Vec::new(),
        tonalite: None,
        anacrouse: Temps::zero(),
        titre: None,
        compositeur: None,
        variables: HashMap::new(),
        dernier_accord: Vec::new(),
        liees: Vec::new(),
        nuance: None,
    };
    let mut e = Etat { langue: Langue::Neerlandais, relatif: None, fixe: None, duree: Temps::one(), piste: usize::MAX, voix: 0, transposition: 0, batterie: false, accords_mode: false, paroles_mode: false };
    // Variables « nom = … » de premier niveau ; le reste est la partition.
    let mut l = Lecteur { j: &jetons, i: 0 };
    let mut partition: Vec<J> = Vec::new();
    while let Some(j) = l.voir() {
        if let (J::Mot(nom), Some(J::Egal)) = (j, l.j.get(l.i + 1)) {
            let nom = nom.clone();
            l.i += 2;
            let debut = l.i;
            // Valeur : bloc, commande suivie d'un bloc (\relative c' { … }), texte.
            match l.voir() {
                Some(J::Ouvre) | Some(J::OuvreSimul) => {
                    let ouvre = l.voir() == Some(&J::OuvreSimul);
                    let b = l.bloc();
                    let mut v = vec![if ouvre { J::OuvreSimul } else { J::Ouvre }];
                    v.extend(b);
                    v.push(if ouvre { J::FermeSimul } else { J::Ferme });
                    p.variables.insert(nom, v);
                }
                Some(J::Commande(_)) => {
                    // Jusqu'au premier bloc compris.
                    while let Some(x) = l.voir() {
                        if matches!(x, J::Ouvre | J::OuvreSimul) {
                            let ouvre = *x == J::OuvreSimul;
                            let b = l.bloc();
                            let mut v: Vec<J> = l.j[debut..].iter().take_while(|y| !matches!(y, J::Ouvre | J::OuvreSimul)).cloned().collect();
                            v.push(if ouvre { J::OuvreSimul } else { J::Ouvre });
                            v.extend(b);
                            v.push(if ouvre { J::FermeSimul } else { J::Ferme });
                            p.variables.insert(nom.clone(), v);
                            break;
                        }
                        l.i += 1;
                    }
                }
                _ => {
                    l.i += 1;
                }
            }
            continue;
        }
        if matches!(j, J::Ouvre | J::OuvreSimul) {
            let ouvre = *j == J::OuvreSimul;
            let b = l.bloc();
            partition.push(if ouvre { J::OuvreSimul } else { J::Ouvre });
            partition.extend(b);
            partition.push(if ouvre { J::FermeSimul } else { J::Ferme });
            continue;
        }
        partition.push(j.clone());
        l.i += 1;
    }
    // \header au premier niveau.
    let mut l = Lecteur { j: &partition, i: 0 };
    let mut pos = Temps::zero();
    let mut a_score = false;
    while let Some(j) = l.voir() {
        match j {
            J::Commande(c) if c == "score" => {
                a_score = true;
                l.i += 1;
                pos = pos.max(expression(&mut l, &mut e, &mut p, Temps::zero(), 0));
            }
            J::Commande(c) if c == "header" || c == "paper" || c == "layout" || c == "midi" || c == "version" || c == "language" || c == "include" => {
                let c = c.clone();
                l.i += 1;
                commande(&c, &mut l, &mut e, &mut p, Temps::zero(), 0);
            }
            _ => {
                if a_score {
                    l.i += 1;
                    continue;
                }
                let debut = l.i;
                pos = pos.max(expression(&mut l, &mut e, &mut p, pos, 0));
                if l.i == debut {
                    l.i += 1;
                }
            }
        }
    }
    let mut m = Morceau::default();
    if let Some(tp) = p.tempo {
        m.tempo = tp;
    }
    m.tempos = p.tempos;
    if let Some(s) = p.mesure {
        m.mesure = s;
    }
    m.mesures = p.mesures;
    m.tonalite = p.tonalite;
    m.titre = p.titre;
    m.compositeur = p.compositeur;
    m.anacrouse = p.anacrouse;
    let mut pistes: Vec<Piste> = p.pistes.into_iter().filter(|x| !x.evenements.is_empty()).collect();
    if pistes.is_empty() {
        return Err("aucune note dans ce texte LilyPond".into());
    }
    for x in &mut pistes {
        if x.nom.starts_with("portée") {
            x.nom = if x.percussion() { "batterie".into() } else { x.instrument.nom.clone() };
        }
        x.trier();
    }
    if let Some(premiere) = pistes.iter_mut().find(|x| !x.percussion()) {
        premiere.accords = p.accords;
    }
    m.pistes = pistes;
    m.longueur = Some(pos.max(m.fin()));
    Ok(m)
}

trait NomAnglais {
    fn nom_lettre_anglaise(&self) -> String;
}

impl NomAnglais for Hauteur {
    fn nom_lettre_anglaise(&self) -> String {
        let mut s = ["C", "D", "E", "F", "G", "A", "B"][self.lettre as usize % 7].to_string();
        for _ in 0..self.alteration.max(0) {
            s.push('#');
        }
        for _ in 0..(-self.alteration).max(0) {
            s.push('b');
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn noms(m: &Morceau, piste: usize) -> Vec<String> {
        m.pistes[piste].evenements.iter().map(|e| format!("{}:{}", e.note.nom(false), e.duree)).collect()
    }

    #[test]
    fn relatif_et_durees() {
        let m = lire("\\relative c' { \\time 3/4 \\key g \\major \\tempo 4 = 90 c4 d e8. f16 | g2 b,4 | <c e g>2. ~ q4 r2 }").unwrap();
        assert_eq!(m.mesure, (3, 4));
        assert_eq!(m.tempo, 90.0);
        assert_eq!(m.tonalite.as_ref().map(|g| g.nom()), Some("sol majeur".into()));
        let n = noms(&m, 0);
        assert_eq!(n[..6], ["do3:1", "ré3:1", "mi3:3/4", "fa3:1/4", "sol3:2", "si2:1"]);
        // Accord lié puis « q » : une seule note par hauteur, allongée.
        let mut accord = n[6..].to_vec();
        accord.sort();
        assert_eq!(accord, ["do3:4", "mi3:4", "sol3:4"]);
    }

    #[test]
    fn nolets_reprises_voix() {
        let m = lire("\\score { \\new Staff \\with { instrumentName = \"Flûte\" midiInstrument = \"flute\" } \\relative c'' { \\tuplet 3/2 { c8 d e } f4 \\repeat volta 2 { g2 } \\alternative { { a2 } { b2 } } } }").unwrap();
        assert_eq!(m.pistes[0].nom, "Flûte");
        assert_eq!(m.pistes[0].instrument.programme, 73);
        let n = noms(&m, 0);
        assert_eq!(n, ["do4:1/3", "ré4:1/3", "mi4:1/3", "fa4:1", "sol4:2", "la4:2", "sol4:2", "si4:2"]);
        let m = lire("\\new Staff << \\relative c'' { c2 d } \\\\ \\relative c' { e1 } >>").unwrap();
        assert_eq!(m.pistes.len(), 1);
        assert_eq!(m.pistes[0].evenements.len(), 3);
    }

    #[test]
    fn langue_paroles_batterie_accords() {
        let m = lire("\\language \"français\"\n\\relative do' { do4 do do ré | mi2 ré }\n\\addlyrics { Au clair de la lu -- ne }").unwrap();
        assert_eq!(noms(&m, 0)[..4], ["do3:1", "do3:1", "do3:1", "ré3:1"]);
        assert_eq!(m.pistes[0].evenements[4].parole.as_deref(), Some("lu-"));
        let m = lire("\\new DrumStaff \\drummode { bd4 hh sn hh }").unwrap();
        assert!(m.pistes[0].percussion());
        assert_eq!(m.pistes[0].evenements[0].note.midi(), 36);
        let m = lire("<< \\new ChordNames \\chordmode { c1 g:7 } \\new Staff { c'1 b } >>").unwrap();
        let acc: Vec<String> = m.pistes[0].accords.iter().map(|(_, a)| a.symbole(false)).collect();
        assert_eq!(acc, ["Do", "Sol7"]);
    }

    #[test]
    fn ecriture_relue() {
        let p = crate::musique::notation::lire("tempo:72 mesure:3/4 tonalite:si_mineur si2:1 do#4:1 ré | mi:2 3(fa#:1/2 mi ré) | si3:3 |", &Default::default()).unwrap();
        let mut m = Morceau::default();
        let mut piste = Piste::new("violon", instrument::gm(40));
        piste.evenements = p.evenements.clone();
        m.pistes.push(piste);
        p.regler_morceau(&mut m);
        let texte = ecrire(&m);
        let m2 = lire(&texte).unwrap();
        assert_eq!(noms(&m2, 0), noms(&m, 0), "{texte}");
        assert_eq!(m2.tempo, 72.0);
        assert_eq!(m2.mesure, (3, 4));
        assert_eq!(m2.tonalite.as_ref().map(|g| g.nom()), Some("si mineur".into()));
        assert_eq!(m2.pistes[0].instrument.programme, 40);
    }
}
