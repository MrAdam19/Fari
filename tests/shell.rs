//! Tests d'intégration du **shell Fari** : instructions `$ commande` et
//! expressions `$(commande)` dans les scripts, et `fari --shell` (lignes
//! aiguillées entre Fari et commandes).
//!
//! Chaque test travaille dans son propre dossier temporaire.

use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU32, Ordering};

static COMPTEUR: AtomicU32 = AtomicU32::new(0);

fn dossier() -> PathBuf {
    let id = COMPTEUR.fetch_add(1, Ordering::SeqCst);
    let d = std::env::temp_dir().join(format!("fari_shell_{}_{}", std::process::id(), id));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn sortie(o: Output) -> (String, String, i32) {
    (
        String::from_utf8_lossy(&o.stdout).into_owned(),
        String::from_utf8_lossy(&o.stderr).into_owned(),
        o.status.code().unwrap_or(-1),
    )
}

/// `fari --shell -c texte`, dans le dossier `d`.
fn shell_dans(d: &PathBuf, texte: &str) -> (String, String, i32) {
    let o = Command::new(env!("CARGO_BIN_EXE_fari"))
        .args(["--shell", "-c", texte])
        .current_dir(d)
        .env_remove("FARI_SHELL")
        .output()
        .expect("lancement de fari");
    sortie(o)
}

fn shell(texte: &str) -> String {
    let (out, err, _) = shell_dans(&dossier(), texte);
    out + &err
}

/// Script Fari (`fari fichier.fari args…`).
fn script(src: &str, args: &[&str]) -> (String, String, i32) {
    let d = dossier();
    let f = d.join("script.fari");
    std::fs::write(&f, src).unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_fari"))
        .arg(&f)
        .args(args)
        .current_dir(&d)
        .output()
        .expect("lancement de fari");
    sortie(o)
}

#[test]
fn instruction_shell_dans_un_script() {
    let (out, err, code) = script("quet n <- 3\n$ echo n vaut $n et ${n * 2}\n$ echo fini", &[]);
    assert_eq!(out, "n vaut 3 et 6\nfini\n", "{err}");
    assert_eq!(code, 0);
}

#[test]
fn capture_dans_une_expression() {
    let (out, err, _) = script("quet x <- $(echo bonjour)\ndist x.upper()\ndist len($(printf 'a\\nb\\n'))", &[]);
    assert_eq!(out, "BONJOUR\n3\n", "{err}");
}

#[test]
fn boucle_fari_et_commandes() {
    let (out, err, _) = script("por cadhuna f in [\"a b\", \"c\"]:\n    $ printf '[%s]\\n' $f\nci fine", &[]);
    assert_eq!(out, "[a b]\n[c]\n", "{err}");
}

#[test]
fn liste_fari_un_argument_par_element() {
    let out = shell("quet l <- [\"a b\", \"c\"]\nprintf '[%s]' $l; echo\nprintf '[%s]' \"$l\"; echo");
    assert_eq!(out, "[a b][c]\n[a b c]\n");
}

#[test]
fn tuyaux_redirections_et_chaines() {
    let d = dossier();
    let (out, err, _) = shell_dans(&d, "echo un > f && echo deux >> f; cat < f | tr a-z A-Z | sort -r\nfalse || echo ou\ntrue && echo et\n! true; echo $?");
    assert_eq!(out, "UN\nDEUX\nou\net\n1\n", "{err}");
    let (out, _, _) = shell_dans(&d, "ls nexiste_pas 2>&1 | wc -l | tr -d ' '\nls nexiste_pas 2>/dev/null; echo $?");
    // Fichier absent : le `ls` de GNU rend 2, celui de macOS 1.
    assert_eq!(out, if cfg!(target_os = "macos") { "1\n1\n" } else { "1\n2\n" });
}

#[test]
fn documents_et_textes() {
    let out = shell("quet nom <- \"Adam\"\ncat <<FIN\nSalut $nom\n${1 + 1}\nFIN\ncat <<'FIN'\n$nom\nFIN\ntr a-z A-Z <<< \"x $nom\"");
    assert_eq!(out, "Salut Adam\n2\n$nom\nX ADAM\n");
}

#[test]
fn jokers_accolades_tilde() {
    let d = dossier();
    for f in ["a.rs", "b.rs", "c.txt"] { std::fs::write(d.join(f), "").unwrap(); }
    let (out, _, _) = shell_dans(&d, "echo *.rs; echo '*.rs'; echo *.zip; echo {1..3} x{a,b}; echo ~ | wc -w | tr -d ' '");
    assert_eq!(out, "a.rs b.rs\n*.rs\n*.zip\n1 2 3 xa xb\n1\n");
}

#[test]
fn fonction_fari_comme_commande() {
    let d = dossier();
    let (out, err, _) = shell_dans(&d, "savir salut(nom): dist \"Salut {nom}\"\nsalut Adam | tr a-z A-Z\nsalut Eve > s.txt\ncat s.txt\nsavir echoue(): rendre faux\nechoue || echo raté");
    assert_eq!(out, "SALUT ADAM\nSalut Eve\nraté\n", "{err}");
}

#[test]
fn commandes_internes() {
    let d = dossier();
    std::fs::create_dir(d.join("sous")).unwrap();
    let (out, err, _) = shell_dans(&d, "cd sous && basename $(pwd)\ncd - > /dev/null\nbasename $PWD\nexport VAR=valeur\nsh -c 'echo $VAR'\nunset VAR\nsh -c 'echo [$VAR]'\nalias dis='echo dit'\ndis bonjour\nX=5 sh -c 'echo $X'; echo \"[$X]\"\ntype cd quet");
    let nom = d.file_name().unwrap().to_string_lossy().into_owned();
    assert_eq!(out, format!("sous\n{nom}\nvaleur\n[]\ndit bonjour\n5\n[]\ncd est une commande interne du shell\nquet est un mot-clé Fari\n"), "{err}");
}

#[test]
fn commande_introuvable_et_suggestion() {
    let (out, err, code) = shell_dans(&dossier(), "lss_inexistant_xyz; echo statut $?");
    assert_eq!(out, "statut 127\n");
    assert!(err.contains("commande introuvable : lss_inexistant_xyz"), "{err}");
    assert_eq!(code, 0);
    let (_, err, _) = shell_dans(&dossier(), "gti status");
    assert!(err.contains("« git »") || !std::path::Path::new("/usr/bin/git").exists(), "{err}");
}

#[test]
fn statut_et_sortie() {
    let (_, _, code) = shell_dans(&dossier(), "exit 7");
    assert_eq!(code, 7);
    let (out, _, code) = shell_dans(&dossier(), "false\necho $?\nsh -c 'exit 3'\nexit");
    assert_eq!(out, "1\n");
    assert_eq!(code, 3);
    let (out, _, _) = script("dist sh(\"sh -c 'exit 4'\")\ndist sh_statut()\ndist sh_sortie(\"echo a; echo b\")\ndist sh_lignes(\"printf 'x\\ny'\")", &[]);
    assert_eq!(out, "4\n4\na\nb\n[\"x\", \"y\"]\n");
}

#[test]
fn arguments_du_script() {
    let (out, _, _) = script("$ echo $# $1 $2", &["un", "deux"]);
    assert_eq!(out, "2 un deux\n");
}

#[test]
fn blocs_fari_avec_commandes_nues() {
    let out = shell("de i <- 1 jusques a 2\n    echo tour $i\n    dist i * 10\nci fine");
    assert_eq!(out, "tour 1\n10\ntour 2\n20\n");
}

#[test]
fn erreurs_de_syntaxe_shell() {
    let (_, err, code) = script("$ ls |", &[]);
    assert!(err.contains("incomplète"), "{err}");
    assert_eq!(code, 1);
    let (_, err, _) = script("x <- $(echo", &[]);
    assert!(err.contains("sans « ) »"), "{err}");
    let (_, err, _) = script("$ echo a && b &", &[]);
    assert!(err.contains("tuyau seul"), "{err}");
}

#[test]
fn tache_de_fond_et_wait() {
    let out = shell("sh -c 'sleep 0.2; echo fond' &\necho avant\nwait\necho apres");
    assert_eq!(out, "avant\nfond\napres\n");
}

#[test]
fn tuyau_ferme_sans_panique() {
    let d = dossier();
    std::fs::write(d.join("long.fari"), "de i <- 1 jusques a 100000: dist i").unwrap();
    let o = Command::new("sh")
        .arg("-c")
        .arg(format!("{} long.fari | head -2", env!("CARGO_BIN_EXE_fari")))
        .current_dir(&d)
        .output()
        .unwrap();
    let (out, err, _) = sortie(o);
    assert_eq!(out, "1\n2\n");
    assert!(!err.contains("panicked"), "{err}");
}

#[test]
fn script_du_shell() {
    let d = dossier();
    std::fs::write(d.join("s.fsh"), "#!/usr/bin/env fari --shell\nquet n <- 2\necho n=$n\nsavir double(x): dist x * 2\ndouble 21\n").unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_fari")).args(["--shell", "s.fsh"]).current_dir(&d).output().unwrap();
    let (out, err, _) = sortie(o);
    assert_eq!(out, "n=2\n2121\n", "{err}");
}

#[test]
fn types_d_une_ligne_a_l_autre() {
    // Le shell exécute ligne à ligne : une variable typée le reste.
    let out = shell("quet a: entier <- 9223372036854775807\ndist a + 1\ndist \"suite\"");
    assert!(out.contains("Dépassement") && out.contains("suite"), "{out}");
}
