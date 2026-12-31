//! Médecine, lot 18 : génétique des familles et des populations. Exemples
//! publiés (cours de NYU, du MIT, de Wisconsin, de Brown et de l'Utah), puis
//! valeurs calculées à part, avec d'autres méthodes que celles de Fari.
//! Jamais le risque d'une personne.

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

fn dit(src: &str, attendus: &[&str]) {
    let lu = une(src);
    for a in attendus {
        assert!(lu.contains(a), "{src} : « {a} » absent de\n{lu}");
    }
}

fn famille(recombinants: u32, non: u32, phase: &str) -> String {
    format!("{{\"recombinants\": {recombinants}, \"non_recombinants\": {non}, \"phase\": \"{phase}\"}}")
}

// ─── LOD ─────────────────────────────────────────────────────────────────

#[test]
fn lod_exemples_publies() {
    // NYU, « Statistics for Human Genetics », ch. 17 : 1 recombinant sur 6,
    // au mieux 0.632 sur une grille de 0.01, et 0.3318 sans la phase.
    assert_eq!(valeurs("", "score_lod({\"recombinants\": 1, \"non_recombinants\": 5})", &["taux", "lod", "meioses"]), ["16.67 %", "0.632122", "6"]);
    assert_eq!(valeurs("", &format!("score_lod({})", famille(1, 5, "inconnue")), &["taux", "lod"]), ["16.78 %", "0.331798"]);
    // MIT, HST.161, leçon 3 : 6 enfants sur 7 ; 0.67 à 5 %, 0.83 à 10 %.
    assert_eq!(une("score_lod({\"recombinants\": 1, \"non_recombinants\": 6}, {\"taux\": 5 %})[\"lod_au_taux\"]"), "0.672522");
    assert_eq!(une("score_lod({\"recombinants\": 1, \"non_recombinants\": 6}, {\"taux\": 0.1})[\"lod_au_taux\"]"), "0.832665");
    // Même leçon : 7 enfants sur 7, 2.1.
    assert_eq!(valeurs("", "score_lod({\"recombinants\": 0, \"non_recombinants\": 7})", &["taux", "lod"]), ["0.000 %", "2.10721"]);
}

/// Broman, Churchill, Yandell et Zeng, université du Wisconsin, 2003, p. 19 :
/// intervalles à une unité de LOD, lus sur une grille de 0.01 : le premier et
/// le dernier centième compris dans l'intervalle. Pour 6 sur 30, le cours
/// écrit 0.37 ; mais à 0.38, le LOD n'est qu'à 0.984 du sommet.
#[test]
fn lod_intervalles_publies() {
    for (n, k, bas, haut) in [(30, 3, 0.03, 0.25), (100, 10, 0.05, 0.17), (30, 6, 0.08, 0.38), (100, 20, 0.13, 0.29), (30, 12, 0.23, 0.50), (100, 40, 0.30, 0.50)] {
        let lu = lignes(&format!("quet i <- score_lod({{\"recombinants\": {k}, \"non_recombinants\": {}}})[\"intervalle\"]\ndist i[1] / 1 %\ndist i[2] / 1 %", n - k));
        let x: Vec<f64> = lu.iter().map(|x| x.parse().unwrap_or_else(|_| panic!("{lu:?}"))).collect();
        assert_eq!([x[0].ceil() / 100.0, x[1].floor() / 100.0], [bas, haut], "{k} sur {n} : {lu:?}");
    }
}

#[test]
fn lod_familles_ajoutees() {
    let trois = format!("[{}, {}, {}]", famille(1, 9, "connue"), famille(0, 6, "inconnue"), famille(2, 10, "connue"));
    // Balayage de 500 000 taux hors de Fari.
    assert_eq!(valeurs("", &format!("score_lod({trois}, {{\"taux\": 10 %}})"), &["taux", "lod", "intervalle", "meioses", "lod_familles", "lod_au_taux"]), ["10.71 %", "3.98725", "[2.360 %, 27.19 %]", "28", "[1.5973, 1.20984, 1.18011]", "3.98387"]);
    // La phase ne change pas l'ordre des deux comptes quand elle est inconnue.
    assert_eq!(une(&format!("score_lod({})[\"lod\"]", famille(5, 1, "inconnue"))), "0.331798");
}

