//! Contrôle des marques, réservé aux tests (`FARI_CONTROLE_MARQUES`) : une
//! liste marquée ou un dictionnaire marqué (créés par une expression, en attente du type de sa place,
//! voir `fari_commun::types_liste::CODE_MARQUE`) ne doit jamais rester
//! accessible par une variable une fois l'instruction finie. Le code
//! compilé en mode contrôle appelle [`controler`] après chaque instruction
//! et au début de chaque `si damno`.

use std::collections::HashSet;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::OnceLock;

use fari_abi::Valeur;

use crate::valeur::{vue, V};

/// `FARI_CONTROLE_MARQUES=oubli` : les marques ne sont jamais effacées,
/// pour éprouver le contrôle lui-même.
pub fn oubli() -> bool {
    static OUBLI: OnceLock<bool> = OnceLock::new();
    *OUBLI.get_or_init(|| std::env::var("FARI_CONTROLE_MARQUES").as_deref() == Ok("oubli"))
}

/// Nombre de variables globales du programme (pour les parcourir).
pub static NB_GLOBALES: AtomicUsize = AtomicUsize::new(0);

/// Première valeur (parmi `racines`, puis les variables globales `globales`)
/// d'où l'on atteint un conteneur marqué : son numéro (les globales après les
/// racines).
///
/// # Safety
/// Des valeurs valides ; `globales` : le tableau des variables globales
/// (ou nul).
pub unsafe fn valeur_marquee(racines: &[Valeur], globales: *const Valeur) -> Option<usize> {
    let nb = if globales.is_null() { 0 } else { NB_GLOBALES.load(Ordering::Relaxed) };
    let globales: &[Valeur] = if nb == 0 { &[] } else { std::slice::from_raw_parts(globales, nb) };
    let mut vus = HashSet::new();
    for (i, v) in racines.iter().chain(globales).enumerate() {
        let mut pile = vec![*v];
        while let Some(v) = pile.pop() {
            match vue(v) {
                V::Liste(l) => {
                    if vus.insert(l.adresse()) {
                        if l.marquee() {
                            return Some(i);
                        }
                        pile.extend(l.elements().iter().copied());
                    }
                }
                V::Dict(d) => {
                    if vus.insert(d.adresse()) {
                        if d.marque() {
                            return Some(i);
                        }
                        pile.extend(d.entrees().values().copied());
                    }
                }
                V::Fonction(f) if vus.insert(f.adresse()) => {
                    pile.extend(f.captures.iter().copied());
                }
                _ => {}
            }
        }
    }
    None
}
