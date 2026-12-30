//! Médecine, lots 2 et suivants : à travers le programme `fari`.
//!
//! Les valeurs attendues viennent d'exemples publiés (cités) ou d'un
//! recalcul hors de Fari (scipy, statsmodels, énumération complète).

use super::{erreur, lignes, une};

fn contient(src: &str, attendus: &[&str]) {
    let e = erreur(&format!("dist {src}"));
    for x in attendus {
        assert!(e.contains(x), "{src} : « {x} » absent de\n{e}");
    }
}

/// Valeurs choisies d'un résultat, une par ligne.
fn valeurs(appel: &str, cles: &[&str]) -> Vec<String> {
    lignes(&format!("quet r <- {appel}\n{}", cles.iter().map(|c| format!("dist r[\"{c}\"]\n")).collect::<String>()))
}

// ─── Lot 2 : comparer des groupes ────────────────────────────────────────

#[test]
fn groupes_exemples_publies() {
    // Fagerland, Lydersen et Laake : 7 sur 34 contre 1 sur 34.
    assert_eq!(valeurs("test_fisher([[7, 27], [1, 33]])", &["effectif", "p_valeur", "p_mi", "p_moins", "p_plus"]), ["68", "0.0544001", "0.0296563", "0.997544", "0.0272001"]);
    // R, `UCBAdmissions` : hommes et femmes, admis et refusés.
    assert_eq!(valeurs("test_khi2([[1198, 1493], [557, 1278]])", &["khi2", "ddl", "p_valeur"]), ["92.2053", "1", "7.8136×10⁻²²"]);
    // Hollander et Wolfe (1973), perméabilité du chorioamnios : W = 35,
    // p unilatérale 0.1272.
    let terme = "[0.80, 0.83, 1.89, 1.04, 1.45, 1.38, 1.91, 1.64, 0.73, 1.46]";
    let avant = "[1.15, 0.88, 0.90, 0.74, 1.21]";
    assert_eq!(valeurs(&format!("test_mann_whitney({terme}, {avant})"), &["u", "superiorite", "decalage", "intervalle_decalage", "p_valeur", "methode"]),
        ["35.0", "0.7", "0.3050", "[-0.1500, 0.7600]", "0.254412", "exacte"]);
    // Le même nombre que l'aire de la courbe ROC.
    assert_eq!(une(&format!("courbe_roc({{\"malades\": {terme}, \"non_malades\": {avant}}})[\"aire\"]")), "0.7");
    // Hollander et Wolfe (1973), échelle de dépression, 9 personnes avant et
    // après : V = 40, p unilatérale 0.01953.
    assert_eq!(valeurs("test_wilcoxon([1.83, 0.50, 1.62, 2.48, 1.68, 1.88, 1.55, 3.06, 1.30], [0.878, 0.647, 0.598, 2.05, 1.06, 1.29, 1.06, 3.14, 1.29])",
        &["sujets", "rangs_positifs", "rangs_negatifs", "decalage", "intervalle_decalage", "p_valeur", "methode", "remarques"]),
        ["9", "40.0", "5.0", "0.4600", "[0.01000, 0.7860]", "0.0390625", "exacte", "[]"]);
    // NIST, 7.4.3.3 : trois températures, F = 9.59, p = 0.00325.
    let nist = "{\"niveau 1\": [6.9, 5.4, 5.8, 4.6, 4.0], \"niveau 2\": [8.3, 6.8, 7.8, 9.2, 6.5], \"niveau 3\": [8.0, 10.5, 8.1, 6.9, 9.3]}";
    assert_eq!(valeurs(&format!("anova({nist})"), &["groupes", "effectifs", "ddl_groupes", "ddl_residu", "f", "p_valeur"]),
        ["[\"niveau 1\", \"niveau 2\", \"niveau 3\"]", "[5, 5, 5]", "2", "12", "9.59111", "0.00324822"]);
    let r = lignes(&format!("quet r <- anova({nist})\ndist [arrondir(x, 2) por cadhuna x in r[\"moyennes\"]]\ndist arrondir(r[\"carres_groupes\"], 3)\ndist arrondir(r[\"carres_residu\"], 3)\ndist r[\"f_welch\"]\ndist r[\"p_welch\"]"));
    assert_eq!(r, ["[5.34, 7.72, 8.56]", "27.897", "17.452", "9.02374", "0.0090514"]);
    // NIST, 7.4.1 : quatre sociétés, H = 13.678 sans tenir compte des ex
    // æquo ; 13.690 avec (scipy).
    let societes = "[[4.2, 4.6, 3.9, 4.0], [3.3, 2.4, 2.6, 3.8, 2.8], [1.9, 2.4, 2.1, 2.7, 1.8], [3.5, 3.1, 3.7, 4.1, 4.4]]";
    assert_eq!(valeurs(&format!("test_kruskal_wallis({societes})"), &["groupes", "rangs_moyens", "h", "ddl", "p_valeur"]),
        ["[1, 2, 3, 4]", "[16.25, 8.3, 3.5, 13.2]", "13.6904", "3", "0.0033583"]);
    // Hollander et Wolfe (1973), clairance mucociliaire : 0.7714, p = 0.68.
    assert_eq!(valeurs("test_kruskal_wallis([[2.9, 3.0, 2.5, 2.6, 3.2], [3.8, 2.7, 4.0, 2.4], [2.8, 3.4, 3.7, 2.2, 2.0]])", &["h", "p_valeur"]), ["0.771429", "0.679965"]);
}

