//! Médecine, lot 14 : régressions à plusieurs facteurs, vérification du
//! modèle de Cox, risques concurrents. Exemples publiés, puis valeurs
//! recalculées avec statsmodels 0.15.0 et avec R (survival, cmprsk).

use super::{erreur, lignes, une};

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

/// Emploi aux États-Unis, 1947 à 1962 (Longley, 1967) : un jeu d'épreuve du
/// NIST, avec des résultats certifiés.
const LONGLEY: &str = "quet t <- {\"valeurs\": [60323, 61122, 60171, 61187, 63221, 63639, 64989, 63761, 66019, 67857, 68169, 66513, 68655, 69564, 69331, 70551], \"facteurs\": {
\"prix\": [83.0, 88.5, 88.2, 89.5, 96.2, 98.1, 99.0, 100.0, 101.2, 104.6, 108.4, 110.8, 112.6, 114.2, 115.7, 116.9],
\"pnb\": [234289, 259426, 258054, 284599, 328975, 346999, 365385, 363112, 397469, 419180, 442769, 444546, 482704, 502601, 518173, 554894],
\"chomeurs\": [2356, 2325, 3682, 3351, 2099, 1932, 1870, 3578, 2904, 2822, 2936, 4681, 3813, 3931, 4806, 4007],
\"armee\": [1590, 1456, 1616, 1650, 3099, 3594, 3547, 3350, 3048, 2857, 2798, 2637, 2552, 2514, 2572, 2827],
\"population\": [107608, 108632, 109773, 110929, 112075, 113270, 115094, 116219, 117388, 118734, 120445, 121950, 123366, 125368, 127852, 130081],
\"annee\": [1947, 1948, 1949, 1950, 1951, 1952, 1953, 1954, 1955, 1956, 1957, 1958, 1959, 1960, 1961, 1962]}}";

/// Tension de douze sujets, données inventées.
const TENSION: &str = "quet t <- {\"valeurs\": [118 mmHg, 127 mmHg, 121 mmHg, 125 mmHg, 131 mmHg, 124 mmHg, 135 mmHg, 129 mmHg, 138 mmHg, 131 mmHg, 142 mmHg, 133 mmHg], \"facteurs\": {\"age\": [34 a, 41 a, 45 a, 48 a, 50 a, 52 a, 55 a, 57 a, 60 a, 62 a, 65 a, 68 a], \"fumeur\": [faux, vrai, faux, faux, vrai, faux, vrai, faux, vrai, faux, vrai, faux]}}";

#[test]
fn regression_multiple_certifiee() {
    // NIST : −3482258.63459582 (890420.383607373), 15.0618722713733
    // (84.9149257747669), −0.0358191792925910 (0.0334910077722432),
    // −2.02022980381683 (0.488399681651699), −1.03322686717359
    // (0.214274163161675), −0.0511041056535807 (0.226073200069370),
    // 1829.15146461355 (455.478499142212) ; écart 304.854073561965,
    // R² 0.995479004577296, F 330.285339234588 (6 et 9).
    let r = valeurs(LONGLEY, "regression_multiple(t)", &["sujets", "coefficients", "erreurs_types", "ecart_residuel", "r2", "r2_ajuste", "f", "ddl", "p_valeur", "inflation", "indefinis"]);
    assert_eq!(r, [
        "16",
        "{constante: -3482260.0, prix: 15.0619, pnb: -0.0358192, chomeurs: -2.02023, armee: -1.03323, population: -0.0511041, annee: 1829.15}",
        "{constante: 890420.0, prix: 84.9149, pnb: 0.033491, chomeurs: 0.4884, armee: 0.214274, population: 0.226073, annee: 455.478}",
        "304.9", "0.995479", "0.992465", "330.285", "[6, 9]", "4.98403×10⁻¹⁰",
        "{prix: 135.532, pnb: 1788.51, chomeurs: 33.6189, armee: 3.58893, population: 399.151, annee: 758.981}",
        "[]"]);
}

