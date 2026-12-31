//! Médecine : biostatistique, épidémiologie, physiologie, physique de
//! l'imagerie, génétique des familles.
//!
//! Outil de calcul et d'apprentissage, pas de soin : les fonctions rendent
//! des nombres, jamais un avis (ni « normal », ni catégorie, ni conseil).
//! Une donnée impossible est une erreur ; une mesure qui n'existe pas à
//! cause d'une case à zéro vaut `nul`, avec la raison ; aucune correction
//! n'est ajoutée en silence. Formules, sources et limites : `MEDECINE.md`
//! et ses cinq pages, une par thème.

pub mod api;
mod biostatistique;
pub mod calculs;
mod cellule;
mod circulation;
mod comparaisons;
mod comparer;
mod concurrents;
pub mod durees;
mod entonnoir;
mod epidemiologie;
mod etudes;
mod familles;
mod fiabilite;
mod figures;
pub(crate) mod groupes;
mod irm;
mod juges;
mod lecture;
mod liaison;
mod liens;
pub mod mesures;
pub mod mortalite;
pub mod modeles;
mod multiples;
mod muscle;
mod oeil;
mod physiologie;
mod populations;
mod publication;
pub mod puissance;
mod rayons;
mod regression;
mod regressions;
mod rein;
mod respiration;
mod risques;
mod standards;
pub mod strates;
mod survie;
mod synthese;
pub mod taux;
mod ultrasons;
mod vaisseaux;