#[test]
fn groupes_recalcules_hors_de_fari() {
    // Tableaux plus grands : toutes les possibilités, en fractions exactes.
    assert_eq!(valeurs("test_fisher([[3, 1, 2], [0, 4, 1], [2, 0, 5]])", &["p_valeur", "p_mi", "p_moins", "p_plus"]), ["0.0339862", "0.0288442", "nul", "nul"]);
    assert_eq!(valeurs("test_fisher([[2, 3, 0], [0, 1, 4]])", &["p_valeur", "p_mi"]), ["0.0793651", "0.047619"]);
    assert_eq!(valeurs("test_khi2([[20, 30, 10], [15, 25, 40]])", &["effectif", "khi2", "ddl", "p_valeur", "v_cramer", "remarques"]), ["140", "16.6515", "2", "0.000242197", "0.344876", "[]"]);
    assert_eq!(une("[[arrondir(x, 2) por cadhuna x in l] por cadhuna l in test_khi2([[20, 30, 10], [15, 25, 40]])[\"attendus\"]]"), "[[15.0, 23.57, 21.43], [20.0, 31.43, 28.57]]");
    // Ex æquo : loi exacte des rangs observés.
    assert_eq!(valeurs("test_mann_whitney([3, 5, 5, 7, 2, 9], [1, 2, 5, 3, 0.5])", &["u", "p_valeur", "methode"]), ["25.0", "0.0952381", "exacte"]);
    // Sommeil (Student, 1908) : une différence nulle, gardée ou écartée.
    let sommeil = "[0.7, -1.6, -0.2, -1.2, -0.1, 3.4, 3.7, 0.8, 0.0, 2.0], [1.9, 0.8, 1.1, 0.1, -0.1, 4.4, 5.5, 1.6, 4.6, 3.4]";
    assert_eq!(valeurs(&format!("test_wilcoxon({sommeil})"), &["rangs_positifs", "rangs_negatifs", "p_valeur"]), ["0.0", "54.0", "0.00390625"]);
    assert_eq!(valeurs(&format!("test_wilcoxon({sommeil}, {{\"zeros\": \"ecartes\"}})"), &["rangs_positifs", "rangs_negatifs", "p_valeur"]), ["0.0", "45.0", "0.00390625"]);
    // Student, encore : Welch à deux groupes, comme test_student.
    let r = lignes(&format!("quet a <- anova([{sommeil}])\nquet t <- test_student({sommeil})\ndist abs(a[\"f_welch\"] - t[\"t\"] ** 2) < 0.00001\ndist abs(a[\"p_welch\"] - t[\"p\"]) < 0.0000001\ndist a[\"p_valeur\"]"));
    assert_eq!(r, ["vrai", "vrai", "0.0791867"]);
}

/// Les unités suivent les mesures, et changer d'unité ne change pas un test.
#[test]
fn groupes_et_unites() {
    let r = lignes("quet a <- [120 mmHg, 130 mmHg, 16 kPa, 141 mmHg]\nquet b <- [110 mmHg, 14 kPa, 118 mmHg]\nquet m <- test_mann_whitney(a, b)\ndist m[\"decalage\"]\ndist m[\"u\"]\nquet w <- test_wilcoxon([36.9 °C, 37.4 °C, 37.1 °C], [36.6 °C, 36.8 °C, 37.0 °C])\ndist w[\"decalage\"]\nquet v <- anova([a, b])\ndist v[\"moyennes\"][2].chiffres(4)\ndist v[\"ecarts_types\"][1]\ndist v[\"carres_residu\"]");
    assert_eq!(r[1], "12.0");
    assert!(r[0].ends_with("mmHg") && r[2].ends_with("K") && r[3].ends_with("mmHg") && r[4].ends_with("mmHg") && r[5].ends_with("mmHg²"), "{r:?}");
    contient("test_mann_whitney([1 g/L, 2 g/L], [3, 4])", &["second groupe, valeur 1 : 1 g/L a une unité et 3 n'en a pas"]);
    contient("anova([[1 kg, 2 kg], [3 m, 4 m]])", &["groupe 2, valeur 1"]);
}

