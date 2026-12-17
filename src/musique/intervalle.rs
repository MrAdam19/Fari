//! Intervalles : nombre de degrés (épellation) et nombre de demi-tons.
//! « tierce majeure » = 2 degrés, 4 demi-tons ; « quarte augmentée » =
//! 3 degrés, 6 demi-tons, différente de la « quinte diminuée » (4, 6).

use std::fmt;

use super::hauteur::{Hauteur, DEMI_TONS_LETTRE, OCTAVE_DEFAUT};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Intervalle {
    /// Degrés diatoniques (0 = unisson, 2 = tierce, 7 = octave) ; négatif :
    /// intervalle descendant.
    pub degres: i32,
    pub demi_tons: i32,
}

const NOMS_NOMBRE: [&str; 15] = [
    "unisson", "seconde", "tierce", "quarte", "quinte", "sixte", "septième", "octave", "neuvième", "dixième",
    "onzième", "douzième", "treizième", "quatorzième", "quinzième",
];

/// Qualité : écart au nombre de demi-tons de référence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Qualite {
    Juste,
    Majeure,
    Mineure,
    Augmentee(u8),
    Diminuee(u8),
}

fn juste(simple: i32) -> bool {
    matches!(simple, 0 | 3 | 4)
}

impl Intervalle {
    pub const UNISSON: Intervalle = Intervalle { degres: 0, demi_tons: 0 };
    pub const OCTAVE: Intervalle = Intervalle { degres: 7, demi_tons: 12 };

    pub fn new(degres: i32, demi_tons: i32) -> Self {
        Intervalle { degres, demi_tons }
    }

    /// Intervalle « usuel » d'un nombre de demi-tons : 1 = seconde mineure,
    /// 6 = quarte augmentée (triton)…
    pub fn depuis_demi_tons(n: i32) -> Self {
        let a = n.abs();
        let deg = [0, 1, 1, 2, 2, 3, 3, 4, 5, 5, 6, 6][(a % 12) as usize] + 7 * (a / 12);
        Intervalle { degres: if n < 0 { -deg } else { deg }, demi_tons: n }
    }

    /// Intervalle entre deux notes : de `a` à `b`.
    pub fn entre(a: &Hauteur, b: &Hauteur) -> Self {
        match (a.octave, b.octave) {
            (Some(_), Some(_)) => Intervalle { degres: b.rang() - a.rang(), demi_tons: b.midi() - a.midi() },
            _ => {
                // Classes de hauteur : intervalle ascendant dans l'octave.
                let deg = (b.lettre as i32 - a.lettre as i32).rem_euclid(7);
                let a2 = a.avec_octave(OCTAVE_DEFAUT);
                let mut b2 = b.avec_octave(OCTAVE_DEFAUT);
                if b2.rang() < a2.rang() || (b2.rang() == a2.rang() && deg != 0) {
                    b2 = b2.avec_octave(OCTAVE_DEFAUT + 1);
                }
                let mut i = Intervalle { degres: deg, demi_tons: b2.midi() - a2.midi() };
                // Unisson augmenté plutôt que « octave diminuée » (do → do#).
                if deg == 0 && i.demi_tons >= 12 - 2 {
                    i.demi_tons -= 12;
                }
                i
            }
        }
    }

    pub fn descendant(&self) -> bool {
        self.degres < 0 || (self.degres == 0 && self.demi_tons < 0)
    }

    pub fn oppose(&self) -> Self {
        Intervalle { degres: -self.degres, demi_tons: -self.demi_tons }
    }

    /// Valeur absolue (sens ascendant).
    pub fn ascendant(&self) -> Self {
        if self.descendant() { self.oppose() } else { *self }
    }

    pub fn plus(&self, autre: &Intervalle) -> Self {
        Intervalle { degres: self.degres + autre.degres, demi_tons: self.demi_tons + autre.demi_tons }
    }

    pub fn fois(&self, k: i32) -> Self {
        Intervalle { degres: self.degres * k, demi_tons: self.demi_tons * k }
    }

    /// Numéro usuel : 1 = unisson, 3 = tierce, 8 = octave.
    pub fn numero(&self) -> i32 {
        self.ascendant().degres + 1
    }

    /// Qualité (de l'intervalle ascendant).
    pub fn qualite(&self) -> Qualite {
        let a = self.ascendant();
        let simple = a.degres.rem_euclid(7);
        let octaves = a.degres.div_euclid(7);
        let reference = DEMI_TONS_LETTRE[simple as usize] + 12 * octaves;
        let ecart = a.demi_tons - reference;
        if juste(simple) {
            match ecart {
                0 => Qualite::Juste,
                e if e > 0 => Qualite::Augmentee(e as u8),
                e => Qualite::Diminuee((-e) as u8),
            }
        } else {
            match ecart {
                0 => Qualite::Majeure,
                -1 => Qualite::Mineure,
                e if e > 0 => Qualite::Augmentee(e as u8),
                e => Qualite::Diminuee((-e - 1) as u8),
            }
        }
    }

