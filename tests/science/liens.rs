//! Médecine, lot 12 : comparaisons multiples, corrélations, taille d'effet.
//! Exemples publiés, puis valeurs recalculées avec SciPy 1.18.1.

use super::{erreur, lignes, une};

/// Champs d'un résultat, une ligne chacun.
fn valeurs(prepare: &str, appel: &str, champs: &[&str]) -> Vec<String> {
    let lus: Vec<String> = champs.iter().map(|c| format!("dist r[\"{c}\"]")).collect();
    lignes(&format!("{prepare}\nquet r <- {appel}\n{}", lus.join("\n")))
}

fn contient(src: &str, attendus: &[&str]) {
    let e = erreur(&format!("dist {src}"));
    for a in attendus {
        assert!(e.contains(a), "{src} : « {a} » absent de\n{e}");
    }
}

#[test]
fn valeurs_p_corrigees() {
    let p = "[0.01, 0.04, 0.03, 0.005, 0.2]";
    // Holm à la main : 5 × 0.005, 4 × 0.01, 3 × 0.03, 2 × 0.04 (porté à
    // 0.09, déjà atteint), 0.2.
    assert_eq!(valeurs("", &format!("corriger_p({p})"), &["methode", "tests", "p_corrigees"]), ["holm", "[1, 2, 3, 4, 5]", "[0.04, 0.09, 0.09, 0.025, 0.2]"]);
    for (m, attendu) in [("bonferroni", "[0.05, 0.2, 0.15, 0.025, 1.0]"), ("hochberg", "[0.04, 0.08, 0.08, 0.025, 0.2]"), ("benjamini_hochberg", "[0.025, 0.05, 0.05, 0.025, 0.2]"), ("Benjamini Yekutieli", "[0.0570833, 0.114167, 0.114167, 0.0570833, 0.456667]")] {
        assert_eq!(une(&format!("corriger_p({p}, {{\"methode\": \"{m}\"}})[\"p_corrigees\"]")), attendu, "{m}");
    }
    assert_eq!(valeurs("", "corriger_p({\"poids\": 1 %, \"taille\": 0.04})", &["tests", "p_valeurs", "p_corrigees"]), ["[\"poids\", \"taille\"]", "[0.01, 0.04]", "[0.02, 0.04]"]);
    // Deux valeurs égales restent égales ; une seule ne change pas.
    assert_eq!(une("corriger_p([0.02, 0.02, 0.02])[\"p_corrigees\"]"), "[0.06, 0.06, 0.06]");
    assert_eq!(une("corriger_p([0.3])[\"p_corrigees\"]"), "[0.3]");
    contient("corriger_p([])", &["liste vide"]);
    contient("corriger_p([0.1, 1.2])", &["valeur 2", "une proportion va de 0 à 1"]);
    contient("corriger_p({\"A\": nul})", &["« A » manque"]);
    contient("corriger_p([0.1], {\"methode\": \"fisher\"})", &["\"holm\""]);
}

/// Croissance des dents de 60 cochons d'Inde (C. I. Bliss, 1952 ; jeu
/// `ToothGrowth` de R) : trois groupes de 20.
const DENTS: &str = "quet dents <- {\"A\": [4.2, 11.5, 7.3, 5.8, 6.4, 10, 11.2, 11.2, 5.2, 7, 15.2, 21.5, 17.6, 9.7, 14.5, 10, 8.2, 9.4, 16.5, 9.7], \"B\": [16.5, 16.5, 15.2, 17.3, 22.5, 17.3, 13.6, 14.5, 18.8, 15.5, 19.7, 23.3, 23.6, 26.4, 20, 25.2, 25.8, 21.2, 14.5, 27.3], \"C\": [23.6, 18.5, 33.9, 25.5, 26.4, 32.5, 26.7, 21.5, 23.3, 29.5, 25.5, 26.4, 22.4, 24.5, 24.8, 30.9, 26.4, 27.3, 29.4, 23]}";

