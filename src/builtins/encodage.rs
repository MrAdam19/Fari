//! Encodages des textes : `lire(chemin, enc)`, `ecrire(chemin, texte, enc)`,
//! `ajouter_fichier(chemin, texte, enc)`, `octets(texte, enc)`,
//! `octets_vers_texte(o, enc)`.
//!
//! UTF-8 (par défaut), latin-1 (ISO-8859-1), Windows-1252 (latin-1 avec
//! `€`, `œ`, `’`, `…` de 0x80 à 0x9F, comme le lisent les navigateurs) et
//! UTF-16 (petit ou gros boutiste ; sans précision, la marque d'ordre des
//! octets décide, petit boutiste à défaut).

use crate::error::{FariError, FariResult};
use crate::value::Value;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Encodage {
    Utf8,
    Latin1,
    Windows1252,
    /// UTF-16 avec marque d'ordre des octets (BOM).
    Utf16,
    Utf16Le,
    Utf16Be,
}

pub const NOMS: &str = "\"utf-8\", \"latin-1\", \"windows-1252\", \"utf-16\", \"utf-16le\" ou \"utf-16be\"";

impl Encodage {
    pub fn nom(self) -> &'static str {
        match self {
            Encodage::Utf8 => "utf-8",
            Encodage::Latin1 => "latin-1",
            Encodage::Windows1252 => "windows-1252",
            Encodage::Utf16 => "utf-16",
            Encodage::Utf16Le => "utf-16le",
            Encodage::Utf16Be => "utf-16be",
        }
    }
}

/// Encodage nommé par l'argument `v` (UTF-8 s'il est absent ou `nul`).
pub fn encodage(v: Option<&Value>, nom: &str, line: usize) -> FariResult<Encodage> {
    let s = match v {
        None | Some(Value::Null) => return Ok(Encodage::Utf8),
        Some(Value::Str(s)) => s,
        Some(v) => return Err(FariError::at(format!("{nom} : l'encodage est un texte ({NOMS}), pas {}.", v.type_name()), line)),
    };
    let n: String = s.to_lowercase().chars().filter(|c| !matches!(c, '-' | '_' | ' ')).collect();
    Ok(match n.as_str() {
        "utf8" => Encodage::Utf8,
        "latin1" | "iso88591" | "l1" => Encodage::Latin1,
        "windows1252" | "cp1252" | "ansi" => Encodage::Windows1252,
        "utf16" => Encodage::Utf16,
        "utf16le" => Encodage::Utf16Le,
        "utf16be" => Encodage::Utf16Be,
        _ => return Err(FariError::at(format!("{nom} : encodage « {s} » inconnu ({NOMS})."), line)),
    })
}

/// Caractères de Windows-1252 de 0x80 à 0x9F. Les cinq octets sans
/// caractère (0x81, 0x8D, 0x8F, 0x90, 0x9D) donnent le caractère de contrôle
/// de même code, comme dans la norme WHATWG suivie par les navigateurs.
const CP1252: [char; 32] = [
    '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8D}', 'Ž', '\u{8F}',
    '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9D}', 'ž', 'Ÿ',
];

/// Texte → octets ; `Err(c)` pour le premier caractère que l'encodage ne
/// sait pas écrire.
pub fn encoder(s: &str, enc: Encodage) -> Result<Vec<u8>, char> {
    match enc {
        Encodage::Utf8 => Ok(s.as_bytes().to_vec()),
        Encodage::Latin1 => s.chars().map(|c| u8::try_from(c as u32).map_err(|_| c)).collect(),
        Encodage::Windows1252 => s.chars().map(|c| match c as u32 {
            0..=0x7F | 0xA0..=0xFF => Ok(c as u8),
            _ => CP1252.iter().position(|&x| x == c).map(|i| 0x80 + i as u8).ok_or(c),
        }).collect(),
        Encodage::Utf16 | Encodage::Utf16Le => {
            let mut o = if enc == Encodage::Utf16 { vec![0xFF, 0xFE] } else { Vec::new() };
            o.extend(s.encode_utf16().flat_map(u16::to_le_bytes));
            Ok(o)
        }
        Encodage::Utf16Be => Ok(s.encode_utf16().flat_map(u16::to_be_bytes).collect()),
    }
}

