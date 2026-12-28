//! Niveau 4 : les textes sans runtime (comparés, mis bout à bout, répétés,
//! mesurés, écrits ; variables, paramètres, résultats, copies du niveau
//! principal), avec leur allocateur : comparés à l'interpréteur et au socle,
//! instrumentés (fuites, doubles libérations), mémoire épuisée, tailles
//! impossibles et charge. Puis les nombres et les booléens mis en texte
//! (`texte + nombre`, textes interpolés, `texte(x)`), de même.

use super::*;

/// Ligne du mode d'un programme instrumenté.
fn mode_instrumente(valeur: &str) -> String {
    format!("fari compiler : mode autonome (niveau 4, sans runtime), instrumenté (FARI_INSTRUMENTE={valeur}, pour les tests)\n")
}

/// Compile `prog.fari` de `d` en mode automatique et instrumenté
/// (`FARI_INSTRUMENTE` = `valeur`), vers `sortie`.
pub(super) fn compiler_instrumente(d: &Path, valeur: &str, sortie: &str) -> Output {
    let c = Command::new(FARI)
        .args(["compiler", "prog.fari", "-o", &exe(sortie)])
        .args(option_cible())
        .env("FARI_SOCLE", socle())
        .env("FARI_INSTRUMENTE", valeur)
        .current_dir(d)
        .output()
        .unwrap();
    assert!(c.status.success(), "{}", texte(&c.stderr));
    assert_eq!(texte(&c.stderr), mode_instrumente(valeur));
    c
}

/// Comme [`sans_runtime_et_socle`] ; puis le même programme instrumenté
/// doit faire exactement de même (aucune fuite, aucune double libération).
/// Sous Windows, il est exporté (« n4_instrumente_nom ») pour le vrai
/// Windows de la CI.
pub(super) fn textes_verifies(nom: &str, source: &str) -> Execution {
    let r = sans_runtime_et_socle(nom, source);
    let d = dossier(&format!("n4i_{nom}"));
    std::fs::write(d.join("prog.fari"), source).unwrap();
    compiler_instrumente(&d, "1", "prog");
    if windows() {
        exporter(&format!("n4_instrumente_{nom}"), &d, "egal", &r);
    }
    if lancable() {
        let i = executer(natif(d.join(exe("prog"))).current_dir(&d));
        assert_eq!(i, r, "[{nom}] le programme instrumenté diffère");
    }
    r
}

