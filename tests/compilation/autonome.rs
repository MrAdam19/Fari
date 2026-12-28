//! Niveau 4 : programmes compilés sans runtime (`fari compiler --autonome`).

use super::*;

#[path = "autonome/textes.rs"]
mod textes;
#[path = "autonome/caracteres.rs"]
mod caracteres;
#[path = "autonome/listes.rs"]
mod listes;
#[path = "autonome/listes_imbriquees.rs"]
mod listes_imbriquees;
#[path = "autonome/trier.rs"]
mod trier;
#[path = "autonome/dicts.rs"]
mod dicts;
#[path = "autonome/conseils.rs"]
mod conseils;

/// `fari compiler prog.fari --autonome --ir` dans un dossier neuf.
fn ir_autonome(nom: &str, source: &str) -> Output {
    let d = dossier(nom);
    std::fs::write(d.join("prog.fari"), source).unwrap();
    Command::new(FARI).args(["compiler", "prog.fari", "--autonome", "--ir"]).current_dir(&d).output().unwrap()
}

/// Tout le sous-ensemble du niveau 4 : fonctions et procédures typées,
/// entiers vérifiés, booléens, réels déduits, conditions, boucles,
/// récursion, `dist` de plusieurs valeurs, `lever` d'un texte.
const SOUS_ENSEMBLE: &str = r#"savir fib(n: entier) rend entier:
    si n < 2:
        rendre n
    ci fine
    rendre fib(n - 1) + fib(n - 2)
ci fine
savir signe(n: entier) rend entier:
    si n > 0:
        rendre 1
    altresi si n < 0:
        rendre -1
    ci fine
    rendre 0
ci fine
savir ligne(n: entier, pair: bool):
    dist("n =", n, pair, non pair)
    si n > 2:
        rendre
    ci fine
    dist("petit")
ci fine
savir verifier(n: entier):
    si n < 0:
        lever "négatif"
    ci fine