#[test]
fn regression_multiple_unites() {
    let r = valeurs(TENSION, "regression_multiple(t)", &["coefficients", "erreurs_types", "intervalles", "p_valeurs", "ecart_residuel", "r2", "r2_ajuste", "f", "ddl", "p_valeur"]);
    assert_eq!(r, [
        "{constante: 98.7942 mmHg, age: 0.517597 mmHg/a, fumeur: 7.75203 mmHg}",
        "{constante: 2.15592 mmHg, age: 0.0400849 mmHg/a, fumeur: 0.786523 mmHg}",
        "{constante: [93.9172 mmHg, 103.671 mmHg], age: [0.426918 mmHg/a, 0.608275 mmHg/a], fumeur: [5.97279 mmHg, 9.53127 mmHg]}",
        "{constante: 5.61532×10⁻¹², age: 4.11473×10⁻⁷, fumeur: 4.03663×10⁻⁶}",
        "1.337 mmHg", "0.970048", "0.963392", "145.741", "[2, 9]", "1.39287×10⁻⁷"]);
    let r = lignes(&format!("{TENSION}\nquet r <- regression_multiple(t)\ndist r[\"calculees\"][1]\ndist r[\"residus\"][1]\ndist r[\"influences\"][1]\ndist r[\"influences\"][11]\ndist r[\"inflation\"][\"age\"]\ndist longueur(r[\"residus\"])"));
    assert_eq!(r, ["116.4 mmHg", "1.607 mmHg", "0.690144", "0.385516", "1.00961", "12"]);
    // Un effet de température est un écart, en K ; la constante, une valeur.
    let c = "quet t <- {\"valeurs\": [36.5 °C, 37.1 °C, 36.9 °C, 37.6 °C], \"facteurs\": {\"x\": [0, 1, 2, 3]}}";
    assert_eq!(valeurs(c, "regression_multiple(t)", &["coefficients", "ecart_residuel"]), ["{constante: 36.56 °C, x: 0.31 K}", "0.2711 K"]);
}

#[test]
fn regression_multiple_zeros() {
    // Une constante ou un effet exactement nul, pas un reste d'arrondi.
    let t = "quet t <- {\"valeurs\": [1e-9 m, 3e-9 m, 2e-9 m, 5e-9 m], \"facteurs\": {\"t\": [1 h, 2 h, 3 h, 4 h]}}";
    assert_eq!(valeurs(t, "regression_multiple(t)", &["coefficients"]), ["{constante: 0 m, t: 1.1×10⁻⁹ m/h}"]);
    let t = "quet t <- {\"valeurs\": [0.1, 0.7, 0.7, 0.1], \"facteurs\": {\"x\": [0.1, 0.2, 0.3, 0.4]}}";
    assert_eq!(valeurs(t, "regression_multiple(t)", &["coefficients", "r2"]), ["{constante: 0.4, x: 0.0}", "0.0"]);
}

#[test]
fn regression_multiple_limites() {
    let r = valeurs("quet t <- {\"valeurs\": [3, 5, 7, 9], \"facteurs\": {\"x\": [1, 2, 3, 4]}}", "regression_multiple(t)", &["coefficients", "intervalles", "p_valeur", "r2", "indefinis"]);
    assert_eq!(r[..4], ["{constante: 1.0, x: 2.0}", "{constante: nul, x: nul}", "nul", "1.0"]);
    assert!(r[4].contains("passe exactement"), "{}", r[4]);
    // Le dernier sujet est le seul à avoir z.
    let r = valeurs("quet t <- {\"valeurs\": [3, 5, 6, 9, 4], \"facteurs\": {\"x\": [1, 2, 3, 4, 2], \"z\": [0, 0, 0, 0, 1]}}", "regression_multiple(t)", &["influences", "indefinis"]);
    assert!(r[0].ends_with("nul]") && r[1].contains("sujet 5"), "{r:?}");
    contient("regression_multiple({\"valeurs\": [3, 5, 6], \"facteurs\": {\"x\": [1, 2, 3], \"z\": [1, 0, 1]}})", &["3 sujets pour 3 coefficients", "au moins 4"]);
    contient("regression_multiple({\"valeurs\": [3, 3, 3, 3], \"facteurs\": {\"x\": [1, 2, 3, 4]}})", &["rien à expliquer"]);
    contient("regression_multiple({\"valeurs\": [3, 5, 6, 9, 4], \"facteurs\": {\"x\": [1, 2, 3, 4, 2], \"z\": [2, 4, 6, 8, 4]}})", &["« z »"]);
    contient("regression_multiple({\"valeurs\": [3, 5, 6, 9], \"facteurs\": {\"x\": [1, 2, 3]}})", &["3", "4"]);
    contient("regression_multiple({\"valeurs\": [3, nul, 6, 9], \"facteurs\": {\"x\": [1, 2, 3, 4]}})", &["valeur 2 manque"]);
    contient("regression_multiple({\"valeurs\": [3, 5, 6, 9]})", &["facteurs"]);
}

