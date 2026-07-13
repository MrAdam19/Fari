//! Tests d'intégration des **modules / espaces de noms** (`querre`).
//!
//! Trois formes : `querre "mod"` (plat, rétro-compat), `querre "mod" comme M`
//! (espace de noms `M.fonction` / `M.variable`), `querre a, b de "mod"` (sélectif).
//! Vérifie aussi la **récursion mutuelle** entre fonctions d'un module namespacé
//! (le namespace est rendu visible à l'appel).

use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

static COUNTER: AtomicU32 = AtomicU32::new(0);

/// Écrit `module.fari` + `main.fari` dans un dossier temporaire et exécute le main
/// depuis ce dossier (pour que l'import relatif fonctionne). Renvoie la sortie.
fn run_module(module_src: &str, main_src: &str) -> String {
    let exe = env!("CARGO_BIN_EXE_fari");
    let id = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("fari_mod_{}_{}", std::process::id(), id));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("mod_util.fari"), module_src).unwrap();
    std::fs::write(dir.join("prog.fari"), main_src).unwrap();
    let output = Command::new(exe).arg("prog.fari").current_dir(&dir)
        .output().expect("échec du lancement de fari");
    let _ = std::fs::remove_dir_all(&dir);
    format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr))
}

const MODULE: &str = "\
quet PI <- 3\n\
savir carre(x): rendre x * x\n\
savir pair(n): rendre vrai si n == 0 autrement impair(n - 1)\n\
savir impair(n): rendre faux si n == 0 autrement pair(n - 1)\n";

#[test]
fn namespace_variable_et_fonction() {
    let out = run_module(MODULE, "querre \"mod_util\" comme M\ndist M.PI\ndist M.carre(5)\n");
    assert!(out.contains('3') && out.contains("25"), "{}", out);
}

#[test]
fn namespace_recursion_mutuelle() {
    // pair/impair sont mutuellement récursives et définies dans le désordre.
    let out = run_module(MODULE, "querre \"mod_util\" comme M\ndist M.pair(10)\ndist M.impair(7)\n");
    assert!(out.contains("vrai"), "{}", out);
    assert_eq!(out.matches("vrai").count(), 2, "les deux appels doivent rendre vrai : {}", out);
}

#[test]
fn import_selectif() {
    let out = run_module(MODULE, "querre carre, PI de \"mod_util\"\ndist carre(6)\ndist PI\n");
    assert!(out.contains("36") && out.contains('3'), "{}", out);
}

#[test]
fn import_plat_retrocompat() {
    let out = run_module(MODULE, "querre \"mod_util\"\ndist carre(4)\n");
    assert!(out.contains("16"), "{}", out);
}

#[test]
fn selectif_nom_absent_erreur() {
    let out = run_module(MODULE, "querre inexistant de \"mod_util\"\n");
    assert!(out.contains("introuvable"), "{}", out);
}
