//! Lecture des valeurs dynamiques, affichage, vérité.

use std::cell::RefCell;
use std::collections::HashSet;

use fari_abi::{etiquette, Valeur};
use num_bigint::BigInt;
use num_traits::ToPrimitive;

use crate::objets::{self, ObjDict, ObjFonction, ObjListe};

/// Vue d'une valeur (empruntée).
#[derive(Clone, Copy, Debug)]
pub enum V<'a> {
    Nul,
    Bool(bool),
    Entier(i64),
    Reel(f64),
    Texte(&'a str),
    Grand(&'a BigInt),
    Liste(&'a ObjListe),
    Dict(&'a ObjDict),
    Fonction(&'a ObjFonction),
}

/// # Safety
/// `v` doit être une valeur valide, vivante pendant `'a`.
pub unsafe fn vue<'a>(v: Valeur) -> V<'a> {
    match v.etiquette {
        etiquette::BOOL => V::Bool(v.charge != 0),
        etiquette::ENTIER => V::Entier(v.charge as i64),
        etiquette::REEL => V::Reel(f64::from_bits(v.charge)),
        etiquette::TEXTE => V::Texte(objets::lire_texte(v.charge)),
        etiquette::GRAND => V::Grand(objets::lire_grand(v.charge)),
        etiquette::LISTE => V::Liste(objets::lire_liste(v.charge)),
        etiquette::DICT => V::Dict(objets::lire_dict(v.charge)),
        etiquette::FONCTION => V::Fonction(objets::lire_fonction(v.charge)),
        _ => V::Nul,
    }
}

pub const NUL: Valeur = Valeur { etiquette: etiquette::NUL, charge: 0 };

pub fn booleen(b: bool) -> Valeur {
    Valeur { etiquette: etiquette::BOOL, charge: b as u64 }
}

pub fn entier(n: i64) -> Valeur {
    Valeur { etiquette: etiquette::ENTIER, charge: n as u64 }
}

pub fn reel(x: f64) -> Valeur {
    Valeur { etiquette: etiquette::REEL, charge: x.to_bits() }
}

impl V<'_> {
    /// Nom du type, comme `type()` dans l'interpréteur.
    pub fn type_nom(&self) -> &'static str {
        match self {
            V::Nul => "noient",
            V::Bool(_) => "bool",
            V::Entier(_) | V::Grand(_) => "entier",
            V::Reel(_) => "reel",
            V::Texte(_) => "texte",
            V::Liste(_) => "liste",
            V::Dict(_) => "dict",
            V::Fonction(_) => "savir",
        }
    }

    /// Texte affiché (`Value::to_display`).
    pub fn afficher(&self) -> String {
        match self {
            V::Nul => "nul".to_string(),
            V::Bool(true) => "vrai".to_string(),
            V::Bool(false) => "faux".to_string(),
            V::Entier(n) => n.to_string(),
            V::Reel(f) => afficher_reel(*f),
            V::Texte(s) => s.to_string(),
            V::Grand(n) => n.to_string(),
            V::Liste(l) => afficher_liste(l),
            V::Dict(d) => afficher_dict(d),
            V::Fonction(_) => "<savir>".to_string(),
        }
    }

    /// Texte d'un élément de liste (`Value::to_repr`) : un texte entre
    /// guillemets.
    pub fn repr(&self) -> String {
        match self {
            V::Texte(s) => format!("\"{}\"", s.replace('"', "\\\"")),
            _ => self.afficher(),
        }
    }

    /// `Value::to_int` : réel tronqué, texte lu, booléen 0 ou 1.
    pub fn en_entier(&self) -> Option<i64> {
        match self {
            V::Entier(n) => Some(*n),
            V::Reel(f) => Some(*f as i64),
            V::Texte(s) => s.trim().parse::<i64>().ok().or_else(|| s.trim().parse::<f64>().ok().map(|f| f as i64)),
            V::Bool(b) => Some(*b as i64),
            V::Grand(n) => n.to_i64(),
            V::Nul | V::Liste(_) | V::Dict(_) | V::Fonction(_) => None,
        }
    }

    /// Valeur de vérité (`Value::is_truthy`).
    pub fn vrai(&self) -> bool {
        match self {
            V::Nul => false,
            V::Bool(b) => *b,
            V::Entier(n) => *n != 0,
            V::Reel(f) => *f != 0.0,
            V::Texte(s) => !s.is_empty(),
            V::Grand(_) => true,
            V::Liste(l) => unsafe { !l.elements().is_empty() },
            V::Dict(d) => unsafe { !d.entrees().is_empty() },
            V::Fonction(_) => true,
        }
    }

    /// `Value::to_number`.
    pub fn en_nombre(&self) -> Option<f64> {
        match self {
            V::Entier(n) => Some(*n as f64),
            V::Reel(f) => Some(*f),
            V::Texte(s) => s.trim().parse::<f64>().ok(),
            V::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
            V::Grand(n) => Some(grand_vers_reel(n)),
            V::Nul | V::Liste(_) | V::Dict(_) | V::Fonction(_) => None,
        }
    }
}

thread_local! {
    /// Listes et dictionnaires dont l'affichage est en cours (de l'extérieur
    /// vers l'intérieur).
    /// Un ensemble : une liste imbriquée très profondément s'affiche en un
    /// temps proportionnel à sa taille.
    static AFFICHAGES: RefCell<HashSet<usize>> = RefCell::new(HashSet::new());
}

/// Affiche un conteneur d'adresse `id` ; déjà en cours d'affichage plus
/// haut (il se contient lui-même) : `cycle`, comme dans l'interpréteur.
fn afficher_conteneur(id: usize, cycle: &str, afficher: impl FnOnce() -> String) -> String {
    if !AFFICHAGES.with(|a| a.borrow_mut().insert(id)) {
        return cycle.to_string();
    }
    struct Garde(usize);
    impl Drop for Garde {
        fn drop(&mut self) {
            AFFICHAGES.with(|a| a.borrow_mut().remove(&self.0));
        }
    }
    let _garde = Garde(id);
    afficher()
}

/// `[1, "a", [2]]` ; `[...]` à l'intérieur d'elle-même.
fn afficher_liste(l: &ObjListe) -> String {
    afficher_conteneur(l.adresse(), "[...]", || {
        // SAFETY : afficher ne modifie aucune liste.
        let elements = unsafe { l.elements() };
        let textes: Vec<String> = elements.iter().map(|e| unsafe { vue(*e) }.repr()).collect();
        format!("[{}]", textes.join(", "))
    })
}

/// `{a: 1, b: "x"}` (clés telles quelles, valeurs comme dans une liste) ;
/// `{...}` à l'intérieur de lui-même.
fn afficher_dict(d: &ObjDict) -> String {
    afficher_conteneur(d.adresse(), "{...}", || {
        // SAFETY : afficher ne modifie aucun dictionnaire.
        let entrees = unsafe { d.entrees() };
        let textes: Vec<String> = entrees.iter().map(|(k, v)| format!("{k}: {}", unsafe { vue(*v) }.repr())).collect();
        format!("{{{}}}", textes.join(", "))
    })
}

/// `nombre::grand_vers_f64`.
pub fn grand_vers_reel(n: &BigInt) -> f64 {
    n.to_f64().unwrap_or(if n.sign() == num_bigint::Sign::Minus { f64::NEG_INFINITY } else { f64::INFINITY })
}

/// Affichage d'un réel, identique à l'interpréteur (`Value::to_display`).
pub fn afficher_reel(f: f64) -> String {
    if f.is_infinite() {
        return if f > 0.0 { "∞".to_string() } else { "-∞".to_string() };
    }
    if !f.is_finite() {
        return format!("{}", f);
    }
    if f.fract() == 0.0 {
        return format!("{:.1}", f);
    }
    let s = format!("{:.10}", f);
    let s = s.trim_end_matches('0');
    let s = s.trim_end_matches('.');
    let court = format!("{}", f);
    let s = if !court.contains(['e', 'E']) && court.len() < s.len() { court.as_str() } else { s };
    if s.is_empty() || s == "-" || s == "-0" {
        "0.0".to_string()
    } else if s.contains('.') {
        s.to_string()
    } else {
        format!("{s}.0")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reels() {
        for (x, t) in [
            (2.0, "2.0"), (3.5, "3.5"), (0.1 + 0.2, "0.3"), (1.0 / 3.0, "0.3333333333"),
            (-0.5, "-0.5"), (1e20, "100000000000000000000.0"), (f64::INFINITY, "∞"),
            (f64::NEG_INFINITY, "-∞"), (f64::NAN, "NaN"), (2461222.9166666665, "2461222.9166666665"),
            (1e-12, "0.0"), (-1e-12, "0.0"), (2.99999999999, "3.0"),
        ] {
            assert_eq!(afficher_reel(x), t, "{x:?}");
        }
    }
}
