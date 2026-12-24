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

#[test]
fn deballage_strict() {
    // Autant de valeurs que de noms : une valeur manquante ne devient plus
    // `nul`, une valeur en trop n'est plus ignorée.
    let out = run("quet a, b <- 5\n");
    assert!(out.contains("Ligne 1 — Déballage : 'entier' n'est pas itérable."), "{}", out);
    let out = run("dist 0\nquet a, b <- [1, 2, 3]\n");
    assert!(out.contains("Ligne 2 — Déballage : 2 noms pour 3 valeurs."), "{}", out);
    let out = run("quet a, b, c <- [1]\n");
    assert!(out.contains("Déballage : 3 noms pour 1 valeur."), "{}", out);
    let out = run("quet a, b <- []\n");
    assert!(out.contains("Déballage : 2 noms pour aucune valeur."), "{}", out);
    let out = run("quet a, b <- [1, \"x\"]\nquet c, d <- \"yz\"\nsymboles x, y\ndist(a, b, c, d, x, y)\n");
    assert_eq!(out.trim(), "1 x y z x y");
}

#[test]
fn un_seul_si_damno() {
    // Le premier attrape toutes les erreurs : un second ne serait jamais
    // exécuté, c'est une erreur de syntaxe.
    let out = run("assaier:\n    dist 1\nsi damno e:\n    dist 2\nsi damno:\n    dist 3\nci fine\n");
    assert!(out.contains("Ligne 5") && out.contains("un seul « si damno » par bloc"), "{}", out);
    assert!(!out.starts_with('1'), "{}", out);
}

#[test]
fn variable_non_appelable() {
    let out = run("quet f <- 5\ndist 0\ndist f(1)\n");
    assert!(out.contains("Ligne 3 — 'entier' n'est pas appelable."), "{}", out);
    assert!(!out.contains("inconnue"), "{}", out);
    // Une prédéfinie de même nom l'emporte sur la variable.
    assert_eq!(run("quet max <- 5\ndist max(1, 2)\n").trim(), "2");
}

#[test]
fn pas_de_suggestion_pour_une_lettre() {
    // Tout nom d'une ou deux lettres serait « proche » d'un nom d'une lettre.
    let out = run("dist g(1)\n");
    assert!(out.contains("Fonction 'g' inconnue."), "{}", out);
    assert!(!out.contains("Vouliez-vous dire"), "{}", out);
    let out = run("dist longeur([1])\n");
    assert!(out.contains("Vouliez-vous dire « longueur » ?"), "{}", out);
}

#[test]
fn graine_aleatoire_reproductible() {
    // Même graine, même suite : entiers, réels, mélanges, choix, lois de
    // probabilité, et le hasard d'un fil (tiré de celui du parent).
    let src = "aleatoire_graine(42)\n\
               dist(aleatoire_entier(1, 1000000), aleatoire(), alea_decimal())\n\
               dist(melanger([1, 2, 3, 4, 5]), choisir([1, 2, 3]), aleatoire_echantillon([1, 2, 3, 4, 5], 2))\n\
               dist(alea_normale(0, 1), alea_poisson(3), aleatoire_gaussien(0, 1), matrice_aleatoire(1, 3))\n\
               savir t():\n    rendre aleatoire_entier(1, 1000)\nci fine\n\
               dist attendre_fil(fil(t))\n";
    let a = run(src);
    assert!(!a.contains("Sagrament"), "{}", a);
    assert_eq!(a, run(src));
    // La suite de la graine 42 est figée (même suite dans les programmes
    // compilés, voir fari_commun::hasard).
    assert!(a.starts_with("814306 0.3188210401 "), "{}", a);
    assert_ne!(run("aleatoire_graine(1)\ndist aleatoire()\n"), run("aleatoire_graine(2)\ndist aleatoire()\n"));
    let out = run("aleatoire_graine(\"a\")\n");
    assert!(out.contains("aleatoire_graine(n) : un entier est attendu."), "{}", out);
}

#[test]
fn alea_decimal_et_uniforme() {
    // `alea_decimal()` rend un réel (il partait dans `aleatoire_entier`) ;
    // `aleatoire_uniforme(a, a)` rend a (la runtime de Rust paniquait).
    assert_eq!(run("dist type(alea_decimal())\n").trim(), "reel");
    assert_eq!(run("dist aleatoire_uniforme(1, 1)\n").trim(), "1.0");
}

#[test]
fn croix_cite_son_operateur() {
    let out = run("dist([1, 0, 0] × [0, 1, 0])\n");
    assert!(out.contains("Opération '×' invalide entre liste et liste"), "{}", out);
    assert_eq!(run("dist 3 × 4\n").trim(), "12");
}