ci fine
quet x: entier <- -7
dist(x + 3, x - 3, x * 3, x // 2, x % 2, x ** 3, -x, signe(x))
de i <- 1 jusques a 9 pas 2:
    quet j: entier <- i
    ligne(j, j % 2 = 0)
ci fine
quet k: entier <- 0
in quant vrai:
    k <- k + 1
    si k = 2:
        avant
    ci fine
    si k > 4 ou k < 0:
        cessar
    ci fine
    dist(k, k <= 3 et k != 1)
ci fine
quet r <- 2.5
quet ok <- r > 1.0 et k = 5
quet q: reel <- r * 2.0 - 1.0 / 4.0
dist(ok, q > r, fib(15))
verifier(x + 10)
dist()
"#;

#[test]
fn autonome_ir_du_sous_ensemble() {
    let c = ir_autonome("autonome_ir", SOUS_ENSEMBLE);
    let ir = texte(&c.stdout);
    assert!(c.status.success(), "{}", texte(&c.stderr));
    assert!(ir.contains("écrire") && ir.contains("0 globale(s)"), "{ir}");
    assert!(!ir.contains("Dyn"), "aucune valeur dynamique sans runtime :\n{ir}");
    // La chute d'une fonction typée est connue dès la compilation.
    assert!(ir.contains("'signe' doit rendre 'entier'") || !ir.contains("noient"), "{ir}");
}

/// Chaque construction qui demande la runtime est refusée, à sa ligne,
/// avec ce qu'il faudrait écrire.
#[test]
fn autonome_refus() {
    let cas: &[(&str, &str, &str)] = &[
        ("entier_libre", "dist(1)\nquet t <- 3\ndist(t)\n", "Ligne 2 — « t » n'a pas de type : sans annotation, un entier est sans limite. Écrivez « quet t: entier <- … »"),
        ("boucle", "quet s: entier <- 0\nde i <- 1 jusques a 3:\n    s <- s + i\nci fine\n", "Ligne 3 — calcul sur « i », variable de boucle : c'est un entier sans type (sans limite). Écrivez « de i: entier <- … »"),
        ("chiffres", "dist(7 // 2)\n", "Ligne 1 — calcul entre entiers écrits en chiffres"),
        ("parametre", "savir f(n):\n    rendre n\nci fine\ndist(f(2))\n", "Ligne 1 — le paramètre « n » de « f » n'a pas de type : écrivez « n: entier » (ou reel, bool, texte, une liste typée : liste[entier], liste[liste[texte]]…, ou un dictionnaire typé : dict[texte, entier]…)."),
        ("sans_rend", "savir f(n: entier):\n    rendre n + 1\nci fine\ndist(f(2))\n", "Ligne 1 — « f » rend une valeur sans en déclarer le type : écrivez « rend entier » (ou reel, bool, texte, une liste typée : liste[entier], liste[liste[texte]]…, ou un dictionnaire typé : dict[texte, entier]…)."),
        ("capture", "quet limite: entier <- 10\nsavir f(n: entier) rend entier:\n    rendre n * limite\nci fine\ndist(f(2))\n", "Ligne 3 — calcul sur « limite », variable du niveau principal lue par « f » : dans la fonction, sa copie est un entier sans type (sans limite). Copiez-la dans une variable typée (« quet k: entier <- limite »)"),
        // Textes : comparés, mis bout à bout (entre eux ou avec un nombre ou
        // un booléen), répétés, mesurés, mis en texte, écrits, indexés,
        // tranchés, cherchés (« in »), parcourus et changés caractère par
        // caractère ; le reste est refusé.
        ("texte_plus_nul", "quet t <- \"a\"\ndist(t + nul)\n", "Ligne 2 — « + » d'un texte et d'une valeur « sans type » (la valeur mise en texte)"),
        ("texte_plus_nul", "dist(\"a\" + nul)\n", "Ligne 1 — « + » d'un texte et d'une valeur « sans type »"),
        ("texte_sans_argument", "dist(texte())\n", "Ligne 1 — « texte » avec 0 argument : sans runtime, il en faut un seul."),
        ("texte_deux_arguments", "dist(str(1, 2))\n", "Ligne 1 — « str » avec 2 arguments : sans runtime, il en faut un seul."),
        ("texte_sans_type", "dist(texte(nul))\n", "Ligne 1 — « texte » d'une valeur sans type"),
        ("texte_compare_mixte", "quet t <- \"a\"\nsi t = 1:\n    dist(1)\nci fine\n", "Ligne 2 — comparer un texte et un « entier »"),
        ("texte_verite", "quet t <- \"a\"\nsi t:\n    dist(1)\nci fine\n", "Ligne 2 — la valeur de vérité d'un texte (vrai s'il n'est pas vide)"),
        ("texte_repete_reel", "dist(\"ab\" * 2.0)\n", "Ligne 1 — « * » d'un texte et d'un « reel »"),
        ("texte_moins", "dist(\"a\" - \"b\")\n", "Ligne 1 — ce calcul avec un texte"),
        ("texte_dans_entier", "quet n: entier <- 3\ndist(\"a\" in n)\n", "Ligne 2 — « in » dans un « entier » (ce n'est pas une collection)"),
        ("texte_dans_nul", "dist(nul in \"abc\")\n", "Ligne 1 — « in » d'une valeur « sans type » dans un texte"),
        ("texte_index_reel", "quet t <- \"ab\"\nquet r <- 1.5\ndist(t[r])\n", "Ligne 3 — l'index d'un texte par un « reel » (l'interpréteur le convertit en entier)"),
        ("texte_index_texte", "quet t <- \"ab\"\ndist(t[\"1\"])\n", "Ligne 2 — l'index d'un texte par un « texte »"),
        ("texte_tranche_bool", "quet t <- \"ab\"\ndist(t[vrai..])\n", "Ligne 2 — le début d'une tranche d'un texte de type « bool »"),
        ("texte_tranche_pas", "quet t <- \"ab\"\ndist(t[.. pas 1.5])\n", "Ligne 2 — le pas d'une tranche d'un texte de type « reel »"),
        ("texte_ecrit_reel", "quet t <- \"ab\"\nt[1.0] <- \"x\"\n", "Ligne 2 — l'index d'un texte par un « reel »"),
        ("texte_ecrit_nul", "quet t <- \"ab\"\nt[1] <- nul\n", "Ligne 2 — « t[i] <- … » d'une valeur « sans type » dans un texte"),
        ("texte_tranche_ecrite", "quet t <- \"ab\"\nt[1..1] <- \"x\"\n", "Ligne 2 — l'affectation d'une tranche d'un texte (« t[a..b] <- … »)"),
        ("texte_parcours_paires", "quet t <- \"ab\"\npor cadhuna a, b in t:\n    dist(a)\nci fine\n", "Ligne 2 — « por cadhuna » à plusieurs variables sur un texte"),
        ("texte_methode", "quet t <- \"ab\"\ndist(t.majuscules())\n", "Ligne 2 — la méthode « majuscules » d'un texte"),
        ("texte_lever", "quet t <- \"ab\"\nlever t\n", "Ligne 2 — « lever » d'un texte calculé"),
        ("texte_change_type", "quet t <- \"a\"\nt <- 2\n", "Ligne 2 — « t » change de type (texte puis entier)"),
        ("texte_annote", "quet t: texte <- 1\n", "Ligne 1 — un « entier » là où « texte » est attendu"),
        ("texte_liste", "quet l <- [\"a\"]\n", "Ligne 1 — « l » reçoit une liste sans type d'éléments (écrite hors d'un endroit annoté « liste[T] ») : pas encore pris en charge sans runtime (niveau 4). Déclarez une variable annotée (« quet l: liste[entier] <- … »)."),
        ("texte_melange", "quet t <- \"a\"\nquet b <- vrai\nquet x <- t si b autrement 1.5\n", "Ligne 3 — un texte employé avec une valeur sans type"),
        ("longueur_entier", "quet n: entier <- 1\ndist(longueur(n))\n", "Ligne 2 — « longueur » d'un « entier » (seuls les textes, les listes et les dictionnaires en ont une)"),
        ("entier_texte", "dist(entier(\"3\"))\n", "Ligne 1 — « entier » d'un texte"),
        ("longueur_calcul", "dist(longueur(\"ab\") + 1)\n", "Ligne 1 — calcul sur le résultat de « longueur »"),
        ("liste", "quet n: entier <- 1\nquet l <- [n, 2]\n", "Ligne 2 — « l » reçoit une liste sans type d'éléments"),
        ("dictionnaire", "quet n: entier <- 1\nquet d <- {\"a\": n}\n", "Ligne 2 — « d » reçoit un dictionnaire sans type"),
        ("predefinie", "quet x <- sin(1.0)\n", "Ligne 1 — la fonction prédéfinie « sin »"),
        ("plancher_dist", "quet x <- 2.5\ndist(plancher(x))\n", "Ligne 2 — « plancher » d'un réel : son résultat est un entier sans limite, ou un réel s'il est infini ; sans runtime, mettez-le dans une variable typée (« quet k: entier <- plancher(…) »)"),
        ("plancher_compare", "quet x <- 2.5\nsi plafond(x) < 3:\n    dist(1)\nci fine\n", "Ligne 2 — « plafond » d'un réel"),
        ("abs_entier", "quet n: entier <- 3\ndist(abs(n))\n", "Ligne 2 — « abs » d'un entier : son résultat est sans limite (celui de -9223372036854775808 ne tient pas en 64 bits)"),
        ("min_mixte", "quet n: entier <- 3\ndist(min(n, 2.5))\n", "Ligne 2 — « min » d'entiers et de réels : son résultat est l'un ou l'autre selon les valeurs ; sans runtime, convertissez les entiers (« reel(n) »)"),
        ("arrondir_chiffres", "quet n: entier <- 3\nquet x <- 2.5\ndist(arrondir(x, n))\n", "Ligne 3 — les chiffres de « arrondir » : sans runtime, écrivez-les en chiffres"),
        ("abs_booleen", "dist(abs(vrai))\n", "Ligne 1 — « abs » d'un booléen"),
        ("resultat_calcul", "quet n: entier <- 3\ndist(max(n, 2) + 1)\n", "Ligne 2 — calcul sur le résultat de « max » : c'est un entier sans type (sans limite). Mettez-le dans une variable typée (« quet k: entier <- max(…) »)"),
        ("arite", "dist(racine(1.0, 2.0))\n", "Ligne 1 — « racine » avec 2 arguments : sans runtime, il en faut un seul."),
        ("assaier", "assaier:\n    dist(1)\nsi damno e:\n    dist(2)\nci fine\n", "Ligne 1 — « assaier »"),
        ("change_type", "quet r <- 1.5\nr <- vrai\n", "Ligne 2 — « r » change de type (reel puis bool)"),
        ("procedure_valeur", "savir p(n: entier):\n    dist(n)\nci fine\nquet b <- p(1)\n", "Ligne 4 — la valeur de « p », qui ne rend rien"),
        ("valeur_dist", "quet b <- dist(1)\n", "Ligne 1 — la valeur de « dist »"),
        ("bool_calcul", "quet b <- vrai\nquet n: entier <- 1\ndist(n + b)\n", "Ligne 3 — calcul avec un booléen"),
        ("reel_plancher", "quet r <- 2.5\nquet s <- r // 2.0\n", "Ligne 2 — « // » avec un réel : son résultat est un entier ou un réel selon sa taille"),
        ("reel_puissance", "quet r <- 2.5\nquet s <- r ** 2.0\n", "Ligne 2 — « ** » avec un réel (puissance réelle)"),
        ("sans_valeur", "quet z\n", "Ligne 1 — « z » est déclarée sans valeur"),
        ("fonction_valeur", "savir f(n: entier) rend entier:\n    rendre n\nci fine\nquet g <- f\n", "« f » est employée comme valeur"),
        ("mauvais_type", "quet v: bool <- 1\n", "Ligne 1 — un « entier » là où « bool » est attendu"),
        ("reel_recoit_entier", "quet n: entier <- 1\nquet r: reel <- n\n", "Ligne 2 — un « entier » là où « reel » est attendu"),
        ("argument", "savir f(b: bool):\n    dist(b)\nci fine\nf(1)\n", "Ligne 4 — un « entier » là où « bool » est attendu"),
        // Listes : une liste sans type d'éléments (`liste`) est refusée (le
        // mode automatique prend le socle) ; les refus des listes typées
        // sont dans `autonome/listes.rs`.
        ("liste_sans_type", "quet l: liste <- [1]\ndist(l)\n", "Ligne 1 — « l » est annotée « liste » : sans runtime, écrivez entier, reel, bool, texte, une liste typée (liste[entier], liste[liste[texte]]…) ou un dictionnaire typé (dict[texte, entier]…)."),
        ("parametre_liste_sans_type", "savir f(l: liste) rend reel:\n    rendre 1.5\nci fine\ndist(f([1.5]))\n", "Ligne 1 — le paramètre « l » de « f » est annoté « liste » : sans runtime, écrivez entier, reel, bool, texte, une liste typée (liste[entier], liste[liste[texte]]…) ou un dictionnaire typé (dict[texte, entier]…)."),
        ("resultat_liste_sans_type", "savir f() rend liste:\n    rendre [1.5]\nci fine\ndist(f())\n", "Ligne 1 — « f » rend « liste » : sans runtime, écrivez « rend entier » (ou reel, bool, texte, une liste typée : liste[entier], liste[liste[texte]]…, ou un dictionnaire typé : dict[texte, entier]…)."),
        // La première construction fautive, dans l'ordre des lignes.
        ("premiere", "quet a: entier <- 1\nquet b <- 2\nsavir f(n):\n    rendre n\nci fine\n", "Ligne 2 — « b »"),
    ];
    for (nom, source, attendu) in cas {
        let c = ir_autonome(&format!("refus_{nom}"), source);
        let e = texte(&c.stderr);
        assert_eq!(c.status.code(), Some(1), "[{nom}] devait être refusé : {e}");
        assert!(e.starts_with("✦ Compilation impossible sans runtime — [prog.fari] "), "[{nom}] {e}");
        assert!(e.contains(attendu), "[{nom}] attendu « {attendu} », reçu :\n{e}");
        assert!(c.stdout.is_empty(), "[{nom}]");
    }
}

#[test]
fn autonome_et_socle_s_excluent() {
    let d = dossier("autonome_socle");
    std::fs::write(d.join("prog.fari"), "dist(1)\n").unwrap();
    let c = Command::new(FARI).args(["compiler", "prog.fari", "--autonome", "--socle"]).current_dir(&d).output().unwrap();
    assert_eq!(c.status.code(), Some(2));
    assert!(texte(&c.stderr).contains("s'excluent"), "{}", texte(&c.stderr));
}

// ─── Exécutables sans runtime ─────────────────────────────────────────────

/// Le niveau 4 vise Linux, et Windows à l'essai (`--autonome`). Pour une
/// autre cible, ses tests sont marqués « ignored » (`fari_test_macos`,
/// posé par `build.rs` d'après `FARI_TEST_CIBLE`) ; ceux qui ne valent que
/// pour Linux (ELF, morceaux écrits à la main, conteneur vide) le sont aussi
/// pour Windows (`fari_test_windows`).
fn linux() -> bool {
    cible().starts_with("linux")
}

/// Le niveau 4 s'applique-t-il à la cible ?
fn niveau_4() -> bool {
    linux() || windows()
}

/// Compile `prog.fari` de `d` en mode automatique : le niveau 4 doit avoir
/// été choisi.
fn compiler_n4(d: &Path) -> Output {
    let c = compiler(d);
    assert!(c.status.success() && mode_autonome(&c), "le niveau 4 devait être choisi : {}", texte(&c.stderr));
    c
}

/// Compile `source` sans runtime (voir [`compiler_n4`]) ; puis compare au
/// programme interprété (sortie, erreurs, code), et au même programme
/// compilé avec le socle : `deux_fois` sous Linux, [`n4_et_socle`] sous
/// Windows.
fn sans_runtime(nom: &str, source: &str) -> Execution {
    sans_runtime_en(nom, source, false)
}

/// Comme [`sans_runtime`] ; sous Windows, le programme compilé avec le
/// socle est exporté lui aussi (« socle_nom »), pour le vrai Windows de la
/// CI.
fn sans_runtime_et_socle(nom: &str, source: &str) -> Execution {
    sans_runtime_en(nom, source, true)
}

fn sans_runtime_en(nom: &str, source: &str, exporter_socle: bool) -> Execution {
    let d = dossier(&format!("n4_{nom}"));
    std::fs::write(d.join("prog.fari"), source).unwrap();
    compiler_n4(&d);
    if windows() {
        let r = n4_et_socle(&format!("n4_{nom}"), &d);
        if exporter_socle {
            exporter_exe(&format!("socle_{nom}"), &d, "prog_socle", "egal", &r);
        }
        return r;
    }
    deux_fois(&format!("n4_{nom}"), source)
}

/// Windows : l'exécutable sans runtime déjà compilé dans `d` et le même
/// programme avec le socle (`--socle`, dans `prog_socle`) doivent faire
/// comme l'interpréteur (sous Wine) ; le premier est exporté pour le vrai
/// Windows de la CI.
fn n4_et_socle(nom: &str, d: &Path) -> Execution {
    let interprete = executer(Command::new(FARI).arg("prog.fari").current_dir(d));
    exporter(nom, d, "egal", &interprete);
    let s = compiler_avec(d, &["--socle"], "prog_socle");
    assert!(s.status.success() && texte(&s.stderr).contains("mode socle"), "[{nom}] {}", texte(&s.stderr));
    if lancable() {
        let autonome = executer(natif(d.join(exe("prog"))).current_dir(d));
        assert_eq!(autonome, interprete, "[{nom}] le programme compilé sans runtime diffère de l'interpréteur");
        let socle = executer(natif(d.join(exe("prog_socle"))).current_dir(d));
        assert_eq!(socle, interprete, "[{nom}] le programme compilé avec le socle diffère de l'interpréteur");
    }
    interprete
}

#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_fib_et_nombres_negatifs() {
    if !niveau_4() {
        return;
    }
    let r = sans_runtime("fib", "savir fib(n: entier) rend entier:\n    si n < 2:\n        rendre n\n    ci fine\n    rendre fib(n - 1) + fib(n - 2)\nci fine\ndist(fib(27))\ndist(fib(-5))\n");
    assert_eq!(r.sortie, "196418\n-5\n");
    // Opérandes négatifs : division plancher, modulo du signe du diviseur,
    // puissances, plus petit entier.
    let r = sans_runtime(
        "negatifs",
        "quet a: entier <- -7\nquet b: entier <- 2\nquet c: entier <- -2\nquet z: entier <- 0\nquet u: entier <- -1\n\
         dist(a // b, a % b, a // c, a % c, 7 // c, 7 % c, -a, -(a * c))\n\
         dist(c ** 3, c ** 62, c ** 63, a ** 0, z ** 0, z ** 3, u ** 5, u ** 4, b ** 0)\n\
         quet m0: entier <- -9223372036854775807\nquet m: entier <- m0 - 1\ndist(m, m // 1, m % -1, -(m + 1))\n",
    );
    assert_eq!(r.code, Some(0), "{}", r.erreurs);
    assert!(r.sortie.contains("-9223372036854775808"), "{}", r.sortie);
}

