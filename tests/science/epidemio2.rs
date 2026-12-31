//! Médecine, lot 15 : populations types, prévalence corrigée, années de vie
//! perdues, biais de publication. Exemples publiés, puis valeurs recalculées
//! avec R (metafor) et SciPy.

use super::{erreur, lignes, une};

fn valeurs(prepare: &str, appel: &str, champs: &[&str]) -> Vec<String> {
    let lus: Vec<String> = champs.iter().map(|c| format!("dist r{c}")).collect();
    lignes(&format!("{prepare}\nquet r <- {appel}\n{}", lus.join("\n")))
}

fn contient(src: &str, attendus: &[&str]) {
    let e = erreur(&format!("dist {src}"));
    for a in attendus {
        assert!(e.contains(a), "{src} : « {a} » absent de\n{e}");
    }
}

// ─── Populations types ───────────────────────────────────────────────────

#[test]
fn populations_types_publiees() {
    // OMS, septembre 2026, tableau 1 (en %, ici pour 100 000).
    assert_eq!(valeurs("", "population_type(\"oms_2026\")", &["[\"nom\"]", "[\"ages\"]", "[\"poids\"]"]), [
        "OMS, 2026",
        "[0 a, 5 a, 10 a, 15 a, 20 a, 25 a, 30 a, 35 a, 40 a, 45 a, 50 a, 55 a, 60 a, 65 a, 70 a, 75 a, 80 a, 85 a]",
        "[7210, 7130, 7110, 7120, 7150, 7080, 6890, 6660, 6350, 6040, 5750, 5410, 4970, 4430, 3770, 2980, 2080, 1890]"]);
    // Ahmad et al., 2001 : jusqu'à 100 ans et plus (0,005 %).
    assert_eq!(valeurs("", "population_type(\"oms_2001\")", &["[\"poids\"]", "[\"ages\"][21]"]), [
        "[8860, 8690, 8600, 8470, 8220, 7930, 7610, 7150, 6590, 6040, 5370, 4550, 3720, 2960, 2210, 1520, 910, 440, 150, 40, 5]", "100 a"]);
    // Eurostat, 2013 : la première année à part ; la somme vaut 100 000.
    assert_eq!(valeurs("", "population_type(\"europe_2013\")", &["[\"poids\"]", "[\"ages\"][2]"]), [
        "[1000, 4000, 5500, 5500, 5500, 6000, 6000, 6500, 7000, 7000, 7000, 7000, 6500, 6000, 5500, 5000, 4000, 2500, 1500, 800, 200]", "1 a"]);
    assert_eq!(valeurs("", "population_type(\"Europe 1976\")", &["[\"poids\"]"]), [
        "[1600, 6400, 7000, 7000, 7000, 7000, 7000, 7000, 7000, 7000, 7000, 7000, 6000, 5000, 4000, 3000, 2000, 1000, 1000]"]);
    assert_eq!(valeurs("", "population_type(\"segi\")", &["[\"poids\"]"]), [
        "[12000, 10000, 9000, 9000, 8000, 8000, 6000, 6000, 6000, 6000, 5000, 4000, 4000, 3000, 2000, 1000, 500, 500]"]);
}

#[test]
fn population_type_regroupee() {
    assert_eq!(une("population_type(\"oms_2026\", [0, 15, 45, 65])[\"poids\"]"), "[21450, 41250, 22170, 15150]");
    // Âges en durées, tranche ouverte à 75 ans, et une fin.
    assert_eq!(valeurs("", "population_type(\"europe_2013\", [0 a, 1 a, 1826.25 j, 75 a])", &["[\"poids\"]", "[\"ages\"]"]), ["[1000, 4000, 86000, 9000]", "[0 a, 1 a, 5 a, 75 a]"]);
    assert_eq!(une("population_type(\"oms_2001\", [30, 50], {\"fin\": 70})[\"poids\"]"), "[27390, 16600]");
    // Standardiser sur les tranches de l'étude.
    let r = valeurs("quet p <- population_type(\"oms_2026\", [0, 45, 65])", "standardisation_directe({\"cas\": [12, 45, 160], \"personnes_temps\": [50000 an, 20000 an, 8000 an], \"population_type\": p[\"poids\"]})", &["[\"taux\"]"]);
    // (62700 × 12/50000 + 22170 × 45/20000 + 15150 × 160/8000) / 100020
    assert_eq!(r, ["0.003679 a⁻¹"]);
}