/// Le programme des textes : chaque opération, ses cas limites (vide,
/// répétitions nulles ou négatives, accents et emoji, grands textes), les
/// fonctions `(texte) -> texte`, valeurs par défaut, récursion, boucles,
/// copies du niveau principal.
const TEXTES: &str = "quet vide <- \"\"\nquet a <- \"ab\"\nquet e: texte <- \"été ☀ 😀\"\n\
    quet n: entier <- 3\nquet z: entier <- 0\nquet m: entier <- -2\n\
    dist(a + vide, vide + a, vide + vide, a + a + a, e + a)\n\
    dist(a * n, n * a, a * z, a * m, vide * n, a * 1, \"-\" * 10, (a + \"c\") * 2, z * a)\n\
    dist(longueur(vide), longueur(a), longueur(e), len(e + e), longueur(e * n))\n\
    dist(a = \"ab\", a != \"ab\", a < \"abc\", \"abc\" < a, a <= a, a >= \"b\", \"b\" > a, vide < a, e > a)\n\
    dist(\"é\" < \"z\", \"z\" < \"é\", \"Z\" < \"a\", a = a + vide, (a + \"c\") = \"abc\", vide = \"\", vide != vide)\n\
    dist(\"\", vide, \"[\" + vide + \"]\")\n\
    dist()\n\
    savir repete(t: texte, k: entier) rend texte:\n\
    \x20   quet r: texte <- \"\"\n\
    \x20   quet i: entier <- 0\n\
    \x20   in quant i < k:\n\
    \x20       r <- r + t\n\
    \x20       i <- i + 1\n\
    \x20   ci fine\n\
    \x20   rendre r\n\
    ci fine\n\
    savir miroir(t: texte, k: entier) rend texte:\n\
    \x20   si k = 0:\n\
    \x20       rendre t\n\
    \x20   ci fine\n\
    \x20   rendre \"(\" + miroir(t, k - 1) + \")\"\n\
    ci fine\n\
    savir salut(nom: texte <- \"monde\") rend texte:\n\
    \x20   rendre \"Bonjor, \" + nom + \" !\"\n\
    ci fine\n\
    savir plus_long(x: texte, y: texte) rend texte:\n\
    \x20   rendre x si longueur(x) >= longueur(y) autrement y\n\
    ci fine\n\
    savir montre(t: texte):\n\
    \x20   dist(\"<\", t, \">\")\n\
    ci fine\n\
    dist(repete(\"xy\", 4), repete(\"\", 5), repete(e, 0), miroir(\"o\", 5), salut(), salut(\"Adam\"))\n\
    dist(plus_long(\"abc\", \"de\"), plus_long(\"\", \"z\"), plus_long(e, a))\n\
    montre(e)\nmontre(repete(a, 2))\nrepete(\"perdu\", 3)\n\
    quet ligne <- \"\"\nquet k: entier <- 0\n\
    in quant k < 60:\n\
    \x20   ligne <- ligne + \"=\" * k\n\
    \x20   k <- k + 1\n\
    ci fine\n\
    dist(longueur(ligne))\n\
    quet grand <- \"abc\" * 30000\nquet g2 <- grand + grand\n\
    dist(longueur(g2), g2 = grand * 2, g2 > grand, grand < g2, longueur(grand * 40))\n\
    grand <- \"z\"\ng2 <- g2 + \"!\"\n\
    dist(grand, longueur(g2), longueur(\"€\" * 100000))\n\
    savir globales():\n\
    \x20   dist(\"globales :\", a, e)\n\
    ci fine\n\
    globales()\n\
    quet t: texte <- a\nt <- t + t\nt <- t\ndist(t, a)\n\
    quet choix <- a si n > 2 autrement e\ndist(choix)\n";

#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_textes() {
    if !niveau_4() {
        return;
    }
    let r = textes_verifies("textes", TEXTES);
    assert_eq!(r.code, Some(0), "{}", r.erreurs);
    let lignes: Vec<&str> = r.sortie.lines().collect();
    assert_eq!(lignes[0], "ab ab  ababab été ☀ 😀ab");
    assert_eq!(lignes[1], "ababab ababab    ab ---------- abcabc ");
    assert_eq!(lignes[2], "0 2 7 14 21");
    assert_eq!(lignes[3], "vrai faux vrai faux vrai faux vrai vrai vrai");
    // « é » (0xC3 0xA9) vient après « z » : l'ordre des octets.
    assert_eq!(lignes[4], "faux vrai vrai vrai vrai vrai faux");
    assert_eq!(&lignes[5..], [
        "  []", "", "xyxyxyxy   (((((o))))) Bonjor, monde ! Bonjor, Adam !", "abc z été ☀ 😀",
        "< été ☀ 😀 >", "< abab >", "1770", "180000 vrai vrai vrai 3600000", "z 180001 100000", "globales : ab été ☀ 😀",
        "abab ab", "ab",
    ]);
}

