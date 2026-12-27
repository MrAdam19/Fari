//! Structures circulaires, tri et types paramétrés dans l'interpréteur.
//!
//! - Une liste (ou un dict, une instance) qui se contient ne fige plus le
//!   programme : elle s'affiche `[1, [...]]` ; comparée à elle-même, elle est
//!   égale ; deux structures circulaires distinctes dont la comparaison ne
//!   finirait pas donnent une erreur claire.
//! - `trier` sur des éléments incomparables lève l'erreur de « < » ; l'ordre
//!   des comparaisons ne dépend plus de l'algorithme de tri de Rust.
//! - Les types paramétrés autres que `liste[entier]`, `liste[reel]`,
//!   `liste[bool]` et `liste[texte]` (voir tests/listes_typees.rs) sont
//!   refusés clairement (pas encore pris en charge).
//!
//! Chaque programme est arrêté au bout de quelques secondes : un programme
//! figé fait échouer le test au lieu de bloquer la suite.

use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

static COMPTEUR: AtomicU32 = AtomicU32::new(0);

/// Sortie standard, erreurs et code de retour d'un programme.
fn lancer(source: &str) -> (String, String, Option<i32>) {
    let id = COMPTEUR.fetch_add(1, Ordering::SeqCst);
    let chemin = std::env::temp_dir().join(format!("fari_structures_{}_{id}.fari", std::process::id()));
    std::fs::write(&chemin, source).unwrap();
    let mut enfant = Command::new(env!("CARGO_BIN_EXE_fari"))
        .arg(&chemin)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let debut = Instant::now();
    let statut = loop {
        if let Some(s) = enfant.try_wait().unwrap() {
            break s;
        }
        if debut.elapsed() > Duration::from_secs(20) {
            let _ = enfant.kill();
            let _ = std::fs::remove_file(&chemin);
            panic!("programme figé :\n{source}");
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    let mut sortie = String::new();
    let mut erreurs = String::new();
    enfant.stdout.take().unwrap().read_to_string(&mut sortie).unwrap();
    enfant.stderr.take().unwrap().read_to_string(&mut erreurs).unwrap();
    let _ = std::fs::remove_file(&chemin);
    (sortie, erreurs, statut.code())
}

/// Le programme réussit et écrit exactement `attendu`.
fn sortie(source: &str, attendu: &str) {
    let (s, e, code) = lancer(source);
    assert_eq!(code, Some(0), "{source}\n--- erreurs ---\n{e}");
    assert_eq!(s, attendu, "{source}");
}

/// Le programme échoue avec `message` à la ligne `ligne`, après avoir écrit `avant`.
fn erreur(source: &str, avant: &str, ligne: usize, message: &str) {
    let (s, e, code) = lancer(source);
    assert_eq!(code, Some(1), "{source}\n--- sortie ---\n{s}\n--- erreurs ---\n{e}");
    assert_eq!(s, avant, "{source}");
    assert!(e.contains(&format!("Ligne {ligne} — {message}")), "{source}\n--- erreurs ---\n{e}");
}

const CIRCULAIRE: &str = "Comparaison impossible : structure circulaire";

#[test]
fn affichage_d_une_liste_qui_se_contient() {
    sortie("quet l <- [1]\nl.ajouter(l)\ndist l\ndist \"{l}\"\ndist l.joindre(\" ; \")\ndist longueur(l)\n",
        "[1, [...]]\n[1, [...]]\n1 ; [1, [...]]\n2\n");
    // Cycle à travers deux listes, puis dans un dict et une instance.
    sortie("quet a <- [1]\nquet b <- [a]\na.ajouter(b)\ndist a\ndist b\n", "[1, [[...]]]\n[[1, [...]]]\n");
    sortie("quet d <- {\"a\": 1}\nd[\"moi\"] <- d\nquet l <- [d]\nd[\"l\"] <- l\ndist d\ndist l\n",
        "{a: 1, moi: {...}, l: [{...}]}\n[{a: 1, moi: {...}, l: [...]}]\n");
    sortie("archet N:\n    savir creer(soi):\n        soi.moi <- soi\n    ci fine\nci fine\ndist nouveau N()\n", "<N moi=<N ...>>\n");
    // Une liste présente deux fois sans cycle s'affiche entière.
    sortie("quet x <- [1]\ndist [x, x, [x]]\n", "[[1], [1], [[1]]]\n");
}

#[test]
fn meme_objet_egal_a_lui_meme() {
    sortie("quet l <- [1]\nl.ajouter(l)\ndist(l == l, l != l, l < l, l <= l, l in l)\ndist(l.contient(l), l.index(l), l.compter(l))\n",
        "vrai faux faux vrai vrai\nvrai 2 1\n");
    // La comparaison finit sans parcourir le cycle : réponse normale.
    sortie("quet l <- [1]\nl.ajouter(l)\ndist(l == [1], l == [1, 2, 3], [1] in l, l.contient(5), l == [1, l])\n",
        "faux faux faux faux vrai\n");
}

#[test]
fn structures_circulaires_distinctes() {
    let deux = "quet l <- [1]\nl.ajouter(l)\nquet m <- [1]\nm.ajouter(m)\n";
    for (expression, avant) in [("dist l == m", ""), ("dist l != m", ""), ("dist l < m", ""), ("dist l >= m", ""),
                                ("dist m in l", ""), ("dist l.index(m)", ""), ("dist l.compter(m)", ""), ("dist \"a\"\nl.retirer(m)", "a\n")] {
        let ligne = 5 + expression.matches('\n').count();
        erreur(&format!("{deux}{expression}\n"), avant, ligne, CIRCULAIRE);
    }
    erreur("quet a <- {}\na[\"x\"] <- a\nquet b <- {}\nb[\"x\"] <- b\ndist a == b\n", "", 5, CIRCULAIRE);
    // L'erreur se rattrape comme les autres.
    sortie(&format!("{deux}assaier:\n    dist l == m\nsi damno e:\n    dist e\nci fine\n"), &format!("{CIRCULAIRE}\n"));
}

#[test]
fn copie_profonde_circulaire() {
    sortie("quet l <- [1]\nl.ajouter(l)\nquet c <- copie_profonde(l)\ndist c\nc[2].ajouter(3)\ndist c\ndist l\n",
        "[1, [...]]\n[1, [...], 3]\n[1, [...]]\n");
    // Sans cycle, rien ne change : une liste partagée est copiée à chaque fois.
    sortie("quet x <- [0]\nquet p <- copie_profonde([x, x])\np[1].ajouter(1)\ndist p\n", "[[0, 1], [0]]\n");
}

#[test]
fn soi_meme_en_argument() {
    sortie("quet l <- [1, 2]\nl.etendre(l)\ndist l\nquet d <- {\"a\": 1}\nd.mettre_a_jour(d)\ndist d\n", "[1, 2, 1, 2]\n{a: 1}\n");
}

#[test]
fn trier_des_elements_incomparables() {
    let message = "Comparaison '<' invalide entre entier et texte";
    erreur("quet l <- [3, \"a\", 1]\nl.trier()\n", "", 2, message);
    erreur("dist \"x\"\ndist trier([3, \"a\", 1])\n", "x\n", 2, message);
    // La liste n'est pas modifiée par un tri qui échoue.
    sortie("quet l <- [3, \"a\", 1]\nassaier:\n    l.trier()\nsi damno e:\n    dist e\nci fine\ndist l\n",
        &format!("{message}\n[3, \"a\", 1]\n"));
    erreur("savir c(x):\n    rendre x[1]\nci fine\ndist trier_par([[2], [\"a\"]], c)\n", "", 4,
        "Comparaison '<' invalide entre texte et entier");
}

#[test]
fn trier_reste_stable() {
    sortie("quet l <- [3, 1, 2, 1.5, -1, 2.0]\nl.trier()\ndist l\ndist trier([\"b\", \"a\", \"c\"])\ndist trier([[2], [1, 5], [1]])\n",
        "[-1, 1, 1.5, 2, 2.0, 3]\n[\"a\", \"b\", \"c\"]\n[[1], [1, 5], [2]]\n");
    sortie("savir c(x):\n    rendre x[1]\nci fine\ndist trier_par([[2, \"b\"], [1, \"a\"], [2, \"a\"]], c)\n",
        "[[1, \"a\"], [2, \"b\"], [2, \"a\"]]\n");
}

#[test]
fn types_parametres_refuses() {
    for (source, t, base) in [
        ("quet l: liste[nombre] <- [1]\n", "liste[nombre]", "liste"),
        ("savir f(d: dict[texte, entier]):\n    rendre d\nci fine\n", "dict[texte, entier]", "dict"),
        ("savir f() rend liste[liste[nombre]]:\n    rendre []\nci fine\n", "liste[liste[nombre]]", "liste"),
        ("quet f <- savir(x: liste[fraction]) rend liste: x\n", "liste[fraction]", "liste"),
    ] {
        erreur(source, "", 1, &format!(
            "Le type « {t} » n'est pas encore pris en charge : annotez « {base} », sans le type des éléments."));
    }
}