#[test]
fn generer_mot_de_passe_jeu_vide_ou_longueur_negative() {
    // Un jeu de caractères vide faisait paniquer l'interpréteur ; une
    // longueur négative devenait un nombre immense.
    let out = run("dist 0\ndist generer_mot_de_passe(8, \"\")\n");
    assert!(out.contains("Ligne 2 — generer_mot_de_passe(): jeu de caractères vide."), "{}", out);
    assert!(!out.contains("panicked"), "{}", out);
    let out = run("dist generer_mot_de_passe(-1)\n");
    assert!(out.contains("Ligne 1 — generer_mot_de_passe(): longueur négative (-1)."), "{}", out);
    assert_eq!(run("dist generer_mot_de_passe(5, \"a\")\ndist longueur(generer_mot_de_passe(12))\n").trim(), "aaaaa\n12");
}

/// Une variable d'environnement qui n'est pas en UTF-8 faisait paniquer
/// `env_obtenir_tout` ; elle est laissée de côté, comme `variable_systeme`
/// la rend `nul` (et comme dans les programmes compilés).
#[cfg(unix)]
#[test]
fn env_obtenir_tout_variable_non_utf8() {
    use std::os::unix::ffi::OsStrExt;
    let path = std::env::temp_dir().join(format!("fari_errmsg_env_{}.fari", std::process::id()));
    std::fs::write(&path, "quet d <- env_obtenir_tout()\n\
                           dist(d[\"FARI_ESSAI_OK\"], \"FARI_ESSAI_MAUVAIS\" in d, variable_systeme(\"FARI_ESSAI_MAUVAIS\"))\n").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_fari"))
        .arg(&path)
        .env("FARI_ESSAI_OK", "oui")
        .env("FARI_ESSAI_MAUVAIS", std::ffi::OsStr::from_bytes(b"\xff\xfe"))
        .output()
        .expect("lancement de fari");
    let _ = std::fs::remove_file(&path);
    let sortie = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{}{}", sortie, String::from_utf8_lossy(&output.stderr));
    assert_eq!(sortie.trim(), "oui faux nul");
}

#[test]
fn valeur_par_defaut_typee_verifiee() {
    // Comme un argument : même vérification, à la ligne de l'appel.
    let out = run("savir f(n: entier <- \"x\"):\n    rendre n\nci fine\ndist f(2)\ndist f()\n");
    assert!(out.starts_with("2\n"), "{}", out);
    assert!(out.contains("Ligne 5 — 'f' : valeur par défaut de 'n' — type 'entier' attendu, reçu 'texte' (valeur : x)."), "{}", out);
    let out = run("savir f(n: entier <- 2 ** 70):\n    rendre n\nci fine\ndist f()\n");
    assert!(out.contains("Ligne 4 — 'f' : valeur par défaut de 'n' — entier de 64 bits attendu, reçu un entier trop grand"), "{}", out);
    let out = run("savir f(l: liste <- 5):\n    rendre l\nci fine\nassaier:\n    dist f()\nsi damno e:\n    dist e\nci fine\n");
    assert_eq!(out.trim(), "'f' : valeur par défaut de 'l' — type 'liste' attendu, reçu 'entier' (valeur : 5).");
    assert_eq!(run("savir f(x: reel <- 1.5, t: texte <- \"a{1}\"):\n    rendre [x, t]\nci fine\ndist f()\n").trim(), "[1.5, \"a1\"]");
    // Un entier n'est pas un réel, pas plus qu'en argument.
    let out = run("savir f(x: reel <- 1):\n    rendre x\nci fine\ndist f()\n");
    assert!(out.contains("Ligne 4 — 'f' : valeur par défaut de 'x' — type 'reel' attendu, reçu 'entier' (valeur : 1)."), "{}", out);
}

#[test]
fn bloc_sans_ci_fine() {
    // Le bloc avalait toute la suite du fichier (ici, `dist 3` n'était
    // exécuté que si `a` était vrai).
    let out = run("quet a <- faux\nsi a:\n    dist 1\ndist 3\n");
    assert!(out.contains("Ligne 2 — bloc sans « ci fine » : il irait jusqu'à la fin du fichier."), "{}", out);
    assert!(!out.starts_with('3'), "{}", out);
    let out = run("savir f():\n    si vrai:\n        dist 1\nci fine\ndist 2\n");
    assert!(out.contains("Ligne 1 — bloc sans « ci fine »"), "{}", out);
}