/// Ce qui n'existe pas est dit ; rien n'est écarté ni corrigé en silence.
#[test]
fn groupes_cas_limites() {
    assert_eq!(valeurs("test_mann_whitney([1, 2], [3, 4])", &["u", "p_valeur", "intervalle_decalage", "indefinis"]),
        ["0.0", "0.333333", "nul", "[\"intervalle du décalage indéfini : trop peu de mesures pour un niveau de 95 %\"]"]);
    assert_eq!(valeurs("test_mann_whitney([3, 3], [3, 3])", &["superiorite", "p_valeur"]), ["0.5", "nul"]);
    assert_eq!(valeurs("test_wilcoxon([1, 2, 3], [1, 2, 3])", &["p_valeur", "decalage"]), ["nul", "0.000"]);
    let r = valeurs("test_wilcoxon([1, 2, 3, 5], [1, 1, 1, 1])", &["remarques"]);
    assert!(r[0].contains("1 différence nulle, gardée dans les rangs (Pratt)"), "{r:?}");
    let r = valeurs("test_wilcoxon([1, 2, 3, 5], [1, 1, 1, 1], {\"zeros\": \"ecartes\"})", &["remarques"]);
    assert!(r[0].contains("1 différence nulle, écartée avant les rangs (Wilcoxon)"), "{r:?}");
    // 1.1 − 1 et 2.1 − 2 sont égales, malgré l'arrondi.
    assert_eq!(valeurs("test_wilcoxon([1.1, 2.1, 3.1, 4.3], [1, 2, 3, 4])", &["rangs_positifs", "p_valeur"]), ["10.0", "0.125"]);
    assert_eq!(valeurs("test_wilcoxon([1.1, 2.1, 0.9, 4.3], [1, 2, 1, 4])", &["rangs_positifs", "rangs_negatifs"]), ["8.0", "2.0"]);
    // Une série comparée à une valeur.
    assert_eq!(une("test_wilcoxon([5, 7, 8, 9], 6)[\"rangs_positifs\"] == test_wilcoxon([5, 7, 8, 9], [6, 6, 6, 6])[\"rangs_positifs\"]"), "vrai");
    // Analyse de variance sans dispersion.
    assert_eq!(valeurs("anova([[1, 1], [2, 2]])", &["f", "p_valeur", "f_welch", "eta2"]), ["nul", "nul", "nul", "1.0"]);
    assert_eq!(valeurs("anova([[1, 1], [1, 1]])", &["f", "eta2"]), ["nul", "nul"]);
    let r = valeurs("anova([[1], [2, 3], [4, 6]])", &["f", "f_welch", "indefinis"]);
    assert!(r[0] != "nul" && r[1] == "nul" && r[2].contains("groupe 1"), "{r:?}");
    assert_eq!(valeurs("test_kruskal_wallis([[2, 2], [2, 2]])", &["h", "p_valeur"]), ["nul", "nul"]);
    assert!(valeurs("test_kruskal_wallis([[1, 2], [3, 4]])", &["remarques"])[0].contains("moins de 5 valeurs"));
    // Effectifs attendus trop petits pour la loi du khi-deux.
    assert!(valeurs("test_khi2([[3, 1], [1, 3]])", &["remarques"])[0].contains("4 cases sur 4 ont un effectif attendu inférieur à 5"));
    // Conformité : rien ne change.
    assert_eq!(valeurs("test_khi2([315, 108, 101, 32], [9, 3, 3, 1])", &["khi2", "ddl", "p_valeur", "conforme"]), ["0.470024", "3", "0.9254", "vrai"]);
    // Très grands effectifs, très petites valeurs p.
    assert_eq!(valeurs("test_fisher([[5000000000, 5000000000], [5000000000, 5000000000]])", &["p_valeur"]), ["1.0"]);
    assert_eq!(valeurs("test_fisher([[300, 100], [100, 300]])", &["p_valeur"]), ["6.0063×10⁻⁴⁷"]);
    // Un réel s'affiche avec dix décimales : « 0.0 » cacherait la valeur.
    assert_eq!(valeurs("test_mcnemar({\"oui_oui\": 5, \"oui_non\": 60, \"non_oui\": 0, \"non_non\": 5})", &["p_valeur", "p_mi"]), ["9.48574×10⁻¹⁵", "8.67362×10⁻¹⁹"]);
    assert_eq!(une("test_fisher([[300, 100], [100, 300]])[\"p_valeur\"] < 0.05"), "vrai");
}