/// Erreurs au milieu des calculs de textes : la même erreur, à la même
/// ligne, et rien de perdu (le programme instrumenté le vérifie).
#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_textes_erreurs() {
    if !niveau_4() {
        return;
    }
    let fonctions = "savir div(x: entier) rend texte:\n    quet q: entier <- 10 // x\n    rendre \"q\" * q\nci fine\n\
        savir oui(b: bool) rend texte:\n    si b:\n        rendre \"oui\"\n    ci fine\nci fine\n";
    for (nom, suite, message) in [
        ("division", "quet t <- \"début\"\ndist(t + div(5))\ndist(t + div(0) + \"jamais\")\n", "Ligne 2 — Division entière par zéro.\n"),
        ("sans_rendre", "quet t <- oui(vrai) * 2\ndist(t, oui(faux) + t)\n", "Ligne 11 — 'oui' doit rendre 'texte', a rendu 'noient' (valeur : nul).\n"),
        ("lever", "quet t <- \"a\" * 1000\nsi longueur(t) > 10:\n    lever \"trop long\"\nci fine\n", "Ligne 12 — trop long\n"),
        ("boucle", "quet t <- \"\"\nquet i: entier <- 3\nin quant vrai:\n    t <- t + div(i)\n    i <- i - 1\nci fine\n", "Ligne 2 — Division entière par zéro.\n"),
        // Des nombres mis en texte, puis l'erreur.
        ("conversion", "quet n: entier <- 0\nquet t <- \"a\" + 7 + vrai + 2.5\ndist(t + (10 // n))\n", "Ligne 12 — Division entière par zéro.\n"),
        ("interpolation", "quet k: entier <- 2\nin quant vrai:\n    dist(\"k = {k}, q = {div(k)}\")\n    k <- k - 1\nci fine\n", "Ligne 2 — Division entière par zéro.\n"),
    ] {
        let r = textes_verifies(&format!("textes_erreur_{nom}"), &format!("{fonctions}{suite}"));
        assert_eq!(r.code, Some(1), "[{nom}] {}", r.erreurs);
        assert!(r.erreurs.ends_with(message), "[{nom}] {}", r.erreurs);
    }
}

/// Programmes de textes au hasard (germe fixe) : chacun comparé à
/// l'interpréteur et au socle, puis instrumenté.
#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_textes_au_hasard() {
    if !niveau_4() {
        return;
    }
    // Générateur congruentiel : le même programme à chaque fois.
    let mut germe: u64 = 0x5eed_7e47e5;
    let mut hasard = move |n: usize| {
        germe = germe.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (germe >> 33) as usize % n
    };
    let morceaux = ["\"\"", "\"a\"", "\"bc\"", "\"é\"", "\"😀x\"", "\"zz\"", "\"ab\""];
    let comparaisons = ["=", "!=", "<", ">", "<=", ">="];
    // Peu de programmes sous Wine ou QEMU (plus lents), chacun assez long.
    let (programmes, instructions) = if lancable() && std::env::var_os("FARI_TEST_LANCEUR").is_some() { (3, 60) } else { (10, 60) };
    for p in 0..programmes {
        let mut s = String::from("quet v0 <- \"x\"\nquet v1 <- \"\"\nquet v2 <- \"é\"\nquet k: entier <- 2\n");
        for _ in 0..instructions {
            let terme = |h: &mut dyn FnMut(usize) -> usize| -> String {
                match h(4) {
                    0 => morceaux[h(morceaux.len())].to_string(),
                    1 => format!("v{}", h(3)),
                    2 => format!("(v{} * {})", h(3), h(4) as i64 - 1),
                    _ => format!("(v{} + {})", h(3), morceaux[h(morceaux.len())]),
                }
            };
            let a = terme(&mut hasard);
            let b = terme(&mut hasard);
            match hasard(5) {
                0 | 1 => s.push_str(&format!("v{} <- {a} + {b}\n", hasard(3))),
                2 => s.push_str(&format!("v{} <- {a} * k\nk <- (k + 1) % 4\n", hasard(3))),
                3 => s.push_str(&format!("dist({a} {} {b}, longueur({a}))\n", comparaisons[hasard(comparaisons.len())])),
                _ => s.push_str(&format!("dist({a}, {b})\n")),
            }
            // Les textes restent courts.
            for v in 0..3 {
                s.push_str(&format!("si longueur(v{v}) > 40:\n    v{v} <- \"r\"\nci fine\n"));
            }
        }
        s.push_str("dist(v0, v1, v2)\n");
        let r = textes_verifies(&format!("textes_hasard_{p}"), &s);
        assert_eq!(r.code, Some(0), "[{p}] {}\n{s}", r.erreurs);
    }
}