#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_erreurs_des_entiers() {
    if !niveau_4() {
        return;
    }
    let max = "quet a: entier <- 9223372036854775807\nquet m0: entier <- -9223372036854775807\nquet m: entier <- m0 - 1\n";
    // (nom, lignes du calcul, message) : l'erreur est à la dernière ligne.
    let cas = [
        ("plus", "dist(a + 1)", "Dépassement : 9223372036854775807 + 1 ne tient pas dans un entier de 64 bits (entier typé)."),
        ("moins", "dist(m - 1)", "Dépassement : -9223372036854775808 - 1 ne tient pas dans un entier de 64 bits (entier typé)."),
        ("fois", "dist(a * -2)", "Dépassement : 9223372036854775807 * -2 ne tient pas dans un entier de 64 bits (entier typé)."),
        ("negation", "dist(-m)", "Dépassement : -(-9223372036854775808) ne tient pas dans un entier de 64 bits (entier typé)."),
        ("plancher", "dist(m // -1)", "Dépassement : -9223372036854775808 // -1 ne tient pas dans un entier de 64 bits (entier typé)."),
        ("puissance", "quet b: entier <- 3\ndist(b ** 40)", "Dépassement : 3 ** 40 ne tient pas dans un entier de 64 bits (entier typé)."),
        ("division_zero", "quet z: entier <- 0\nquet r <- a / z", "Division par zéro."),
        ("plancher_zero", "quet z: entier <- 0\ndist(a // z)", "Division entière par zéro."),
        ("modulo_zero", "quet z: entier <- 0\ndist(a % z)", "Modulo par zéro."),
        ("exposant", "quet e: entier <- -2\ndist(a ** e)", "Puissance d'entiers typés : l'exposant -2 est négatif (écrire des réels pour un résultat fractionnaire)."),
    ];
    for (nom, calcul, message) in cas {
        let source = format!("{max}dist(\"avant\")\n{calcul}\ndist(\"jamais\")\n");
        let ligne = 5 + calcul.matches('\n').count();
        let r = sans_runtime(&format!("erreur_{nom}"), &source);
        assert_eq!(r.code, Some(1), "[{nom}]");
        assert_eq!(r.sortie, "avant\n", "[{nom}]");
        assert_eq!(r.erreurs, format!("✦ Sagrament rompu — [prog.fari] Ligne {ligne} — {message}\n"), "[{nom}]");
    }
}

#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_chute_et_lever() {
    if !niveau_4() {
        return;
    }
    // Fonction typée qui finit sans rendre : la ligne de l'appel.
    let r = sans_runtime(
        "chute",
        "savir f(n: entier) rend entier:\n    si n > 0:\n        rendre n\n    ci fine\nci fine\ndist(f(1))\ndist(f(-1))\n",
    );
    assert_eq!(r.sortie, "1\n");
    assert_eq!(r.erreurs, "✦ Sagrament rompu — [prog.fari] Ligne 7 — 'f' doit rendre 'entier', a rendu 'noient' (valeur : nul).\n");
    let r = sans_runtime("lever", "savir verifier(n: entier):\n    si n < 0:\n        lever \"négatif\"\n    ci fine\nci fine\nverifier(1)\ndist(\"bon\")\nverifier(-1)\n");
    assert_eq!((r.sortie.as_str(), r.erreurs.as_str()), ("bon\n", "✦ Sagrament rompu — [prog.fari] Ligne 3 — négatif\n"));
    // Le message de la sortie fermée arrête le programme en silence (141).
    let r = sans_runtime("lever_sortie", "dist(1)\nlever \"Sortie standard fermée (tuyau rompu).\"\n");
    assert_eq!((r.sortie.as_str(), r.erreurs.as_str(), r.code), ("1\n", "", Some(141)));
}

#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_boucles_et_conditions() {
    if !niveau_4() {
        return;
    }
    let r = sans_runtime(
        "boucles",
        r#"savir ligne(n: entier, pair: bool):
    dist("n =", n, pair, non pair)
    si n > 6:
        rendre
    ci fine
    dist("petit")
ci fine
de i <- 1 jusques a 9 pas 3:
    quet j: entier <- i
    ligne(j, j % 2 = 0)
ci fine
de i <- 5 jusques a 1 pas -2:
    dist(i)
ci fine
quet k: entier <- 0
in quant vrai:
    k <- k + 1
    si k = 2:
        avant
    altresi si k > 5 ou k < 0:
        cessar
    altresi:
        dist("k", k, k <= 3 et k != 1)
    ci fine
ci fine
quet r <- 2.5
quet ok <- r > 1.0 et k = 6
quet q: reel <- r * 2.0 - 1.0 / 4.0
dist(ok, q > r, q = 4.75, non (r < 0.0))
quet n: entier <- 3
si n:
    dist("vrai")
ci fine
dist()
dist("fin", "", "!")
"#,
    );
    assert_eq!(r.code, Some(0), "{}", r.erreurs);
    assert!(r.sortie.starts_with("n = 1 faux vrai\npetit\nn = 4 vrai faux\npetit\nn = 7 faux vrai\n5\n3\n1\n"), "{}", r.sortie);
}

#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_modules() {
    if !niveau_4() {
        return;
    }
    // Le rapport d'une erreur dans un module nomme le module.
    let d = dossier("n4_modules");
    std::fs::write(d.join("outils.fari"), "savir moitie(n: entier) rend entier:\n    rendre n // (n - n)\nci fine\n").unwrap();
    std::fs::write(d.join("prog.fari"), "querre \"outils\"\ndist(\"avant\")\ndist(moitie(4))\n").unwrap();
    compiler_n4(&d);
    let interprete = executer(Command::new(FARI).arg("prog.fari").current_dir(&d));
    assert!(interprete.erreurs.contains("[outils.fari] Ligne 2 — Division entière par zéro."), "{}", interprete.erreurs);
    if lancable() {
        assert_eq!(executer(natif(d.join(exe("prog"))).current_dir(&d)), interprete);
    }
}