#[test]
fn groupes_deux_a_deux() {
    // Documentation de SciPy (`tukey_hsd`) : p = 0.014, 0.980 et 0.020 ;
    // [−8.249, −0.951], [−3.909, 3.389] et [0.691, 7.989].
    let g = "quet g <- [[24.5, 23.5, 26.4, 27.1, 29.9], [28.4, 34.2, 29.5, 32.2, 30.1], [26.1, 28.3, 24.3, 26.2, 27.8]]";
    let r = valeurs(g, "comparer_deux_a_deux(g)", &["paires", "differences", "intervalles", "ddl", "niveau", "indefinis"]);
    assert_eq!(r, ["[[1, 2], [1, 3], [2, 3]]", "[-4.600, -0.2600, 4.340]", "[[-8.249, -0.9508], [-3.909, 3.389], [0.6908, 7.989]]", "[12.0, 12.0, 12.0]", "95 %", "[]"]);
    assert_eq!(une_apres(g, "[arrondir(p, 3) por cadhuna p in comparer_deux_a_deux(g)[\"p_valeurs\"]]"), "[0.014, 0.98, 0.02]");
    // À 99 % : [−9.480, 0.280], [−5.140, 4.620], [−0.540, 9.220].
    assert_eq!(une_apres(g, "comparer_deux_a_deux(g, {\"niveau\": 99 %})[\"intervalles\"]"), "[[-9.480, 0.2804], [-5.140, 4.620], [-0.5404, 9.220]]");
    // Tailles inégales : Tukey et Kramer, puis Games et Howell (SciPy).
    let h = "quet g <- [[24.5, 23.5, 26.4, 27.1, 29.9], [28.4, 34.2, 29.5, 32.2, 30.1], [26.1, 28.3, 24.3, 26.2]]";
    assert_eq!(valeurs(h, "comparer_deux_a_deux(g)", &["p_valeurs", "intervalles"]), ["[0.0185542, 0.999247, 0.0240441]", "[[-8.390, -0.8103], [-3.965, 4.075], [0.6354, 8.675]]"]);
    assert_eq!(valeurs(h, "comparer_deux_a_deux(g, {\"methode\": \"games_howell\"})", &["p_valeurs", "intervalles"]), ["[0.039058, 0.999124, 0.0232009]", "[[-8.944, -0.2565], [-4.032, 4.142], [0.7622, 8.548]]"]);
    // Documentation de rstatix : 9.13 [5.69, 12.6], 15.5 [12.3, 18.7] et
    // 6.37 [3.19, 9.54] ; p = 3.76×10⁻⁷ et 5.57×10⁻⁵ pour les deux autres.
    let r = valeurs(DENTS, "comparer_deux_a_deux(dents, {\"methode\": \"games_howell\"})", &["paires", "intervalles", "p_valeurs"]);
    assert_eq!(r[..2], ["[[\"A\", \"B\"], [\"A\", \"C\"], [\"B\", \"C\"]]", "[[-12.57, -5.692], [-18.70, -12.29], [-9.536, -3.194]]"]);
    assert!(r[2].starts_with("[3.76253") && r[2].contains("×10⁻⁷") && r[2].contains(", 5.56863") && r[2].ends_with("×10⁻⁵]"), "{}", r[2]);
    // Deux groupes : le t de Student (équivalent à l'analyse de variance).
    let deux = "quet g <- [[5.1, 4.8, 6.0, 5.5], [6.2, 7.9, 6.6]]";
    assert_eq!(une_apres(deux, "comparer_deux_a_deux(g)[\"p_valeurs\"][1] == anova(g)[\"p_valeur\"]"), "vrai");
    assert_eq!(une_apres(deux, "comparer_deux_a_deux(g, {\"methode\": \"games_howell\"})[\"p_valeurs\"][1] == anova(g)[\"p_welch\"]"), "vrai");
}

fn une_apres(prepare: &str, expression: &str) -> String {
    lignes(&format!("{prepare}\ndist {expression}")).join(" / ")
}

#[test]
fn groupes_deux_a_deux_par_les_rangs() {
    // Hollander et Wolfe (1973) : rangs moyens 7.2, 9 et 6.6. À la main,
    // sans ex æquo : z = (7.2 − 9)/√(14 × 15/12 × (1/5 + 1/4)) = −0.641427.
    let g = "quet g <- [[2.9, 3.0, 2.5, 2.6, 3.2], [3.8, 2.7, 4.0, 2.4], [2.8, 3.4, 3.7, 2.2, 2.0]]";
    let r = valeurs(g, "comparer_deux_a_deux(g, {\"methode\": \"dunn\"})", &["rangs_moyens", "differences", "z", "p_brutes", "p_valeurs", "correction"]);
    assert_eq!(r, ["[7.2, 9.0, 6.6]", "[-1.8, 0.6, 2.4]", "[-0.641427, 0.226779, 0.855236]", "[0.521245, 0.820596, 0.392421]", "[1.0, 1.0, 1.0]", "holm"]);
    assert_eq!(une_apres(g, "comparer_deux_a_deux(g, {\"methode\": \"dunn\", \"correction\": \"benjamini_hochberg\"})[\"p_valeurs\"]"), "[0.781868, 0.820596, 0.781868]");
    // Avec des ex æquo, H de Kruskal et Wallis = z² pour deux groupes.
    let e = "quet g <- [[1, 2, 2, 3, 5], [2, 4, 5, 5, 6]]";
    assert_eq!(une_apres(e, "comparer_deux_a_deux(g, {\"methode\": \"dunn\"})[\"p_brutes\"][1] == test_kruskal_wallis(g)[\"p_valeur\"]"), "vrai");
}