/// Morts par maladie coronaire chez des médecins britanniques (Doll et Hill,
/// 1966), dans l'exemple du manuel de Stata pour `poisson`.
const MEDECINS: &str = "quet t <- {\"cas\": [32, 104, 206, 186, 102, 2, 12, 28, 28, 31], \"exposition\": [52407 a, 43248 a, 28612 a, 12663 a, 5317 a, 18790 a, 10673 a, 5710 a, 2585 a, 1462 a], \"facteurs\": {\"fumeur\": [1, 1, 1, 1, 1, 0, 0, 0, 0, 0], \"45-54\": [0, 1, 0, 0, 0, 0, 1, 0, 0, 0], \"55-64\": [0, 0, 1, 0, 0, 0, 0, 1, 0, 0], \"65-74\": [0, 0, 0, 1, 0, 0, 0, 0, 1, 0], \"75-84\": [0, 0, 0, 0, 1, 0, 0, 0, 0, 1]}}";

#[test]
fn regression_poisson_publiee() {
    // Stata : 1.425519 (1.154984 à 1.759421), 4.410584 (3.009011 à
    // 6.464997), 13.8392 (9.654328 à 19.83809), 28.51678 (19.85177 à
    // 40.96395), 40.45121 (27.75326 à 58.95885), constante .0003636,
    // LR chi2(5) = 922.93.
    let r = valeurs(MEDECINS, "regression_poisson(t)", &["lignes", "cas", "rapports_taux", "intervalles", "taux_base", "khi2", "ddl", "p_valeur"]);
    assert_eq!(r, [
        "10", "731",
        "{fumeur: 1.42552, 45-54: 4.41058, 55-64: 13.8392, 65-74: 28.5168, 75-84: 40.4512}",
        "{fumeur: [1.15498, 1.75942], 45-54: [3.00901, 6.465], 55-64: [9.65433, 19.8381], 65-74: [19.8518, 40.964], 75-84: [27.7533, 58.9589]}",
        "0.000363647 a⁻¹", "922.935", "5", "2.89205×10⁻¹⁹⁷"]);
    let r = valeurs(MEDECINS, "regression_poisson(t)", &["erreurs_types", "p_valeurs", "deviance", "khi2_pearson", "ddl_reste", "p_deviance", "p_pearson", "dispersion", "indefinis", "remarques"]);
    assert_eq!(r, [
        "{constante: 0.191762, fumeur: 0.107374, 45-54: 0.195103, 55-64: 0.183727, 65-74: 0.184799, 75-84: 0.19222}",
        "{constante: 0.0, fumeur: 0.000960418, 45-54: 2.82141×10⁻¹⁴, 55-64: 2.15326×10⁻⁴⁶, 65-74: 1.83245×10⁻⁷³, 75-84: 1.43006×10⁻⁸²}",
        "12.1324", "11.1553", "4", "0.0163936", "0.0248726", "2.78883", "[]", "[]"]);
    assert_eq!(une(&format!("0\n{MEDECINS}\ndist regression_poisson(t)[\"attendus\"][1]")), "0 / 27.1671");
}

#[test]
fn regression_poisson_dispersion() {
    let r = valeurs(MEDECINS, "regression_poisson(t, {\"dispersion\": \"estimee\"})", &["rapports_taux", "erreurs_types", "p_valeurs", "f", "ddl", "p_valeur", "dispersion"]);
    assert_eq!(r, [
        "{fumeur: 1.42552, 45-54: 4.41058, 55-64: 13.8392, 65-74: 28.5168, 75-84: 40.4512}",
        "{constante: 0.320238, fumeur: 0.179313, 45-54: 0.325819, 55-64: 0.306821, 65-74: 0.308611, 75-84: 0.321003}",
        "{constante: 1.58698×10⁻⁵, fumeur: 0.119184, 45-54: 0.0103805, 55-64: 0.00102102, 65-74: 0.000408497, 75-84: 0.000323483}",
        "66.1879", "[5, 4]", "0.000616537", "2.78883"]);
    assert_eq!(une(&format!("0\n{MEDECINS}\ndist regression_poisson(t, {{\"dispersion\": \"estimee\"}})[\"intervalles\"][\"fumeur\"]")), "0 / [0.86648, 2.34524]");
}

