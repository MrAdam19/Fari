//! Science : grandeurs avec unités, conversions, températures, incertitudes,
//! constantes — de bout en bout, en lançant le binaire `fari` sur de petits
//! programmes.

use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

#[path = "science/medecine.rs"]
mod medecine;
#[path = "science/modeles2.rs"]
mod modeles2;
#[path = "science/epidemio2.rs"]
mod epidemio2;
#[path = "science/figures.rs"]
mod figures;
#[path = "science/liens.rs"]
mod liens;
#[path = "science/fiabilite.rs"]
mod fiabilite;
#[path = "science/genetique.rs"]
mod genetique;
#[path = "science/imagerie.rs"]
mod imagerie;
#[path = "science/vaisseaux_muscle_oeil.rs"]
mod vaisseaux_muscle_oeil;

static COMPTEUR: AtomicU32 = AtomicU32::new(0);

/// (sortie, erreurs, succès)
fn lancer(src: &str) -> (String, String, bool) {
    let id = COMPTEUR.fetch_add(1, Ordering::SeqCst);
    let d = std::env::temp_dir().join(format!("fari_science_{}_{}", std::process::id(), id));
    std::fs::create_dir_all(&d).expect("dossier temporaire");
    let chemin = d.join("essai.fari");
    std::fs::write(&chemin, src).expect("écriture du programme");
    let sortie = Command::new(env!("CARGO_BIN_EXE_fari"))
        .arg(&chemin)
        .current_dir(&d)
        .env("FARI_SON", "silencieux")
        .env("FARI_JEU_SANS_FENETRE", "1")
        .output()
        .expect("lancement de fari");
    let _ = std::fs::remove_dir_all(&d);
    (
        String::from_utf8_lossy(&sortie.stdout).into_owned(),
        String::from_utf8_lossy(&sortie.stderr).into_owned(),
        sortie.status.success(),
    )
}

/// Lignes affichées ; échoue si le programme échoue.
fn lignes(src: &str) -> Vec<String> {
    let (out, err, ok) = lancer(src);
    assert!(ok, "le programme a échoué :\n{src}\n--- erreurs ---\n{err}\n--- sortie ---\n{out}");
    out.lines().map(str::to_string).collect()
}

/// Message d'erreur d'un programme qui doit échouer.
fn erreur(src: &str) -> String {
    let (out, err, ok) = lancer(src);
    assert!(!ok, "le programme aurait dû échouer :\n{src}\n--- sortie ---\n{out}");
    err
}

fn une(src: &str) -> String {
    lignes(&format!("dist {src}")).join(" / ")
}

#[test]
fn puissances_de_dix_extremes() {
    assert_eq!(une("1e200 m"), "1×10²⁰⁰ m");
    assert_eq!(une("1e-200 m"), "1×10⁻²⁰⁰ m");
    assert_eq!(une("(2e130 kg) + (1e130 kg)"), "3×10¹³⁰ kg");
    // Résultats arrondis à 12 chiffres, même tout près de zéro.
    assert_eq!(une("energie_cinetique(2e-300 kg, 1e-4 m/s)"), "1×10⁻³⁰⁸ J");
    assert_eq!(une("comparer_taux({\"cas_exposes\": 2000, \"temps_exposes\": 1000 an, \"cas_non_exposes\": 300, \"temps_non_exposes\": 1000 an})[\"p_valeur\"]"), "1.48854×10⁻³⁰⁷");
}

#[test]
fn ecritures_du_code() {
    assert_eq!(une("30 km/h"), "30 km/h");
    assert_eq!(une("20°C"), "20 °C");
    assert_eq!(une("-5 °C"), "-5 °C");
    assert_eq!(une("-2.5 m"), "-2.5 m");
    assert_eq!(une("5 m/s/s"), "5 m/s²");
    assert_eq!(une("10 m/s*2"), "20 m/s");
    assert_eq!(une("100 km/h/2"), "50 km/h");
    assert_eq!(une("9.81 +/- 0.02 m/s^2"), "(9.81 ± 0.02) m/s²");
    assert_eq!(une("5 N*m"), "5 N·m");
    assert_eq!(une("3 W/m·K"), "3 W/(m·K)");
    assert_eq!(une("1½ h en min"), "90 min");
    assert_eq!(une("2.5e3 m en km"), "2.5 km");
    // Rien de l'existant ne change.
    assert_eq!(une("sin(30°)"), "1/2");
    assert_eq!(une("5 in [1, 5]"), "vrai");
    assert_eq!(lignes("quet x <- 3\ndist 2x + 1"), ["7"]);
    assert_eq!(lignes("quet m <- 4\ndist m * 2"), ["8"]);
    assert_eq!(une("[1, 2, 3, 4, 5][1..5 pas 2]"), "[1, 3, 5]");
    assert_eq!(une("10 % 3"), "1");
    assert_eq!(lignes("quet a <- 10\nquet b <- 4\ndist a % b"), ["2"]);
    // Pourcentages : quand rien ne peut suivre un modulo.
    assert_eq!(une("[5 %, 20%]"), "[5 %, 20 %]");
    assert_eq!(une("reel(15 %)"), "0.15");
    assert_eq!(une("2.5 % en ‰"), "25 ‰");
    assert_eq!(une("50 kg * 10 %"), "5 kg");
    assert_eq!(une("2 * 15 %"), "30 %");
    assert_eq!(une("3 ‰ en %"), "0.3 %");
    assert_eq!(une("25 ‱ en %"), "0.25 %");
    assert_eq!(une("30′ en deg"), "0.5°");
    assert_eq!(une("(1 ″ en mas)"), "1000 mas");
    // En fin de ligne, `5 %` ne prolonge pas la ligne ; `a %` si.
    assert_eq!(lignes("quet taux <- 5 %\ndist taux\nquet a <- 7\nquet r <- a %\n    4\ndist r"), ["5 %", "3"]);
    assert_eq!(lignes("quet en <- 2\ndist en + 1"), ["3"]);
    // Conversions : `en`, interpolation, variable.
    assert_eq!(lignes("quet v <- 36 km/h\ndist v en m/s\ndist \"{v en m/s}\""), ["10 m/s", "10 m/s"]);
    assert_eq!(lignes("quet a <- 1 km\nquet b <- 500 m\ndist a + b en m"), ["1500 m"]);
    assert_eq!(une("1 km + 1 m en m > 1000 m"), "vrai");
}

#[test]
fn calculs_et_dimensions() {
    assert_eq!(une("2 kg * 9.81 m/s²"), "19.62 kg·m/s²");
    assert_eq!(une("simplifier(2 kg * 9.81 m/s²)"), "19.62 N");
    assert_eq!(une("1 km / 1 m"), "1000.0");
    assert_eq!(une("50 Hz * 2 s"), "100.0");
    assert_eq!(une("(2 m)³"), "8 m³");
    assert_eq!(une("racine(9 m²/s²)"), "3 m/s");
}

#[test]
fn messages_d_erreur() {
    let e = erreur("dist 5 m + 3 s");
    assert!(e.contains("5 m + 3 s") && e.contains("longueur") && e.contains("durée"), "{e}");
    let e = erreur("dist 5 m en s");
    assert!(e.contains("conversion impossible"), "{e}");
    let e = erreur("dist 20 °C + 10 °C");
    assert!(e.contains("20 °C + 10 K"), "{e}");
    let e = erreur("quet R <- constante(\"R\")\ndist R * 25 °C");
    assert!(e.contains("298.15 K") && e.contains("kelvins"), "{e}");
    let e = erreur("dist exp(5 m)");
    assert!(e.contains("sans unité"), "{e}");
    let e = erreur("dist entier(5 m)");
    assert!(e.contains(".valeur"), "{e}");
    let e = erreur("dist sin(5 m)");
    assert!(e.contains("angle"), "{e}");
    let e = erreur("dist constante(\"vitesse de la lumier\")");
    assert!(e.contains("inconnue"), "{e}");
    let e = erreur("dist grandeur(5, \"kmh\")");
    assert!(e.contains("kmh"), "{e}");
    let e = erreur("dist (5 m).valeurr");
    assert!(e.contains("valeur"), "{e}");
}

#[test]
fn incertitudes() {
    // Corrélations exactes.
    assert_eq!(lignes("quet x <- 10.0 ± 0.5 m\ndist x - x\ndist x / x\ndist 2 * x - x"), ["0 m", "1.0", "(10.0 ± 0.5) m"]);
    // Indépendantes : quadrature.
    assert_eq!(une("(10.0 ± 0.3 m) + (20.0 ± 0.4 m)"), "(30.0 ± 0.5) m");
    // Puissance : incertitude relative multipliée.
    assert_eq!(une("(2.00 ± 0.01 m)²"), "(4.00 ± 0.04) m²");
    // Constantes : même source à chaque appel.
    assert_eq!(une("constante(\"G\") - constante(\"G\")"), "0 m³/(kg·s²)");
    assert_eq!(une("incertitude_type_a([1 m, 2 m, 3 m])"), "(2.00 ± 0.58) m");
    assert_eq!(une("mesure(\"12.5 +/- 0.3 cm\")"), "(12.5 ± 0.3) cm");
    assert_eq!(une("mesure(5 m, 1 cm)"), "(5.00 ± 0.01) m");
    assert_eq!(une("est_mesure(5 ± 1)"), "vrai");
    assert_eq!(une("est_mesure(5 m)"), "faux");
}

#[test]
fn temperatures() {
    assert_eq!(une("0 K en °C"), "-273.15 °C");
    assert_eq!(une("-40 °C en °F"), "-40 °F");
    assert_eq!(une("98.6 °F en °C"), "37 °C");
    assert_eq!(une("(25 °C).si"), "298.15 K");
    assert_eq!(une("moyenne([20 °C, 22 °C])"), "21 °C");
    assert_eq!(une("ecart_type([20 °C, 22 °C])"), "1.41421356237 K");
    assert_eq!(une("10 K + 20 °C"), "30 °C");
}

