//! Le texte : écriture des textes (échappements, interpolation, textes
//! bruts, textes sur plusieurs lignes), fonctions et méthodes, formats,
//! expressions régulières, Unicode, ordre alphabétique, encodages — de bout
//! en bout, en lançant le binaire `fari` sur de petits programmes.

use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

static COMPTEUR: AtomicU32 = AtomicU32::new(0);

/// (sortie, erreurs, succès)
fn lancer(src: &str) -> (String, String, bool) {
    let id = COMPTEUR.fetch_add(1, Ordering::SeqCst);
    let d = std::env::temp_dir().join(format!("fari_texte_{}_{}", std::process::id(), id));
    std::fs::create_dir_all(&d).expect("dossier temporaire");
    let chemin = d.join("essai.fari");
    std::fs::write(&chemin, src).expect("écriture du programme");
    let sortie = Command::new(env!("CARGO_BIN_EXE_fari"))
        .arg(&chemin)
        .current_dir(&d)
        .output()
        .expect("lancement de fari");
    let _ = std::fs::remove_dir_all(&d);
    (
        String::from_utf8_lossy(&sortie.stdout).into_owned(),
        String::from_utf8_lossy(&sortie.stderr).into_owned(),
        sortie.status.success(),
    )
}

/// Lignes affichées ; échoue si le programme échoue.
fn lignes(src: &str) -> Vec<String> {
    let (out, err, ok) = lancer(src);
    assert!(ok, "le programme a échoué :\n{src}\n--- erreurs ---\n{err}\n--- sortie ---\n{out}");
    out.lines().map(str::to_string).collect()
}

/// Message d'erreur d'un programme qui doit échouer.
fn erreur(src: &str) -> String {
    let (out, err, ok) = lancer(src);
    assert!(!ok, "le programme aurait dû échouer :\n{src}\n--- sortie ---\n{out}");
    err
}

/// Ce qu'affiche `dist expr` (lignes séparées par « / »).
fn une(src: &str) -> String {
    lignes(&format!("dist {src}")).join(" / ")
}

/// Chaque exemple de `TEXTE.md` tourne, chaque `# → …` est bien ce que la
/// ligne affiche, et chaque `# → ✦ …` s'arrête sur une erreur qui contient
/// le texte annoncé.
#[test]
fn reference_texte_md() {
    let doc = std::fs::read_to_string(format!("{}/TEXTE.md", env!("CARGO_MANIFEST_DIR"))).expect("TEXTE.md");
    let mut blocs: Vec<Vec<&str>> = Vec::new();
    let mut courant: Option<Vec<&str>> = None;
    let mut dans_texte = false;
    for l in doc.lines() {
        if let Some(langue) = l.strip_prefix("```") {
            match (&mut courant, dans_texte) {
                (Some(_), _) => blocs.push(courant.take().unwrap_or_default()),
                (None, true) => dans_texte = false,
                (None, false) if langue.is_empty() => courant = Some(Vec::new()),
                (None, false) => dans_texte = true,
            }
        } else if let Some(b) = &mut courant {
            b.push(l);
        }
    }
    assert!(blocs.len() >= 20, "TEXTE.md : {} blocs seulement", blocs.len());
    for (k, bloc) in blocs.iter().enumerate() {
        let echoue = |l: &str| l.contains("# → ✦");
        for (i, l) in bloc.iter().enumerate().filter(|(_, l)| echoue(l)) {
            let mut prog: String = bloc[..i].iter().filter(|x| !echoue(x)).map(|x| format!("{x}\n")).collect();
            prog.push_str(l);
            let err = erreur(&prog);
            let attendu = l[l.find("# → ✦").unwrap_or(0) + "# → ✦".len()..].trim();
            assert!(err.contains(attendu), "TEXTE.md, bloc {k} : « {l} »\nerreur obtenue : {err}");
        }
        let mut prog = String::new();
        let mut attendus: Vec<(usize, String, String)> = Vec::new();
        for (i, l) in bloc.iter().enumerate().filter(|(_, l)| !echoue(l)) {
            if l.trim_start().starts_with("dist ") {
                prog.push_str(&format!("dire \"⟦{i}⟧\"\n"));
                if let Some(p) = l.find("# → ") {
                    attendus.push((i, l[..p].trim().to_string(), l[p + "# → ".len()..].to_string()));
                }
            }
            prog.push_str(l);
            prog.push('\n');
        }
        let (out, err, ok) = lancer(&prog);
        assert!(ok, "TEXTE.md, bloc {k} :\n{}\n{err}", bloc.join("\n"));
        let mut sorties: std::collections::HashMap<usize, Vec<&str>> = std::collections::HashMap::new();
        let mut repere = None;
        for l in out.lines() {
            if let Some(i) = l.strip_prefix('⟦').and_then(|r| r.strip_suffix('⟧')).and_then(|n| n.parse::<usize>().ok()) {
                repere = Some(i);
                sorties.entry(i).or_default();
            } else if let Some(i) = repere {
                sorties.entry(i).or_default().push(l);
            }
        }
        for (i, ligne, attendu) in attendus {
            let obtenu = sorties.get(&i).map(|v| v.join(" / ")).unwrap_or_default();
            assert_eq!(obtenu, attendu, "TEXTE.md, bloc {k} : « {ligne} »");
        }
    }
}

