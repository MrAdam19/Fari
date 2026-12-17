//! Accords : symboles (« Do », « Rém7 », « Sol7/Si », « Cmaj7#11 »,
//! « F#m7b5 »), construction, renversements, reconnaissance d'un accord à
//! partir de ses notes.

use std::fmt;
use std::sync::OnceLock;

use super::hauteur::{self, Hauteur};
use super::intervalle::{self, Intervalle};
use super::reglages;

pub struct TypeAccord {
    pub suffixe: &'static str,
    pub nom: &'static str,
    pub intervalles: Vec<Intervalle>,
    /// Autres noms acceptés pour `accord(fondamentale, type)`.
    pub alias: &'static [&'static str],
}

const CATALOGUE: &[(&str, &str, &[&str], &[&str])] = &[
    ("", "majeur", &["1", "3M", "5J"], &["maj", "majeur", "major", "M", "parfait_majeur"]),
    ("m", "mineur", &["1", "3m", "5J"], &["min", "mineur", "minor", "-", "parfait_mineur"]),
    ("dim", "diminué", &["1", "3m", "5d"], &["diminue", "°", "o", "diminished"]),
    ("aug", "augmenté", &["1", "3M", "5A"], &["augmente", "+", "augmented"]),
    ("sus4", "suspendu de quarte", &["1", "4J", "5J"], &["sus", "suspendu", "suspendu_4", "suspendu_quarte"]),
    ("sus2", "suspendu de seconde", &["1", "2M", "5J"], &["suspendu_2", "suspendu_seconde"]),
    ("5", "quinte à vide", &["1", "5J"], &["quinte", "power", "quinte_a_vide"]),
    ("7", "septième de dominante", &["1", "3M", "5J", "7m"], &["septieme", "dominante", "septieme_de_dominante", "dom7", "dominant"]),
    ("maj7", "septième majeure", &["1", "3M", "5J", "7M"], &["7M", "M7", "Δ", "Δ7", "majeur_septieme", "septieme_majeure", "maj_7"]),
    ("m7", "mineur septième", &["1", "3m", "5J", "7m"], &["min7", "-7", "mineur_septieme", "mineur7"]),
    ("m(maj7)", "mineur septième majeure", &["1", "3m", "5J", "7M"], &["mmaj7", "mM7", "m7M", "-Δ", "mineur_septieme_majeure"]),
    ("dim7", "septième diminuée", &["1", "3m", "5d", "7d"], &["°7", "o7", "septieme_diminuee", "diminue7"]),
    ("m7b5", "demi-diminué", &["1", "3m", "5d", "7m"], &["ø", "ø7", "demi_diminue", "semi_diminue", "septieme_de_sensible", "half_diminished"]),
    ("6", "sixte ajoutée", &["1", "3M", "5J", "6M"], &["sixte", "majeur6", "sixte_ajoutee"]),
    ("m6", "mineur sixte", &["1", "3m", "5J", "6M"], &["mineur6", "mineur_sixte"]),
    ("7sus4", "septième suspendue", &["1", "4J", "5J", "7m"], &["7sus", "septieme_suspendue"]),
    ("aug7", "septième augmentée", &["1", "3M", "5A", "7m"], &["7#5", "+7", "7+5", "septieme_augmentee"]),
    ("maj7#5", "septième majeure augmentée", &["1", "3M", "5A", "7M"], &["augmaj7", "+maj7"]),
    ("7b5", "septième quinte diminuée", &["1", "3M", "5d", "7m"], &[]),
    ("add9", "neuvième ajoutée", &["1", "3M", "5J", "9M"], &["add2", "neuvieme_ajoutee"]),
    ("m(add9)", "mineur neuvième ajoutée", &["1", "3m", "5J", "9M"], &["madd9", "madd2"]),
    ("6/9", "six-neuf", &["1", "3M", "5J", "6M", "9M"], &["69", "six_neuf"]),
    ("m6/9", "mineur six-neuf", &["1", "3m", "5J", "6M", "9M"], &["m69"]),
    ("9", "neuvième de dominante", &["1", "3M", "5J", "7m", "9M"], &["neuvieme", "neuvieme_de_dominante", "dominante9"]),
    ("maj9", "neuvième majeure", &["1", "3M", "5J", "7M", "9M"], &["M9", "Δ9", "neuvieme_majeure"]),
    ("m9", "mineur neuvième", &["1", "3m", "5J", "7m", "9M"], &["-9", "min9", "mineur_neuvieme"]),
    ("7b9", "septième neuvième mineure", &["1", "3M", "5J", "7m", "9m"], &[]),
    ("7#9", "septième neuvième augmentée", &["1", "3M", "5J", "7m", "9A"], &[]),
    ("9sus4", "neuvième suspendue", &["1", "4J", "5J", "7m", "9M"], &["9sus"]),
    ("11", "onzième", &["1", "3M", "5J", "7m", "9M", "11J"], &["onzieme"]),
    ("m11", "mineur onzième", &["1", "3m", "5J", "7m", "9M", "11J"], &["-11", "min11"]),
    ("7#11", "septième onzième augmentée", &["1", "3M", "5J", "7m", "11A"], &[]),
    ("maj7#11", "septième majeure onzième augmentée", &["1", "3M", "5J", "7M", "11A"], &["lydien"]),
    ("13", "treizième", &["1", "3M", "5J", "7m", "9M", "13M"], &["treizieme"]),
    ("maj13", "treizième majeure", &["1", "3M", "5J", "7M", "9M", "13M"], &["M13", "Δ13"]),
    ("m13", "mineur treizième", &["1", "3m", "5J", "7m", "9M", "11J", "13M"], &["-13", "min13"]),
    ("7b13", "septième treizième mineure", &["1", "3M", "5J", "7m", "13m"], &[]),
    ("7alt", "septième altérée", &["1", "3M", "5d", "7m", "9m", "9A", "13m"], &["alt", "altere"]),
];