#[test]
fn constantes_codata_2022() {
    assert_eq!(une("constante(\"h\")"), "6.62607015×10⁻³⁴ J·s");
    assert_eq!(une("constante(\"e\")"), "1.602176634×10⁻¹⁹ C");
    assert_eq!(une("constante(\"k\")"), "1.380649×10⁻²³ J/K");
    assert_eq!(une("constante(\"mp\")"), "(1.67262192595 ± 0.00000000052)×10⁻²⁷ kg");
    assert_eq!(une("constante(\"α\")"), "0.0072973525643 ± 0.0000000000011");
    // 1/α du CODATA vaut 137.035999177(21) ; tiré de la valeur arrondie de α,
    // il vaut 137.0359991776 : la neuvième décimale s'arrondit à 8.
    assert_eq!(une("1 / constante(\"alpha\")"), "137.035999178 ± 0.000000021");
    assert_eq!(une("constante(\"Vm\")"), "22.413969545 L/mol");
    assert_eq!(une("constante(\"masse de la Terre\")"), "(5.97217 ± 0.00013)×10²⁴ kg");
    assert_eq!(une("longueur(constantes())"), "47");
    // Masses par GM/G : G·M est connu sans l'incertitude de G.
    assert_eq!(une("incertitude(constante(\"G\") * constante(\"Mterre\"))"), "0 m³/s²");
    assert_eq!(une("prefixe(5.6e14 s⁻¹)"), "560 ps⁻¹");
}

#[test]
fn fonctions_et_listes() {
    assert_eq!(une("trier([3 m, 20 cm, 1 km])"), "[20 cm, 3 m, 1 km]");
    assert_eq!(une("min([3 m, 20 cm, 1 km])"), "20 cm");
    assert_eq!(une("mediane([3 m, 20 cm, 1 m])"), "1 m");
    assert_eq!(une("variance([1 m, 3 m])"), "2 m²");
    assert_eq!(une("atan2(1 m, 1 m) en deg"), "45°");
    assert_eq!(une("abs(-3 m)"), "3 m");
    assert_eq!(une("signe(-3 °C)"), "1");
    assert_eq!(une("reel(50 %)"), "0.5");
    assert_eq!(une("puissance(4 m², 0.5)"), "2 m");
    assert_eq!(une("plancher(2.7 kg)"), "2 kg");
    assert_eq!(une("unite(9.81 m/s²)"), "m/s²");
    assert_eq!(une("nature(1 V/m)"), "champ électrique");
    assert_eq!(une("est_grandeur(5 m)"), "vrai");
    assert_eq!(une("est_grandeur(5)"), "faux");
    assert_eq!(lignes("quet t0 <- timestamp()\nattendre(1.1 s)\ndist timestamp() - t0 >= 1"), ["vrai"]);
    // « N » est le newton, « J » le joule ; « Θ » la lettre de la température.
    assert_eq!(une("dimension(\"N\")"), "L·M·T⁻²");
    assert_eq!(une("dimension(\"Θ\")"), "Θ");
    assert_eq!(une("meme_dimension(\"J\", \"N·m\")"), "vrai");
    assert_eq!(une("nature(\"L\")"), "volume");
}

#[test]
fn methodes_et_attributs() {
    let l = lignes("quet g <- 9.81 ± 0.02 m/s²\ndist g.en(\"cm/s²\")\ndist g.valeur\ndist g.incertitude\ndist g.si\ndist g.dimension\ndist g.chiffres");
    assert_eq!(l, ["(981 ± 2) cm/s²", "9.81", "0.02 m/s²", "(9.81 ± 0.02) m/s²", "L·T⁻²", "nul"]);
    assert_eq!(une("(9.81 m/s²).chiffres(2).chiffres"), "2");
    assert_eq!(une("(0.000047 F).prefixe()"), "47 µF");
    assert_eq!(une("(5 m).copie()"), "5 m");
    assert_eq!(une("(5 m).texte()"), "5 m");
}

/// Chaque exemple de `SCIENCE.md` tourne, chaque `# → …` est bien ce que
/// la ligne affiche, et chaque `# → ✦ …` s'arrête sur une erreur.
#[test]
fn reference_science_md() {
    verifier_md("SCIENCE.md", 15);
}

/// Même vérification pour `CHIMIE.md`.
#[test]
fn reference_chimie_md() {
    verifier_md("CHIMIE.md", 30);
}

/// Même vérification pour `PHYSIQUE.md`.
#[test]
fn reference_physique_md() {
    verifier_md("PHYSIQUE.md", 25);
}

/// Même vérification pour `BIOLOGIE.md`.
#[test]
fn reference_biologie_md() {
    verifier_md("BIOLOGIE.md", 15);
}

fn verifier_md(fichier: &str, min_blocs: usize) {
    let doc = std::fs::read_to_string(format!("{}/{fichier}", env!("CARGO_MANIFEST_DIR"))).expect(fichier);
    let mut blocs: Vec<Vec<&str>> = Vec::new();
    let mut courant: Option<Vec<&str>> = None;
    let mut dans_texte = false;
    for l in doc.lines() {
        if let Some(langue) = l.strip_prefix("```") {
            match (&mut courant, dans_texte) {
                (Some(_), _) => blocs.push(courant.take().unwrap_or_default()),
                (None, true) => dans_texte = false,
                (None, false) if langue.is_empty() => courant = Some(Vec::new()),
                (None, false) => dans_texte = true,
            }
        } else if let Some(b) = &mut courant {
            b.push(l);
        }
    }
    assert!(blocs.len() >= min_blocs, "{fichier} : {} blocs seulement", blocs.len());
    for (k, bloc) in blocs.iter().enumerate() {
        let echoue = |l: &str| l.contains("# → ✦");
        // Les lignes qui doivent échouer : chacune à part, après le reste du bloc.
        for (i, l) in bloc.iter().enumerate().filter(|(_, l)| echoue(l)) {
            let mut prog: String = bloc[..i].iter().filter(|x| !echoue(x)).map(|x| format!("{x}\n")).collect();
            prog.push_str(l);
            erreur(&prog);
        }
        let mut prog = String::new();
        let mut attendus: Vec<(usize, String, String)> = Vec::new();
        for (i, l) in bloc.iter().enumerate().filter(|(_, l)| !echoue(l)) {
            if l.trim_start().starts_with("dist ") {
                prog.push_str(&format!("dire \"⟦{i}⟧\"\n"));
                if let Some(p) = l.find("# → ") {
                    attendus.push((i, l[..p].trim().to_string(), l[p + "# → ".len()..].to_string()));
                }
            }
            prog.push_str(l);
            prog.push('\n');
        }
        let (out, err, ok) = lancer(&prog);
        assert!(ok, "{fichier}, bloc {k} :\n{}\n{err}", bloc.join("\n"));
        let mut sorties: std::collections::HashMap<usize, Vec<&str>> = std::collections::HashMap::new();
        let mut repere = None;
        for l in out.lines() {
            if let Some(i) = l.strip_prefix('⟦').and_then(|r| r.strip_suffix('⟧')).and_then(|n| n.parse::<usize>().ok()) {
                repere = Some(i);
                sorties.entry(i).or_default();
            } else if let Some(i) = repere {
                sorties.entry(i).or_default().push(l);
            }
        }
        for (i, ligne, attendu) in attendus {
            let obtenu = sorties.get(&i).map(|v| v.join(" / ")).unwrap_or_default();
            assert_eq!(obtenu, attendu, "{fichier}, bloc {k} : « {ligne} »");
        }
    }
}

/// Chaque exemple de `exemples/science/` tourne sans erreur.
#[test]
fn exemples_de_science() {
    exemples("science");
}

/// Chaque exemple de `exemples/chimie/` tourne sans erreur.
#[test]
fn exemples_de_chimie() {
    exemples("chimie");
}

/// Chaque exemple de `exemples/physique/` tourne sans erreur.
#[test]
fn exemples_de_physique() {
    exemples("physique");
}

/// Chaque exemple de `exemples/biologie/` tourne sans erreur.
#[test]
fn exemples_de_biologie() {
    exemples("biologie");
}

fn exemples(dossier: &str) {
    let rep = format!("{}/exemples/{dossier}", env!("CARGO_MANIFEST_DIR"));
    let mut exemples: Vec<_> = std::fs::read_dir(&rep).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "fari")).collect();
    exemples.sort();
    assert!(exemples.len() >= 3, "exemples manquants : {exemples:?}");
    for f in exemples {
        let src = std::fs::read_to_string(&f).unwrap();
        let (_, err, ok) = lancer(&src);
        assert!(ok && err.is_empty(), "{} : {err}", f.display());
    }
}