#[test]
fn deux_a_deux_cas_limites() {
    let r = valeurs("", "comparer_deux_a_deux([[1, 1], [2, 2], [3]])", &["differences", "p_valeurs", "intervalles"]);
    assert_eq!(r, ["[-1.000, -2.000, -1.000]", "[nul, nul, nul]", "[nul, nul, nul]"]);
    let r = valeurs("", "comparer_deux_a_deux([[1, 2], [2, 2], [3]], {\"methode\": \"games_howell\"})", &["ddl", "p_valeurs"]);
    assert!(r[0].starts_with("[1.0, nul, nul]") && r[1].ends_with(", nul, nul]"), "{r:?}");
    let r = valeurs("", "comparer_deux_a_deux([[1, 1], [1, 1]], {\"methode\": \"dunn\"})", &["p_valeurs", "indefinis"]);
    assert!(r[0] == "nul" && r[1].contains("toutes les mesures sont égales"), "{r:?}");
    // Unités converties ; un écart de °C se dit en K.
    assert_eq!(valeurs("", "comparer_deux_a_deux([[36 °C, 37 °C], [38 °C, 39 °C]])", &["moyennes", "differences"]), ["[36.5 °C, 38.5 °C]", "[-2.000 K]"]);
    contient("comparer_deux_a_deux([[1, 2]])", &["au moins 2 groupes"]);
    contient("comparer_deux_a_deux([[1, 2], [3, 4]], {\"correction\": \"holm\"})", &["seulement avec la méthode \"dunn\""]);
    contient("comparer_deux_a_deux([[1, 2], [3, 4]], {\"methode\": \"dunn\", \"niveau\": 0.9})", &["sans intervalle"]);
    contient("comparer_deux_a_deux([[1, 2], [3, 4]], {\"methode\": \"duncan\"})", &["\"games_howell\""]);
}

/// Hollander et Wolfe (1973), qualité du thon : 9 lots.
const THON: &str = "quet x <- [44.4, 45.9, 41.9, 53.3, 44.7, 44.1, 50.7, 45.2, 60.1]\nquet y <- [2.6, 3.1, 2.5, 5.0, 3.6, 4.0, 5.2, 2.8, 3.8]";

#[test]
fn correlations() {
    let c = |m: &str| valeurs(THON, &format!("test_correlation(x, y, {{\"methode\": \"{m}\"}})"), &["paires", "r", "intervalle", "p_valeur", "loi"]);
    assert_eq!(c("pearson"), ["9", "0.571182", "[-0.149743, 0.895579]", "0.108173", "loi de Student"]);
    // R trouve p = 0.05972 d'un seul côté : 0.11944 des deux.
    assert_eq!(c("kendall"), ["9", "0.444444", "[-0.101329, 0.784586]", "0.119439", "exacte"]);
    // Les 362 880 ordres, comptés.
    assert_eq!(c("spearman")[1..2], ["0.6"]);
    assert_eq!(c("spearman")[3..], ["0.0967978", "exacte"]);
    // Exemple de `ci.spear` (paquet statpsych, de D. G. Bonett) : 0.87,
    // [0.5841, 0.9638].
    let r = valeurs("", "test_correlation([67, 28, 30, 28, 52, 40, 25, 37, 44, 10, 14, 20, 28, 40, 51], [21, 4, 9, 12, 35, 18, 10, 22, 24, 1, 6, 8, 13, 16, 19], {\"methode\": \"spearman\"})", &["r", "intervalle", "p_valeur", "loi"]);
    assert_eq!(r[..2], ["0.869964", "[0.584095, 0.96383]"]);
    assert!(r[2].starts_with("2.49201") && r[2].contains("×10⁻⁵") && r[3] == "loi de Student", "{r:?}");
    // Intervalle de Kendall publié par real-statistics.com : [−0.74968,
    // −0.18863] ; il correspond à n = 15 et τ = −55/105, comme ici.
    assert_eq!(une("test_correlation([1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15], [9, 10, 11, 12, 13, 14, 15, 6, 7, 8, 4, 5, 3, 2, 1], {\"methode\": \"kendall\"})[\"intervalle\"]"), "[-0.749682, -0.188635]");
    // Ex æquo : lois exacte (Spearman) et normale (Kendall).
    let t = |m: &str| valeurs("", &format!("test_correlation([1, 2, 2, 3, 5, 5, 7, 8], [2, 1, 3, 3, 4, 6, 6, 9], {{\"methode\": \"{m}\"}})"), &["r", "p_valeur", "loi"]);
    assert_eq!(t("spearman"), ["0.926829", "0.00238095", "exacte"]);
    assert_eq!(t("kendall"), ["0.846154", "0.00501793", "loi normale"]);
}

