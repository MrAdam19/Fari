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

#[test]
fn charger_n_affiche_pas_chargé_si_le_fichier_echoue() {
    // Régression : `:charger` annonçait « chargé » même après une erreur.
    let dir = std::env::temp_dir();
    let mauvais = dir.join(format!("fari_charger_ko_{}.fari", std::process::id()));
    let bon = dir.join(format!("fari_charger_ok_{}.fari", std::process::id()));
    std::fs::write(&mauvais, "dist entier(\"abc\")\n").unwrap();
    std::fs::write(&bon, "quet x <- 1\n").unwrap();
    let ko = repl(&format!(":charger {}\n", mauvais.display()));
    let ok = repl(&format!(":charger {}\n", bon.display()));
    let _ = std::fs::remove_file(&mauvais);
    let _ = std::fs::remove_file(&bon);
    assert!(!ko.contains("chargé."), "{ko}");
    assert!(ko.contains("Sagrament rompu"), "{ko}");
    assert!(ok.contains("chargé."), "{ok}");
}

#[test]
fn types_d_une_entree_a_l_autre() {
    let max = "9223372036854775807";
    // Variable typée dans une entrée : le calcul de l'entrée suivante est
    // sur 64 bits, et une affectation d'un autre type est refusée.
    let out = repl(&format!("quet a: entier <- {max}\ndist a + 1\na <- \"texte\"\ndist a - 1\n"));
    assert!(out.contains("Dépassement"), "{out}");
    assert!(out.contains("entier"), "{out}");
    assert!(out.contains(&format!("{}\n", 9223372036854775806u64)), "{out}");
    // `:vider` oublie les types avec les variables.
    let out = repl(&format!("quet a: entier <- {max}\n:vider\nquet a <- {max}\ndist a + 1\n"));
    assert!(out.contains("9223372036854775808") && !out.contains("Dépassement"), "{out}");
    // Une entrée qui échoue ne laisse pas de type : sa variable est
    // peut-être restée l'ancienne.
    let out = repl(&format!("quet b <- {max}\nquet b: entier <- 1 / 0\ndist b + 1\n"));
    assert!(out.contains("Division par zéro") && out.contains("9223372036854775808") && !out.contains("Dépassement"), "{out}");
    // Fonction au résultat typé, appelée dans une autre entrée.
    let out = repl(&format!("savir f() rend entier:\nrendre {max}\nci fine\ndist f() + 1\n"));
    assert!(out.contains("Dépassement"), "{out}");
}
