//! Tests d'intégration du traitement Unicode (Fari 2.11).
//!
//! Avant 2.11, plusieurs fonctions du parser traitaient la source octet par
//! octet (`bytes[i] as char`) et reconstruisaient des chaînes ainsi, ce qui
//! double-encodait l'UTF-8 non-ASCII (`é` → `Ã©`). Conséquences : `longueur`
//! fausse, mojibake à l'affichage, concaténation de littéraux accentués cassée,
//! identifiants accentués rejetés. Crucial pour un langage en vieux français.

use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

static COUNTER: AtomicU32 = AtomicU32::new(0);

fn run(src: &str) -> String {
    let exe = env!("CARGO_BIN_EXE_fari");
    let id = COUNTER.fetch_add(1, Ordering::SeqCst);
    let path = std::env::temp_dir().join(format!("fari_uni_{}_{}.fari", std::process::id(), id));
    std::fs::write(&path, src).expect("écriture du fichier temporaire");
    let output = Command::new(exe).arg(&path).output().expect("échec du lancement de fari");
    let _ = std::fs::remove_file(&path);
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    )
}

fn assert_out(src: &str, needle: &str) {
    let out = run(src);
    assert!(
        out.contains(needle),
        "attendu « {} » absent\n--- source ---\n{}\n--- sortie ---\n{}",
        needle, src, out,
    );
}

#[test]
fn longueur_compte_les_caracteres() {
    assert_out("dist longueur(\"château\")\n", "7");
    assert_out("dist longueur(\"é\")\n", "1");
}

#[test]
fn affichage_sans_mojibake() {
    assert_out("dist \"Voilà déjà : œuf, café, élève\"\n", "Voilà déjà : œuf, café, élève");
}

#[test]
fn concatenation_de_litteraux_accentues() {
    assert_out("dist \"Voilà \" + \"déjà\"\n", "Voilà déjà");
    assert_out("dist \"é\" + \"!\"\n", "é!");
}

#[test]
fn indexation_unicode() {
    // base-1 : "café"[4] == 'é'
    assert_out("dist \"café\"[4]\n", "é");
}

#[test]
fn slicing_unicode() {
    assert_out("dist \"château\"[1..4]\n", "chât");
}

#[test]
fn interpolation_accentuee() {
    assert_out("quet m <- \"château\"\ndist \"{m} a {longueur(m)} lettres\"\n", "château a 7 lettres");
}

#[test]
fn majuscule_accentuee() {
    assert_out("dist \"château\".majuscule()\n", "CHÂTEAU");
}

#[test]
fn foreach_caracteres_accentues() {
    let out = run("por cadhuna c in \"été\":\n    dist c\nci fine\n");
    assert!(out.contains("é") && out.contains("t"), "caractères accentués absents:\n{}", out);
}

#[test]
fn identifiants_accentues() {
    assert_out("quet clé <- 42\nquet étape <- 3\ndist texte(clé + étape)\n", "45");
}

#[test]
fn fonction_au_nom_accentue() {
    assert_out("savir doublé(n):\n    rendre n * 2\nci fine\ndist texte(doublé(21))\n", "42");
}

#[test]
fn tri_de_chaines_accentuees() {
    assert_out("dist texte(trier([\"œuf\", \"pâté\", \"crème\"]))\n", "crème");
}