    /// Renversement dans l'octave : tierce majeure → sixte mineure.
    pub fn renverse(&self) -> Self {
        let a = self.ascendant();
        let simple = Intervalle { degres: a.degres.rem_euclid(7), demi_tons: a.demi_tons - 12 * a.degres.div_euclid(7) };
        if simple.degres == 0 && simple.demi_tons == 0 {
            return Intervalle::OCTAVE;
        }
        Intervalle { degres: 7 - simple.degres, demi_tons: 12 - simple.demi_tons }
    }

    /// Réduit à l'octave (neuvième → seconde).
    pub fn simple(&self) -> Self {
        let a = self.ascendant();
        let o = a.degres.div_euclid(7);
        let s = Intervalle { degres: a.degres - 7 * o, demi_tons: a.demi_tons - 12 * o };
        if self.descendant() { s.oppose() } else { s }
    }

    pub fn compose(&self) -> bool {
        self.ascendant().degres > 7
    }

    /// Consonance : « parfaite » (unisson, quinte, octave), « imparfaite »
    /// (tierces, sixtes), « mixte » (quarte juste), « dissonante ».
    pub fn consonance(&self) -> &'static str {
        let s = self.simple().ascendant();
        match (s.degres, s.demi_tons) {
            (0, 0) | (4, 7) => "parfaite",
            (2, 3) | (2, 4) | (5, 8) | (5, 9) => "imparfaite",
            (3, 5) => "mixte",
            _ => "dissonante",
        }
    }

    /// Nom long : « tierce majeure », « quinte juste descendante ».
    pub fn nom(&self) -> String {
        let a = self.ascendant();
        let deg = a.degres as usize;
        let nombre = if deg < NOMS_NOMBRE.len() {
            NOMS_NOMBRE[deg].to_string()
        } else {
            format!("{}e", deg + 1)
        };
        let feminin = !matches!(deg, 0);
        let q = match self.qualite() {
            Qualite::Juste => if deg == 0 || deg == 7 || deg == 14 { String::new() } else { "juste".into() },
            Qualite::Majeure => "majeure".into(),
            Qualite::Mineure => "mineure".into(),
            Qualite::Augmentee(1) => if feminin { "augmentée".into() } else { "augmenté".into() },
            Qualite::Diminuee(1) => if feminin { "diminuée".into() } else { "diminué".into() },
            Qualite::Augmentee(n) => format!("{}augmentée", "sur-".repeat(n as usize - 1)),
            Qualite::Diminuee(n) => format!("{}diminuée", "sous-".repeat(n as usize - 1)),
        };
        let mut s = nombre;
        if !q.is_empty() {
            s.push(' ');
            s.push_str(&q);
        }
        if self.descendant() {
            s.push_str(if feminin { " descendante" } else { " descendant" });
        }
        s
    }

    /// Nom abrégé : « 3M », « 5J », « 4A », « 5d », « -3m ».
    pub fn abrege(&self) -> String {
        let q = match self.qualite() {
            Qualite::Juste => "J".to_string(),
            Qualite::Majeure => "M".into(),
            Qualite::Mineure => "m".into(),
            Qualite::Augmentee(n) => "A".repeat(n as usize),
            Qualite::Diminuee(n) => "d".repeat(n as usize),
        };
        format!("{}{}{}", if self.descendant() { "-" } else { "" }, self.numero(), q)
    }

    /// Abréviation anglaise : « M3 », « P5 », « A4 », « d5 ».
    pub fn abrege_anglais(&self) -> String {
        let q = match self.qualite() {
            Qualite::Juste => "P".to_string(),
            Qualite::Majeure => "M".into(),
            Qualite::Mineure => "m".into(),
            Qualite::Augmentee(n) => "A".repeat(n as usize),
            Qualite::Diminuee(n) => "d".repeat(n as usize),
        };
        format!("{}{}{}", if self.descendant() { "-" } else { "" }, q, self.numero())
    }

    /// Note obtenue en partant de `h` : bonne épellation (do + tierce
    /// majeure = mi ; do + quarte augmentée = fa#).
    pub fn appliquer(&self, h: &Hauteur) -> Hauteur {
        let base = h.placee();
        let rang = base.rang() + self.degres;
        let lettre = rang.rem_euclid(7) as u8;
        let octave = rang.div_euclid(7);
        let naturel = 12 * (octave + 1) + DEMI_TONS_LETTRE[lettre as usize];
        let cible = base.midi() + self.demi_tons;
        let mut r = Hauteur::new(lettre, (cible - naturel).clamp(-3, 3) as i8, Some(octave));
        r.cents = h.cents;
        if h.octave.is_none() {
            r.octave = None;
        }
        r
    }
}

