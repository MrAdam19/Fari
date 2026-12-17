//! Tests d'intégration des **messages d'erreur** : lignes correctes pour les
//! erreurs déclenchées dans un appel (avant : toujours « Ligne 0 », car
//! `Expr::Call`/`MethodCall`/`New` ne portaient pas de numéro de ligne), et
//! suggestions « vouliez-vous dire… ? » sur noms inconnus (variable, attribut,
//! méthode, archet). Ces suggestions ne sont ajoutées qu'à l'affichage
//! (`FariError::hint`), pas au message capturable par `si damno e` — d'où un
//! test bout-en-bout ici plutôt qu'en Fari pur (voir tests/fari/regression.fari).

use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

static COUNTER: AtomicU32 = AtomicU32::new(0);

fn run(src: &str) -> String {
    let exe = env!("CARGO_BIN_EXE_fari");
    let id = COUNTER.fetch_add(1, Ordering::SeqCst);
    let path = std::env::temp_dir().join(format!("fari_errmsg_{}_{}.fari", std::process::id(), id));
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

#[test]
fn ligne_correcte_parametre_manquant() {
    let out = run("savir f(x, y):\n    rendre x + y\nci fine\n\ndist f(1)\n");
    assert!(out.contains("Ligne 5"), "{}", out);
    assert!(!out.contains("Ligne 0"), "{}", out);
}

#[test]
fn ligne_correcte_erreur_builtin() {
    // `racine` (math) déclenche une erreur en cas d'argument invalide ; avant
    // le fix, `call_function` transmettait toujours line=0 aux builtins.
    let out = run("quet x <- \"abc\"\ndist entier(x)\n");
    assert!(out.contains("Ligne 2"), "{}", out);
}

#[test]
fn suggestion_variable_inconnue() {
    let out = run("quet varlongue <- 1\ndist varlong\n");
    assert!(out.contains("Vouliez-vous dire"), "{}", out);
    assert!(out.contains("varlongue"), "{}", out);
}

#[test]
fn suggestion_methode_inconnue() {
    let out = run(
        "archet Chat:\n    savir miauler(soi):\n        rendre 1\n    ci fine\nci fine\n\
         c <- nouveau Chat()\ndist c.miaulr()\n",
    );
    assert!(out.contains("Vouliez-vous dire"), "{}", out);
    assert!(out.contains("miauler"), "{}", out);
}

#[test]
fn suggestion_archet_inconnu() {
    let out = run(
        "archet Chien:\n    savir creer(soi):\n        soi.n <- 1\n    ci fine\nci fine\n\
         d <- nouveau Chine()\n",
    );
    assert!(out.contains("Vouliez-vous dire"), "{}", out);
    assert!(out.contains("Chien"), "{}", out);
}

#[test]
fn pas_de_suggestion_absurde() {
    // Aucun nom proche : pas de suggestion forcée.
    let out = run("dist zzzzzzzzzzzzzz\n");
    assert!(!out.contains("Vouliez-vous dire"), "{}", out);
}

#[test]
fn type_annotation_rejette_mauvais_type() {
    let out = run("savir carre(x: entier): x * x\ndist carre(3.5)\n");
    assert!(out.contains("type"), "{}", out);
    assert!(out.contains("entier"), "{}", out);
    assert!(out.contains("reel"), "{}", out);
}

#[test]
fn type_annotation_accepte_bon_type() {
    let out = run("savir carre(x: entier): x * x\ndist carre(5)\n");
    assert_eq!(out.trim(), "25");
}

#[test]
fn type_nombre_accepte_entier_et_reel() {
    let out = run("savir f(x: nombre): x\ndist f(5)\ndist f(5.5)\n");
    assert!(out.contains('5'), "{}", out);
    assert!(out.contains("5.5"), "{}", out);
}

#[test]
fn trop_darguments_erreur() {
    let out = run("savir f(x, y):\n    rendre x + y\nci fine\ndist f(1, 2, 3)\n");
    assert!(out.contains("trop d'arguments"), "{}", out);
}

#[test]
fn sans_annotation_reste_permissif() {
    // Rétrocompatibilité : un paramètre sans annotation accepte tout type.
    let out = run("savir f(x, y): x + y\ndist f(\"a\", \"b\")\n");
    assert_eq!(out.trim(), "ab");
}

#[test]
fn erreur_d_execution_nomme_le_fichier() {
    // Régression : `run_source_avec` ignorait le nom du fichier (`_file`).
    let out = run("dist entier(\"abc\")\n");
    assert!(out.contains("fari_errmsg_"), "{}", out);
    assert!(out.contains("Ligne 1"), "{}", out);
}

#[test]
fn erreur_de_syntaxe_nomme_le_fichier() {
    let out = run("savir (:\n");
    assert!(out.contains("fari_errmsg_"), "{}", out);
}