pub fn catalogue() -> &'static [TypeAccord] {
    static C: OnceLock<Vec<TypeAccord>> = OnceLock::new();
    C.get_or_init(|| {
        CATALOGUE
            .iter()
            .map(|(suffixe, nom, ivs, alias)| TypeAccord {
                suffixe,
                nom,
                intervalles: ivs.iter().map(|s| intervalle::lire(s).expect("intervalle du catalogue")).collect(),
                alias,
            })
            .collect()
    })
}

#[derive(Clone, Debug, PartialEq)]
pub struct Accord {
    pub fondamentale: Hauteur,
    /// Intervalles au-dessus de la fondamentale, du plus grave au plus aigu.
    pub intervalles: Vec<Intervalle>,
    /// Basse d'un accord « barré » (Sol7/Si) ou renversé.
    pub basse: Option<Hauteur>,
    pub suffixe: String,
    /// Renversement de la disposition (0 = état fondamental).
    pub renversement: u8,
}

impl Accord {
    pub fn depuis_type(fondamentale: Hauteur, t: &TypeAccord) -> Self {
        Accord { fondamentale, intervalles: t.intervalles.clone(), basse: None, suffixe: t.suffixe.to_string(), renversement: 0 }
    }

    pub fn depuis_intervalles(fondamentale: Hauteur, mut intervalles: Vec<Intervalle>) -> Self {
        intervalles.sort_by_key(|i| (i.degres, i.demi_tons));
        intervalles.dedup();
        let suffixe = suffixe_de(&intervalles);
        Accord { fondamentale, intervalles, basse: None, suffixe, renversement: 0 }
    }