#[test]
fn regression_poisson_deux_taux() {
    // Un seul facteur oui ou non : le rapport de taux de comparer_taux().
    let t = "quet t <- {\"cas\": [30, 20], \"exposition\": [1000 a, 1200 a], \"facteurs\": {\"x\": [vrai, faux]}}";
    let r = valeurs(t, "regression_poisson(t)", &["rapports_taux", "taux_base", "intervalles", "ddl_reste", "p_deviance", "dispersion", "indefinis"]);
    assert_eq!(r[..6], ["{x: 1.8}", "0.0166667 a⁻¹", "{x: [1.02224, 3.16952]}", "0", "nul", "nul"]);
    assert!(r[6].contains("autant de coefficients que de lignes"), "{}", r[6]);
    // Sans exposition : le nombre de cas par ligne.
    let r = valeurs("quet t <- {\"cas\": [3, 5, 4, 9, 12, 11], \"facteurs\": {\"x\": [0, 0, 0, 1, 1, 1]}}", "regression_poisson(t)", &["rapports_taux", "taux_base", "remarques"]);
    assert_eq!(r[..2], ["{x: 2.66667}", "4.0"]);
    assert!(r[2].contains("3 lignes ont moins de 5 cas attendus"), "{}", r[2]);
}

#[test]
fn regression_poisson_limites() {
    contient("regression_poisson({\"cas\": [3, 5, 0, 0], \"facteurs\": {\"x\": [0, 0, 1, 1]}})", &["pas de solution finie", "sans aucun cas"]);
    contient("regression_poisson({\"cas\": [0, 0, 0], \"facteurs\": {\"x\": [0, 1, 1]}})", &["aucun cas"]);
    contient("regression_poisson({\"cas\": [3, 5.5, 2], \"facteurs\": {\"x\": [0, 1, 1]}})", &["« cas », valeur 2", "entier"]);
    contient("regression_poisson({\"cas\": [3, 5, 2], \"exposition\": [10 a, 0 a, 5 a], \"facteurs\": {\"x\": [0, 1, 1]}})", &["« exposition », valeur 2", "0 a"]);
    contient("regression_poisson({\"cas\": [3, 5, 2], \"exposition\": [10 a, 5 a], \"facteurs\": {\"x\": [0, 1, 1]}})", &["3 cas et 2 expositions"]);
    contient("regression_poisson({\"cas\": [3, 5], \"facteurs\": {\"x\": [0, 1]}}, {\"dispersion\": \"estimee\"})", &["autant de coefficients"]);
    contient("regression_poisson({\"cas\": [3, 5, 4], \"facteurs\": {\"x\": [0, 1, 1]}}, {\"dispersion\": \"autre\"})", &["dispersion", "poisson", "estimee"]);
}

/// Vingt-six patientes d'un essai (Edmonson et al., 1979) : le jeu `ovarian`
/// du paquet R survival, celui de l'aide de `cox.zph`.
const OVAIRE: &str = "quet t <- {\"temps\": [59 j, 115 j, 156 j, 421 j, 431 j, 448 j, 464 j, 475 j, 477 j, 563 j, 638 j, 744 j, 769 j, 770 j, 803 j, 855 j, 1040 j, 1106 j, 1129 j, 1206 j, 1227 j, 268 j, 329 j, 353 j, 365 j, 377 j], \"evenements\": [1, 1, 1, 0, 1, 0, 1, 1, 0, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 0], \"facteurs\": {\"age\": [72.3315 a, 74.4932 a, 66.4658 a, 53.3644 a, 50.3397 a, 56.4301 a, 56.937 a, 59.8548 a, 64.1753 a, 55.1781 a, 56.7562 a, 50.1096 a, 59.6301 a, 57.0521 a, 39.2712 a, 43.1233 a, 38.8932 a, 44.6 a, 53.9068 a, 44.2055 a, 59.589 a, 74.5041 a, 43.137 a, 63.2192 a, 64.4247 a, 58.3096 a], \"etat\": [1, 1, 2, 1, 1, 2, 2, 2, 1, 2, 2, 1, 2, 1, 1, 2, 2, 1, 1, 1, 2, 2, 1, 2, 1, 1]}}";

