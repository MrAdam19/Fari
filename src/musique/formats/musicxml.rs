//! MusicXML (.musicxml, .xml) et MusicXML compressé (.mxl) : écriture d'une
//! partition « partwise » complète et lecture (parties, instruments MIDI,
//! percussions, voix, accords, liaisons, nolets, altérations, armures,
//! mesures, tempo, nuances, articulations, points d'orgue, paroles, symboles
//! d'accords, reprises et fins alternatives).

use std::collections::HashMap;
use std::io::{Read, Write};

use num_integer::Integer;
use num_traits::Zero;

use super::Reprise;
use crate::musique::accord::{self, Accord};
use crate::musique::ecriture::{self, Alterations, Element};
use crate::musique::gamme::{self, Gamme};
use crate::musique::hauteur::Hauteur;
use crate::musique::morceau::{self, t, Articulation, Evenement, Morceau, Piste, Temps};
use crate::musique::synthe::instrument;

const LETTRES: [&str; 7] = ["C", "D", "E", "F", "G", "A", "B"];

fn echapper(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

// ─── Écriture ────────────────────────────────────────────────────────────

fn quintes_et_mode(g: &Gamme) -> (i32, &'static str) {
    let d: Vec<i32> = g.intervalles.iter().map(|i| i.demi_tons).collect();
    let mode = match d.as_slice() {
        [0, 2, 3, 5, 7, 8, 10] | [0, 2, 3, 5, 7, 8, 11] | [0, 2, 3, 5, 7, 9, 11] => "minor",
        [0, 2, 3, 5, 7, 9, 10] => "dorian",
        [0, 1, 3, 5, 7, 8, 10] => "phrygian",
        [0, 2, 4, 6, 7, 9, 11] => "lydian",
        [0, 2, 4, 5, 7, 9, 10] => "mixolydian",
        [0, 1, 3, 5, 6, 8, 10] => "locrian",
        _ => "major",
    };
    (g.quintes().clamp(-7, 7), mode)
}

fn nom_alteration(a: i8) -> &'static str {
    match a {
        2 => "double-sharp",
        1 => "sharp",
        0 => "natural",
        -1 => "flat",
        -2 => "flat-flat",
        _ => "natural",
    }
}

fn type_harmonie(a: &Accord) -> &'static str {
    match a.type_accord().map(|t| t.suffixe).unwrap_or("") {
        "" => "major",
        "m" => "minor",
        "aug" => "augmented",
        "dim" => "diminished",
        "7" => "dominant",
        "maj7" => "major-seventh",
        "m7" => "minor-seventh",
        "dim7" => "diminished-seventh",
        "m7b5" => "half-diminished",
        "mmaj7" => "major-minor",
        "6" => "major-sixth",
        "m6" => "minor-sixth",
        "9" => "dominant-ninth",
        "maj9" => "major-ninth",
        "m9" => "minor-ninth",
        "11" => "dominant-11th",
        "13" => "dominant-13th",
        "sus2" => "suspended-second",
        "sus4" => "suspended-fourth",
        "5" => "power",
        _ => {
            if a.intervalles.iter().any(|i| i.demi_tons == 3) { "minor" } else { "major" }
        }
    }
}

fn harmonie_xml(a: &Accord) -> String {
    let r = a.fondamentale;
    let mut s = format!("<harmony><root><root-step>{}</root-step>", LETTRES[r.lettre as usize % 7]);
    if r.alteration != 0 {
        s.push_str(&format!("<root-alter>{}</root-alter>", r.alteration));
    }
    s.push_str(&format!("</root><kind text=\"{}\">{}</kind>", echapper(a.type_accord().map(|t| t.suffixe).unwrap_or("")), type_harmonie(a)));
    if let Some(b) = a.basse {
        s.push_str(&format!("<bass><bass-step>{}</bass-step>", LETTRES[b.lettre as usize % 7]));
        if b.alteration != 0 {
            s.push_str(&format!("<bass-alter>{}</bass-alter>", b.alteration));
        }
        s.push_str("</bass>");
    }
    s.push_str("</harmony>");
    s
}

/// Divisions de la noire : plus petit commun multiple des dénominateurs.
fn divisions(mesures: &[Vec<ecriture::Mesure>]) -> i64 {
    let mut d = 1i64;
    for ms in mesures {
        for m in ms {
            for v in &m.voix {
                for e in v {
                    d = d.lcm(e.duree.reduced().denom());
                }
            }
            d = d.lcm(m.duree.reduced().denom());
        }
    }
    d.clamp(1, 16_383)
}

fn duree_div(d: Temps, div: i64) -> i64 {
    (d * div).round().to_integer().max(0)
}