#[test]
fn population_type_refusee() {
    contient("population_type(\"oms\")", &["population type", "« oms »", "oms_2026", "europe_2013", "segi"]);
    contient("population_type(\"oms_2026\", [0, 1, 5])", &["1 an", "pas une limite", "0, 5, 10"]);
    contient("population_type(\"oms_2026\", [0, 5, 5])", &["5 vient après 5"]);
    contient("population_type(\"oms_2026\", [0, 90])", &["90 ans", "85"]);
    contient("population_type(\"oms_2026\", [0, 65], {\"fin\": 65})", &["« fin »", "après 65"]);
    contient("population_type(\"oms_2026\", [0, 65], {\"fin\": 72})", &["72 ans", "pas une limite"]);
    contient("population_type(\"oms_2026\", [5 kg])", &["âges"]);
    contient("population_type()", &["population_type("]);
    contient("standardisation_directe({\"cas\": [1, 2], \"personnes_temps\": [9 an, 9 an], \"population_type\": \"oms_2026\"})", &["population_type(\"oms_2026\"", "[\"poids\"]"]);
}

// ─── Prévalence corrigée ─────────────────────────────────────────────────

#[test]
fn prevalence_corrigee_exemples_publies() {
    // Lang et Reiczigel (2014), exemples 1 à 4 : 0.349 à 0.372 ; 0 à 0.053 ;
    // 0.58 à 0.87 ; 0.037 à 0.195.
    let appel = |p: i32, n: i32, [vp, faux_n, vn, fp]: [i32; 4]| format!("prevalence_corrigee({p}, {n}, {{\"vp\": {vp}, \"fn\": {faux_n}, \"vn\": {vn}, \"fp\": {fp}}})");
    for ((p, n, essai), attendus) in [
        ((4060, 11284, [178, 1, 358, 1]), ["36.00 %", "[34.87 %, 37.21 %]"]),
        ((51, 2971, [32, 1, 20, 0]), ["1.770 %", "[0.000 %, 5.335 %]"]),
        ((259, 509, [84, 43, 96, 13]), ["71.86 %", "[58.49 %, 86.65 %]"]),
        ((51, 509, [23, 18, 187, 8]), ["11.38 %", "[3.661 %, 19.47 %]"]),
    ] {
        assert_eq!(valeurs("", &appel(p, n, essai), &["[\"prevalence\"]", "[\"intervalle\"]"]), attendus);
    }
}

