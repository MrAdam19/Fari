//! Mathématiques : nombres exacts, notation, calcul formel, matrices,
//! analyse numérique, probabilités, courbes — de bout en bout, en lançant le
//! binaire `fari` sur de petits programmes.

use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

static COMPTEUR: AtomicU32 = AtomicU32::new(0);

fn dossier() -> std::path::PathBuf {
    let id = COMPTEUR.fetch_add(1, Ordering::SeqCst);
    let d = std::env::temp_dir().join(format!("fari_maths_{}_{}", std::process::id(), id));
    std::fs::create_dir_all(&d).expect("dossier temporaire");
    d
}

/// (sortie, erreurs, succès)
fn lancer_dans(d: &std::path::Path, src: &str) -> (String, String, bool) {
    let chemin = d.join("essai.fari");
    std::fs::write(&chemin, src).expect("écriture du programme");
    let sortie = Command::new(env!("CARGO_BIN_EXE_fari"))
        .arg(&chemin)
        .current_dir(d)
        .env("FARI_JEU_SANS_FENETRE", "1")
        .output()
        .expect("lancement de fari");
    (
        String::from_utf8_lossy(&sortie.stdout).into_owned(),
        String::from_utf8_lossy(&sortie.stderr).into_owned(),
        sortie.status.success(),
    )
}

/// Lignes affichées ; échoue si le programme échoue.
fn lignes(src: &str) -> Vec<String> {
    let d = dossier();
    let (out, err, ok) = lancer_dans(&d, src);
    let _ = std::fs::remove_dir_all(&d);
    assert!(ok, "le programme a échoué :\n{src}\n--- erreurs ---\n{err}\n--- sortie ---\n{out}");
    out.lines().map(str::to_string).collect()
}

/// Chaque ligne `expr => attendu` : `dist expr` doit afficher `attendu`.
#[track_caller]
fn verifier(prelude: &str, cas: &[(&str, &str)]) {
    let mut src = String::from(prelude);
    src.push('\n');
    for (e, _) in cas { src.push_str(&format!("dist {e}\n")); }
    let obtenu = lignes(&src);
    assert_eq!(obtenu.len(), cas.len(), "nombre de lignes :\n{}", obtenu.join("\n"));
    for ((e, attendu), o) in cas.iter().zip(&obtenu) {
        assert_eq!(o, attendu, "dist {e}");
    }
}

/// Message d'erreur du programme (qui doit échouer).
fn erreur(src: &str) -> String {
    let d = dossier();
    let (out, err, ok) = lancer_dans(&d, src);
    let _ = std::fs::remove_dir_all(&d);
    assert!(!ok, "le programme aurait dû échouer :\n{src}\n{out}");
    err + &out
}

#[test]
fn compatibilite_des_nombres() {
    // Ce qui existait ne change pas.
    verifier("", &[
        ("7 / 2", "3.5"),
        ("1 / 3", "0.3333333333"),
        ("7 // 2", "3"),
        ("-7 // 2", "-4"),
        ("-7 % 3", "2"),
        ("2 ** 10", "1024"),
        ("2 ** -1", "0.5"),
        ("2.5 * 2", "5.0"),
        ("\"a\" + \"b\"", "ab"),
        ("[1, 2] + [3]", "[1, 2, 3]"),
        ("[0] * 3", "[0, 0, 0]"),
        ("type(3)", "entier"),
        ("sqrt(16)", "4.0"),
        ("10 == 10.0", "vrai"),
        ("1 < 2.5", "vrai"),
    ]);
}