impl fmt::Display for Intervalle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.nom())
    }
}

/// Construit un intervalle d'un numéro (1 = unisson) et d'une qualité.
pub fn construire(numero: i32, qualite: Qualite) -> Option<Intervalle> {
    if numero < 1 {
        return None;
    }
    let deg = numero - 1;
    let simple = deg.rem_euclid(7);
    let base = DEMI_TONS_LETTRE[simple as usize] + 12 * deg.div_euclid(7);
    let st = if juste(simple) {
        match qualite {
            Qualite::Juste => base,
            Qualite::Augmentee(n) => base + n as i32,
            Qualite::Diminuee(n) => base - n as i32,
            _ => return None,
        }
    } else {
        match qualite {
            Qualite::Majeure => base,
            Qualite::Mineure => base - 1,
            Qualite::Augmentee(n) => base + n as i32,
            Qualite::Diminuee(n) => base - 1 - n as i32,
            Qualite::Juste => return None,
        }
    };
    Some(Intervalle { degres: deg, demi_tons: st })
}

fn numero_de_mot(mot: &str) -> Option<i32> {
    Some(match mot {
        "unisson" | "prime" => 1,
        "seconde" | "2nde" | "2de" => 2,
        "tierce" => 3,
        "quarte" => 4,
        "quinte" => 5,
        "sixte" => 6,
        "septieme" => 7,
        "octave" => 8,
        "neuvieme" => 9,
        "dixieme" => 10,
        "onzieme" => 11,
        "douzieme" => 12,
        "treizieme" => 13,
        "quatorzieme" => 14,
        "quinzieme" | "double_octave" => 15,
        _ => return None,
    })
}

/// Lit un intervalle : « 3M », « 5J », « 4A », « 5d », « -3m », « M3 »,
/// « P5 », « tierce majeure », « quinte », « octave », « triton », « ton »,
/// « demi-ton », « quarte augmentée descendante ».
pub fn lire(texte: &str) -> Option<Intervalle> {
    let t = texte.trim();
    if t.is_empty() {
        return None;
    }
    let (signe, corps) = match t.strip_prefix('-') {
        Some(r) => (-1, r.trim()),
        None => (1, t.strip_prefix('+').unwrap_or(t).trim()),
    };
    let r = lire_abrege(corps).or_else(|| lire_mots(corps))?;
    Some(if signe < 0 { r.oppose() } else { r })
}

fn qualite_lettres(q: &str) -> Option<Qualite> {
    Some(match q {
        "J" | "j" | "P" | "p" | "juste" | "just" | "perfect" => Qualite::Juste,
        "M" | "maj" | "Maj" | "majeure" | "majeur" => Qualite::Majeure,
        "m" | "min" | "mineure" | "mineur" => Qualite::Mineure,
        "A" | "aug" | "+" | "augmentee" | "augmente" => Qualite::Augmentee(1),
        "AA" | "++" => Qualite::Augmentee(2),
        "d" | "dim" | "°" | "diminuee" | "diminue" => Qualite::Diminuee(1),
        "dd" => Qualite::Diminuee(2),
        _ => return None,
    })
}

fn lire_abrege(t: &str) -> Option<Intervalle> {
    // « 3M » : chiffres puis qualité ; « M3 » : qualité puis chiffres.
    let n_chiffres = t.find(|c: char| !c.is_ascii_digit()).unwrap_or(t.len());
    if n_chiffres > 0 {
        let numero: i32 = t[..n_chiffres].parse().ok()?;
        let q = &t[n_chiffres..];
        let qualite = if q.is_empty() {
            // « 5 » seul : juste ou majeure.
            if juste((numero - 1).rem_euclid(7)) { Qualite::Juste } else { Qualite::Majeure }
        } else {
            qualite_lettres(q)?
        };
        return construire(numero, qualite);
    }
    let debut = t.find(|c: char| c.is_ascii_digit())?;
    let qualite = qualite_lettres(&t[..debut])?;
    let numero: i32 = t[debut..].parse().ok()?;
    construire(numero, qualite)
}