#[test]
fn prevalence_corrigee_test_connu() {
    // Documentation du paquet R epiR, exemple 1 : 45 vaches sur 150,
    // sensibilité 96 %, spécificité 89 % : 22 %, de 14 à 32 %.
    let r = valeurs("", "prevalence_corrigee(45, 150, {\"sensibilite\": 96 %, \"specificite\": 0.89})", &["[\"prevalence\"]", "[\"intervalle\"]", "[\"apparente\"]", "[\"intervalle_apparent\"]", "[\"sensibilite\"]", "[\"specificite\"]", "[\"niveau\"]", "[\"remarques\"]"]);
    assert_eq!(r, ["22.35 %", "[14.40 %, 31.48 %]", "30.00 %", "[23.24 %, 37.76 %]", "96.00 %", "89.00 %", "95 %", "[]"]);
    // Un test parfait ne corrige rien.
    assert_eq!(une("prevalence_corrigee(45, 150, {\"sensibilite\": 1, \"specificite\": 1})[\"intervalle\"]"), une("prevalence(45, 150)[\"intervalle\"]"));
    // Moins de positifs que de faux positifs attendus : ramenée à 0, et dit.
    let r = valeurs("", "prevalence_corrigee(6, 151, {\"sensibilite\": 0.964, \"specificite\": 0.927})", &["[\"prevalence\"]", "[\"intervalle\"]", "[\"remarques\"]"]);
    assert_eq!(r[..2], ["0.000 %", "[0.000 %, 1.231 %]"]);
    assert!(r[2].contains("-3.733 %") && r[2].contains("faux positifs"), "{}", r[2]);
    let r = valeurs("", "prevalence_corrigee(98, 100, {\"sensibilite\": 0.9, \"specificite\": 0.9})", &["[\"prevalence\"]", "[\"remarques\"]"]);
    assert_eq!(r[0], "100.0 %");
    assert!(r[1].contains("sensibilité"), "{}", r[1]);
    // Tout l'intervalle hors de 0 à 1 : « de 0 à 0 % » aurait l'air précis.
    for (positifs, ou) in [(1, "sous 0"), (999, "au-dessus de 100 %")] {
        let r = valeurs("", &format!("prevalence_corrigee({positifs}, 1000, {{\"sensibilite\": 0.9, \"specificite\": 0.9}})"), &["[\"intervalle\"]", "[\"indefinis\"]"]);
        assert_eq!(r[0], "nul");
        assert!(r[1].contains(ou) && r[1].contains("contredisent"), "{}", r[1]);
    }
}

#[test]
fn prevalence_corrigee_refusee() {
    contient("prevalence_corrigee(5, 100, {\"sensibilite\": 0.5, \"specificite\": 0.5})", &["pas mieux que le hasard"]);
    contient("prevalence_corrigee(5, 100, {\"vp\": 1, \"fn\": 9, \"vn\": 5, \"fp\": 5})", &["pas mieux que le hasard"]);
    contient("prevalence_corrigee(5, 100)", &["sensibilite", "vp"]);
    contient("prevalence_corrigee(5, 100, {\"sensibilite\": 0.9})", &["« specificite » manque"]);
    contient("prevalence_corrigee(5, 100, {\"sensibilite\": 0.9, \"vp\": 3})", &["l'un ou l'autre"]);
    contient("prevalence_corrigee(5, 100, {\"vp\": 0, \"fn\": 0, \"vn\": 5, \"fp\": 5})", &["aucun malade"]);
    contient("prevalence_corrigee(500, 100, {\"sensibilite\": 0.9, \"specificite\": 0.9})", &["plus de positifs"]);
    contient("prevalence_corrigee(0, 0, {\"sensibilite\": 0.9, \"specificite\": 0.9})", &["division par zéro"]);
}

// ─── Années de vie perdues ───────────────────────────────────────────────

/// États-Unis, 2002 : tableau 3.9 du cours du CDC.
const CDC: &str = "quet ages <- [0, 5, 15, 25, 35, 45, 55, 65]
quet temps <- [n * 1000 an por cadhuna n in [19597, 41037, 40590, 39928, 44917, 40084, 26602, 35602]]
quet leucemie <- [125, 316, 472, 471, 767, 1459, 2611, 15277]
quet vih <- [12, 25, 178, 1839, 5707, 4474, 1347, 509]";

#[test]
fn annees_perdues_exemple_publie() {
    // CDC : 117 033 et 291 020 années, 0,5 et 1,2 pour 1 000 personnes.
    let r = valeurs(CDC, "annees_vie_perdues({\"ages\": ages, \"deces\": leucemie, \"personnes_temps\": temps}, {\"limite\": 65})", &["[\"annees\"]", "[\"deces\"]", "[\"moyenne\"]", "[\"annees_par_deces\"]", "[\"annees_tranches\"]", "[\"taux\"]", "[\"taux_standardise\"]"]);
    assert_eq!(r, ["117032.5 a", "6221", "18.81 a", "[62.5 a, 55 a, 45 a, 35 a, 25 a, 15 a, 5 a, 0 a]", "[7812.5 a, 17380 a, 21240 a, 16485 a, 19175 a, 21885 a, 13055 a, 0 a]", "0.000463027", "nul"]);
    let r = valeurs(CDC, "annees_vie_perdues({\"ages\": ages, \"deces\": vih, \"personnes_temps\": temps, \"population_type\": population_type(\"oms_2001\", ages)[\"poids\"]}, {\"limite\": 65 a})", &["[\"annees\"]", "[\"taux\"]", "[\"taux_standardise\"]"]);
    assert_eq!(r, ["291020 a", "0.00115139", "0.00102509"]);
}