#[allow(clippy::too_many_arguments)]
fn note_xml(s: &mut String, e: &Element, h: Option<&Hauteur>, chord: bool, voix: usize, div: i64, alt: &mut Alterations, percussion: bool, partie: usize, syllabe: Option<(&str, &str)>, liee_avant: bool) {
    // Mesure de silence entière (ronde centrée, quelle que soit la mesure).
    let mesure_entiere = h.is_none() && e.figure.base == 0 && e.figure.points == 0 && e.figure.nolet.is_none() && e.duree != t(4, 1);
    s.push_str("<note>");
    if chord {
        s.push_str("<chord/>");
    }
    match h {
        None if mesure_entiere => s.push_str("<rest measure=\"yes\"/>"),
        None => s.push_str("<rest/>"),
        Some(h) if percussion => {
            let (l, o, _) = ecriture::position_batterie(h.midi());
            s.push_str(&format!("<unpitched><display-step>{}</display-step><display-octave>{o}</display-octave></unpitched>", LETTRES[l as usize]));
        }
        Some(h) => {
            s.push_str(&format!("<pitch><step>{}</step>", LETTRES[h.lettre as usize % 7]));
            if h.alteration != 0 || h.cents.abs() > 0.5 {
                let a = h.alteration as f64 + h.cents / 100.0;
                s.push_str(&format!("<alter>{}</alter>", crate::musique::fmt_nombre((a * 100.0).round() / 100.0)));
            }
            s.push_str(&format!("<octave>{}</octave></pitch>", h.octave.unwrap_or(4)));
        }
    }
    s.push_str(&format!("<duration>{}</duration>", duree_div(e.duree, div)));
    if h.is_some() {
        if e.suite {
            s.push_str("<tie type=\"stop\"/>");
        }
        if e.lie {
            s.push_str("<tie type=\"start\"/>");
        }
    }
    if percussion {
        if let Some(h) = h {
            s.push_str(&format!("<instrument id=\"P{}-I{}\"/>", partie + 1, h.midi()));
        }
    }
    s.push_str(&format!("<voice>{}</voice>", voix + 1));
    if !mesure_entiere {
        s.push_str(&format!("<type>{}</type>", e.figure.type_anglais()));
        for _ in 0..e.figure.points {
            s.push_str("<dot/>");
        }
    }
    if let (Some(h), false) = (h, percussion) {
        let a = if e.suite && liee_avant {
            alt.retenir(h);
            None
        } else {
            alt.ecrire(h)
        };
        if let Some(a) = a {
            s.push_str(&format!("<accidental>{}</accidental>", nom_alteration(a)));
        }
    }
    if let Some((n, m)) = e.figure.nolet {
        s.push_str(&format!("<time-modification><actual-notes>{n}</actual-notes><normal-notes>{m}</normal-notes></time-modification>"));
    }
    if let (Some(h), true) = (h, percussion) {
        let (_, _, tete) = ecriture::position_batterie(h.midi());
        let nom = match tete {
            ecriture::TeteBatterie::Croix => "x",
            ecriture::TeteBatterie::CroixCerclee => "circle-x",
            ecriture::TeteBatterie::Triangle => "triangle",
            ecriture::TeteBatterie::Losange => "diamond",
            ecriture::TeteBatterie::Normale => "",
        };
        if !nom.is_empty() {
            s.push_str(&format!("<notehead>{nom}</notehead>"));
        }
    }
    // Notations.
    let mut n = String::new();
    if h.is_some() {
        if e.suite {
            n.push_str("<tied type=\"stop\"/>");
        }
        if e.lie {
            n.push_str("<tied type=\"start\"/>");
        }
    }
    if !chord {
        if e.nolet_debut.is_some() {
            n.push_str("<tuplet type=\"start\" bracket=\"yes\"/>");
        }
        if e.nolet_fin {
            n.push_str("<tuplet type=\"stop\"/>");
        }
        let a = &e.articulation;
        if a.staccato || a.accent || a.tenuto {
            n.push_str("<articulations>");
            if a.accent {
                n.push_str("<accent/>");
            }
            if a.staccato {
                n.push_str("<staccato/>");
            }
            if a.tenuto {
                n.push_str("<tenuto/>");
            }
            n.push_str("</articulations>");
        }
        if a.point_orgue {
            n.push_str("<fermata type=\"upright\"/>");
        }
    }
    if !n.is_empty() {
        s.push_str(&format!("<notations>{n}</notations>"));
    }
    if let (Some((syllabique, texte)), false) = (syllabe, chord) {
        s.push_str(&format!("<lyric number=\"1\"><syllabic>{syllabique}</syllabic><text>{}</text></lyric>", echapper(texte)));
    }
    s.push_str("</note>\n");
}

