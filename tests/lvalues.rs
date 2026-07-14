//! Tests d'intégration des cibles d'affectation composées (Fari 2.9).
//!
//! Avant 2.9, seules `var <- v`, `var[i] <- v` et `var.attr <- v` (avec une
//! base identifiant simple) étaient supportées. `obj.attr[i] <- v`,
//! `arr[i][j] <- v`, `d[k][i] <- v`, `obj.a.b <- v` étaient soit silencieusement
//! mal interprétées, soit rejetées. La lecture `obj.attr[i]` était elle aussi
//! cassée (l'indexation était absorbée dans le nom d'attribut).

use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

static COUNTER: AtomicU32 = AtomicU32::new(0);

fn run(src: &str) -> String {
    let exe = env!("CARGO_BIN_EXE_fari");
    let id = COUNTER.fetch_add(1, Ordering::SeqCst);
    let path = std::env::temp_dir().join(format!("fari_lv_{}_{}.fari", std::process::id(), id));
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

const PROLOGUE: &str = "archet C:\n    savir __init__(soi):\n        soi.l <- [1, 2, 3]\n        soi.d <- {\"a\": 1}\n        soi.v <- 0\n    ci fine\nci fine\nquet c <- nouveau C()\n";

#[test]
fn lecture_index_attribut() {
    assert_out(&format!("{}dist texte(c.l[2])\n", PROLOGUE), "2");
}

#[test]
fn lecture_slice_attribut() {
    assert_out(&format!("{}dist texte(c.l[1..2])\n", PROLOGUE), "[1, 2]");
}

#[test]
fn ecriture_index_attribut_liste() {
    assert_out(&format!("{}c.l[2] <- 99\ndist texte(c.l)\n", PROLOGUE), "[1, 99, 3]");
}

#[test]
fn ecriture_cle_attribut_dict() {
    assert_out(&format!("{}c.d[\"a\"] <- 42\ndist texte(c.d)\n", PROLOGUE), "{a: 42}");
}

#[test]
fn augmente_index_attribut() {
    assert_out(&format!("{}c.l[1] +<- 100\ndist texte(c.l)\n", PROLOGUE), "[101, 2, 3]");
}

#[test]
fn ecriture_index_imbrique() {
    let src = "quet m <- [[1, 2], [3, 4]]\nm[2][1] <- 77\ndist texte(m)\n";
    assert_out(src, "[[1, 2], [77, 4]]");
}

#[test]
fn augmente_index_imbrique() {
    let src = "quet m <- [[1, 2], [3, 4]]\nm[1][2] +<- 1000\ndist texte(m)\n";
    assert_out(src, "[[1, 1002], [3, 4]]");
}

#[test]
fn ecriture_dict_puis_index() {
    let src = "quet d <- {\"liste\": [0, 0, 0]}\nd[\"liste\"][2] <- 8\ndist texte(d)\n";
    assert_out(src, "{liste: [0, 8, 0]}");
}

#[test]
fn ecriture_attribut_imbrique() {
    let src = format!("{}quet b <- nouveau C()\nc.v <- b\nc.v.v <- 42\ndist texte(c.v.v)\n", PROLOGUE);
    assert_out(&src, "42");
}

#[test]
fn mutation_profonde_attribut_index_attribut() {
    let src = format!(
        "{}c.l <- [nouveau C(), nouveau C()]\nc.l[2].v <- 1234\ndist texte(c.l[2].v)\n",
        PROLOGUE
    );
    assert_out(&src, "1234");
}

#[test]
fn methode_puis_index() {
    let src = format!("{}dist texte(c.l[3])\n", PROLOGUE);
    assert_out(&src, "3");
}

#[test]
fn index_puis_methode() {
    let src = "quet mots <- [\"bonjour\", \"monde\"]\ndist mots[1].majuscule()\n";
    assert_out(src, "BONJOUR");
}

// ─── Affectation de tranche (Fari 2.13) ──────────────────────────────────

#[test]
fn tranche_remplace_taille_variable() {
    // Splice simple : le remplacement peut grossir la liste.
    let src = "quet l <- [1, 2, 3, 4, 5]\nl[2..4] <- [20, 30, 40]\ndist texte(l)\n";
    assert_out(src, "[1, 20, 30, 40, 5]");
}

#[test]
fn tranche_splice_retrecit() {
    let src = "quet l <- [1, 2, 3, 4, 5]\nl[2..4] <- [99]\ndist texte(l)\n";
    assert_out(src, "[1, 99, 5]");
}

#[test]
fn tranche_suppression_rhs_vide() {
    let src = "quet l <- [1, 2, 3, 4, 5]\nl[2..4] <- []\ndist texte(l)\n";
    assert_out(src, "[1, 5]");
}

#[test]
fn tranche_etendue_avec_pas() {
    let src = "quet l <- [0, 0, 0, 0, 0]\nl[1..5 pas 2] <- [10, 20, 30]\ndist texte(l)\n";
    assert_out(src, "[10, 0, 20, 0, 30]");
}

#[test]
fn tranche_bornes_negatives() {
    let src = "quet l <- [1, 2, 3, 4, 5]\nl[-3..-1] <- [8, 9]\ndist texte(l)\n";
    assert_out(src, "[1, 2, 8, 9]");
}

#[test]
fn tranche_bornes_implicites() {
    let src = "quet l <- [1, 2, 3, 4]\nl[3..] <- [30]\ndist texte(l)\n";
    assert_out(src, "[1, 2, 30]");
}

#[test]
fn tranche_rhs_texte_itere_chars() {
    let src = "quet l <- [1, 2, 3]\nl[1..3] <- \"XY\"\ndist texte(l)\n";
    assert_out(src, "[\"X\", \"Y\"]");
}

#[test]
fn tranche_sur_attribut() {
    // Cible composée : obj.attr[a..b] <- val (mutation via Rc partagé).
    let src = format!("{}c.l[1..2] <- [8, 9, 10]\ndist texte(c.l)\n", PROLOGUE);
    assert_out(&src, "[8, 9, 10, 3]");
}

#[test]
fn tranche_etendue_taille_incoherente_erreur() {
    let src = "quet l <- [1, 2, 3, 4, 5]\nl[1..5 pas 2] <- [1, 2]\ndist texte(l)\n";
    assert_out(src, "3 élément(s) attendu(s), 2 fourni(s)");
}

#[test]
fn tranche_sur_texte_reconstruit_et_reaffecte() {
    // Le texte est immuable : l'affectation de tranche reconstruit la chaîne
    // entière puis la réaffecte à la variable (au lieu de muter en place
    // comme une liste). Le RHS est aplati en caractères (ici via to_iter sur
    // une liste : chaque élément affiché → un caractère).
    let src = "quet s <- \"abc\"\ns[1..2] <- [1]\ndist s\n";
    assert_out(src, "1c");
}

#[test]
fn tranche_etendue_sur_texte_taille_imposee_erreur() {
    let src = "quet s <- \"abcdef\"\ns[1..5 pas 2] <- \"AC\"\n";
    assert_out(src, "caractère(s) attendu(s)");
}

#[test]
fn tranche_sur_texte_cible_non_reassignable_erreur() {
    let src = "savir f(): rendre \"abc\"\nf()[1..2] <- \"X\"\n";
    assert_out(src, "non réassignable");
}
