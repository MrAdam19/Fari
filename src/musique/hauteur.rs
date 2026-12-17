//! Hauteurs : notes épelées (lettre, altération, octave), numéros MIDI,
//! fréquences selon le diapason et le tempérament.
//!
//! L'octave est rangée en notation **scientifique** (do central = C4 =
//! MIDI 60). Les noms français suivent l'usage français : la3 = 440 Hz,
//! do3 = do central ; les noms anglais l'usage anglais : A4 = 440 Hz.

use std::fmt;

use super::reglages;

/// Demi-tons de chaque lettre au-dessus de do (do ré mi fa sol la si).
pub const DEMI_TONS_LETTRE: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];
pub const NOMS_FR: [&str; 7] = ["do", "ré", "mi", "fa", "sol", "la", "si"];
pub const NOMS_EN: [&str; 7] = ["C", "D", "E", "F", "G", "A", "B"];

/// Octave scientifique d'une note donnée sans octave (do3 français = C4).
pub const OCTAVE_DEFAUT: i32 = 4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hauteur {
    /// 0 = do / C … 6 = si / B.
    pub lettre: u8,
    /// Demi-tons : -2 = double bémol … +2 = double dièse.
    pub alteration: i8,
    /// Octave scientifique (C4 = do central) ; `None` : classe de hauteur.
    pub octave: Option<i32>,
    /// Écart en cents (musique microtonale, notes mesurées).
    pub cents: f64,
}

impl Hauteur {
    pub fn new(lettre: u8, alteration: i8, octave: Option<i32>) -> Self {
        Hauteur { lettre: lettre % 7, alteration, octave, cents: 0.0 }
    }

    /// Numéro MIDI (60 = do central), octave par défaut si absente.
    pub fn midi(&self) -> i32 {
        12 * (self.octave.unwrap_or(OCTAVE_DEFAUT) + 1) + DEMI_TONS_LETTRE[self.lettre as usize] + self.alteration as i32
    }

    /// Hauteur en demi-tons, cents compris (69.0 = la 440).
    pub fn midi_reel(&self) -> f64 {
        self.midi() as f64 + self.cents / 100.0
    }

    /// Classe de hauteur : 0 = do … 11 = si.
    pub fn classe(&self) -> i32 {
        (DEMI_TONS_LETTRE[self.lettre as usize] + self.alteration as i32).rem_euclid(12)
    }

    /// Rang diatonique absolu (lettre + 7 × octave) : sert aux intervalles.
    pub fn rang(&self) -> i32 {
        self.lettre as i32 + 7 * self.octave.unwrap_or(OCTAVE_DEFAUT)
    }

    pub fn avec_octave(mut self, octave: i32) -> Self {
        self.octave = Some(octave);
        self
    }

    pub fn sans_octave(mut self) -> Self {
        self.octave = None;
        self
    }

    /// Octave explicite (l'octave par défaut si absente).
    pub fn placee(self) -> Self {
        if self.octave.is_some() { self } else { self.avec_octave(OCTAVE_DEFAUT) }
    }

    /// Fréquence en Hz selon le diapason et le tempérament en vigueur.
    pub fn frequence(&self) -> f64 {
        reglages::frequence_midi(self.midi(), self.classe()) * 2f64.powf(self.cents / 1200.0)
    }

    /// Note la plus simple pour un numéro MIDI : dièses (do# ré# fa# sol# la#)
    /// ou bémols selon `bemols`.
    pub fn depuis_midi(midi: i32, bemols: bool) -> Self {
        let classe = midi.rem_euclid(12);
        let octave = midi.div_euclid(12) - 1;
        let (lettre, alteration) = if bemols {
            [(0, 0), (1, -1), (1, 0), (2, -1), (2, 0), (3, 0), (4, -1), (4, 0), (5, -1), (5, 0), (6, -1), (6, 0)][classe as usize]
        } else {
            [(0, 0), (0, 1), (1, 0), (1, 1), (2, 0), (3, 0), (3, 1), (4, 0), (4, 1), (5, 0), (5, 1), (6, 0)][classe as usize]
        };
        Hauteur::new(lettre, alteration, Some(octave))
    }