#[test]
fn lod_cas_limites() {
    // Dix enfants, aucune recombinaison : borne haute 1 − 10^(−1/10).
    assert_eq!(valeurs("", "score_lod({\"recombinants\": 0, \"non_recombinants\": 10})", &["taux", "lod", "intervalle"]), ["0.000 %", "3.0103", "[0.000 %, 20.57 %]"]);
    // Plus de recombinants que de non-recombinants : arrêt à 50 %, et dit.
    let r = "score_lod({\"recombinants\": 6, \"non_recombinants\": 4})";
    assert_eq!(valeurs("", r, &["taux", "lod"]), ["50.00 %", "0.0"]);
    dit(&format!("{r}[\"remarques\"]"), &["60.00 %", "50 %"]);
    // Une recombinaison vue : un taux de 0 est impossible.
    let r = "score_lod({\"recombinants\": 1, \"non_recombinants\": 5}, {\"taux\": 0})";
    assert_eq!(une(&format!("{r}[\"lod_au_taux\"]")), "nul");
    dit(&format!("{r}[\"indefinis\"]"), &["lod_au_taux", "recombinaison"]);
    // Un seul enfant sans la phase : tous les taux se valent.
    let r = format!("score_lod({})", famille(0, 1, "inconnue"));
    assert_eq!(valeurs("", &r, &["taux", "lod", "intervalle"]), ["nul", "0.0", "nul"]);
    dit(&format!("{r}[\"indefinis\"]"), &["taux", "phase"]);
    // Grands nombres : pas de débordement.
    assert_eq!(valeurs("", &format!("score_lod({})", famille(1000, 9000, "inconnue")), &["taux", "lod"]), ["10.00 %", "1598.18"]);
}

#[test]
fn lod_refuse() {
    contient("score_lod()", &["score_lod({"]);
    contient("score_lod({\"recombinants\": 1})", &["non_recombinants"]);
    contient("score_lod({\"recombinants\": 1.5, \"non_recombinants\": 5})", &["recombinants", "entier"]);
    contient("score_lod({\"recombinants\": 0, \"non_recombinants\": 0})", &["aucun"]);
    contient("score_lod([{\"recombinants\": 1, \"non_recombinants\": 5}, 3])", &["famille 2"]);
    contient("score_lod({\"recombinants\": 1, \"non_recombinants\": 5, \"phase\": \"peut-être\"})", &["phase", "connue"]);
    contient("score_lod({\"recombinants\": 1, \"non_recombinants\": 5}, {\"taux\": 0.6})", &["taux", "50 %"]);
    contient("score_lod({\"recombinants\": 1, \"non_recombinants\": 5}, {\"taux\": 10})", &["10 %"]);
}

// ─── Distance génétique ──────────────────────────────────────────────────

#[test]
fn distance_de_haldane_et_de_kosambi() {
    assert_eq!(une("distance_genetique(10 %)"), "{centimorgans: {haldane: 11.1572, kosambi: 10.1366}, taux: {haldane: 10.00 %, kosambi: 10.00 %}, indefinis: []}");
    assert_eq!(une("distance_genetique({\"centimorgans\": 50})[\"taux\"]"), "{haldane: 31.61 %, kosambi: 38.08 %}");
    // Wageningen : 0.07 et 0.10 donnent 0.156 sans interférence, et non 0.17.
    assert_eq!(valeurs("", "distance_genetique([0.07, 0.10])", &["centimorgans", "taux"]), ["{haldane: 18.6983, kosambi: 17.1829}", "{haldane: 15.60 %, kosambi: 16.54 %}"]);
    assert_eq!(une("distance_genetique({\"taux\": [7 %, 10 %]})[\"taux\"][\"haldane\"]"), "15.60 %");
    assert_eq!(une("distance_genetique({\"centimorgans\": [20, 30]})[\"taux\"][\"haldane\"]"), "31.61 %");
    // d(11.157)/dr = 100/(1 − 2r) = 125 cM : 1 % d'incertitude fait 1.25 cM.
    assert_eq!(une("distance_genetique(10 +/- 1 %)[\"centimorgans\"][\"haldane\"]"), "11.2 ± 1.2");
}