#[test]
fn annees_perdues_autres_references() {
    // OMS : 30.92, 26.21, 21.62, 17.19, 13.08 et 7.28 années.
    let r = valeurs("", "annees_vie_perdues({\"ages\": [60, 65, 70, 75, 80, 85], \"deces\": [10, 20, 30, 40, 50, 60]}, {\"reference\": \"oms_2026\"})", &["[\"annees\"]", "[\"annees_par_deces\"]", "[\"moyenne\"]", "[\"taux\"]"]);
    assert_eq!(r, ["3260.4 a", "[30.92 a, 26.21 a, 21.62 a, 17.19 a, 13.08 a, 7.28 a]", "15.53 a", "nul"]);
    let r = valeurs("", "annees_vie_perdues({\"ages\": [0, 28 j, 1, 5, 10, 15, 20, 25, 30, 35, 40, 45, 50, 55, 60, 65, 70, 75, 80, 85], \"deces\": [1] * 20}, {\"reference\": \"oms_2026\"})", &["[\"annees_par_deces\"]"]);
    assert_eq!(r, ["[92.65 a, 92.21 a, 89.74 a, 85.25 a, 80.26 a, 75.27 a, 70.28 a, 65.31 a, 60.34 a, 55.38 a, 50.43 a, 45.51 a, 40.61 a, 35.74 a, 30.92 a, 26.21 a, 21.62 a, 17.19 a, 13.08 a, 7.28 a]"]);
    let r = valeurs("", "annees_vie_perdues({\"ages\": [0, 40, 80], \"deces\": [2, 10, 30]}, {\"esperances\": [60, 25 a, 6.5]})", &["[\"annees\"]"]);
    assert_eq!(r, ["565 a"]);
    // La première année, les décès arrivent tôt.
    assert_eq!(une("annees_vie_perdues({\"ages\": [0, 1, 65], \"deces\": [10, 0, 3]}, {\"limite\": 65, \"fractions\": [0.1, 0.5]})[\"annees\"]"), "649 a");
    // Personne avant la limite : aucune année, et pas de moyenne.
    let r = valeurs("", "annees_vie_perdues({\"ages\": [0, 65], \"deces\": [0, 3]}, {\"limite\": 65})", &["[\"annees\"]", "[\"moyenne\"]", "[\"indefinis\"]"]);
    assert_eq!(r[..2], ["0 a", "nul"]);
    assert!(r[2].contains("aucun décès"), "{}", r[2]);
}

#[test]
fn annees_perdues_refusees() {
    let d = "{\"ages\": [0, 40, 70], \"deces\": [2, 10, 30]}";
    contient(&format!("annees_vie_perdues({d})"), &["limite", "reference", "esperances"]);
    contient(&format!("annees_vie_perdues({d}, {{\"limite\": 65, \"reference\": \"oms_2026\"}})"), &["un seul"]);
    contient(&format!("annees_vie_perdues({d}, {{\"limite\": 65}})"), &["65 ans", "au milieu de la tranche 40 à 70"]);
    contient(&format!("annees_vie_perdues({d}, {{\"limite\": 75}})"), &["dernière tranche", "ouverte"]);
    contient(&format!("annees_vie_perdues({d}, {{\"reference\": \"oms_2026\"}})"), &["tranche 0 à 40", "92.65", "« esperances »"]);
    contient(&format!("annees_vie_perdues({d}, {{\"esperances\": [60, 25]}})"), &["3 valeurs dans « deces » et 2 dans « esperances »"]);
    contient(&format!("annees_vie_perdues({d}, {{\"esperances\": [60, 25, -1]}})"), &["« esperances »", "-1"]);
    contient(&format!("annees_vie_perdues({d}, {{\"esperances\": [60, 25, 8], \"fractions\": [0.5, 0.5]}})"), &["« fractions » ne sert qu'avec « limite »"]);
    contient("annees_vie_perdues({\"ages\": [0, 70], \"deces\": [2, 10], \"population_type\": [1, 1]}, {\"limite\": 70})", &["« population_type » ne sert qu'avec « personnes_temps »"]);
}