    /// Type du catalogue correspondant, s'il y en a un.
    pub fn type_accord(&self) -> Option<&'static TypeAccord> {
        catalogue().iter().find(|t| t.intervalles == self.intervalles)
    }

    /// Notes de l'accord dans l'ordre de la disposition (basse d'abord),
    /// sans octave si la fondamentale n'en a pas.
    pub fn notes(&self) -> Vec<Hauteur> {
        let sans_octave = self.fondamentale.octave.is_none();
        let mut v = self.notes_placees();
        if sans_octave {
            for h in &mut v {
                h.octave = None;
            }
        }
        v
    }

    /// Notes avec octave (la fondamentale à l'octave par défaut si absente).
    pub fn notes_placees(&self) -> Vec<Hauteur> {
        let f = self.fondamentale.placee();
        let mut v: Vec<Hauteur> = self.intervalles.iter().map(|i| i.appliquer(&f)).collect();
        for _ in 0..self.renversement as usize % v.len().max(1) {
            let h = v.remove(0);
            let mut haut = h.avec_octave(h.octave.unwrap_or(hauteur::OCTAVE_DEFAUT) + 1);
            while haut.midi() <= v.last().map(|x| x.midi()).unwrap_or(i32::MIN) {
                haut = haut.avec_octave(haut.octave.unwrap_or(0) + 1);
            }
            v.push(haut);
        }
        if let Some(b) = self.basse {
            if let Some(i) = v.iter().position(|h| h.classe() == b.classe()) {
                // Note de l'accord : renversement (les notes plus graves montent).
                for _ in 0..i {
                    let h = v.remove(0);
                    let mut haut = h;
                    while haut.midi() <= v.last().map(|x| x.midi()).unwrap_or(i32::MIN) {
                        haut = haut.avec_octave(haut.octave.unwrap_or(0) + 1);
                    }
                    v.push(haut);
                }
                return v;
            }
            // Basse étrangère (Do/Ré) : sous la note la plus grave.
            let grave = v.first().map(|h| h.midi()).unwrap_or(60);
            let mut bas = b.avec_octave(b.octave.unwrap_or(hauteur::OCTAVE_DEFAUT));
            while bas.midi() >= grave {
                bas = bas.avec_octave(bas.octave.unwrap_or(0) - 1);
            }
            while bas.midi() + 12 < grave {
                bas = bas.avec_octave(bas.octave.unwrap_or(0) + 1);
            }
            v.insert(0, bas);
        }
        v
    }

    /// Symbole : « Do7 », « Rém7/Fa », « G7/B ».
    pub fn symbole(&self, anglais: bool) -> String {
        let mut s = self.fondamentale.nom_majuscule(anglais);
        s.push_str(&self.suffixe);
        if let Some(b) = self.basse {
            s.push('/');
            s.push_str(&b.nom_majuscule(anglais));
        }
        s
    }

    /// Nom long : « ré mineur septième », « sol septième de dominante ».
    pub fn nom(&self) -> String {
        let anglais = reglages::anglais();
        let base = self.fondamentale.nom_classe(anglais);
        let t = match self.type_accord() {
            Some(t) => t.nom.to_string(),
            None => self.suffixe.clone(),
        };
        let mut s = format!("{base} {t}");
        if let Some(b) = self.basse {
            s.push_str(" avec ");
            s.push_str(&b.nom_classe(anglais));
            s.push_str(" à la basse");
        }
        s
    }

    pub fn renverser(&self, n: i32) -> Accord {
        let mut a = self.clone();
        let k = a.intervalles.len().max(1) as i32;
        a.renversement = n.rem_euclid(k) as u8;
        a.basse = None;
        if a.renversement > 0 {
            a.basse = Some(a.intervalles[a.renversement as usize].appliquer(&a.fondamentale).sans_octave());
            a.renversement = 0;
        }
        a
    }

    pub fn transposer(&self, i: &Intervalle) -> Accord {
        let mut a = self.clone();
        a.fondamentale = i.appliquer(&a.fondamentale);
        a.basse = a.basse.map(|b| i.appliquer(&b));
        a
    }

    pub fn contient(&self, h: &Hauteur) -> bool {
        self.notes().iter().any(|n| n.classe() == h.classe())
    }
}

impl fmt::Display for Accord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.symbole(reglages::anglais()))
    }
}