/// Octets → texte. `strict` : `Err(position)` (à partir de 1) du premier
/// octet qui n'a pas de sens dans l'encodage ; sinon il devient « � ».
/// La marque d'ordre des octets (BOM) qui ouvre un texte UTF-8 ou UTF-16
/// est retirée.
pub fn decoder(b: &[u8], enc: Encodage, strict: bool) -> Result<String, usize> {
    match enc {
        Encodage::Utf8 => {
            let sans_bom = b.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(b);
            let decale = b.len() - sans_bom.len();
            let b = sans_bom;
            match std::str::from_utf8(b) {
                Ok(s) => Ok(s.to_string()),
                Err(e) if strict => Err(decale + e.valid_up_to() + 1),
                Err(_) => Ok(String::from_utf8_lossy(b).into_owned()),
            }
        }
        Encodage::Latin1 => Ok(b.iter().map(|&o| o as char).collect()),
        Encodage::Windows1252 => Ok(b.iter().map(|&o| match o {
            0x80..=0x9F => CP1252[(o - 0x80) as usize],
            _ => o as char,
        }).collect()),
        Encodage::Utf16 | Encodage::Utf16Le | Encodage::Utf16Be => {
            let entier = b.len();
            let (gros, b) = match (enc, b) {
                (Encodage::Utf16, [0xFE, 0xFF, reste @ ..]) => (true, reste),
                (Encodage::Utf16 | Encodage::Utf16Le, [0xFF, 0xFE, reste @ ..]) => (false, reste),
                (Encodage::Utf16Be, [0xFE, 0xFF, reste @ ..]) => (true, reste),
                (e, b) => (e == Encodage::Utf16Be, b),
            };
            let decale = entier - b.len();
            if strict && b.len() % 2 == 1 {
                return Err(entier);
            }
            let unites = b.chunks_exact(2).map(|p| if gros { u16::from_be_bytes([p[0], p[1]]) } else { u16::from_le_bytes([p[0], p[1]]) });
            let mut s = String::with_capacity(b.len() / 2);
            // Unités de 16 bits déjà lues : position de l'octet fautif.
            let mut lues = 0;
            for c in char::decode_utf16(unites) {
                match c {
                    Ok(c) => {
                        s.push(c);
                        lues += c.len_utf16();
                    }
                    Err(_) if strict => return Err(decale + 2 * lues + 1),
                    Err(_) => {
                        s.push('\u{FFFD}');
                        lues += 1;
                    }
                }
            }
            if b.len() % 2 == 1 { s.push('\u{FFFD}'); }
            Ok(s)
        }
    }
}

/// Erreur de `encoder` : le caractère qui n'existe pas dans l'encodage.
pub fn erreur_caractere(nom: &str, c: char, enc: Encodage, line: usize) -> FariError {
    FariError::at(format!("{nom} : « {c} » (U+{:04X}) n'existe pas en {}.", c as u32, enc.nom()), line)
        .with_hint("\"utf-8\" sait écrire tous les caractères.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aller_retour() {
        let s = "Œuvre d’été : 12 € … “ok”";
        for enc in [Encodage::Utf8, Encodage::Windows1252, Encodage::Utf16, Encodage::Utf16Le, Encodage::Utf16Be] {
            let o = encoder(s, enc).unwrap();
            assert_eq!(decoder(&o, enc, true).unwrap(), s, "{enc:?}");
        }
        assert_eq!(encoder("€", Encodage::Latin1), Err('€'));
        assert_eq!(encoder("€", Encodage::Windows1252).unwrap(), [0x80]);
        assert_eq!(encoder("😀", Encodage::Windows1252), Err('😀'));
    }

    #[test]
    fn marques_d_ordre() {
        assert_eq!(decoder(&[0xEF, 0xBB, 0xBF, b'a'], Encodage::Utf8, true).unwrap(), "a");
        assert_eq!(decoder(&[0xFE, 0xFF, 0, b'a'], Encodage::Utf16, true).unwrap(), "a");
        assert_eq!(decoder(&[0xFF, 0xFE, b'a', 0], Encodage::Utf16, true).unwrap(), "a");
        assert_eq!(decoder(&[b'a', 0], Encodage::Utf16, true).unwrap(), "a");
        assert_eq!(encoder("a", Encodage::Utf16).unwrap(), [0xFF, 0xFE, b'a', 0]);
    }

    #[test]
    fn octets_invalides() {
        assert_eq!(decoder(&[b'a', 0xE9, b'b'], Encodage::Utf8, true), Err(2));
        assert_eq!(decoder(&[b'a', 0xE9, b'b'], Encodage::Utf8, false).unwrap(), "a�b");
        assert_eq!(decoder(&[b'a', 0xE9], Encodage::Latin1, true).unwrap(), "aé");
        assert_eq!(decoder(&[0x00, 0xD8, b'a', 0], Encodage::Utf16Le, true), Err(1));
        assert_eq!(decoder(&[b'a', 0, 1], Encodage::Utf16Le, false).unwrap(), "a�");
    }
}