#[test]
fn distance_cas_limites_et_refus() {
    let r = "distance_genetique(50 %)";
    assert_eq!(valeurs("", r, &["centimorgans", "taux"]), ["{haldane: nul, kosambi: nul}", "{haldane: 50.00 %, kosambi: 50.00 %}"]);
    dit(&format!("{r}[\"indefinis\"]"), &["50 %", "limite"]);
    assert_eq!(une("distance_genetique(0)[\"centimorgans\"]"), "{haldane: 0.0, kosambi: 0.0}");
    contient("distance_genetique(0.6)", &["50 %"]);
    contient("distance_genetique(10)", &["10 %", "centimorgans"]);
    // « cM » est la centimolaire : le dire au lieu de se tromper.
    contient("distance_genetique(10 cM)", &["centimolaire", "{\"centimorgans\": 10}"]);
    contient("distance_genetique({\"centimorgans\": 10 cM})", &["centimorgans", "sans unité"]);
    contient("distance_genetique({\"centimorgans\": 10, \"taux\": 0.1})", &["l'un ou l'autre"]);
    contient("distance_genetique({\"centimorgans\": -3})", &["centimorgans"]);
    contient("distance_genetique([])", &["vide"]);
    contient("distance_genetique()", &["distance_genetique("]);
}

// ─── Déséquilibre de liaison ─────────────────────────────────────────────

#[test]
fn desequilibre_exemples_publies() {
    // Brown, CSCI 2840, 2021 : D = 0.0061, r² = 0.001659, khi-deux 0.81, p 0.37.
    assert_eq!(valeurs("", "desequilibre_liaison([[277, 37], [159, 16]])", &["phase", "chromosomes", "alleles", "d", "d_prime", "r2", "khi2", "p_valeur"]), ["connue", "489", "{A: 64.21 %, B: 89.16 %}", "-0.00606806", "0.156442", "0.00165808", "0.8108", "0.367884"]);
    // Vermont, STAT 295, 2014 : khi-deux 5.06 (deux sites chez des drosophiles).
    let r = "desequilibre_liaison([[5, 6], [6, 0]])";
    assert_eq!(valeurs("", r, &["d", "d_prime", "r2", "khi2", "p_valeur"]), ["-0.124567", "1.0", "0.297521", "5.05785", "0.0245146"]);
    dit(&format!("{r}[\"remarques\"]"), &["test_fisher"]);
    assert_eq!(une("test_fisher([[5, 6], [6, 0]])[\"p_valeur\"]"), "0.042744");
}

#[test]
fn desequilibre_haplotypes() {
    assert_eq!(valeurs("", "desequilibre_liaison([[40, 10], [10, 40]])", &["haplotypes", "d", "d_prime", "r2", "remarques"]), ["{AB: 40.00 %, Ab: 10.00 %, aB: 10.00 %, ab: 40.00 %}", "0.15", "0.6", "0.36", "[]"]);
    // D′ de 1 sans que r² vaille 1 : les deux allèles n'ont pas la même fréquence.
    assert_eq!(valeurs("", "desequilibre_liaison([[30, 20], [0, 50]])", &["d_prime", "r2"]), ["1.0", "0.428571"]);
    assert_eq!(valeurs("", "desequilibre_liaison([[11, 0], [0, 6]])", &["d_prime", "r2"]), ["1.0", "1.0"]);
    // Aucun lien : pas de bruit d'arrondi.
    assert_eq!(valeurs("", "desequilibre_liaison([[12, 28], [18, 42]])", &["d", "d_prime", "r2", "khi2", "p_valeur"]), ["0.0", "0.0", "0.0", "0.0", "1.0"]);
}

/// Maximum de vraisemblance cherché hors de Fari par balayage, sans EM.
#[test]
fn desequilibre_genotypes_sans_la_phase() {
    assert_eq!(valeurs("", "desequilibre_liaison([[10, 8, 2], [12, 30, 8], [3, 9, 18]])", &["phase", "chromosomes", "alleles", "haplotypes", "d", "d_prime", "r2", "khi2", "p_valeur"]), ["estimée", "200", "{A: 45.00 %, B: 48.50 %}", "{AB: 33.19 %, Ab: 11.81 %, aB: 15.31 %, ab: 39.69 %}", "0.113644", "0.490375", "0.208916", "23.8691", "1.03111×10⁻⁶"]);
    assert_eq!(valeurs("", "desequilibre_liaison([[5, 5, 5], [10, 20, 10], [5, 10, 15]])", &["d", "d_prime", "r2", "khi2", "p_valeur"]), ["0.0458844", "0.199407", "0.0352568", "3.2257", "0.0724907"]);
    assert_eq!(valeurs("", "desequilibre_liaison([[20, 0, 0], [0, 40, 0], [0, 0, 20]])", &["d", "d_prime", "r2"]), ["0.25", "1.0", "1.0"]);
    // Sans double hétérozygote, rien à deviner : comme si la phase était connue.
    let connue = "desequilibre_liaison([[27, 11], [7, 15]])";
    let genotypes = "desequilibre_liaison([[10, 3, 2], [4, 0, 4], [1, 1, 5]])";
    assert_eq!(valeurs("", genotypes, &["haplotypes", "d", "r2"]), valeurs("", connue, &["haplotypes", "d", "r2"]));
}