/// Le mode instrumenté voit une fuite et une double libération voulues ;
/// une autre valeur est refusée ; avec le socle, il est sans effet (et la
/// ligne du mode le dit).
#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_textes_instrumente() {
    if !niveau_4() {
        return;
    }
    let d = dossier("n4i_fautes");
    std::fs::write(d.join("prog.fari"), TEXTES).unwrap();
    compiler_instrumente(&d, "fuite", "fuite");
    compiler_instrumente(&d, "double", "double");
    let c = Command::new(FARI).args(["compiler", "prog.fari"]).args(option_cible()).env("FARI_INSTRUMENTE", "oui").current_dir(&d).output().unwrap();
    assert_eq!(c.status.code(), Some(2));
    assert_eq!(texte(&c.stderr), "fari compiler : FARI_INSTRUMENTE=« oui » inconnu (1, collisions, fuite ou double ; réservé aux tests)\n");
    let c = Command::new(FARI)
        .args(["compiler", "prog.fari", "--socle", "-o", &exe("socle")])
        .args(option_cible())
        .env("FARI_SOCLE", socle())
        .env("FARI_INSTRUMENTE", "1")
        .current_dir(&d)
        .output()
        .unwrap();
    assert!(c.status.success(), "{}", texte(&c.stderr));
    assert_eq!(texte(&c.stderr), "fari compiler : mode socle (runtime incluse) — demandé par --socle ; FARI_INSTRUMENTE sans effet (niveau 4 seulement)\n");
    if !lancable() {
        return;
    }
    let f = executer(natif(d.join(exe("fuite"))).current_dir(&d));
    assert_eq!(f.code, Some(98), "{}", f.erreurs);
    let fuite = f.erreurs.lines().last().unwrap_or_default();
    assert!(fuite.starts_with("fari (instrumenté) : fuite de mémoire : ") && fuite.ends_with(" octet(s)."), "{}", f.erreurs);
    let x = executer(natif(d.join(exe("double"))).current_dir(&d));
    assert_eq!(x.code, Some(99), "{}", x.erreurs);
    assert!(x.erreurs.ends_with("fari (instrumenté) : double libération d'un bloc.\n"), "{}", x.erreurs);
}

/// Masque le numéro du fil dans le message d'une panique de Rust.
fn sans_fil(erreurs: &str) -> String {
    let mut r = String::new();
    let mut reste = erreurs;
    while let Some(i) = reste.find("thread 'main' (") {
        let debut = i + "thread 'main' (".len();
        r.push_str(&reste[..debut]);
        let chiffres = reste[debut..].bytes().take_while(u8::is_ascii_digit).count();
        r.push('N');
        reste = &reste[debut + chiffres..];
    }
    r.push_str(reste);
    r
}

/// Le signal qui a arrêté le programme (Linux).
fn signal(o: &Output) -> Option<i32> {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        o.status.signal()
    }
    #[cfg(not(unix))]
    {
        let _ = o;
        None
    }
}

