//! Médecine, lot 11 : les figures. Les coordonnées sont relues dans l'image
//! SVG, à l'aide des graduations, puis comparées aux résultats du calcul.

use super::{erreur, lignes};

struct Image(Vec<String>);

fn attribut(l: &str, nom: &str) -> String {
    l.split(&format!(" {nom}=\"")).nth(1).and_then(|r| r.split('"').next()).unwrap_or_default().to_string()
}

fn texte(l: &str) -> &str {
    l.split_once('>').and_then(|r| r.1.split_once("</text>")).map_or("", |r| r.0)
}

fn points(l: &str) -> Vec<(f64, f64)> {
    attribut(l, "points").split_whitespace().filter_map(|p| p.split_once(',')).map(|(x, y)| (x.parse().expect("x"), y.parse().expect("y"))).collect()
}

impl Image {
    /// Écrit la figure de `appel` (sans ses options) et la relit.
    fn de(prepare: &str, appel: &str, options: &str) -> Image {
        let l = lignes(&format!("{prepare}\nquet f <- {appel}, {{\"fichier\": \"f.svg\"{options}}})\ndist f\ndist lire_fichier(f)"));
        assert_eq!(l[0], "f.svg");
        assert!(l[1].starts_with("<svg"), "{}", l[1]);
        Image(l[1..].to_vec())
    }

    fn textes(&self) -> Vec<&str> {
        self.0.iter().filter(|l| l.starts_with("<text")).map(|l| texte(l)).collect()
    }

    fn contient(&self, attendus: &[&str]) {
        let t = self.textes();
        for a in attendus {
            assert!(t.contains(a), "« {a} » absent de {t:?}");
        }
    }

    /// Conversion des pixels d'un axe en valeurs, par ses graduations.
    fn axe(&self, x: bool, log: bool) -> impl Fn(f64) -> f64 {
        let ancres = if x { ("middle", "hanging") } else { ("end", "central") };
        let g: Vec<(f64, f64)> = self.0.iter().filter(|l| l.starts_with("<text") && attribut(l, "fill") == "#666666" && (attribut(l, "text-anchor").as_str(), attribut(l, "dominant-baseline").as_str()) == ancres).filter_map(|l| {
            let v: f64 = texte(l).replace('−', "-").parse().ok()?;
            Some((attribut(l, if x { "x" } else { "y" }).parse().expect("position"), if log { v.log10() } else { v }))
        }).collect();
        let ((p0, v0), (p1, v1)) = (g[0], g[g.len() - 1]);
        assert!(p0 != p1, "une seule graduation : {g:?}");
        move |p| {
            let v = v0 + (p - p0) / (p1 - p0) * (v1 - v0);
            if log { 10f64.powf(v) } else { v }
        }
    }

    /// Lignes brisées de cette couleur, en valeurs ; `tirets` ou trait plein.
    fn lignes(&self, couleur: &str, tirets: bool) -> Vec<Vec<(f64, f64)>> {
        let (x, y) = (self.axe(true, false), self.axe(false, false));
        self.0.iter().filter(|l| l.starts_with("<polyline") && attribut(l, "stroke") == couleur && l.contains("stroke-dasharray") == tirets).map(|l| points(l).into_iter().map(|p| (x(p.0), y(p.1))).collect()).collect()
    }
}

fn proches(a: &[(f64, f64)], b: &[(f64, f64)], (ex, ey): (f64, f64)) {
    assert_eq!(a.len(), b.len(), "{a:?}\n{b:?}");
    for (p, q) in a.iter().zip(b) {
        assert!((p.0 - q.0).abs() <= ex && (p.1 - q.1).abs() <= ey, "{p:?} au lieu de {q:?} dans\n{a:?}");
    }
}

const BLEU: &str = "#257de0";
const ORANGE: &str = "#f47230";