#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_pile_epuisee() {
    if !niveau_4() {
        return;
    }
    // La sortie déjà écrite reste ; puis le message de Rust et SIGABRT.
    let d = dossier("n4_pile");
    std::fs::write(
        d.join("prog.fari"),
        "savir f(n: entier) rend entier:\n    si n = 0:\n        rendre 0\n    ci fine\n    rendre 1 + f(n - 1)\nci fine\n\
         dist(f(100000))\ndist(f(100000000))\n",
    )
    .unwrap();
    compiler_n4(&d);
    exporter("n4_pile", &d, "pile", &Execution { sortie: "100000\n".into(), erreurs: String::new(), code: None });
    if !lancable() {
        return;
    }
    let r = executer(&mut natif(d.join(exe("prog"))));
    assert_eq!(r.sortie, "100000\n");
    // Le message de Rust, au numéro du fil près (et, sous qemu, sa ligne à lui).
    let e = r.erreurs.lines().collect::<Vec<_>>();
    assert_eq!(e[0], "", "{}", r.erreurs);
    assert!(e[1].starts_with("thread 'main' (") && e[1].ends_with(") has overflowed its stack"), "{}", r.erreurs);
    if windows() {
        // Comme le socle sous Windows : cette ligne seule, puis l'exception
        // STATUS_STACK_OVERFLOW (0xC00000FD), exigée sur un vrai Windows par
        // la CI. Wine ne laisse au fil qu'une page après la page de garde
        // (il ne tient pas compte de SetThreadStackGuarantee) : son propre
        // répartiteur d'exceptions y déborde à son tour, et il arrête le fil
        // avec le code 1 (le socle, dont le programme tourne sur un second
        // fil, finit alors autrement : 9).
        assert_eq!(e.len(), 2, "{}", r.erreurs);
        assert!(matches!(r.code, Some(c) if c == 0xC000_00FD_u32 as i32 || c == 1), "{:?}", r.code);
        return;
    }
    assert_eq!(r.code, None, "arrêt par un signal (SIGABRT), comme l'interpréteur");
    assert_eq!(e[2], "fatal runtime error: stack overflow, aborting", "{}", r.erreurs);
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if std::env::var_os("FARI_TEST_LANCEUR").is_none() {
            let o = Command::new(d.join("prog")).output().unwrap();
            assert_eq!(o.status.signal(), Some(6), "SIGABRT (code 134 dans un shell)");
        }
    }
}

#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_sortie_fermee() {
    if !niveau_4() {
        return;
    }
    let d = dossier("n4_tuyau");
    std::fs::write(d.join("prog.fari"), "de i <- 1 jusques a 1000000:\n    dist(i)\nci fine\n").unwrap();
    compiler_n4(&d);
    exporter("n4_tuyau", &d, "tuyau", &Execution { sortie: "1\n".into(), erreurs: String::new(), code: Some(141) });
    if !lancable() {
        return;
    }
    let mut enfant = natif(d.join(exe("prog"))).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    let mut ligne = String::new();
    BufReader::new(enfant.stdout.take().unwrap()).read_line(&mut ligne).unwrap();
    assert_eq!(ligne, "1\n");
    let o = enfant.wait_with_output().unwrap();
    assert_eq!(o.status.code(), Some(141));
    assert_eq!(texte(&o.stderr), "");
}

/// Champs d'un fichier ELF 64 bits petit-boutiste.
fn champ(elf: &[u8], o: usize, n: usize) -> u64 {
    elf[o..o + n].iter().rev().fold(0, |a, b| (a << 8) | *b as u64)
}

#[test]
#[cfg_attr(any(fari_test_windows, fari_test_macos), ignore = "Linux seulement (en-tête ELF)")]
fn autonome_executable_elf() {
    if !linux() {
        return;
    }
    // Même sans socle disponible : moins de 8 Ko, statique, sans
    // interpréteur ni table dynamique (aucune relocation au démarrage).
    let d = dossier("n4_elf");
    let source = "savir fib(n: entier) rend entier:\n    si n < 2:\n        rendre n\n    ci fine\n    rendre fib(n - 1) + fib(n - 2)\nci fine\ndist(fib(27))\n";
    std::fs::write(d.join("prog.fari"), source).unwrap();
    let c = Command::new(FARI)
        .args(["compiler", "prog.fari", "-o", "fib"])
        .args(option_cible())
        .env("FARI_SOCLE", d.join("aucun-socle"))
        .env("XDG_CACHE_HOME", d.join("cache-vide"))
        .env("FARI_SOCLE_SOURCE", "http://127.0.0.1:9/")
        .current_dir(&d)
        .output()
        .unwrap();
    assert!(c.status.success(), "{}", texte(&c.stderr));
    assert_eq!(texte(&c.stderr), "fari compiler : mode autonome (niveau 4, sans runtime)\n");
    let elf = std::fs::read(d.join("fib")).unwrap();
    assert!(elf.len() < 8 << 10, "{} octets", elf.len());
    assert_eq!(&elf[..4], b"\x7fELF");
    assert_eq!(champ(&elf, 16, 2), 3, "ET_DYN (indépendant de la position)");
    assert_eq!(champ(&elf, 18, 2), if triple().starts_with("aarch64") { 183 } else { 62 });
    let types = segments(&elf);
    assert!(!types.contains(&3), "PT_INTERP");
    assert!(!types.contains(&2), "PT_DYNAMIC : des relocations resteraient à faire");
    let (phoff, phnum) = (champ(&elf, 32, 8) as usize, champ(&elf, 56, 2) as usize);
    let mut executable_et_modifiable = false;
    for i in 0..phnum {
        let p = phoff + i * 56;
        let (type_, drapeaux) = (champ(&elf, p, 4), champ(&elf, p + 4, 4));
        if type_ == 0x6474_e551 {
            assert_eq!(drapeaux & 1, 0, "pile exécutable");
        }
        if type_ == 1 {
            executable_et_modifiable |= drapeaux & 3 == 3;
            assert_eq!(champ(&elf, p + 8, 8) % 0x10000, champ(&elf, p + 16, 8) % 0x10000, "segment mal aligné");
        }
    }
    assert!(types.contains(&0x6474_e551), "PT_GNU_STACK");
    assert!(!executable_et_modifiable, "segment à la fois exécutable et modifiable");
    if lancable() {
        assert_eq!(executer(&mut natif(d.join("fib"))).sortie, "196418\n");
    }
}

/// Désassembleurs possibles ici (objdump de GNU ne lit que le processeur de
/// sa machine ; llvm-objdump les lit tous).
fn desassembleurs() -> Vec<String> {
    let mut noms = vec!["objdump".to_string(), "llvm-objdump".into(), "/usr/lib/llvm-19/bin/llvm-objdump".into()];
    noms.extend((14..=21).map(|v| format!("llvm-objdump-{v}")));
    noms
}

/// Les morceaux de code machine écrits à la main (lieur_autonome.rs) se
/// désassemblent comme leur source en assembleur.
#[test]
#[cfg_attr(any(fari_test_windows, fari_test_macos), ignore = "Linux seulement (morceaux écrits à la main)")]
fn autonome_amorces_desassemblees() {
    if !linux() {
        return;
    }
    let d = dossier("n4_desassemble");
    std::fs::write(d.join("prog.fari"), "dist(1)\n").unwrap();
    let c = compiler(&d);
    assert!(c.status.success() && mode_autonome(&c), "{}", texte(&c.stderr));
    let elf = std::fs::read(d.join("prog")).unwrap();
    let entree = champ(&elf, 24, 8);
    let fin = entree + if triple().starts_with("aarch64") { 0x50 } else { 0x37 };
    let format = if triple().starts_with("aarch64") { "aarch64" } else { "x86-64" };
    let Some(o) = desassembleurs().into_iter().find_map(|nom| {
        let o = Command::new(&nom)
            .args(["-d", &format!("--start-address={entree:#x}"), &format!("--stop-address={fin:#x}")])
            .arg(d.join("prog"))
            .output()
            .ok()?;
        (o.status.success() && texte(&o.stdout).contains(format) && texte(&o.stdout).contains(&format!("{entree:x}:"))).then_some(o)
    }) else {
        eprintln!("aucun désassembleur pour {format} ici : désassemblage sauté");
        return;
    };
    assert!(o.status.success(), "{}", texte(&o.stderr));
    let sortie = texte(&o.stdout);
    // « adresse:\toctets\tinstruction » (objdump de GNU) ou « adresse: octets\t
    // mnémonique\topérandes » (llvm-objdump).
    let instructions: Vec<String> = sortie
        .lines()
        .filter_map(|l| {
            let champs: Vec<&str> = l.split('\t').collect();
            let premier = champs.first()?.trim();
            if champs.len() < 2 || !premier.contains(':') {
                return None;
            }
            let reste = if premier.ends_with(':') { champs.get(2..)? } else { &champs[1..] };
            let i = reste.join(" ").split_whitespace().collect::<Vec<_>>().join(" ");
            (!i.is_empty()).then_some(i)
        })
        .collect();
    let attendu: &[&str] = if triple().starts_with("aarch64") {
        &[
            "mov x29, xzr", "mov x30, xzr", "bl", "brk #0",
            "mov x8, x0", "mov x0, x1", "mov x1, x2", "mov x2, x3", "mov x3, x4", "mov x4, x5", "mov x5, x6", "svc #0", "ret",
            "mov sp, x1", "mov x29, xzr", "mov x30, xzr", "blr x0", "brk #0",
            "mov x8, #0x8b", "svc #0",
        ]
    } else {
        &[
            "xor %ebp,%ebp", "and $0xfffffffffffffff0,%rsp", "call", "ud2",
            "mov %rdi,%rax", "mov %rsi,%rdi", "mov %rdx,%rsi", "mov %rcx,%rdx", "mov %r8,%r10", "mov %r9,%r8", "mov 0x8(%rsp),%r9",
            "syscall", "ret",
            "mov %rsi,%rsp", "xor %ebp,%ebp", "call *%rdi", "ud2",
            "mov $0xf,%eax", "syscall",
        ]
    };
    assert_eq!(instructions.len(), attendu.len(), "{sortie}");
    for (i, a) in instructions.iter().zip(attendu) {
        // objdump de GNU et llvm-objdump n'écrivent pas tout pareil (suffixes,
        // espaces, commentaires) : on compare le début, sans les « q » ni « l ».
        let normal = |s: &str| s.replace("callq", "call").replace("retq", "ret").replace("movq", "mov").replace("movl", "mov")
            .replace("xorl", "xor").replace("andq", "and").replace(", ", ",");
        let (i, a) = (normal(i), normal(a));
        assert!(i.starts_with(&a), "« {i} » au lieu de « {a} »\n{sortie}");
    }
}