#[test]
fn desequilibre_cas_limites() {
    let r = "desequilibre_liaison([[30, 20], [0, 0]])";
    assert_eq!(valeurs("", r, &["d", "d_prime", "r2", "khi2", "p_valeur"]), ["0.0", "nul", "nul", "nul", "nul"]);
    dit(&format!("{r}[\"indefinis\"]"), &["ne varie pas", "a"]);
    // Des doubles hétérozygotes seuls : AB/ab et Ab/aB se valent.
    let r = "desequilibre_liaison([[0, 0, 0], [0, 10, 0], [0, 0, 0]])";
    assert_eq!(valeurs("", r, &["haplotypes", "d", "d_prime", "r2"]), ["nul", "nul", "nul", "nul"]);
    dit(&format!("{r}[\"indefinis\"]"), &["hétérozygotes"]);
    contient("desequilibre_liaison([[1, 2], [3]])", &["même longueur"]);
    contient("desequilibre_liaison([[1, 2, 3], [4, 5, 6]])", &["2 × 2", "3 × 3"]);
    contient("desequilibre_liaison([[0, 0], [0, 0]])", &["aucun"]);
    contient("desequilibre_liaison([[1, -2], [3, 4]])", &["négatif"]);
    contient("desequilibre_liaison()", &["desequilibre_liaison([["]);
}

// ─── Héritabilité ────────────────────────────────────────────────────────

#[test]
fn heritabilite_des_jumeaux() {
    // Formules de Falconer : 2(r₁ − r₂), 2r₂ − r₁, 1 − r₁.
    assert_eq!(valeurs("", "heritabilite_jumeaux({\"monozygotes\": 0.9, \"dizygotes\": 0.6})", &["heritabilite", "milieu_commun", "milieu_propre", "remarques"]), ["60.00 %", "30.00 %", "10.00 %", "[]"]);
    let r = "heritabilite_jumeaux({\"monozygotes\": 0.8, \"dizygotes\": 0.5, \"paires_monozygotes\": 200, \"paires_dizygotes\": 200})";
    assert_eq!(valeurs("", r, &["heritabilite", "intervalle_heritabilite", "milieu_commun", "intervalle_milieu_commun", "niveau"]), ["60.00 %", "[36.94 %, 83.06 %]", "20.00 %", "[-1.379 %, 41.38 %]", "95 %"]);
}

#[test]
fn heritabilite_des_jumeaux_cas_limites() {
    // Des vrais jumeaux plus de deux fois plus semblables que les faux.
    let r = "heritabilite_jumeaux({\"mz\": 0.7, \"dz\": 0.3})";
    assert_eq!(valeurs("", r, &["heritabilite", "milieu_commun"]), ["80.00 %", "-10.00 %"]);
    dit(&format!("{r}[\"remarques\"]"), &["milieu_commun", "deux fois"]);
    dit("heritabilite_jumeaux({\"monozygotes\": 0.4, \"dizygotes\": 0.5})[\"remarques\"]", &["heritabilite", "-20.00 %"]);
    dit("heritabilite_jumeaux({\"monozygotes\": 0.8, \"dizygotes\": 0.2})[\"remarques\"]", &["heritabilite", "120.0 %"]);
    let r = "heritabilite_jumeaux({\"monozygotes\": 1, \"dizygotes\": 0.5, \"paires_monozygotes\": 30, \"paires_dizygotes\": 30})";
    assert_eq!(valeurs("", r, &["heritabilite", "intervalle_heritabilite"]), ["100.0 %", "nul"]);
    dit(&format!("{r}[\"indefinis\"]"), &["intervalle"]);
    dit("heritabilite_jumeaux({\"monozygotes\": 0.8, \"dizygotes\": 0.5, \"paires_monozygotes\": 20, \"paires_dizygotes\": 90})[\"remarques\"]", &["50 paires"]);
    contient("heritabilite_jumeaux({\"monozygotes\": 0.9})", &["dizygotes"]);
    contient("heritabilite_jumeaux({\"monozygotes\": 1.2, \"dizygotes\": 0.5})", &["monozygotes", "-1 à 1"]);
    contient("heritabilite_jumeaux({\"monozygotes\": 0.9, \"dizygotes\": 0.5, \"paires_monozygotes\": 20})", &["paires_dizygotes"]);
    contient("heritabilite_jumeaux({\"monozygotes\": 0.9, \"dizygotes\": 0.5, \"paires_monozygotes\": 2, \"paires_dizygotes\": 20})", &["au moins 4"]);
    contient("heritabilite_jumeaux(0.9, 0.5)", &["heritabilite_jumeaux({"]);
}

