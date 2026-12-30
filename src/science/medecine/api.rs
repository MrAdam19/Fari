//! Noms Fari des fonctions de médecine. Des nombres, jamais un avis.

use super::{biostatistique as b, epidemiologie as e, etudes as n, groupes as g, physiologie as p, populations as o, survie as s};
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
    // Comparer des groupes
    (&["test_fisher", "fisher_exact"], g::test_fisher, Toujours),
    (&["test_mann_whitney", "mann_whitney"], g::test_mann_whitney, Toujours),
    (&["test_wilcoxon", "wilcoxon"], g::test_wilcoxon, Toujours),
    (&["anova", "analyse_variance"], g::anova, Toujours),
    (&["test_kruskal_wallis", "kruskal_wallis"], g::test_kruskal_wallis, Toujours),
    // Survie
    (&["kaplan_meier", "courbe_survie"], s::kaplan_meier, Toujours),
    (&["test_logrank", "logrank"], s::test_logrank, Toujours),
    (&["rapport_risques_instantanes", "hazard_ratio"], s::rapport_risques_instantanes, Toujours),
    // Nombre de sujets
    (&["sujets_proportion"], n::sujets_proportion, Toujours),
    (&["sujets_deux_proportions"], n::sujets_deux_proportions, Toujours),
    (&["sujets_deux_moyennes"], n::sujets_deux_moyennes, Toujours),
    (&["sujets_deux_survies"], n::sujets_deux_survies, Toujours),
    // Épidémiologie
    (&["prevalence", "prévalence"], e::prevalence, Toujours),
    (&["incidence"], e::incidence, Toujours),
    (&["comparer_risques"], e::comparer_risques, Toujours),
    (&["comparer_taux"], e::comparer_taux, Toujours),
    (&["mesures_impact"], e::mesures_impact, Toujours),
    (&["mantel_haenszel"], e::mantel_haenszel, Toujours),
    (&["standardisation_directe"], o::standardisation_directe, Toujours),
    (&["standardisation_indirecte"], o::standardisation_indirecte, Toujours),
    (&["table_mortalite", "table_mortalité"], o::table_mortalite, Toujours),
    // Physiologie
    (&["pression_moyenne", "pression_arterielle_moyenne", "pression_artérielle_moyenne"], p::pression_moyenne, Toujours),
    (&["debit_cardiaque", "débit_cardiaque"], p::debit_cardiaque, Toujours),
    (&["potentiel_membrane"], p::potentiel_membrane, Toujours),
    (&["imc", "indice_masse_corporelle"], p::imc, Toujours),
];