/// Suffixe d'une liste d'intervalles : celui du catalogue, sinon une
/// écriture construite (« 7(b9,#11) »…).
pub fn suffixe_de(intervalles: &[Intervalle]) -> String {
    if let Some(t) = catalogue().iter().find(|t| t.intervalles == intervalles) {
        return t.suffixe.to_string();
    }
    let a = |s: &str| intervalle::lire(s).unwrap();
    let a_ = |s: &str| intervalles.contains(&a(s));
    let mut s = String::new();
    let mineur = a_("3m") && !a_("3M");
    let dim = mineur && a_("5d") && a_("7d");
    if dim {
        s.push_str("dim");
    } else if mineur {
        s.push('m');
    } else if a_("5A") && !a_("7m") && !a_("7M") {
        s.push_str("aug");
    }
    let sept = if a_("7M") { Some("maj7") } else if a_("7m") || a_("7d") { Some("7") } else { None };
    if let Some(x) = sept {
        s.push_str(if mineur && x == "maj7" { "(maj7)" } else { x });
    } else if a_("6M") {
        s.push('6');
    }
    if !a_("3m") && !a_("3M") {
        if a_("4J") { s.push_str("sus4"); } else if a_("2M") { s.push_str("sus2"); }
    }
    let mut ajouts = Vec::new();
    for (iv, txt) in [("5d", "b5"), ("5A", "#5"), ("9m", "b9"), ("9M", "9"), ("9A", "#9"), ("11J", "11"), ("11A", "#11"), ("13m", "b13"), ("13M", "13")] {
        if a_(iv) && !(iv == "5A" && s.contains("aug")) && !(iv == "5d" && dim) {
            ajouts.push(txt);
        }
    }
    if !ajouts.is_empty() {
        s.push('(');
        s.push_str(&ajouts.join(","));
        s.push(')');
    }
    if s.is_empty() { "?".into() } else { s }
}

/// Type d'accord par nom long ou suffixe : « majeur », « m7 », « septieme_majeure ».
pub fn type_par_nom(nom: &str) -> Option<&'static TypeAccord> {
    let brut = nom.trim();
    let n = crate::jeu::couleur::normaliser_nom(brut);
    catalogue().iter().find(|t| t.suffixe == brut || crate::jeu::couleur::normaliser_nom(t.nom) == n || t.alias.contains(&brut) || t.alias.contains(&n.as_str()))
}

/// Lit un symbole d'accord : fondamentale puis qualité, extensions,
/// altérations et basse.
pub fn lire(texte: &str) -> Option<Accord> {
    let t = texte.trim();
    let (fondamentale, reste) = hauteur::lire_prefixe_sans_octave(t)?;
    let reste = reste.trim();
    // Basse : dernier « / » suivi d'une note (pas « 6/9 »).
    let (corps, basse) = match reste.rfind('/') {
        Some(i) => match hauteur::lire(&reste[i + 1..]) {
            Some(b) if !reste[i + 1..].trim().starts_with(|c: char| c.is_ascii_digit()) => (&reste[..i], Some(b.sans_octave())),
            _ => (reste, None),
        },
        None => (reste, None),
    };
    let corps = corps.trim();
    let mut acc = if let Some(t) = type_par_nom(corps).filter(|_| !corps.is_empty()) {
        Accord::depuis_type(fondamentale, t)
    } else if corps.is_empty() {
        Accord::depuis_type(fondamentale, &catalogue()[0])
    } else {
        let ivs = lire_suffixe(corps)?;
        Accord::depuis_intervalles(fondamentale, ivs)
    };
    acc.basse = basse;
    Some(acc)
}

