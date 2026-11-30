//! Mode interactif et version affichée.

use std::io::Write;
use std::process::{Command, Stdio};

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Ce que le mode interactif affiche pour ces lignes, sans l'accueil.
fn repl(lignes: &str) -> String {
    let mut p = Command::new(env!("CARGO_BIN_EXE_fari"))
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped())
        .spawn().expect("échec du lancement de fari");
    p.stdin.take().unwrap().write_all(lignes.as_bytes()).unwrap();
    let out = p.wait_with_output().unwrap();
    format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr))
}

#[test]
fn le_mode_interactif_affiche_la_vraie_version() {
    let out = repl("");
    assert!(out.lines().next().is_some_and(|l| l.contains(&format!("Fari {VERSION} "))), "{out}");
}

#[test]
fn les_fonctions_donnent_la_vraie_version() {
    let out = repl("dist(fari_version())\ndist(systeme_version())\n");
    assert!(out.contains(&format!("\n{VERSION}\n")), "{out}");
    assert!(out.contains(&format!("Fari {VERSION} (Rust)")), "{out}");
}

#[test]
fn bloc_attendu_jusqua_ci_fine() {
    let out = repl("quet d <- {\"a:b\": 2}\nsi d[\"a:b\"] = 2\ndist(\"dedans\")\nci fine\ndist(\"apres\")\n");
    let (i, j) = (out.find("dedans"), out.find("apres"));
    assert!(i.is_some() && j.is_some() && i < j && !out.contains("rompu"), "{out}");
    let out = repl("quet a <- vrai\nquet b <- faux\nsi a: si b:\ndist(\"non\")\nci fine\ndist(\"fin\")\n");
    assert!(out.contains("fin") && !out.contains("non"), "{out}");
}

#[test]
fn erreur_dans_un_bloc_nexecute_pas_la_suite() {
    let out = repl("si vrai:\nx @ 1\ndist(\"dangereux\")\nci fine\ndist(\"apres\")\n");
    assert!(out.contains("rompu") && out.contains("apres"), "{out}");
    assert!(!out.lines().any(|l| l.trim() == "dangereux"), "{out}");
}