#[test]
fn groupes_erreurs_claires() {
    contient("test_fisher([[1, 2]])", &["au moins 2 lignes et 2 colonnes"]);
    contient("test_fisher([[1, 2], [3]])", &["lignes de même longueur"]);
    contient("test_fisher([[1, 2], [3, 2.5]])", &["ligne 2, colonne 2", "nombre entier"]);
    contient("test_fisher([[0, 0], [3, 2]])", &["la ligne 1 est vide"]);
    contient("test_fisher([[0, 3], [0, 2]])", &["la colonne 1 est vide"]);
    contient("test_fisher([[900, 800, 700], [600, 500, 400], [300, 200, 100]])", &["trop de tableaux possibles", "test_khi2"]);
    contient("test_khi2([[1, 2], [3, 4]], [1, 2])", &["argument en trop"]);
    contient("test_khi2([[1, 2], [0, 0]])", &["la ligne 2 est vide"]);
    contient("test_mann_whitney([1, 2])", &["second groupe : liste attendue"]);
    contient("test_mann_whitney([1, nul], [2, 3])", &["la valeur 2 manque"]);
    contient("test_wilcoxon([1, 2, 3], [1, 2])", &["3 mesures dans la première série et 2 dans la seconde", "test_mann_whitney"]);
    contient("test_wilcoxon([1, 2], [2, 1], {\"zeros\": \"oui\"})", &["« zeros »", "\"gardes\"", "\"ecartes\""]);
    contient("anova([[1, 2, 3]])", &["au moins 2 groupes"]);
    contient("anova([[1], [2]])", &["plus de mesures que de groupes"]);
    contient("anova({\"a\": [1, 2], \"b\": []})", &["groupe « b » : liste vide"]);
    contient("anova([1, 2, 3])", &["groupe 1 : liste attendue"]);
    contient("test_kruskal_wallis(3)", &["groupes attendus"]);
}

/// Des nombres, jamais « significatif » ni conseil.
#[test]
fn groupes_nombres_seulement() {
    let r = lignes("dist test_fisher([[9, 1], [1, 9]])\ndist test_khi2([[90, 10], [10, 90]])\ndist test_mann_whitney([1, 2, 3, 4], [7, 8, 9, 10])\ndist test_wilcoxon([1, 2, 3], [4, 7, 9])\ndist anova([[1, 2], [8, 9]])\ndist test_kruskal_wallis([[1, 2], [8, 9]])").join("\n").to_lowercase();
    for mot in ["significati", "conclusion", "conforme", "meilleur", "rejet"] {
        assert!(!r.contains(mot), "« {mot} » dans\n{r}");
    }
}

// ─── Lot 3 : survie ──────────────────────────────────────────────────────

/// Freireich et al. (1963) : semaines de rémission de 42 enfants ; `faux` :
/// toujours en rémission à la dernière visite. Données de `gehan`, dans R.
const REMISSIONS: &str = "quet mp <- {\"temps\": [6, 6, 6, 6, 7, 9, 10, 10, 11, 13, 16, 17, 19, 20, 22, 23, 25, 32, 32, 34, 35], \"evenements\": [vrai, vrai, vrai, faux, vrai, faux, vrai, faux, faux, vrai, vrai, faux, faux, faux, vrai, vrai, faux, faux, faux, faux, faux]}\nquet temoins <- {\"temps\": [1, 1, 2, 2, 3, 4, 4, 5, 5, 8, 8, 8, 8, 11, 11, 12, 12, 15, 17, 22, 23], \"evenements\": [1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1]}\n";

fn survie(appel: &str, cles: &[&str]) -> Vec<String> {
    lignes(&format!("{REMISSIONS}quet r <- {appel}\n{}", cles.iter().map(|c| format!("dist r[\"{c}\"]\n")).collect::<String>()))
}

