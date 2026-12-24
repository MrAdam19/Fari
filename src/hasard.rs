//! Le hasard des programmes Fari (`aleatoire`, `melanger`, `choisir`, lois
//! de probabilité…) : le générateur commun de [`fari_commun::hasard`], un par
//! fil d'exécution. Sans `aleatoire_graine(n)`, il est semé par le hasard du
//! système ; avec, la suite est reproductible (et la même dans un programme
//! compilé). Un `fil(…)` reçoit une graine tirée du générateur de son parent.
//!
//! Mots de passe, clés et identifiants uniques n'en dépendent pas : ils
//! prennent le hasard du système.

use std::cell::Cell;

pub use fari_commun::hasard::Hasard;

thread_local! {
    static HASARD: Cell<Option<Hasard>> = const { Cell::new(None) };
}

/// `aleatoire_graine(n)` : la suite des tirages de ce fil repart de `n`.
pub fn semer(graine: u64) {
    HASARD.with(|h| h.set(Some(Hasard::depuis_graine(graine))));
}

/// Applique `f` au générateur de ce fil (semé par le système au premier
/// tirage).
pub fn avec<R>(f: impl FnOnce(&mut Hasard) -> R) -> R {
    HASARD.with(|cellule| {
        let mut h = cellule.get().unwrap_or_else(|| Hasard::depuis_graine(rand::random::<u64>()));
        let r = f(&mut h);
        cellule.set(Some(h));
        r
    })
}

/// Réel dans `[0, 1[`.
pub fn reel() -> f64 {
    avec(|h| h.reel())
}

/// Réel dans `]0, 1]` (pour un logarithme).
pub fn reel_non_nul() -> f64 {
    avec(|h| h.reel_non_nul())
}