#[test]
fn textes_sur_plusieurs_lignes() {
    // Marge retirée, lignes vides des guillemets ignorées, interpolation.
    assert_eq!(lignes("quet n <- 3\nquet t <- \"\"\"\n    a {n}\n      b\n    \"\"\"\ndist t"), ["a 3", "  b"]);
    // Ligne vide au milieu gardée ; pour finir par une fin de ligne : une ligne vide avant les guillemets.
    assert_eq!(une("\"\"\"\n    a\n\n    b\n\n    \"\"\" == \"a\\n\\nb\\n\""), "vrai");
    // Fins de ligne Windows.
    assert_eq!(une("\"\"\"\r\n    a\r\n    b\r\n    \"\"\" == \"a\\nb\""), "vrai");
    // `'''` et texte brut.
    assert_eq!(une("'''l'eau \"x\"'''"), "l'eau \"x\"");
    assert_eq!(une("r\"\"\"\\n{x}\"\"\""), "\\n{x}");
    // Plus de trois guillemets : les derniers ferment.
    assert_eq!(une("\"\"\"il dit \"oui\"\"\"\""), "il dit \"oui\"");
    // Texte vide.
    assert_eq!(une("longueur(\"\"\"\n    \"\"\")"), "0");
    // Les numéros de ligne suivent : l'erreur est bien en ligne 5.
    let e = erreur("quet t <- \"\"\"\nun\ndeux\n\"\"\"\ndist inconnue");
    assert!(e.contains("Ligne 5"), "{e}");
    // Non fermé : message clair (pas tout le reste du fichier).
    let e = erreur("quet t <- \"\"\"\nun\ndist t");
    assert!(e.contains("non fermé") && !e.contains("dist t"), "{e}");
}

#[test]
fn echappements() {
    assert_eq!(une("\"\\u{48}\\u{e9}\\u{1F600}\""), "Hé😀");
    assert_eq!(une("longueur(\"\\u{301}\")"), "1");
    assert_eq!(une("\"\\d\\w\""), "\\d\\w");
    assert_eq!(une("\"a\\\\b\""), "a\\b");
}

#[test]
fn methodes_et_fonctions() {
    // Toute fonction de texte est une méthode.
    assert_eq!(une("\"abc\".majuscules()"), "ABC");
    assert_eq!(une("\"7\".aligner_droite(3, \"0\")"), "007");
    assert_eq!(une("\"a1b22\".regex_trouver_tout(r\"\\d+\")"), "[\"1\", \"22\"]");
    assert_eq!(une("\"x-y\".regex_remplacer(\"-\", \"+\")"), "x+y");
    assert_eq!(une("\"une ligne\\nune autre\".lignes()"), "[\"une ligne\", \"une autre\"]");
    // Les méthodes d'avant gardent leur sens.
    assert_eq!(une("\"abc\".longueur()"), "3");
    assert_eq!(une("\"abcabc\".trouver(\"c\")"), "3");
    assert_eq!(une("\"ab\".repeter(2)"), "abab");
    assert_eq!(une("\"a b\".split()"), "[\"a\", \"b\"]");
    assert_eq!(une("\"a.b\".replace(\".\", \"!\")"), "a!b");
    // Suggestions.
    let e = erreur("dist \"a\".minuscle()");
    assert!(e.contains("minuscule"), "{e}");
    let e = erreur("dist aligner_droit(\"a\", 3)");
    assert!(e.contains("aligner_droite"), "{e}");
    // Une fonction de l'utilisateur est proposée aussi.
    let e = erreur("savir doubler(x): x * 2\ndist doubleur(3)");
    assert!(e.contains("doubler"), "{e}");
}

