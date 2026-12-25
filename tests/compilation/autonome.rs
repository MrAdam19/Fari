//! Niveau 4 : programmes compilés sans runtime (`fari compiler --autonome`).

use super::*;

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
        ("boucle", "quet s: entier <- 0\nde i <- 1 jusques a 3:\n    s <- s + i\nci fine\n", "Ligne 3 — calcul sur « i », variable de boucle : c'est un entier sans type (sans limite). Copiez-la dans une variable typée (« quet k: entier <- i »)"),
        ("chiffres", "dist(7 // 2)\n", "Ligne 1 — calcul entre entiers écrits en chiffres"),
        ("parametre", "savir f(n):\n    rendre n\nci fine\ndist(f(2))\n", "Ligne 1 — le paramètre « n » de « f » n'a pas de type : écrivez « n: entier »"),
        ("sans_rend", "savir f(n: entier):\n    rendre n + 1\nci fine\ndist(f(2))\n", "Ligne 1 — « f » rend une valeur sans en déclarer le type : écrivez « rend entier »"),
        ("rend_texte", "savir f(n: entier) rend texte:\n    rendre \"a\"\nci fine\n", "Ligne 1 — « f » rend un texte"),
        ("capture", "quet limite: entier <- 10\nsavir f(n: entier) rend entier:\n    rendre n * limite\nci fine\ndist(f(2))\n", "passez-la en paramètre typé (« limite: entier »)"),
        ("texte", "quet s: texte <- \"a\"\n", "Ligne 1 — « s » est un texte"),
        ("liste", "quet n: entier <- 1\nquet l <- [n, 2]\n", "Ligne 2 — les listes, les dictionnaires et les parcours"),
        ("predefinie", "quet n: entier <- abs(-3)\n", "Ligne 1 — la fonction prédéfinie « abs »"),
        ("assaier", "assaier:\n    dist(1)\nsi damno e:\n    dist(2)\nci fine\n", "Ligne 1 — « assaier »"),
        ("reel_affiche", "quet r <- 2.5\ndist(r)\n", "Ligne 2 — afficher un réel"),
        ("change_type", "quet r <- 1.5\nr <- vrai\n", "Ligne 2 — « r » change de type (reel puis bool)"),
        ("procedure_valeur", "savir p(n: entier):\n    dist(n)\nci fine\nquet b <- p(1)\n", "Ligne 4 — la valeur de « p », qui ne rend rien"),
        ("valeur_dist", "quet b <- dist(1)\n", "Ligne 1 — la valeur de « dist »"),
        ("bool_calcul", "quet b <- vrai\nquet n: entier <- 1\ndist(n + b)\n", "Ligne 3 — calcul avec un booléen"),
        ("reel_modulo", "quet r <- 2.5\nquet s <- r % 2.0\n", "Ligne 2 — « // », « % » et « ** » avec un réel"),
        ("sans_valeur", "quet z\n", "Ligne 1 — « z » est déclarée sans valeur"),
        ("fonction_valeur", "savir f(n: entier) rend entier:\n    rendre n\nci fine\nquet g <- f\n", "« f » est employée comme valeur"),
        ("mauvais_type", "quet v: bool <- 1\n", "Ligne 1 — un « entier » là où « bool » est attendu"),
        ("reel_recoit_entier", "quet n: entier <- 1\nquet r: reel <- n\n", "Ligne 2 — un « entier » là où « reel » est attendu"),
        ("argument", "savir f(b: bool):\n    dist(b)\nci fine\nf(1)\n", "Ligne 4 — un « entier » là où « bool » est attendu"),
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

/// Le niveau 4 ne vise que Linux : ailleurs, ces tests ne s'appliquent pas.
fn linux() -> bool {
    cible().starts_with("linux")
}

/// Compile `source` (mode automatique) : il doit l'être sans runtime ; puis
/// compare au programme interprété (sortie, erreurs, code), et au même
/// programme compilé avec le socle (voir `deux_fois`).
fn sans_runtime(nom: &str, source: &str) -> Execution {
    let d = dossier(&format!("n4_{nom}"));
    std::fs::write(d.join("prog.fari"), source).unwrap();
    let c = compiler(&d);
    assert!(c.status.success(), "[{nom}] {}", texte(&c.stderr));
    assert!(mode_autonome(&c), "[{nom}] le niveau 4 devait être choisi : {}", texte(&c.stderr));
    deux_fois(&format!("n4_{nom}"), source)
}