/// Analyse générale d'un suffixe d'accord.
fn lire_suffixe(s: &str) -> Option<Vec<Intervalle>> {
    let iv = |x: &str| intervalle::lire(x).unwrap();
    let mut tierce = Some(iv("3M"));
    let mut quinte = Some(iv("5J"));
    let mut septieme_majeure = false;
    let mut dim = false;
    let mut demi_dim = false;
    let mut sixte = false;
    let mut extension = 0;
    let mut ajouts: Vec<Intervalle> = Vec::new();
    let mut alterations: Vec<Intervalle> = Vec::new();
    let mut sus: Option<Intervalle> = None;
    let mut puissance = false;
    let mut alt = false;
    let mut sans_tierce = false;
    let mut sans_quinte = false;
    let mut r: String = s.replace(['(', ')', ',', ' '], "").replace('♭', "b").replace('♯', "#").replace('∆', "Δ");
    // Qualité de tête.
    let prefixes: &[(&str, u8)] = &[
        ("m(maj7)", 1), ("mmaj7", 1), ("mMaj7", 1), ("mM7", 1), ("m7M", 1), ("-Δ7", 1), ("-Δ", 1), ("mΔ", 1), ("minmaj7", 1),
        ("min", 2), ("mi", 2), ("-", 2), ("dim", 3), ("°", 3), ("o", 3), ("ø", 4), ("Ø", 4), ("aug", 5), ("+", 5),
        ("maj", 6), ("Maj", 6), ("MA", 6), ("ma", 6), ("Δ", 6), ("M", 6), ("m", 2),
    ];
    for (p, k) in prefixes {
        if let Some(x) = r.strip_prefix(p) {
            // « M » suivi de 7/9/11/13 : septième majeure ; « M » seul : majeur.
            match k {
                1 => { tierce = Some(iv("3m")); septieme_majeure = true; extension = 7; }
                2 => tierce = Some(iv("3m")),
                3 => { tierce = Some(iv("3m")); quinte = Some(iv("5d")); dim = true; }
                4 => { tierce = Some(iv("3m")); quinte = Some(iv("5d")); demi_dim = true; extension = 7; }
                5 => quinte = Some(iv("5A")),
                _ => { septieme_majeure = true; if !x.starts_with(|c: char| c.is_ascii_digit()) { extension = 7; } }
            }
            r = x.to_string();
            break;
        }
    }
    // Suite : nombres, sus, add, altérations.
    let mut i = 0;
    let b = r.as_bytes();
    while i < b.len() {
        let reste = &r[i..];
        let nombre = |x: &str| -> (i32, usize) {
            let n = x.find(|c: char| !c.is_ascii_digit()).unwrap_or(x.len());
            (x[..n].parse().unwrap_or(0), n)
        };
        if let Some(apres) = reste.strip_prefix("sus") {
            let (n, k) = nombre(apres);
            sus = Some(match n { 2 => iv("2M"), 4 | 0 => iv("4J"), _ => return None });
            i += 3 + k;
        } else if let Some(suite) = reste.strip_prefix("add") {
            let (sig, dec) = if suite.starts_with('b') { (-1, 1) } else if suite.starts_with('#') { (1, 1) } else { (0, 0) };
            let (n, k) = nombre(&suite[dec..]);
            let base = match n { 2 | 9 => "9M", 4 | 11 => "11J", 6 | 13 => "13M", _ => return None };
            let mut x = iv(base);
            x.demi_tons += sig;
            ajouts.push(x);
            i += 3 + dec + k;
        } else if reste.starts_with("omit") || reste.starts_with("no") {
            let d = if reste.starts_with("omit") { 4 } else { 2 };
            let (n, k) = nombre(&reste[d..]);
            match n { 3 => sans_tierce = true, 5 => sans_quinte = true, _ => return None }
            i += d + k;
        } else if reste.starts_with("alt") {
            alt = true;
            extension = extension.max(7);
            i += 3;
        } else if reste.starts_with("maj") || reste.starts_with("Maj") || reste.starts_with('Δ') || (reste.starts_with('M') && reste[1..].starts_with(|c: char| c.is_ascii_digit())) {
            septieme_majeure = true;
            i += if reste.starts_with('Δ') { 'Δ'.len_utf8() } else if reste.starts_with('M') { 1 } else { 3 };
            if !r[i..].starts_with(|c: char| c.is_ascii_digit()) {
                extension = extension.max(7);
            }
        } else if reste.starts_with(['b', '#', '-', '+']) && reste[1..].starts_with(|c: char| c.is_ascii_digit()) {
            let sig = if reste.starts_with(['b', '-']) { -1 } else { 1 };
            let (n, k) = nombre(&reste[1..]);
            let base = match n { 5 => "5J", 9 => "9M", 11 => "11J", 13 => "13M", 4 => "11J", 6 => "13M", 2 => "9M", _ => return None };
            let mut x = iv(base);
            x.demi_tons += sig;
            alterations.push(x);
            if n != 5 {
                extension = extension.max(7);
            }
            i += 1 + k;
        } else if reste.starts_with('+') {
            quinte = Some(iv("5A"));
            i += 1;
        } else if reste.starts_with(|c: char| c.is_ascii_digit()) {
            // « 6/9 », « 69 ».
            if reste.starts_with("6/9") || reste.starts_with("69") {
                sixte = true;
                ajouts.push(iv("9M"));
                i += if reste.starts_with("6/9") { 3 } else { 2 };
                continue;
            }
            let (n, k) = nombre(reste);
            match n {
                5 if extension == 0 && !sixte => puissance = true,
                6 => sixte = true,
                7 | 9 | 11 | 13 => extension = extension.max(n),
                2 => ajouts.push(iv("9M")),
                4 => sus = Some(iv("4J")),
                _ => return None,
            }
            i += k;
            // « 7M » (notation française) : septième majeure.
            if r[i..].starts_with('M') && n == 7 {
                septieme_majeure = true;
                i += 1;
            }
        } else {
            return None;
        }
    }
    let mut v = vec![Intervalle::UNISSON];
    if puissance {
        v.push(iv("5J"));
        return Some(v);
    }
    if let Some(s) = sus {
        tierce = None;
        v.push(s);
    }
    if sans_tierce {
        tierce = None;
    }
    if let Some(t) = tierce {
        v.push(t);
    }
    if let Some(q) = quinte {
        if !sans_quinte {
            v.push(q);
        }
    }
    if sixte {
        v.push(iv("6M"));
    }
    if extension >= 7 {
        v.push(if dim && !demi_dim { iv("7d") } else if septieme_majeure { iv("7M") } else { iv("7m") });
    }
    if extension >= 9 {
        v.push(iv("9M"));
    }
    if extension >= 11 {
        v.push(iv("11J"));
    }
    if extension >= 13 {
        // Treizième de dominante : sans la onzième (qui heurte la tierce majeure).
        if tierce == Some(iv("3M")) {
            v.retain(|x| *x != iv("11J"));
        }
        v.push(iv("13M"));
    }
    if alt {
        v.retain(|x| x.degres != 4);
        for a in ["5d", "9m", "9A", "13m"] {
            v.push(iv(a));
        }
    }
    let naturel = |d: i32| match d { 8 => iv("9M"), 10 => iv("11J"), _ => iv("13M") };
    for a in alterations {
        // Une altération remplace la note naturelle du même degré.
        if a.degres == 4 {
            v.retain(|x| x.degres != 4);
        } else {
            let n = naturel(a.degres);
            v.retain(|x| *x != n);
        }
        v.push(a);
    }
    v.extend(ajouts);
    v.sort_by_key(|x| (x.degres, x.demi_tons));
    v.dedup();
    Some(v)
}