#[test]
fn affectation_dans_un_texte() {
    assert_eq!(lignes("quet t <- \"abc\"\nt[2] <- \"X\"\nt[-1] <- \"yz\"\ndist t"), ["aXyz"]);
    assert_eq!(lignes("quet d <- {\"k\": \"abc\"}\nd[\"k\"][1] <- \"A\"\ndist d[\"k\"]"), ["Abc"]);
    let e = erreur("quet t <- \"abc\"\nt[4] <- \"x\"");
    assert!(e.contains("hors bornes"), "{e}");
}

#[test]
fn corrections_du_texte() {
    // Décalage négatif (plantait), largeur négative (mémoire sans fin).
    assert_eq!(une("chiffre_cesar(\"abc\", -1)"), "zab");
    assert_eq!(une("chiffre_cesar(\"abc\", 27)"), "bcd");
    assert_eq!(une("\"[\" + aligner_droite(\"a\", -5) + \"]\""), "[a]");
    assert_eq!(une("\"7\".rembourrer(-3)"), "7");
    // remplacer(…, n) ne relit pas ce qu'il vient de mettre.
    assert_eq!(une("remplacer(\"aaa\", \"a\", \"aa\", 2)"), "aaaaa");
    assert_eq!(une("remplacer(\"abc\", \"\", \"-\", 2)"), "-a-bc");
    assert_eq!(une("remplacer(\"abc\", \"\", \"-\")"), "-a-b-c-");
    // diviser : séparateur vide, limite sans séparateur.
    assert_eq!(une("diviser(\"abc\", \"\", 1)"), "[\"a\", \"bc\"]");
    assert_eq!(une("diviser(\"  a b  c \", nul, 1)"), "[\"a\", \"b  c \"]");
    // Dédentation, indentation des seules lignes non vides.
    assert_eq!(une("texte_dedenter(\"  a\\n\\n    b\")"), "a /  /   b");
    assert_eq!(une("texte_indenter(\"a\\n\\nb\", \"> \")"), "> a /  / > b");
    // Enveloppe : caractères (pas octets), paragraphes gardés.
    assert_eq!(une("envelopper_texte(\"éé éé éé\", 5)"), "éé éé / éé");
    assert_eq!(une("envelopper_texte(\"a b\\n\\nc d\", 3)"), "a b /  / c d");
    // tronquer ne dépasse jamais la longueur demandée.
    assert_eq!(une("tronquer(\"bonjour\", 2)"), "bo");
    // Bases : négatifs, grands entiers, préfixes.
    assert_eq!(une("en_hexadecimal(-255)"), "-ff");
    assert_eq!(une("en_binaire(2 ** 70)"), format!("1{}", "0".repeat(70)));
    assert_eq!(une("depuis_binaire(\" -0B1_0 \")"), "-2");
    assert_eq!(une("depuis_octal(\"0o17\")"), "15");
    assert_eq!(une("compter_bits(-7)"), "3");
    assert!(erreur("dist depuis_hexadecimal(\"--1\")").contains("base 16"));
    assert!(erreur("dist depuis_hexadecimal(\"é1\")").contains("base 16"));
    // Durées.
    assert_eq!(une("formater_duree(-90)"), "-1m 30s");
    assert_eq!(une("formater_duree(0)"), "0s");
    // URL en UTF-8 dans les deux sens.
    assert_eq!(une("decoder_url(encoder_url(\"€ & é/x?\"))"), "€ & é/x?");
    assert_eq!(une("decoder_url(\"100%\")"), "100%");
    assert_eq!(une("decoder_url(\"%zz%4\")"), "%zz%4");
    // Unicode : un seul caractère attendu.
    assert!(erreur("dist unicode_nom(\"ab\")").contains("un seul caractère"));
    assert!(erreur("dist unicode_nom(\"e\\u{301}\")").contains("unicode_normaliser"));
    assert_eq!(une("unicode_nom(\"\\u{7}\")"), "nul");
    assert!(erreur("dist unicode_caractere(\"pas un nom\")").contains("aucun caractère"));
    assert!(erreur("dist unicode_normaliser(\"a\", \"XYZ\")").contains("NFC"));
    // Adresses.
    assert_eq!(une("email_analyser(\"a b@c.fr\")[\"valide\"]"), "faux");
    assert_eq!(une("email_analyser(\"sans arobase\")"), "{valide: faux}");
    // Markdown : échappement, listes numérotées, code.
    assert_eq!(une("markdown_vers_html_simple(\"1. <b>\\n2. snake_case_nom\")"), "<ol> / <li>&lt;b&gt;</li> / <li>snake_case_nom</li> / </ol>");
    assert_eq!(une("markdown_vers_html_simple(\"```\\n<x>\\n```\")"), "<pre><code>&lt;x&gt; / </code></pre>");
    assert_eq!(une("markdown_vers_html_simple(\"a * b * c et *ok*\")"), "<p>a * b * c et <em>ok</em></p>");
}