/// Douze sujets, avec des événements à la même date.
const EGALITES: &str = "quet t <- {\"temps\": [1, 2, 2, 3, 3, 3, 4, 5, 5, 6, 7, 8], \"evenements\": [1, 1, 1, 1, 1, 0, 1, 1, 0, 1, 0, 1], \"facteurs\": {\"x\": [0, 1, 0, 1, 1, 0, 0, 1, 0, 1, 0, 0], \"a\": [50, 61, 47, 66, 58, 52, 49, 70, 55, 60, 45, 51]}}";

#[test]
fn verifier_cox_comme_r() {
    // cox.zph (survival 3.8-12) : 0.69773 p 0.4035, 2.37080 p 0.1236,
    // ensemble 3.63349 p 0.1626 ; concordance 0.7844037.
    let r = valeurs(OVAIRE, "verifier_cox(t)", &["sujets", "evenements", "echelle", "khi2", "p_valeurs", "khi2_ensemble", "ddl_ensemble", "p_ensemble", "concordance", "indefinis"]);
    assert_eq!(r, ["26", "12", "survie", "{age: 0.697727, etat: 2.3708}", "{age: 0.403549, etat: 0.123624}", "3.63349", "2", "0.162554", "0.784404", "[]"]);
    for (echelle, khi2, ensemble) in [
        ("rang", "{age: 0.745787, etat: 2.38307}", "3.7613"),
        ("temps", "{age: 1.12358, etat: 2.16302}", "3.89906"),
        ("log", "{age: 1.22667, etat: 2.04233}", "3.3418"),
    ] {
        assert_eq!(valeurs(OVAIRE, &format!("verifier_cox(t, {{\"echelle\": \"{echelle}\"}})"), &["khi2", "khi2_ensemble"]), [khi2, ensemble], "{echelle}");
    }
    let r = lignes(&format!("{OVAIRE}\nquet r <- verifier_cox(t)\ndist r[\"temps\"][1]\ndist r[\"temps\"][12]\ndist r[\"effets\"][\"age\"][1]\ndist r[\"effets\"][\"age\"][5]\ndist r[\"effets\"][\"etat\"][12]"));
    assert_eq!(r, ["59 j", "638 j", "0.270597 a⁻¹", "-0.319919 a⁻¹", "1.50932"]);
}

#[test]
fn verifier_cox_egalites() {
    let r = valeurs(EGALITES, "verifier_cox(t)", &["khi2", "khi2_ensemble", "p_ensemble", "concordance", "temps", "effets"]);
    assert_eq!(r, ["{x: 1.8885, a: 2.67894}", "2.68936", "0.260623", "0.62963", "[1.0, 2.0, 2.0, 3.0, 3.0, 4.0, 5.0, 6.0, 8.0]",
        "{x: [-2.40493, 4.38636, 0.283202, 0.369061, 7.82815, -0.0531559, -2.67762, 3.8861, 1.45215], a: [0.0152297, -0.143763, -0.200254, 0.175795, -0.389279, -0.125125, 0.414418, -0.0655514, -0.0398163]}"]);
    let r = valeurs(EGALITES, "verifier_cox(t, {\"egalites\": \"breslow\", \"echelle\": \"rang\"})", &["khi2", "khi2_ensemble", "p_ensemble"]);
    assert_eq!(r, ["{x: 2.13778, a: 2.87223}", "2.87341", "0.23771"]);
}