// ─── Biais de publication ────────────────────────────────────────────────

/// Hackshaw (1998) : 37 études sur le cancer du poumon et le tabagisme
/// passif, reprises par le paquet R metadat.
const TABAC: &str = "quet tabac <- {\"rapports\": [1.18, 1.45, 2.02, 1.20, 0.75, 2.07, 2.13, 0.80, 0.79, 2.01, 1.23, 1.20, 1.52, 1.03, 1.55, 1.03, 2.34, 1.65, 1.19, 1.52, 2.16, 1.08, 2.55, 1.62, 1.06, 0.79, 0.74, 2.27, 0.97, 1.60, 1.19, 1.66, 1.26, 1.10, 1.66, 1.16, 1.11],
\"intervalles\": [[0.90, 1.54], [1.02, 2.08], [0.48, 8.56], [0.80, 1.60], [0.43, 1.30], [0.81, 5.25], [1.19, 3.83], [0.34, 1.90], [0.25, 2.45], [1.09, 3.72], [0.81, 1.87], [0.50, 3.30], [0.87, 2.63], [0.41, 2.55], [0.90, 2.67], [0.61, 1.74], [0.81, 6.75], [1.16, 2.35], [0.82, 1.73], [0.39, 5.96], [1.08, 4.29], [0.64, 1.82], [0.74, 8.78], [0.90, 2.91], [0.74, 1.52], [0.62, 1.02], [0.32, 1.69], [0.75, 6.82], [0.78, 1.21], [0.80, 3.00], [0.66, 2.13], [0.73, 3.78], [1.04, 1.54], [0.62, 1.96], [1.12, 2.45], [0.80, 1.69], [0.67, 1.84]]}";
const ESSAIS: &str = "quet essais <- [[[5, 151], [8, 66]], [[5, 298], [17, 286]], [[12, 553], [9, 468]], [[69, 1501], [94, 1471]], [[9, 94], [11, 94]], [[313, 4346], [352, 4298]]]";

#[test]
fn biais_tests() {
    // metafor : regtest(model = "lm"), ranktest.
    let r = valeurs(TABAC, "biais_publication(tabac)", &["[\"egger\"]", "[\"begg\"]", "[\"indefinis\"]"]);
    assert_eq!(r, [
        "{biais: 0.901933, intervalle: [0.133376, 1.67049], t: 2.38241, ddl: 35, p_valeur: 0.0227642, effet_limite: 1.00505, intervalle_limite: [0.84421, 1.19653]}",
        "{tau: 0.144144, p_valeur: 0.215688, loi: \"exacte\"}",
        "[]"]);
    let r = valeurs(ESSAIS, "biais_publication(essais)", &["[\"egger\"][\"biais\"]", "[\"egger\"][\"p_valeur\"]", "[\"begg\"][\"tau\"]", "[\"begg\"][\"p_valeur\"]", "[\"remarques\"]"]);
    assert_eq!(r[..4], ["-1.2232", "0.175539", "-0.6", "0.136111"]);
    assert!(r[4].contains("moins de 10 études") && r[4].contains("rapport de cotes"), "{}", r[4]);
}