#[test]
fn anciennes_fonctions_inchangees() {
    // Les noms d'avant gardent leur sens sur des nombres et des listes.
    verifier("", &[
        ("puissance(2, 10)", "1024.0"),
        ("pow(2, 0.5)", "1.4142135624"),
        ("sin(0)", "0.0"),
        ("cos(0)", "1.0"),
        ("ln(1)", "0.0"),
        ("log(100)", "2.0"),
        ("arrondir(2.567, 2)", "2.57"),
        ("plancher(2.7)", "2"),
        ("abs(-3)", "3"),
        ("est_entier(2.0)", "faux"),
        ("determinant([[1, 2], [3, 4]])", "-2.0"),
        ("inverse_matrice([[2, 0], [0, 4]])", "[[0.5, 0.0], [0.0, 0.25]]"),
        ("matrice_transposee([[1, 2], [3, 4]])", "[[1.0, 3.0], [2.0, 4.0]]"),
        ("matrice_identite(2)", "[[1.0, 0.0], [0.0, 1.0]]"),
        ("produit_scalaire([1, 2], [3, 4])", "11.0"),
        ("norme_matrice([3, 4])", "5.0"),
        ("reduire([1, 2, 3], savir(a, b): a + b, 0)", "6"),
        ("bisection(1, 3)", "2.0"),
        ("factorielle(20)", "2432902008176640000"),
        // fraction() rend un vrai nombre ; l'ancienne API suit.
        ("fraction_ajouter(fraction(1, 2), fraction(1, 3))", "5/6"),
        ("fraction_ajouter({\"num\": 1, \"den\": 2}, ⅓)", "5/6"),
        ("fraction(3, 4)[\"num\"]", "3"),
        ("fraction_den(fraction(3, 4))", "4"),
        ("fraction_texte(¾)", "3/4"),
        ("fraction_nombre(¾)", "0.75"),
    ]);
}

#[test]
fn entiers_sans_limite() {
    verifier("", &[
        ("2 ** 100", "1267650600228229401496703205376"),
        ("9223372036854775807 + 1", "9223372036854775808"),
        ("-9223372036854775807 - 2", "-9223372036854775809"),
        ("123456789012345678901234567890 * 2", "246913578024691357802469135780"),
        ("factorielle(25)", "15511210043330985984000000"),
        ("25!", "15511210043330985984000000"),
        ("(2 ** 64) // 3", "6148914691236517205"),
        ("(2 ** 64) % 7", "2"),
        ("type(2 ** 70)", "entier"),
        ("2 ** 70 > 2 ** 69", "vrai"),
        ("(2 ** 70) / (2 ** 69)", "2.0"),
        ("0xFF + 0b1010 + 0o17", "280"),
        ("1_000_000 + 1", "1000001"),
        ("fibonacci(100)", "354224848179261915075"),
    ]);
}

#[test]
fn fractions_exactes() {
    verifier("", &[
        ("fraction(1, 3) + fraction(1, 6)", "1/2"),
        ("½ + ⅓ + ¼", "13/12"),
        ("2¾", "11/4"),
        ("fraction(6, 4)", "3/2"),
        ("fraction(4, 2)", "2"),
        ("type(½)", "fraction"),
        ("½ ** 3", "1/8"),
        ("fraction(2, 3) * 3", "2"),
        ("½ + 0.25", "0.75"),
        ("½ < ⅔", "vrai"),
        ("½ == 0.5", "vrai"),
        ("numerateur(⅔)", "2"),
        ("denominateur(⅔)", "3"),
        ("approx(fraction(1, 8))", "0.125"),
        ("-¾", "-3/4"),
    ]);
}

#[test]
fn racines_constantes_et_complexes() {
    verifier("", &[
        ("√8", "2√2"),
        ("√12 + √27", "5√3"),
        ("∛54", "3∛2"),
        ("√16", "4"),
        ("√-4", "2i"),
        ("sin(π/6)", "1/2"),
        ("cos(π/4)", "√2/2"),
        ("ln(e³)", "3"),
        ("(1 + 2i)(3 - i)", "5 + 5i"),
        ("i²", "-1"),
        ("e^(i·π)", "-1"),
        ("module(3 + 4i)", "5"),
        ("approx(π, 30)", "3.14159265358979323846264338328"),
        ("approx(√2, 20)", "1.4142135623730950488"),
        ("approx(e, 15)", "2.71828182845905"),
        ("approx(π)", "3.1415926536"),
        ("pi()", "3.1415926536"),
    ]);
}

#[test]
fn notation_mathematique() {
    verifier("quet x <- 3\nquet n <- 5", &[
        ("2x", "6"),
        ("2x²", "18"),
        ("x³ - 2x + 1", "22"),
        ("1/2x", "0.1666666667"),
        ("3(x + 1)", "12"),
        ("(x + 1)(x - 1)", "8"),
        ("x^2", "9"),
        ("2^3^2", "512"),
        ("|x - 10|", "7"),
        ("⌊fraction(7, 2)⌋ + ⌈fraction(7, 2)⌉", "7"),
        ("⌊3.7⌋", "3"),
        ("n!", "120"),
        ("x ≤ 3 ∧ x ≠ 4", "vrai"),
        ("x ∈ [1, 2, 3]", "vrai"),
        ("x ∉ [1, 2]", "vrai"),
        ("6 ÷ 4", "1.5"),
        ("2 · 3 − 1", "5"),
        ("180°", "π"),
        ("sin(30°)", "1/2"),
        ("x⁻¹", "0.3333333333"),
    ]);
}

