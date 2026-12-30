//! Manettes ailleurs que sous Linux : aucune n'est lue. `manettes()` est
//! vide, `manette_diagnostic()` dit pourquoi, et un jeu qui accepte clavier
//! ou manette continue au clavier.

use std::time::Instant;

use super::{Etat, Manette};

pub(super) fn examiner(e: &mut Etat) {
    e.dernier_examen = Some(Instant::now());
    e.refus.get_or_insert_with(|| format!("manettes : {}", crate::error::pas_disponible()));
}

/// Une manette simulée n'a rien à lire et n'est jamais débranchée.
pub(super) fn lire(_: &mut Manette) -> bool {
    true
}

pub(super) fn vibrer(_: &mut Manette, _fort: f32, _faible: f32, _duree: f32) -> bool {
    false
}