#[test]
fn autonome_choix_du_mode() {
    let d = dossier("n4_mode");
    // Un programme qui demande la runtime : le socle, avec la raison.
    std::fs::write(d.join("prog.fari"), "quet t <- 3\ndist(t)\n").unwrap();
    let c = compiler(&d);
    assert!(c.status.success(), "{}", texte(&c.stderr));
    let e = texte(&c.stderr);
    assert_eq!(e.lines().count(), 1, "{e}");
    // macOS : le niveau 4 pas encore.
    const MACOS: &str = "fari compiler : mode socle (runtime incluse) — le niveau 4 ne vise pas encore macOS\n";
    if niveau_4() {
        assert!(e.starts_with("fari compiler : mode socle (runtime incluse) — sans runtime impossible : [prog.fari] Ligne 1 — « t » n'a pas de type"), "{e}");
    } else {
        assert_eq!(e, MACOS);
    }
    // --autonome : refus nommant la construction et ce qu'il faut écrire.
    let a = Command::new(FARI).args(["compiler", "prog.fari", "--autonome"]).args(option_cible()).current_dir(&d).output().unwrap();
    if linux() || windows() {
        assert_eq!(a.status.code(), Some(1));
        assert!(texte(&a.stderr).contains("Écrivez « quet t: entier <- … »"), "{}", texte(&a.stderr));
    } else {
        assert_eq!(a.status.code(), Some(2), "{}", texte(&a.stderr));
        assert!(texte(&a.stderr).contains("ne vise pas encore macOS"), "{}", texte(&a.stderr));
    }
    // --socle : la runtime, même pour un programme typé.
    std::fs::write(d.join("prog.fari"), "dist(1)\n").unwrap();
    let s = compiler_avec(&d, &["--socle"], "prog");
    assert!(s.status.success(), "{}", texte(&s.stderr));
    assert_eq!(texte(&s.stderr), "fari compiler : mode socle (runtime incluse) — demandé par --socle\n");
    // Un programme typé, en mode automatique : sans runtime sous Linux et
    // Windows ; le socle sous macOS, avec la raison exacte.
    let c = compiler(&d);
    assert!(c.status.success(), "{}", texte(&c.stderr));
    if niveau_4() {
        assert!(mode_autonome(&c), "{}", texte(&c.stderr));
    } else {
        assert_eq!(texte(&c.stderr), MACOS);
    }
}

#[test]
#[cfg_attr(any(fari_test_windows, fari_test_macos), ignore = "Linux seulement (conteneur à la racine vide)")]
fn autonome_conteneur_vide() {
    if !linux() || !lancable() {
        return;
    }
    // Aucun fichier autour : seul le noyau sert.
    let d = dossier("n4_vide");
    std::fs::write(d.join("prog.fari"), "quet n: entier <- 6\ndist(\"vide\", n * 7)\n").unwrap();
    let c = compiler(&d);
    assert!(c.status.success() && mode_autonome(&c), "{}", texte(&c.stderr));
    let lanceur = std::env::var_os("FARI_TEST_LANCEUR").filter(|l| !l.is_empty());
    let mut bwrap = Command::new("bwrap");
    bwrap.args(["--unshare-all", "--tmpfs", "/", "--ro-bind"]).arg(d.join("prog")).arg("/prog");
    if let Some(l) = &lanceur {
        bwrap.arg("--ro-bind").arg(l).arg("/lanceur");
    }
    bwrap.args(["--chdir", "/"]);
    if lanceur.is_some() {
        bwrap.arg("/lanceur");
    }
    match bwrap.arg("/prog").output() {
        Ok(o) if o.status.success() => assert_eq!(texte(&o.stdout), "vide 42\n"),
        Ok(o) => eprintln!("bwrap indisponible ici : {}", texte(&o.stderr)),
        Err(e) => eprintln!("bwrap absent : {e}"),
    }
}

// ─── Réels ────────────────────────────────────────────────────────────────

/// Générateur reproductible (xorshift64*), le même que celui des tests de
/// `fari_commun::reel`.
struct Hasard(u64);

impl Hasard {
    fn suivant(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    /// Un réel fini : bits quelconques, ou valeur d'ordre de grandeur
    /// courant (2⁻⁴⁰ à 2⁷⁰), décimal court, égalité d'arrondi, entier
    /// autour de 2⁵³, 2⁶³ ou 2⁶⁴.
    fn reel(&mut self) -> f64 {
        let h = self.suivant();
        let x = match h % 6 {
            0 => f64::from_bits(self.suivant()),
            1 | 2 => {
                let m = self.suivant() >> 11;
                let e = (self.suivant() % 111) as i32 - 40;
                (m as f64 / (1u64 << 53) as f64) * 2f64.powi(e)
            }
            3 => (self.suivant() % 2_000_000_001) as f64 / 10f64.powi((self.suivant() % 12) as i32),
            4 => (self.suivant() % (1 << 40)) as f64 / (1u64 << (self.suivant() % 45)) as f64,
            _ => {
                let base = [9007199254740992.0, 9223372036854775808.0, 18446744073709551616.0][(self.suivant() % 3) as usize];
                base + (self.suivant() % 4097) as f64 * 2.0 - 4096.0
            }
        };
        let x = if h >> 63 == 1 { -x } else { x };
        if x.is_finite() { x } else { 1.5 }
    }
}

/// Programme qui affiche `n` réels pris au hasard (graine `graine`), huit
/// par ligne : leurs littéraux (`{:?}`) se relisent à l'identique.
fn programme_de_reels(graine: u64, n: usize) -> String {
    let mut h = Hasard(graine);
    let mut s = String::new();
    for ligne in 0..n.div_ceil(8) {
        let valeurs: Vec<String> = (0..8.min(n - 8 * ligne)).map(|_| format!("{:?}", h.reel())).collect();
        s.push_str(&format!("dist({})\n", valeurs.join(", ")));
    }
    s
}

#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_reels_cas_limites() {
    if !niveau_4() {
        return;
    }
    let r = sans_runtime(
        "reels_limites",
        "quet a <- 0.1 + 0.2\ndist(a)\ndist(1.5, -2.25, 0.0, -0.0, 0.5, -0.5)\n\
         quet z <- 1e300\ndist(z, z * 10.0, -z * z, z * z - z * z, -(z * z - z * z))\n\
         dist(0.00048828125, 0.00146484375, 1125899906842624.25, 2461222.9166666665, 2.99999999999)\n\
         dist(5e-324, -5e-324, 2.2250738585072014e-308, 1.7976931348623157e308, -1.7976931348623157e308)\n\
         dist(9007199254740993.0, 9223372036854775808.0, 18446744073709551616.0, 1e21, 1e22, 1e-7, 1e-10, 1e-11)\n\
         dist(4503599627370496.5, 4503599627370497.5, 524288.1, 524287.9, 0.99999999995, 0.99999999994999)\n\
         quet n: entier <- 7\nquet r <- n / 2\ndist(\"n / 2 =\", r, n / 3, 1.0 / 7.0 * 1e15, n, vrai)\n",
    );
    assert_eq!(r.code, Some(0), "{}", r.erreurs);
    assert!(r.sortie.starts_with("0.3\n1.5 -2.25 0.0 -0.0 0.5 -0.5\n"), "{}", r.sortie);
    assert!(r.sortie.contains(" -∞ NaN NaN\n"), "{}", r.sortie);
}

/// Compile `source` sans runtime et compare au programme interprété
/// (sans passer par le socle, trop lent à compiler pour ces gros programmes).
fn interprete_et_autonome(nom: &str, source: &str) -> Execution {
    let d = dossier(&format!("n4_{nom}"));
    std::fs::write(d.join("prog.fari"), source).unwrap();
    compiler_n4(&d);
    let interprete = executer(Command::new(FARI).arg("prog.fari").current_dir(&d));
    exporter(&format!("n4_{nom}"), &d, "egal", &interprete);
    if lancable() {
        let compile = executer(natif(d.join(exe("prog"))).current_dir(&d));
        assert!(compile == interprete, "[{nom}] le programme compilé sans runtime diffère de l'interpréteur");
    }
    interprete
}

