//! Médecine, lot 13 : fiabilité des mesures (plusieurs juges, corrélation
//! intraclasse, alpha de Cronbach). Exemples publiés, puis valeurs
//! recalculées avec NumPy et SciPy 1.18.1.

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

/// Quinze patients classés par six psychiatres (Fleiss, 1971), repris dans
/// la documentation du paquet R irrCAC (`distrib.6raters`).
const PSYCHIATRES: &str = "quet t <- [[0, 0, 0, 6, 0], [0, 3, 0, 0, 3], [0, 1, 4, 0, 1], [0, 0, 0, 0, 6], [0, 3, 0, 3, 0], [2, 0, 4, 0, 0], [0, 0, 4, 0, 2], [2, 0, 3, 1, 0], [2, 0, 0, 4, 0], [0, 0, 0, 0, 6], [1, 0, 0, 5, 0], [1, 1, 0, 4, 0], [0, 3, 3, 0, 0], [1, 0, 0, 5, 0], [0, 2, 0, 3, 1]]";

/// Douze sujets, quatre juges, des avis manquants (`cac.raw4raters`).
const QUATRE: &str = "quet t <- [[1, 1, nul, 1], [2, 2, 3, 2], [3, 3, 3, 3], [3, 3, 3, 3], [2, 2, 2, 2], [1, 2, 3, 4], [4, 4, 4, 4], [1, 1, 2, 1], [2, 2, 2, 2], [nul, 5, 5, 5], [nul, nul, 1, 1], [nul, nul, 3, nul]]";

#[test]
fn plusieurs_juges_publies() {
    // irrCAC : kappa 0.4139265 (0.24 à 0.588), alpha 0.4204384 (0.244 à
    // 0.597), accord observé 0.5511111, dû au hasard 0.2340741.
    let r = valeurs(PSYCHIATRES, "accord_juges(t, {\"donnees\": \"effectifs\"})", &["sujets", "avis", "avis_par_sujet", "accord_observe", "accord_hasard", "kappa", "intervalle", "alpha", "intervalle_alpha", "indefinis", "remarques"]);
    assert_eq!(r, ["15", "90", "[6, 6]", "55.11 %", "23.41 %", "0.413926", "[0.239785, 0.588068]", "0.420438", "[0.243639, 0.597238]", "[]", "[]"]);
    // Exemple de Wikipédia (dix sujets, quatorze juges) : 0.378, 0.213, 0.210.
    let w = "quet t <- [[0, 0, 0, 0, 14], [0, 2, 6, 4, 2], [0, 0, 3, 5, 6], [0, 3, 9, 2, 0], [2, 2, 8, 1, 1], [7, 7, 0, 0, 0], [3, 2, 6, 3, 0], [2, 5, 3, 2, 2], [6, 5, 2, 1, 0], [0, 2, 2, 3, 7]]";
    assert_eq!(valeurs(w, "accord_juges(t, {\"donnees\": \"effectifs\"})", &["accord_observe", "accord_hasard", "kappa"]), ["37.80 %", "21.28 %", "0.209931"]);
}

#[test]
fn avis_manquants_et_poids() {
    // irrCAC : 0.76117 (0.424 à 1), accord 0.8181818, hasard 0.2387153.
    let r = valeurs(QUATRE, "accord_juges(t)", &["sujets", "juges", "avis", "avis_par_sujet", "categories", "accord_observe", "accord_hasard", "kappa", "intervalle"]);
    assert_eq!(r, ["12", "4", "41", "[1, 4]", "[1, 2, 3, 4, 5]", "81.82 %", "23.87 %", "0.761169", "[0.424376, 1.0]"]);
    let r = lignes(&format!("{QUATRE}\nquet r <- accord_juges(t)[\"remarques\"]\ndist r"));
    assert!(r[0].contains("7 avis manquent") && r[0].contains("borne haute") && r[0].contains("1 sujet n'a qu'un avis"), "{}", r[0]);
    // Poids quadratiques : 0.86494 (0.544 à 1), accord 0.9753788, hasard 0.8177083.
    assert_eq!(valeurs(QUATRE, "accord_juges(t, {\"poids\": \"quadratique\"})", &["accord_observe", "accord_hasard", "kappa", "intervalle"]), ["97.54 %", "81.77 %", "0.864935", "[0.543517, 1.0]"]);
    assert_eq!(valeurs(QUATRE, "accord_juges(t, {\"poids\": \"lineaire\"})", &["kappa"]), ["0.817945"]);
    // Les mêmes avis, un juge par nom.
    let noms = "quet t <- {\"Anne\": [\"oui\", \"non\", \"oui\", \"oui\"], \"Bruno\": [\"oui\", \"non\", \"non\", \"oui\"], \"Chloé\": [\"oui\", \"non\", \"oui\", \"non\"]}";
    assert_eq!(valeurs(noms, "accord_juges(t)", &["sujets", "juges", "categories", "accord_observe", "accord_hasard", "kappa"]), ["4", "3", "[\"oui\", \"non\"]", "66.67 %", "51.39 %", "0.314286"]);
}