/// Mémoire épuisée (un texte de 2 Po) et tailles impossibles : les messages
/// de Rust, puis l'arrêt du socle (SIGABRT sous Linux) ; sous Windows, le
/// programme sans runtime et le socle sont exportés (genre « memoire ») :
/// la CI compare leurs codes sur le vrai Windows et affiche celui du socle.
#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_textes_memoire() {
    if !niveau_4() {
        return;
    }
    let note = "note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace\n";
    for (nom, source, erreurs) in [
        ("epuisee", "dist(\"avant\")\nquet n: entier <- 1000000000000000\ndist(\"ab\" * n)\ndist(\"jamais\")\n",
            format!("memory allocation of 2000000000000000 bytes failed\n{note}")),
        ("capacite", "dist(\"avant\")\nquet n: entier <- 4611686018427387904\ndist(\"ab\" * n)\n", "\nthread 'main' (N) panicked at ".to_string()),
        ("produit", "dist(\"avant\")\nquet n: entier <- 9223372036854775807\ndist(\"abc\" * n)\n", "\nthread 'main' (N) panicked at ".to_string()),
    ] {
        let d = dossier(&format!("n4_memoire_{nom}"));
        std::fs::write(d.join("prog.fari"), source).unwrap();
        compiler_n4(&d);
        let s = compiler_avec(&d, &["--socle"], "prog_socle");
        assert!(s.status.success(), "{}", texte(&s.stderr));
        let interprete = Command::new(FARI).arg("prog.fari").current_dir(&d).stdin(Stdio::null()).output().unwrap();
        let attendu = Execution { sortie: texte(&interprete.stdout), erreurs: sans_fil(&texte(&interprete.stderr)), code: None };
        assert_eq!(attendu.sortie, "avant\n", "[{nom}]");
        assert!(attendu.erreurs.starts_with(&erreurs), "[{nom}] {}", attendu.erreurs);
        if nom != "epuisee" {
            assert!(attendu.erreurs.ends_with(&format!(":\ncapacity overflow\n{note}")), "[{nom}] {}", attendu.erreurs);
        }
        if windows() {
            exporter_exe(&format!("n4_memoire_{nom}"), &d, "prog", "memoire", &attendu);
            exporter_exe(&format!("socle_memoire_{nom}"), &d, "prog_socle", "memoire", &attendu);
        }
        if !lancable() {
            continue;
        }
        let lancer = |x: &str| natif(d.join(exe(x))).current_dir(&d).stdin(Stdio::null()).output().unwrap();
        let (n4, socle) = (lancer("prog"), lancer("prog_socle"));
        for (x, o) in [("n4", &n4), ("socle", &socle)] {
            assert_eq!(texte(&o.stdout), attendu.sortie, "[{nom}] {x}");
            // Sous qemu, sa propre ligne sur l'arrêt du programme.
            let e: String = sans_fil(&texte(&o.stderr)).split_inclusive('\n').filter(|l| !l.starts_with("qemu: uncaught target signal")).collect();
            // Sous Windows, la bibliothèque de Rust écrit `library/alloc\src\…`.
            let e = if windows() { e.replace('\\', "/") } else { e };
            assert_eq!(e, attendu.erreurs, "[{nom}] {x}");
        }
        // Le même arrêt que le socle.
        assert_eq!((n4.status.code(), signal(&n4)), (socle.status.code(), signal(&socle)), "[{nom}]");
        if linux() && std::env::var_os("FARI_TEST_LANCEUR").is_none() {
            assert_eq!(signal(&n4), Some(6), "[{nom}] SIGABRT attendu");
        }
    }
}