#[test]
fn verifier_cox_limites() {
    // Tous les événements à la même date : rien ne peut changer avec le temps.
    let r = valeurs("quet t <- {\"temps\": [2, 2, 3, 4], \"evenements\": [1, 1, 0, 0], \"facteurs\": {\"x\": [1, 0, 1, 0]}}", "verifier_cox(t)", &["khi2", "khi2_ensemble", "p_ensemble", "indefinis"]);
    assert_eq!(r[..3], ["{x: nul}", "nul", "nul"]);
    assert!(r[3].contains("plusieurs dates"), "{}", r[3]);
    contient("verifier_cox({\"temps\": [0, 2, 3, 4], \"evenements\": [1, 1, 0, 1], \"facteurs\": {\"x\": [1, 0, 1, 0]}}, {\"echelle\": \"log\"})", &["temps 0", "logarithme"]);
    contient("verifier_cox({\"temps\": [1, 2], \"evenements\": [0, 0], \"facteurs\": {\"x\": [1, 0]}})", &["aucun événement"]);
    contient("verifier_cox({\"temps\": [1, 2, 3, 4], \"evenements\": [1, 1, 0, 0], \"facteurs\": {\"x\": [1, 1, 0, 0]}})", &["pas de solution finie"]);
    contient("verifier_cox({\"temps\": [1, 2, 3], \"evenements\": [1, 1, 1], \"facteurs\": {\"x\": [1, 0, 1]}}, {\"niveau\": 0.9})", &["niveau"]);
}

/// Douze suivis : cause 1, cause 2, ou suivi arrêté.
const CAUSES: &str = "quet t <- {\"temps\": [2 a, 3 a, 3 a, 5 a, 6 a, 6 a, 7 a, 8 a, 9 a, 10 a, 12 a, 12 a], \"causes\": [1, 2, 1, 0, 1, 2, 0, 1, 2, 1, 0, 2]}";

#[test]
fn incidences_comme_r() {
    // cuminc et timepoints (cmprsk 2.2-12).
    let r = valeurs(CAUSES, "incidence_cumulee(t, {\"aux_temps\": [1 a, 6 a, 12 a, 20 a]})", &["sujets", "evenements", "censures", "temps", "incidences", "survie", "a_risque", "dernier_suivi", "incidences_aux_temps", "intervalles_aux_temps", "indefinis"]);
    assert_eq!(r[..10], [
        "12", "{1: 5, 2: 4}", "3", "[0 a, 2 a, 3 a, 6 a, 8 a, 9 a, 10 a, 12 a]",
        "{1: [0.0, 0.0833333, 0.166667, 0.260417, 0.372917, 0.372917, 0.485417, 0.485417], 2: [0.0, 0.0, 0.0833333, 0.177083, 0.177083, 0.289583, 0.289583, 0.402083]}",
        "[1.0, 0.916667, 0.75, 0.5625, 0.45, 0.3375, 0.225, 0.1125]", "[12, 12, 11, 8, 5, 4, 3, 2]", "12 a",
        "{1: [0.0, 0.260417, 0.485417, nul], 2: [0.0, 0.177083, 0.402083, nul]}",
        "{1: [nul, [0.0553934, 0.534894], [0.142593, 0.764765], nul], 2: [nul, [0.0238546, 0.448343], [0.0866561, 0.712201], nul]}"]);
    assert!(r[10].contains("20 a") && r[10].contains("12 a"), "{}", r[10]);
}

#[test]
fn incidence_et_survie() {
    // Une seule cause : 1 moins la survie de kaplan_meier.
    let r = lignes("quet c <- incidence_cumulee({\"temps\": [6, 7, 10, 15, 19, 25], \"causes\": [\"a\", faux, \"a\", \"a\", faux, \"a\"]})\nquet k <- kaplan_meier({\"temps\": [6, 7, 10, 15, 19, 25], \"evenements\": [1, 0, 1, 1, 0, 1]})\ndist c[\"survie\"] = k[\"survie\"]\ndist c[\"remarques\"]");
    assert_eq!(r[0], "vrai");
    assert!(r[1].contains("kaplan_meier"), "{}", r[1]);
    // Traiter l'autre cause comme un suivi arrêté surestime l'incidence.
    let r = lignes(&format!("{CAUSES}\nquet k <- kaplan_meier({{\"temps\": t[\"temps\"], \"evenements\": [c = 1 por cadhuna c in t[\"causes\"]]}}, {{\"aux_temps\": [10 a]}})\ndist 1 - k[\"survie_aux_temps\"][1] > incidence_cumulee(t, {{\"aux_temps\": 10 a}})[\"incidences_aux_temps\"][\"1\"][1]"));
    assert_eq!(r, ["vrai"]);
}

