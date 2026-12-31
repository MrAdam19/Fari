//! Noms Fari des fonctions de médecine. Des nombres, jamais un avis.

use super::{biostatistique as b, cellule as l, circulation as c, comparer as q, epidemiologie as e, etudes as n, fiabilite as h, figures as f, groupes as g, irm as i, physiologie as p, populations as o, publication as w, rayons as x, regression as v, rein as r, respiration as a, risques as k, survie as s, synthese as m, ultrasons as u, muscle as t, oeil as y, vaisseaux as d, familles as z};
use crate::science::{Api, Quand};

use Quand::Toujours;

pub(crate) static TABLE: &[(&[&str], Api, Quand)] = &[
    // Biostatistique
    (&["performance_test"], b::performance_test, Toujours),
    (&["valeurs_predictives", "valeurs_prédictives"], b::valeurs_predictives, Toujours),
    (&["courbe_roc"], b::courbe_roc, Toujours),
    (&["accord_kappa", "kappa_cohen"], b::accord_kappa, Toujours),
    (&["concordance", "bland_altman"], b::concordance, Toujours),
    (&["accord_juges", "kappa_fleiss"], h::accord_juges, Toujours),
    (&["correlation_intraclasse", "corrélation_intraclasse"], h::correlation_intraclasse, Toujours),
    (&["alpha_cronbach"], h::alpha_cronbach, Toujours),
    (&["test_mcnemar", "mcnemar"], b::test_mcnemar, Toujours),
    // Comparer des groupes
    (&["test_fisher", "fisher_exact"], g::test_fisher, Toujours),
    (&["test_mann_whitney", "mann_whitney"], g::test_mann_whitney, Toujours),
    (&["test_wilcoxon", "wilcoxon"], g::test_wilcoxon, Toujours),
    (&["anova", "analyse_variance"], g::anova, Toujours),
    (&["test_kruskal_wallis", "kruskal_wallis"], g::test_kruskal_wallis, Toujours),
    (&["comparer_deux_a_deux", "comparer_deux_à_deux"], q::comparer_deux_a_deux, Toujours),
    (&["corriger_p"], q::corriger_p, Toujours),
    (&["test_correlation", "test_corrélation"], q::test_correlation, Toujours),
    (&["taille_effet"], q::taille_effet, Toujours),
    // Survie
    (&["kaplan_meier", "courbe_survie"], s::kaplan_meier, Toujours),
    (&["test_logrank", "logrank"], s::test_logrank, Toujours),
    (&["rapport_risques_instantanes", "hazard_ratio"], s::rapport_risques_instantanes, Toujours),
    (&["incidence_cumulee", "incidence_cumulée"], k::incidence_cumulee, Toujours),
    (&["test_gray"], k::test_gray, Toujours),
    // Nombre de sujets
    (&["sujets_proportion"], n::sujets_proportion, Toujours),
    (&["sujets_deux_proportions"], n::sujets_deux_proportions, Toujours),
    (&["sujets_deux_moyennes"], n::sujets_deux_moyennes, Toujours),
    (&["sujets_deux_survies"], n::sujets_deux_survies, Toujours),
    // Synthèse d'études et modèles
    (&["meta_analyse", "méta_analyse"], m::meta_analyse, Toujours),
    (&["biais_publication"], w::biais_publication, Toujours),
    (&["regression_multiple", "régression_multiple"], v::regression_multiple, Toujours),
    (&["regression_poisson", "régression_poisson"], v::regression_poisson, Toujours),
    (&["regression_logistique", "régression_logistique"], m::regression_logistique, Toujours),
    (&["modele_cox", "modèle_cox"], m::modele_cox, Toujours),
    (&["verifier_cox", "vérifier_cox"], v::verifier_cox, Toujours),
    // Figures
    (&["tracer_survie"], f::tracer_survie, Toujours),
    (&["tracer_roc"], f::tracer_roc, Toujours),
    (&["tracer_concordance", "tracer_bland_altman"], f::tracer_concordance, Toujours),
    (&["tracer_foret", "tracer_forêt"], f::tracer_foret, Toujours),
    (&["tracer_entonnoir"], f::tracer_entonnoir, Toujours),
    // Épidémiologie
    (&["prevalence", "prévalence"], e::prevalence, Toujours),
    (&["prevalence_corrigee", "prévalence_corrigée"], e::prevalence_corrigee, Toujours),
    (&["incidence"], e::incidence, Toujours),
    (&["comparer_risques"], e::comparer_risques, Toujours),
    (&["comparer_taux"], e::comparer_taux, Toujours),
    (&["mesures_impact"], e::mesures_impact, Toujours),
    (&["mantel_haenszel"], e::mantel_haenszel, Toujours),
    (&["population_type"], o::population_type, Toujours),
    (&["standardisation_directe"], o::standardisation_directe, Toujours),
    (&["standardisation_indirecte"], o::standardisation_indirecte, Toujours),
    (&["table_mortalite", "table_mortalité"], o::table_mortalite, Toujours),
    (&["annees_vie_perdues", "années_vie_perdues"], o::annees_vie_perdues, Toujours),
    // Physiologie
    (&["pression_moyenne", "pression_arterielle_moyenne", "pression_artérielle_moyenne"], p::pression_moyenne, Toujours),
    (&["debit_cardiaque", "débit_cardiaque"], p::debit_cardiaque, Toujours),
    (&["potentiel_membrane"], p::potentiel_membrane, Toujours),
    (&["imc", "indice_masse_corporelle"], p::imc, Toujours),
    // Respiration
    (&["air_alveolaire", "air_alvéolaire"], a::air_alveolaire, Toujours),
    (&["saturation_oxygene", "saturation_oxygène"], a::saturation_oxygene, Toujours),
    (&["contenu_oxygene", "contenu_oxygène"], a::contenu_oxygene, Toujours),
    (&["espace_mort"], a::espace_mort, Toujours),
    (&["shunt_pulmonaire"], a::shunt_pulmonaire, Toujours),
    (&["compliance"], a::compliance, Toujours),
    // Circulation
    (&["ejection_coeur", "éjection_cœur"], c::ejection_coeur, Toujours),
    (&["debit_fick", "débit_fick"], c::debit_fick, Toujours),
    (&["resistance_vasculaire", "résistance_vasculaire"], c::resistance_vasculaire, Toujours),
    (&["tension_paroi"], c::tension_paroi, Toujours),
    (&["ecoulement_vaisseau", "écoulement_vaisseau"], d::ecoulement_vaisseau, Toujours),
    (&["onde_pouls"], d::onde_pouls, Toujours),
    // Rein et liquides
    (&["clairance"], r::clairance, Toujours),
    (&["fraction_filtration"], r::fraction_filtration, Toujours),
    (&["reabsorption_renale", "réabsorption_rénale"], r::reabsorption_renale, Toujours),
    (&["echange_capillaire", "échange_capillaire"], r::echange_capillaire, Toujours),
    (&["pression_osmotique"], r::pression_osmotique, Toujours),
    (&["ph_sang"], r::ph_sang, Toujours),
    // Cellule et énergie
    (&["influx_nerveux"], l::influx_nerveux, Toujours),
    (&["constante_espace"], l::constante_espace, Toujours),
    (&["quotient_respiratoire"], l::quotient_respiratoire, Toujours),
    (&["depense_energie", "dépense_énergie"], l::depense_energie, Toujours),
    // Muscle et œil
    (&["force_muscle"], t::force_muscle, Toujours),
    (&["force_vitesse_muscle"], t::force_vitesse_muscle, Toujours),
    (&["tension_sarcomere", "tension_sarcomère"], t::tension_sarcomere, Toujours),
    (&["oeil_reduit", "œil_réduit"], y::oeil_reduit, Toujours),
    // Physique de l'imagerie
    (&["attenuation_rayons_x", "atténuation_rayons_x"], x::attenuation_rayons_x, Toujours),
    (&["unites_hounsfield", "unités_hounsfield"], x::unites_hounsfield, Toujours),
    (&["frequence_larmor", "fréquence_larmor"], i::frequence_larmor, Toujours),
    (&["signal_irm"], i::signal_irm, Toujours),
    (&["echo_ultrasons", "écho_ultrasons"], u::echo_ultrasons, Toujours),
    (&["reflexion_ultrasons", "réflexion_ultrasons"], u::reflexion_ultrasons, Toujours),
    (&["doppler_sang"], u::doppler_sang, Toujours),
    // Génétique des familles
    (&["score_lod"], z::score_lod, Toujours),
    (&["distance_genetique", "distance_génétique"], z::distance_genetique, Toujours),
    (&["desequilibre_liaison", "déséquilibre_liaison"], z::desequilibre_liaison, Toujours),
    (&["heritabilite_jumeaux", "héritabilité_jumeaux"], z::heritabilite_jumeaux, Toujours),
    (&["heritabilite_parents", "héritabilité_parents"], z::heritabilite_parents, Toujours),
];