/// Reconnaît l'accord formé par des notes (la première, ou la plus grave
/// si elles ont une octave, est la basse).
pub fn identifier(notes: &[Hauteur]) -> Option<Accord> {
    if notes.is_empty() {
        return None;
    }
    let avec_octaves = notes.iter().all(|h| h.octave.is_some());
    let basse = if avec_octaves { *notes.iter().min_by_key(|h| h.midi())? } else { notes[0] };
    // Classes distinctes, dans l'ordre d'apparition (épellation conservée).
    let mut distinctes: Vec<Hauteur> = Vec::new();
    for h in notes {
        if !distinctes.iter().any(|d| d.classe() == h.classe()) {
            distinctes.push(h.sans_octave());
        }
    }
    let classes: Vec<i32> = distinctes.iter().map(|h| h.classe()).collect();
    let mut meilleur: Option<(i32, Accord)> = None;
    for racine in &distinctes {
        let rel: std::collections::BTreeSet<i32> = classes.iter().map(|c| (c - racine.classe()).rem_euclid(12)).collect();
        for (rang, t) in catalogue().iter().enumerate() {
            for sans_quinte in [false, true] {
                let ivs: Vec<&Intervalle> = t.intervalles.iter().filter(|i| !(sans_quinte && i.degres == 4 && i.demi_tons == 7)).collect();
                if sans_quinte && ivs.len() == t.intervalles.len() {
                    continue;
                }
                let ens: std::collections::BTreeSet<i32> = ivs.iter().map(|i| i.demi_tons.rem_euclid(12)).collect();
                if ens != rel || ivs.len() != rel.len() {
                    continue;
                }
                let mut score = 1000 - 10 * rang as i32;
                if racine.classe() == basse.classe() {
                    score += 2000;
                }
                if sans_quinte {
                    score -= 1500;
                }
                if meilleur.as_ref().is_none_or(|(s, _)| score > *s) {
                    let mut a = Accord::depuis_type(*racine, t);
                    if sans_quinte {
                        a.intervalles.retain(|i| !(i.degres == 4 && i.demi_tons == 7));
                        a.suffixe = format!("{}(no5)", t.suffixe);
                    }
                    if racine.classe() != basse.classe() {
                        a.basse = Some(basse.sans_octave());
                    }
                    meilleur = Some((score, a));
                }
            }
        }
    }
    meilleur.map(|(_, a)| a)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn notes(a: &Accord) -> String {
        a.notes().iter().map(|h| h.nom(false)).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn symboles() {
        let a = lire("Do").unwrap();
        assert_eq!(notes(&a), "do mi sol");
        assert_eq!(a.symbole(false), "Do");
        assert_eq!(notes(&lire("Rém7").unwrap()), "ré fa la do");
        assert_eq!(lire("Rém7").unwrap().symbole(true), "Dm7");
        assert_eq!(notes(&lire("G7").unwrap()), "sol si ré fa");
        assert_eq!(notes(&lire("Fmaj7").unwrap()), "fa la do mi");
        assert_eq!(notes(&lire("Do7M").unwrap()), "do mi sol si");
        assert_eq!(notes(&lire("CΔ").unwrap()), "do mi sol si");
        assert_eq!(notes(&lire("Bm7b5").unwrap()), "si ré fa la");
        assert_eq!(lire("Bm7b5").unwrap().symbole(true), "Bm7b5");
        assert_eq!(notes(&lire("Bø").unwrap()), "si ré fa la");
        assert_eq!(notes(&lire("C#dim7").unwrap()), "do# mi sol sib");
        assert_eq!(notes(&lire("Ebaug").unwrap()), "mib sol si");
        assert_eq!(notes(&lire("Dsus4").unwrap()), "ré sol la");
        assert_eq!(notes(&lire("C9").unwrap()), "do mi sol sib ré");
        assert_eq!(notes(&lire("C13").unwrap()), "do mi sol sib ré la");
        assert_eq!(notes(&lire("C7b9").unwrap()), "do mi sol sib réb");
        assert_eq!(notes(&lire("C7#9").unwrap()), "do mi sol sib ré#");
        assert_eq!(notes(&lire("Cmaj7#11").unwrap()), "do mi sol si fa#");
        assert_eq!(notes(&lire("C6/9").unwrap()), "do mi sol la ré");
        assert_eq!(notes(&lire("Cadd9").unwrap()), "do mi sol ré");
        assert_eq!(notes(&lire("Am(maj7)").unwrap()), "la do mi sol#");
        assert_eq!(notes(&lire("C5").unwrap()), "do sol");
        assert_eq!(notes(&lire("C7b5").unwrap()), "do mi solb sib");
        assert_eq!(lire("C7(b9,#11)").unwrap().symbole(true), "C7(b9,#11)");
        let s = lire("Sol7/Si").unwrap();
        assert_eq!(s.symbole(false), "Sol7/Si");
        assert_eq!(notes(&s), "si ré fa sol");
        assert!(lire("Cxyz").is_none());
    }

    #[test]
    fn reconnaissance() {
        let h = |s: &str| s.split(' ').map(|x| hauteur::lire(x).unwrap()).collect::<Vec<_>>();
        assert_eq!(identifier(&h("do3 mi3 sol3")).unwrap().symbole(false), "Do");
        assert_eq!(identifier(&h("mi3 sol3 do4")).unwrap().symbole(false), "Do/Mi");
        assert_eq!(identifier(&h("ré fa la do")).unwrap().symbole(false), "Rém7");
        assert_eq!(identifier(&h("sol si ré fa")).unwrap().symbole(false), "Sol7");
        assert_eq!(identifier(&h("do mi sib")).unwrap().symbole(false), "Do7(no5)");
        assert_eq!(identifier(&h("la do mi sol")).unwrap().symbole(false), "Lam7");
        assert_eq!(identifier(&h("do mib solb sibb")).unwrap().symbole(false), "Dodim7");
    }

    #[test]
    fn renversements() {
        let a = lire("Do").unwrap().renverser(1);
        assert_eq!(a.symbole(false), "Do/Mi");
        assert_eq!(notes(&a), "mi sol do");
        let p: Vec<String> = a.notes_placees().iter().map(|h| h.nom(false)).collect();
        assert_eq!(p.join(" "), "mi3 sol3 do4");
        assert_eq!(notes(&lire("Do").unwrap().renverser(2)), "sol do mi");
        assert_eq!(notes(&lire("Do/Ré").unwrap()), "ré do mi sol");
    }
}