#[test]
fn formats() {
    let cas = [
        ("formater(3.14159, \".2f\")", "3.14"),
        ("formater(-3.14159, \"+.1f\")", "-3.1"),
        ("formater(3.0, \"+.1f\")", "+3.0"),
        ("formater(1234567, \",\")", "1,234,567"),
        ("formater(1234567, \"_\")", "1_234_567"),
        ("formater(255, \"#o\")", "0o377"),
        ("formater(255, \"X\")", "FF"),
        ("formater(5, \"*^7\")", "***5***"),
        ("formater(-5, \"=+6\")", "-    5"),
        ("formater(0.1 + 0.2)", "0.3"),
        ("formater(0.1 + 0.2, \"\")", "0.30000000000000004"),
        ("formater(1e-5, \"\")", "1e-05"),
        ("formater(1.5, \"g\")", "1.5"),
        ("formater(123456789.0, \".3g\")", "1.23e+08"),
        ("formater(-0.0, \"z.1f\")", "0.0"),
        ("formater(2 ** 80, \",\")", "1,208,925,819,614,629,174,706,176"),
        ("formater(\"ab\", \">4\") + \"|\"", "  ab|"),
        ("\"{3.14159:.3}\"", "3.14"),
    ];
    for (expr, attendu) in cas {
        assert_eq!(une(expr), attendu, "{expr}");
    }
    assert!(erreur("dist formater(1, \".\")").contains("précision"));
    assert!(erreur("dist formater(\"a\", \"d\")").contains("d"));
}

#[test]
fn expressions_regulieres() {
    assert_eq!(une("regex_groupes(r\"(a)|(b)\", \"b\")"), "[nul, \"b\"]");
    assert_eq!(une("regex_groupes(r\"\\d\", \"x\")"), "nul");
    assert_eq!(une("regex_groupes(r\"\\d+\", \"a12\")"), "[\"12\"]");
    assert_eq!(une("regex_remplacer(r\"(\\w+)@(\\w+)\", \"a@b c@d\", \"${2}@$1\")"), "b@a d@c");
    assert_eq!(une("regex_remplacer(r\"\\d\", \"a1b2\", savir(m): \"<\" + m + \">\")"), "a<1>b<2>");
    assert_eq!(une("regex_diviser(r\"\\s+\", \"  a  b \")"), "[\"\", \"a\", \"b\", \"\"]");
    assert_eq!(une("regex_teste(r\"(?i)^FARI$\", \"fari\")"), "vrai");
    assert_eq!(une("regex_trouver_tout(r\"(?m)^\\w\", \"ab\\ncd\")"), "[\"a\", \"c\"]");
    let e = erreur("dist regex_remplacer(r\"a\", \"a\", savir(m, g1, g2): m)");
    assert!(e.contains("paramètres"), "{e}");
    let e = erreur("dist regex_teste(r\"a(?=b)\", \"ab\")");
    assert!(e.contains("invalide"), "{e}");
}