#[test]
fn incidences_limites() {
    contient("incidence_cumulee({\"temps\": [1, 2], \"causes\": [0, faux]})", &["aucun événement"]);
    contient("incidence_cumulee({\"temps\": [1, 2], \"causes\": [1]})", &["2 temps et 1 cause"]);
    contient("incidence_cumulee({\"temps\": [1, 2], \"causes\": [1, vrai]})", &["valeur 2", "nom de la cause"]);
    contient("incidence_cumulee({\"temps\": [1, 2], \"causes\": [1, -1]})", &["valeur 2", "à partir de 1"]);
    contient("incidence_cumulee({\"temps\": [-1, 2], \"causes\": [1, 1]})", &["temps"]);
    contient("incidence_cumulee({\"temps\": [1, 2], \"causes\": [1, 1]}, {\"aux_temps\": [-1]})", &["négatif"]);
}

/// Trois groupes de dix.
const GROUPES: &str = "quet A <- {\"temps\": [2, 3, 3, 5, 6, 6, 7, 8, 9, 10], \"causes\": [1, 2, 1, 0, 1, 2, 0, 1, 2, 1]}\nquet B <- {\"temps\": [1, 4, 4, 5, 7, 8, 8, 10, 11, 12], \"causes\": [2, 2, 1, 0, 2, 1, 2, 0, 2, 1]}\nquet C <- {\"temps\": [3, 5, 6, 6, 9, 9, 11, 12, 13, 14], \"causes\": [1, 0, 0, 2, 1, 1, 2, 0, 1, 0]}";

#[test]
fn test_gray_comme_r() {
    // cuminc (cmprsk 2.2-12) : 2.939911341 p 0.2299356779, 2.501646830
    // p 0.2862689816 ; A et B seuls : 2.436011663 p 0.1185773726,
    // 0.1572424704 p 0.6917081015.
    let r = valeurs(GROUPES, "test_gray({\"A\": A, \"B\": B, \"C\": C})", &["groupes", "effectifs", "evenements", "khi2", "ddl", "p_valeurs", "indefinis"]);
    assert_eq!(r, ["[\"A\", \"B\", \"C\"]", "[10, 10, 10]", "{1: [5, 3, 4], 2: [3, 5, 2]}", "{1: 2.93991, 2: 2.50165}", "{1: 2, 2: 2}", "{1: 0.229936, 2: 0.286269}", "[]"]);
    let r = valeurs(GROUPES, "test_gray({\"A\": A, \"B\": B})", &["khi2", "ddl", "p_valeurs"]);
    assert_eq!(r, ["{1: 2.43601, 2: 0.157242}", "{1: 1, 2: 1}", "{1: 0.118577, 2: 0.691708}"]);
}

#[test]
fn test_gray_limites() {
    // La cause 2 ne survient qu'une fois l'autre groupe fini.
    let r = valeurs("quet A <- {\"temps\": [1, 2, 3], \"causes\": [1, 0, 1]}\nquet B <- {\"temps\": [2, 5, 6], \"causes\": [1, 2, 0]}", "test_gray({\"A\": A, \"B\": B})", &["khi2", "ddl", "p_valeurs", "indefinis"]);
    assert!(r[0].ends_with("2: nul}") && r[1].ends_with("2: nul}") && r[2].ends_with("2: nul}"), "{r:?}");
    assert!(r[3].contains("cause « 2 »"), "{}", r[3]);
    contient("test_gray({\"A\": {\"temps\": [1, 2], \"causes\": [1, 0]}})", &["au moins 2 groupes"]);
    contient("test_gray({\"A\": {\"temps\": [1, 2], \"causes\": [0, 0]}, \"B\": {\"temps\": [1, 2], \"causes\": [0, 0]}})", &["aucun événement"]);
    contient("test_gray({\"A\": {\"temps\": [1, 2], \"causes\": [1, 0]}, \"B\": {\"temps\": [1, 2, 3], \"causes\": [1, 0]}})", &["B", "3 temps et 2 causes"]);
}