#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_reels_au_hasard() {
    if !niveau_4() {
        return;
    }
    // Comparés à l'interpréteur (fari_commun::reel) : 4 × 2 000 réels.
    for graine in 1..=4u64 {
        let r = interprete_et_autonome(&format!("reels_hasard_{graine}"), &programme_de_reels(graine.wrapping_mul(0x9e37_79b9_7f4a_7c15), 2000));
        assert_eq!(r.code, Some(0), "{}", r.erreurs);
        assert_eq!(r.sortie.lines().count(), 250);
    }
}

/// Le même, en grand : `FARI_REELS_N4=n cargo test --test compilation
/// autonome_reels_en_grand -- --ignored` (n réels, par programmes de 4 000).
#[test]
#[ignore]
fn autonome_reels_en_grand() {
    let n: usize = std::env::var("FARI_REELS_N4").ok().and_then(|v| v.parse().ok()).unwrap_or(400_000);
    for (k, debut) in (0..n).step_by(4000).enumerate() {
        let r = interprete_et_autonome(&format!("reels_grand_{k}"), &programme_de_reels(1000 + k as u64, 4000.min(n - debut)));
        assert_eq!(r.code, Some(0), "{}", r.erreurs);
    }
}

/// Programme qui affiche `n` restes `a % b` de réels pris au hasard.
fn programme_de_restes(graine: u64, n: usize) -> String {
    let mut h = Hasard(graine);
    let mut s = String::new();
    for ligne in 0..n.div_ceil(5) {
        let restes: Vec<String> = (0..5.min(n - 5 * ligne))
            .map(|_| {
                let a = h.reel();
                let b = match h.reel() {
                    0.0 => 1.5,
                    b => b,
                };
                format!("{a:?} % ({b:?})")
            })
            .collect();
        s.push_str(&format!("dist({})\n", restes.join(", ")));
    }
    s
}

#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_reels_calculs_et_erreurs() {
    if !niveau_4() {
        return;
    }
    // Reste du signe du diviseur, zéros signés, infinis et NaN.
    let r = sans_runtime(
        "reels_restes",
        "dist(5.5 % 2.0, -5.5 % 2.0, 5.5 % -2.0, -5.5 % -2.0, 0.0 % 3.0, -0.0 % 3.0, 4.0 % 2.0, -4.0 % 2.0)\n\
         dist(1e300 % 3.0, 5e-324 % 1e-320, 1e-320 % 5e-324, 1.7976931348623157e308 % 5e-324)\n\
         quet z <- 1e308 * 10.0\ndist(z % 2.0, 2.0 % z, -2.0 % z, (z - z) % 2.0, 3.0 % (z - z))\n\
         quet n: entier <- 7\nquet x <- 2.5\ndist(n % x, x % n, -n % x)\n",
    );
    assert_eq!(r.code, Some(0), "{}", r.erreurs);
    assert!(r.sortie.starts_with("1.5 0.5 -0.5 -1.5 0.0 -0.0 0.0 -0.0\n"), "{}", r.sortie);
    // Fonctions de réels, NaN dans une condition, chute d'une fonction réelle.
    let r = sans_runtime(
        "reels_fonctions",
        "savir moyenne(a: reel, b: reel) rend reel:\n    rendre (a + b) / 2.0\nci fine\n\
         savir positif(x: reel) rend bool:\n    rendre x > 0.0\nci fine\n\
         savir chute(x: reel) rend reel:\n    si x > 0.0:\n        rendre x\n    ci fine\nci fine\n\
         dist(moyenne(1.0, 2.0), positif(-0.0), positif(5e-324))\n\
         quet z <- 1e308 * 10.0\nquet nan <- z - z\n\
         si nan:\n    dist(\"NaN est vrai\", nan = nan, nan != nan, nan < 1.0)\nci fine\n\
         si -0.0:\n    dist(\"jamais\")\nci fine\n\
         dist(chute(1.5))\ndist(chute(-1.5))\n",
    );
    assert_eq!(r.sortie, "1.5 faux vrai\nNaN est vrai faux vrai faux\n1.5\n");
    assert_eq!(r.erreurs, "✦ Sagrament rompu — [prog.fari] Ligne 22 — 'chute' doit rendre 'reel', a rendu 'noient' (valeur : nul).\n");
    // Division et reste par zéro.
    for (nom, calcul, message) in [
        ("division", "dist(x / 0.0)", "Division par zéro."),
        ("division_moins_zero", "dist(x / -0.0)", "Division par zéro."),
        ("reste", "dist(x % 0.0)", "Modulo par zéro."),
        ("entier_par_reel", "quet n: entier <- 3\ndist(n / (x - x))", "Division par zéro."),
    ] {
        let r = sans_runtime(&format!("reels_erreur_{nom}"), &format!("quet x <- 1.5\ndist(x)\n{calcul}\n"));
        let ligne = 3 + calcul.matches('\n').count();
        assert_eq!((r.sortie.as_str(), r.code), ("1.5\n", Some(1)), "[{nom}]");
        assert_eq!(r.erreurs, format!("✦ Sagrament rompu — [prog.fari] Ligne {ligne} — {message}\n"), "[{nom}]");
    }
}

#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_reels_restes_au_hasard() {
    if !niveau_4() {
        return;
    }
    for graine in 1..=2u64 {
        let r = interprete_et_autonome(&format!("restes_hasard_{graine}"), &programme_de_restes(graine.wrapping_mul(0xd1b5_4a32_d192_ed03), 2000));
        assert_eq!(r.code, Some(0), "{}", r.erreurs);
    }
}

// ─── Fonctions prédéfinies, copies du niveau principal ────────────────────

#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_predefinies() {
    if !niveau_4() {
        return;
    }
    let source = "quet z <- 1e308 * 10.0\nquet nan <- z - z\nquet x <- 2.5\nquet n: entier <- -7\n\
         dist(abs(-x), abs(-0.0), abs(nan), abs(-z), racine(x), racine(16.0), racine(-0.0), racine(z), racine(nan))\n\
         dist(racine(n * n), racine(0), signe(-x), signe(0.0), signe(-0.0), signe(nan), signe(n), signe(0), signe(-n))\n\
         dist(entier(x), entier(-x), entier(1e300), entier(-1e300), entier(nan), entier(z), entier(n), reel(n), reel(x))\n\
         dist(min(x, 1.5, 3.0), max(x, 1.5, 3.0), min(n, 3, -9), max(n, 3, -9), min(x), max(n))\n\
         dist(min(-0.0, 0.0), min(0.0, -0.0), max(0.0, -0.0), max(-0.0, 0.0), min(nan, 1.0), min(1.0, nan), max(nan, 1.0), max(1.0, nan))\n\
         dist(arrondir(x, 1), arrondir(-0.04, 1), arrondir(2.675, 2), arrondir(1234.5, -2), arrondir(1e300, 2), arrondir(x, 400), arrondir(x, -400))\n\
         dist(arrondir(n, 2), plancher(n), plafond(n), troncature(n), arrondir(n))\n\
         quet k: entier <- plancher(x)\nquet j: entier <- plafond(-x)\nquet p: entier <- arrondir(x)\n\
         quet q: entier <- arrondir(-x)\nquet t: entier <- troncature(-x)\nquet a: entier <- abs(n)\n\
         dist(k, j, p, q, t, a)\n\
         k <- plancher(-0.5)\nj <- plafond(-0.5)\np <- arrondir(0.49999999999999994)\nq <- arrondir(-1.5)\nt <- troncature(1e18 + 0.5)\n\
         dist(k, j, p, q, t)\n\
         k <- plancher(9223372036854774784.0)\nj <- plafond(-9223372036854775808.0)\np <- arrondir(4503599627370495.5)\n\
         dist(k, j, p)\n\
         savir f(m: entier) rend entier:\n    rendre m\nci fine\n\
         savir g(y: reel) rend entier:\n    rendre arrondir(y)\nci fine\n\
         dist(f(plancher(x)), f(abs(n)), g(-2.5), g(1e15 + 0.5))\n\
         quet s: entier <- signe(-x)\nquet e: entier <- min(n, 3)\nquet fl: entier <- floor(x)\nquet ro: entier <- round(x)\n\
         quet ce: entier <- ceil(x)\nquet pe: entier <- partie_entiere(-x)\nquet ab: entier <- absolu(n)\n\
         dist(s + e, fl, ro, ce, pe, ab, minimum(x, 1.0), maximum(x, 1.0), float(n), int(x), en_nombre(-x), sqrt(x))\n";
    let r = sans_runtime_et_socle("predefinies", source);
    assert_eq!(r.code, Some(0), "{}", r.erreurs);
    assert_eq!(
        r.sortie,
        "2.5 0.0 NaN ∞ 1.5811388301 4.0 -0.0 ∞ NaN\n\
         7.0 0.0 -1 0 0 0 -1 0 1\n\
         2 -2 9223372036854775807 -9223372036854775808 0 9223372036854775807 -7 -7.0 2.5\n\
         1.5 3.0 -9 3 2.5 -7\n\
         0.0 -0.0 -0.0 0.0 1.0 NaN 1.0 NaN\n\
         2.5 -0.0 2.68 1200.0 1000000000000000052504760255204420248704468581108159154915854115511802457988908195786371375080447864043704443832883878176942523235360430575644792184786706982848387200926575803737830233794788090059368953234970799945081119038967640880074652742780142494579258788820056842838115669472196386865459400540160.0 NaN NaN\n\
         -7 -7 -7 -7 -7\n\
         2 -2 3 -3 -2 7\n\
         -1 0 0 -2 1000000000000000000\n\
         9223372036854774784 -9223372036854775808 4503599627370496\n\
         2 7 -3 1000000000000001\n\
         -8 2 3 3 -3 7 1.0 2.5 -7.0 2 -2 1.5811388301\n"
    );
}