#[test]
fn autonome_fib_et_nombres_negatifs() {
    if !linux() {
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
fn autonome_erreurs_des_entiers() {
    if !linux() {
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
fn autonome_chute_et_lever() {
    if !linux() {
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
fn autonome_boucles_et_conditions() {
    if !linux() {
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
fn autonome_modules() {
    if !linux() {
        return;
    }
    // Le rapport d'une erreur dans un module nomme le module.
    let d = dossier("n4_modules");
    std::fs::write(d.join("outils.fari"), "savir moitie(n: entier) rend entier:\n    rendre n // (n - n)\nci fine\n").unwrap();
    std::fs::write(d.join("prog.fari"), "querre \"outils\"\ndist(\"avant\")\ndist(moitie(4))\n").unwrap();
    let c = compiler(&d);
    assert!(c.status.success() && mode_autonome(&c), "{}", texte(&c.stderr));
    let interprete = executer(Command::new(FARI).arg("prog.fari").current_dir(&d));
    assert!(interprete.erreurs.contains("[outils.fari] Ligne 2 — Division entière par zéro."), "{}", interprete.erreurs);
    if lancable() {
        assert_eq!(executer(natif(d.join("prog")).current_dir(&d)), interprete);
    }
}

#[test]
fn autonome_pile_epuisee() {
    if !linux() {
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
    let c = compiler(&d);
    assert!(c.status.success() && mode_autonome(&c), "{}", texte(&c.stderr));
    exporter("n4_pile", &d, "pile", &Execution { sortie: "100000\n".into(), erreurs: String::new(), code: None });
    if !lancable() {
        return;
    }
    let r = executer(&mut natif(d.join("prog")));
    assert_eq!(r.sortie, "100000\n");
    assert_eq!(r.code, None, "arrêt par un signal (SIGABRT), comme l'interpréteur");
    // Le message de Rust, au numéro du fil près (et, sous qemu, sa ligne à lui).
    let e = r.erreurs.lines().collect::<Vec<_>>();
    assert_eq!(e[0], "", "{}", r.erreurs);
    assert!(e[1].starts_with("thread 'main' (") && e[1].ends_with(") has overflowed its stack"), "{}", r.erreurs);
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
fn autonome_sortie_fermee() {
    if !linux() {
        return;
    }
    let d = dossier("n4_tuyau");
    std::fs::write(d.join("prog.fari"), "de i <- 1 jusques a 1000000:\n    dist(i)\nci fine\n").unwrap();
    let c = compiler(&d);
    assert!(c.status.success() && mode_autonome(&c), "{}", texte(&c.stderr));
    exporter("n4_tuyau", &d, "tuyau", &Execution { sortie: "1\n".into(), erreurs: String::new(), code: Some(141) });
    if !lancable() {
        return;
    }
    let mut enfant = natif(d.join("prog")).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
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
    if linux() {
        assert!(e.starts_with("fari compiler : mode socle (runtime incluse) — sans runtime impossible : [prog.fari] Ligne 1 — « t » n'a pas de type"), "{e}");
    } else {
        assert_eq!(e, "fari compiler : mode socle (runtime incluse) — le niveau 4 ne vise encore que Linux\n");
    }
    // --autonome : refus nommant la construction et ce qu'il faut écrire.
    let a = Command::new(FARI).args(["compiler", "prog.fari", "--autonome"]).args(option_cible()).current_dir(&d).output().unwrap();
    if linux() {
        assert_eq!(a.status.code(), Some(1));
        assert!(texte(&a.stderr).contains("Écrivez « quet t: entier <- … »"), "{}", texte(&a.stderr));
    } else {
        assert_eq!(a.status.code(), Some(2), "{}", texte(&a.stderr));
        assert!(texte(&a.stderr).contains("ne vise encore que Linux"), "{}", texte(&a.stderr));
    }
    // --socle : la runtime, même pour un programme typé.
    std::fs::write(d.join("prog.fari"), "dist(1)\n").unwrap();
    let s = compiler_avec(&d, &["--socle"], "prog");
    assert!(s.status.success(), "{}", texte(&s.stderr));
    if linux() {
        assert_eq!(texte(&s.stderr), "fari compiler : mode socle (runtime incluse) — demandé par --socle\n");
        let c = compiler(&d);
        assert!(mode_autonome(&c));
    }
}

#[test]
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