pub fn ecrire(m: &Morceau) -> String {
    let toutes: Vec<Vec<ecriture::Mesure>> = (0..m.pistes.len()).map(|i| ecriture::mesures(m, i)).collect();
    let div = divisions(&toutes);
    let mut s = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?>\n<!DOCTYPE score-partwise PUBLIC \"-//Recordare//DTD MusicXML 4.0 Partwise//EN\" \"http://www.musicxml.org/dtds/partwise.dtd\">\n<score-partwise version=\"4.0\">\n");
    if let Some(titre) = &m.titre {
        s.push_str(&format!("<work><work-title>{}</work-title></work>\n", echapper(titre)));
    }
    s.push_str("<identification>");
    if let Some(c) = &m.compositeur {
        s.push_str(&format!("<creator type=\"composer\">{}</creator>", echapper(c)));
    }
    s.push_str("<encoding><software>Fari</software></encoding></identification>\n<part-list>\n");
    let mut canal = 0u8;
    for (ip, p) in m.pistes.iter().enumerate() {
        let id = ip + 1;
        s.push_str(&format!("<score-part id=\"P{id}\"><part-name>{}</part-name>", echapper(&p.nom)));
        let volume = (p.volume * 80.0).round().clamp(0.0, 100.0);
        let pan = (p.pan * 90.0).round();
        if p.percussion() {
            let mut notes: Vec<i32> = p.evenements.iter().map(|e| e.note.midi()).collect();
            notes.sort_unstable();
            notes.dedup();
            for n in &notes {
                s.push_str(&format!("<score-instrument id=\"P{id}-I{n}\"><instrument-name>{}</instrument-name></score-instrument>", echapper(morceau::nom_long_percussion(*n))));
            }
            for n in &notes {
                s.push_str(&format!("<midi-instrument id=\"P{id}-I{n}\"><midi-channel>10</midi-channel><midi-unpitched>{}</midi-unpitched><volume>{volume}</volume><pan>{pan}</pan></midi-instrument>", n + 1));
            }
        } else {
            let c = canal;
            canal = (canal + 1) % 15;
            let c = if c >= 9 { c + 1 } else { c };
            s.push_str(&format!("<score-instrument id=\"P{id}-I1\"><instrument-name>{}</instrument-name></score-instrument>", echapper(&p.instrument.nom)));
            s.push_str(&format!("<midi-instrument id=\"P{id}-I1\"><midi-channel>{}</midi-channel><midi-program>{}</midi-program><volume>{volume}</volume><pan>{pan}</pan></midi-instrument>", c + 1, p.instrument.programme as u32 + 1));
        }
        s.push_str("</score-part>\n");
    }
    s.push_str("</part-list>\n");
    for (ip, p) in m.pistes.iter().enumerate() {
        let percussion = p.percussion();
        s.push_str(&format!("<part id=\"P{}\">\n", ip + 1));
        let mesures = &toutes[ip];
        let mut alt = Alterations::new(if percussion { None } else { m.tonalite.as_ref() });
        let bas = p.evenements.iter().map(|e| e.note.midi()).sum::<i32>() < 55 * p.evenements.len().max(1) as i32;
        let mut tiret_avant = false;
        for (k, mes) in mesures.iter().enumerate() {
            alt.nouvelle_mesure();
            let implicite = if mes.numero == 0 { " implicit=\"yes\"" } else { "" };
            s.push_str(&format!("<measure number=\"{}\"{implicite}>\n", mes.numero));
            if k == 0 || mes.nouvelle_signature {
                s.push_str("<attributes>");
                if k == 0 {
                    s.push_str(&format!("<divisions>{div}</divisions>"));
                    if let (Some(g), false) = (&m.tonalite, percussion) {
                        let (q, mode) = quintes_et_mode(g);
                        s.push_str(&format!("<key><fifths>{q}</fifths><mode>{mode}</mode></key>"));
                    } else {
                        s.push_str("<key><fifths>0</fifths></key>");
                    }
                }
                s.push_str(&format!("<time><beats>{}</beats><beat-type>{}</beat-type></time>", mes.signature.0, mes.signature.1));
                if k == 0 {
                    if mes.voix.len() > 1 {
                        s.push_str("<staves>1</staves>");
                    }
                    if percussion {
                        s.push_str("<clef><sign>percussion</sign></clef>");
                    } else if p.cle.as_deref() == Some("fa") || bas {
                        s.push_str("<clef><sign>F</sign><line>4</line></clef>");
                    } else {
                        s.push_str("<clef><sign>G</sign><line>2</line></clef>");
                    }
                }
                s.push_str("</attributes>\n");
            }
            if let Some(tp) = mes.tempo {
                if ip == 0 {
                    let tp = (tp * 100.0).round() / 100.0;
                    s.push_str(&format!("<direction placement=\"above\"><direction-type><metronome><beat-unit>quarter</beat-unit><per-minute>{}</per-minute></metronome></direction-type><sound tempo=\"{}\"/></direction>\n", crate::musique::fmt_nombre(tp), crate::musique::fmt_nombre(tp)));
                }
            }
            for (iv, elements) in mes.voix.iter().enumerate() {
                if iv > 0 {
                    s.push_str(&format!("<backup><duration>{}</duration></backup>\n", duree_div(mes.duree, div)));
                }
                let mut liees: Vec<i32> = Vec::new();
                for e in elements {
                    if iv == 0 {
                        for (x, a) in &mes.accords {
                            if *x == e.debut {
                                s.push_str(&harmonie_xml(a));
                                s.push('\n');
                            }
                        }
                    }
                    if let Some(n) = e.nuance.as_deref() {
                        let n = n.trim_end_matches('.');
                        let dir = match n {
                            "ppp" | "pp" | "p" | "mp" | "mf" | "f" | "ff" | "fff" | "sfz" | "fp" => format!("<dynamics><{n}/></dynamics>"),
                            "cresc" => "<wedge type=\"crescendo\"/>".into(),
                            "dim" | "decresc" => "<wedge type=\"diminuendo\"/>".into(),
                            _ => String::new(),
                        };
                        if !dir.is_empty() {
                            s.push_str(&format!("<direction placement=\"below\"><direction-type>{dir}</direction-type></direction>\n"));
                        }
                    }
                    if e.invisible {
                        s.push_str(&format!("<forward><duration>{}</duration></forward>\n", duree_div(e.duree, div)));
                        continue;
                    }
                    let syllabe = if iv == 0 && !e.suite && !e.silence() {
                        e.parole.as_deref().map(|sy| {
                            let tiret = sy.ends_with('-');
                            let syllabique = match (tiret_avant, tiret) {
                                (false, false) => "single",
                                (false, true) => "begin",
                                (true, true) => "middle",
                                (true, false) => "end",
                            };
                            tiret_avant = tiret;
                            (syllabique, sy.trim_end_matches('-'))
                        })
                    } else {
                        None
                    };
                    if e.silence() {
                        note_xml(&mut s, e, None, false, iv, div, &mut alt, percussion, ip, None, false);
                    } else {
                        for (k, h) in e.notes.iter().enumerate() {
                            note_xml(&mut s, e, Some(h), k > 0, iv, div, &mut alt, percussion, ip, syllabe, liees.contains(&h.midi()));
                        }
                    }
                    liees = if e.lie { e.notes.iter().map(|h| h.midi()).collect() } else { Vec::new() };
                }
            }
            if k + 1 == mesures.len() {
                s.push_str("<barline location=\"right\"><bar-style>light-heavy</bar-style></barline>\n");
            }
            s.push_str("</measure>\n");
        }
        s.push_str("</part>\n");
    }
    s.push_str("</score-partwise>\n");
    s
}