/// Chimie : cas limites, erreurs, et noms déjà pris par d'autres parties
/// de Fari.
#[test]
fn chimie_de_bout_en_bout() {
    // Les noms existants gardent leur sens.
    assert_eq!(lignes("quet p <- pile()\np.empiler(3)\ndist p.longueur()"), ["1"]);
    assert_eq!(une("pile(\"Zn2+/Zn\", \"Cu2+/Cu\")[\"fem\"]"), "1.0988 V");
    assert_eq!(lignes("symboles x\ndist equation(x + 1, 3)"), ["x + 1 = 3"]);
    // Interpolation et égalités.
    assert_eq!(une("\"réaction : {equilibrer('H2 + O2 -> H2O')}\""), "réaction : 2 H₂ + O₂ → 2 H₂O");
    assert_eq!(une("espece(\"H2O\") == espece(\"eau\")"), "vrai");
    assert_eq!(une("element(\"Fe\") == element(26)"), "vrai");
    assert_eq!(une("reaction(\"2 H2 + O2 -> 2 H2O\") == 2 * reaction(\"H2 + 1/2 O2 -> H2O\")"), "vrai");
    assert_eq!(une("-reaction(\"H2 + 1/2 O2 -> H2O\")"), "H₂O → H₂ + 1/2 O₂");
    assert_eq!(une("type(espece(\"NaCl\"))"), "espèce");
    // Écritures
    assert_eq!(une("espece(\"SO4 2-\").charge"), "-2");
    assert_eq!(une("espece(\"Co\").nom"), "cobalt");
    assert_eq!(une("fiche(\"CO\")").split(" / ").next().unwrap_or(""), "CO — monoxyde de carbone");
    assert_eq!(une("equilibrer(\"2 H2 + 2 O2 -> 2 H2O\")"), "2 H₂ + O₂ → 2 H₂O");
    // Erreurs claires
    assert!(erreur("dist element(\"Fx\")").contains("élément « Fx » inconnu"));
    assert!(erreur("dist element(119)").contains("1 à 118"));
    assert!(erreur("dist espece(\"Xy2\")").contains("l'élément « Xy » n'existe pas"));
    assert!(erreur("dist espece(\"sulfat de cuivre\")").contains("sulfate de cuivre"));
    assert!(erreur("dist espece(\"chlorure de fer\")").contains("« chlorure de fer(II) » ou « chlorure de fer(III) »"));
    assert!(erreur("dist equilibrer(\"C + O2 -> CO + CO2\")").contains("plusieurs façons"));
    assert!(erreur("dist equilibrer(\"H2O -> H2 + O2 + NaCl\")").contains("ne participe pas"));
    assert!(erreur("dist avancement(\"H2 + O2 -> H2O\", {\"H2\": 1 mol})").contains("n'est pas équilibrée"));
    assert!(erreur("dist avancement(\"2 H2 + O2 -> 2 H2O\", {\"N2\": 1 mol})").contains("n'apparaît pas"));
    assert!(erreur("dist demi_vie(\"C-12\")").contains("stable"));
    assert!(erreur("dist nucleide(\"C-40\")").contains("n'existe pas"));
    assert!(erreur("dist masse_molaire(\"H2O\", {\"incertitud\": vrai})").contains("incertitude"));
    assert!(erreur("dist ph(0.1 M, \"glucose\")").contains("pKa"));
    assert!(erreur("dist dilution(0.1 M, 1 M, 100 mL)").contains("plus concentrée"));
    assert!(erreur("dist enthalpie_reaction(\"Fe3+ + e- -> Fe2+\")").contains("demi-équation"));
    assert!(erreur("dist reaction(\"H2 + O2\")").contains("flèche"));
    assert!(erreur("dist element(\"Fe\").masse_molair").contains("masse_molaire"));
    // Unités : les résultats se convertissent.
    assert_eq!(une("masse_molaire(\"H2O\") en kg/mol"), "0.018015 kg/mol");
    assert_eq!(une("quantite(1 kg, \"H2O\").chiffres(4)"), "55.51 mol");
    assert_eq!(une("demi_vie(\"Rn-222\") en h"), "91.716 h");
    assert_eq!(une("concentration(1 mmol, 10 mL)"), "0.1 mol/L");
    // Calculs avec incertitudes propagées.
    assert_eq!(une("enthalpie_reaction(\"C + O2 -> CO2\", {\"incertitude\": vrai})"), "(-393.51 ± 0.13) kJ/mol");
    // pH : pas d'approximation d'acide faible.
    assert_eq!(une("ph(1e-4 M, \"HF\")"), "4.05");
    assert_eq!(une("ph(1e-7 M, \"NaOH\")"), "7.21");
}

/// Physique : cas limites, erreurs, noms partagés avec les jeux et le
/// navigateur, animation sans écran.
#[test]
fn physique_de_bout_en_bout() {
    // Noms partagés : la géométrie des jeux garde `collision`.
    assert_eq!(une("collision([0, 0, 10], [5, 0, 10])"), "vrai");
    assert_eq!(une("collision(1 kg, 2 m/s, 1 kg, 0 m/s)"), "[0 m/s, 2 m/s]");
    // Unités vérifiées
    assert!(erreur("dist poids(70 m)").contains("masse attendue"));
    assert!(erreur("dist loi_ohm(12 V, 3 s)").contains("deux grandeurs parmi"));
    assert!(erreur("dist serie(1 Ω, 1 µF)").contains("même sorte"));
    assert!(erreur("dist projectile(20 m/s, 45°, {\"hauteur\": 2 kg})").contains("hauteur attendue"));
    assert!(erreur("dist periode_pendule(1 m, {\"amplitud\": 30°})").contains("amplitude"));
    assert!(erreur("dist chaleur(1 kg, \"eau\", 20 °C)").contains("écart de température"));
    assert!(erreur("dist facteur_lorentz(2)").contains("inférieure à celle de la lumière"));
    assert!(erreur("dist lentille(10 cm, -10 cm)").contains("infini"));
    // Circuits mal posés
    assert!(erreur("dist circuit([[\"V1\", \"a\", \"b\", 5 V], [\"R1\", \"a\", \"b\", 1 Ω]])").contains("masse"));
    assert!(erreur("dist circuit([[\"V1\", \"a\", \"0\", 5 V], [\"C1\", \"a\", \"b\", 1 µF]])").contains("mal posé"));
    assert!(erreur("dist circuit([[\"X1\", \"a\", \"0\", 5 V]])").contains("commence par R"));
    assert!(erreur("dist circuit([[\"R1\", \"a\", \"0\", 5 V]])").contains("résistance attendue"));
    assert_eq!(une("circuit(\"I1 0 a 2 mA; R1 a 0 1 kΩ\")[\"potentiels\"][\"a\"]"), "2 V");
    // Simulations
    assert!(erreur("quet s <- simulation()\ns.corps({\"position\": [0 m, 0 m]})").contains("masse est obligatoire"));
    assert!(erreur("quet s <- simulation()\ns.avancer(1 s)").contains("aucun corps"));
    assert!(erreur("quet s <- simulation({\"dimensions\": 4})").contains("2 ou 3"));
    assert_eq!(lignes("quet s <- simulation({\"dimensions\": 3, \"gravite\": vrai})\nquet c <- s.corps({\"masse\": 1 kg, \"vitesse\": [1 m/s, 0 m/s, 2 m/s]})\ns.avancer(1 s)\ndist c.z\ndist s.dimensions"), ["2 m", "3"]);
    assert_eq!(lignes("quet s <- simulation()\nquet a <- s.corps({\"masse\": 1 kg})\nquet b <- s.corps({\"masse\": 1 kg})\ndist a == b\ndist a == s.corps[1]\ndist type(s)\ndist type(a)"), ["faux", "vrai", "simulation", "corps"]);
    // Une force qui lit la simulation pendant qu'elle avance : erreur claire.
    assert!(erreur("quet s <- simulation()\nquet c <- s.corps({\"masse\": 1 kg})\ns.force(savir(e, t): [s.temps / 1 s * 1 N, 0 N])\ns.avancer(1 s)").contains("en train d'avancer"));
    // Animation sans écran : se termine après la durée demandée.
    assert_eq!(lignes("quet s <- simulation({\"gravite\": vrai})\nquet c <- s.corps({\"masse\": 1 kg, \"rayon\": 5 cm})\ns.sol(-1 m)\ns.animer({\"duree\": 0.5 s})\ndist s.temps.chiffres(2)"), ["0.50 s"]);
    // Unités ajoutées
    assert_eq!(une("60 dB"), "60 dB");
    assert_eq!(une("4 δ en m⁻¹"), "4 m⁻¹");
}

/// Biologie : cas limites, erreurs, liens avec la chimie et la musique.
#[test]
fn biologie_de_bout_en_bout() {
    // `transcrire` d'autre chose que de l'ADN reste à la musique.
    assert!(!erreur("dist transcrire(\"absent.wav\")").contains("ADN"));
    assert_eq!(une("transcrire(\"acgt\")"), "ARN ACGU");
    // Erreurs claires
    assert!(erreur("dist adn(\"ATGX\")").contains("« X » (position 4)"));
    assert!(erreur("dist traduire(proteine(\"MKV\"))").contains("ADN ou ARN attendu"));
    assert!(erreur("dist traduire(adn(\"ATG\"), {\"table\": 99})").contains("table du code génétique 99"));
    assert!(erreur("dist traduire(adn(\"ATG\"), {\"cadre\": 4})").contains("cadre de lecture"));
    assert!(erreur("dist digerer(adn(\"ATG\"), \"EcoRJ\")").contains("enzyme « EcoRJ » inconnue"));
    assert!(erreur("dist mutations(adn(\"ATG\"), adn(\"AT\"))").contains("même longueur"));
    assert!(erreur("dist aligner(adn(\"ATG\"), proteine(\"MK\"))").contains("deux protéines"));
    assert!(erreur("dist croisement(\"Aab\", \"Aa\")").contains("deux allèles"));
    assert!(erreur("dist croisement(\"AaBb\", \"Aa\")").contains("mêmes gènes"));
    assert!(erreur("dist hardy_weinberg({\"AA\": 1, \"Aa\": 2})").contains("trois effectifs"));
    assert!(erreur("dist point_isoelectrique(adn(\"ATG\"))").contains("protéine attendue"));
    assert!(erreur("dist temperature_fusion(adn(\"ATNGC\"))").contains("ambigu"));
    // Chimie des séquences
    assert_eq!(une("formule_brute(adn(\"A\"))"), "C₁₀H₁₃N₅O₃");
    assert_eq!(une("masse_molaire(proteine(\"G\"))"), "75.067 g/mol");
    assert_eq!(une("composition(proteine(\"MKKV\"))"), "{K: 2, M: 1, V: 1}");
    assert_eq!(une("adn(\"ACGT\") == adn(\"acgt\")"), "vrai");
    assert_eq!(une("type(arn(\"ACGU\"))"), "séquence");
    assert_eq!(une("adn(\"ATG\", {\"nom\": \"x\"}).nom"), "x");
    // Groupes sanguins MN (les deux homozygotes en majuscules)
    assert_eq!(une("hardy_weinberg({\"MM\": 298, \"MN\": 489, \"NN\": 213})[\"p\"]"), "0.5425");
    // Une longue séquence s'affiche en abrégé.
    assert!(une("adn(\"ACGT\" * 30)").contains("(120 nt)"));
}

/// Chaque exemple des cinq pages de médecine donne ce qu'il annonce, et
/// chaque page commence par l'avertissement.
#[test]
fn reference_medecine_md() {
    for (page, blocs) in [("MEDECINE.md", 1), ("BIOSTATISTIQUE.md", 44), ("EPIDEMIOLOGIE.md", 15), ("PHYSIOLOGIE.md", 30), ("IMAGERIE.md", 16), ("GENETIQUE.md", 11)] {
        verifier_md(page, blocs);
        let doc = std::fs::read_to_string(format!("{}/{page}", env!("CARGO_MANIFEST_DIR"))).expect(page);
        assert!(doc.lines().take(4).any(|l| l == "> **C'est un outil de calcul et d'apprentissage, pas un outil de soin.**"), "{page} : avertissement absent");
    }
}

