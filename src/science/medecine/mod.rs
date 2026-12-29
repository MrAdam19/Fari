//! Médecine : physiologie (pression moyenne, débit cardiaque, potentiel de
//! membrane, indice de masse corporelle) et épidémiologie (performance d'un
//! test, valeurs prédictives, prévalence, incidence, comparaison de risques).
//!
//! Outil de calcul et d'apprentissage, pas de soin : les fonctions rendent
//! des nombres, jamais un avis (ni « normal », ni catégorie, ni conseil).
//! Une donnée impossible est une erreur ; une mesure qui n'existe pas à
//! cause d'une case à zéro vaut `nul`, avec la raison ; aucune correction
//! n'est ajoutée en silence. Formules, sources et limites : `MEDECINE.md`.

pub mod api;
pub mod calculs;