#[test]
fn survie_exemples_publies() {
    assert_eq!(survie("kaplan_meier(mp)", &["sujets", "evenements", "censures", "temps", "a_risque", "survenus", "survie", "mediane", "dernier_suivi"]), [
        "21", "9", "12",
        "[0.0, 6.0, 7.0, 10.0, 13.0, 16.0, 22.0, 23.0]",
        "[21, 21, 17, 15, 12, 11, 7, 6]",
        "[0, 3, 1, 1, 1, 1, 1, 1]",
        "[1.0, 0.857143, 0.806723, 0.752941, 0.690196, 0.627451, 0.537815, 0.448179]",
        "23.0", "35.0"]);
    // Bornes par log(−log S) : statsmodels et SAS.
    assert_eq!(survie("kaplan_meier(mp)", &["borne_basse", "borne_haute", "intervalle_mediane", "indefinis"]), [
        "[nul, 0.619718, 0.563147, 0.5032, 0.43161, 0.367511, 0.267779, 0.188052]",
        "[nul, 0.951552, 0.922809, 0.889362, 0.849066, 0.804912, 0.746791, 0.680143]",
        "[13.0, nul]",
        "[\"borne haute de la médiane indéfinie : l'intervalle de la courbe ne passe pas entièrement sous 50 %\"]"]);
    assert_eq!(survie("kaplan_meier(temoins)", &["mediane", "intervalle_mediane", "indefinis"]), ["8.0", "[4.0, 11.0]", "[]"]);
    // Log-rank des mêmes données : 16.79, le nombre des manuels.
    assert_eq!(survie("test_logrank({\"6-MP\": mp, \"témoins\": temoins})", &["groupes", "effectifs", "observes", "attendus", "khi2", "ddl", "p_valeur"]), [
        "[\"6-MP\", \"témoins\"]", "[21, 21]", "[9, 21]", "[19.2505, 10.7495]", "16.7929", "1", "4.16881×10⁻⁵"]);
    assert_eq!(survie("rapport_risques_instantanes(mp, temoins)", &["observes", "attendus", "variance", "rapport", "intervalle_rapport", "rapport_peto", "intervalle_peto"]), [
        "[9, 21]", "[19.2505, 10.7495]", "6.25696", "0.239315", "[0.113467, 0.504741]", "0.194319", "[0.0887613, 0.425408]"]);
    // MedCalc, mêmes données, dans l'autre sens : 5.1462 (2.3506 à 11.2663).
    assert_eq!(lignes(&format!("{REMISSIONS}quet r <- rapport_risques_instantanes(temoins, mp)\ndist arrondir(r[\"rapport_peto\"], 4)\ndist arrondir(r[\"intervalle_peto\"][1], 3)\ndist arrondir(r[\"intervalle_peto\"][2], 3)")), ["5.1462", "2.351", "11.266"]);
    // R, tests du paquet survival (`aml`) : 7 et 11 observés, 10.69 et 7.31
    // attendus, 3.4, p = 0.07 ; médianes 31 et 23.
    let r = lignes("quet m <- {\"temps\": [9, 13, 13, 18, 23, 28, 31, 34, 45, 48, 161], \"evenements\": [1, 1, 0, 1, 1, 0, 1, 1, 0, 1, 0]}\nquet n <- {\"temps\": [5, 5, 8, 8, 12, 16, 23, 27, 30, 33, 43, 45], \"evenements\": [1, 1, 1, 1, 1, 0, 1, 1, 1, 1, 1, 1]}\nquet t <- test_logrank([m, n])\ndist [t[\"observes\"], t[\"attendus\"], t[\"khi2\"], t[\"p_valeur\"]]\ndist [kaplan_meier(m)[\"mediane\"], kaplan_meier(n)[\"mediane\"]]\ndist kaplan_meier(n)[\"survie\"]\ndist kaplan_meier(n)[\"intervalle_mediane\"]");
    assert_eq!(r, ["[[7, 11], [10.6893, 7.31066], 3.39639, 0.0653393]", "[31.0, 23.0]", "[1.0, 0.833333, 0.666667, 0.583333, 0.486111, 0.388889, 0.291667, 0.194444, 0.0972222, 0.0]", "[5.0, 33.0]"]);
    // Trois groupes (recalcul avec statsmodels).
    assert_eq!(survie("test_logrank([mp, temoins, {\"temps\": [3, 5, 7, 9, 18, 25], \"evenements\": [1, 1, 0, 1, 1, 0]}])", &["groupes", "observes", "attendus", "khi2", "ddl", "p_valeur"]), [
        "[1, 2, 3]", "[9, 21, 4]", "[19.3832, 10.7315, 3.88529]", "16.766", "2", "0.000228722"]);
}

#[test]
fn survie_unites_et_temps_choisis() {
    let r = lignes("quet d <- {\"temps\": [2 sem, 3 sem, 28 j, 5 sem], \"evenements\": [vrai, vrai, faux, vrai]}\nquet k <- kaplan_meier(d, {\"aux_temps\": [1 sem, 21 j, 6 sem]})\ndist k[\"temps\"]\ndist k[\"mediane\"]\ndist k[\"survie\"]\ndist k[\"survie_aux_temps\"]\ndist k[\"intervalles_aux_temps\"][2]\ndist kaplan_meier(d, {\"aux_temps\": 3 sem})[\"survie_aux_temps\"]");
    assert_eq!(r[0], "[0 sem, 2 sem, 3 sem, 5 sem]");
    // Survie d'exactement 1/2 de 3 à 5 semaines : milieu, comme SAS et R.
    assert_eq!(r[1..4], ["4 sem", "[1.0, 0.75, 0.5, 0.0]", "[1.0, 0.5, 0.0]"]);
    assert_eq!(r[4], "[0.0578471, 0.844861]");
    assert_eq!(r[5], "[0.5]");
    // Après le dernier suivi, on ne sait pas.
    assert_eq!(survie("kaplan_meier(mp, {\"aux_temps\": [24, 40]})", &["survie_aux_temps", "indefinis"])[..], [
        "[0.448179, nul]".to_string(),
        "[\"borne haute de la médiane indéfinie : l'intervalle de la courbe ne passe pas entièrement sous 50 %\", \"survie à 40 indéfinie : le dernier suivi s'arrête à 35\"]".to_string()]);
    contient("kaplan_meier({\"temps\": [2 kg, 3 kg], \"evenements\": [1, 0]})", &["« temps »", "une durée (6 sem, 2 a) ou un nombre sans unité"]);
    contient("kaplan_meier({\"temps\": [2 sem, 3], \"evenements\": [1, 0]})", &["n'en a pas"]);
    contient("rapport_risques_instantanes({\"temps\": [2 sem], \"evenements\": [1]}, {\"temps\": [2], \"evenements\": [1]})", &["n'en a pas"]);
}

