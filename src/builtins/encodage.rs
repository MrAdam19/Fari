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

pub use fari_commun::encodage::{decoder, encoder, Encodage, NOMS};

/// Encodage nommé par l'argument `v` (UTF-8 s'il est absent ou `nul`).
pub fn encodage(v: Option<&Value>, nom: &str, line: usize) -> FariResult<Encodage> {
    match v {
        None | Some(Value::Null) => Ok(Encodage::Utf8),
        Some(Value::Str(s)) => fari_commun::encodage::par_nom(s)
            .ok_or_else(|| FariError::at(format!("{nom} : encodage « {s} » inconnu ({NOMS})."), line)),
        Some(v) => Err(FariError::at(format!("{nom} : l'encodage est un texte ({NOMS}), pas {}.", v.type_name()), line)),
    }
}

/// Erreur de `encoder` : le caractère qui n'existe pas dans l'encodage.
pub fn erreur_caractere(nom: &str, c: char, enc: Encodage, line: usize) -> FariError {
    FariError::at(format!("{nom} : « {c} » (U+{:04X}) n'existe pas en {}.", c as u32, enc.nom()), line)
        .with_hint("\"utf-8\" sait écrire tous les caractères.")
}