fn lire_mots(t: &str) -> Option<Intervalle> {
    let n = crate::jeu::couleur::normaliser_nom(t);
    let mut mots: Vec<&str> = n.split('_').filter(|m| !m.is_empty()).collect();
    let mut descendant = false;
    if mots.last().is_some_and(|m| matches!(*m, "descendante" | "descendant" | "desc")) {
        descendant = true;
        mots.pop();
    }
    if mots.last().is_some_and(|m| matches!(*m, "ascendante" | "ascendant")) {
        mots.pop();
    }
    let r = match mots.as_slice() {
        ["triton"] => construire(4, Qualite::Augmentee(1)),
        ["ton"] => construire(2, Qualite::Majeure),
        ["demi", "ton"] | ["demiton"] | ["demi", "ton", "diatonique"] => construire(2, Qualite::Mineure),
        ["demi", "ton", "chromatique"] => construire(1, Qualite::Augmentee(1)),
        [mot] => {
            let num = numero_de_mot(mot)?;
            construire(num, if juste((num - 1).rem_euclid(7)) { Qualite::Juste } else { Qualite::Majeure })
        }
        [mot, q] => {
            let num = numero_de_mot(mot)?;
            let q = match *q {
                "sur_augmentee" => Qualite::Augmentee(2),
                "sous_diminuee" => Qualite::Diminuee(2),
                autre => qualite_lettres(autre)?,
            };
            construire(num, q)
        }
        [mot, "sur", "augmentee"] => construire(numero_de_mot(mot)?, Qualite::Augmentee(2)),
        [mot, "sous", "diminuee"] => construire(numero_de_mot(mot)?, Qualite::Diminuee(2)),
        [mot, "doublement", "augmentee"] => construire(numero_de_mot(mot)?, Qualite::Augmentee(2)),
        [mot, "doublement", "diminuee"] => construire(numero_de_mot(mot)?, Qualite::Diminuee(2)),
        _ => None,
    }?;
    Some(if descendant { r.oppose() } else { r })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::musique::hauteur;

    fn n(s: &str) -> Hauteur {
        hauteur::lire(s).unwrap()
    }

    #[test]
    fn noms_et_lecture() {
        assert_eq!(lire("3M").unwrap().nom(), "tierce majeure");
        assert_eq!(lire("M3").unwrap(), lire("3M").unwrap());
        assert_eq!(lire("P5").unwrap().nom(), "quinte juste");
        assert_eq!(lire("quinte").unwrap().abrege(), "5J");
        assert_eq!(lire("triton").unwrap().nom(), "quarte augmentée");
        assert_eq!(lire("5d").unwrap().demi_tons, 6);
        assert_eq!(lire("octave").unwrap().nom(), "octave");
        assert_eq!(lire("-3m").unwrap().nom(), "tierce mineure descendante");
        assert_eq!(lire("tierce mineure descendante").unwrap(), lire("-3m").unwrap());
        assert_eq!(lire("9m").unwrap().demi_tons, 13);
        assert_eq!(lire("1A").unwrap().nom(), "unisson augmenté");
        assert_eq!(lire("7d").unwrap().demi_tons, 9);
        assert_eq!(lire("demi-ton").unwrap().abrege(), "2m");
        assert_eq!(lire("quarte augmentée").unwrap().abrege_anglais(), "A4");
        assert!(lire("3J").is_none());
        assert!(lire("5m").is_none());
    }

    #[test]
    fn entre_notes() {
        assert_eq!(Intervalle::entre(&n("do3"), &n("mi3")).nom(), "tierce majeure");
        assert_eq!(Intervalle::entre(&n("do3"), &n("fa#3")).nom(), "quarte augmentée");
        assert_eq!(Intervalle::entre(&n("do3"), &n("solb3")).nom(), "quinte diminuée");
        assert_eq!(Intervalle::entre(&n("mi3"), &n("do3")).nom(), "tierce majeure descendante");
        assert_eq!(Intervalle::entre(&n("do3"), &n("ré4")).nom(), "neuvième majeure");
        assert_eq!(Intervalle::entre(&n("si"), &n("ré")).nom(), "tierce mineure");
        assert_eq!(Intervalle::entre(&n("do"), &n("do#")).nom(), "unisson augmenté");
    }

    #[test]
    fn application() {
        assert_eq!(lire("3M").unwrap().appliquer(&n("do3")).nom(false), "mi3");
        assert_eq!(lire("3M").unwrap().appliquer(&n("ré3")).nom(false), "fa#3");
        assert_eq!(lire("3m").unwrap().appliquer(&n("si3")).nom(false), "ré4");
        assert_eq!(lire("-5J").unwrap().appliquer(&n("do3")).nom(false), "fa2");
        assert_eq!(lire("4A").unwrap().appliquer(&n("sib")).nom(false), "mi");
        assert_eq!(lire("2m").unwrap().appliquer(&n("mi")).nom(false), "fa");
    }

    #[test]
    fn renversement_et_consonance() {
        assert_eq!(lire("3M").unwrap().renverse().nom(), "sixte mineure");
        assert_eq!(lire("4A").unwrap().renverse().nom(), "quinte diminuée");
        assert_eq!(lire("5J").unwrap().consonance(), "parfaite");
        assert_eq!(lire("2m").unwrap().consonance(), "dissonante");
        assert_eq!(lire("10M").unwrap().simple().nom(), "tierce majeure");
    }
}