#[test]
fn survie_cas_limites() {
    // Aucun événement : ni médiane, ni bornes.
    assert_eq!(valeurs("kaplan_meier({\"temps\": [3, 5], \"evenements\": [0, 0]})", &["temps", "survie", "mediane", "intervalle_mediane", "indefinis"]), [
        "[0.0]", "[1.0]", "nul", "[nul, nul]", "[\"médiane indéfinie : la survie reste au-dessus de 50 % jusqu'au dernier suivi\", \"bornes de la médiane indéfinies : l'intervalle de la courbe ne passe pas sous 50 %\"]"]);
    // La courbe finit à 1/2 pile, sans événement ensuite.
    assert_eq!(valeurs("kaplan_meier({\"temps\": [3, 5], \"evenements\": [1, 0]})", &["survie", "mediane"]), ["[1.0, 0.5]", "3.0"]);
    let r = valeurs("test_logrank([{\"temps\": [3, 5], \"evenements\": [0, 0]}, {\"temps\": [4, 6], \"evenements\": [0, 0]}])", &["khi2", "ddl", "p_valeur", "indefinis"]);
    assert_eq!(r, ["nul", "nul", "nul", "[\"log-rank indéfini : aucun événement pendant que plusieurs groupes étaient suivis\"]"]);
    // Un groupe jamais suivi au moment d'un événement ne compte pas (R,
    // tests du paquet survival, groupe « Dummy »).
    let r = valeurs("test_logrank([{\"temps\": [1, 2], \"evenements\": [0, 0]}, {\"temps\": [4, 6, 7], \"evenements\": [1, 1, 0]}, {\"temps\": [5, 8, 9], \"evenements\": [1, 1, 1]}])", &["attendus", "ddl", "remarques"]);
    assert!(r[0].starts_with("[0.0, ") && r[1] == "1" && r[2].contains("groupe 1 : plus personne n'était suivi au premier événement"), "{r:?}");
    let r = valeurs("rapport_risques_instantanes({\"temps\": [3, 5], \"evenements\": [0, 0]}, {\"temps\": [4, 6], \"evenements\": [0, 0]})", &["rapport", "intervalle_rapport", "rapport_peto", "indefinis"]);
    assert!(r[0] == "nul" && r[1] == "nul" && r[2] == "nul" && r[3].contains("aucun événement"), "{r:?}");
    let r = valeurs("rapport_risques_instantanes({\"temps\": [3, 5], \"evenements\": [0, 0]}, {\"temps\": [1, 2], \"evenements\": [1, 1]})", &["rapport", "intervalle_rapport", "rapport_peto", "indefinis"]);
    assert!(r[0] == "0.0" && r[1] == "nul" && r[2] != "nul" && r[3].contains("aucun événement dans le premier groupe"), "{r:?}");
}

#[test]
fn survie_erreurs_claires() {
    contient("kaplan_meier([1, 2])", &["données nommées attendues", "\"temps\"", "\"evenements\""]);
    contient("kaplan_meier({\"temps\": [1, 2]})", &["« evenements » manque"]);
    contient("kaplan_meier({\"temps\": [1, 2], \"evenements\": [1]})", &["2 temps et 1 événement"]);
    contient("kaplan_meier({\"temps\": [1, -2], \"evenements\": [1, 0]})", &["valeur 2", "un temps de suivi ne peut pas être négatif"]);
    contient("kaplan_meier({\"temps\": [1, 2], \"evenements\": [1, 2]})", &["valeur 2", "vrai (ou 1)", "faux (ou 0)"]);
    contient("kaplan_meier({\"temps\": [1, 2], \"evenements\": [1, nul]})", &["valeur 2"]);
    contient("kaplan_meier({\"temps\": [], \"evenements\": []})", &["liste vide"]);
    contient("test_logrank([{\"temps\": [1, 2], \"evenements\": [1, 1]}])", &["au moins 2 groupes"]);
    contient("test_logrank({\"a\": {\"temps\": [1], \"evenements\": [1]}, \"b\": [1, 2]})", &["groupe « b »"]);
    contient("rapport_risques_instantanes({\"temps\": [1], \"evenements\": [1]})", &["second groupe"]);
}

#[test]
fn survie_nombres_seulement() {
    let r = lignes(&format!("{REMISSIONS}dist kaplan_meier(mp)\ndist test_logrank([mp, temoins])\ndist rapport_risques_instantanes(mp, temoins)")).join("\n").to_lowercase();
    for mot in ["significati", "conclusion", "efficace", "meilleur", "pronosti", "protég"] {
        assert!(!r.contains(mot), "« {mot} » dans\n{r}");
    }
}

// ─── Lot 4 : nombre de sujets et puissance ───────────────────────────────