#[test]
fn correlations_cas_limites() {
    // Une droite, montante puis descendante : pas d'intervalle.
    for (y, r) in [("[2, 4, 6, 8]", "1.0"), ("[8, 6, 4, 2]", "-1.0")] {
        let v = valeurs("", &format!("test_correlation([0.1, 0.2, 0.3, 0.4], {y})"), &["r", "p_valeur", "intervalle", "indefinis"]);
        assert_eq!(v[..3], [r, "0.0", "nul"]);
        assert!(v[3].contains("vaut"), "{v:?}");
    }
    // 2 ordres sur 24 sont aussi extrêmes : p = 2/24.
    assert_eq!(une("test_correlation([1, 2, 3, 4], [1, 2, 3, 4], {\"methode\": \"spearman\"})[\"p_valeur\"]"), "0.0833333");
    assert_eq!(une("test_correlation([1, 2, 3, 4], [1, 2, 3, 4], {\"methode\": \"kendall\"})[\"p_valeur\"]"), "0.0833333");
    let v = valeurs("", "test_correlation([1, 2, 3], [5, 5, 5])", &["r", "p_valeur", "loi", "indefinis"]);
    assert!(v[..3] == ["nul", "nul", "nul"] && v[3].contains("ne varie pas"), "{v:?}");
    assert!(une("test_correlation([1, 2, 3], [5, 7, 6])[\"indefinis\"]").contains("au moins 4 paires"));
    assert!(une("test_correlation([1, 2, 3, 4], [5, 7, 6, 8], {\"methode\": \"kendall\"})[\"indefinis\"]").contains("au moins 5 paires"));
    // Les unités ne changent rien.
    assert_eq!(une("test_correlation([1 m, 200 cm, 3 m, 4 m], [5 kg, 7 kg, 6000 g, 8 kg])[\"r\"]"), "0.8");
    assert_eq!(une("test_correlation([1 m, 2 m, 3 m, 4 m], [36 °C, 38 °C, 37 °C, 39 °C])[\"r\"]"), "0.8");
    contient("test_correlation([1, 2], [3, 4])", &["au moins 3 paires"]);
    contient("test_correlation([1, 2, 3], [3, 4])", &["une de chaque par sujet"]);
    contient("test_correlation([1, 2, nul], [3, 4, 5])", &["valeur 3 manque"]);
    contient("test_correlation([1, 2, 3], [3, 4, 5], {\"methode\": \"phi\"})", &["\"spearman\""]);
}