/// Chaque exemple de `exemples/medecine/` tourne sans erreur.
#[test]
fn exemples_de_medecine() {
    exemples("medecine");
}

/// Médecine : exemples chiffrés publiés (sources à la fin de chaque page).
#[test]
fn medecine_exemples_publies() {
    // OpenStax, 20.2 et 19.4.
    assert_eq!(une("pression_moyenne(120 mmHg, 80 mmHg).chiffres(4)"), "93.33 mmHg");
    assert_eq!(une("debit_cardiaque(75 min⁻¹, 70 mL)"), "5.25 L/min");
    // Ermentrout et Terman, chapitre 1 : muscle de grenouille à 20 °C
    // (−101, +59 et −99 mV avec des constantes arrondies, d'où l'écart de 1 mV
    // pour le chlorure) ; l'axone de calmar est dans `PHYSIOLOGIE.md`.
    let nernst = |ion: &str, dehors: &str, dedans: &str| une(&format!("arrondir((potentiel_membrane({{\"{ion}\": {{\"dehors\": {dehors} mM, \"dedans\": {dedans} mM}}}}, {{\"temperature\": 20 °C}})).valeur)"));
    assert_eq!([nernst("K", "2.25", "124"), nernst("Na", "109", "10.4"), nernst("Cl", "77.5", "1.5")], ["-101", "59", "-100"]);
    // Altman et Bland : 0.90 et 0.63, puis 0.88 et 0.67.
    assert_eq!(lignes("quet t <- performance_test({\"vp\": 231, \"fn\": 27, \"fp\": 32, \"vn\": 54})\ndist t[\"sensibilite\"]\ndist t[\"specificite\"]\nquet v <- valeurs_predictives({\"sensibilite\": t[\"sensibilite\"], \"specificite\": t[\"specificite\"], \"prevalence\": 258 / 344})\ndist v[\"vpp\"]\ndist v[\"vpn\"]"), ["89.53 %", "62.79 %", "87.83 %", "66.67 %"]);
    // CDC, leçon 3.
    assert_eq!(une("prevalence(468, 1150)[\"prevalence\"]"), "40.70 %");
    assert_eq!(une("incidence(16, 6400 an)[\"taux\"] * 1000"), "2.5 a⁻¹");
    assert_eq!(une("comparer_risques({\"cas_exposes\": 18, \"total_exposes\": 152, \"cas_non_exposes\": 3, \"total_non_exposes\": 7})[\"risque_relatif\"]"), "0.276316");
    // Fagerland et al. : 7 sur 34 contre 1 sur 34 ; Newcombe 0.019 à 0.34,
    // Katz 0.91 à 54, Woolf 0.99 à 74.
    let c = lignes("quet c <- comparer_risques({\"cas_exposes\": 7, \"total_exposes\": 34, \"cas_non_exposes\": 1, \"total_non_exposes\": 34})\ndist [x.chiffres(2) por cadhuna x in c[\"intervalle_difference\"]]\ndist c[\"intervalle_risque_relatif\"]\ndist c[\"intervalle_rapport_cotes\"]\ndist c[\"indefinis\"]");
    assert_eq!(c, ["[1.9 %, 34 %]", "[0.909606, 53.8695]", "[0.99049, 73.9003]", "[]"]);
    // Le niveau change l'intervalle : table de Garwood (5 % de chaque côté).
    assert_eq!(une("incidence(5, 1 an, {\"niveau\": 90 %})[\"intervalle\"]"), "[1.970 a⁻¹, 10.51 a⁻¹]");
}

/// Médecine : unités obligatoires, erreurs d'unité évidentes, données
/// impossibles.
#[test]
fn medecine_erreurs_claires() {
    let contient = |src: &str, attendus: &[&str]| {
        let e = erreur(&format!("dist {src}"));
        for x in attendus {
            assert!(e.contains(x), "{src} : « {x} » absent de\n{e}");
        }
    };
    // Taille en cm au lieu de m, dans tous les sens.
    assert_eq!(une("imc(70 kg, 175 cm) == imc(70 kg, 1.75 m)"), "vrai");
    contient("imc(70 kg, 175 m)", &["175 m hors des bornes", "175 cm ?"]);
    contient("imc(70 kg, 1.75 cm)", &["1.75 cm hors des bornes", "1.75 m ?"]);
    contient("imc(70 kg, 175)", &["la taille s'écrit avec son unité", "175 sans unité"]);
    contient("imc(70, 1.75 m)", &["la masse s'écrit avec son unité"]);
    contient("imc(1.75 m, 70 kg)", &["la masse attend une unité comme 70 kg", "longueur"]);
    contient("imc(70 g, 1.75 m)", &["70 g hors des bornes", "70 kg ?"]);
    contient("imc(70 kg, \"1.75\")", &["la taille s'écrit avec son unité"]);
    contient("imc(70 kg)", &["reçu rien"]);
    contient("imc(70 kg, 1.75 m, 30)", &["argument en trop"]);
    contient("imc(-70 kg, 1.75 m)", &["hors des bornes"]);
    contient("imc(70 kg, 0 m)", &["hors des bornes"]);
    assert_eq!(une("imc(1 kg, 200 mm).chiffres(3)"), "25.0 kg/m²");
    // Pressions
    assert_eq!(une("pression_moyenne(16 kPa, 80 mmHg).chiffres(3)"), "12.4 kPa");
    contient("pression_moyenne(120, 80)", &["la pression systolique s'écrit avec son unité"]);
    contient("pression_moyenne(120 kPa, 80 kPa)", &["120 kPa hors des bornes", "120 mmHg ?"]);
    contient("pression_moyenne(80 mmHg, 120 mmHg)", &["plus petite que la diastolique"]);
    contient("pression_moyenne(120 mmHg, -5 mmHg)", &["hors des bornes"]);
    contient("pression_moyenne(12 mm, 8 mm)", &["la pression systolique attend une unité"]);
    // Débit
    assert_eq!(une("debit_cardiaque(1.25 Hz, 0.07 L)"), "5.25 L/min");
    contient("debit_cardiaque(75 min⁻¹, 70 L)", &["70 L hors des bornes", "70 mL ?"]);
    contient("debit_cardiaque(75 Hz, 70 mL)", &["75 Hz hors des bornes", "75 min⁻¹ ?"]);
    contient("debit_cardiaque(75 rpm, 70 mL)", &["la fréquence cardiaque attend une unité comme 70 min⁻¹"]);
    contient("debit_cardiaque(70 mL, 75 min⁻¹)", &["la fréquence cardiaque attend une unité"]);
    // Potentiel de membrane
    contient("potentiel_membrane({\"K\": {\"dehors\": 5, \"dedans\": 140 mM}})", &["K⁺", "la concentration dehors s'écrit avec son unité"]);
    contient("potentiel_membrane({\"K\": {\"dehors\": 5 mM, \"dedans\": 140 M}})", &["140 M hors des bornes", "140 mM ?"]);
    contient("potentiel_membrane({\"K\": {\"dehors\": 0 mM, \"dedans\": 140 mM}})", &["potentiel indéfini"]);
    contient("potentiel_membrane({\"K\": {\"dehors\": 5 mM, \"dedans\": 0 mM}})", &["potentiel indéfini"]);
    contient("potentiel_membrane({\"K\": {\"dehors\": 5 mM, \"dedans\": 140 mM}}, {\"temperature\": 37})", &["la température s'écrit avec son unité"]);
    contient("potentiel_membrane({\"K\": {\"dehors\": 5 mM, \"dedans\": 140 mM}}, {\"temperature\": 37 K})", &["37 K hors des bornes", "37 °C ?"]);
    contient("potentiel_membrane({\"Ca2+\": {\"dehors\": 2 mM, \"dedans\": 1 mM}})", &["ion « Ca2+ » non pris en charge"]);
    contient("potentiel_membrane({\"K\": {\"dehors\": 5 mM, \"dedans\": 140 mM}, \"Na\": {\"dehors\": 145 mM, \"dedans\": 12 mM, \"permeabilite\": 0.04}})", &["« permeabilite » manque pour K⁺"]);
    contient("potentiel_membrane({\"K\": {\"dehors\": 5 mM, \"dedans\": 140 mM}, \"K+\": {\"dehors\": 5 mM, \"dedans\": 140 mM}})", &["K⁺ donné deux fois"]);
    contient("potentiel_membrane({\"K\": {\"dehors\": 5 mM, \"dedans\": 140 mM, \"permeabilite\": -1}})", &["ne peut pas être négative"]);
    contient("potentiel_membrane({})", &["aucun ion"]);
    contient("potentiel_membrane({\"K\": {\"dehors\": -0.000001 mM, \"dedans\": 140 mM}})", &["hors des bornes"]);
    // Effectifs
    contient("prevalence(-3, 100)", &["ne peut pas être négatif"]);
    contient("prevalence(2.5, 100)", &["nombre entier"]);
    contient("prevalence(5 %, 100)", &["sans unité"]);
    contient("prevalence(120, 100)", &["plus de cas (120) que de personnes (100)"]);
    contient("prevalence(10)", &["« population »"]);
    contient("prevalence(10, 100, 0.9)", &["données nommées attendues"]);
    contient("prevalence(10, 100, {\"nivau\": 0.9})", &["« nivau » inconnu", "niveau"]);
    contient("prevalence(10, 100, {\"niveau\": 95})", &["écrire 95 % ou 0.95"]);
    contient("prevalence(10, 100, {\"niveau\": 1})", &["bornes exclues"]);
    contient("prevalence(vrai, 100)", &["effectif attendu"]);
    contient("performance_test({\"vp\": 90, \"fn\": 10, \"fp\": 30})", &["« vn » manque"]);
    contient("performance_test({\"vp\": 90, \"fn\": 10, \"fp\": 30, \"vn\": 170, \"vrais_positifs\": 3})", &["« vp » donné deux fois"]);
    contient("performance_test([90, 10, 30, 170])", &["données nommées attendues"]);
    contient("incidence(16, 6400)", &["6400 an pour 6400 personnes-années"]);
    contient("incidence(16, 6400 kg)", &["personnes-temps attendues", "masse"]);
    contient("incidence(16, -5 an)", &["positives"]);
    contient("comparer_risques({\"cas_exposes\": 30, \"total_exposes\": 20, \"cas_non_exposes\": 1, \"total_non_exposes\": 20})", &["« cas_exposes » (30) dépasse « total_exposes » (20)"]);
    // Proportions
    contient("valeurs_predictives({\"sensibilite\": 90, \"specificite\": 0.95, \"prevalence\": 0.01})", &["« sensibilite »", "écrire 90 % ou 0.9"]);
    contient("valeurs_predictives({\"sensibilite\": 120 %, \"specificite\": 0.95, \"prevalence\": 0.01})", &["de 0 à 1"]);
    contient("valeurs_predictives({\"sensibilite\": 0.9, \"specificite\": 0.95, \"prevalence\": -0.01})", &["de 0 à 1"]);
}