#[test]
fn plusieurs_juges_limites() {
    // Accord parfait : kappa vaut 1, sans intervalle.
    let r = valeurs("", "accord_juges([[1, 1, 1], [2, 2, 2], [1, 1, 1]])", &["kappa", "intervalle", "alpha", "indefinis"]);
    assert_eq!(r[..3], ["1.0", "nul", "1.0"]);
    assert!(r[3].contains("accord parfait"), "{}", r[3]);
    let r = valeurs("", "accord_juges([[1, 1, 1], [1, 1, 1]])", &["kappa", "alpha", "indefinis"]);
    assert_eq!(r[..2], ["nul", "nul"]);
    assert!(r[2].contains("une seule catégorie"), "{}", r[2]);
    contient("accord_juges([[1, 2]])", &["au moins 2 sujets"]);
    contient("accord_juges([[1], [2]])", &["au moins 2 juges"]);
    contient("accord_juges([[1, 2], [1, 2, 1]])", &["sujet 2", "3", "2"]);
    contient("accord_juges([[1, 2], [nul, nul]])", &["sujet 2", "aucun avis"]);
    contient("accord_juges([[1, nul], [nul, 2]])", &["deux avis"]);
    contient("accord_juges([[\"a\", \"b\"], [\"a\", \"a\"]], {\"poids\": \"lineaire\"})", &["l'ordre des catégories compte"]);
    contient("accord_juges([[1, 2], [2, 2]], {\"categories\": [1, 3]})", &["sujet 1", "absent de « categories »"]);
    contient("accord_juges([[1, 2.5], [2, 2]], {\"donnees\": \"effectifs\"})", &["nombre entier"]);
    contient("accord_juges({\"A\": [1, 2], \"B\": [1]})", &["« B »", "1", "2"]);
    contient("accord_juges(3)", &["accord_juges("]);
}

/// Six sujets notés par quatre juges (Shrout et Fleiss, 1979).
const NOTES: &str = "quet x <- [[9, 2, 5, 8], [6, 1, 3, 2], [8, 4, 6, 8], [7, 1, 2, 6], [10, 5, 6, 9], [6, 2, 4, 7]]";

#[test]
fn intraclasse_publiee() {
    // 0.29 (0.019 à 0.76) et 0.62 (0.071 à 0.93) ; F(5, 15) = 11.0.
    let r = valeurs(NOTES, "correlation_intraclasse(x)", &["sujets", "juges", "modele", "icc", "intervalle", "icc_moyenne", "intervalle_moyenne", "f", "ddl", "p_valeur"]);
    assert_eq!(r, ["6", "4", "accord", "0.289764", "[0.0187865, 0.761084]", "0.620051", "[0.0711368, 0.927232]", "11.0272", "[5, 15]", "0.000134567"]);
    // 0.71 (0.342 à 0.95) et 0.91 (0.676 à 0.99).
    let r = valeurs(NOTES, "correlation_intraclasse(x, {\"modele\": \"coherence\"})", &["icc", "intervalle", "icc_moyenne", "intervalle_moyenne", "f"]);
    assert_eq!(r, ["0.714841", "[0.342465, 0.945858]", "0.909316", "[0.675675, 0.985892]", "11.0272"]);
    // 0.17 (−0.133 à 0.72) et 0.44 (−0.884 à 0.91) ; F(5, 18) = 1.79, p = 0.16477.
    let r = valeurs(NOTES, "correlation_intraclasse(x, {\"modele\": \"un_facteur\"})", &["icc", "intervalle", "icc_moyenne", "intervalle_moyenne", "f", "ddl", "p_valeur"]);
    assert_eq!(r, ["0.165742", "[-0.132932, 0.72256]", "0.442797", "[-0.884442, 0.912415]", "1.79468", "[5, 18]", "0.164769"]);
}

#[test]
fn erreur_de_mesure() {
    // √6.263889, √1.019444 ; × 1.959964 × √2.
    let r = valeurs(NOTES, "correlation_intraclasse(x)", &["moyennes", "erreur_mesure", "changement_detectable", "niveau"]);
    assert_eq!(r, ["[7.667, 2.500, 4.333, 6.667]", "2.503", "6.937", "95 %"]);
    assert_eq!(valeurs(NOTES, "correlation_intraclasse(x, {\"modele\": \"coherence\"})", &["erreur_mesure", "changement_detectable"]), ["1.010", "2.799"]);
    // Des unités, et un juge par nom : 120, 118 mmHg…
    let t = "quet t <- {\"matin\": [120 mmHg, 135 mmHg, 110 mmHg, 142 mmHg], \"soir\": [118 mmHg, 131 mmHg, 113 mmHg, 140 mmHg]}";
    let r = valeurs(t, "correlation_intraclasse(t)", &["juges", "moyennes", "icc", "erreur_mesure"]);
    assert_eq!(r, ["2", "[126.8 mmHg, 125.5 mmHg]", "0.977035", "2.111 mmHg"]);
}