#[test]
fn biais_etudes_manquantes() {
    // metafor : trimfill, modèles « DL » et « EE ».
    let champs = ["[\"complement\"][\"manquantes\"]", "[\"complement\"][\"cote\"]", "[\"complement\"][\"effet\"]", "[\"complement\"][\"intervalle\"]", "[\"effet\"]", "[\"intervalle\"]"];
    assert_eq!(valeurs(TABAC, "biais_publication(tabac)", &champs), ["7", "gauche", "1.18996", "[1.08163, 1.30915]", "1.23849", "[1.12922, 1.35832]"]);
    assert_eq!(valeurs(TABAC, "biais_publication(tabac, {\"modele\": \"fixe\"})", &champs), ["7", "gauche", "1.16836", "[1.08783, 1.25484]", "1.20413", "[1.11924, 1.29547]"]);
    let r = valeurs(TABAC, "biais_publication(tabac)", &["[\"complement\"][\"effets\"]", "[\"complement\"][\"erreurs_types\"]"]);
    assert_eq!(r, ["[0.690046, 0.673378, 0.65441, 0.645321, 0.61405, 0.595681, 0.546625]", "[0.73498, 0.476781, 0.298197, 0.351875, 0.563159, 0.540893, 0.631027]"]);
    // De l'autre côté, rien ne manque.
    assert_eq!(valeurs(TABAC, "biais_publication(tabac, {\"cote\": \"droite\"})", &champs[..3]), ["0", "droite", "1.23849"]);
    assert_eq!(valeurs(ESSAIS, "biais_publication(essais)", &champs[..4]), ["1", "droite", "0.76477", "[0.555505, 1.05287]"]);
    // Des moyennes, avec leur unité.
    let moyennes = "{\"effets\": [-3.1 mmHg, -5.4 mmHg, -0.8 mmHg, -4.2 mmHg], \"erreurs_types\": [1.2 mmHg, 1.9 mmHg, 1.1 mmHg, 2.4 mmHg]}";
    let r = valeurs("", &format!("biais_publication({moyennes})"), &["[\"complement\"][\"effets\"]", "[\"complement\"][\"erreurs_types\"]", "[\"egger\"][\"biais\"]", "[\"egger\"][\"effet_limite\"].chiffres(6)", "[\"complement\"][\"effet\"].chiffres(6)"]);
    assert_eq!(r, ["[0.4 mmHg, 1.6 mmHg]", "[2.4 mmHg, 1.9 mmHg]", "-3.0367", "1.58043 mmHg", "-1.90914 mmHg"]);
}

#[test]
fn biais_cas_limites() {
    contient("biais_publication({\"effets\": [1, 2], \"erreurs_types\": [1, 2]})", &["au moins 3 études"]);
    contient("biais_publication({\"effets\": [1, 2, 3], \"erreurs_types\": [1, 2, 3]}, {\"cote\": \"haut\"})", &["« cote »", "\"gauche\"", "\"droite\""]);
    contient("biais_publication({\"effets\": [1, 2, 3], \"erreurs_types\": [1, 2, 3]}, {\"mesure\": \"risque_relatif\"})", &["« mesure » ne sert qu'avec des tableaux"]);
    // Des études de même taille : les deux tests n'ont pas de sens.
    let r = valeurs("", "biais_publication({\"effets\": [1, 2, 4], \"erreurs_types\": [0.5, 0.5, 0.5]})", &["[\"egger\"]", "[\"begg\"]", "[\"complement\"]", "[\"indefinis\"]"]);
    assert_eq!(r[..3], ["nul", "nul", "nul"]);
    assert!(r[3].contains("même erreur-type"), "{}", r[3]);
    // Le même effet partout : rien à expliquer.
    let r = valeurs("", "biais_publication({\"effets\": [3.3, 3.3, 3.3, 3.3], \"erreurs_types\": [0.1, 0.2, 0.3, 0.7]})", &["[\"egger\"]", "[\"complement\"][\"manquantes\"]", "[\"complement\"][\"effet\"]", "[\"indefinis\"]"]);
    assert_eq!(r[..3], ["nul", "0", "3.3"]);
    assert!(r[3].contains("Egger"), "{}", r[3]);
}