/// Charge : des centaines de milliers de textes créés et lâchés, petits et
/// grands, et un texte qui grandit, dans une mémoire bornée (sous Linux,
/// 64 Mo d'espace d'adresses ; sur le vrai Windows, la CI les lance dans un
/// « job » limité). Puis le même programme instrumenté, plus court.
#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_textes_charge() {
    if !niveau_4() {
        return;
    }
    let source = |tours: i64, grands: i64, croissance: i64| format!(
        "quet total: entier <- 0\nquet i: entier <- 0\n\
         in quant i < {tours}:\n    quet t <- \"x\" * (i % 3000)\n    quet u <- t + \"é\"\n    quet l: entier <- longueur(u)\n    total <- total + l\n    i <- i + 1\nci fine\n\
         i <- 0\nin quant i < {grands}:\n    quet g <- \"abcd\" * (250000 + i)\n    quet l: entier <- longueur(g)\n    total <- total + l\n    i <- i + 1\nci fine\n\
         quet s <- \"\"\ni <- 0\nin quant i < {croissance}:\n    s <- s + \"ab\"\n    i <- i + 1\nci fine\n\
         dist(total, longueur(s))\n");
    let r = sans_runtime("textes_charge", &source(200000, 300, 20000));
    assert_eq!(r.code, Some(0), "{}", r.erreurs);
    let petits: i64 = (0..200000i64).map(|i| i % 3000 + 1).sum();
    let grands: i64 = (0..300i64).map(|i| 4 * (250000 + i)).sum();
    assert_eq!(r.sortie, format!("{} 40000\n", petits + grands));
    let d = dossier("n4_charge");
    std::fs::write(d.join("prog.fari"), source(200000, 300, 20000)).unwrap();
    compiler_n4(&d);
    if windows() {
        // Sur le vrai Windows, sous plafond, avec la version socle pour
        // comparer les pics de mémoire.
        exporter("n4_charge_textes", &d, "charge", &r);
        let s = compiler_avec(&d, &["--socle"], "prog_socle");
        assert!(s.status.success(), "{}", texte(&s.stderr));
        exporter_exe("socle_charge_textes", &d, "prog_socle", "charge", &r);
    }
    if lancable() && linux() && std::env::var_os("FARI_TEST_LANCEUR").is_none() {
        let o = Command::new("sh")
            .args(["-c", "ulimit -v 65536 && exec ./prog"])
            .current_dir(&d)
            .stdin(Stdio::null())
            .output()
            .unwrap();
        assert_eq!(texte(&o.stdout), r.sortie, "{}", texte(&o.stderr));
        assert!(o.status.success());
    }
    // Instrumenté (les blocs libérés n'y sont jamais repris) : plus court.
    textes_verifies("textes_charge_instrumente", &source(5000, 5, 2000));
}

/// Les nombres et les booléens mis en texte : `texte + nombre` dans les deux
/// sens, textes interpolés (et plus de 64 morceaux, coupés en paquets par
/// l'analyseur), `texte(x)` et ses autres noms ; entiers extrêmes, réels
/// particuliers (zéros signés, infinis, NaN, très grands et très petits),
/// entiers sans type (variable de boucle, résultat d'une prédéfinie, copie
/// du niveau principal), paramètres, résultats et récursion.
const CONVERSIONS: &str = r#"quet n: entier <- -42
quet z: entier <- 0
quet grand: entier <- 9223372036854775807
quet petit: entier <- -9223372036854775807
petit <- petit - 1
quet r <- 2.5
quet b <- vrai
quet t <- "x"
quet vide <- ""
dist(t + n, n + t, t + z, t + r, r + t, t + b, b + t, faux + vide, vide + 0, "a" + 5, -7 + "z")
dist("n = {n}, r = {r}, b = {b}, t = {t}, vide = [{vide}]")
dist(texte(n), texte(r), texte(b), texte(t), str(1.0), chaine(-0.0), en_chaine(faux), texte(texte(n) + texte(r)))
dist("{grand} {petit}", longueur(texte(grand)), longueur("{petit}"))
quet inf <- infini
quet nan <- inf - inf
dist("{inf} {-inf} {nan} {0.0} {-0.0} {2.0} {1e16} {1e15} {1e-5} {1e-7} {0.1 + 0.2} {1.0 / 3.0} {r / 3.0}")
dist("{1e300}")
dist("{-1.7976931348623157e308}", longueur("{5e-324}"), longueur(texte(1e300) * 3))
dist("{{littéral}} {n}{n}{{{n}}}")
dist("{n * 2} {r * 2} {n < 0} {t + t} {t * 3} {longueur(t)} {z = 0}")
savir f(x: entier) rend texte:
    rendre "<" + x + ">"
ci fine
savir g(x: reel, y: bool) rend texte:
    rendre "g({x}, {y})"