/// Médecine : dénominateurs nuls et cases à zéro, jamais corrigés en
/// silence.
#[test]
fn medecine_cases_a_zero() {
    for (src, attendu) in [
        ("performance_test({\"vp\": 0, \"fn\": 0, \"fp\": 3, \"vn\": 5})", "sensibilité indéfinie : aucun malade"),
        ("performance_test({\"vp\": 3, \"fn\": 5, \"fp\": 0, \"vn\": 0})", "spécificité indéfinie : aucun non-malade"),
        ("prevalence(0, 0)", "population vide"),
        ("incidence(0, 0 an)", "aucune personne suivie"),
        ("comparer_risques({\"cas_exposes\": 0, \"total_exposes\": 0, \"cas_non_exposes\": 3, \"total_non_exposes\": 9})", "groupe des exposés vide"),
        ("comparer_risques({\"cas_exposes\": 3, \"total_exposes\": 9, \"cas_non_exposes\": 0, \"total_non_exposes\": 0})", "groupe des non exposés vide"),
    ] {
        let e = erreur(&format!("dist {src}"));
        assert!(e.contains(attendu), "{src} :\n{e}");
    }
    let comparer = |a: u32, n1: u32, c: u32, n2: u32| {
        lignes(&format!("quet c <- comparer_risques({{\"cas_exposes\": {a}, \"total_exposes\": {n1}, \"cas_non_exposes\": {c}, \"total_non_exposes\": {n2}}})\ndist c[\"risque_relatif\"]\ndist c[\"intervalle_risque_relatif\"]\ndist c[\"rapport_cotes\"]\ndist c[\"intervalle_rapport_cotes\"]\ndist longueur(c[\"indefinis\"])"))
    };
    // Une correction de 0,5 donnerait 11 et 12,2 : ici, rien d'inventé.
    assert_eq!(comparer(5, 50, 0, 50), ["nul", "nul", "nul", "nul", "2"]);
    assert_eq!(comparer(0, 50, 5, 50), ["0.0", "nul", "0.0", "nul", "2"]);
    assert_eq!(comparer(0, 50, 0, 50), ["nul", "nul", "nul", "nul", "2"]);
    assert_eq!(comparer(50, 50, 5, 50)[2..], ["nul", "nul", "1"]);
    assert_eq!(comparer(5, 50, 50, 50)[2..], ["0.0", "nul", "1"]);
    assert_eq!(comparer(50, 50, 40, 40), ["1.0", "nul", "nul", "nul", "2"]);
    // Un résultat indéfini ne se glisse pas dans un calcul.
    assert!(erreur("dist comparer_risques({\"cas_exposes\": 5, \"total_exposes\": 50, \"cas_non_exposes\": 0, \"total_non_exposes\": 50})[\"risque_relatif\"] * 2").contains("noient"));
    // Aucun cas : la borne basse est 0, la borne haute existe.
    assert_eq!(une("prevalence(0, 20)[\"intervalle\"]"), "[0.000 %, 16.11 %]");
    assert_eq!(une("prevalence(20, 20)[\"intervalle\"]"), "[83.89 %, 100.0 %]");
    assert_eq!(lignes("quet v <- valeurs_predictives({\"sensibilite\": 1, \"specificite\": 0.9, \"prevalence\": 1})\ndist v[\"vpp\"]\ndist v[\"vpn\"]\ndist v[\"indefinis\"][1]"), ["100.0 %", "nul", "valeur prédictive négative indéfinie : avec ces données, aucun résultat n'est négatif (division par zéro)"]);
    // Presque 100 % ne s'affiche pas « 100.0 % ».
    assert_eq!(une("valeurs_predictives({\"sensibilite\": 0.98, \"specificite\": 0.99, \"prevalence\": 0.0001})[\"vpn\"]"), "99.99980 %");
}

/// Médecine : des nombres, pas d'avis ; les noms restent disponibles.
#[test]
fn medecine_nombres_seulement() {
    let r = lignes("dist imc(70 kg, 1.75 m)\ndist imc(200 kg, 1.75 m)\ndist imc(40 kg, 1.75 m)\ndist pression_moyenne(200 mmHg, 120 mmHg)").join("\n").to_lowercase();
    for mot in ["normal", "obés", "surpoids", "maigr", "élevé", "risque", "danger"] {
        assert!(!r.contains(mot), "{r}");
    }
    assert_eq!(une("performance_test({\"vp\": 9, \"fn\": 1, \"fp\": 2, \"vn\": 8}).cles()"), "[\"sensibilite\", \"intervalle_sensibilite\", \"specificite\", \"intervalle_specificite\", \"rv_positif\", \"intervalle_rv_positif\", \"rv_negatif\", \"intervalle_rv_negatif\", \"niveau\", \"indefinis\"]");
    // Pas de jugement non plus sur un test, un accord ou une valeur p.
    let r = lignes("dist courbe_roc({\"malades\": [7, 9, 4], \"non_malades\": [2, 5, 3]})\ndist accord_kappa([[20, 5], [10, 15]])\ndist concordance([1, 2, 4], [1, 3, 3])\ndist test_mcnemar({\"oui_oui\": 59, \"oui_non\": 6, \"non_oui\": 30, \"non_non\": 80})").join("\n").to_lowercase();
    for mot in ["bon", "excellent", "faible", "mauvais", "significati", "conclusion", "interchangeable"] {
        assert!(!r.contains(mot), "« {mot} » dans\n{r}");
    }
    assert_eq!(une("comparer_risques({\"cas_exposes\": 3, \"total_exposes\": 9, \"cas_non_exposes\": 1, \"total_non_exposes\": 9}).cles()"), "[\"risque_exposes\", \"risque_non_exposes\", \"difference_risques\", \"intervalle_difference\", \"risque_relatif\", \"intervalle_risque_relatif\", \"rapport_cotes\", \"intervalle_rapport_cotes\", \"niveau\", \"indefinis\"]");
    // Incertitudes propagées, accents acceptés.
    assert_eq!(une("imc(70.0 ± 0.5 kg, 1.75 ± 0.01 m)"), "(22.86 ± 0.31) kg/m²");
    assert_eq!(une("débit_cardiaque(75 min⁻¹, 70 mL) == debit_cardiaque(75 min⁻¹, 70 mL)"), "vrai");
    assert_eq!(une("prévalence(1, 4)[\"prevalence\"]"), "25.00 %");
    // Une variable ou une fonction de l'utilisateur garde la priorité.
    assert_eq!(lignes("quet incidence <- 30\ndist incidence + 1"), ["31"]);
    assert_eq!(lignes("savir imc(x):\n    returnar x * 2\nci fine\ndist imc(21)"), ["42"]);
}

/// Biostatistique : exemples publiés, à travers les fonctions Fari (d'autres
/// sont dans `src/science/medecine/mesures.rs`).
#[test]
fn biostatistique_exemples_publies() {
    // epiR (`epi.tests`) : 3.75 de 3.32 à 4.24.
    let v = lignes("quet t <- performance_test({\"vp\": 670, \"fn\": 74, \"fp\": 202, \"vn\": 640})\ndist arrondir(t[\"rv_positif\"], 2)\ndist [arrondir(x, 2) por cadhuna x in t[\"intervalle_rv_positif\"]]\ndist t[\"indefinis\"]");
    assert_eq!(v, ["3.75", "[3.32, 4.24]", "[]"]);
    // DeLong et al., albumine, dans la documentation de SAS : 0.7366 de
    // 0.5549 à 0.9182.
    let roc = "quet malades <- [3.2, 3.9, 3.2, 1.6, 3.8, 3.7, 3.2, 3.8, 4.1, 3.6, 4.3, 2.3, 3.5, 3.8, 4.5, 3.7, 3.1, 4.1, 4.3, 4.3, 3.2, 2.6, 3.7, 3.3, 4.2, 3.5, 2.1, 4.0, 3.3, 3.7, 3.6]\nquet autres <- [3.0, 2.8, 0.9, 2.5, 3.6, 4.2, 4.0, 3.0, 3.3, 1.7, 2.9, 2.8]\n";
    let r = lignes(&format!("{roc}quet r <- courbe_roc({{\"malades\": malades, \"non_malades\": autres}})\ndist arrondir(r[\"aire\"], 4)\ndist [arrondir(x, 4) por cadhuna x in r[\"intervalle\"]]"));
    assert_eq!(r, ["0.7366", "[0.5549, 0.9182]"]);
    // L'unité ne change rien à l'aire ; les seuils la gardent.
    let r = lignes(&format!("{roc}quet r <- courbe_roc({{\"malades\": [x * 1 g/dL por cadhuna x in malades], \"non_malades\": [x * 10 g/L por cadhuna x in autres]}})\ndist arrondir(r[\"aire\"], 4)\ndist r[\"seuils\"][1]\ndist r[\"seuils\"][2]"));
    assert_eq!(r, ["0.7366", "nul", "4.5 g/dL"]);
    // SAS, deux dermatologues : 0.3449 de 0.2030 à 0.4868 ; les mêmes sujets
    // en deux listes donnent la même chose.
    let k = lignes("quet t <- [[10, 4, 1, 0], [5, 10, 12, 2], [2, 4, 12, 5], [0, 2, 6, 13]]\nquet a <- []\nquet b <- []\npor cadhuna i in intervalle(4)\n    por cadhuna j in intervalle(4)\n        por cadhuna _ in intervalle(t[i + 1][j + 1])\n            a.ajouter(i)\n            b.ajouter(j)\n        ci fine\n    ci fine\nci fine\nquet k <- accord_kappa(t)\ndist arrondir(k[\"kappa\"], 4)\ndist [arrondir(x, 4) por cadhuna x in k[\"intervalle\"]]\ndist accord_kappa(a, b)[\"intervalle\"] == k[\"intervalle\"]\ndist accord_kappa(a, b, {\"poids\": \"quadratique\"})[\"kappa\"] == accord_kappa(t, {\"poids\": \"quadratique\"})[\"kappa\"]");
    assert_eq!(k, ["0.3449", "[0.203, 0.4868]", "vrai", "vrai"]);
    // Giavarina, 30 paires : biais −27.17 (−40.16 à −14.17), limites −95.39
    // (−117.90 à −72.88) et 41.05 (18.54 à 63.56), avec 1.96 exactement.
    let c = lignes("quet a <- [1, 5, 10, 20, 50, 40, 50, 60, 70, 80, 90, 100, 150, 200, 250, 300, 350, 400, 450, 500, 550, 600, 650, 700, 750, 800, 850, 900, 950, 1000]\nquet b <- [8, 16, 30, 24, 39, 54, 40, 68, 72, 62, 122, 80, 181, 259, 275, 380, 320, 434, 479, 587, 626, 648, 738, 766, 793, 851, 871, 957, 1001, 960]\nquet c <- concordance(a, b)\ndist c[\"biais\"]\ndist c[\"ecart_type\"]\ndist c[\"intervalle_biais\"]\ndist c[\"limites\"]\ndist c[\"intervalle_limite_basse\"]\ndist c[\"intervalle_limite_haute\"]");
    assert_eq!(c, ["-27.17", "34.81", "[-40.16, -14.17]", "[-95.39, 41.05]", "[-117.9, -72.88]", "[18.54, 63.56]"]);
    // Fagerland et al. (2013) : 0.0330 et 0.0347 ; Newcombe apparié −0.1186
    // à −0.0046.
    let m = lignes("quet m <- test_mcnemar({\"oui_oui\": 59, \"oui_non\": 6, \"non_oui\": 16, \"non_non\": 80})\ndist arrondir(m[\"p_valeur\"], 4)\ndist arrondir(m[\"p_mi\"], 4)\ndist m[\"intervalle_difference\"]");
    assert_eq!(m, ["0.033", "0.0347", "[-11.86 %, -0.4625 %]"]);
}

