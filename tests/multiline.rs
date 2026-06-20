//! Tests d'intégration de la pré-fusion des lignes logiques (Fari 2.8).
//!
//! Couvre :
//!  - les en-têtes de blocs multi-lignes (opérateur en fin ou en tête de ligne,
//!    parenthèses ouvertes) ;
//!  - les valeurs/littéraux/appels multi-lignes (`+` en fin, `\` explicite,
//!    littéral liste étalé) ;
//!  - le chaînage de méthodes sur plusieurs lignes (`.methode()` en tête) ;
//!  - les commentaires *inline* (`# …` en fin de ligne, hors chaîne) ;
//!  - la préservation des numéros de ligne après une ligne logique étalée ;
//!  - l'absence de fusion intempestive (cas adverses).

use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

static COUNTER: AtomicU32 = AtomicU32::new(0);

/// Exécute un extrait Fari et renvoie la sortie combinée (stdout + stderr).
fn run(src: &str) -> String {
    let exe = env!("CARGO_BIN_EXE_fari");
    let id = COUNTER.fetch_add(1, Ordering::SeqCst);
    let path = std::env::temp_dir().join(format!("fari_ml_{}_{}.fari", std::process::id(), id));
    std::fs::write(&path, src).expect("écriture du fichier temporaire");

    let output = Command::new(exe)
        .arg(&path)
        .output()
        .expect("échec du lancement du binaire fari");
    let _ = std::fs::remove_file(&path);

    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    )
}

/// Vérifie que la sortie de `src` contient `needle`.
fn assert_out(src: &str, needle: &str) {
    let out = run(src);
    assert!(
        out.contains(needle),
        "attendu « {} » absent\n--- source ---\n{}\n--- sortie ---\n{}",
        needle,
        src,
        out,
    );
}

/// Vérifie que `src` ne lève PAS d'erreur (« Sagrament rompu »).
fn assert_ok(src: &str) {
    let out = run(src);
    assert!(
        !out.contains("Sagrament rompu"),
        "erreur inattendue\n--- source ---\n{}\n--- sortie ---\n{}",
        src,
        out,
    );
}

#[test]
fn entete_si_operateur_en_fin() {
    let src = "quet x <- 5\nquet y <- 12\nsi x > 1 et\n   y < 20:\n  dist \"OK1\"\nci fine\n";
    assert_out(src, "OK1");
}

#[test]
fn entete_si_operateur_en_tete() {
    let src = "quet x <- 5\nquet y <- 12\nsi x > 1\n   et y < 20:\n  dist \"OK2\"\nci fine\n";
    assert_out(src, "OK2");
}

#[test]
fn entete_si_parentheses_ouvertes() {
    let src = "quet x <- 5\nquet y <- 12\nsi (x > 1\n    ou y > 100):\n  dist \"OK3\"\nci fine\n";
    assert_out(src, "OK3");
}

#[test]
fn valeur_addition_multiligne() {
    let src = "quet t <- 5 +\n         12 +\n         3\ndist t\n";
    assert_out(src, "20");
}

#[test]
fn continuation_backslash() {
    let src = "quet z <- 5 \\\n        + 12\ndist z\n";
    assert_out(src, "17");
}

#[test]
fn operateur_binaire_en_tete_de_ligne() {
    // `+` en tête de la ligne de continuation
    assert_out("quet t <- 10\n        + 20\n        + 30\ndist texte(t)\n", "60");
    // `-` en tête
    assert_out("quet x <- 100\n       - 58\ndist texte(x)\n", "42");
    // comparaison en tête
    assert_out("quet c <- 5\n       < 10\ndist texte(c)\n", "vrai");
    // concaténation de chaînes, `+` en tête
    assert_out("quet m <- \"Bon\"\n       + \"jour\"\ndist m\n", "Bonjour");
}

#[test]
fn instruction_unaire_negative_isolee_non_concernee() {
    // Une ligne débutant par un opérateur binaire prolonge la précédente
    // (les instructions unaires isolées `-x` n'ont pas de sens en Fari).
    // Ici on vérifie juste qu'une addition multi-lignes mixte fonctionne.
    let src = "quet a <- 3\nquet r <- a\n        * 2\n        + 1\ndist texte(r)\n";
    assert_out(src, "7");
}

#[test]
fn litteral_liste_dans_entete_de_boucle() {
    let src = "por cadhuna n in [1, 2,\n                  3, 4]:\n  dist n\nci fine\n";
    let out = run(src);
    for v in ["1", "2", "3", "4"] {
        assert!(out.contains(v), "valeur {} absente\n{}", v, out);
    }
}

#[test]
fn chainage_methodes_multiligne() {
    let src = "quet s <- \"  Bonjour  \"\n    .trim()\n    .minuscule()\ndist \"[{s}]\"\n";
    assert_out(src, "[bonjour]");
}

#[test]
fn commentaire_inline() {
    let src = "quet x <- 5   # commentaire ignoré\ndist x\n";
    assert_out(src, "5");
}

#[test]
fn diese_dans_chaine_preserve() {
    let src = "dist \"ceci # n'est pas un commentaire\"\n";
    assert_out(src, "ceci # n'est pas un commentaire");
}

#[test]
fn numero_de_ligne_preserve_apres_multiligne() {
    // Le littéral multi-ligne occupe les lignes 2-3 ; la division par zéro
    // est en ligne 5 et doit être rapportée comme telle.
    let src = "quet a <- 1\nquet b <- [10, 20,\n           30, 40]\nquet c <- 2\ndist (1 / 0)\n";
    assert_out(src, "Ligne 5 ");
}

#[test]
fn entete_sans_deux_points_non_fusionne() {
    // `si vrai` (sans opérateur final) est un en-tête complet : son corps ne
    // doit pas être aspiré dans l'en-tête.
    let src = "si vrai\n  dist \"corps\"\nci fine\n";
    assert_out(src, "corps");
}

#[test]
fn chaine_terminant_par_et_non_fusionnee() {
    let src = "quet mot <- \"et\"\nquet apres <- 7\ndist \"{mot}-{apres}\"\n";
    assert_out(src, "et-7");
}

#[test]
fn instructions_consecutives_non_fusionnees() {
    let src = "quet a <- 10\nquet b <- 20\ndist a + b\n";
    assert_out(src, "30");
    assert_ok("quet a <- 10\nquet b <- 20\ndist a + b\n");
}