    /// Épellation usuelle d'un numéro MIDI : do# mib fa# sol# sib.
    pub fn depuis_midi_usuel(midi: i32) -> Self {
        let classe = midi.rem_euclid(12);
        let octave = midi.div_euclid(12) - 1;
        let (lettre, alteration) =
            [(0, 0), (0, 1), (1, 0), (2, -1), (2, 0), (3, 0), (3, 1), (4, 0), (4, 1), (5, 0), (6, -1), (6, 0)][classe as usize];
        Hauteur::new(lettre, alteration, Some(octave))
    }

    /// Note la plus proche d'une fréquence (au tempérament égal du diapason),
    /// avec l'écart en cents.
    pub fn depuis_frequence(f: f64) -> Option<Self> {
        if !(f.is_finite() && f > 0.0) {
            return None;
        }
        let m = 69.0 + 12.0 * (f / reglages::diapason()).log2();
        let proche = m.round();
        let mut h = Hauteur::depuis_midi_usuel(proche as i32);
        h.cents = ((m - proche) * 100.0 * 1000.0).round() / 1000.0;
        Some(h)
    }

    /// Même hauteur sonore (enharmonie) : do# = réb.
    pub fn enharmonique(&self, autre: &Hauteur) -> bool {
        if self.octave.is_none() || autre.octave.is_none() {
            return self.classe() == autre.classe() && (self.cents - autre.cents).abs() < 1e-9;
        }
        (self.midi_reel() - autre.midi_reel()).abs() < 1e-9
    }

    /// Nom de la lettre seule, dans la langue d'affichage.
    pub fn nom_lettre(&self, anglais: bool) -> &'static str {
        if anglais { NOMS_EN[self.lettre as usize] } else { NOMS_FR[self.lettre as usize] }
    }

    /// Nom sans octave : « do# », « sib », « F# ».
    pub fn nom_classe(&self, anglais: bool) -> String {
        format!("{}{}", self.nom_lettre(anglais), alteration_texte(self.alteration))
    }

    /// Nom complet dans la langue donnée.
    pub fn nom(&self, anglais: bool) -> String {
        let mut s = self.nom_classe(anglais);
        if let Some(o) = self.octave {
            let o = if anglais { o } else { o - 1 };
            s.push_str(&o.to_string());
        }
        if self.cents.abs() >= 0.005 {
            let c = (self.cents * 100.0).round() / 100.0;
            if c >= 0.0 { s.push('+'); }
            s.push_str(&super::fmt_nombre(c));
            s.push('c');
        }
        s
    }

    /// Nom avec majuscule (fondamentale d'un accord, tonique) : « Ré », « Sib ».
    pub fn nom_majuscule(&self, anglais: bool) -> String {
        let s = self.nom_classe(anglais);
        let mut c = s.chars();
        match c.next() {
            Some(p) => p.to_uppercase().collect::<String>() + c.as_str(),
            None => s,
        }
    }

    /// Note diatonique sans altération la plus proche en dessous ou au même
    /// rang : utile pour placer une note sur une portée.
    pub fn position_portee(&self) -> i32 {
        self.rang()
    }
}

impl fmt::Display for Hauteur {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.nom(reglages::anglais()))
    }
}

pub fn alteration_texte(a: i8) -> String {
    match a {
        0 => String::new(),
        a if a > 0 => "#".repeat(a as usize),
        a => "b".repeat((-a) as usize),
    }
}

/// Lit une note : « do », « ré#4 », « sib2 », « fa##3 », « C#5 », « Eb »,
/// « la3+20c », « ut3 », « do dièse 3 », « si bémol ». Renvoie aussi le
/// reste du texte non lu (vide si tout est lu).
pub fn lire_prefixe(texte: &str) -> Option<(Hauteur, &str)> {
    lire_prefixe_opt(texte, true)
}

/// Comme [`lire_prefixe`], sans lire d'octave ni de cents (fondamentale
/// d'un accord : « A7 » est un accord de la, pas un la7).
pub fn lire_prefixe_sans_octave(texte: &str) -> Option<(Hauteur, &str)> {
    lire_prefixe_opt(texte, false)
}