#[test]
fn intraclasse_limites() {
    // Deux juges décalés de 1 : cohérence parfaite, accord imparfait.
    let d = "quet x <- [[1, 2], [3, 4], [6, 7]]";
    let r = valeurs(d, "correlation_intraclasse(x, {\"modele\": \"coherence\"})", &["icc", "intervalle", "f", "erreur_mesure", "indefinis"]);
    assert_eq!(r[..4], ["1.0", "nul", "nul", "0.000"]);
    assert!(r[4].contains("aucune erreur de mesure"), "{}", r[4]);
    assert_eq!(valeurs(d, "correlation_intraclasse(x)", &["icc", "intervalle"]), ["0.926829", "nul"]);
    let r = valeurs("", "correlation_intraclasse([[5, 5], [5, 5], [5, 5]])", &["icc", "icc_moyenne", "p_valeur", "indefinis"]);
    assert_eq!(r[..3], ["nul", "nul", "nul"]);
    assert!(r[3].contains("toutes les mesures sont égales"), "{}", r[3]);
    // Les juges se contredisent : icc négatif, laissé tel quel.
    let r = valeurs("", "correlation_intraclasse([[1, 5], [5, 1], [2, 4], [4, 2.5]], {\"modele\": \"coherence\"})", &["icc", "remarques"]);
    assert!(r[0].starts_with("-0.9") && r[1].contains("négatif"), "{r:?}");
    contient("correlation_intraclasse([[1, 2]])", &["au moins 2 sujets"]);
    contient("correlation_intraclasse([[1], [2]])", &["au moins 2 juges"]);
    contient("correlation_intraclasse([[1, 2], [3, nul]])", &["juge 2", "valeur 2", "nul"]);
    contient("correlation_intraclasse([[1 kg, 2 kg], [3 kg, 4]])", &["juge 2", "unité"]);
    contient("correlation_intraclasse([[1, 2], [3, 4]], {\"modele\": \"mixte\"})", &["\"accord\"", "\"coherence\"", "\"un_facteur\""]);
}

/// Huit personnes, quatre questions notées de 1 à 5 (données inventées).
const REPONSES: &str = "quet q <- [[4, 5, 3, 4], [2, 3, 2, 3], [5, 5, 4, 4], [3, 2, 3, 1], [4, 4, 5, 5], [1, 2, 2, 3], [3, 4, 3, 3], [5, 4, 5, 4]]";

#[test]
fn alpha_de_cronbach() {
    let r = valeurs(REPONSES, "alpha_cronbach(q)", &["personnes", "questions", "alpha", "intervalle", "alpha_sans", "correlations_reste", "niveau", "indefinis", "remarques"]);
    assert_eq!(r, ["8", "4", "0.885457", "[0.659964, 0.974272]", "[0.825427, 0.843902, 0.852327, 0.883969]", "[0.822785, 0.775791, 0.752764, 0.663808]", "95 %", "[]", "[]"]);
    // Alpha est la corrélation intraclasse de la moyenne, en cohérence.
    assert_eq!(valeurs(NOTES, "alpha_cronbach(x)", &["alpha", "intervalle"]), ["0.909316", "[0.675675, 0.985892]"]);
    // Une question par nom.
    let q = "quet q <- {\"sommeil\": [4, 2, 5, 3], \"appétit\": [5, 3, 4, 2]}";
    assert_eq!(valeurs(q, "alpha_cronbach(q)", &["personnes", "questions", "alpha", "alpha_sans", "correlations_reste"]), ["4", "2", "0.75", "nul", "[0.6, 0.6]"]);
}

#[test]
fn alpha_limites() {
    // Une question posée à l'envers.
    let r = valeurs("", "alpha_cronbach([[4, 5, 1], [2, 3, 4], [5, 5, 1], [3, 2, 4]])", &["alpha", "remarques"]);
    assert!(r[0].starts_with('-') && r[1].contains("question 3") && r[1].contains("sens inverse"), "{r:?}");
    let r = valeurs("", "alpha_cronbach([[1, 3], [2, 2], [3, 1]])", &["alpha", "intervalle", "indefinis"]);
    assert_eq!(r[..2], ["nul", "nul"]);
    assert!(r[2].contains("même total"), "{}", r[2]);
    let r = valeurs("", "alpha_cronbach([[1, 1], [2, 2], [3, 3]])", &["alpha", "intervalle"]);
    assert_eq!(r, ["1.0", "nul"]);
    // Une question à laquelle tous répondent pareil.
    let r = valeurs("", "alpha_cronbach([[1, 2, 3], [2, 2, 5], [3, 2, 4]])", &["correlations_reste", "indefinis"]);
    assert!(r[0].contains("nul") && r[1].contains("question 2"), "{r:?}");
    contient("alpha_cronbach([[1, 2]])", &["au moins 2 personnes"]);
    contient("alpha_cronbach([[1], [2]])", &["au moins 2 questions"]);
    contient("alpha_cronbach([[1, 2], [3, nul]])", &["question 2", "valeur 2"]);
    assert_eq!(une("alpha_cronbach([[1, 2], [2, 3], [4, 4]], {\"niveau\": 0.9})[\"niveau\"]"), "90 %");
}