/// Arrondis aux cas limites (demi juste en dessous de ½, 2⁵² − ½, plus
/// petit réel, zéros signés, chiffres après la virgule) : interpréteur,
/// sans runtime et socle, sur chaque système. Sous Windows, le `round` de
/// mingw-w64 donnait 1 pour 0.49999999999999994 ; tous passent par libm.
#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_arrondis_cas_limites() {
    if !niveau_4() {
        return;
    }
    // Sans runtime, l'entier rendu par un arrondi d'un réel doit être typé :
    // d'où les fonctions qui rendent un entier.
    let r = sans_runtime_et_socle(
        "arrondis",
        "savir ar(y: reel) rend entier:\n    rendre arrondir(y)\nci fine\n\
         savir pl(y: reel) rend entier:\n    rendre plancher(y)\nci fine\n\
         savir pf(y: reel) rend entier:\n    rendre plafond(y)\nci fine\n\
         savir tr(y: reel) rend entier:\n    rendre troncature(y)\nci fine\n\
         quet a <- 0.49999999999999994\nquet g <- 4503599627370495.5\nquet m <- 5e-324\nquet z <- -0.0\n\
         dist(ar(a), ar(-a), ar(0.5), ar(-0.5), ar(2.5), ar(-2.5), ar(g), ar(-g), ar(m))\n\
         dist(pl(a), pl(-a), pl(m), pl(-m), pl(z), pl(g), pl(-g), pl(-2.5))\n\
         dist(pf(a), pf(-a), pf(m), pf(-m), pf(z), pf(g), pf(-g), pf(-2.5))\n\
         dist(tr(a), tr(-a), tr(m), tr(-m), tr(z), tr(g), tr(-g), tr(-2.5))\n\
         dist(arrondir(0.049999999999999996, 1), arrondir(-0.049999999999999996, 1), arrondir(1.005, 2), arrondir(2.675, 2), arrondir(-2.675, 2))\n\
         dist(arrondir(0.125, 2), arrondir(-0.125, 2), arrondir(1234.5, -2), arrondir(-1250.0, -2), arrondir(a, 3), arrondir(z, 2), arrondir(-1.005, 2))\n",
    );
    assert_eq!(
        r.sortie,
        "0 0 1 -1 3 -3 4503599627370496 -4503599627370496 0\n\
         0 -1 0 -1 0 4503599627370495 -4503599627370496 -3\n\
         1 0 1 0 0 4503599627370496 -4503599627370495 -2\n\
         0 0 0 0 0 4503599627370495 -4503599627370495 -2\n\
         0.0 -0.0 1.0 2.68 -2.68\n\
         0.13 -0.13 1200.0 -1300.0 0.5 -0.0 -1.0\n"
    );
}

#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_predefinies_erreurs() {
    if !niveau_4() {
        return;
    }
    // Entier sans limite ou réel infini vers un `entier` typé : les erreurs
    // de l'interpréteur, valeur comprise.
    let fonctions = "savir f(m: entier) rend entier:\n    rendre m\nci fine\nsavir g(y: reel) rend entier:\n    rendre plafond(y)\nci fine\n";
    for (nom, calcul, message) in [
        ("plancher_grand", "quet k: entier <- plancher(x * 1e20)", "Variable 'k' : entier de 64 bits attendu, reçu un entier trop grand (valeur : 150000000000000000000)."),
        ("plancher_2_63", "quet k: entier <- plancher(9223372036854775808.0)", "Variable 'k' : entier de 64 bits attendu, reçu un entier trop grand (valeur : 9223372036854775808)."),
        ("plafond_negatif", "quet k: entier <- 0\nk <- plafond(-1e300)", "Variable 'k' : entier de 64 bits attendu, reçu un entier trop grand (valeur : -1000000000000000052504760255204420248704468581108159154915854115511802457988908195786371375080447864043704443832883878176942523235360430575644792184786706982848387200926575803737830233794788090059368953234970799945081119038967640880074652742780142494579258788820056842838115669472196386865459400540160)."),
        ("arrondir_infini", "quet z <- 1e308 * 10.0\nquet k: entier <- arrondir(-z)", "Variable 'k' : type 'entier' attendu, reçu 'reel' (valeur : -∞)."),
        ("troncature_nan", "quet z <- 1e308 * 10.0\nquet k: entier <- troncature(z - z)", "Variable 'k' : type 'entier' attendu, reçu 'reel' (valeur : NaN)."),
        ("argument", "dist(f(plancher(x * 1e19)))", "'f' : argument 'm' — entier de 64 bits attendu, reçu un entier trop grand (valeur : 15000000000000000000)."),
        ("resultat", "dist(g(1e19))", "'g' doit rendre un entier de 64 bits, a rendu un entier trop grand (valeur : 10000000000000000000)."),
        ("abs_min", "quet m0: entier <- -9223372036854775807\nquet m: entier <- m0 - 1\ndist(f(abs(m)))", "'f' : argument 'm' — entier de 64 bits attendu, reçu un entier trop grand (valeur : 9223372036854775808)."),
    ] {
        let source = format!("{fonctions}quet x <- 1.5\ndist(x)\n{calcul}\n");
        let r = sans_runtime(&format!("predefinies_erreur_{nom}"), &source);
        let ligne = source.lines().count();
        assert_eq!((r.sortie.as_str(), r.code), ("1.5\n", Some(1)), "[{nom}] {}", r.erreurs);
        let ligne = if nom == "resultat" { 5 } else { ligne };
        assert_eq!(r.erreurs, format!("✦ Sagrament rompu — [prog.fari] Ligne {ligne} — {message}\n"), "[{nom}]");
    }
}

/// Différence voulue avec l'interpréteur : la racine d'un négatif. Il écrit
/// un nombre complexe ; un programme compilé, sans runtime comme avec le
/// socle, s'arrête sur le même message et le même code de sortie.
#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_racine_d_un_negatif() {
    if !niveau_4() {
        return;
    }
    for (nom, source, f, valeur, complexe) in [
        ("reel", "quet x <- -2.5\ndist(racine(x))\n", "racine", "-2.5", "1.5811388301i\n"),
        ("entier", "quet n: entier <- -4\ndist(sqrt(n))\n", "sqrt", "-4", "2i\n"),
    ] {
        let d = dossier(&format!("n4_racine_{nom}"));
        std::fs::write(d.join("prog.fari"), source).unwrap();
        let interprete = executer(Command::new(FARI).arg("prog.fari").current_dir(&d));
        assert_eq!((interprete.sortie.as_str(), interprete.erreurs.as_str(), interprete.code), (complexe, "", Some(0)), "[{nom}]");
        compiler_n4(&d);
        let s = compiler_avec(&d, &["--socle"], "prog_socle");
        assert!(s.status.success() && texte(&s.stderr).contains("mode socle"), "[{nom}] {}", texte(&s.stderr));
        let message = format!(
            "✦ Sagrament rompu — [prog.fari] Ligne 2 — le résultat complexe de « {f} » pour {valeur} : pas encore \
             pris en charge par les programmes compilés (l'interpréteur l'exécute : « fari programme.fari »).\n"
        );
        // Pour un autre système : ce que fait le socle.
        let attendu = Execution { sortie: String::new(), erreurs: message.clone(), code: Some(1) };
        exporter(&format!("n4_racine_{nom}"), &d, "egal", &attendu);
        if lancable() {
            let autonome = executer(natif(d.join(exe("prog"))).current_dir(&d));
            let socle = executer(natif(d.join(exe("prog_socle"))).current_dir(&d));
            assert_eq!(autonome, socle, "[{nom}] sans runtime et socle diffèrent");
            assert_eq!(autonome, attendu, "[{nom}]");
        }
    }
}