#[test]
fn sujets_exemples_publies() {
    // epiR : prévalence attendue de 15 % à 3 points près, 545 animaux.
    assert_eq!(valeurs("sujets_proportion(15 %, 3 %)", &["sujets", "niveau", "population"]), ["545", "95 %", "nul"]);
    // R, power.prop.test : 76.7 par groupe ; avec 50, 0.7401659.
    assert_eq!(valeurs("sujets_deux_proportions(50 %, 75 %, {\"puissance\": 90 %})", &["sujets", "total", "puissance", "sujets_fisher", "puissance_fisher"]), ["[77, 77]", "154", "90.11 %", "[85, 85]", "90.18 %"]);
    assert_eq!(valeurs("sujets_deux_proportions(0.5, 0.75, {\"sujets\": 50})", &["sujets", "puissance", "puissance_fisher"]), ["[50, 50]", "74.02 %", "66.64 %"]);
    // R, power.t.test : 22.02 par groupe, 17.85 d'un seul côté ; avec 20, 0.8689528.
    assert_eq!(valeurs("sujets_deux_moyennes(1, 1, {\"puissance\": 0.9})", &["sujets", "effet"]), ["[23, 23]", "1.0"]);
    assert_eq!(valeurs("sujets_deux_moyennes(1, 1, {\"puissance\": 0.9, \"bilateral\": faux})", &["sujets", "bilateral"]), ["[18, 18]", "faux"]);
    assert_eq!(valeurs("sujets_deux_moyennes(1, 1, {\"sujets\": [20, 20]})", &["puissance"]), ["86.90 %"]);
    // Therneau et Grambsch, page 63 (dans epiR) : 250 événements.
    assert_eq!(valeurs("sujets_deux_survies(45 %, 30 %, {\"puissance\": 90 %})", &["evenements", "sujets", "rapport", "methode"]), ["250", "[200, 200]", "0.663227", "schoenfeld"]);
    // Exemple 14.42 de Rosner (dans powerSurvEpi), formule de Freedman.
    assert_eq!(valeurs("sujets_deux_survies(62.93 %, 51.10 %, {\"rapport\": 0.7, \"methode\": \"freedman\"})", &["sujets", "evenements", "puissance"]), ["[294, 294]", "253", "80.11 %"]);
}

/// Recalculés avec SciPy (lois normale et de Student décentrée).
#[test]
fn sujets_recalcules_hors_de_fari() {
    assert_eq!(valeurs("sujets_proportion(15 %, 3 %, {\"population\": 2000})", &["sujets", "population"]), ["428", "2000"]);
    assert_eq!(valeurs("sujets_deux_proportions(10 %, 5 %, {\"ratio\": 2})", &["sujets", "total", "puissance", "sujets_fisher"]), ["[312, 624]", "936", "80.05 %", "[341, 682]"]);
    assert_eq!(valeurs("sujets_deux_moyennes(5 mmHg, 12 mmHg)", &["sujets", "puissance", "effet", "alpha"]), ["[92, 92]", "80.26 %", "0.416667", "5 %"]);
    assert_eq!(valeurs("sujets_deux_moyennes(5 mmHg, 12 mmHg, {\"ratio\": 2})", &["sujets", "puissance"]), ["[69, 138]", "80.31 %"]);
    assert_eq!(valeurs("sujets_deux_moyennes(-5 mmHg, 12 mmHg, {\"apparies\": vrai})", &["sujets", "total", "puissance"]), ["48", "48", "80.71 %"]);
    assert_eq!(valeurs("sujets_deux_moyennes(5 mmHg, 12 mmHg, {\"sujets\": [60, 40]})", &["puissance"]), ["52.45 %"]);
    // Très peu de degrés de liberté.
    assert_eq!(valeurs("sujets_deux_moyennes(2, 1, {\"sujets\": 2})", &["puissance"]), ["21.83 %"]);
    assert_eq!(valeurs("sujets_deux_moyennes(3, 1, {\"sujets\": 2, \"apparies\": vrai})", &["puissance"]), ["26.08 %"]);
    assert_eq!(valeurs("sujets_deux_survies(45 %, 30 %, {\"puissance\": 90 %, \"ratio\": 2})", &["sujets", "evenements"]), ["[144, 288]", "281"]);
    assert_eq!(valeurs("sujets_deux_survies(45 %, 30 %, {\"sujets\": 100})", &["puissance", "evenements"]), ["63.14 %", "125.0"]);
}

#[test]
fn sujets_unites() {
    // 5 mmHg et 1.599868 kPa (12 mmHg) : la même étude.
    assert_eq!(valeurs("sujets_deux_moyennes(5 mmHg, 1.599868 kPa)", &["sujets"]), ["[92, 92]"]);
    contient("sujets_deux_moyennes(5 mmHg, 12)", &["n'en a pas"]);
    contient("sujets_deux_moyennes(5 mmHg, 12 kg)", &["différence et écart type"]);
    contient("sujets_deux_moyennes(1 °C, 1 °F)", &["même unité de température"]);
    assert_eq!(valeurs("sujets_deux_moyennes(0.5 °C, 0.4 °C)", &["effet"]), ["1.25"]);
    contient("sujets_proportion(15, 3)", &["15 % ou 0.15"]);
    contient("sujets_deux_proportions(50, 75)", &["50 % ou 0.5"]);
}

