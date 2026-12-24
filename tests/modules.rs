//! Tests d'intégration des **modules / espaces de noms** (`querre`).
//!
//! Trois formes : `querre "mod"` (plat, rétro-compat), `querre "mod" comme M`
//! (espace de noms `M.fonction` / `M.variable`), `querre a, b de "mod"` (sélectif).
//! Vérifie aussi la **récursion mutuelle** entre fonctions d'un module namespacé
//! (le namespace est rendu visible à l'appel), et les règles de chargement :
//! module cherché à côté du fichier qui l'importe, exécuté une seule fois,
//! import circulaire refusé, module isolé du programme qui le charge.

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

/// Écrit `fichiers` dans un dossier temporaire et exécute `principal` depuis
/// ce dossier : sortie standard, puis sortie d'erreur.
fn lancer(fichiers: &[(&str, &str)], principal: &str) -> (String, String) {
    let exe = env!("CARGO_BIN_EXE_fari");
    let id = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("fari_mod_{}_{}", std::process::id(), id));
    for (chemin, source) in fichiers {
        let f = dir.join(chemin);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, source).unwrap();
    }
    let output = Command::new(exe).arg(principal).current_dir(&dir).output().expect("échec du lancement de fari");
    let _ = std::fs::remove_dir_all(&dir);
    (String::from_utf8_lossy(&output.stdout).into_owned(), String::from_utf8_lossy(&output.stderr).trim_end().to_string())
}

#[test]
fn module_a_cote_du_fichier_qui_l_importe() {
    // Avant : cherché dans le dossier courant (`fari sous/prog.fari` ne
    // trouvait pas `sous/m.fari`).
    let (o, e) = lancer(&[
        ("sous/m.fari", "querre \"outils/aide\" comme A\nquet X <- A.Y + 1\n"),
        ("sous/outils/aide.fari", "quet Y <- 41\n"),
        ("sous/prog.fari", "querre \"m\"\ndist X\n"),
    ], "sous/prog.fari");
    assert_eq!((o.as_str(), e.as_str()), ("42\n", ""));
}

#[test]
fn module_execute_une_seule_fois() {
    let (o, _) = lancer(&[
        ("m.fari", "dist \"chargé\"\nquet n <- 1\n"),
        ("a.fari", "querre \"m\" comme M\nM.n <- 5\n"),
        ("prog.fari", "querre \"m\" comme M\nquerre \"a\"\nquerre \"m\" comme N\nquerre n de \"m\"\ndist(M.n, N.n, n)\n"),
    ], "prog.fari");
    assert_eq!(o, "chargé\n5 5 5\n");
}

#[test]
fn import_circulaire_refuse() {
    // Avant : débordement de la pile.
    let (o, e) = lancer(&[
        ("a.fari", "querre \"b\"\n"),
        ("b.fari", "dist \"b\"\nquerre \"a\"\n"),
        ("prog.fari", "querre \"a\"\n"),
    ], "prog.fari");
    assert_eq!(o, "b\n");
    assert_eq!(e, "✦ Sagrament rompu — [b.fari] Ligne 2 — 'querre': import circulaire (a.fari → b.fari → a.fari).");
    let (_, e) = lancer(&[("prog.fari", "querre \"prog\"\n")], "prog.fari");
    assert_eq!(e, "✦ Sagrament rompu — [prog.fari] Ligne 1 — 'querre': import circulaire (prog.fari → prog.fari).");
}

#[test]
fn erreurs_dans_un_module() {
    let (_, e) = lancer(&[("prog.fari", "dist 1\nquerre \"absent\"\n")], "prog.fari");
    assert_eq!(e, "✦ Sagrament rompu — [prog.fari] Ligne 2 — 'querre': impossible de lire 'absent.fari'.");
    // Erreur de syntaxe : dans le fichier du module, à sa ligne.
    let (_, e) = lancer(&[("m.fari", "dist 1\nquet x <- (\n"), ("prog.fari", "querre \"m\"\n")], "prog.fari");
    assert!(e.starts_with("✦ Sagrament rompu — [m.fari] Ligne 2 — "), "{e}");
    // Erreur à l'exécution dans une fonction du module : son fichier.
    let (o, e) = lancer(&[
        ("m.fari", "savir f(x):\n    rendre x / 0\nci fine\n"),
        ("prog.fari", "querre \"m\" comme M\ndist 1\ndist M.f(2)\n"),
    ], "prog.fari");
    assert_eq!((o.as_str(), e.as_str()), ("1\n", "✦ Sagrament rompu — [m.fari] Ligne 2 — Division par zéro."));
}

#[test]
fn module_isole_du_programme() {
    // Le module ne voit pas les variables du programme qui le charge.
    let (_, e) = lancer(&[("m.fari", "dist secret\n"), ("prog.fari", "quet secret <- 1\nquerre \"m\"\n")], "prog.fari");
    assert!(e.starts_with("✦ Sagrament rompu — [m.fari] Ligne 1 — Variable 'secret' inconnue."), "{e}");
    // Ses fonctions voient ses noms, même définis après elles, et les
    // modifient pour tous.
    let (o, e) = lancer(&[
        ("m.fari", "savir lire():\n    rendre etat\nci fine\nsavir mettre(v):\n    etat <- v\nci fine\nquet etat <- \"début\"\n"),
        ("prog.fari", "quet etat <- \"programme\"\nquerre lire, mettre de \"m\"\nquerre \"m\" comme M\ndist lire()\nmettre(\"changé\")\ndist(lire(), M.etat, etat)\n"),
    ], "prog.fari");
    assert_eq!((o.as_str(), e.as_str()), ("début\nchangé changé programme\n", ""));
}
