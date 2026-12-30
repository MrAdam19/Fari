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