/// Freireich et al. (1963), 21 enfants par groupe.
const REMISSIONS: &str = "quet traites <- {\"temps\": [6 sem, 6 sem, 6 sem, 6 sem, 7 sem, 9 sem, 10 sem, 10 sem, 11 sem, 13 sem, 16 sem, 17 sem, 19 sem, 20 sem, 22 sem, 23 sem, 25 sem, 32 sem, 32 sem, 34 sem, 35 sem], \"evenements\": [1, 1, 1, 0, 1, 0, 1, 0, 0, 1, 1, 0, 0, 0, 1, 1, 0, 0, 0, 0, 0]}
quet temoins <- {\"temps\": [1 sem, 1 sem, 2 sem, 2 sem, 3 sem, 4 sem, 4 sem, 5 sem, 5 sem, 8 sem, 8 sem, 8 sem, 8 sem, 11 sem, 11 sem, 12 sem, 12 sem, 15 sem, 17 sem, 22 sem, 23 sem], \"evenements\": [1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1]}";

#[test]
fn survie_en_escalier() {
    let f = Image::de(REMISSIONS, "tracer_survie(traites", "");
    // Survies publiées : 0.857, 0.807, 0.753, 0.690, 0.627, 0.538, 0.448.
    let marches = [(6.0, 85.7), (7.0, 80.7), (10.0, 75.3), (13.0, 69.0), (16.0, 62.7), (22.0, 53.8), (23.0, 44.8)];
    let mut attendus = vec![(0.0, 100.0)];
    let mut avant = 100.0;
    for (t, s) in marches {
        attendus.extend([(t, avant), (t, s)]);
        avant = s;
    }
    attendus.push((35.0, avant));
    let pleines = f.lignes(BLEU, false);
    proches(&pleines[0], &attendus, (0.05, 0.1));
    // Les suivis arrêtés, une marque par durée, sur la courbe.
    let marques: Vec<(f64, f64)> = pleines[1..].iter().map(|m| (m[0].0, (m[0].1 + m[1].1) / 2.0)).collect();
    proches(&marques, &[(6.0, 85.7), (9.0, 80.7), (10.0, 75.3), (11.0, 75.3), (17.0, 62.7), (19.0, 62.7), (20.0, 62.7), (25.0, 44.8), (32.0, 44.8), (34.0, 44.8), (35.0, 44.8)], (0.05, 0.1));
    // Bornes : celles de `kaplan_meier`, du premier événement au dernier suivi.
    let r = lignes(&format!("{REMISSIONS}\nquet c <- kaplan_meier(traites)\ndist c[\"borne_basse\"]\ndist c[\"borne_haute\"]"));
    let bornes = f.lignes(BLEU, true);
    assert_eq!(bornes.len(), 2);
    for (ligne, attendue) in bornes.iter().zip(&r) {
        let v: Vec<f64> = attendue.trim_matches(['[', ']']).split(", ").filter_map(|x| x.parse().ok()).collect();
        assert_eq!((v.len(), ligne.len()), (7, 14));
        assert!((ligne[0].0 - 6.0).abs() < 0.05 && (ligne[13].0 - 35.0).abs() < 0.05);
        for (k, borne) in v.iter().enumerate() {
            assert!((ligne[2 * k].1 - 100.0 * borne).abs() < 0.1 && (ligne[2 * k + 1].1 - 100.0 * borne).abs() < 0.1, "{ligne:?} {v:?}");
        }
    }
    f.contient(&["survie (%)", "temps (sem)", "Encore suivis"]);
}

#[test]
fn survie_de_deux_groupes() {
    let f = Image::de(REMISSIONS, "tracer_survie({\"traités\": traites, \"témoins\": temoins}", ", \"titre\": \"Rémission\"");
    let t = f.textes();
    // Sujets encore suivis à 0, 5, 10… 35 semaines.
    let rang = |nom: &str| t.iter().position(|x| *x == nom).unwrap_or_else(|| panic!("{nom} absent de {t:?}"));
    assert_eq!(t[rang("traités") + 1..][..8], ["21", "21", "15", "11", "8", "5", "4", "1"]);
    assert_eq!(t[rang("témoins") + 1..][..8], ["21", "14", "8", "4", "2", "0", "0", "0"]);
    f.contient(&["Rémission"]);
    // La seconde courbe finit à 0 ; pas de bornes sauf si on les demande.
    assert_eq!(f.lignes(ORANGE, false)[0].last().map(|p| (p.0.round(), p.1.round().abs())), Some((23.0, 0.0)));
    assert!(f.lignes(BLEU, true).is_empty());
    let avec = Image::de(REMISSIONS, "tracer_survie([traites, temoins]", ", \"intervalle\": vrai, \"encore_suivis\": faux");
    assert_eq!((avec.lignes(BLEU, true).len(), avec.lignes(ORANGE, true).len()), (2, 2));
    // Les bornes s'arrêtent quand la survie vaut 0.
    assert!(avec.lignes(ORANGE, true).iter().all(|l| (l[l.len() - 1].0 - 23.0).abs() < 0.05));
    avec.contient(&["groupe 1", "groupe 2"]);
    assert!(!avec.textes().contains(&"Encore suivis"));
    // Événements cumulés : la même courbe, à l'envers.
    let monte = Image::de(REMISSIONS, "tracer_survie(traites", ", \"cumul\": vrai, \"xmax\": 0.5 an");
    let l = &monte.lignes(BLEU, false)[0];
    assert!((l[0].1).abs() < 0.1 && (l[2].1 - 14.3).abs() < 0.1, "{l:?}");
    // Un demi-an fait 26 semaines : la courbe s'arrête au bord.
    assert!((l[l.len() - 1].0 - 26.1).abs() < 0.2, "{l:?}");
    monte.contient(&["événements cumulés (%)"]);
}

#[test]
fn courbe_roc_dessinee() {
    let f = Image::de("", "tracer_roc({\"malades\": [7, 9, 4, 6], \"non_malades\": [2, 5, 3, 6]}", "");
    // Les points de `courbe_roc` (voir `BIOSTATISTIQUE.md`).
    let attendus = [(0.0, 0.0), (0.0, 0.25), (0.0, 0.5), (0.25, 0.75), (0.5, 0.75), (0.5, 1.0), (0.75, 1.0), (1.0, 1.0)];
    proches(&f.lignes(BLEU, false)[0], &attendus, (0.002, 0.002));
    f.contient(&["aire 0.844 [0.548, 1]", "au hasard : aire 0.5", "sensibilité", "1 − spécificité"]);
    // B, à la main : 6 paires sur 9 ; erreur-type de DeLong √(⅓ ÷ 3) = ⅓.
    let deux = Image::de("", "tracer_roc({\"A\": {\"malades\": [7, 9], \"non_malades\": [2, 5]}, \"B\": {\"malades\": [1, 2, 6], \"non_malades\": [3, 4, 5]}}", ", \"sens\": \"bas\"");
    deux.contient(&["A : aire 0", "B : aire 0.667 [0.0133, 1]"]);
}

/// Bland et Altman (1986) : débits de pointe de 17 personnes.
const DEBITS: &str = "quet wright <- [x * 1 L/min por cadhuna x in [494, 395, 516, 434, 476, 557, 413, 442, 650, 433, 417, 656, 267, 478, 178, 423, 427]]
quet mini <- [x * 1 L/min por cadhuna x in [512, 430, 520, 428, 500, 600, 364, 380, 658, 445, 432, 626, 260, 477, 259, 350, 451]]";

#[test]
fn concordance_dessinee() {
    let f = Image::de(DEBITS, "tracer_concordance(wright, mini", "");
    let (x, y) = (f.axe(true, false), f.axe(false, false));
    let cercles: Vec<(f64, f64)> = f.0.iter().filter(|l| l.starts_with("<circle")).map(|l| (x(attribut(l, "cx").parse().expect("cx")), y(attribut(l, "cy").parse().expect("cy")))).collect();
    let paires = [(494, 512), (395, 430), (516, 520), (434, 428), (476, 500), (557, 600), (413, 364), (442, 380), (650, 658), (433, 445), (417, 432), (656, 626), (267, 260), (478, 477), (178, 259), (423, 350), (427, 451)];
    proches(&cercles, &paires.map(|(a, b)| (f64::from(a + b) / 2.0, f64::from(a - b))), (0.5, 0.3));
    let niveau = |l: Vec<Vec<(f64, f64)>>| l.iter().map(|p| p[0].1).collect::<Vec<_>>();
    // Biais, puis limites.
    assert!((niveau(f.lignes(BLEU, false))[0] + 2.118).abs() < 0.3);
    let limites = niveau(f.lignes(ORANGE, true));
    assert!((limites[0] + 78.1).abs() < 0.3 && (limites[1] - 73.86).abs() < 0.3, "{limites:?}");
    f.contient(&["biais −2.12", "limite basse −78.1", "limite haute 73.9", "moyenne des deux méthodes (L/min)", "première − seconde (L/min)"]);
    // Trois bandes : les intervalles, qu'on peut retirer.
    let bandes = |f: &Image| f.0.iter().filter(|l| l.starts_with("<rect") && l.contains("fill=\"rgba(") && !l.contains("rgba(255,255,255")).count();
    assert_eq!(bandes(&f), 3);
    assert_eq!(bandes(&Image::de(DEBITS, "tracer_concordance(wright, mini", ", \"intervalles\": faux")), 0);
    // Un écart constant : pas d'intervalle, un seul niveau.
    let constant = Image::de("", "tracer_concordance([1, 2, 3], [2, 3, 4]", "");
    assert_eq!(bandes(&constant), 0);
    constant.contient(&["biais −1"]);
    assert!(!constant.textes().iter().any(|t| t.starts_with("limite")));
}

/// Les six essais de DerSimonian et Kacker (2007).
const ESSAIS: &str = "quet essais <- {\"A\": [[5, 151], [8, 66]], \"B\": [[5, 298], [17, 286]], \"C\": [[12, 553], [9, 468]], \"D\": [[69, 1501], [94, 1471]], \"E\": [[9, 94], [11, 94]], \"F\": [[313, 4346], [352, 4298]]}";

#[test]
fn foret_dessinee() {
    let f = Image::de(ESSAIS, "tracer_foret(essais", "");
    let x = f.axe(true, true);
    let carres: Vec<(f64, f64)> = f.0.iter().filter(|l| l.starts_with("<rect") && attribut(l, "fill") == BLEU).map(|l| {
        let (gauche, cote): (f64, f64) = (attribut(l, "x").parse().expect("x"), attribut(l, "width").parse().expect("width"));
        (x(gauche + cote / 2.0), cote)
    }).collect();
    let poids = [5.918, 7.420, 9.398, 29.48, 8.554, 39.23];
    // Rapports de cotes des six tableaux ; aire du carré ∝ poids.
    for ((rapport, cote), ([a, b, c, d], p)) in carres.iter().zip([[5.0, 151.0, 8.0, 66.0], [5.0, 298.0, 17.0, 286.0], [12.0, 553.0, 9.0, 468.0], [69.0, 1501.0, 94.0, 1471.0], [9.0, 94.0, 11.0, 94.0], [313.0, 4346.0, 352.0, 4298.0]].into_iter().zip(poids)) {
        let attendu: f64 = a * d / (b * c);
        assert!((rapport / attendu - 1.0).abs() < 0.01, "{rapport} au lieu de {attendu}");
        assert!((cote * cote / (18.0 * 18.0) - p / 39.23).abs() < 0.01, "{cote} pour {p} %");
    }
    assert_eq!(carres.len(), 6);
    let losange: Vec<f64> = f.0.iter().filter(|l| l.starts_with("<polygon")).flat_map(|l| points(l)).map(|p| x(p.0)).collect();
    for (v, attendu) in losange.iter().zip([0.534811, 0.723253, 0.978091, 0.723253]) {
        assert!((v / attendu - 1.0).abs() < 0.01, "{losange:?}");
    }
    assert_eq!(losange.len(), 4);
    f.contient(&["A", "F", "effet moyen", "une étude de plus", "0.723 [0.535, 0.978]", "[0.334, 1.57]", "rapport de cotes [95 %], poids", "rapport de cotes (échelle logarithmique)", "0.879 [0.751, 1.03], 39.2 %"]);
    // Effet fixe, différence de risques : échelle ordinaire, sans prédiction.
    let fixe = Image::de(ESSAIS, "tracer_foret(essais", ", \"modele\": \"fixe\", \"mesure\": \"difference_risques\"");
    fixe.contient(&["effet fixe", "différence de risques (%)"]);
    assert!(!fixe.textes().contains(&"une étude de plus"));
    let kg = Image::de("", "tracer_foret({\"effets\": [2 kg, 3 kg, 1 kg], \"erreurs_types\": [500 g, 800 g, 1 kg], \"noms\": [\"Lyon\", \"Lille\", \"Metz\"]}", ", \"xmin\": -1000 g");
    kg.contient(&["Lyon", "effet (kg)", "effet [95 %], poids"]);
    let deux = Image::de("", "tracer_foret({\"rapports\": [0.8, 1.3], \"erreurs_types\": [0.2, 0.3]}", "");
    deux.contient(&["étude 1", "rapport (échelle logarithmique)"]);
    assert!(!deux.textes().contains(&"une étude de plus"), "deux études : pas de prédiction");
}

#[test]
fn figures_refusees() {
    let contient = |src: &str, attendus: &[&str]| {
        let e = erreur(&format!("dist {src}"));
        for a in attendus {
            assert!(e.contains(a), "{src} : « {a} » absent de\n{e}");
        }
    };
    let o = "{\"fichier\": \"f.svg\"";
    contient("tracer_survie({\"temps\": [1, 2], \"evenements\": [1, 0]}, {\"fichie\": \"f.svg\"})", &["option « fichie » inconnue", "fichier"]);
    contient(&format!("tracer_survie({{\"temps\": [1, 2], \"evenements\": [1, 0]}}, {o}, \"cumul\": 3}})"), &["vrai ou faux attendu"]);
    contient(&format!("tracer_survie({{\"A\": {{\"temps\": [1, -2], \"evenements\": [1, 0]}}}}, {o}}})"), &["groupe « A »", "négatif"]);
    contient(&format!("tracer_survie({{}}, {o}}})"), &["aucun groupe"]);
    contient(&format!("tracer_survie({{\"temps\": [1 sem, 2 sem], \"evenements\": [1, 0]}}, {o}, \"xmax\": 3 kg}})"), &["xmax"]);
    contient("tracer_survie({\"temps\": [1, 2], \"evenements\": [1, 0]}, 3)", &["options nommées attendues"]);
    contient(&format!("tracer_roc({{\"A\": {{\"malades\": [1], \"non_malades\": []}}}}, {o}}})"), &["groupe « A »", "liste vide"]);
    contient(&format!("tracer_concordance([1, 2], [1], {o}}})"), &["il en faut une de chaque par sujet"]);
    contient(&format!("tracer_foret({{\"A\": [[5, 10], [0, 12]], \"B\": [[5, 10], [3, 12]]}}, {o}}})"), &["case à zéro"]);
    contient(&format!("tracer_foret({{\"effets\": [1, 2], \"erreurs_types\": [1, 1]}}, {o}, \"modele\": \"fixe\", \"prediction\": vrai}})"), &["effet fixe"]);
    contient(&format!("tracer_foret({{\"rapports\": [1, 2], \"erreurs_types\": [900, 1]}}, {o}}})"), &["trop grande ou trop petite pour être dessinée"]);
    contient("tracer_foret({\"effets\": [1, 2], \"erreurs_types\": [1, 1]}, {\"fichier\": \"f.pdf\"})", &[".png ou .svg"]);
}

#[test]
fn entonnoir_dessine() {
    let f = Image::de(ESSAIS, "tracer_entonnoir(essais", ", \"complement\": vrai");
    let (x, y) = (f.axe(true, true), f.axe(false, false));
    let ronds: Vec<(String, f64, f64)> = f.0.iter().filter(|l| l.starts_with("<circle") && l.contains("stroke=")).map(|l| (attribut(l, "fill"), x(attribut(l, "cx").parse().expect("cx")), y(attribut(l, "cy").parse().expect("cy")))).collect();
    // Rapports de cotes et erreurs-types des six tableaux, puis l'étude
    // ajoutée par metafor.
    let mut attendus: Vec<(&str, f64, f64)> = [[5.0f64, 151.0, 8.0, 66.0], [5.0, 298.0, 17.0, 286.0], [12.0, 553.0, 9.0, 468.0], [69.0, 1501.0, 94.0, 1471.0], [9.0, 94.0, 11.0, 94.0], [313.0, 4346.0, 352.0, 4298.0]].into_iter().map(|[a, b, c, d]| (BLEU, a * d / (b * c), (1.0 / a + 1.0 / b + 1.0 / c + 1.0 / d).sqrt())).collect();
    attendus.push((ORANGE, 2.26342, 0.588875));
    assert_eq!(ronds.len(), 7, "{ronds:?}");
    for (r, a) in ronds.iter().zip(&attendus) {
        assert!(r.0 == a.0 && (r.1 / a.1 - 1.0).abs() < 0.01 && (r.2 - a.2).abs() < 0.002, "{r:?} au lieu de {a:?}");
    }
    // La plus grande étude (la sixième) est en haut.
    let haut = |l: &String| attribut(l, "cy").parse::<f64>().expect("cy");
    let ys: Vec<f64> = f.0.iter().filter(|l| l.starts_with("<circle") && l.contains("stroke=")).map(haut).collect();
    assert!(ys.iter().all(|y| *y >= ys[5]), "{ys:?}");
    // Le triangle : l'effet moyen ± 1.96 erreur-type.
    let triangle: Vec<(f64, f64)> = f.0.iter().filter(|l| l.starts_with("<polyline") && attribut(l, "stroke") == "#8c8c8c" && l.contains("stroke-dasharray")).map(|l| points(l)).find(|p| p.len() == 3).expect("triangle").into_iter().map(|p| (x(p.0), y(p.1))).collect();
    assert!((triangle[1].0 / 0.723253 - 1.0).abs() < 0.01 && triangle[1].1.abs() < 0.002, "{triangle:?}");
    for (coin, signe) in [(triangle[0], -1.0), (triangle[2], 1.0)] {
        assert!((coin.0 / (0.723253 * (signe * 1.959964 * coin.1).exp()) - 1.0).abs() < 0.01 && coin.1 > 0.58, "{triangle:?}");
    }
    f.contient(&["études", "ajoutées par symétrie", "95 % des études, sans biais", "rapport de cotes (échelle logarithmique)", "erreur-type du logarithme"]);
    // Avec une unité, sans complément, et les bornes de l'axe vertical.
    let kg = Image::de("", "tracer_entonnoir({\"effets\": [2 kg, 3 kg, 1 kg], \"erreurs_types\": [500 g, 800 g, 1 kg]}", ", \"ymin\": 0, \"ymax\": 2000 g");
    kg.contient(&["effet (kg)", "erreur-type (kg)", "0", "2.0"]);
    assert!(!kg.textes().contains(&"ajoutées par symétrie"));
    let e = erreur("dist tracer_entonnoir({\"effets\": [2, 3, 1], \"erreurs_types\": [1, 1, 1]}, {\"fichier\": \"f.svg\", \"complement\": vrai})");
    assert!(e.contains("pas de complément") && e.contains("même taille"), "{e}");
}