ci fine
savir h(t: texte, k: entier) rend texte:
    si k = 0:
        rendre t
    ci fine
    rendre h(t + k, k - 1)
ci fine
dist(f(3) + f(-1), g(0.5, faux), g(-0.0, vrai), h("", 5), h("é", 3))
de i <- 1 jusques a 3:
    dist("tour {i} : " + texte(i) + i)
ci fine
savir globale() rend texte:
    rendre "n vaut {n}, r vaut {r}, b vaut {b}"
ci fine
dist(globale())
quet s <- ""
quet k: entier <- 0
in quant k < 200:
    s <- s + k
    k <- k + 1
ci fine
dist(longueur(s), s * 0 + "fin")
quet l: entier <- longueur(s)
dist("longueur {l}, signe {signe(n)}, min {min(n, z)}, longueur de s {longueur(s)}")
quet m <- "" + b
m <- m + (n > 0)
dist(m, m = "vraifaux", texte(n) = "-42", "{r}" < "3")
"#;

/// [`CONVERSIONS`], puis une ligne de plus de 64 morceaux interpolés.
fn conversions() -> String {
    format!("{CONVERSIONS}dist(\"{}\")\n", "[{n}|{r}|{b}]".repeat(30))
}

#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_textes_conversions() {
    if !niveau_4() {
        return;
    }
    let r = textes_verifies("conversions", &conversions());
    assert_eq!(r.code, Some(0), "{}", r.erreurs);
    let lignes: Vec<&str> = r.sortie.lines().collect();
    assert_eq!(lignes[0], "x-42 -42x x0 x2.5 2.5x xvrai vraix faux 0 a5 -7z");
    assert_eq!(lignes[1], "n = -42, r = 2.5, b = vrai, t = x, vide = []");
    assert_eq!(lignes[2], "-42 2.5 vrai x 1.0 -0.0 faux -422.5");
    assert_eq!(lignes[3], "9223372036854775807 -9223372036854775808 19 20");
    assert_eq!(lignes.last().copied(), Some("[-42|2.5|vrai]".repeat(30).as_str()));
}

/// Programmes au hasard (germe fixe) qui mettent des nombres et des
/// booléens en texte : chacun comparé à l'interpréteur et au socle, puis
/// instrumenté.
#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_textes_conversions_au_hasard() {
    if !niveau_4() {
        return;
    }
    let mut germe: u64 = 0xc0_7e47e5;
    let mut hasard = move |n: usize| {
        germe = germe.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (germe >> 33) as usize % n
    };
    let morceaux = ["\"\"", "\"a\"", "\"é\"", "\"😀\"", "\"-\""];
    let (programmes, instructions) = if lancable() && std::env::var_os("FARI_TEST_LANCEUR").is_some() { (3, 60) } else { (10, 60) };
    for p in 0..programmes {
        let mut s = String::from(
            "quet t0 <- \"x\"\nquet t1 <- \"\"\nquet t2 <- \"é\"\nquet n: entier <- 7\nquet r <- 0.1\nquet b <- faux\n");
        for _ in 0..instructions {
            let terme = |h: &mut dyn FnMut(usize) -> usize| -> String {
                let v = h(3);
                match h(10) {
                    0 => morceaux[h(morceaux.len())].to_string(),
                    1 => format!("t{v}"),
                    2 => "\"{n}\"".to_string(),
                    3 => "\"{r}\"".to_string(),
                    4 => "\"{b}|{n}\"".to_string(),
                    5 => "texte(n)".to_string(),
                    6 => format!("(\"(\" + t{v} + n + \")\")"),
                    7 => format!("(n + t{v})"),
                    8 => format!("(b + t{v} + r)"),
                    _ => format!("\"{{t{v}}}{{r}}\""),
                }
            };
            let a = terme(&mut hasard);
            let c = terme(&mut hasard);
            match hasard(8) {
                0..=2 => s.push_str(&format!("t{} <- {a} + {c}\n", hasard(3))),
                3 => s.push_str("n <- (n * 7 + 3) % 1000 - 500\n"),
                4 => s.push_str(&format!("r <- r * {} - 0.25\nsi r > 1000000.0 ou r < -1000000.0:\n    r <- 0.1\nci fine\n", [1.5, -2.0, 0.3, 7.0][hasard(4)])),
                5 => s.push_str(if hasard(2) == 0 { "b <- non b\n" } else { "b <- n > 0\n" }),
                6 => s.push_str(&format!("dist({a}, {c}, {a} = {c}, longueur({a}))\n")),
                _ => s.push_str(&format!("dist(\"{{n}} {{r}} {{b}} {{t{}}}\")\n", hasard(3))),
            }
            for v in 0..3 {
                s.push_str(&format!("si longueur(t{v}) > 60:\n    t{v} <- \"r\"\nci fine\n"));
            }
        }
        s.push_str("dist(t0, t1, t2, n, r, b)\n");
        let r = textes_verifies(&format!("conversions_hasard_{p}"), &s);
        assert_eq!(r.code, Some(0), "[{p}] {}\n{s}", r.erreurs);
    }
}