#[test]
fn tailles_d_effet() {
    // Lakens (2013), deux films : d = 1.13 [0.16, 2.06], g = 1.08.
    let films = "quet a <- [9, 7, 8, 9, 8, 9, 9, 10, 9, 9]\nquet b <- [9, 6, 7, 8, 7, 9, 8, 8, 8, 7]";
    let r = valeurs(films, "taille_effet(a, b)", &["effectifs", "difference", "d", "intervalle", "g", "delta_glass", "indefinis"]);
    assert_eq!(r, ["[10, 10]", "1.000", "1.12588", "[0.163077, 2.06215]", "1.07819", "1.05409", "[]"]);
    // Les mêmes personnes : d = 1.50, et 1.13 avec l'écart type moyen.
    let r = valeurs(films, "taille_effet(a, b, {\"apparie\": vrai})", &["d", "d_moyen"]);
    assert_eq!(r, ["1.5", "1.1287"]);
    // Documentation d'effectsize : sommeil de 10 personnes (Student, 1908),
    // −1.28 [−2.12, −0.41] ; g −1.17 [−1.94, −0.38].
    let r = valeurs("", "taille_effet([0.7, -1.6, -0.2, -1.2, -0.1, 3.4, 3.7, 0.8, 0.0, 2.0], [1.9, 0.8, 1.1, 0.1, -0.1, 4.4, 5.5, 1.6, 4.6, 3.4], {\"apparie\": vrai})", &["d", "intervalle", "g", "intervalle_g"]);
    let deux = |t: &str| t.trim_matches(['[', ']']).split(", ").map(|x| format!("{:.2}", x.parse::<f64>().expect(t))).collect::<Vec<_>>().join(" ");
    assert_eq!(r.iter().map(|t| deux(t)).collect::<Vec<_>>(), ["-1.28", "-2.12 -0.41", "-1.17", "-1.94 -0.38"]);
    // Et consommation de 32 voitures (`mtcars`) : −1.48 [−2.27, −0.67] ;
    // g −1.44 [−2.21, −0.65].
    let r = valeurs("", "taille_effet([21.4, 18.7, 18.1, 14.3, 24.4, 22.8, 19.2, 17.8, 16.4, 17.3, 15.2, 10.4, 10.4, 14.7, 21.5, 15.5, 15.2, 13.3, 19.2], [21, 21, 22.8, 32.4, 30.4, 33.9, 27.3, 26, 30.4, 15.8, 19.7, 15, 21.4])", &["d", "intervalle", "g", "intervalle_g"]);
    assert_eq!(r.iter().map(|t| deux(t)).collect::<Vec<_>>(), ["-1.48", "-2.27 -0.67", "-1.44", "-2.21 -0.65"]);
}

#[test]
fn tailles_d_effet_cas_limites() {
    let r = valeurs("", "taille_effet([1, 1], [2, 2])", &["d", "g", "delta_glass", "indefinis"]);
    assert!(r[..3] == ["nul", "nul", "nul"] && r[3].contains("aucune dispersion dans les groupes") && r[3].contains("second groupe"), "{r:?}");
    let r = valeurs("", "taille_effet([1, 3], [5])", &["d", "g", "indefinis"]);
    assert!(r[0] != "nul" && r[1] == "nul" && r[2].contains("au moins 2 degrés de liberté"), "{r:?}");
    let r = valeurs("", "taille_effet([1.1, 2.1, 3.1], [1, 2, 3], {\"apparie\": vrai})", &["d", "d_moyen", "indefinis"]);
    assert!(r[0] == "nul" && r[1] == "0.1" && r[2].contains("ne varient pas"), "{r:?}");
    assert_eq!(une("taille_effet([36 °C, 37 °C, 38 °C], [37 °C, 38 °C, 39 °C])[\"difference\"]"), "-1.000 K");
    contient("taille_effet([1, 2], [1], {\"apparie\": vrai})", &["une de chaque par sujet"]);
    contient("taille_effet([1 kg, 2 kg], [1, 2])", &["n'en a pas"]);
    contient("taille_effet([1, 2], [3, 4], {\"apparie\": 1})", &["vrai ou faux attendu"]);
    // ω² du manuel du NIST : (27.897 − 2 × 1.4543) / (45.349 + 1.4543).
    assert_eq!(une("anova([[6.9, 5.4, 5.8, 4.6, 4.0], [8.3, 6.8, 7.8, 9.2, 6.5], [8.0, 10.5, 8.1, 6.9, 9.3]])[\"omega2\"]"), "0.533904");
}

/// Des nombres, jamais un avis.
#[test]
fn liens_nombres_seulement() {
    let r = lignes("dist corriger_p([0.001, 0.2])\ndist comparer_deux_a_deux([[1, 2, 3], [7, 8, 9], [4, 5, 7]])\ndist test_correlation([1, 2, 3, 4, 5], [1, 2, 3, 5, 4])\ndist taille_effet([1, 2, 3], [7, 8, 9])").join("\n").to_lowercase();
    for mot in ["significati", "petit effet", "grand effet", "fort", "faible", "élevé", "normale\""] {
        assert!(!r.contains(mot), "« {mot} » dans\n{r}");
    }
}