#[test]
fn calcul_formel() {
    verifier("symboles x, y, k, n", &[
        ("developper((x + 1)³)", "x³ + 3x² + 3x + 1"),
        ("factoriser(x⁴ - 1)", "(x - 1)(x + 1)(x² + 1)"),
        ("factoriser(x² - y²)", "(x - y)(x + y)"),
        ("simplifier(sin(x)² + cos(x)²)", "1"),
        ("deriver(x³ - 3x + 1, x)", "3x² - 3"),
        ("deriver(x³, x, 2)", "6x"),
        ("deriver(x·e^x, x)", "(x + 1)·e^x"),
        ("deriver(ln(x)/x, x)", "(1 - ln(x))/x²"),
        ("integrer(x², x)", "x³/3"),
        ("integrer(x·e^x, x)", "(x - 1)·e^x"),
        ("integrer(1/(x² + 1), x)", "atan(x)"),
        ("integrale(x², x, 0, 1)", "1/3"),
        ("integrale(e^(-x), x, 0, ∞)", "1"),
        ("limite(1/x, x, 0, \"+\")", "∞"),
        ("limite(1/x, x, 0, \"-\")", "-∞"),
        ("latex((x² + 1)/(x - 1))", "\\frac{x^{2} + 1}{x - 1}"),
        ("latex(-(x + 1))", "-x - 1"),
        ("limite(sin(x)/x, x, 0)", "1"),
        ("limite((1 + 1/n)^n, n, ∞)", "e"),
        ("taylor(e^x, x, 0, 3)", "x³/6 + x²/2 + x + 1"),
        ("factoriser(somme(k², k, 1, n))", "n·(n + 1)(2n + 1)/6"),
        ("somme(1/k², k, 1, ∞)", "π²/6"),
        ("resoudre(x² - 5x + 6 == 0, x)", "[2, 3]"),
        ("resoudre(e^x == 3, x)", "[ln(3)]"),
        ("resoudre(x³ == 2, x)", "[∛2]"),
        ("resoudre(x⁴ == 16, x)", "[-2, 2]"),
        ("resoudre(x³ == -8, x, {\"complexes\": vrai})", "[-2, 1 - √3·i, 1 + √3·i]"),
        ("developper((x + y)³)", "x³ + 3x²y + 3x·y² + y³"),
        ("resoudre([x + y == 3, x - y == 1], [x, y])", "[{x: 2, y: 1}]"),
        ("tangente_courbe(x³ - 3x + 1, x, 0)", "1 - 3x"),
    ]);
}