fn lire_prefixe_opt(texte: &str, avec_octave: bool) -> Option<(Hauteur, &str)> {
    let s = texte;
    let bas: String = s.chars().take(3).flat_map(char::to_lowercase).collect();
    // Noms français d'abord (« fa » n'est pas F suivi de « a »).
    let francais: [(&str, u8); 9] = [("sol", 4), ("do", 0), ("ut", 0), ("ré", 1), ("re", 1), ("mi", 2), ("fa", 3), ("la", 5), ("si", 6)];
    let mut lettre = None;
    let mut reste = s;
    let mut fr = false;
    for (nom, l) in francais {
        if bas.starts_with(nom) {
            // Longueur en octets dans le texte d'origine (« Ré » : R + é).
            let n: usize = s.chars().take(nom.chars().count()).map(char::len_utf8).sum();
            lettre = Some(l);
            reste = &s[n..];
            fr = true;
            break;
        }
    }
    if lettre.is_none() {
        let c = s.chars().next()?;
        let l = match c.to_ascii_lowercase() {
            'c' => 0, 'd' => 1, 'e' => 2, 'f' => 3, 'g' => 4, 'a' => 5, 'b' => 6,
            _ => return None,
        };
        lettre = Some(l);
        reste = &s[c.len_utf8()..];
    }
    let lettre = lettre?;
    // Altérations.
    let mut alteration: i32 = 0;
    loop {
        let r = reste.trim_start_matches(['_', ' ']);
        // Après une espace, seuls les mots (« dièse », « bémol ») et les signes
        // ♯ ♭ # comptent : « do blues » n'est pas un do bémol.
        let espace = r.len() != reste.len();
        let rb = r.to_lowercase();
        let (delta, n) = if r.starts_with("##") || r.starts_with('𝄪') {
            (2, if r.starts_with('𝄪') { '𝄪'.len_utf8() } else { 2 })
        } else if r.starts_with('#') || r.starts_with('♯') {
            (1, r.chars().next().map(char::len_utf8).unwrap_or(1))
        } else if r.starts_with('𝄫') {
            (-2, '𝄫'.len_utf8())
        } else if r.starts_with('♭') {
            (-1, '♭'.len_utf8())
        } else if rb.starts_with("double-dièse") || rb.starts_with("double_dièse") || rb.starts_with("double dièse") {
            (2, "double-dièse".len())
        } else if rb.starts_with("double-diese") || rb.starts_with("double_diese") || rb.starts_with("double diese") {
            (2, "double-diese".len())
        } else if rb.starts_with("double-bémol") || rb.starts_with("double_bémol") || rb.starts_with("double bémol") {
            (-2, "double-bémol".len())
        } else if rb.starts_with("double-bemol") || rb.starts_with("double_bemol") || rb.starts_with("double bemol") {
            (-2, "double-bemol".len())
        } else if rb.starts_with("dièse") {
            (1, "dièse".len())
        } else if rb.starts_with("diese") || rb.starts_with("sharp") {
            (1, 5)
        } else if rb.starts_with("bémol") {
            (-1, "bémol".len())
        } else if rb.starts_with("bemol") {
            (-1, 5)
        } else if rb.starts_with("flat") {
            (-1, 4)
        } else if r.starts_with('b') && !espace {
            // « b » après le nom : bémol (« sib », « Bb », « Ebm7 »).
            (-1, 1)
        } else if r.starts_with('x') && !espace && !r[1..].starts_with(|c: char| c.is_alphabetic()) {
            (2, 1)
        } else {
            break;
        };
        if r.len() < n {
            break;
        }
        alteration += delta;
        reste = &r[n..];
    }
    if alteration.abs() > 3 {
        return None;
    }
    if !avec_octave {
        return Some((Hauteur::new(lettre, alteration as i8, None), reste));
    }
    // Octave (éventuellement négative), aussi après une espace (« do dièse 3 »).
    let r = {
        let t = reste.trim_start_matches(['_', ' ']);
        if t.starts_with(|c: char| c.is_ascii_digit()) || (t.starts_with('-') && t[1..].starts_with(|c: char| c.is_ascii_digit())) { t } else { reste }
    };
    let mut fin = 0;
    let octets = r.as_bytes();
    if fin < octets.len() && octets[fin] == b'-' && octets.get(1).is_some_and(u8::is_ascii_digit) {
        fin += 1;
    }
    while fin < octets.len() && octets[fin].is_ascii_digit() {
        fin += 1;
    }
    let octave = if fin > 0 {
        let o: i32 = r[..fin].parse().ok()?;
        if !(-10..=20).contains(&o) {
            return None;
        }
        Some(if fr { o + 1 } else { o })
    } else {
        None
    };
    let mut reste = &r[fin..];
    // Cents : « +20c », « -15c », « +12.5c ».
    let mut cents = 0.0;
    if reste.starts_with(['+', '-']) {
        let signe = if reste.starts_with('-') { -1.0 } else { 1.0 };
        let corps = &reste[1..];
        let n = corps.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(corps.len());
        if n > 0 && corps[n..].starts_with(['c', '¢']) {
            if let Ok(x) = corps[..n].parse::<f64>() {
                cents = signe * x;
                let suite = &corps[n..];
                reste = &suite[suite.chars().next().map(char::len_utf8).unwrap_or(0)..];
                if reste.starts_with("ents") {
                    reste = &reste[4..];
                }
            }
        }
    }
    let mut h = Hauteur::new(lettre, alteration as i8, octave);
    h.cents = cents;
    Some((h, reste))
}