#[test]
fn sujets_cas_limites() {
    let r = valeurs("sujets_proportion(1 %, 5 %)", &["sujets", "remarques"]);
    assert!(r[0] == "16" && r[1].contains("moins de 5"), "{r:?}");
    // Toute la population, au plus.
    assert_eq!(valeurs("sujets_proportion(50 %, 0.1 %, {\"population\": 30})", &["sujets", "remarques"]), ["30", "[]"]);
    let r = valeurs("sujets_deux_proportions(0, 1)", &["sujets", "puissance", "remarques"]);
    assert!(r[1] == "100.0 %" && r[2].contains("moins de 5"), "{r:?}");
    contient("sujets_deux_proportions(30 %, 30 %)", &["différence nulle"]);
    contient("sujets_deux_moyennes(0 kg, 1 kg)", &["différence nulle"]);
    contient("sujets_deux_survies(30 %, 30 %)", &["différence nulle"]);
    contient("sujets_deux_moyennes(0.000001, 1)", &["plus de 10 milliards"]);
    contient("sujets_proportion(50 %, 0.0000001)", &["plus de 10 milliards"]);
}

#[test]
fn sujets_erreurs_claires() {
    contient("sujets_proportion(0, 3 %)", &["bornes exclues"]);
    contient("sujets_proportion(15 %)", &["argument manquant"]);
    contient("sujets_deux_moyennes(5, -1)", &["l'écart type est positif"]);
    contient("sujets_deux_moyennes(5, 1, {\"sujets\": 1})", &["au moins 2 par groupe"]);
    contient("sujets_deux_moyennes(5, 1, {\"sujets\": [10, 20, 30]})", &["un nombre par groupe"]);
    contient("sujets_deux_moyennes(5, 1, {\"sujets\": 10, \"puissance\": 0.9})", &["ne vont pas ensemble"]);
    contient("sujets_deux_moyennes(5, 1, {\"apparies\": vrai, \"ratio\": 2})", &["ne va pas avec « apparies »"]);
    contient("sujets_deux_moyennes(5, 1, {\"apparies\": vrai, \"sujets\": [10, 20]})", &["un seul nombre de paires"]);
    contient("sujets_deux_proportions(0.1, 0.2, {\"puissance\": 90})", &["90 % ou 0.9"]);
    contient("sujets_deux_proportions(0.1, 0.2, {\"puissance\": 4 %})", &["plus grande que « alpha »"]);
    contient("sujets_deux_proportions(0.1, 0.2, {\"ratio\": 0})", &["de 0.01 à 100"]);
    contient("sujets_deux_proportions(0.1, 0.2, {\"bilateral\": 1})", &["vrai ou faux"]);
    contient("sujets_deux_survies(0.4, 0.3, {\"rapport\": -1})", &["plus grand que 0"]);
    contient("sujets_deux_survies(0.4, 0.3, {\"rapport\": 1})", &["rapport 1"]);
    contient("sujets_deux_survies(0.4, 0.3, {\"methode\": \"cox\"})", &["\"schoenfeld\" ou \"freedman\""]);
    contient("sujets_deux_survies(0.4, 1)", &["bornes exclues"]);
}

// ─── Les pages ───────────────────────────────────────────────────────────

/// Ancre d'un titre, comme GitHub la fabrique.
fn ancre(titre: &str) -> String {
    titre.to_lowercase().chars().filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_')).map(|c| if c == ' ' { '-' } else { c }).collect()
}

/// Chaque page commence par son titre, chaque lien interne mène à un titre,
/// et l'accueil présente chaque fonction.
#[test]
fn pages_completes() {
    let racine = env!("CARGO_MANIFEST_DIR");
    let lire = |f: &str| std::fs::read_to_string(format!("{racine}/{f}")).unwrap_or_else(|_| panic!("{f} introuvable"));
    let pages = ["MEDECINE.md", "BIOSTATISTIQUE.md", "EPIDEMIOLOGIE.md", "PHYSIOLOGIE.md"];
    for page in pages {
        let texte = lire(page);
        assert!(texte.starts_with("# Médecine en Fari"), "{page} commence par « {} »", texte.lines().next().unwrap_or_default());
        assert!(texte.contains("pas un outil de soin"), "{page} : avertissement absent");
        for lien in texte.split("](").skip(1).filter_map(|r| r.split(')').next()) {
            let Some((cible, but)) = lien.split_once('#').filter(|_| !lien.starts_with("http")) else { continue };
            let cible = if cible.is_empty() { page } else { cible };
            assert!(lire(cible).lines().any(|l| l.starts_with('#') && ancre(l.trim_start_matches('#').trim()) == but), "{page} : aucun titre pour {lien}");
        }
    }
    let accueil = lire("MEDECINE.md");
    for l in lire("src/science/medecine/api.rs").lines().filter_map(|l| l.trim().strip_prefix("(&[\"")) {
        let nom = l.split('"').next().unwrap_or_default();
        assert!(accueil.lines().any(|l| l.starts_with('|') && l.contains(&format!("`{nom}`"))), "MEDECINE.md : {nom} absent du tableau");
    }
}