/// MusicXML compressé (.mxl) : archive ZIP avec container.xml.
pub fn ecrire_mxl(m: &Morceau) -> Result<Vec<u8>, String> {
    let xml = ecrire(m);
    let mut tampon = std::io::Cursor::new(Vec::new());
    {
        let mut z = zip::ZipWriter::new(&mut tampon);
        let stocke = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        let compresse = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        z.start_file("mimetype", stocke).map_err(|e| e.to_string())?;
        z.write_all(b"application/vnd.recordare.musicxml").map_err(|e| e.to_string())?;
        z.start_file("META-INF/container.xml", compresse).map_err(|e| e.to_string())?;
        z.write_all(b"<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<container><rootfiles><rootfile full-path=\"score.musicxml\" media-type=\"application/vnd.recordare.musicxml+xml\"/></rootfiles></container>\n").map_err(|e| e.to_string())?;
        z.start_file("score.musicxml", compresse).map_err(|e| e.to_string())?;
        z.write_all(xml.as_bytes()).map_err(|e| e.to_string())?;
        z.finish().map_err(|e| e.to_string())?;
    }
    Ok(tampon.into_inner())
}

// ─── Lecture : arbre XML ─────────────────────────────────────────────────

#[derive(Debug, Default, Clone)]
struct Noeud {
    nom: String,
    attrs: Vec<(String, String)>,
    enfants: Vec<Noeud>,
    texte: String,
}

impl Noeud {
    fn attr(&self, k: &str) -> Option<&str> {
        self.attrs.iter().find(|(a, _)| a == k).map(|(_, v)| v.as_str())
    }
    fn enfant(&self, k: &str) -> Option<&Noeud> {
        self.enfants.iter().find(|n| n.nom == k)
    }
    fn tous<'a>(&'a self, k: &'a str) -> impl Iterator<Item = &'a Noeud> + 'a {
        self.enfants.iter().filter(move |n| n.nom == k)
    }
    fn texte_de(&self, k: &str) -> Option<&str> {
        self.enfant(k).map(|n| n.texte.trim())
    }
    fn nombre(&self, k: &str) -> Option<f64> {
        self.texte_de(k).and_then(|x| x.parse().ok())
    }
    fn chemin(&self, ks: &[&str]) -> Option<&Noeud> {
        let mut n = self;
        for k in ks {
            n = n.enfant(k)?;
        }
        Some(n)
    }
}

fn desechapper(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut r = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        r.push_str(&rest[..i]);
        let apres = &rest[i + 1..];
        match apres.find(';') {
            Some(j) => {
                let ent = &apres[..j];
                let c = match ent {
                    "amp" => Some('&'),
                    "lt" => Some('<'),
                    "gt" => Some('>'),
                    "quot" => Some('"'),
                    "apos" => Some('\''),
                    e if e.starts_with("#x") => u32::from_str_radix(&e[2..], 16).ok().and_then(char::from_u32),
                    e if e.starts_with('#') => e[1..].parse().ok().and_then(char::from_u32),
                    _ => None,
                };
                match c {
                    Some(c) => r.push(c),
                    None => {
                        r.push('&');
                        r.push_str(ent);
                        r.push(';');
                    }
                }
                rest = &apres[j + 1..];
            }
            None => {
                r.push('&');
                rest = apres;
            }
        }
    }
    r.push_str(rest);
    r
}

