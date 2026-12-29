//! Noms Fari des fonctions de médecine. Des nombres, jamais un avis.

use super::{biostatistique as b, epidemiologie as e, physiologie as p};
use crate::science::{Api, Quand};

use Quand::Toujours;

pub(crate) static TABLE: &[(&[&str], Api, Quand)] = &[
    // Biostatistique
    (&["performance_test"], b::performance_test, Toujours),
    (&["valeurs_predictives", "valeurs_prédictives"], b::valeurs_predictives, Toujours),
    (&["courbe_roc"], b::courbe_roc, Toujours),
    (&["accord_kappa", "kappa_cohen"], b::accord_kappa, Toujours),
    (&["concordance", "bland_altman"], b::concordance, Toujours),
    (&["test_mcnemar", "mcnemar"], b::test_mcnemar, Toujours),
    // Épidémiologie
    (&["prevalence", "prévalence"], e::prevalence, Toujours),
    (&["incidence"], e::incidence, Toujours),
    (&["comparer_risques"], e::comparer_risques, Toujours),
    // Physiologie
    (&["pression_moyenne", "pression_arterielle_moyenne", "pression_artérielle_moyenne"], p::pression_moyenne, Toujours),
    (&["debit_cardiaque", "débit_cardiaque"], p::debit_cardiaque, Toujours),
    (&["potentiel_membrane"], p::potentiel_membrane, Toujours),
    (&["imc", "indice_masse_corporelle"], p::imc, Toujours),
];