/// Tableau du cours « Biol 5221 » de l'université de l'Utah : pour trente
/// familles, un caractère entièrement transmis (des allèles comptés). Le
/// cours trouve une pente de 1.007 et une corrélation de 0.651.
const UTAH: &str = "quet m <- [7, 12, 10, 8, 10, 10, 8, 6, 9, 10, 11, 8, 9, 10, 10, 9, 9, 9, 9, 13, 8, 11, 9, 5, 8, 10, 8, 10, 7, 7]
quet p <- [9, 7, 9, 10, 8, 10, 8, 11, 11, 10, 11, 7, 8, 10, 8, 9, 9, 4, 10, 7, 9, 5, 9, 8, 9, 9, 8, 9, 12, 10]
quet e <- [6, 11, 11, 8, 9, 10, 8, 8, 11, 11, 10, 9, 7, 11, 10, 10, 10, 7, 10, 11, 10, 11, 9, 6, 10, 10, 7, 8, 9, 11]";

#[test]
fn heritabilite_des_parents_publiee() {
    assert_eq!(valeurs(UTAH, "heritabilite_parents({\"pere\": p, \"mere\": m, \"enfant\": e})", &["parents", "familles", "pente", "heritabilite", "intervalle", "r", "p_valeur"]), ["père et mère", "30", "1.00662", "100.7 %", "[55.17 %, 146.2 %]", "0.65058", "9.93076×10⁻⁵"]);
    // Un seul parent : deux fois la pente.
    assert_eq!(valeurs(UTAH, "heritabilite_parents({\"mere\": m, \"enfant\": e})", &["parents", "pente", "heritabilite", "intervalle"]), ["mère", "0.559524", "111.9 %", "[54.61 %, 169.2 %]"]);
    assert_eq!(valeurs(UTAH, "heritabilite_parents({\"pere\": p, \"enfant\": e})", &["parents", "heritabilite", "intervalle"]), ["père", "32.55 %", "[-37.82 %, 102.9 %]"]);
}

#[test]
fn heritabilite_des_parents_cas_limites() {
    // Des tailles en cm et en m : la pente n'a pas d'unité.
    assert_eq!(une("heritabilite_parents({\"père\": [170 cm, 180 cm, 175 cm, 185 cm], \"enfant\": [1.70 m, 1.74 m, 1.71 m, 1.76 m]})[\"pente\"]"), "0.42");
    // Des points alignés : pas d'intervalle à inventer.
    let r = "heritabilite_parents({\"mere\": [1, 2, 3, 4], \"enfant\": [2, 2.5, 3, 3.5]})";
    assert_eq!(valeurs("", r, &["heritabilite", "r", "intervalle"]), ["100.0 %", "1.0", "nul"]);
    dit(&format!("{r}[\"indefinis\"]"), &["intervalle", "alignés"]);
    let r = "heritabilite_parents({\"mere\": [3, 3, 3, 3], \"enfant\": [2, 2.5, 3, 3.5]})";
    assert_eq!(valeurs("", r, &["heritabilite", "pente", "r", "p_valeur"]), ["nul", "nul", "nul", "nul"]);
    dit(&format!("{r}[\"indefinis\"]"), &["ne varie"]);
    let r = "heritabilite_parents({\"mere\": [1, 2, 3, 4], \"enfant\": [5, 5, 5, 5]})";
    assert_eq!(valeurs("", r, &["heritabilite", "r"]), ["0.000 %", "nul"]);
    dit("heritabilite_parents({\"mere\": [1, 2, 3, 4], \"enfant\": [4, 3, 3.5, 1]})[\"remarques\"]", &["0 à 100 %"]);
    contient("heritabilite_parents({\"mere\": [1, 2, 3], \"enfant\": [1, 2]})", &["3", "2", "même ordre"]);
    contient("heritabilite_parents({\"mere\": [1, 2], \"enfant\": [1, 2]})", &["au moins 3"]);
    contient("heritabilite_parents({\"enfant\": [1, 2, 3]})", &["pere", "mere"]);
    contient("heritabilite_parents({\"mere\": [1, 2, 3]})", &["enfant"]);
    contient("heritabilite_parents({\"mere\": [1 cm, 2 cm, 3 cm], \"enfant\": [1 kg, 2 kg, 3 kg]})", &["mere", "longueur", "masse"]);
}