#[test]
fn unicode_et_ordre() {
    assert_eq!(une("sans_accents(\"ÀÉÎÕÜ çñ ǅ ṩ\")"), "AEIOU cn ǅ s");
    assert_eq!(une("unicode_categorie(\" \")"), "Zs");
    assert_eq!(une("unicode_categorie(\"\\u{301}\")"), "Mn");
    assert_eq!(une("unicode_categorie(\"\\u{E000}\")"), "Co");
    assert_eq!(une("unicode_nom(\"😀\")"), "GRINNING FACE");
    assert_eq!(une("unicode_caractere(\"latin small letter e with acute\")"), "é");
    assert_eq!(une("graphemes(\"👨‍👩‍👧a\")"), "[\"👨‍👩‍👧\", \"a\"]");
    assert_eq!(une("trier_alphabetique([\"b\", \"A\", \"a\", \"B\"])"), "[\"a\", \"A\", \"b\", \"B\"]");
    assert_eq!(une("comparer_textes(\"côte\", \"côte\")"), "0");
    assert_eq!(une("trier_alphabetique([3, 20, 1])"), "[1, 20, 3]");
    assert!(erreur("dist trier_alphabetique([\"a\"], \"pas une langue!\")").contains("langue"));
    assert!(erreur("dist trier_alphabetique(\"abc\")").contains("liste"));
}

#[test]
fn encodages() {
    // Aller-retour dans chaque encodage, par fichier.
    for enc in ["utf-8", "latin-1", "windows-1252", "utf-16", "utf-16le", "utf-16be"] {
        let texte = if enc == "latin-1" { "Été, ça coûte 5 £" } else { "Œuvre d’été : 5 € … “ok”" };
        let prog = format!("ecrire(\"f.txt\", \"{texte}\", \"{enc}\")\ndist lire(\"f.txt\", \"{enc}\")");
        assert_eq!(lignes(&prog), [texte], "{enc}");
    }
    // Tailles attendues.
    assert_eq!(une("longueur(octets(\"aé\", \"utf-16\"))"), "6");
    assert_eq!(une("longueur(octets(\"aé\", \"latin-1\"))"), "2");
    // Noms admis : casse, tirets.
    assert_eq!(une("octets_vers_texte(octets(\"é\", \"ISO_8859_1\"), \"Latin1\")"), "é");
    assert_eq!(une("octets_vers_texte(octets(\"œ\", \"CP1252\"), \"cp1252\")"), "œ");
    // BOM UTF-8 retirée à la lecture.
    assert_eq!(lignes("ecrire_octets(\"b.txt\", octets(\"\\u{FEFF}nom\"))\ndist longueur(lire(\"b.txt\"))"), ["3"]);
    // ajouter_fichier avec encodage.
    assert_eq!(lignes("ecrire(\"a.txt\", \"é\", \"latin-1\")\najouter_fichier(\"a.txt\", \"è\", \"latin-1\")\ndist lire(\"a.txt\", \"latin-1\")"), ["éè"]);
    // Erreurs claires.
    let e = erreur("ecrire_octets(\"x.txt\", octets(\"é\", \"latin-1\"))\ndist lire(\"x.txt\")");
    assert!(e.contains("pas en UTF-8") && e.contains("octet 1"), "{e}");
    assert!(erreur("dist octets(\"😀\", \"windows-1252\")").contains("n'existe pas en windows-1252"));
    assert!(erreur("dist octets(\"a\", \"ebcdic\")").contains("inconnu"));
    let e = erreur("ecrire(\"x.txt\", \"abc\")\ndist lire(\"x.txt\", \"utf-16le\")");
    assert!(e.contains("pas en UTF-16LE"), "{e}");
}
