//! Médecine : biostatistique, épidémiologie, physiologie.
//!
//! Outil de calcul et d'apprentissage, pas de soin : les fonctions rendent
//! des nombres, jamais un avis (ni « normal », ni catégorie, ni conseil).
//! Une donnée impossible est une erreur ; une mesure qui n'existe pas à
//! cause d'une case à zéro vaut `nul`, avec la raison ; aucune correction
//! n'est ajoutée en silence. Formules, sources et limites : `MEDECINE.md`
//! et ses trois pages, une par thème.

pub mod api;
mod biostatistique;
pub mod calculs;
mod cellule;
mod circulation;
mod comparaisons;
mod comparer;
pub mod durees;
mod epidemiologie;
mod etudes;
mod fiabilite;
mod figures;
pub(crate) mod groupes;
mod juges;
mod lecture;
mod liens;
pub mod mesures;
pub mod mortalite;
pub mod modeles;
mod multiples;
mod physiologie;
mod populations;
pub mod puissance;
mod rein;
mod respiration;
pub mod strates;
mod survie;
mod synthese;
pub mod taux;
