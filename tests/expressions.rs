//! Expressions que le parser d'avant 2.25 refusait ou lisait de travers,
//! vérifiées de bout en bout (lecture puis exécution).

use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

static COUNTER: AtomicU32 = AtomicU32::new(0);

fn run(src: &str) -> String {
    let id = COUNTER.fetch_add(1, Ordering::SeqCst);
    let path = std::env::temp_dir().join(format!("fari_expr_{}_{}.fari", std::process::id(), id));
    std::fs::write(&path, src).expect("écriture du fichier temporaire");
    let out = Command::new(env!("CARGO_BIN_EXE_fari")).arg(&path).output().expect("échec du lancement de fari");
    let _ = std::fs::remove_file(&path);
    format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr))
}

/// La sortie complète du programme, ligne par ligne.
#[track_caller]
fn sortie(src: &str, attendu: &[&str]) {
    let out = run(src);
    assert_eq!(out.lines().collect::<Vec<_>>(), attendu, "source :\n{src}");
}

#[track_caller]
fn erreur(src: &str, morceau: &str) {
    let out = run(src);
    assert!(out.contains("Sagrament rompu") && out.contains(morceau), "source :\n{src}\nsortie :\n{out}");
}

#[test]
fn multiplications_divisions_modulos_melanges() {
    sortie("dist(10 // 2 * 5)\ndist(10 % 4 * 3)\ndist(2 * 7 // 4)\ndist(100 // 7 % 4 * 2)\n", &["25", "6", "3", "4"]);
}

#[test]
fn parentheses_et_crochets_dans_un_texte() {
    sortie("dist(\")\")\ndist(\"(\")\ndist(longueur(\"a)b(\"))\n", &[")", "(", "4"]);
    sortie("quet d <- {\"]\": 1, \"[\": 2}\ndist(d[\"]\"] + d[\"[\"])\n", &["3"]);
}

#[test]
fn guillemet_echappe_suivi_dune_virgule() {
    sortie("dist(\"dit \\\"a, b\\\"\")\n", &["dit \"a, b\""]);
}

#[test]
fn nom_finissant_par_e_moins_un_nombre() {
    sortie("quet x1e <- 8\ndist(x1e-5)\n", &["3"]);
}

#[test]
fn methode_sur_une_instance_neuve() {
    sortie("archet A:\n  savir __init__(soi, n):\n    soi.n <- n\n  ci fine\n  savir double(soi):\n    returnar soi.n * 2\n  ci fine\nci fine\n\
            dist(nouveau A(21).double())\nquet a <- nouveau A(1)\na.n +<- nouveau A(4).double()\ndist(a.n)\n", &["42", "9"]);
}

#[test]
fn lambda_dont_le_corps_commence_comme_dist() {
    sortie("quet distance <- 3\nquet f <- savir(x): distance * x\ndist(f(4))\n", &["12"]);
}

#[test]
fn moins_reste_plus_fort_que_plus() {
    sortie("quet n <- 5\ndist(\"reste : \" + n - 1)\n", &["reste : 4"]);
}

#[test]
fn json_litteral_dans_un_texte() {
    sortie("dist('{{\"type\": \"Follow\"}}')\n", &["{\"type\": \"Follow\"}"]);
}

#[test]
fn erreurs_expliquees() {
    erreur("dist(1 < 2 < 3)\n", "enchaînées");
    erreur("dist(\"il dit \"oui\" fort\")\n", "écrire \\\"");
    erreur("dist('l'eau')\n", "écrire \\'");
    erreur("quet x <- {1, 2}\n", "clé: valeur");
    erreur("dist(\"{\")\n", "non fermée");
    erreur("dist('{\"cle\": 1}')\n", "écrire « {{ »");
    erreur("quet x <- \"abc\n", "Chaîne non fermée");
    erreur("dist(1_)\n", "Nombre invalide");
    // 2x est un produit : x doit exister.
    erreur("dist(2x)\n", "'x' inconnue");
}

#[test]
fn le_numero_de_ligne_reste_juste() {
    erreur("quet a <- 1\n\n\ndist(a @ 2)\n", "Ligne 4");
}

#[test]
fn imbrication_extreme_refusee_sans_plantage() {
    for (u, fin) in [("(", ""), ("[x por cadhuna x in ", ""), ("si a: ", "dist 1"), ("savir(x): returnar ", "1")] {
        erreur(&format!("{}{}\n", u.repeat(3000), fin), "trop profondément imbriquée");
    }
}