/// Biostatistique : ce qui n'existe pas est dit, rien n'est écarté ni
/// corrigé en silence.
#[test]
fn biostatistique_cas_limites() {
    let essai = |vp: u32, faux_n: u32, fp: u32, vn: u32| lignes(&format!("quet t <- performance_test({{\"vp\": {vp}, \"fn\": {faux_n}, \"fp\": {fp}, \"vn\": {vn}}})\ndist [t[\"rv_positif\"], t[\"intervalle_rv_positif\"], t[\"rv_negatif\"], t[\"intervalle_rv_negatif\"]]\ndist longueur(t[\"indefinis\"])"));
    // Une correction de 0,5 donnerait un rapport positif de 81 : rien d'inventé.
    // Les intervalles de ce test ont été recalculés hors de Fari.
    assert_eq!(essai(40, 10, 0, 50), ["[nul, nul, 0.2, [0.114888, 0.348166]]", "1"]);
    assert_eq!(essai(50, 0, 10, 40), ["[5.0, [2.87219, 8.70415], 0.0, nul]", "1"]);
    assert_eq!(essai(50, 0, 50, 0), ["[1.0, nul, nul, nul]", "2"]);
    // Courbe ROC : groupes séparés, égaux, trop petits.
    let roc = |m: &str, n: &str, options: &str| lignes(&format!("quet r <- courbe_roc({{\"malades\": {m}, \"non_malades\": {n}}}{options})\ndist [r[\"aire\"], r[\"intervalle\"]]\ndist r[\"indefinis\"]\ndist longueur(r[\"remarques\"])"));
    assert_eq!(roc("[7, 8]", "[1, 2]", ""), ["[1.0, nul]", "[\"intervalle de l'aire indéfini : les valeurs séparent entièrement les deux groupes (erreur-type nulle)\"]", "0"]);
    assert_eq!(roc("[7, 8]", "[1, 2]", ", {\"sens\": \"bas\"}")[0], "[0.0, nul]");
    assert_eq!(roc("[3, 3]", "[3, 3]", ""), ["[0.5, nul]", "[\"intervalle de l'aire indéfini : les deux groupes ne se distinguent pas (erreur-type nulle)\"]", "0"]);
    assert_eq!(roc("[3]", "[1, 5]", ""), ["[0.5, nul]", "[\"intervalle de l'aire indéfini : il faut au moins deux malades et deux non-malades\"]", "0"]);
    // Une aire sous 0,5 n'est pas retournée ; les deux sens se complètent.
    assert_eq!(roc("[1, 2, 5]", "[3, 4, 6]", "")[0], "[0.222222, [0.0, 0.709179]]");
    assert_eq!(roc("[1, 2, 5]", "[3, 4, 6]", ", {\"sens\": \"bas\"}")[0], "[0.777778, [0.290821, 1.0]]");
    let r = lignes("quet r <- courbe_roc({\"malades\": [1, 2, 5], \"non_malades\": [3, 4, 6]})\ndist r[\"remarques\"][1]");
    assert!(r[0].starts_with("borne basse de l'intervalle de l'aire arrêtée à 0 : le calcul donne -0.2"), "{r:?}");
    // Kappa.
    let kappa = |t: &str| lignes(&format!("quet k <- accord_kappa({t})\ndist [k[\"kappa\"], k[\"intervalle\"]]\ndist k[\"indefinis\"][1]"));
    assert_eq!(kappa("[[20, 0], [0, 15]]"), ["[1.0, nul]", "intervalle de kappa indéfini : accord parfait (erreur-type nulle)"]);
    assert_eq!(kappa("[[0, 5], [5, 0]]"), ["[-1.0, nul]", "intervalle de kappa indéfini : désaccord complet (erreur-type nulle)"]);
    assert_eq!(kappa("[[3, 7], [0, 0]]"), ["[0.0, nul]", "intervalle de kappa indéfini : un des juges n'emploie qu'une seule catégorie, kappa vaut alors toujours 0 (erreur-type nulle)"]);
    assert!(kappa("[[9, 0], [0, 0]]")[1].starts_with("kappa indéfini : les deux juges n'emploient qu'une seule et même catégorie"));
    // Concordance : écart toujours le même, y compris aux arrondis près.
    for (a, b) in [("[2, 3, 4]", "[1, 2, 3]"), ("[1.1, 2.1, 3.1]", "[1, 2, 3]")] {
        let c = lignes(&format!("quet c <- concordance({a}, {b})\ndist [c[\"ecart_type\"], c[\"intervalle_biais\"], c[\"intervalle_limite_basse\"]]\ndist c[\"indefinis\"]"));
        assert_eq!(c, ["[0.000, nul, nul]", "[\"intervalles indéfinis : toutes les différences sont égales (écart type nul)\"]"]);
    }
    // McNemar : personne ne change, ou autant dans les deux sens.
    let mcnemar = |b: u32, c: u32| lignes(&format!("quet m <- test_mcnemar({{\"oui_oui\": 5, \"oui_non\": {b}, \"non_oui\": {c}, \"non_non\": 9}})\ndist [m[\"khi2\"], m[\"p_valeur\"], m[\"p_mi\"]]\ndist m[\"difference\"]\ndist longueur(m[\"indefinis\"])"));
    assert_eq!(mcnemar(0, 0), ["[nul, nul, nul]", "0.000 %", "1"]);
    assert_eq!(mcnemar(5, 5), ["[0.0, 1.0, 0.876953]", "0.000 %", "0"]);
}

