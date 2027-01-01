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

// ─── Lot 5 : épidémiologie ───────────────────────────────────────────────

/// Naissances d'enfants trisomiques dans le Michigan (Fleiss, dans Fay et
/// Feuer, 1997), selon l'âge de la mère ; une naissance compte pour 1 an.
const NAISSANCES: &str = "quet type <- [319933, 931318, 786511, 488235, 237863, 61313]
quet rang1 <- {\"cas\": [107, 141, 60, 40, 39, 25], \"personnes_temps\": [n * 1 an por cadhuna n in [230061, 329449, 114920, 39487, 14208, 3052]], \"population_type\": type}
quet rang5 <- {\"cas\": [0, 8, 63, 112, 262, 295], \"personnes_temps\": [n * 1 an por cadhuna n in [327, 30666, 123419, 149919, 104088, 34392]], \"population_type\": type}
";

/// Décès par cancer aux États-Unis en 1960 et 1940 (Selvin, dans la
/// documentation du paquet R epitools).
const CANCERS: &str = "quet d60 <- [141, 926, 1253, 1080, 1869, 4891, 14956, 30888, 41725, 26501, 5928]
quet p60 <- [1784033, 7065148, 15658730, 10482916, 9939972, 10563872, 9114202, 6850263, 4702482, 1874619, 330915]
quet d40 <- [45, 201, 320, 670, 1126, 3160, 9723, 17935, 22179, 13461, 2238]
quet t40 <- [n * 1 an por cadhuna n in [906897, 3794573, 10003544, 10629526, 9465330, 8249558, 7294330, 5022499, 2920220, 1019504, 142532]]
quet t60 <- [n * 1 an por cadhuna n in p60]
";

/// Admissions à Berkeley en 1973 (`UCBAdmissions` de R) : hommes admis et
/// refusés, femmes admises et refusées, dans six départements.
const BERKELEY: &str = "{\"A\": [[512, 313], [89, 19]], \"B\": [[353, 207], [17, 8]], \"C\": [[120, 205], [202, 391]], \"D\": [[138, 279], [131, 244]], \"E\": [[53, 138], [94, 299]], \"F\": [[22, 351], [24, 317]]}";

/// Pénicilline et lapins (Agresti, dans la documentation de R).
const LAPINS: &str = "[[[0, 6], [0, 5]], [[3, 3], [0, 6]], [[6, 0], [2, 4]], [[5, 1], [6, 0]], [[2, 0], [5, 0]]]";

/// Table de l'essai du paquet R PHEindicatormethods.
const MORTALITE: &str = "quet ages <- [0, 1, 5, 10, 15, 20, 25, 30, 35, 40, 45, 50, 55, 60, 65, 70, 75, 80, 85, 90]
quet deces <- [17, 9, 4, 8, 20, 15, 24, 33, 50, 71, 100, 163, 263, 304, 536, 872, 1390, 1605, 1936, 1937]
quet temps <- [n * 1 an por cadhuna n in [7060, 35059, 46974, 48489, 43219, 38561, 46009, 57208, 61435, 55601, 50209, 56416, 46411, 39820, 37978, 37039, 33288, 23306, 11936, 11936]]
";

const PETITE_TABLE: &str = "{\"ages\": [0, 20, 40, 60, 80], \"deces\": [30, 40, 120, 900, 2000], \"personnes_temps\": [20000 an, 25000 an, 24000 an, 20000 an, 9000 an]}";

/// Comme `valeurs`, après des définitions.
fn valeurs_avec(avant: &str, appel: &str, cles: &[&str]) -> Vec<String> {
    lignes(&format!("{avant}quet r <- {appel}\n{}", cles.iter().map(|c| format!("dist r[\"{c}\"]\n")).collect::<String>()))
}

#[test]
fn epidemio_taux_standardises_publies() {
    // Fay et Feuer (1997), tableau 1 : 92.3 (80.4 à 105.8) et 75.5 (67.7 à
    // 188.3) pour 100 000.
    let cles = ["taux", "intervalle", "taux_brut"];
    assert_eq!(valeurs_avec(NAISSANCES, "standardisation_directe(rang1)", &cles), ["0.0009230 a⁻¹", "[0.0008044 a⁻¹, 0.001058 a⁻¹]", "0.0005635 a⁻¹"]);
    assert_eq!(valeurs_avec(NAISSANCES, "standardisation_directe(rang5)", &cles), ["0.0007553 a⁻¹", "[0.0006770 a⁻¹, 0.001883 a⁻¹]", "0.001671 a⁻¹"]);
    assert_eq!(valeurs_avec(NAISSANCES, "standardisation_directe(rang5)", &["taux_tranches", "niveau"]),
        ["[0.000 a⁻¹, 0.0002609 a⁻¹, 0.0005105 a⁻¹, 0.0007471 a⁻¹, 0.002517 a⁻¹, 0.008578 a⁻¹]", "95 %"]);
    // Selvin : 139.25 (138.21 à 140.29) pour 100 000 en 1940, avec les âges
    // de 1960.
    assert_eq!(valeurs_avec(CANCERS, "standardisation_directe({\"cas\": d40, \"personnes_temps\": t40, \"population_type\": p60})", &cles),
        ["0.001393 a⁻¹", "[0.001382 a⁻¹, 0.001403 a⁻¹]", "0.001195 a⁻¹"]);
    // Et 0.83 fois les décès attendus avec les taux de 1960.
    assert_eq!(valeurs_avec(CANCERS, "standardisation_indirecte({\"cas\": d40, \"personnes_temps\": t40, \"cas_reference\": d60, \"temps_reference\": t60})",
        &["observes", "attendus", "rapport", "intervalle", "p_valeur", "taux_ajuste", "intervalle_taux_ajuste", "indefinis"]),
        ["71058", "85556.9", "0.830535", "[0.82444, 0.836665]", "0.0", "0.001379 a⁻¹", "[0.001369 a⁻¹, 0.001390 a⁻¹]", "[]"]);
    // R, poisson.test(137, 24.19893) : ouvriers du nickel au pays de Galles.
    assert_eq!(valeurs("standardisation_indirecte({\"cas\": 137, \"personnes_temps\": [2419893 an], \"taux_reference\": [1 / (100000 an)]})", &["attendus", "rapport", "intervalle", "p_valeur", "taux_ajuste"]),
        ["24.1989", "5.66141", "[4.75312, 6.69271]", "2.84523×10⁻⁵⁶", "nul"]);
}

#[test]
fn epidemio_comparer_taux_publies() {
    let cles = ["taux_exposes", "taux_non_exposes", "difference_taux", "intervalle_difference", "rapport_taux", "intervalle_rapport", "p_valeur"];
    let appel = |x1: &str, t1: &str, x2: &str, t2: &str| valeurs(&format!("comparer_taux({{\"cas_exposes\": {x1}, \"temps_exposes\": {t1}, \"cas_non_exposes\": {x2}, \"temps_non_exposes\": {t2}}})"), &cles);
    // R, poisson.test : cancers du poumon à Fredericia et dans trois villes.
    assert_eq!(appel("11", "800 an", "21", "3011 an"), ["0.01375 a⁻¹", "0.006974 a⁻¹", "0.006776 a⁻¹", "[-0.0003288 a⁻¹, 0.01791 a⁻¹]", "1.97149", "[0.858426, 4.27727]", "0.0796686"]);
    // Cancers du sein et radioscopies (Rothman et Greenland), dans statsmodels.
    assert_eq!(appel("41", "28010 an", "15", "19017 an"), ["0.001464 a⁻¹", "0.0007888 a⁻¹", "0.0006750 a⁻¹", "[3.398×10⁻⁵ a⁻¹, 0.001282 a⁻¹]", "1.85576", "[1.00568, 3.6093]", "0.040852"]);
}

#[test]
fn epidemio_impact_publie() {
    let appel = |e: [i32; 4], options: &str, cles: &[&str]| valeurs(&format!("mesures_impact({{\"cas_exposes\": {}, \"total_exposes\": {}, \"cas_non_exposes\": {}, \"total_non_exposes\": {}}}{options})", e[0], e[1], e[2], e[3]), cles);
    // epiR, chats et croquettes : 75 % chez les exposés, 54 % en tout.
    assert_eq!(appel([13, 2176, 5, 3354], "", &["mesure", "part_attribuable", "intervalle_attribuable", "part_population", "intervalle_population", "sujets_par_cas", "sens", "intervalle_sujets"]),
        ["risque relatif", "75.05 %", "[30.11 %, 91.09 %]", "54.20 %", "[3.614 %, 78.24 %]", "223.04", "un cas de plus", "[113.769, 768.403]"]);
    // CDC, leçon 3 : varicelle, 42.9 % sans vaccin et 11.8 % avec, 72 % évités.
    assert_eq!(appel([18, 152, 3, 7], "", &["part_evitee", "intervalle_evitee", "sujets_par_cas", "sens", "intervalle_sujets"]), ["72.37 %", "[27.90 %, 89.41 %]", "3.22424", "un cas de moins", "[1.57758, 30.3006]"]);
    // epiR, poids de naissance et tabac.
    assert_eq!(appel([30, 74, 29, 115], "", &["part_attribuable", "part_population", "intervalle_population"]), ["37.80 %", "19.22 %", "[-0.2129 %, 34.88 %]"]);
    // Levin : la part d'exposés de la population est connue.
    assert_eq!(appel([30, 200, 12, 200], ", {\"part_exposee\": 30 %}", &["part_attribuable", "part_population", "intervalle_population", "sujets_par_cas"]), ["60.00 %", "31.03 %", "[8.711 %, 52.89 %]", "11.1111"]);
    // Cas-témoins : le rapport de cotes, et pas de nombre de sujets.
    let r = appel([26, 273, 44, 1046], ", {\"etude\": \"cas-temoins\"}", &["mesure", "part_attribuable", "intervalle_attribuable", "part_population", "intervalle_population", "sujets_par_cas", "indefinis"]);
    assert_eq!(r[..6], ["rapport de cotes", "58.28 %", "[30.92 %, 74.81 %]", "21.65 %", "[5.992 %, 34.70 %]", "nul"]);
    assert!(r[6].contains("cas-témoins ne donne pas les risques"), "{r:?}");
}

#[test]
fn epidemio_mantel_haenszel_publie() {
    // R, mantelhaen.test : 0.9047 (0.7719 à 1.0603), khi-deux corrigé
    // 1.4269, p = 0.2323.
    assert_eq!(valeurs(&format!("mantel_haenszel({BERKELEY})"), &["strates", "rapport_cotes", "intervalle_rapport_cotes", "khi2", "p_valeur", "khi2_corrige", "p_corrigee"]),
        ["[\"A\", \"B\", \"C\", \"D\", \"E\", \"F\"]", "0.904697", "[0.771907, 1.06033]", "1.52461", "0.216924", "1.42695", "0.232263"]);
    // Sans les départements, l'écart paraît bien plus grand.
    assert_eq!(valeurs(&format!("mantel_haenszel({BERKELEY})"), &["rapport_cotes_brut", "risque_relatif_brut", "rapports_cotes_strates", "homogeneite", "ddl_homogeneite", "p_homogeneite"]),
        ["1.84108", "1.46664", "[0.349212, 0.802501, 1.13306, 0.921284, 1.22163, 0.827873]", "18.8255", "5", "0.0020714"]);
    // R : 7 (1.026713 à 47.725133), khi-deux corrigé 3.9286, p = 0.04747.
    assert_eq!(valeurs(&format!("mantel_haenszel({LAPINS})"), &["strates", "rapport_cotes", "intervalle_rapport_cotes", "khi2_corrige", "p_corrigee", "homogeneite", "ddl_homogeneite", "p_homogeneite"]),
        ["[1, 2, 3, 4, 5]", "7.0", "[1.02671, 47.7251]", "3.92857", "0.0474723", "8.35832", "2", "0.0153114"]);
    // epiR, poids de naissance, tabac et origine : 3.09 (1.49 à 6.39) et 2.15
    // (1.29 à 3.58).
    assert_eq!(valeurs("mantel_haenszel([[[19, 33], [4, 40]], [[6, 4], [5, 11]], [[5, 7], [20, 35]]])", &["rapport_cotes", "intervalle_rapport_cotes", "risque_relatif", "intervalle_risque_relatif", "difference_risques", "intervalle_difference", "remarques", "indefinis"]),
        ["3.08638", "[1.49074, 6.38995]", "2.15139", "[1.29276, 3.58031]", "22.17 %", "[8.504 %, 35.84 %]", "[]", "[]"]);
}

#[test]
fn epidemio_table_de_mortalite_publiee() {
    let r = valeurs_avec(MORTALITE, "table_mortalite({\"ages\": ages, \"deces\": deces, \"personnes_temps\": temps})", &["esperance", "intervalle", "esperances", "remarques"]);
    assert_eq!(r[..2], ["80.17 a", "[79.88 a, 80.46 a]"]);
    assert_eq!(r[2], "[80.17 a, 79.36 a, 75.44 a, 70.47 a, 65.53 a, 60.68 a, 55.79 a, 50.93 a, 46.07 a, 41.25 a, 36.49 a, 31.83 a, 27.26 a, 22.97 a, 18.77 a, 14.96 a, 11.52 a, 8.619 a, 6.164 a, 6.162 a]");
    assert_eq!(r[3], "[]");
}

/// Recalculés avec NumPy et SciPy.
#[test]
fn epidemio_recalcules_hors_de_fari() {
    let petit = "{\"cas\": [5, 20], \"personnes_temps\": [9000 an, 4000 an], \"population_type\": [60000, 40000]}";
    assert_eq!(valeurs(&format!("standardisation_directe({petit})"), &["taux", "intervalle", "taux_brut", "taux_tranches"]), ["0.002333 a⁻¹", "[0.001503 a⁻¹, 0.003465 a⁻¹]", "0.001923 a⁻¹", "[0.0005556 a⁻¹, 0.005000 a⁻¹]"]);
    assert_eq!(valeurs(&format!("standardisation_directe({petit}, {{\"niveau\": 90 %}})"), &["intervalle", "niveau"]), ["[0.001616 a⁻¹, 0.003276 a⁻¹]", "90 %"]);
    let indirect = "{\"cas\": 25, \"personnes_temps\": [9000 an, 4000 an], \"cas_reference\": [50, 300], \"temps_reference\": [90000 an, 60000 an]}";
    assert_eq!(valeurs(&format!("standardisation_indirecte({indirect})"), &["attendus", "rapport", "intervalle", "p_valeur", "taux_brut", "taux_ajuste", "intervalle_taux_ajuste"]),
        ["25.0", "1.0", "[0.647147, 1.4762]", "1.0", "0.001923 a⁻¹", "0.002333 a⁻¹", "[0.001510 a⁻¹, 0.003444 a⁻¹]"]);
    assert_eq!(valeurs(&format!("table_mortalite({PETITE_TABLE})"), &["ages", "taux", "quotients", "survivants", "deces_table", "annees_vecues", "esperances", "bornes_basses", "bornes_hautes"]), [
        "[0 a, 20 a, 40 a, 60 a, 80 a]",
        "[0.001500 a⁻¹, 0.001600 a⁻¹, 0.005000 a⁻¹, 0.04500 a⁻¹, 0.2222 a⁻¹]",
        "[0.0295567, 0.0314961, 0.0952381, 0.62069, 1.0]",
        "[100000.0, 97044.3, 93987.8, 85036.6, 32255.3]",
        "[2955.67, 3056.51, 8951.22, 52781.3, 32255.3]",
        "[1970440.0, 1910320.0, 1790240.0, 1172920.0, 145149.0]",
        "[69.89 a, 51.71 a, 33.07 a, 15.50 a, 4.500 a]",
        "[68.98 a, 51.05 a, 32.54 a, 15.13 a, 4.303 a]",
        "[70.80 a, 52.38 a, 33.60 a, 15.87 a, 4.697 a]",
    ]);
}

/// Des fonctions différentes disent la même chose du même calcul.
#[test]
fn epidemio_coherence() {
    // Une seule tranche : l'incidence ordinaire, avec le même intervalle.
    let r = lignes("quet s <- standardisation_directe({\"cas\": [16], \"personnes_temps\": [6400 an], \"population_type\": [1]})\nquet i <- incidence(16, 6400 an)\ndist s[\"taux\"] == i[\"taux\"]\ndist [s[\"intervalle\"], i[\"intervalle\"]]");
    assert_eq!(r, ["vrai", "[[0.001429 a⁻¹, 0.004060 a⁻¹], [0.001429 a⁻¹, 0.004060 a⁻¹]]"]);
    // Une seule strate : les mesures de comparer_risques.
    let r = lignes("quet m <- mantel_haenszel([[[26, 247], [44, 1002]]])\nquet c <- comparer_risques({\"cas_exposes\": 26, \"total_exposes\": 273, \"cas_non_exposes\": 44, \"total_non_exposes\": 1046})\npor cadhuna k in [\"rapport_cotes\", \"intervalle_rapport_cotes\", \"risque_relatif\", \"intervalle_risque_relatif\", \"difference_risques\"]\n    dist texte(m[k]) == texte(c[k])\nci fine\ndist m[\"rapport_cotes_brut\"] == m[\"rapport_cotes\"]");
    assert_eq!(r, ["vrai"; 6]);
    // La même strate avec les noms de comparer_risques.
    assert_eq!(une("mantel_haenszel([{\"cas_exposes\": 26, \"total_exposes\": 273, \"cas_non_exposes\": 44, \"total_non_exposes\": 1046}])[\"rapport_cotes\"]"), "2.39713");
    // Le khi-deux de Mantel et Haenszel sur une strate : Pearson × (n − 1)/n.
    assert_eq!(une("arrondir(mantel_haenszel([[[26, 247], [44, 1002]]])[\"khi2\"] * 1319 / 1318 - test_khi2([[26, 247], [44, 1002]])[\"khi2\"], 4)"), "0.0");
}

#[test]
fn epidemio_unites() {
    // Des jours ou des années : le même calcul.
    let r = lignes("quet a <- comparer_taux({\"cas_exposes\": 11, \"temps_exposes\": 800 an, \"cas_non_exposes\": 21, \"temps_non_exposes\": 3011 * 365.25 * 1 j})\ndist a[\"taux_non_exposes\"]\ndist a[\"p_valeur\"]");
    assert_eq!(r, ["0.006974 a⁻¹", "0.0796686"]);
    let r = lignes(&format!("quet t <- table_mortalite({PETITE_TABLE})\nquet v <- table_mortalite({{\"ages\": [0 an, 20 an, 40 an, 60 an, 80 an], \"deces\": [30, 40, 120, 900, 2000], \"personnes_temps\": [n * 365.25 * 1 j por cadhuna n in [20000, 25000, 24000, 20000, 9000]]}})\ndist [t[\"esperance\"], v[\"esperance\"]]"));
    assert_eq!(r, ["[69.89 a, 69.89 a]"]);
    contient("comparer_taux({\"cas_exposes\": 11, \"temps_exposes\": 800, \"cas_non_exposes\": 21, \"temps_non_exposes\": 3011 an})", &["n'ont pas d'unité", "6400 an"]);
    contient("comparer_taux({\"cas_exposes\": 11, \"temps_exposes\": 800 m, \"cas_non_exposes\": 21, \"temps_non_exposes\": 3011 an})", &["reçu 800 m"]);
    contient("standardisation_directe({\"cas\": [5, 20], \"personnes_temps\": [9000, 4000], \"population_type\": [6, 4]})", &["tranche 1", "n'ont pas d'unité", "n * 1 an por cadhuna"]);
    contient("standardisation_directe({\"cas\": [5, 20], \"personnes_temps\": [9000 an, 4000 an], \"population_type\": [6 kg, 4 kg]})", &["sans unité"]);
    contient("standardisation_indirecte({\"cas\": 25, \"personnes_temps\": [9000 an], \"taux_reference\": [0.001]})", &["tranche 1", "12 / (1000 an)"]);
    contient("standardisation_indirecte({\"cas\": 25, \"personnes_temps\": [9000 an], \"taux_reference\": [5 an]})", &["12 / (1000 an)"]);
    contient("table_mortalite({\"ages\": [0 m, 20 m], \"deces\": [1, 2], \"personnes_temps\": [10000 an, 10000 an]})", &["des âges en années"]);
    contient("mesures_impact({\"cas_exposes\": 30, \"total_exposes\": 200, \"cas_non_exposes\": 12, \"total_non_exposes\": 200}, {\"part_exposee\": 30})", &["30 % ou 0.3"]);
}

/// Cases à zéro : `nul` et la raison, ou une erreur ; jamais de correction.
#[test]
fn epidemio_cas_limites() {
    let taux = |x1: i32, x2: i32, cles: &[&str]| valeurs(&format!("comparer_taux({{\"cas_exposes\": {x1}, \"temps_exposes\": 100 an, \"cas_non_exposes\": {x2}, \"temps_non_exposes\": 100 an}})"), cles);
    assert_eq!(taux(0, 5, &["rapport_taux", "intervalle_rapport", "intervalle_difference", "p_valeur", "indefinis"]), ["0.0", "[0.0, 1.09128]", "[-0.1171 a⁻¹, -0.002082 a⁻¹]", "0.0625", "[]"]);
    let r = taux(5, 0, &["rapport_taux", "intervalle_rapport", "p_valeur", "indefinis"]);
    assert_eq!(r[..3], ["nul", "nul", "0.0625"]);
    assert!(r[3].contains("de 0.916356 à l'infini"), "{r:?}");
    let r = taux(0, 0, &["rapport_taux", "p_valeur", "difference_taux", "indefinis"]);
    assert!(r[0] == "nul" && r[1] == "1.0" && r[2] == "0.000 a⁻¹" && r[3].contains("aucun cas dans les deux groupes"), "{r:?}");
    contient("comparer_taux({\"cas_exposes\": 0, \"temps_exposes\": 0 an, \"cas_non_exposes\": 1, \"temps_non_exposes\": 1 an})", &["aucune personne suivie chez les exposés"]);
    // Aucun cas : 0, avec une borne haute.
    assert_eq!(valeurs("standardisation_directe({\"cas\": [0, 0], \"personnes_temps\": [9000 an, 4000 an], \"population_type\": [60000, 40000]})", &["taux", "intervalle"]), ["0.000 a⁻¹", "[0.000 a⁻¹, 0.0003689 a⁻¹]"]);
    assert_eq!(valeurs("standardisation_indirecte({\"cas\": 0, \"personnes_temps\": [9000 an, 4000 an], \"cas_reference\": [50, 300], \"temps_reference\": [90000 an, 60000 an]})", &["rapport", "intervalle", "p_valeur"]), ["0.0", "[0.0, 0.147555]", "3.36972×10⁻¹¹"]);
    contient("standardisation_indirecte({\"cas\": 3, \"personnes_temps\": [9000 an], \"cas_reference\": [0], \"temps_reference\": [1000 an]})", &["aucun cas attendu"]);
    // L'intervalle de la différence de risques contient 0.
    let impact = |e: [i32; 4], options: &str, cles: &[&str]| valeurs(&format!("mesures_impact({{\"cas_exposes\": {}, \"total_exposes\": {}, \"cas_non_exposes\": {}, \"total_non_exposes\": {}}}{options})", e[0], e[1], e[2], e[3]), cles);
    let r = impact([15, 100, 20, 100], "", &["sujets_par_cas", "sens", "intervalle_sujets", "indefinis"]);
    assert_eq!(r[..3], ["20.0", "un cas de moins", "nul"]);
    assert!(r[3].contains("un cas de moins pour 6.43 exposés à un cas de plus pour 17.76 exposés, en passant par l'infini"), "{r:?}");
    let r = impact([5, 50, 0, 50], "", &["part_attribuable", "part_evitee", "part_population", "intervalle_population", "indefinis"]);
    assert!(r[..4] == ["nul", "nul", "100.0 %", "nul"] && r[4].contains("risque relatif indéfini"), "{r:?}");
    let r = impact([0, 50, 5, 50], "", &["part_attribuable", "part_evitee", "indefinis"]);
    assert!(r[..2] == ["nul", "100.0 %"] && r[2].contains("aucun cas chez les exposés"), "{r:?}");
    let r = impact([0, 50, 0, 50], "", &["part_population", "sujets_par_cas", "indefinis"]);
    assert!(r[..2] == ["nul", "nul"] && r[2].contains("les deux risques sont égaux"), "{r:?}");
    let r = impact([5, 50, 0, 50], ", {\"etude\": \"cas-témoins\"}", &["part_attribuable", "indefinis"]);
    assert!(r[0] == "nul" && r[1].contains("rapport de cotes indéfini"), "{r:?}");
    // Strates qui ne renseignent pas.
    let r = valeurs(&format!("mantel_haenszel({LAPINS})"), &["remarques", "rapports_cotes_strates"]);
    assert!(r[0].contains("strate 1") && r[0].contains("strate 5") && !r[0].contains("strate 2"), "{r:?}");
    assert_eq!(r[1], "[nul, nul, nul, 0.0, nul]");
    let r = valeurs("mantel_haenszel([[[5, 5], [0, 10]], [[3, 7], [0, 10]]])", &["rapport_cotes", "risque_relatif", "difference_risques", "khi2", "homogeneite", "indefinis"]);
    assert!(r[0] == "nul" && r[1] == "nul" && r[2] == "40.00 %" && r[3] != "nul" && r[4] == "nul", "{r:?}");
    assert!(r[5].contains("rapport de cotes commun indéfini") && r[5].contains("test d'homogénéité indéfini"), "{r:?}");
    contient("mantel_haenszel([[[0, 0], [0, 0]], [[3, 7], [0, 10]]])", &["strate 1", "la retirer"]);
    contient("mantel_haenszel([[[3, 4], [0, 0]], [[3, 7], [0, 0]]])", &["groupe des non exposés"]);
    // Table de mortalité : aucun décès dans une tranche fermée, ou tous.
    let r = valeurs("table_mortalite({\"ages\": [0, 1, 5, 20], \"deces\": [5, 0, 2, 40], \"personnes_temps\": [1000 an, 4000 an, 9000 an, 2000 an]})", &["quotients", "esperances", "intervalle"]);
    assert_eq!(r, ["[0.0049776, 0.0, 0.00332779, 1.0]", "[69.46 a, 68.81 a, 64.81 a, 50.00 a]", "[54.09 a, 84.83 a]"]);
    let r = valeurs("table_mortalite({\"ages\": [0, 50, 60], \"deces\": [10, 900, 5], \"personnes_temps\": [5000 an, 1000 an, 100 an]})", &["quotients", "survivants", "esperances", "remarques"]);
    assert!(r[0].ends_with("1.0, 1.0]") && r[1].ends_with("0.0]") && r[2].ends_with("nul]") && r[3].contains("tranche 2"), "{r:?}");
    let r = valeurs("table_mortalite({\"ages\": [0, 50], \"deces\": [10, 50], \"personnes_temps\": [3000 an, 1000 an]})", &["remarques"]);
    assert!(r[0].contains("4000 personnes-années en tout, moins de 5000"), "{r:?}");
    contient("table_mortalite({\"ages\": [0, 50], \"deces\": [10, 0], \"personnes_temps\": [5000 an, 1000 an]})", &["aucun décès dans la dernière tranche"]);
}

#[test]
fn epidemio_erreurs_claires() {
    contient("standardisation_directe([1, 2])", &["données nommées attendues", "\"population_type\""]);
    contient("standardisation_directe({\"cas\": [5, 20], \"personnes_temps\": [9000 an, 4000 an]})", &["« population_type » manque"]);
    contient("standardisation_directe({\"cas\": [5, 20, 3], \"personnes_temps\": [9000 an, 4000 an], \"population_type\": [6, 4]})", &["3 valeurs dans « cas » et 2 dans « personnes_temps »", "une par tranche d'âge"]);
    contient("standardisation_directe({\"cas\": [5, 20], \"personnes_temps\": [9000 an, 0 an], \"population_type\": [6, 4]})", &["tranche 2", "aucune personne suivie"]);
    contient("standardisation_directe({\"cas\": [5, 20], \"personnes_temps\": [9000 an, 4000 an], \"population_type\": [0, 0]})", &["tous les poids sont nuls"]);
    contient("standardisation_directe({\"cas\": [5, 20], \"personnes_temps\": [9000 an, 4000 an], \"population_type\": [6, -4]})", &["tranche 2", "positif"]);
    contient("standardisation_indirecte({\"cas\": 25, \"personnes_temps\": [9000 an]})", &["« cas_reference » manque"]);
    contient("standardisation_indirecte({\"cas\": 25, \"personnes_temps\": [9000 an], \"cas_reference\": [5]})", &["« temps_reference » manque"]);
    contient("standardisation_indirecte({\"cas\": 25, \"personnes_temps\": [9000 an], \"cas_reference\": [5], \"taux_reference\": [1 / (1000 an)]})", &["pas les deux"]);
    contient("comparer_taux({\"cas_exposes\": 1.5, \"temps_exposes\": 1 an, \"cas_non_exposes\": 21, \"temps_non_exposes\": 1 an})", &["nombre entier"]);
    let impact = "{\"cas_exposes\": 30, \"total_exposes\": 200, \"cas_non_exposes\": 12, \"total_non_exposes\": 200}";
    contient(&format!("mesures_impact({impact}, {{\"etude\": \"essai\"}})"), &["\"cohorte\" ou \"cas-temoins\""]);
    contient("mesures_impact({\"cas_exposes\": 30, \"total_exposes\": 20, \"cas_non_exposes\": 12, \"total_non_exposes\": 200})", &["dépasse"]);
    contient("mantel_haenszel([[[19, 33], [4, 40]], [[6, 4, 1], [5, 11, 1]]])", &["strate 2", "2 colonnes"]);
    contient("mantel_haenszel({\"jeunes\": [[19, 33], [4, -40]]})", &["strate « jeunes »", "négatif"]);
    contient("mantel_haenszel([[19, 33], [4, 40]])", &["strate 1"]);
    contient("table_mortalite({\"ages\": [0, 20, 10], \"deces\": [1, 2, 3], \"personnes_temps\": [10000 an, 10000 an, 10000 an]})", &["10 vient après 20"]);
    contient("table_mortalite({\"ages\": [0], \"deces\": [1], \"personnes_temps\": [10000 an]})", &["au moins 2 tranches"]);
    contient("table_mortalite({\"ages\": [0, 200], \"deces\": [1, 2], \"personnes_temps\": [10000 an, 10000 an]})", &["de 0 à 150 ans"]);
    contient("table_mortalite({\"ages\": [0, 20], \"deces\": [1, 2], \"personnes_temps\": [10000 an, 10000 an]}, {\"fractions\": [0.1, 0.5]})", &["une par tranche fermée, soit 1, reçu 2"]);
}

#[test]
fn epidemio_nombres_seulement() {
    let r = lignes(&format!("{NAISSANCES}{MORTALITE}dist standardisation_directe(rang5)\ndist mantel_haenszel({BERKELEY})\ndist mesures_impact({{\"cas_exposes\": 18, \"total_exposes\": 152, \"cas_non_exposes\": 3, \"total_non_exposes\": 7}})\ndist table_mortalite({{\"ages\": ages, \"deces\": deces, \"personnes_temps\": temps}})\ndist comparer_taux({{\"cas_exposes\": 11, \"temps_exposes\": 800 an, \"cas_non_exposes\": 21, \"temps_non_exposes\": 3011 an}})")).join("\n").to_lowercase();
    for mot in ["significati", "conclusion", "efficace", "dangereu", "cause", "protég", "traiter", "confusion"] {
        assert!(!r.contains(mot), "« {mot} » dans\n{r}");
    }
}

// ─── Lot 6 : respiration ─────────────────────────────────────────────────

#[test]
fn respiration_exemples_publies() {
    // Binks (2022), chapitre 14 : 150 − 40/0.8 = 100 mmHg, en arrondissant
    // la pression inspirée (149.73).
    assert_eq!(une("air_alveolaire(40 mmHg, {\"formule\": \"simple\"})"), "99.73 mmHg");
    // Binks, chapitre 15 : 20, 18 et 14 mL d'oxygène, soit un tiers.
    assert_eq!(une("shunt_pulmonaire(20 mL/dL, 18 mL/dL, 14 mL/dL)"), "33.33 %");
    // Binks, équation 3.3 : 150 mL d'espace mort, même ventilation par
    // minute, 3500 contre 2000 mL utiles.
    assert_eq!(valeurs("espace_mort(500 mL, 40 mmHg, 28 mmHg, {\"frequence\": 10 min⁻¹})", &["fraction", "volume", "ventilation_minute", "ventilation_alveolaire"]),
        ["30.00 %", "150 mL", "5 L/min", "3.5 L/min"]);
    assert_eq!(valeurs("espace_mort(250 mL, 40 mmHg, 16 mmHg, {\"frequence\": 20 min⁻¹})", &["volume", "ventilation_minute", "ventilation_alveolaire"]), ["150 mL", "5 L/min", "2 L/min"]);
    // Grinnan et Truwit (2005) : 0.5 L pour 25 − 5 cmH2O.
    assert_eq!(une("compliance(0.5 L, 25 cmH2O - 5 cmH2O)"), "25 mL/cmH2O");
    // Severinghaus (1979), équation 1 : écart de moins de 0.4 point avec le
    // modèle de Dash et al. (2016), de 1 à 700 mmHg.
    assert_eq!(une("max([abs(saturation_oxygene(p * 1 mmHg) / (1 %) - 100 / (23400 / (p ** 3 + 150 * p) + 1)) por cadhuna p in intervalle(1, 701)]) < 0.4"), "vrai");
    // P50 = 26.8 mmHg dans les conditions habituelles (Dash et al.).
    assert_eq!(une("saturation_oxygene(26.8 mmHg)"), "50.00 %");
}

/// mpmath, 25 chiffres.
#[test]
fn respiration_recalculee_hors_de_fari() {
    for (appel, attendu) in [
        ("100 mmHg", "97.617 %"),
        ("40 mmHg", "75.189 %"),
        ("10 mmHg", "9.6075 %"),
        ("400 mmHg", "99.951 %"),
        ("40 mmHg, {\"ph\": 7.2}", "66.675 %"),
        ("40 mmHg, {\"pression_co2\": 60 mmHg}", "70.128 %"),
        ("40 mmHg, {\"temperature\": 40 °C}", "65.961 %"),
        ("40 mmHg, {\"dpg\": 6 mM}", "73.175 %"),
        ("30 mmHg, {\"ph\": 7.1, \"pression_co2\": 70 mmHg, \"temperature\": 39.5 °C, \"dpg\": 5.5 mM}", "24.981 %"),
        ("95 mmHg, {\"temperature\": 303.15 K}", "99.008 %"),
    ] {
        assert_eq!(une(&format!("saturation_oxygene({appel}).chiffres(5)")), attendu, "{appel}");
    }
    assert_eq!(une("air_alveolaire(40 mmHg)"), "101.83 mmHg");
    assert_eq!(une("air_alveolaire(28 mmHg, {\"pression\": 523 mmHg})"), "66.43 mmHg");
    assert_eq!(une("air_alveolaire(40 mmHg, {\"fraction_oxygene\": 100 %})"), "673 mmHg");
    assert_eq!(une("contenu_oxygene(15 g/dL, 98 %, 100 mmHg)"), "19.998 mL/dL");
    assert_eq!(une("contenu_oxygene(15 g/dL, 0.75, 40 mmHg, {\"pouvoir\": 1.39 mL/g, \"solubilite\": 0.0031 mL/dL/mmHg})"), "15.7615 mL/dL");
}

/// L'azote n'est ni pris ni rendu : ce bilan redonne la formule complète.
#[test]
fn respiration_coherence() {
    let r = lignes("quet f <- 0.3
quet co2 <- 45
quet q <- 0.85
quet o2 <- air_alveolaire(45 mmHg, {\"fraction_oxygene\": f, \"quotient\": q}) / (1 mmHg)
quet azote <- 713 - co2 - o2
# Pour 1 volume inspiré, l'azote dit combien de volume est expiré.
quet expire <- (1 - f) * 713 / azote
dist abs(expire * co2 / (f * 713 - expire * o2) - q) < 0.000000001
# Échanges égaux (quotient 1) : les deux formules se rejoignent.
quet un <- {\"quotient\": 1}
dist abs(air_alveolaire(60 mmHg, un) - air_alveolaire(60 mmHg, {\"quotient\": 1, \"formule\": \"simple\"})) < 0.000000001 mmHg
# Deux élastiques en série : poumon et cage thoracique.
quet poumon <- compliance(400 mL, 2 cmH2O)
quet cage <- compliance(400 mL, 2 cmH2O)
dist poumon * cage / (poumon + cage)
dist contenu_oxygene(15 g/dL, 0 %, 100 mmHg)
dist saturation_oxygene(0 mmHg) == 0 %");
    assert_eq!(r, ["vrai", "vrai", "100 mL/cmH2O", "0.3 mL/dL", "vrai"]);
}

#[test]
fn respiration_unites() {
    let r = lignes("dist 1 cmH2O en Pa
dist 10 cmH2O en mmHg
dist (1 kPa en cmH2O).chiffres(4)
dist 25 mL/cmH2O en L/kPa
dist air_alveolaire(5.33 kPa).chiffres(4)
dist air_alveolaire(5.33 kPa, {\"pression\": 1013 hPa, \"vapeur\": 6.27 kPa}).chiffres(4)
dist saturation_oxygene(13.3322387415 kPa)
dist contenu_oxygene(150 g/L, 98 %, 100 mmHg)
dist compliance(500 ± 10 mL, 20 ± 1 cmH2O)
dist shunt_pulmonaire(200 mL/L, 18 mL/dL, 14 mL/dL)
dist espace_mort(0.5 L, 5 kPa, 3.5 kPa)[\"volume\"]");
    assert_eq!(r, ["98.0665 Pa", "7.35559135277 mmHg", "10.20 cmH2O", "0.254929053244 L/kPa", "13.58 kPa", "13.57 kPa", "97.62 %", "19.998 mL/dL", "(25.0 ± 1.3) mL/cmH2O", "33.33 %", "0.15 L"]);
}

#[test]
fn respiration_erreurs_claires() {
    for (src, attendus) in [
        ("air_alveolaire(40)", &["la pression de CO₂", "avec son unité", "40 mmHg"][..]),
        ("air_alveolaire(40 kPa)", &["hors des bornes", "40 mmHg ?"]),
        ("air_alveolaire(40 mmHg, {\"fraction_oxygene\": 21})", &["21 %", "0.21"]),
        ("air_alveolaire(40 mmHg, {\"formule\": \"courte\"})", &["« courte »", "complete", "simple"]),
        ("air_alveolaire(200 mmHg)", &["impossible", "pas assez d'oxygène"]),
        ("air_alveolaire(40 mmHg, {\"quotient\": 0})", &["quotient", "0.3 à 3"]),
        ("air_alveolaire(40 mmHg, {\"fio2\": 0.21, \"fraction_oxygene\": 0.3})", &["deux fois"]),
        ("saturation_oxygene(98 %)", &["la pression d'oxygène", "mmHg"]),
        ("saturation_oxygene(100 mmHg, {\"ph\": 74})", &["pH", "6.5 à 8.5"]),
        ("saturation_oxygene(100 mmHg, {\"temperature\": 37 K})", &["hors des bornes", "37 °C ?"]),
        ("contenu_oxygene(15, 98 %, 100 mmHg)", &["hémoglobine", "avec son unité", "15 g/dL"]),
        ("contenu_oxygene(150 g/dL, 98 %, 100 mmHg)", &["hors des bornes", "150 g/L ?"]),
        ("contenu_oxygene(15 g/dL, 98, 100 mmHg)", &["saturation", "98 %"]),
        ("contenu_oxygene(15 g/dL, 98 %)", &["la pression d'oxygène", "rien"]),
        ("espace_mort(500 mL, 28 mmHg, 40 mmHg)", &["40 mmHg", "dépasse", "28 mmHg", "s'écrit en premier"]),
        ("espace_mort(500 L, 40 mmHg, 28 mmHg)", &["hors des bornes", "500 mL ?"]),
        ("shunt_pulmonaire(18 mL/dL, 20 mL/dL, 14 mL/dL)", &["capillaire", "artériel", "veineux"]),
        ("shunt_pulmonaire(14 mL/dL, 14 mL/dL, 14 mL/dL)", &["indéfini"]),
        ("shunt_pulmonaire(20, 18, 14)", &["avec son unité", "20 mL/dL"]),
        ("compliance(500 mL, 0 cmH2O)", &["différence de pression"]),
        ("compliance(20 cmH2O, 500 mL)", &["la variation de volume", "pression"]),
        ("compliance(500 mL, 20 cmH2O, 3)", &["en trop"]),
    ] {
        contient(src, attendus);
    }
}

#[test]
fn respiration_nombres_seulement() {
    let r = une("espace_mort(500 mL, 40 mmHg, 10 mmHg, {\"frequence\": 40 min⁻¹})").to_lowercase();
    for mot in ["normal", "anormal", "grave", "malade", "risque", "conseil"] {
        assert!(!r.contains(mot), "{mot} : {r}");
    }
}

// ─── Lot 7 : circulation ─────────────────────────────────────────────────

#[test]
fn circulation_exemples_publies() {
    // OpenStax, 19.4 : 70 mL éjectés, 75 battements par minute, 5.25 L/min ;
    // fraction moyenne de 58 %.
    assert_eq!(valeurs("ejection_coeur(120 mL, 50 mL, {\"frequence\": 75 min⁻¹})", &["volume", "fraction", "debit"]), ["70 mL", "58.33 %", "5.25 L/min"]);
    // Sigurdsson et Lindberg (2020) : VO₂ = Q × (CaO₂ − CvO₂), à l'envers.
    assert_eq!(une("debit_fick(250 mL/min, 20 mL/dL, 15 mL/dL)"), "5 L/min");
    // OpenStax, 20.2 : débit = différence de pression / résistance.
    assert_eq!(une("resistance_vasculaire(93 mmHg, 3 mmHg, 5 L/min)"), "18 mmHg·min/L");
    // Zhang et al. (2011), équations 2 et 3 : la paroi mince surestime.
    assert_eq!(lignes("quet mince <- {\"paroi\": \"mince\"}
quet p <- tension_paroi(120 mmHg, 25 mm, 10 mm)
dist p.chiffres(6)
dist tension_paroi(120 mmHg, 25 mm, 10 mm, mince).chiffres(6)
# h/r = 0.22 : rapport de 1 + 0.22/2.
dist tension_paroi(2 kPa, 100 mm, 22 mm, mince) / tension_paroi(2 kPa, 100 mm, 22 mm)"), ["16.6653 kPa", "19.9984 kPa", "1.11"]);
}

#[test]
fn circulation_coherence() {
    // Équilibre des forces : pression sur le creux, tension dans la paroi.
    assert_eq!(lignes("quet t <- tension_paroi(16 kPa, 2.5 cm, 1 cm)
quet creux <- (2.5 cm) ** 2
quet paroi <- (3.5 cm) ** 2 - (2.5 cm) ** 2
dist abs(t * paroi / creux - 16 kPa) < 0.000001 kPa
quet v <- tension_paroi(100 mmHg, 12.5 mm, 2 mm, {\"forme\": \"cylindre\"})
dist v.chiffres(4)
dist abs(v * 2 * 2 mm / (2 * 12.5 mm) - 100 mmHg) < 0.000001 mmHg
# Le débit par Fick, la résistance puis la pression se suivent.
quet q <- debit_fick(260 mL/min, contenu_oxygene(15 g/dL, 98 %, 95 mmHg), contenu_oxygene(15 g/dL, 73 %, 39 mmHg))
dist abs(resistance_vasculaire(95 mmHg, 5 mmHg, q) * q - 90 mmHg) < 0.000001 mmHg
# Deux résistances en parallèle : le débit se partage.
quet a <- resistance_vasculaire(93 mmHg, 3 mmHg, 2 L/min)
quet b <- resistance_vasculaire(93 mmHg, 3 mmHg, 3 L/min)
dist 1 / (1 / a + 1 / b)"), ["vrai", "83.33 kPa", "vrai", "vrai", "18 mmHg·min/L"]);
}

#[test]
fn circulation_unites() {
    let r = lignes("dist (resistance_vasculaire(93 mmHg, 3 mmHg, 5 L/min) en dyn·s·cm⁻⁵).chiffres(4)
dist resistance_vasculaire(12.4 kPa, 0.4 kPa, 5 L/min).chiffres(4)
dist resistance_vasculaire(93 mmHg, 3 mmHg, 83.3333333333 mL/s).chiffres(4)
dist debit_fick(0.25 L/min, 200 mL/L, 15 mL/dL)
dist ejection_coeur(0.12 L, 50 mL)[\"volume\"]
dist ejection_coeur(120 ± 5 mL, 50 ± 5 mL)[\"fraction\"]
dist tension_paroi(120 mmHg, 2.5 cm, 10 mm).chiffres(3)");
    assert_eq!(r, ["1440 dyn·s/cm⁵", "18.00 mmHg·min/L", "18.00 mmHg·min/L", "5 L/min", "0.07 L", "(58.3 ± 4.5) %", "16.7 kPa"]);
}

#[test]
fn circulation_erreurs_claires() {
    for (src, attendus) in [
        ("ejection_coeur(50 mL, 120 mL)", &["fin de remplissage", "plus petit", "s'écrit en premier"][..]),
        ("ejection_coeur(120, 50)", &["avec son unité", "120 mL"]),
        ("ejection_coeur(120 L, 50 mL)", &["hors des bornes", "120 mL ?"]),
        ("ejection_coeur(120 mL, 50 mL, {\"rythme\": 3})", &["« rythme » inconnu", "frequence"]),
        ("debit_fick(250 mL/min, 15 mL/dL, 20 mL/dL)", &["veineux", "dépasse", "artériel"]),
        ("debit_fick(250 mL/min, 20 mL/dL, 20 mL/dL)", &["indéfini"]),
        ("debit_fick(250 mL, 20 mL/dL, 15 mL/dL)", &["la consommation d'oxygène", "volume"]),
        ("debit_fick(250 L/min, 20 mL/dL, 15 mL/dL)", &["hors des bornes", "250 mL/min ?"]),
        ("resistance_vasculaire(3 mmHg, 93 mmHg, 5 L/min)", &["sortie", "dépasse", "s'écrit en premier"]),
        ("resistance_vasculaire(93 mmHg, 3 mmHg, 0 L/min)", &["le débit"]),
        ("resistance_vasculaire(93, 3, 5)", &["avec son unité"]),
        ("tension_paroi(120 mmHg, 25 mm, 0 mm)", &["l'épaisseur"]),
        ("tension_paroi(120 mmHg, 25 m, 10 mm)", &["hors des bornes", "25 mm ?"]),
        ("tension_paroi(120 mmHg, 25 mm, 10 mm, {\"forme\": \"cube\"})", &["« forme »", "sphere", "cylindre", "cube"]),
        ("tension_paroi(120 mmHg, 25 mm, 10 mm, {\"paroi\": \"fine\"})", &["« paroi »", "epaisse", "mince"]),
        ("tension_paroi(120 mmHg, 25 mm)", &["l'épaisseur", "rien"]),
    ] {
        contient(src, attendus);
    }
}

// ─── Lot 8 : rein et liquides ────────────────────────────────────────────

#[test]
fn rein_exemples_publies() {
    // Robson (Sheffield), « Clearance & GFR » : 126 mL/min. Les deux
    // concentrations y sont imprimées à l'envers (5 × 15 / 42 = 1.8).
    assert_eq!(une("clairance(42 mM, 15 mL/min, 5 mM)"), "126 mL/min");
    // Même livre, « Example calculations » : 120.5 mL/min, sodium et
    // bicarbonate, 1.03 % et 1.00 % excrétés.
    assert_eq!(une("clairance(0.8 mM, 12.5 mL/min, 83 µM).chiffres(4)"), "120.5 mL/min");
    let cles = &["filtre", "excrete", "reabsorbe", "fraction_excretee", "fraction_reabsorbee", "sens"];
    assert_eq!(valeurs("reabsorption_renale(120.5 mL/min, 139 mM, 13.8 mM, 12.5 mL/min)", cles), ["16.7495 mmol/min", "0.1725 mmol/min", "16.577 mmol/min", "1.030 %", "98.97 %", "réabsorption"]);
    assert_eq!(valeurs("reabsorption_renale(120.5 mL/min, 25 mM, 2.4 mM, 12.5 mL/min)", &["filtre", "excrete", "reabsorbe"]), ["3.0125 mmol/min", "0.03 mmol/min", "2.9825 mmol/min"]);
    // OpenStax, 25.5 : plasma = sang × (1 − hématocrite), 19 % filtrés.
    assert_eq!(une("fraction_filtration(110 mL/min, 1050 mL/min, {\"hematocrite\": 45 %}).chiffres(2)"), "19 %");
    // OpenStax, 25.5 (glomérule, 55 − 15 − 30) et 20.3 (capillaire).
    assert_eq!(valeurs("echange_capillaire(55 mmHg, 15 mmHg, 30 mmHg, 0 mmHg)", &["pression_nette", "sens"]), ["10 mmHg", "filtration"]);
    assert_eq!(valeurs("echange_capillaire(35 mmHg, 0 mmHg, 25 mmHg, 0 mmHg)", &["pression_nette", "sens"]), ["10 mmHg", "filtration"]);
    assert_eq!(valeurs("echange_capillaire(18 mmHg, 0 mmHg, 25 mmHg, 0 mmHg)", &["pression_nette", "sens"]), ["-7 mmHg", "réabsorption"]);
    // OpenStax, Chemistry 2e, 11.4 : 0.30 M de glucose à 37 °C, 7.6 atm.
    assert_eq!(une("(pression_osmotique(0.30 M) en atm).chiffres(2)"), "7.6 atm");
    // Même chapitre : 10.0 g d'hémoglobine dans 0.500 L, 5.9 torr à 22 °C.
    assert_eq!(une("(pression_osmotique((20 g/L) / (62000 g/mol), {\"temperature\": 22 °C}) en Torr).chiffres(2)"), "5.9 Torr");
    // Binks, chapitre 12 : 7.4, 7.3, 7.4.
    assert_eq!(lignes("dist arrondir(ph_sang(24 mM, 40 mmHg), 2)
dist arrondir(ph_sang(24 mM, 50 mmHg), 2)
dist arrondir(ph_sang(30 mM, 50 mmHg), 2)"), ["7.4", "7.3", "7.4"]);
}

#[test]
fn rein_recalcule_hors_de_fari() {
    // mpmath, 30 chiffres.
    assert_eq!(lignes("dist pression_osmotique(1 mM).chiffres(6)
dist pression_osmotique(154 mM, {\"particules\": 2, \"coefficient\": 0.93}).chiffres(6)
# Nitta et al. (1981), équation du résumé.
dist pression_osmotique({\"albumine\": 4.5 g/dL, \"globulines\": 2.5 g/dL}).chiffres(5)
dist pression_osmotique({\"albumine\": 50 g/L}).chiffres(5)
dist arrondir(ph_sang(24 mM, 40 mmHg), 6)
dist arrondir(ph_sang(24 mM, 50 mmHg), 6)"), ["19.3421 mmHg", "5540.34 mmHg", "25.756 mmHg", "20.000 mmHg", "7.40103", "7.30412"]);
}

#[test]
fn rein_coherence() {
    assert_eq!(lignes("# Ce qui est filtré = ce qui est excrété + ce qui est réabsorbé.
quet r <- reabsorption_renale(120 mL/min, 5 mM, 40 mM, 1 mL/min)
dist abs(r[\"filtre\"] - r[\"excrete\"] - r[\"reabsorbe\"]) < 0.000001 mmol/min
# Fraction excrétée = clairance de la substance / débit de filtration.
dist abs(clairance(40 mM, 1 mL/min, 5 mM) / (120 mL/min) - r[\"fraction_excretee\"]) < 0.000001
# Plus excrété que filtré : le tube en a ajouté.
quet s <- reabsorption_renale(120 mL/min, 1 mM, 200 mM, 1 mL/min)
dist s[\"reabsorbe\"]
dist s[\"sens\"]
# Une masse par volume marche aussi.
dist reabsorption_renale(125 mL/min, 1 mg/mL, 0 mg/mL, 1 mL/min)[\"filtre\"]
# Débit à travers la paroi, et réflexion partielle.
quet e <- echange_capillaire(25 mmHg, -3 mmHg, 28 mmHg, 8 mmHg, {\"reflexion\": 0.9, \"coefficient\": 0.01 mL/min/mmHg})
dist e[\"pression_nette\"]
dist e[\"debit\"]
# Doubler le bicarbonate et le CO₂ ne change pas le pH.
dist abs(ph_sang(24 mM, 40 mmHg) - ph_sang(48 mM, 80 mmHg)) < 0.000001
# Le mélange de protéines est compris entre les deux.
quet a <- pression_osmotique({\"albumine\": 7 g/dL})
quet g <- pression_osmotique({\"globulines\": 7 g/dL})
quet m <- pression_osmotique({\"albumine\": 4 g/dL, \"globulines\": 3 g/dL})
dist g < m et m < a"), ["vrai", "vrai", "-0.08 mmol/min", "sécrétion", "125 mg/min", "10 mmHg", "0.1 mL/min", "vrai", "vrai"]);
}

#[test]
fn rein_unites() {
    assert_eq!(lignes("dist clairance(10 mg/mL, 3 mL/min, 25 mg/dL)
dist clairance(10 g/L, 180 mL/h, 0.25 g/L)
dist fraction_filtration(180 L/j, 0.66 L/min).chiffres(3)
dist echange_capillaire(4 kPa, 0 kPa, 3 kPa, 0 kPa)[\"pression_nette\"].chiffres(3)
dist arrondir(ph_sang(24 mmol/L, 5.3328955 kPa), 4)
dist ph_sang(24 ± 1 mM, 40 ± 2 mmHg)
dist clairance(42 ± 1 mM, 15 mL/min, 5.0 ± 0.1 mM)"), ["120 mL/min", "120 mL/min", "18.9 %", "7.50 mmHg", "7.401", "7.401 ± 0.028", "(126.0 ± 3.9) mL/min"]);
}

#[test]
fn rein_erreurs_claires() {
    for (src, attendus) in [
        ("clairance(42, 15 mL/min, 5 mM)", &["la concentration dans l'urine", "avec son unité"][..]),
        ("clairance(42 mM, 15 mL/min, 5 mg/mL)", &["même nature", "42 mM", "5 mg/mL"]),
        ("clairance(42 mM, 15 mL/min, 0 mM)", &["indéfini", "diviser par zéro"]),
        ("clairance(42 mM, 15 L/min, 5 mM)", &["hors des bornes", "15 mL/min ?"]),
        ("clairance(42 mM, 5 mM, 15 mL/min)", &["le débit d'urine"]),
        ("fraction_filtration(125 mL/min, 100 mL/min)", &["dépasse", "plasma"]),
        ("fraction_filtration(125 mL/min, 1200 mL/min, {\"hematocrite\": 45})", &["hematocrite", "0 à 1", "45 %"]),
        ("fraction_filtration(125 mL/min, 1200 mL/min, {\"hematocrite\": 1})", &["hematocrite"]),
        ("reabsorption_renale(120 mL/min, 0 mM, 0 mM, 1 mL/min)", &["indéfini"]),
        ("reabsorption_renale(120 mL/min, 5 mM, 40 mM, 200 mL/min)", &["débit d'urine", "dépasse"]),
        ("echange_capillaire(35 mmHg, 0 mmHg, 25 mmHg, 0 mmHg, {\"reflexion\": 1.2})", &["reflexion", "0 à 1"]),
        ("echange_capillaire(35 mmHg, 0 mmHg, 25 mmHg)", &["le tissu", "rien"]),
        ("pression_osmotique(0.3)", &["avec son unité"]),
        ("pression_osmotique({})", &["albumine", "globulines"]),
        ("pression_osmotique({\"albumine\": 45 g/dL})", &["hors des bornes", "45 g/L ?"]),
        ("pression_osmotique({\"albumine\": 4 g/dL}, {\"temperature\": 20 °C})", &["temperature", "protéines"]),
        ("pression_osmotique(1 mM, {\"particules\": 0})", &["particules"]),
        ("ph_sang(24 mM, 0 mmHg)", &["hors des bornes"]),
        ("ph_sang(40 mmHg, 24 mM)", &["le bicarbonate"]),
        ("ph_sang(24 M, 40 mmHg)", &["hors des bornes", "24 mM ?"]),
    ] {
        contient(src, attendus);
    }
}

// ─── Lot 9 : cellule et énergie ──────────────────────────────────────────

#[test]
fn cellule_influx_de_1952() {
    // Hodgkin et Huxley (1952), figure 12 : à 6 °C, une dépolarisation de
    // 7 mV déclenche l'influx, une de 6 mV non ; ni 15 ni 90 ne l'agrandissent.
    assert_eq!(lignes("por cadhuna d in [90 mV, 15 mV, 7 mV, 6 mV]
    quet r <- influx_nerveux({\"depolarisation\": d, \"temperature\": 6 °C})
    dire \"{r[\"influx\"]} {r[\"sommet\"].chiffres(4)}\"
ci fine"), ["1 43.56 mV", "1 40.50 mV", "1 37.30 mV", "0 -59.00 mV"]);
    // Seuil entre 6.5 et 6.6 mV à 6.3 °C ; SciPy (DOP853, 1e-11) : -58.016 et
    // -55.526 mV sans influx, 35.2436 mV avec.
    assert_eq!(lignes("dist influx_nerveux({\"depolarisation\": 6.5 mV})[\"influx\"]
dist influx_nerveux({\"depolarisation\": 6.6 mV})[\"influx\"]
dist influx_nerveux({\"depolarisation\": 6.6 mV})[\"sommet\"].chiffres(6)"), ["0", "1", "35.2436 mV"]);
    // Le sommet tombe entre deux pas de calcul ; SciPy : 40.414922453 mV à
    // 1.1593394 ms, et 31.922078533 mV à 0.4906616 ms.
    assert_eq!(lignes("quet r <- influx_nerveux({\"depolarisation\": 15 mV})
dist r[\"sommet\"].chiffres(7)
dist r[\"instant_sommet\"].chiffres(5)
quet r <- influx_nerveux({\"depolarisation\": 15 mV, \"temperature\": 18.5 °C})
dist r[\"sommet\"].chiffres(7)
dist r[\"instant_sommet\"].chiffres(4)"), ["40.41492 mV", "1.1593 ms", "31.92208 mV", "0.4907 ms"]);
}

#[test]
fn cellule_influx_courant() {
    // SciPy : un courant faible ne donne qu'un influx, un courant fort un
    // train ; 6 influx en 100 ms à 7 µA/cm², 7 à 10 µA/cm².
    assert_eq!(lignes("por cadhuna i in [5 µA/cm², 7 µA/cm², 10 µA/cm²]
    dist influx_nerveux({\"courant\": i, \"duree\": 100 ms})[\"influx\"]
ci fine
# Sans canaux sodium, plus d'influx.
dist influx_nerveux({\"depolarisation\": 15 mV, \"conductance_sodium\": 0 mS/cm²})[\"influx\"]
# Au repos, il ne se passe presque rien (SciPy : -64.9928 mV au plus).
quet r <- influx_nerveux({\"depolarisation\": 0 mV})
dist r[\"influx\"]
dist r[\"sommet\"].chiffres(4)
# Les courbes vont ensemble.
dist longueur(r[\"temps\"]) = longueur(r[\"potentiel\"]) et longueur(r[\"m\"]) = longueur(r[\"h\"])
dist longueur(r[\"temps\"])
dist r[\"temps\"][1]
dist r[\"temps\"][-1]
dist arrondir(r[\"m\"][1], 5)
dist arrondir(r[\"h\"][1], 5)
dist arrondir(r[\"n\"][1], 5)
# Plus chaud, l'influx est plus bref et plus petit.
dist influx_nerveux({\"depolarisation\": 15 mV, \"temperature\": 18.5 °C})[\"sommet\"] < influx_nerveux({\"depolarisation\": 15 mV})[\"sommet\"]"), ["1", "6", "7", "0", "0", "-64.99 mV", "vrai", "401", "0 ms", "20 ms", "0.05293", "0.59612", "0.31768", "vrai"]);
}

#[test]
fn cellule_constante_d_espace() {
    // Gerstner et al., Neuronal Dynamics, 3.2 : rayon de 1 µm, 30 kΩ·cm² et
    // 100 Ω·cm.
    assert_eq!(lignes("dist constante_espace(2 µm, 30 kΩ·cm², 100 Ω·cm).chiffres(6)
# Quatre fois plus gros : deux fois plus loin.
dist arrondir(constante_espace(8 µm, 30 kΩ·cm², 100 Ω·cm) / constante_espace(2 µm, 30 kΩ·cm², 100 Ω·cm), 9)
dist constante_espace(0.002 mm, 3 Ω·m², 1 Ω·m).chiffres(4)"), ["1.22474 mm", "2.0", "1.225 mm"]);
}

#[test]
fn cellule_energie_exemples_publies() {
    // Équations chimiques : glucose, 6 CO₂ pour 6 O₂ ; acide palmitique,
    // 16 CO₂ pour 23 O₂.
    assert_eq!(lignes("dist quotient_respiratoire(6 mol, 6 mol)
dist arrondir(quotient_respiratoire(23 mol, 16 mol), 4)
# Mtaweh et al. (2018), cas clinique : 0.71 et 3336 kcal/j (volumes arrondis).
dist arrondir(quotient_respiratoire(0.49 L/min, 0.35 L/min), 2)
dist depense_energie(0.49 L/min, 0.35 L/min).chiffres(6)
# Mehta et al. (2015) : 5.534 kcal par litre de CO₂ à un quotient de 0.89.
dist (depense_energie((1 / 0.89) * 1 L/min, 1 L/min) / (1 L/min) en kcal/L).chiffres(4)
# L'azote de l'urine retire 2.17 kcal par gramme.
dist (depense_energie(360 L/j, 288 L/j) - depense_energie(360 L/j, 288 L/j, {\"azote\": 12 g/j})).chiffres(5)
dist (depense_energie(250 mL/min, 200 mL/min) en W).chiffres(4)"), ["1.0", "0.6957", "0.71", "3338.19 kcal/j", "5.534 kcal/L", "26.040 kcal/j", "84.13 W"]);
}

#[test]
fn cellule_erreurs_claires() {
    for (src, attendus) in [
        ("influx_nerveux({\"depolarisation\": 15})", &["la dépolarisation", "avec son unité", "15 mV"][..]),
        ("influx_nerveux({\"depolarisation\": 15 V})", &["hors des bornes", "15 mV ?"]),
        ("influx_nerveux({\"courant\": 7 µA})", &["le courant", "µA/cm²"]),
        ("influx_nerveux({\"voltage\": 15 mV})", &["« voltage » inconnu", "depolarisation"]),
        ("influx_nerveux({\"depolarisation\": 15 mV, \"duree\": 10 s})", &["hors des bornes", "10 ms ?"]),
        ("influx_nerveux()", &["depolarisation", "courant"]),
        ("constante_espace(2, 30 kΩ·cm², 100 Ω·cm)", &["le diamètre", "avec son unité"]),
        ("constante_espace(2 µm, 100 Ω·cm, 30 kΩ·cm²)", &["la résistance de la membrane", "kΩ·cm²"]),
        ("constante_espace(2 m, 30 kΩ·cm², 100 Ω·cm)", &["hors des bornes", "2 µm ?"]),
        ("quotient_respiratoire(0.49, 0.35)", &["avec son unité"]),
        ("quotient_respiratoire(0 L/min, 0.35 L/min)", &["indéfini", "diviser par zéro"]),
        ("quotient_respiratoire(6 mol, 134 L)", &["même nature", "6 mol", "134 L"]),
        ("depense_energie(250 L/min, 200 L/min)", &["hors des bornes", "250 mL/min ?"]),
        ("depense_energie(250 mL/min)", &["le CO₂", "rien"]),
        ("depense_energie(250 mL/min, 200 mL/min, {\"azote\": 12 g})", &["l'azote", "g/j"]),
        ("depense_energie(200 mL/min, 20 mL/min, {\"azote\": 2000 g/j})", &["hors des bornes"]),
    ] {
        contient(src, attendus);
    }
}

// ─── Lot 10 : synthèse d'études et modèles ───────────────────────────────

/// Six essais repris par DerSimonian et Kacker (2007) : cas et non-cas,
/// traités d'abord.
const ESSAIS: &str = "quet essais <- [[[5, 151], [8, 66]], [[5, 298], [17, 286]], [[12, 553], [9, 468]], [[69, 1501], [94, 1471]], [[9, 94], [11, 94]], [[313, 4346], [352, 4298]]]\n";

#[test]
fn synthese_exemple_publie() {
    // DerSimonian et Kacker (2007) : μ = −0.3240, erreur-type 0.1540,
    // τ = 0.2323 ; ici, les exponentielles.
    let cles = ["effet", "intervalle", "p_valeur", "tau", "q", "ddl", "p_heterogeneite", "i2", "prediction"];
    assert_eq!(valeurs_avec(ESSAIS, "meta_analyse(essais)", &cles), ["0.723253", "[0.534811, 0.978091]", "0.0353953", "0.232306", "9.67787", "5", "0.0848946", "48.34 %", "[0.33359, 1.56808]"]);
    assert_eq!(valeurs_avec(ESSAIS, "meta_analyse(essais)", &["effet_fixe", "intervalle_fixe", "p_fixe", "poids", "poids_fixes", "effets"]), [
        "0.820906", "[0.716551, 0.940459]", "0.00444233",
        "[5.918 %, 7.420 %, 9.398 %, 29.48 %, 8.554 %, 39.23 %]",
        "[1.388 %, 1.811 %, 2.426 %, 18.17 %, 2.155 %, 74.05 %]",
        "[0.273179, 0.282274, 1.12839, 0.719371, 0.818182, 0.879384]"]);
    let v: Vec<f64> = valeurs_avec(ESSAIS, "meta_analyse(essais)", &["effet", "intervalle"]).join(" ").replace(|c: char| "[],".contains(c), " ").split_whitespace().map(|x| x.parse::<f64>().unwrap()).collect::<Vec<_>>();
    assert!((v[0].ln() + 0.3240).abs() < 5e-5, "{v:?}");
    assert!(((v[2] / v[1]).ln() / 3.919928 - 0.1540).abs() < 5e-5, "{v:?}");
}

#[test]
fn synthese_autres_mesures() {
    let cles = ["effet", "intervalle", "p_valeur", "tau", "i2", "prediction"];
    assert_eq!(valeurs_avec(ESSAIS, "meta_analyse(essais, {\"mesure\": \"risque_relatif\"})", &cles), ["0.737275", "[0.554008, 0.981167]", "0.0365859", "0.219947", "48.41 %", "[0.354351, 1.534]"]);
    assert_eq!(valeurs_avec(ESSAIS, "meta_analyse(essais, {\"mesure\": \"difference_risques\"})", &["effet", "p_valeur", "q"]), ["-1.37465714267 %", "0.0318976", "9.42173"]);
    // Des moyennes, avec leur unité ; les noms des études reviennent.
    let moyennes = "{\"noms\": [\"Lyon\", \"Oslo\", \"Porto\", \"Turin\"], \"effets\": [-3.1 mmHg, -5.4 mmHg, -0.8 mmHg, -4.2 mmHg], \"erreurs_types\": [1.2 mmHg, 1.9 mmHg, 1.1 mmHg, 2.4 mmHg]}";
    assert_eq!(valeurs(&format!("meta_analyse({moyennes})"), &["etudes", "poids", "p_valeur", "q", "i2"]), ["[\"Lyon\", \"Oslo\", \"Porto\", \"Turin\"]", "[32.14 %, 19.39 %, 34.55 %, 13.91 %]", "0.00478987", "5.46365", "45.09 %"]);
    assert_eq!(lignes(&format!("quet r <- meta_analyse({moyennes}, {{\"niveau\": 0.9}})\ndist r[\"effet\"].chiffres(6)\ndist r[\"tau\"].chiffres(6)\ndist [r[\"intervalle\"][1].chiffres(6), r[\"intervalle\"][2].chiffres(6)]\ndist [r[\"prediction\"][1].chiffres(6), r[\"prediction\"][2].chiffres(6)]")),
        ["-2.90421 mmHg", "1.36294 mmHg", "[-4.59768 mmHg, -1.21074 mmHg]", "[-7.89183 mmHg, 2.08341 mmHg]"]);
    // Rapports déjà publiés, avec leurs intervalles à 95 %.
    let publies = "{\"rapports\": [0.72, 0.95, 0.60, 0.81], \"intervalles\": [[0.51, 1.02], [0.70, 1.29], [0.38, 0.95], [0.66, 0.99]]}";
    assert_eq!(valeurs(&format!("meta_analyse({publies})"), &["effet", "intervalle", "p_valeur", "tau", "i2", "remarques"]), ["0.797484", "[0.687938, 0.924474]", "0.00268555", "0.0283727", "3.148 %", "[]"]);
}

#[test]
fn synthese_refus_et_limites() {
    contient("meta_analyse({\"A\": [[5, 10], [0, 12]], \"B\": [[5, 10], [3, 12]]})", &["étude « A »", "case à zéro", "mantel_haenszel"]);
    contient("meta_analyse({\"A\": [[5, 10], [3, 12]]})", &["au moins 2 études"]);
    contient("meta_analyse({\"effets\": [1, 2], \"erreurs_types\": [1, 0]})", &["« erreurs_types », valeur 2", "positive"]);
    contient("meta_analyse({\"effets\": [1, 2], \"erreurs_types\": [1]})", &["2 effets et 1 erreurs-types"]);
    contient("meta_analyse({\"effets\": [1 mmHg, 2 mmHg], \"erreurs_types\": [1, 1]})", &["unité"]);
    contient("meta_analyse({\"effets\": [1, 2]})", &["« erreurs_types » ou « intervalles »"]);
    contient("meta_analyse({\"rapports\": [-0.5, 2], \"erreurs_types\": [1, 1]})", &["un rapport est positif"]);
    contient("meta_analyse({\"rapports\": [0.5, 2], \"intervalles\": [[0.6, 0.9], [1, 4]]})", &["étude 1", "entre les deux bornes"]);
    contient("meta_analyse({\"effets\": [1, 2], \"erreurs_types\": [1, 1]}, {\"mesure\": \"risque_relatif\"})", &["« mesure » ne sert qu'avec des tableaux"]);
    assert_eq!(valeurs("meta_analyse({\"effets\": [3, 3], \"erreurs_types\": [1, 2]})", &["effet", "tau", "i2", "prediction", "indefinis"]),
        ["3.0", "0.0", "nul", "nul", "[\"intervalle de prédiction indéfini : il faut au moins 3 études\", \"i2 indéfini : toutes les études ont le même effet (division par zéro)\"]"]);
    // 0.13 au lieu de 1.3 : une faute de frappe se voit à l'intervalle.
    let r = valeurs("meta_analyse({\"rapports\": [0.95, 0.8], \"intervalles\": [[0.13, 1.29], [0.5, 1.28]]})", &["remarques"]);
    assert!(r[0].contains("étude 1 : l'effet n'est pas au milieu de son intervalle (en logarithme)"), "{r:?}");
    assert!(!r[0].contains("étude 2"), "{r:?}");
}

/// Spector et Mazzeo (1980), repris par Greene et par statsmodels.
const SPECTOR: &str = "quet spector <- {\"issues\": [0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 1, 0, 1, 0, 0, 1, 1, 1, 0, 1, 1, 0, 1], \"facteurs\": {\"GPA\": [2.66, 2.89, 3.28, 2.92, 4.0, 2.86, 2.76, 2.87, 3.03, 3.92, 2.63, 3.32, 3.57, 3.26, 3.53, 2.74, 2.75, 2.83, 3.12, 3.16, 2.06, 3.62, 2.89, 3.51, 3.54, 2.83, 3.39, 2.67, 3.65, 4.0, 3.1, 2.39], \"TUCE\": [20, 22, 24, 12, 21, 17, 17, 21, 25, 29, 20, 23, 23, 25, 26, 19, 25, 19, 23, 25, 22, 28, 14, 26, 24, 27, 17, 24, 21, 23, 21, 19], \"PSI\": [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1]}}\n";

#[test]
fn logistique_exemple_publie() {
    // statsmodels : 2.8261 (1.263), 0.0952 (0.142), 2.3787 (1.065),
    // constante −13.0213 (4.931) ; −12.890 ; p du modèle 0.001502.
    assert_eq!(valeurs_avec(SPECTOR, "regression_logistique(spector)", &["sujets", "evenements", "coefficients", "erreurs_types", "p_valeurs"]), [
        "32", "11",
        "{constante: -13.0213, GPA: 2.82611, TUCE: 0.0951577, PSI: 2.37869}",
        "{constante: 4.93132, GPA: 1.26294, TUCE: 0.141554, PSI: 1.06456}",
        "{constante: 0.00827746, GPA: 0.0252391, TUCE: 0.501434, PSI: 0.0254552}"]);
    assert_eq!(valeurs_avec(SPECTOR, "regression_logistique(spector)", &["rapports_cotes", "intervalles", "log_vraisemblance", "log_vraisemblance_nulle", "khi2", "ddl", "p_valeur"]), [
        "{GPA: 16.8797, TUCE: 1.09983, PSI: 10.7907}",
        "{GPA: [1.42019, 200.624], TUCE: [0.833365, 1.4515], PSI: [1.33934, 86.938]}",
        "-12.8896", "-20.5917", "15.4042", "3", "0.00150188"]);
    assert_eq!(lignes(&format!("{SPECTOR}quet p <- regression_logistique(spector)[\"probabilites\"]\ndist [longueur(p), p[1], p[2], p[3], p[4]]")), ["[32, 0.026578, 0.0595013, 0.18726, 0.0259016]"]);
}

#[test]
fn logistique_et_tableau() {
    // Un facteur oui/non : le rapport de cotes de `comparer_risques`.
    let avant = "quet x <- [vrai] * 17 + [faux] * 28\nquet y <- [vrai] * 12 + [faux] * 5 + [vrai] * 7 + [faux] * 21\nquet m <- regression_logistique({\"issues\": y, \"facteurs\": {\"fumeur\": x}})\nquet t <- comparer_risques({\"cas_exposes\": 12, \"total_exposes\": 17, \"cas_non_exposes\": 7, \"total_non_exposes\": 28})\n";
    assert_eq!(lignes(&format!("{avant}dist m[\"rapports_cotes\"][\"fumeur\"] = t[\"rapport_cotes\"]\ndist m[\"rapports_cotes\"]")), ["vrai", "{fumeur: 7.2}"]);
    // Le coefficient suit l'unité du facteur : par an, ou par mois.
    let ages = |unite: &str, k: f64| format!("{{\"issues\": [0, 0, 1, 0, 1, 1], \"facteurs\": {{\"âge\": [{}]}}}}", [41.0, 45.0, 48.0, 52.0, 55.0, 61.0].map(|a| format!("{} {unite}", a * k)).join(", "));
    let a = lignes(&format!("dist regression_logistique({})[\"coefficients\"][\"âge\"]", ages("a", 1.0)));
    assert!(a[0].ends_with(" a⁻¹"), "{a:?}");
    assert_eq!(lignes(&format!("quet a <- regression_logistique({})\nquet b <- regression_logistique({})\ndist a[\"p_valeurs\"][\"âge\"] = b[\"p_valeurs\"][\"âge\"]", ages("a", 1.0), ages("sem", 100.0))), ["vrai"]);
}

#[test]
fn modeles_refus() {
    let l = |issues: &str, facteurs: &str| format!("regression_logistique({{\"issues\": {issues}, \"facteurs\": {{{facteurs}}}}})");
    contient(&l("[0, 0, 0, 1, 1, 1]", "\"dose\": [1, 2, 3, 4, 5, 6]"), &["pas de solution finie", "sépare parfaitement"]);
    contient(&l("[0, 0, 0]", "\"a\": [1, 2, 3]"), &["la même issue chez tous les sujets"]);
    contient(&l("[0, 1, 0, 1]", "\"a\": [1, 2, 3, 1], \"b\": [5, 5, 5, 5]"), &["facteur « b »", "la même valeur chez tous"]);
    contient(&l("[0, 1, 0, 1, 1]", "\"a\": [1, 2, 3, 1, 4], \"b\": [3, 5, 7, 3, 9]"), &["facteur « b »", "se déduit exactement"]);
    contient(&l("[0, 1, 0, 1]", "\"ville\": [\"Lyon\", \"Oslo\", \"Lyon\", \"Oslo\"]"), &["facteur « ville »", "un facteur vrai ou faux par catégorie"]);
    contient(&l("[0, 1, 0, 1]", "\"a\": [1, 2, 3]"), &["facteur « a »", "3 valeurs pour 4 sujets"]);
    contient(&l("[0, 1, 0, 2]", "\"a\": [1, 2, 3, 4]"), &["« issues », valeur 4", "vrai (ou 1)"]);
    contient(&l("[0, 1, 0, 1]", "\"a\": [1, nul, 3, 4]"), &["facteur « a »", "la valeur 2 manque"]);
    contient(&l("[0, 1, 0, 1]", "\"a\": [70 kg, 65, 80 kg, 71 kg]"), &["facteur « a », valeur 2", "unité"]);
    contient(&l("[0, 1, 0, 1]", "\"constante\": [1, 2, 3, 4]"), &["celui de la constante du modèle"]);
    contient(&l("[0, 1, 0, 1]", ""), &["au moins un facteur"]);
    let c = |evenements: &str, facteurs: &str| format!("modele_cox({{\"temps\": [1, 2, 3, 4], \"evenements\": {evenements}, \"facteurs\": {{{facteurs}}}}})");
    contient(&c("[0, 0, 0, 0]", "\"a\": [1, 2, 3, 4]"), &["aucun événement"]);
    contient(&c("[1, 1, 0, 0]", "\"a\": [1, 1, 0, 0]"), &["pas de solution finie"]);
    contient(&c("[0, 1, 1, 0]", "\"a\": [1, 0, 0, 0]"), &["facteur « a »", "encore suivis au moment des événements"]);
    contient("modele_cox({\"temps\": [1, 2, 3], \"evenements\": [1, 1, 1], \"facteurs\": {\"a\": [2, 1, 3]}}, {\"egalites\": \"exact\"})", &["\"efron\" ou \"breslow\""]);
}

#[test]
fn modeles_trop_grands() {
    // Un facteur compté dans une unité immense devant ses valeurs : e¹²¹⁴ ne
    // s'écrit pas, et la borne basse est minuscule. Ni ∞ ni 0 en silence ; en
    // unités mille fois plus petites, tout s'écrit.
    let modele = |x: &str| format!("regression_logistique({{\"issues\": [0, 0, 1, 0, 1, 1], \"facteurs\": {{\"dose\": [{x}]}}}})");
    let cles = ["coefficients", "rapports_cotes", "intervalles", "indefinis"];
    assert_eq!(valeurs(&modele("0.001, 0.002, 0.003, 0.004, 0.005, 0.006"), &cles), ["{constante: -4.2491, dose: 1214.03}", "{dose: nul}", "{dose: [2.82647×10⁻²⁵⁰, nul]}",
        "[\"facteur « dose » : rapport ou intervalle indéfini, trop grand ou trop petit pour être écrit : une unité de ce facteur est immense devant ses valeurs — le compter dans une unité plus petite\"]"]);
    assert_eq!(valeurs(&modele("1, 2, 3, 4, 5, 6"), &cles), ["{constante: -4.2491, dose: 1.21403}", "{dose: 3.36702}", "{dose: [0.562926, 20.1391]}", "[]"]);
}

/// Les 42 enfants de Freireich et al., avec le logarithme de leurs globules
/// blancs : données de Kleinbaum et Klein, reprises par l'université de
/// Virginie, qui donne la sortie de R.
const GLOBULES: &str = "quet enfants <- {\"temps\": mp[\"temps\"] + temoins[\"temps\"], \"evenements\": mp[\"evenements\"] + temoins[\"evenements\"]}\nquet placebo <- [i >= 21 por cadhuna i in intervalle(42)]\nquet globules <- [2.31, 4.06, 3.28, 3.20, 4.43, 2.80, 2.96, 2.70, 2.60, 2.88, 3.60, 2.16, 2.05, 2.01, 2.32, 2.57, 1.78, 2.20, 2.53, 1.47, 1.45, 2.80, 5.00, 4.91, 4.48, 4.01, 4.36, 2.42, 3.49, 3.97, 3.52, 3.05, 2.32, 3.26, 3.49, 2.12, 1.50, 3.06, 2.30, 2.95, 2.73, 1.97]\n";

#[test]
fn cox_exemples_publies() {
    let avant = format!("{REMISSIONS}{GLOBULES}enfants[\"facteurs\"] <- {{\"placebo\": placebo}}\n");
    // R : 1.5721 (0.4124), 4.817 (2.147 à 10.81), p = 0.000138 ; rapport
    // des vraisemblances 16.35.
    assert_eq!(valeurs_avec(&avant, "modele_cox(enfants)", &["sujets", "evenements", "coefficients", "erreurs_types", "rapports_risques", "intervalles", "p_valeurs", "log_vraisemblance", "log_vraisemblance_nulle", "khi2", "ddl", "p_valeur"]), [
        "42", "30", "{placebo: 1.57213}", "{placebo: 0.412397}", "{placebo: 4.81687}", "{placebo: [2.14651, 10.8093]}", "{placebo: 0.000137754}", "-85.0084", "-93.1843", "16.3517", "1", "5.26092×10⁻⁵"]);
    assert_eq!(valeurs_avec(&avant, "modele_cox(enfants, {\"egalites\": \"breslow\"})", &["coefficients", "erreurs_types", "khi2"]), ["{placebo: 1.50919}", "{placebo: 0.409564}", "15.2109"]);
    // R, à deux facteurs : 1.3861 (0.4248) et 1.6909 (0.3359) ; 46.71.
    let avant = format!("{REMISSIONS}{GLOBULES}enfants[\"facteurs\"] <- {{\"placebo\": placebo, \"globules\": globules}}\n");
    assert_eq!(valeurs_avec(&avant, "modele_cox(enfants)", &["coefficients", "erreurs_types", "rapports_risques", "intervalles", "khi2", "p_valeur"]), [
        "{placebo: 1.38608, globules: 1.69089}", "{placebo: 0.424798, globules: 0.335898}", "{placebo: 3.99912, globules: 5.42431}",
        "{placebo: [1.73931, 9.19505], globules: [2.8082, 10.4776]}", "46.7123", "7.18695×10⁻¹¹"]);
    // Therneau, « validate » du paquet survival : ln((3 + √33) / 2) =
    // 1.475285, vraisemblances −3.824750 et −4.564348.
    let petit = "{\"temps\": [1 sem, 1 sem, 6 sem, 6 sem, 8 sem, 9 sem], \"evenements\": [1, 0, 1, 1, 0, 1], \"facteurs\": {\"x\": [1, 1, 1, 0, 0, 0]}}";
    assert_eq!(valeurs(&format!("modele_cox({petit}, {{\"egalites\": \"breslow\"}})"), &["coefficients", "log_vraisemblance", "log_vraisemblance_nulle"]), ["{x: 1.47528}", "-3.82475", "-4.56435"]);
    assert_eq!(valeurs(&format!("modele_cox({petit})"), &["coefficients", "log_vraisemblance", "log_vraisemblance_nulle"]), ["{x: 1.67686}", "-3.35897", "-4.27667"]);
}

// ─── Les pages ───────────────────────────────────────────────────────────

/// Ancre d'un titre, comme GitHub la fabrique.
fn ancre(titre: &str) -> String {
    titre.to_lowercase().chars().filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_')).map(|c| if c == ' ' { '-' } else { c }).collect()
}

/// Partout où la médecine est présentée, hors de ses pages : elle sert à
/// apprendre, et aucun spécialiste ne l'a relue.
#[test]
fn relu_par_aucun_specialiste() {
    let racine = env!("CARGO_MANIFEST_DIR");
    let lire = |f: &str| std::fs::read_to_string(format!("{racine}/{f}")).unwrap_or_else(|_| panic!("{f} introuvable"));
    let mots = |t: &str| t.split_whitespace().filter(|m| *m != "#").collect::<Vec<_>>().join(" ");
    for (page, debut) in [("README.md", "- [`MEDECINE.md`](MEDECINE.md)"), ("SCIENCE.md", "la médecine (biostatistique")] {
        let texte = lire(page);
        let suite = texte.split_once(debut).unwrap_or_else(|| panic!("{page} : « {debut} » introuvable")).1;
        let passage = mots(&suite.lines().take(9).collect::<Vec<_>>().join("\n"));
        assert!(passage.contains("calcul et apprentissage, pas de soin ; relu par aucun spécialiste)"), "{page} : {passage}");
    }
    let mut exemples = 0;
    for e in std::fs::read_dir(format!("{racine}/exemples/medecine")).unwrap() {
        let chemin = e.unwrap().path();
        if chemin.extension().is_none_or(|x| x != "fari") {
            continue;
        }
        let texte = std::fs::read_to_string(&chemin).unwrap();
        let entete = mots(&texte.lines().take_while(|l| l.starts_with('#')).collect::<Vec<_>>().join("\n")).to_lowercase();
        assert!(entete.contains("relu par aucun spécialiste"), "{} : {entete}", chemin.display());
        exemples += 1;
    }
    assert!(exemples >= 21, "{exemples} exemples");
}

/// Chaque page commence par son titre, chaque lien interne mène à un titre,
/// et l'accueil présente chaque fonction.
#[test]
fn pages_completes() {
    let racine = env!("CARGO_MANIFEST_DIR");
    let lire = |f: &str| std::fs::read_to_string(format!("{racine}/{f}")).unwrap_or_else(|_| panic!("{f} introuvable"));
    let pages = ["MEDECINE.md", "BIOSTATISTIQUE.md", "EPIDEMIOLOGIE.md", "PHYSIOLOGIE.md", "IMAGERIE.md", "GENETIQUE.md"];
    for page in pages {
        let texte = lire(page);
        assert!(texte.starts_with("# Médecine en Fari"), "{page} commence par « {} »", texte.lines().next().unwrap_or_default());
        assert!(texte.contains("pas un outil de soin"), "{page} : avertissement absent");
        // L'encadré du début, sans ses « > » ni ses retours à la ligne.
        let encadre = texte.lines().skip(2).map_while(|l| l.strip_prefix('>')).flat_map(str::split_whitespace).collect::<Vec<_>>().join(" ");
        assert!(encadre.contains("Aucun spécialiste n'a relu"), "{page} : l'encadré ne dit pas qu'aucun spécialiste n'a relu");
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