/// Charge des mises en texte : des centaines de milliers de textes faits de
/// nombres et de booléens, des réels jusqu'à 300 chiffres, et un texte qui
/// grandit par interpolation, dans une mémoire bornée (sous Linux, 64 Mo
/// d'espace d'adresses ; sur le vrai Windows, sous le plafond de la CI).
/// Puis le même programme instrumenté, plus court.
#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_textes_conversions_charge() {
    if !niveau_4() {
        return;
    }
    let source = |tours: i64, reels: i64, croissance: i64| r#"quet total: entier <- 0
quet i: entier <- 0
in quant i < TOURS:
    quet t <- "n=" + i + " r=" + (i / 7) + " b=" + (i % 3 = 0) + " {i * 2}"
    quet l: entier <- longueur(t)
    total <- total + l
    i <- i + 1
ci fine
quet x <- 1.0
i <- 0
in quant i < REELS:
    quet u <- texte(x) + texte(-x)
    quet l: entier <- longueur(u)
    total <- total + l
    x <- x * 1.37
    si x > 1e300:
        x <- 1.0
    ci fine
    i <- i + 1
ci fine
quet s <- ""
i <- 0
in quant i < CROISSANCE:
    s <- s + "{i % 10}"
    i <- i + 1
ci fine
dist(total, longueur(s))
"#
    .replace("TOURS", &tours.to_string())
    .replace("REELS", &reels.to_string())
    .replace("CROISSANCE", &croissance.to_string());
    let r = sans_runtime("conversions_charge", &source(200000, 100000, 20000));
    assert_eq!(r.code, Some(0), "{}", r.erreurs);
    assert!(r.sortie.ends_with(" 20000\n"), "{}", r.sortie);
    let d = dossier("n4_conversions_charge");
    std::fs::write(d.join("prog.fari"), source(200000, 100000, 20000)).unwrap();
    compiler_n4(&d);
    if windows() {
        exporter("n4_charge_conversions", &d, "charge", &r);
        let s = compiler_avec(&d, &["--socle"], "prog_socle");
        assert!(s.status.success(), "{}", texte(&s.stderr));
        exporter_exe("socle_charge_conversions", &d, "prog_socle", "charge", &r);
    }
    if lancable() && linux() && std::env::var_os("FARI_TEST_LANCEUR").is_none() {
        let o = Command::new("sh")
            .args(["-c", "ulimit -v 65536 && exec ./prog"])
            .current_dir(&d)
            .stdin(Stdio::null())
            .output()
            .unwrap();
        assert_eq!(texte(&o.stdout), r.sortie, "{}", texte(&o.stderr));
        assert!(o.status.success());
    }
    textes_verifies("conversions_charge_instrumente", &source(3000, 2000, 1000));
}