fn arbre(xml: &str) -> Result<Noeud, String> {
    use quick_xml::events::Event;
    let mut lecteur = quick_xml::Reader::from_str(xml);
    let mut pile: Vec<Noeud> = vec![Noeud::default()];
    let noeud = |e: &quick_xml::events::BytesStart| -> Noeud {
        let nom = String::from_utf8_lossy(e.name().as_ref()).to_string();
        let attrs = e.attributes().filter_map(|a| a.ok()).map(|a| (String::from_utf8_lossy(a.key.as_ref()).to_string(), desechapper(&String::from_utf8_lossy(&a.value)))).collect();
        Noeud { nom, attrs, ..Default::default() }
    };
    loop {
        match lecteur.read_event() {
            Ok(Event::Start(e)) => pile.push(noeud(&e)),
            Ok(Event::Empty(e)) => {
                let n = noeud(&e);
                pile.last_mut().expect("pile").enfants.push(n);
            }
            Ok(Event::End(_)) => {
                let n = pile.pop().expect("pile");
                match pile.last_mut() {
                    Some(p) => p.enfants.push(n),
                    None => return Err("XML mal formé".into()),
                }
            }
            Ok(Event::Text(e)) => {
                let t = desechapper(&String::from_utf8_lossy(&e));
                pile.last_mut().expect("pile").texte.push_str(&t);
            }
            Ok(Event::CData(e)) => {
                pile.last_mut().expect("pile").texte.push_str(&String::from_utf8_lossy(&e));
            }
            Ok(Event::GeneralRef(r)) => {
                let c = match r.resolve_char_ref() {
                    Ok(Some(c)) => Some(c),
                    _ => match String::from_utf8_lossy(&r).as_ref() {
                        "amp" => Some('&'),
                        "lt" => Some('<'),
                        "gt" => Some('>'),
                        "quot" => Some('"'),
                        "apos" => Some('\''),
                        _ => None,
                    },
                };
                if let Some(c) = c {
                    pile.last_mut().expect("pile").texte.push(c);
                }
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(e) => return Err(format!("XML illisible à l'octet {} ({e})", lecteur.buffer_position())),
        }
    }
    let racine = pile.into_iter().next().expect("racine");
    racine.enfants.into_iter().find(|n| !n.nom.is_empty()).ok_or_else(|| "document XML vide".into())
}

// ─── Lecture : partition ─────────────────────────────────────────────────

struct MesureLue {
    debut: Temps,
    duree: Temps,
    reprise: Reprise,
}

fn accord_harmonie(h: &Noeud) -> Option<Accord> {
    let racine = h.enfant("root")?;
    let step = racine.texte_de("root-step")?;
    let alt = racine.nombre("root-alter").unwrap_or(0.0) as i32;
    let mut nom = step.to_string();
    for _ in 0..alt.max(0) {
        nom.push('#');
    }
    for _ in 0..(-alt).max(0) {
        nom.push('b');
    }
    let kind = h.texte_de("kind").unwrap_or("major");
    let suffixe = match kind {
        "major" => "",
        "minor" => "m",
        "augmented" => "aug",
        "diminished" => "dim",
        "dominant" | "dominant-seventh" => "7",
        "major-seventh" => "maj7",
        "minor-seventh" => "m7",
        "diminished-seventh" => "dim7",
        "half-diminished" => "m7b5",
        "major-minor" => "mmaj7",
        "major-sixth" => "6",
        "minor-sixth" => "m6",
        "dominant-ninth" => "9",
        "major-ninth" => "maj9",
        "minor-ninth" => "m9",
        "dominant-11th" => "11",
        "dominant-13th" => "13",
        "suspended-second" => "sus2",
        "suspended-fourth" => "sus4",
        "power" => "5",
        _ => "",
    };
    let mut a = accord::lire(&format!("{nom}{suffixe}")).or_else(|| accord::lire(&nom))?;
    if let Some(b) = h.enfant("bass") {
        if let Some(bs) = b.texte_de("bass-step") {
            let ba = b.nombre("bass-alter").unwrap_or(0.0) as i8;
            let l = LETTRES.iter().position(|x| *x == bs).unwrap_or(0) as u8;
            a.basse = Some(Hauteur { lettre: l, alteration: ba, octave: None, cents: 0.0 });
        }
    }
    Some(a)
}

fn lire_partwise(racine: &Noeud) -> Result<Morceau, String> {
    if racine.nom == "score-timewise" {
        return Err("MusicXML « timewise » : enregistrez la partition en « partwise » (format habituel)".into());
    }
    if racine.nom != "score-partwise" {
        return Err(format!("ce n'est pas une partition MusicXML (élément racine « {} »)", racine.nom));
    }
    let mut m = Morceau {
        titre: racine.chemin(&["work", "work-title"]).map(|n| n.texte.trim().to_string()).or_else(|| racine.texte_de("movement-title").map(str::to_string)).filter(|s| !s.is_empty()),
        ..Morceau::default()
    };
    if let Some(id) = racine.enfant("identification") {
        m.compositeur = id.tous("creator").find(|c| c.attr("type") == Some("composer")).map(|c| c.texte.trim().to_string());
    }
    // Liste des parties : noms, instruments MIDI.
    struct InfoPartie {
        nom: String,
        programme: Option<u8>,
        percussion: bool,
        unpitched: HashMap<String, i32>,
        volume: Option<f64>,
        pan: Option<f64>,
    }
    let mut infos: HashMap<String, InfoPartie> = HashMap::new();
    if let Some(pl) = racine.enfant("part-list") {
        for sp in pl.tous("score-part") {
            let id = sp.attr("id").unwrap_or("").to_string();
            let mut info = InfoPartie { nom: sp.texte_de("part-name").unwrap_or("").to_string(), programme: None, percussion: false, unpitched: HashMap::new(), volume: None, pan: None };
            for mi in sp.tous("midi-instrument") {
                if let Some(c) = mi.nombre("midi-channel") {
                    if c as i32 == 10 {
                        info.percussion = true;
                    }
                }
                if let Some(p) = mi.nombre("midi-program") {
                    info.programme.get_or_insert((p as i32 - 1).clamp(0, 127) as u8);
                }
                if let Some(u) = mi.nombre("midi-unpitched") {
                    info.unpitched.insert(mi.attr("id").unwrap_or("").to_string(), u as i32 - 1);
                    info.percussion = true;
                }
                if let Some(v) = mi.nombre("volume") {
                    info.volume.get_or_insert(v / 80.0);
                }
                if let Some(v) = mi.nombre("pan") {
                    info.pan.get_or_insert((v / 90.0).clamp(-1.0, 1.0));
                }
            }
            infos.insert(id, info);
        }
    }
    let mut premiere_partie = true;
    for partie in racine.tous("part") {
        let id = partie.attr("id").unwrap_or("").to_string();
        let info = infos.get(&id);
        let percussion = info.is_some_and(|i| i.percussion);
        let instr = if percussion { instrument::batterie() } else { instrument::gm(info.and_then(|i| i.programme).unwrap_or(0)) };
        let nom = info.map(|i| i.nom.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| instr.nom.clone());
        let mut piste = Piste::new(&nom, instr);
        if let Some(i) = info {
            if let Some(v) = i.volume {
                piste.volume = v;
            }
            if let Some(v) = i.pan {
                piste.pan = v;
            }
        }
        let mut div: i64 = 1;
        let mut pos = Temps::zero();
        let mut mesures: Vec<MesureLue> = Vec::new();
        let mut evenements: Vec<(usize, Evenement)> = Vec::new();
        let mut accords: Vec<(usize, Temps, Accord)> = Vec::new();
        let mut tempos: Vec<(usize, Temps, f64)> = Vec::new();
        let mut signatures: Vec<(usize, Temps, (u32, u32))> = Vec::new();
        // Notes liées ouvertes : (voix, midi) → index dans `evenements`.
        let mut liees: HashMap<(u8, i32), usize> = HashMap::new();
        let mut nuance: Option<String> = None;
        let mut signature = m.mesure;
        for (k, mes) in partie.tous("measure").enumerate() {
            let debut = pos;
            let mut curseur = pos;
            let mut fin_max = pos;
            let mut dernier_debut = pos;
            let mut reprise = Reprise::default();
            for el in &mes.enfants {
                match el.nom.as_str() {
                    "attributes" => {
                        if let Some(d) = el.nombre("divisions") {
                            div = (d as i64).max(1);
                        }
                        if let Some(key) = el.enfant("key") {
                            if let (Some(q), true) = (key.nombre("fifths"), premiere_partie && m.tonalite.is_none() && !percussion) {
                                let mode = key.texte_de("mode").unwrap_or("major");
                                let mineur = mode == "minor" || mode == "aeolian";
                                let tonique = gamme::tonique_de_quintes(q as i32, mineur);
                                let nom_type = match mode {
                                    "minor" | "aeolian" => "mineur",
                                    "dorian" => "dorien",
                                    "phrygian" => "phrygien",
                                    "lydian" => "lydien",
                                    "mixolydian" => "mixolydien",
                                    "locrian" => "locrien",
                                    _ => "majeur",
                                };
                                // Modes : tonique selon l'armure (ré dorien = 0 quinte).
                                let decalage = match nom_type {
                                    "dorien" => 2,
                                    "phrygien" => 4,
                                    "lydien" => -1,
                                    "mixolydien" => 1,
                                    "locrien" => 5,
                                    _ => 0,
                                };
                                let tonique = if decalage != 0 { gamme::tonique_de_quintes(q as i32 + decalage, false) } else { tonique };
                                if let Some(tt) = gamme::type_par_nom(nom_type) {
                                    m.tonalite = Some(Gamme::new(tonique.sans_octave(), tt));
                                }
                            }
                        }
                        if let Some(tm) = el.enfant("time") {
                            if let (Some(b), Some(bt)) = (tm.texte_de("beats"), tm.nombre("beat-type")) {
                                let b: u32 = b.split('+').filter_map(|x| x.trim().parse::<u32>().ok()).sum();
                                if b > 0 {
                                    signature = (b, bt as u32);
                                    signatures.push((k, curseur, signature));
                                }
                            }
                        }
                    }
                    "direction" => {
                        if let Some(son) = el.enfant("sound") {
                            if let Some(tp) = son.attr("tempo").and_then(|x| x.parse::<f64>().ok()) {
                                tempos.push((k, curseur, tp));
                            }
                        }
                        for dt in el.tous("direction-type") {
                            if let Some(d) = dt.enfant("dynamics") {
                                if let Some(n) = d.enfants.first() {
                                    nuance = Some(n.nom.clone());
                                }
                            }
                            if let Some(w) = dt.enfant("wedge") {
                                match w.attr("type") {
                                    Some("crescendo") => nuance = Some("cresc.".into()),
                                    Some("diminuendo") => nuance = Some("dim.".into()),
                                    _ => {}
                                }
                            }
                            if let (Some(mt), true) = (dt.enfant("metronome"), el.enfant("sound").and_then(|s| s.attr("tempo")).is_none()) {
                                if let Some(pm) = mt.nombre("per-minute") {
                                    let unite = match mt.texte_de("beat-unit").unwrap_or("quarter") {
                                        "half" => 2.0,
                                        "eighth" => 0.5,
                                        "whole" => 4.0,
                                        "16th" => 0.25,
                                        _ => 1.0,
                                    };
                                    let point = if mt.enfant("beat-unit-dot").is_some() { 1.5 } else { 1.0 };
                                    tempos.push((k, curseur, pm * unite * point));
                                }
                            }
                        }
                    }
                    "sound" => {
                        if let Some(tp) = el.attr("tempo").and_then(|x| x.parse::<f64>().ok()) {
                            tempos.push((k, curseur, tp));
                        }
                    }
                    "harmony" => {
                        if let Some(a) = accord_harmonie(el) {
                            let decal = el.nombre("offset").map(|o| t(o as i64, div)).unwrap_or_default();
                            accords.push((k, curseur + decal, a));
                        }
                    }
                    "backup" => {
                        let d = t(el.nombre("duration").unwrap_or(0.0) as i64, div);
                        curseur -= d;
                    }
                    "forward" => {
                        let d = t(el.nombre("duration").unwrap_or(0.0) as i64, div);
                        curseur += d;
                        fin_max = fin_max.max(curseur);
                    }
                    "note" => {
                        if el.enfant("grace").is_some() || el.enfant("cue").is_some() {
                            continue;
                        }
                        let d = t(el.nombre("duration").unwrap_or(0.0) as i64, div);
                        let en_accord = el.enfant("chord").is_some();
                        let debut_note = if en_accord { dernier_debut } else { curseur };
                        let voix = el.nombre("voice").unwrap_or(1.0).max(1.0) as u8 - 1;
                        let hauteur: Option<Hauteur> = if let Some(p) = el.enfant("pitch") {
                            let l = LETTRES.iter().position(|x| Some(*x) == p.texte_de("step")).unwrap_or(0) as u8;
                            let a = p.nombre("alter").unwrap_or(0.0);
                            let ai = a.round() as i8;
                            Some(Hauteur { lettre: l, alteration: ai, octave: Some(p.nombre("octave").unwrap_or(4.0) as i32), cents: ((a - ai as f64) * 100.0).round() })
                        } else if el.enfant("unpitched").is_some() {
                            let id_i = el.enfant("instrument").and_then(|i| i.attr("id")).unwrap_or("");
                            let midi = info.and_then(|i| i.unpitched.get(id_i).copied()).or_else(|| {
                                // Sans instrument : d'après la position sur la portée.
                                let u = el.enfant("unpitched")?;
                                let l = LETTRES.iter().position(|x| Some(*x) == u.texte_de("display-step"))? as u8;
                                let o = u.nombre("display-octave")? as i32;
                                Some(match (l, o) {
                                    (3, 4) => 36,
                                    (0, 5) => 38,
                                    (4, 5) => 42,
                                    (5, 5) => 49,
                                    (3, 5) => 51,
                                    _ => 38,
                                })
                            });
                            midi.map(|n| Hauteur::depuis_midi(n, false))
                        } else {
                            None
                        };
                        if !en_accord {
                            dernier_debut = curseur;
                            curseur += d;
                            fin_max = fin_max.max(curseur);
                        }
                        let Some(h) = hauteur else { continue };
                        let ties: Vec<&str> = el.tous("tie").filter_map(|x| x.attr("type")).collect();
                        let stop = ties.contains(&"stop");
                        let start = ties.contains(&"start");
                        let cle = (voix, h.midi());
                        if stop {
                            if let Some(&i) = liees.get(&cle) {
                                let e = &mut evenements[i].1;
                                // Positions relatives à la mesure d'origine : comparées après coup.
                                e.duree += d;
                                if !start {
                                    liees.remove(&cle);
                                }
                                continue;
                            }
                        }
                        let force = nuance.as_deref().and_then(crate::musique::notation::force_nuance).unwrap_or(0.7);
                        let force = el.attr("dynamics").and_then(|x| x.parse::<f32>().ok()).map(|x| (x / 100.0 * 0.7).clamp(0.05, 1.0)).unwrap_or(force);
                        let mut e = Evenement::new(debut_note, d, h, force);
                        e.voix = voix;
                        e.nuance = nuance.take();
                        if let Some(n) = el.enfant("notations") {
                            let mut art = Articulation::default();
                            if let Some(a) = n.enfant("articulations") {
                                art.staccato = a.enfant("staccato").is_some() || a.enfant("staccatissimo").is_some();
                                art.accent = a.enfant("accent").is_some() || a.enfant("strong-accent").is_some();
                                art.tenuto = a.enfant("tenuto").is_some();
                            }
                            art.point_orgue = n.enfant("fermata").is_some();
                            e.articulation = art;
                        }
                        if let Some(ly) = el.enfant("lyric") {
                            if let Some(tx) = ly.texte_de("text") {
                                let syl = ly.texte_de("syllabic").unwrap_or("single");
                                let tiret = matches!(syl, "begin" | "middle");
                                e.parole = Some(if tiret { format!("{tx}-") } else { tx.to_string() });
                            }
                        }
                        evenements.push((k, e));
                        if start {
                            liees.insert(cle, evenements.len() - 1);
                        }
                    }
                    "barline" => {
                        if let Some(r) = el.enfant("repeat") {
                            match r.attr("direction") {
                                Some("forward") => reprise.debut = true,
                                Some("backward") => reprise.fin = Some(r.attr("times").and_then(|x| x.parse().ok()).unwrap_or(0)),
                                _ => {}
                            }
                        }
                        if let Some(en) = el.enfant("ending") {
                            if en.attr("type") == Some("start") {
                                let nums: Vec<u32> = en.attr("number").unwrap_or("1").split([',', ' ']).filter_map(|x| x.trim().parse().ok()).collect();
                                reprise.volta = Some(if nums.is_empty() { vec![1] } else { nums });
                            }
                        }
                        if el.texte_de("bar-style").is_some_and(|b| b == "light-light" || b == "light-heavy") {
                            reprise.double = true;
                        }
                    }
                    _ => {}
                }
            }
            // Durée de la mesure : ce qui a été écrit (levée comprise).
            let mut duree = fin_max - debut;
            let complete = morceau::duree_mesure(signature);
            if duree.is_zero() {
                duree = complete;
            }
            // Première mesure incomplète : anacrouse (marquée « implicit », ou suivie d'autres).
            if k == 0 && premiere_partie && duree < complete && (mes.attr("implicit") == Some("yes") || partie.tous("measure").count() > 1) {
                m.anacrouse = duree;
            }
            mesures.push(MesureLue { debut, duree, reprise });
            pos = debut + duree;
        }
        // Ordre de jeu (reprises) et placement final.
        let reprises: Vec<Reprise> = mesures.iter().map(|x| x.reprise.clone()).collect();
        let ordre = super::ordre_de_jeu(&reprises);
        let mut debut_joue = Temps::zero();
        for &k in &ordre {
            let mk = &mesures[k];
            for (km, e) in &evenements {
                if *km == k {
                    let mut e = e.clone();
                    e.debut = e.debut - mk.debut + debut_joue;
                    piste.evenements.push(e);
                }
            }
            for (km, x, a) in &accords {
                if *km == k {
                    piste.accords.push((*x - mk.debut + debut_joue, a.clone()));
                }
            }
            if premiere_partie {
                for (km, x, tp) in &tempos {
                    if *km == k {
                        let p = *x - mk.debut + debut_joue;
                        if p.is_zero() {
                            m.tempo = *tp;
                        } else if m.tempos.last().is_none_or(|y| (y.1 - tp).abs() > 1e-9) {
                            m.tempos.push((p, *tp));
                        }
                    }
                }
                for (km, x, s) in &signatures {
                    if *km == k {
                        let p = *x - mk.debut + debut_joue;
                        if p.is_zero() {
                            m.mesure = *s;
                        } else if m.mesures.last().map(|y| y.1).unwrap_or(m.mesure) != *s {
                            m.mesures.push((p, *s));
                        }
                    }
                }
            }
            debut_joue += mk.duree;
        }
        piste.trier();
        if premiere_partie {
            m.longueur = Some(debut_joue);
        }
        m.pistes.push(piste);
        premiere_partie = false;
    }
    if m.pistes.is_empty() {
        return Err("aucune partie dans ce MusicXML".into());
    }
    Ok(m)
}

pub fn lire(texte: &str) -> Result<Morceau, String> {
    let racine = arbre(texte)?;
    lire_partwise(&racine)
}

pub fn lire_mxl(octets: &[u8]) -> Result<Morceau, String> {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(octets)).map_err(|e| format!("archive .mxl illisible ({e})"))?;
    // Fichier principal : d'après META-INF/container.xml, sinon le premier .xml.
    let mut principal: Option<String> = None;
    if let Ok(mut c) = z.by_name("META-INF/container.xml") {
        let mut s = String::new();
        c.read_to_string(&mut s).map_err(|e| e.to_string())?;
        if let Ok(r) = arbre(&s) {
            principal = r.enfant("rootfiles").and_then(|rf| rf.enfant("rootfile")).and_then(|f| f.attr("full-path")).map(str::to_string);
        }
    }
    let nom = match principal {
        Some(n) => n,
        None => (0..z.len())
            .filter_map(|i| z.by_index(i).ok().map(|f| f.name().to_string()))
            .find(|n| !n.starts_with("META-INF") && (n.ends_with(".xml") || n.ends_with(".musicxml")))
            .ok_or("pas de partition dans l'archive .mxl")?,
    };
    let mut f = z.by_name(&nom).map_err(|e| format!("{nom} : {e}"))?;
    let mut s = String::new();
    f.read_to_string(&mut s).map_err(|e| e.to_string())?;
    lire(&s)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn noms(m: &Morceau, piste: usize) -> Vec<String> {
        m.pistes[piste].evenements.iter().map(|e| format!("{}:{}", e.note.nom(false), e.duree)).collect()
    }

    fn exemple() -> Morceau {
        let p = crate::musique::notation::lire("tempo:84 mesure:3/4 tonalite:mib_majeur sol:1 lab sib | do4:2 3(sib3:1/2 lab sol) | fa:1 sol mi:1 | mib:3 |", &Default::default()).unwrap();
        let mut m = Morceau::default();
        let mut piste = Piste::new("hautbois", instrument::gm(68));
        piste.evenements = p.evenements.clone();
        piste.evenements[0].parole = Some("Ma-".into());
        piste.evenements[1].parole = Some("ri-".into());
        piste.evenements[2].parole = Some("on".into());
        piste.accords = vec![(Temps::zero(), accord::lire("Mib").unwrap()), (t(3, 1), accord::lire("Fam7").unwrap())];
        m.pistes.push(piste);
        let bat = crate::musique::notation::lire("gc ch cc", &crate::musique::notation::Options { percussion: true, ..Default::default() }).unwrap();
        let mut pb = Piste::new("batterie", instrument::batterie());
        pb.evenements = bat.evenements;
        m.pistes.push(pb);
        p.regler_morceau(&mut m);
        m.titre = Some("Essai & co".into());
        m
    }

    #[test]
    fn aller_retour() {
        let m = exemple();
        let xml = ecrire(&m);
        let m2 = lire(&xml).unwrap();
        assert_eq!(m2.titre.as_deref(), Some("Essai & co"));
        assert_eq!(m2.tempo, 84.0);
        assert_eq!(m2.mesure, (3, 4));
        assert_eq!(m2.tonalite.as_ref().map(|g| g.nom()), Some("mib majeur".into()));
        assert_eq!(noms(&m2, 0), noms(&m, 0), "{xml}");
        assert_eq!(m2.pistes[0].instrument.programme, 68);
        assert_eq!(m2.pistes[0].evenements[1].parole.as_deref(), Some("ri-"));
        assert_eq!(m2.pistes[0].accords.len(), 2);
        assert_eq!(m2.pistes[0].accords[1].1.symbole(false), "Fam7");
        assert!(m2.pistes[1].percussion());
        let notes: Vec<i32> = m2.pistes[1].evenements.iter().map(|e| e.note.midi()).collect();
        assert_eq!(notes, [36, 42, 38]);
    }

    #[test]
    fn mxl_relu() {
        let m = exemple();
        let o = ecrire_mxl(&m).unwrap();
        let m2 = lire_mxl(&o).unwrap();
        assert_eq!(noms(&m2, 0), noms(&m, 0));
    }

    #[test]
    fn reprises_et_liaisons() {
        let xml = r#"<?xml version="1.0"?><score-partwise version="3.1"><part-list><score-part id="P1"><part-name>Piano</part-name></score-part></part-list>
        <part id="P1">
        <measure number="1"><attributes><divisions>2</divisions><time><beats>2</beats><beat-type>4</beat-type></time></attributes>
          <barline location="left"><repeat direction="forward"/></barline>
          <note><pitch><step>C</step><octave>4</octave></pitch><duration>4</duration><tie type="start"/><voice>1</voice><type>half</type></note></measure>
        <measure number="2"><note><pitch><step>C</step><octave>4</octave></pitch><duration>2</duration><tie type="stop"/><voice>1</voice></note>
          <note><pitch><step>E</step><alter>-1</alter><octave>4</octave></pitch><duration>2</duration><voice>1</voice></note>
          <barline location="right"><repeat direction="backward"/></barline></measure>
        <measure number="3"><note><rest/><duration>2</duration></note><note><pitch><step>G</step><octave>4</octave></pitch><duration>2</duration></note></measure>
        </part></score-partwise>"#;
        let m = lire(xml).unwrap();
        assert_eq!(noms(&m, 0), ["do3:3", "mib3:1", "do3:3", "mib3:1", "sol3:1"]);
        assert_eq!(m.pistes[0].evenements[4].debut, t(9, 1));
    }
}