/// Biostatistique : données impossibles, unités mélangées.
#[test]
fn biostatistique_erreurs_claires() {
    let contient = |src: &str, attendus: &[&str]| {
        let e = erreur(&format!("dist {src}"));
        for x in attendus {
            assert!(e.contains(x), "{src} : « {x} » absent de\n{e}");
        }
    };
    contient("courbe_roc([1, 2], [3, 4])", &["courbe_roc({\"malades\""]);
    contient("courbe_roc({\"malades\": [1, 2]})", &["« non_malades » manque"]);
    contient("courbe_roc({\"malades\": [], \"non_malades\": [1]})", &["« malades » : liste vide"]);
    contient("courbe_roc({\"malades\": [1, nul], \"non_malades\": [1]})", &["la valeur 2 manque (nul)", "rien n'est écarté en silence"]);
    contient("courbe_roc({\"malades\": [1, \"2\"], \"non_malades\": [1]})", &["valeur 2 : mesure attendue"]);
    contient("courbe_roc({\"malades\": 5, \"non_malades\": [1]})", &["« malades » : liste attendue"]);
    contient("courbe_roc({\"malades\": [1 ± 0.1], \"non_malades\": [1]})", &["sans incertitude"]);
    contient("courbe_roc({\"malades\": [2 g/L, 3 g/L], \"non_malades\": [1, 2]})", &["2 g/L a une unité et 1 n'en a pas"]);
    contient("courbe_roc({\"malades\": [2, 3 g/L], \"non_malades\": [1, 2]})", &["3 g/L a une unité et 2 n'en a pas"]);
    contient("courbe_roc({\"malades\": [2 g/L], \"non_malades\": [1 mmol/L]})", &["« non_malades », valeur 1"]);
    contient("courbe_roc({\"malades\": [1], \"non_malades\": [2]}, {\"sens\": \"gauche\"})", &["\"haut\"", "\"bas\""]);
    contient("courbe_roc({\"malades\": [1], \"non_malades\": [2]}, {\"seuil\": 3})", &["« seuil » inconnu"]);
    contient("accord_kappa([[1, 2, 3], [4, 5, 6]])", &["tableau carré", "2 ligne(s) de 3, 3 case(s)"]);
    contient("accord_kappa([[5]])", &["tableau carré"]);
    contient("accord_kappa([[0, 0], [0, 0]])", &["aucun sujet"]);
    contient("accord_kappa([[1.5, 0], [0, 2]])", &["ligne 1, colonne 1", "nombre entier"]);
    contient("accord_kappa([[1, 0], [0, -2]])", &["ligne 2, colonne 2", "ne peut pas être négatif"]);
    contient("accord_kappa([\"a\", \"b\"], [\"a\"])", &["2 avis du premier juge et 1 du second"]);
    contient("accord_kappa([\"a\", 1], [\"a\", 1])", &["avis tous en nombres, ou aucun"]);
    contient("accord_kappa([\"a\", \"b\"], [\"a\", \"c\"], {\"categories\": [\"a\", \"b\"]})", &["second juge, avis 2", "absent de « categories »"]);
    contient("accord_kappa([\"a\", \"b\"], [\"a\", \"b\"], {\"poids\": \"lineaire\"})", &["l'ordre des catégories compte"]);
    contient("accord_kappa([\"a\", \"b\"], [\"a\", \"b\"], {\"categories\": [\"a\", \"b\", \"a\"]})", &["donnée deux fois"]);
    contient("accord_kappa([[1, 0], [0, 2]], {\"categories\": [\"a\", \"b\"]})", &["sert avec deux listes"]);
    contient("accord_kappa([[1, 0], [0, 2]], {\"poids\": \"cubique\"})", &["quadratique", "cubique"]);
    contient("accord_kappa(5)", &["tableau d'effectifs, ou deux listes d'avis"]);
    contient("accord_kappa([x * 0.1 por cadhuna x in intervalle(600)], [x * 0.1 por cadhuna x in intervalle(600)])", &["catégories différentes", "concordance()"]);
    contient("concordance([1, 2, 3], [1, 2])", &["3 mesures de la première méthode et 2 de la seconde"]);
    contient("concordance([1], [2])", &["un seul sujet"]);
    contient("concordance([1 kg, 2 kg], [1 m, 2 m])", &["seconde méthode, valeur 1"]);
    contient("concordance([1 kg, 2 kg], [1, 2])", &["1 kg a une unité et 1 n'en a pas"]);
    contient("concordance([1, 2])", &["seconde méthode : liste attendue, reçu rien"]);
    contient("test_mcnemar({\"oui_oui\": 5, \"oui_non\": 1, \"non_oui\": 2})", &["« non_non » manque"]);
    contient("test_mcnemar({\"oui_oui\": 0, \"oui_non\": 0, \"non_oui\": 0, \"non_non\": 0})", &["aucune paire"]);
    contient("test_mcnemar([[5, 1], [2, 8]])", &["données nommées attendues"]);
    // Les unités se convertissent dans celle de la première série.
    assert_eq!(une("concordance([5.1 L/min, 6.2 L/min], [5000 mL/min, 6300 mL/min])[\"differences\"]"), "[0.1 L/min, -0.1 L/min]");
}

/// Chaque exemple de `ASTRONOMIE.md` donne ce qu'il annonce.
#[test]
fn reference_astronomie_md() {
    verifier_md("ASTRONOMIE.md", 25);
}

/// Chaque exemple de `exemples/astronomie/` tourne sans erreur.
#[test]
fn exemples_de_astronomie() {
    exemples("astronomie");
}

/// Astronomie : écritures des dates et des angles, cas limites, erreurs.
#[test]
fn astronomie_de_bout_en_bout() {
    // Les fonctions de l'utilisateur gardent la priorité.
    assert_eq!(lignes("savir position(x):\n    returnar x * 2\nci fine\ndist position(21)"), ["42"]);
    // Même instant, écrit de cinq façons.
    for d in ["\"2026-07-01 12:00+02:00\"", "\"2026-07-01T10:00:00Z\"", "\"2026-07-01 10:00 UTC\"", "2461222.916667"] {
        assert_eq!(une(&format!("date_julienne(jour_julien({d}))")), "2026-07-01 10:00:00", "{d}");
    }
    assert_eq!(une("jour_julien(\"2026-07-01 12:00\", {\"fuseau\": \"Europe/Paris\"})"), "2461222.916667");
    assert_eq!(une("jour_julien({\"annee\": 2026, \"mois\": 7, \"jour\": 1, \"heure\": 10})"), "2461222.916667");
    // L'heure d'hiver et d'été, l'hémisphère sud, les décalages fixes.
    assert_eq!(une("date_julienne(2461041.5, {\"fuseau\": \"Europe/Paris\"})"), "2026-01-01 01:00:00");
    assert_eq!(une("date_julienne(2461041.5, {\"fuseau\": \"Australia/Sydney\"})"), "2026-01-01 11:00:00");
    assert_eq!(une("date_julienne(2461041.5, {\"fuseau\": \"UTC−3\"})"), "2025-12-31 21:00:00");
    assert_eq!(une("date_julienne(2461041.5, {\"fuseau\": \"+05:30\"})"), "2026-01-01 05:30:00");
    // Calendrier julien avant 1582, an 0 et années négatives.
    assert_eq!(une("jour_julien(\"1582-10-15\") - jour_julien(\"1582-10-04\")"), "1.0");
    assert_eq!(une("date_julienne(jour_julien(\"-0500-03-21\"))"), "-0500-03-21 00:00:00");
    // Angles : nombres en degrés, textes, π exact, points cardinaux.
    assert_eq!(une("angle(30 deg)"), "30°");
    assert_eq!(une("angle(π/6)"), "30°");
    assert_eq!(une("angle(\"73°34′O\")"), "-73.5666667°");
    assert_eq!(une("hms(\"6h45m08.9s\")"), "6h 45m 08.9s");
    // Coordonnées : aller-retour.
    let retour = |aller: &str, retour: &str| {
        format!("quet g <- {aller}(101.287, -16.716)\nquet r <- {retour}(g[\"longitude\"], g[\"latitude\"])\ndist separation_angulaire(r, {{\"ascension_droite\": 101.287, \"declinaison\": -16.716}}) < 0.00002 deg")
    };
    assert_eq!(lignes(&retour("vers_galactiques", "depuis_galactiques")), ["vrai"]);
    assert_eq!(lignes(&retour("vers_ecliptiques", "depuis_ecliptiques")), ["vrai"]);
    // Positions : Soleil au solstice, Lune pleine, étoile circumpolaire.
    assert_eq!(une("position(\"Soleil\", \"2026-06-21 08:24\")[\"declinaison\"] > 23.43 deg"), "vrai");
    assert_eq!(une("position(\"Lune\", \"2026-03-03 11:38\")[\"illumination\"] > 99.5 %"), "vrai");
    assert_eq!(une("ephemerides(\"Dubhe\", \"2026-12-18\", \"Oslo\")[\"toujours_leve\"]"), "vrai");
    assert_eq!(une("ephemerides(\"Canopus\", \"2026-12-18\", \"Paris\")[\"jamais_leve\"]"), "vrai");
    // Les heures d'une ville suivent son fuseau ; l'option le change.
    assert_eq!(une("heure_lever(\"Soleil\", \"2026-12-18\", \"Paris\", {\"fuseau\": \"UTC\"})"), "2026-12-18 07:39");
    // Saisons, phases, éclipses : années éloignées.
    assert_eq!(une("saisons(2000)[\"equinoxe_mars\"]"), "2000-03-20 07:35");
    assert_eq!(une("eclipses(1999, {\"sorte\": \"solaire\"})[2][\"sorte\"]"), "de Soleil totale");
    assert_eq!(une("eclipses(1999, {\"sorte\": \"solaire\"})[2][\"maximum\"].commence_par(\"1999-08-11 11:03\")"), "vrai");
    // Astrophysique : dimensions vérifiées.
    assert!(erreur("dist rayon_schwarzschild(3 m)").contains("il faut une masse"));
    assert!(erreur("dist distance_parallaxe(3 kg)").contains("il faut un angle"));
    assert!(erreur("dist cosmologie(-1)").contains("positif"));
    // Erreurs claires
    assert!(erreur("dist position(\"Mars\", \"hier soir\")").contains("illisible"));
    assert!(erreur("dist position(\"Mars\", \"2026-01-01\", \"Atlantis\")").contains("ville « Atlantis » inconnue"));
    assert!(erreur("dist lieu(\"95°N\", 0)").contains("hors de"));
    assert!(erreur("dist etoiles({\"couleur\": 1})").contains("options"));
    assert!(erreur("dist position({\"e\": 0.5})").contains("« q »"));
    assert!(erreur("dist date_julienne(\"x\")").contains("jour julien attendu"));
    assert!(erreur("dist saisons(2026, {\"fuseau\": \"Mars/Olympus\"})").contains("Mars/Olympus"));
}

/// Même vérification pour `DONNEES.md`.
#[test]
fn reference_donnees_md() {
    verifier_md("DONNEES.md", 30);
}

/// Chaque exemple de `exemples/donnees/` tourne sans erreur.
#[test]
fn exemples_de_donnees() {
    exemples("donnees");
}