#[test]
fn inequations_et_intervalles() {
    verifier("symboles x", &[
        ("x² < 4", "x² < 4"),
        ("type(x ≥ 1)", "inequation"),
        ("resoudre(x² < 4, x)", "]-2 ; 2["),
        ("resoudre(x² - 5x + 6 ≥ 0)", "]-∞ ; 2] ∪ [3 ; +∞["),
        ("resoudre((x - 1)/(x + 2) ≤ 0, x)", "]-2 ; 1]"),
        ("resoudre(1/x > 1, x)", "]0 ; 1["),
        ("resoudre(ln(x) < 1, x)", "]0 ; e["),
        ("resoudre(√(x - 1) ≥ 2, x)", "[5 ; +∞["),
        ("resoudre(e^x > 3, x)", "]ln(3) ; +∞["),
        ("resoudre(|x - 1| < 2, x)", "]-1 ; 3["),
        ("resoudre(x² > 0, x)", "ℝ ∖ {0}"),
        ("resoudre(x² + 1 > 0, x)", "ℝ"),
        ("resoudre(x² < 0, x)", "∅"),
        ("resoudre([x > 0, x² < 9], x)", "]0 ; 3["),
        ("(x < 3)(2)", "vrai"),
        ("2 ∈ resoudre(x² ≤ 4, x)", "vrai"),
        ("√5 ∈ resoudre(x² ≤ 4, x)", "faux"),
        ("intervalle(0, 1, \"[[\")", "[0 ; 1["),
        ("intervalle(-∞, 2, \"]]\")", "]-∞ ; 2]"),
        ("union(intervalle(0, 1, \"[]\"), intervalle(2, 3, \"]]\"))", "[0 ; 1] ∪ ]2 ; 3]"),
        ("intersection(intervalle(0, 5, \"[]\"), intervalle(3, 8, \"][\"))", "]3 ; 5]"),
        ("complementaire(intervalle_reel(0, 1))", "]-∞ ; 0[ ∪ ]1 ; +∞["),
        ("intervalle(-∞, 0, \"]]\")", "]-∞ ; 0]"),
        // Sans crochets : la plage d'entiers d'avant.
        ("intervalle(2, 5)", "[2, 3, 4]"),
        ("type(intervalle_reel(0, 1))", "intervalle"),
    ]);
    // Une inéquation à inconnues n'est ni vraie ni fausse.
    assert!(erreur("symboles x\nsi x < 3:\n    dist 1\nci fine").contains("ni vrai ni faux"));
    assert!(erreur("symboles x\ndist resoudre(sin(x) < ½, x)").contains("trigonométrique"));
}

#[test]
fn expressions_comme_fonctions() {
    verifier("symboles x\nquet f <- x² + 1\nsavir g(t):\n    returnar t * 2\nci fine", &[
        ("f", "x² + 1"),
        ("f(3)", "10"),
        ("f(½)", "5/4"),
        ("type(f)", "expression"),
        ("type(x == 1)", "equation"),
        ("x == 1", "x = 1"),
        ("substituer(f, x, 2)", "5"),
        // Une fonction Fari se dérive, s'intègre en l'inconnue donnée.
        ("deriver(g, x)", "2"),
        ("integrer(g, x)", "x²"),
        ("zeros(savir(t): t ** 3 - t, -2, 2)", "[-1.0, 0.0, 1.0]"),
        ("f(x + 1)", "(x + 1)² + 1"),
        ("developper(f(x + 1))", "x² + 2x + 2"),
        ("evaluer(f, {\"x\": 0.5})", "1.25"),
    ]);
}

#[test]
fn matrices_exactes() {
    let prelude = "quet A <- matrice([[2, 1, 0], [1, 3, 1], [0, 1, 2]])";
    verifier(prelude, &[
        ("det(A)", "8"),
        ("trace(A)", "7"),
        ("rang(A)", "3"),
        ("valeurs_propres(A)", "[1, 2, 4]"),
        ("A·A⁻¹ == identite(3)", "vrai"),
        ("Aᵀ == A", "vrai"),
        ("resoudre(A, vecteur(1, 2, 3))", "(1/2, 0, 3/2)"),
        ("A[2, 3]", "1"),
        ("A[1]", "(2, 1, 0)"),
        ("vecteur(1, 0, 0) × vecteur(0, 1, 0)", "(0, 0, 1)"),
        ("vecteur(1, 2, 3) · vecteur(4, 5, 6)", "32"),
        ("norme(vecteur(3, 4))", "5"),
        ("(matrice([[1, 1], [1, 0]]) ** 50)[1, 2]", "12586269025"),
        ("noyau(matrice([[1, 2, 3], [4, 5, 6], [7, 8, 9]]))", "[(1, -2, 1)]"),
        ("type(A)", "matrice"),
        ("type(vecteur(1, 2))", "vecteur"),
    ]);
    // Parcours : lignes d'une matrice, coefficients d'un vecteur.
    let l = lignes("quet M <- matrice([[1, 2], [3, 4]])\npor cadhuna l in M:\n    dist l\nci fine\ndist longueur(M)\ndist longueur(vecteur(1, 2, 3))\ndist somme(vecteur(1, 2, 3))");
    assert_eq!(l, ["(1, 2)", "(3, 4)", "2", "3", "6"]);
    let l = lignes("dist matrice([[1, 20], [3, 4]])");
    assert_eq!(l, ["⎡ 1 20 ⎤", "⎣ 3  4 ⎦"]);
    // Référence partagée, comme les listes ; modification par indice.
    verifier("quet M <- identite(2)\nquet N <- M\nN[1, 2] <- 5", &[("M[1, 2]", "5")]);
}