/// Un outil pour apprendre les lois de l'hérédité : les résultats, les
/// remarques et les raisons ne parlent ni de risque, ni de maladie, ni de
/// personne ; ils ne jugent rien.
#[test]
fn genetique_ni_risque_ni_diagnostic_ni_conseil() {
    let appels = [
        "score_lod([{\"recombinants\": 1, \"non_recombinants\": 25}, {\"recombinants\": 0, \"non_recombinants\": 4, \"phase\": \"inconnue\"}], {\"taux\": 0})",
        "score_lod({\"recombinants\": 6, \"non_recombinants\": 4})",
        "score_lod({\"recombinants\": 0, \"non_recombinants\": 1, \"phase\": \"inconnue\"})",
        "distance_genetique(10 %)",
        "distance_genetique(50 %)",
        "desequilibre_liaison([[40, 10], [10, 40]])",
        "desequilibre_liaison([[5, 6], [6, 0]])",
        "desequilibre_liaison([[30, 20], [0, 0]])",
        "desequilibre_liaison([[0, 0, 0], [0, 10, 0], [0, 0, 0]])",
        "heritabilite_jumeaux({\"monozygotes\": 0.7, \"dizygotes\": 0.3, \"paires_monozygotes\": 20, \"paires_dizygotes\": 20})",
        "heritabilite_jumeaux({\"monozygotes\": 1, \"dizygotes\": 0.2, \"paires_monozygotes\": 20, \"paires_dizygotes\": 20})",
        "heritabilite_parents({\"mere\": [1, 2, 3, 4], \"enfant\": [4, 3, 3.5, 1]})",
        "heritabilite_parents({\"mere\": [3, 3, 3], \"enfant\": [1, 2, 3]})",
    ];
    let tout = lignes(&appels.map(|a| format!("dist {a}")).join("\n"));
    assert_eq!(tout.len(), appels.len());
    for (appel, lu) in appels.iter().zip(&tout) {
        let lu = lu.to_lowercase();
        for mot in ["risque", "malad", "porteu", "atteint", "diagnos", "conseil", "personne", "significati", "normal", "prouv", "élevé", "faible"] {
            assert!(!lu.contains(mot), "{appel} : « {mot} » dans\n{lu}");
        }
    }
}

/// La page dit clairement ce que ces fonctions ne font pas, avant la première
/// d'entre elles.
#[test]
fn page_genetique_dit_ses_limites() {
    let racine = env!("CARGO_MANIFEST_DIR");
    let lire = |f: &str| std::fs::read_to_string(format!("{racine}/{f}")).unwrap_or_else(|_| panic!("{f} introuvable")).split_whitespace().collect::<Vec<_>>().join(" ");
    let page = lire("GENETIQUE.md");
    let debut = page.split("## Score LOD").next().unwrap_or_default();
    for attendu in ["## Ce que ces fonctions ne font pas", "apprendre les lois de l'hérédité", "Aucun risque", "ni pour une personne, ni pour un enfant à naître, ni pour une famille réelle", "Aucun diagnostic", "Aucun conseil génétique", "médecin généticien"] {
        assert!(debut.contains(attendu), "GENETIQUE.md : « {attendu} » absent avant la première fonction");
    }
    for f in ["score_lod", "distance_genetique", "desequilibre_liaison", "heritabilite_jumeaux", "heritabilite_parents"] {
        assert!(debut.contains(&format!("`{f}`")), "GENETIQUE.md : ce que `{f}` ne veut pas dire n'est pas écrit");
    }
    let exemple = lire("exemples/medecine/genetique_familles.fari");
    assert!(exemple.contains("ni risque, ni diagnostic, ni conseil génétique"), "l'exemple ne dit pas ses limites");
}