/// Données d'expériences : noms partagés, tableaux modifiés sur place,
/// cases vides, fichiers, corrélations, erreurs.
#[test]
fn donnees_de_bout_en_bout() {
    // Les noms existants gardent leur sens hors des tableaux.
    assert_eq!(une("longueur(adn(\"ATGC\"))"), "4");
    assert_eq!(une("longueur([1, 2])"), "2");
    assert_eq!(une("trier([3, 1, 2])"), "[1, 2, 3]");
    assert_eq!(une("filtrer([1, 2, 3], savir(x): returnar x > 1)"), "[2, 3]");
    assert_eq!(une("colonne(matrice([[1, 2], [3, 4]]), 2)"), "(2, 4)");
    assert_eq!(lignes("savir ajuster(x):\n    returnar x + 1\nci fine\ndist ajuster(1)"), ["2"]);
    // Sur un tableau : fonctions et méthodes.
    assert_eq!(une("len(tableau({\"x\": [1, 2, 3]}))"), "3");
    assert_eq!(une("tableau({\"x\": [1, 3, 2]}).trier(\"x\", vrai)[\"x\"]"), "[3.0, 2.0, 1.0]");
    assert_eq!(une("type(tableau())"), "tableau");
    // Un tableau se modifie sur place ; sa copie est indépendante.
    let prog = "quet t <- tableau({\"x\": [1, 2]})\nquet u <- t\nquet c <- t.copie()\nt[\"y\"] <- [3, 4]\ndist u.colonnes\ndist c.colonnes";
    assert_eq!(lignes(prog), ["[\"x\", \"y\"]", "[\"x\"]"]);
    // Cases vides : affichées « — », écartées des calculs.
    assert_eq!(une("ajuster(tableau({\"x\": [1, nul, 3, 4], \"y\": [2, 4, 6, 8]}), \"x\", \"y\").n"), "3");
    assert_eq!(une("resume(tableau({\"x\": [1, nul, 3]}))[\"x\"][\"n\"]"), "2");
    // Fichiers : aller-retour, virgule décimale, colonne de texte.
    let prog = "quet t <- tableau({\"nom\": [\"a\", \"b\"], \"x\": [1.5 ± 0.1 m, 2.31 ± 0.1 m]})\necrire_mesures(t, \"m.csv\", {\"virgule\": vrai})\nquet r <- lire_mesures(\"m.csv\")\ndist r[\"x\"]\ndist r[\"nom\"]";
    assert_eq!(lignes(prog), ["[(1.5 ± 0.1) m, (2.3 ± 0.1) m]", "[\"a\", \"b\"]"]);
    // Une colonne calculée garde la corrélation avec ses sources.
    let prog = "quet t <- tableau({\"x\": [2 ± 0.1 m]})\najouter_colonne(t, \"y\", savir(l): returnar 2 * l[\"x\"])\ndist t[\"y\"][1] - 2 * t[\"x\"][1]";
    assert_eq!(lignes(prog), ["0 m"]);
    // Paramètres corrélés : a·1 + b = predire(aj, 1), même incertitude.
    let prog = "quet aj <- ajuster([1, 2, 3, 4, 5], [2.9, 5.1, 7.2, 9.0, 11.1], \"affine\", {\"incertitudes\": 0.1})\ndist aj.a + aj.b == predire(aj, 1)\ndist incertitude(aj.a + aj.b) < incertitude(aj.b)";
    assert_eq!(lignes(prog), ["vrai", "vrai"]);
    // Unités des paramètres et conversions.
    assert_eq!(une("ajuster([1 s, 2 s, 3 s], [2 m, 4 m, 6 m], \"lineaire\").a"), "2 m/s");
    assert_eq!(une("ajuster([0 s, 1 s, 2 s, 3 s, 4 s], [10 V, 6.1 V, 3.6 V, 2.2 V, 1.4 V], \"decroissance\").tau.unite"), "s");
    assert_eq!(une("ajuster([1 km, 2 km, 3 km], [2 m, 4 m, 6 m], \"lineaire\").a"), "0.002");
    // Erreurs claires
    assert!(erreur("dist ajuster([1, 2], [1, 2, 3])").contains("2 x pour 3 y"));
    assert!(erreur("dist ajuster([1, 2, 3], [1, 2, 3], \"affine\", {\"incertitudes\": [0.1, 0, 0.1]})").contains("le point 2 n'a pas d'incertitude"));
    assert!(erreur("dist ajuster([1, 2], [1, 2], \"parabole\")").contains("2 points pour 3 paramètres"));
    assert!(erreur("dist tableau({\"x\": [1, 2], \"y\": [1]})").contains("a 1 valeur, le tableau 2 lignes"));
    assert!(erreur("dist tableau({\"x\": [1 m, 2 s]})").contains("valeur 2"));
    assert!(erreur("dist tableau({\"x\": [1]})[\"y\"]").contains("pas de colonne « y »"));
    assert!(erreur("dist lire_mesures(\"absent.csv\")").contains("absent.csv"));
    assert!(erreur("dist spectre([1, 2, 4, 5, 6], [1, 2, 3, 4, 5])").contains("irrégulier"));
    assert!(erreur("dist predire(3, 1)").contains("ajustement attendu"));
    assert!(erreur("dist interpoler_donnees([1, 2], [1, 2], 2, \"cubic\")").contains("méthode « cubic » inconnue"));
}

/// Les exemples de CAPTEURS.md donnent bien ce qui est écrit.
#[test]
fn reference_capteurs_md() {
    verifier_md("CAPTEURS.md", 15);
}

/// Chaque exemple de `exemples/capteurs/` tourne sans erreur (sans carte
/// branchée : carte et port simulés).
#[test]
fn exemples_de_capteurs() {
    exemples("capteurs");
}

/// Capteurs : noms partagés, méthodes, appareils simulés, acquisition,
/// fichiers, courbe, erreurs.
#[test]
fn capteurs_de_bout_en_bout() {
    // Les noms existants gardent leur sens hors des appareils.
    assert_eq!(lignes("ecrire(\"f.txt\", \"bonjour\")\ndist lire(\"f.txt\")"), ["bonjour"]);
    assert_eq!(lignes("quet l <- [1, 2]\nl.vider()\ndist l"), ["[]"]);
    assert_eq!(lignes("savir allumer(x):\n    returnar x * 2\nci fine\ndist allumer(21)"), ["42"]);
    // Types et méthodes.
    assert_eq!(une("type(carte_simulee())"), "carte");
    assert_eq!(une("type(port_serie(\"simule\"))"), "port série");
    let prog = "quet c <- carte_simulee()\nc.allumer(13)\ndist c.lire_numerique(13)\nc.eteindre(13)\ndist c.lire_numerique(13)";
    assert_eq!(lignes(prog), ["vrai", "faux"]);
    // Angles : un nombre est en degrés ; 90° et pi/2 sont des angles.
    let prog = "quet c <- carte_simulee()\nservo(c, 5, 90°)\nservo(c, 6, 90)\nservo(c, 7, pi / 2)\necrire_tension(c, 9, 2.5 V)\ndist c.journal[\"valeur\"]";
    assert_eq!(lignes(prog), ["[90.0, 90.0, 90.0, 0.5]"]);
    // Un port fermé le dit.
    assert!(erreur("quet p <- port_serie(\"simule\")\nfermer(p)\ndist lire_ligne(p)").contains("est fermé"));
    // Acquisition : en-tête, plusieurs lignes, noms, unités, colonne t.
    let prog = "dist acquerir(savir(t): \"temps;valeur\\n\" + texte(t) + \";\" + texte(2 * t), {\"nombre\": 2, \"temps\": \"simule\", \"periode\": 1 s})[\"valeur\"]";
    assert_eq!(lignes(prog), ["[0.0, 2.0]"]);
    assert_eq!(une("acquerir(savir(): \"x;y\", {\"nombre\": 3, \"temps\": \"simule\"}).colonnes"), "[\"t\"]");
    assert_eq!(une("acquerir(savir(t): t, {\"nombre\": 2, \"temps\": \"simule\", \"unites\": [\"s\"]})[\"v\"]"), "[0 s, 0.1 s]");
    assert_eq!(une("acquerir(savir(t): {\"t\": t, \"x\": 1}, {\"nombre\": 2, \"temps\": \"simule\"}).colonnes"), "[\"t\", \"t_appareil\", \"x\"]");
    let prog = "savir f(t):\n    si t > 0:\n        returnar 2 s\n    ci fine\n    returnar 1 m\nci fine\ndist acquerir(f, {\"nombre\": 2, \"temps\": \"simule\"})";
    assert!(erreur(prog).contains("ne se convertit pas"));
    // Fichier CSV et courbe écrits.
    let prog = "quet c <- carte_simulee()\nsimuler(c, \"A0\", savir(t): t)\nquet m <- acquerir(c, {\"nombre\": 3, \"periode\": 1 s, \"temps\": \"simule\", \"en\": \"brut\", \"fichier\": \"m.csv\", \"tracer\": \"m.svg\"})\ndist lire(\"m.csv\").supprimer_espaces()\ndist lire(\"m.svg\").commence_par(\"<svg\")";
    assert_eq!(lignes(prog), ["t (s),A0", "0,0", "1,205", "2,409", "vrai"]);
    // Courbe en direct, sans écran : quelques images, puis la mesure va au bout.
    assert_eq!(une("longueur(acquerir(savir(t): t, {\"duree\": 1 s, \"temps\": \"simule\", \"tracer\": vrai}))"), "11");
    assert_eq!(une("longueur(acquerir(savir(t): t, {\"nombre\": 3, \"periode\": 10 ms, \"tracer\": vrai}))"), "3");
    // Bus I2C simulé, entrées numériques.
    assert_eq!(lignes("quet c <- carte_simulee()\nsimuler_i2c(c, 0x40, savir(r, n): [r, n])\ndist i2c_lire(c, 0x40, 7, 2)"), ["[7, 2]"]);
    assert_eq!(lignes("quet c <- carte_simulee()\nsimuler(c, 4, vrai)\ndist lire_numerique(c, \"D4\")\ndist lire_numerique(c, 5)"), ["vrai", "faux"]);
    // Erreurs claires.
    assert!(erreur("dist lire_numerique(carte_simulee(), 25)").contains("pas de broche 25"));
    assert!(erreur("dist lire_tension(carte_simulee(), \"A7\")").contains("pas d'entrée analogique A7"));
    assert!(erreur("dist servo(carte_simulee(), 9, 200)").contains("entre 0 et 180"));
    assert!(erreur("dist ecrire_pwm(carte_simulee(), 9, 1.5)").contains("entre 0 et 1"));
    assert!(erreur("dist ecrire_pwm(carte_simulee(), 4, 0.5)").contains("ecrire_pwm : la broche 4 n'a pas de PWM"));
    let refus = if cfg!(target_os = "linux") { "n'existe pas" } else { "seulement sous Linux" };
    assert!(erreur("dist port_serie(\"/dev/ttyINEXISTANT\")").contains(refus));
    assert!(erreur("dist mode_broche(carte_simulee(), 3, \"pwn\")").contains("inconnu"));
    assert!(erreur("dist acquerir(savir(t): t, {\"duree\": 1 s, \"temp\": \"simule\"})").contains("« temp » n'existe pas"));
    assert!(erreur("dist acquerir(savir(t): t, {\"periode\": 1 s})").contains("ne finirait pas"));
    let e = erreur("dist acquerir(\"batterie.tension\", {\"nombre\": 2, \"temps\": \"simule\"})");
    assert!(e.contains("temps simulé") || e.contains("pas de capteur"), "{e}");
}