/// Lit une note entière (rien ne doit rester).
pub fn lire(texte: &str) -> Option<Hauteur> {
    let t = texte.trim();
    let (h, reste) = lire_prefixe(t)?;
    if reste.trim().is_empty() { Some(h) } else { None }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(s: &str) -> Hauteur {
        lire(s).unwrap_or_else(|| panic!("{s} illisible"))
    }

    #[test]
    fn noms_et_midi() {
        assert_eq!(n("do3").midi(), 60);
        assert_eq!(n("C4").midi(), 60);
        assert_eq!(n("la3").midi(), 69);
        assert_eq!(n("A4").midi(), 69);
        assert_eq!(n("ré#4").midi(), 75);
        assert_eq!(n("Ré#4").midi(), 75);
        assert_eq!(n("re#4").midi(), 75);
        assert_eq!(n("sib2").midi(), 58);
        assert_eq!(n("Bb3").midi(), 58);
        assert_eq!(n("fa##3").midi(), 67);
        assert_eq!(n("dox3").midi(), 62);
        assert_eq!(n("mibb3").midi(), 62);
        assert_eq!(n("ut3").midi(), 60);
        assert_eq!(n("do dièse 3").midi(), 61);
        assert_eq!(n("si bémol").midi(), 70);
        assert_eq!(n("do-1").midi(), 12);
        assert_eq!(n("C-1").midi(), 0);
        assert_eq!(n("b").lettre, 6);
        assert_eq!(n("bb").alteration, -1);
        assert_eq!(n("Eb").alteration, -1);
        assert_eq!(n("Bbb").alteration, -2);
        assert_eq!(lire_prefixe("Ebm7").map(|(h, r)| (h.alteration, r)), Some((-1, "m7")));
        assert_eq!(n("C♯4").midi(), 61);
        assert_eq!(n("la3+20c").cents, 20.0);
        assert!(lire("zz").is_none());
        assert!(lire("dom").is_none());
    }

    #[test]
    fn affichage() {
        assert_eq!(n("do#3").nom(false), "do#3");
        assert_eq!(n("do#3").nom(true), "C#4");
        assert_eq!(n("re").nom(false), "ré");
        assert_eq!(n("sib").nom_majuscule(false), "Sib");
        assert_eq!(n("la3+20c").nom(false), "la3+20c");
    }

    #[test]
    fn depuis_midi_et_frequence() {
        assert_eq!(Hauteur::depuis_midi_usuel(61).nom(false), "do#3");
        assert_eq!(Hauteur::depuis_midi_usuel(70).nom(false), "sib3");
        assert_eq!(Hauteur::depuis_midi(61, true).nom(false), "réb3");
        let h = Hauteur::depuis_frequence(440.0).unwrap();
        assert_eq!(h.nom(false), "la3");
        let h = Hauteur::depuis_frequence(445.0).unwrap();
        assert!((h.cents - 19.56).abs() < 0.01, "{}", h.cents);
    }
}
