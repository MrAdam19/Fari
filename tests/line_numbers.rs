//! Tests d'intégration des diagnostics : vérifie que les erreurs d'exécution
//! reportent le numéro de ligne ABSOLU du fichier source, y compris à
//! l'intérieur de blocs imbriqués (fonctions, boucles, classes, selon…).
//!
//! Avant Fari 2.7, les sous-parsers de corps de blocs réinitialisaient leur
//! position à 0, si bien qu'une erreur dans un corps reportait une ligne
//! relative au bloc et non au fichier.

use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

static COUNTER: AtomicU32 = AtomicU32::new(0);

/// Exécute un extrait Fari et renvoie la sortie combinée (stdout + stderr).
fn run(src: &str) -> String {
    let exe = env!("CARGO_BIN_EXE_fari");
    let id = COUNTER.fetch_add(1, Ordering::SeqCst);
    let path = std::env::temp_dir().join(format!("fari_ln_{}_{}.fari", std::process::id(), id));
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

/// Vérifie que l'erreur déclenchée par `src` mentionne `Ligne {expected}`.
fn assert_line(src: &str, expected: usize) {
    let out = run(src);
    assert!(
        out.contains(&format!("Ligne {} ", expected)),
        "ligne attendue {} absente du diagnostic\n--- source ---\n{}\n--- sortie ---\n{}",
        expected,
        src,
        out,
    );
}

#[test]
fn erreur_au_premier_niveau() {
    assert_line("quet x <- 1\nquet y <- 2\ndist z\n", 3);
}

#[test]
fn division_par_zero_au_premier_niveau() {
    assert_line("quet a <- 1\nquet b <- 2\nquet c <- 3\ndist a + b\ndist a / 0\n", 5);
}

#[test]
fn erreur_dans_corps_de_fonction() {
    let src = "quet a <- 1\nquet b <- 2\nsavir f():\n  quet z <- 3\n  returnar z / 0\nci fine\ndist f()\n";
    assert_line(src, 5);
}

#[test]
fn erreur_dans_boucle_imbriquee() {
    let src = "quet t <- [1, 2, 3]\nsi vrai:\n  por cadhuna x in t:\n    si x = 2:\n      dist inconnu\n    ci fine\n  ci fine\nci fine\n";
    assert_line(src, 5);
}

#[test]
fn erreur_dans_selon_cas() {
    let src = "quet v <- 2\nselon v:\n  cas 1:\n    dist \"un\"\n  cas 2:\n    dist boom\n  autrement:\n    dist \"?\"\nci fine\n";
    assert_line(src, 6);
}

#[test]
fn erreur_dans_branche_altresi() {
    let src = "quet x <- 9\nsi x = 1:\n  dist \"a\"\naltresi si x = 9:\n  dist zzz\nci fine\n";
    assert_line(src, 5);
}

#[test]
fn erreur_dans_clause_finalement() {
    let src = "assaier:\n  dist \"essai\"\nsi damno e:\n  dist \"attrape\"\nfinalement:\n  dist boom_final\nci fine\n";
    assert_line(src, 6);
}

#[test]
fn erreur_dans_corps_de_lambda() {
    let src = "quet g <- savir(n):\n  returnar n + inconnu\nci fine\ndist g(5)\n";
    assert_line(src, 2);
}

#[test]
fn erreur_dans_methode_de_classe() {
    let src = "archet C:\n  savir __init__(soi):\n    dist \"init\"\n  ci fine\n  savir m(soi):\n    returnar bad_var\n  ci fine\nci fine\nquet o <- nouveau C()\ndist o.m()\n";
    assert_line(src, 6);
}

#[test]
fn erreur_dans_plage_de() {
    let src = "quet total <- 0\nde i <- 1 jusques a 3:\n  total +<- mauvais\nci fine\n";
    assert_line(src, 3);
}

#[test]
fn erreur_de_comprehension_non_iterable() {
    // Avant, l'erreur n'avait pas de ligne du tout.
    assert_line("dist 1\nquet l <- [x por cadhuna x in 5]\n", 2);
    assert_line("dist 1\ndist 2\nquet d <- {x: 1 por cadhuna x in nul}\n", 3);
    let src = "savir f(n):\n  returnar [x * 2 por cadhuna x in n]\nci fine\ndist f([1])\ndist f(5)\n";
    assert_line(src, 2);
}