#[test]
fn matrices_symboliques() {
    verifier("symboles a, b\nquet M <- matrice([[a, b], [b, a]])", &[
        ("factoriser(det(M))", "(a - b)(a + b)"),
        ("valeurs_propres(M)", "[a - b, a + b]"),
    ]);
}

#[test]
fn arithmetique() {
    verifier("", &[
        ("est_premier(2 ** 61 - 1)", "vrai"),
        ("est_premier(2 ** 61 + 1)", "faux"),
        ("factoriser(360)", "2³·3²·5"),
        ("facteurs_premiers(360)", "[[2, 3], [3, 2], [5, 1]]"),
        ("pgcd(84, 120)", "12"),
        ("ppcm(84, 120)", "840"),
        ("phi(100)", "40"),
        ("premiers(30)", "[2, 3, 5, 7, 11, 13, 17, 19, 23, 29]"),
        ("inverse_modulaire(3, 7)", "5"),
        ("puissance_modulaire(2, 100, 1000007)", "698635"),
        ("binomial(52, 5)", "2598960"),
        ("restes_chinois([2, 3, 2], [3, 5, 7])", "[23, 105]"),
    ]);
}

#[test]
fn analyse_numerique() {
    verifier("savir f(t):\n    returnar t * t - 2\nci fine", &[
        ("arrondir(zero(f, 0, 2), 9)", "1.414213562"),
        ("arrondir(integrale_numerique(savir(t): t * t, 0, 1), 9)", "0.333333333"),
        ("arrondir(derivee_numerique(savir(t): t ** 3, 2), 6)", "12.0"),
        ("arrondir(minimiser(savir(t): (t - 1) ** 2, -5, 5)[\"x\"], 5)", "1.0"),
    ]);
}

#[test]
fn probabilites() {
    verifier("", &[
        ("binomiale_proba(3, 10, ½)", "15/128"),
        ("binomiale_repartition(3, 10, ½)", "11/64"),
        ("hypergeometrique_proba(1, 10, 3, 2)", "7/15"),
        ("arrondir(normale_repartition(1.96), 4)", "0.975"),
        ("arrondir(normale_quantile(0.975), 4)", "1.96"),
        ("arrondir(student_quantile(0.975, 10), 4)", "2.2281"),
        ("longueur(alea_normale(0, 1, 50))", "50"),
    ]);
}

#[test]
fn courbes_en_fichiers() {
    let d = dossier();
    let src = r#"
symboles x
figure({"titre": "Essai"})
courbe([sin(x), cos(x)], -π, π)
nuage([1, 2, 3], [1, 4, 9])
histogramme([1, 2, 2, 3, 3, 3], 3)
dist enregistrer_figure("figure.png")
dist enregistrer_figure("figure.svg")
tracer(1/x, -2, 2, {"fichier": "pole.png"})
dist "fin"
"#;
    let (out, err, ok) = lancer_dans(&d, src);
    assert!(ok, "{err}{out}");
    assert_eq!(out.lines().collect::<Vec<_>>(), ["figure.png", "figure.svg", "fin"]);
    let png = std::fs::read(d.join("figure.png")).expect("figure.png");
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    assert!(std::fs::metadata(d.join("pole.png")).expect("pole.png").len() > 1000);
    let svg = std::fs::read_to_string(d.join("figure.svg")).expect("figure.svg");
    assert!(svg.starts_with("<svg") && svg.trim_end().ends_with("</svg>"));
    assert!(svg.contains("Essai") && svg.contains("<polyline") && svg.contains("<circle"));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn erreurs_claires() {
    assert!(erreur("dist fraction(1, 0)").contains("zéro"));
    assert!(erreur("dist det(matrice([[1, 2, 3], [4, 5, 6]]))").contains("carrée"));
    assert!(erreur("dist matrice([[1, 2], [2, 4]])⁻¹").to_lowercase().contains("inversible"));
    assert!(erreur("dist enregistrer_figure(\"vide.png\")").contains("vide"));
    assert!(erreur("dist approx(π, 0)").contains("approx"));
    assert!(erreur("quet x <- 1_").contains("Nombre invalide"));
    assert!(erreur("dist identite(2)[0, 0]").contains("commencent à 1"));
}