/// Programme qui applique les fonctions prédéfinies à `n` réels et `n`
/// entiers pris au hasard.
fn programme_de_predefinies(graine: u64, n: usize) -> String {
    let mut h = Hasard(graine);
    let mut s = String::from(
        "quet x <- 0.0\nquet y <- 0.0\nquet n: entier <- 0\nquet m: entier <- 0\nquet a: entier <- 0\n\
         quet k1: entier <- 0\nquet k2: entier <- 0\nquet k3: entier <- 0\nquet k4: entier <- 0\n",
    );
    for _ in 0..n {
        let (x, y) = (h.reel(), h.reel());
        s.push_str(&format!("x <- {x:?}\ny <- {y:?}\n"));
        s.push_str(
            "dist(abs(x), racine(abs(x)), signe(x), entier(x), arrondir(x, 1), arrondir(x, 3), arrondir(x, -2), arrondir(x, 12))\n\
             dist(min(x, y), max(x, y), min(y, x, 0.5), max(-0.5, y, x), reel(entier(x)))\n",
        );
        if (-9223372036854775808.0..9223372036854775808.0).contains(&x) {
            s.push_str("k1 <- plancher(x)\nk2 <- plafond(x)\nk3 <- arrondir(x)\nk4 <- troncature(x)\ndist(k1, k2, k3, k4)\n");
        }
        // Entiers : de toutes tailles, sauf -2⁶³ (voir les erreurs).
        let bits = 1 + h.suivant() % 63;
        let (p, q) = ((h.suivant() >> (64 - bits)) as i64, (h.suivant() >> (h.suivant() % 64)) as i64);
        let (p, q) = (if h.suivant().is_multiple_of(2) { -p } else { p }, if h.suivant().is_multiple_of(2) { -q } else { q });
        s.push_str(&format!(
            "n <- {p}\nm <- {q}\na <- abs(n)\n\
             dist(a, signe(n), entier(n), reel(n), racine(reel(a)), min(n, m), max(n, m), min(m, n, 7), plancher(n), arrondir(m, 2))\n"
        ));
    }
    s
}

#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_predefinies_au_hasard() {
    if !niveau_4() {
        return;
    }
    // Comparées à l'interpréteur : 6 programmes de 100 tours (200 réels et
    // 200 entiers chacun). Des programmes courts : la mémoire du compilateur
    // croît plus vite que la longueur du niveau principal.
    for graine in 1..=6u64 {
        let r = interprete_et_autonome(
            &format!("predefinies_hasard_{graine}"),
            &programme_de_predefinies(graine.wrapping_mul(0xa076_1d64_78bd_642f), 100),
        );
        assert_eq!(r.code, Some(0), "{}", r.erreurs);
    }
}

/// Le même, en grand : `FARI_PREDEFINIES_N4=n cargo test --test compilation
/// autonome_predefinies_en_grand -- --ignored` (n tours, par programmes de 100).
#[test]
#[ignore]
fn autonome_predefinies_en_grand() {
    let n: usize = std::env::var("FARI_PREDEFINIES_N4").ok().and_then(|v| v.parse().ok()).unwrap_or(10_000);
    for (k, debut) in (0..n).step_by(100).enumerate() {
        let r = interprete_et_autonome(&format!("predefinies_grand_{k}"), &programme_de_predefinies(2000 + k as u64, 100.min(n - debut)));
        assert_eq!(r.code, Some(0), "{}", r.erreurs);
    }
}

#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_copies_du_principal() {
    if !niveau_4() {
        return;
    }
    // Une fonction copie, à sa définition, les variables du niveau principal
    // qu'elle lit : chaque appel repart de cette copie, qu'il peut changer
    // pour lui seul. Un entier y est sans type.
    let r = sans_runtime(
        "copies",
        "quet limite: entier <- 5\nquet taux <- 0.5\nquet actif <- vrai\n\
         savir f(n: entier) rend entier:\n    quet k: entier <- limite\n    si actif et n < limite:\n        dist(\"f\", n, limite, taux)\n        rendre k * n\n    ci fine\n    rendre k\nci fine\n\
         limite <- 9\ntaux <- 0.25\n\
         savir g(x: reel) rend reel:\n    taux <- taux * 2.0\n    actif <- non actif\n    dist(\"g\", taux, actif, limite)\n    rendre x * taux\nci fine\n\
         savir h() rend bool:\n    rendre limite > 8 et f(1) == 5\nci fine\n\
         savir maxi(n: entier) rend entier:\n    si n <= 0:\n        rendre limite\n    ci fine\n    rendre maxi(n - 1)\nci fine\n\
         dist(f(2), f(7), g(4.0), g(4.0), h(), maxi(3), limite, taux, actif)\n",
    );
    assert_eq!(r.code, Some(0), "{}", r.erreurs);
    assert_eq!(r.sortie, "f 2 5 0.5\ng 0.5 faux 9\ng 0.5 faux 9\nf 1 5 0.5\n10 5 2.0 2.0 vrai 9 9 0.25 vrai\n");
}

/// Copie de l'exécutable Windows `exe` avec une autre adresse de chargement
/// préférée (`ImageBase`) : le code ne doit dépendre d'aucune.
fn autre_base(exe: &[u8], base: u64) -> Vec<u8> {
    let mut o = exe.to_vec();
    let pe = u32::from_le_bytes(o[0x3C..0x40].try_into().unwrap()) as usize;
    o[pe + 24 + 24..pe + 24 + 32].copy_from_slice(&base.to_le_bytes());
    o
}

/// Windows (à l'essai, `--autonome`) : fib sans runtime, exécutable PE
/// qui ne dépend que de kernel32 ; même sortie, mêmes erreurs, même code
/// que l'interpréteur. Sous Wine, la même image tourne à plusieurs adresses
/// ; pour le vrai Windows, elle est aussi exportée avec une adresse
/// préférée déjà prise (0x7FFE0000, données partagées du noyau), ce qui
/// oblige le chargeur à la déplacer (Wine, lui, repasse alors par
/// `start.exe`, que son installation minimale des tests ne sait pas lancer).
#[test]
#[cfg_attr(not(fari_test_windows), ignore = "Windows seulement")]
fn autonome_windows_fib() {
    if !windows() {
        return;
    }
    let source = "savir fib(n: entier) rend entier:\n    si n < 2:\n        rendre n\n    ci fine\n    rendre fib(n - 1) + fib(n - 2)\nci fine\ndist(fib(27))\ndist(fib(-5))\n";
    let d = dossier("n4_windows_fib");
    std::fs::write(d.join("prog.fari"), source).unwrap();
    let c = compiler(&d);
    assert!(c.status.success() && mode_autonome(&c), "{}", texte(&c.stderr));
    let exe_ = std::fs::read(d.join(exe("prog"))).unwrap();
    assert!(exe_.len() < 8192, "{} octets", exe_.len());
    let interprete = executer(Command::new(FARI).arg("prog.fari").current_dir(&d));
    assert_eq!(interprete.sortie, "196418\n-5\n");
    exporter("n4_windows_fib", &d, "egal", &interprete);
    let deplace = dossier("n4_windows_fib_deplace");
    std::fs::write(deplace.join(exe("prog")), autre_base(&exe_, 0x7FFE_0000)).unwrap();
    exporter("n4_windows_fib_deplace", &deplace, "egal", &interprete);
    if !lancable() {
        return;
    }
    assert_eq!(executer(natif(d.join(exe("prog"))).current_dir(&d)), interprete);
    for base in [0x1_8000_0000u64, 0x2_0000_0000, 0x7FF6_1234_0000] {
        let nom = format!("prog_{base:x}.exe");
        std::fs::write(d.join(&nom), autre_base(&exe_, base)).unwrap();
        assert_eq!(executer(natif(d.join(&nom)).current_dir(&d)), interprete, "adresse {base:#x}");
    }
}

/// Windows : un texte accentué (et une longue ligne), sans runtime et avec
/// le socle, exportés
/// pour le vrai Windows de la CI, qui les lance aussi dans une vraie console
/// (genre « console ») et lit l'écran : WriteConsoleW, sans changer la page
/// de code. Sous Wine (sans console dans l'installation des tests), la
/// sortie redirigée doit être celle de l'interpréteur, octet pour octet.
#[test]
#[cfg_attr(not(fari_test_windows), ignore = "Windows seulement")]
fn autonome_windows_console() {
    if !windows() {
        return;
    }
    let d = dossier("n4_console");
    // 2 501 caractères, 5 000 octets : vers une console, le texte part par
    // morceaux de 1 Ko au plus, coupés entre deux caractères ; ici les
    // coupures tombent au milieu d'un « € » (motif de 6 octets).
    let longue = "aé€".repeat(833) + "aé";
    std::fs::write(d.join("prog.fari"), format!("dist(\"Bonjor, é ç € « Fari »\")\ndist(1, 2.5, vrai)\ndist(\"{longue}\")\n")).unwrap();
    compiler_n4(&d);
    let interprete = executer(Command::new(FARI).arg("prog.fari").current_dir(&d));
    assert_eq!(interprete.sortie, format!("Bonjor, é ç € « Fari »\n1 2.5 vrai\n{longue}\n"));
    exporter("n4_console", &d, "console", &interprete);
    let s = compiler_avec(&d, &["--socle"], "prog_socle");
    assert!(s.status.success(), "{}", texte(&s.stderr));
    let socle = dossier("socle_console");
    std::fs::copy(d.join(exe("prog_socle")), socle.join(exe("prog"))).unwrap();
    exporter("socle_console", &socle, "console", &interprete);
    if lancable() {
        for x in [exe("prog"), exe("prog_socle")] {
            assert_eq!(executer(natif(d.join(&x)).current_dir(&d)), interprete, "{x}");
        }
    }
}
