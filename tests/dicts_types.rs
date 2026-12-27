//! Dictionnaires typés dans l'interpréteur : `dict[texte, entier]`,
//! `dict[texte, liste[reel]]`… (voir Fari.md, « Dictionnaires typés »), et
//! la variable de boucle typée `de i: entier <- …`.
//!
//! Règles : un dictionnaire neuf naît typé à un endroit annoté ; un
//! dictionnaire qui existe déjà ne change jamais de type ; chaque ajout est
//! vérifié, par toutes les façons d'écrire dans un dictionnaire ; une
//! modification refusée est sans effet.
//!
//! Les programmes de `tests/dicts_types/` (`nom.fari` et sa sortie,
//! `nom.txt`) servent aussi aux programmes compilés (`dicts_types` de
//! `tests/compilation.rs`). Tous tournent avec le contrôle des marques
//! (`FARI_CONTROLE_MARQUES=1`).

use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};

static COMPTEUR: AtomicU32 = AtomicU32::new(0);

/// Sortie standard, erreurs et code de retour d'un programme, avec le
/// contrôle des marques `controle` (« 1 » ou « oubli »).
fn lancer_avec(source: &str, controle: &str) -> (String, String, Option<i32>) {
    let id = COMPTEUR.fetch_add(1, Ordering::SeqCst);
    let chemin = std::env::temp_dir().join(format!("fari_dicts_types_{}_{id}.fari", std::process::id()));
    std::fs::write(&chemin, source).unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_fari"))
        .arg(&chemin)
        .env("FARI_CONTROLE_MARQUES", controle)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let _ = std::fs::remove_file(&chemin);
    (String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned(), o.status.code())
}

/// Le programme réussit et écrit exactement `attendu`.
fn sortie(nom: &str, source: &str, attendu: &str) {
    let (s, e, code) = lancer_avec(source, "1");
    assert_eq!(code, Some(0), "[{nom}] {source}\n--- sortie ---\n{s}\n--- erreurs ---\n{e}");
    assert_eq!(s, attendu, "[{nom}] {source}");
}

/// Le programme échoue avec `message` à la ligne `ligne`.
fn erreur(source: &str, ligne: usize, message: &str) {
    let (s, e, code) = lancer_avec(source, "1");
    assert_eq!(code, Some(1), "{source}\n--- sortie ---\n{s}\n--- erreurs ---\n{e}");
    assert!(e.contains(&format!("Ligne {ligne} — {message}\n")), "{source}\n--- erreurs ---\n{e}");
}

macro_rules! programmes {
    ($($nom:ident),* $(,)?) => {
        $(#[test]
        fn $nom() {
            sortie(
                stringify!($nom),
                include_str!(concat!("dicts_types/", stringify!($nom), ".fari")),
                include_str!(concat!("dicts_types/", stringify!($nom), ".txt")),
            );
        })*
    };
}

programmes!(
    naissance, fonctions, cles_et_messages, refus_sans_effet, listes_ajoutees, partage_et_copies, conversion,
    lecture_et_ordre, interruptions, arguments, places_sans_type, cycles, boucle_entier, sans_dict_type,
    // Interpréteur seul : prédéfinies (`config_definir`, graphes, jeux…) et
    // archets, que les programmes compilés n'ont pas encore.
    predefinies, creatrices, archets,
);

#[test]
fn annotations_refusees() {
    for (t, message) in [
        ("dict[entier, texte]", "n'est pas pris en charge : les clés sont des textes, écrivez « dict[texte, texte] »."),
        ("dict[nombre,liste[entier]]", "n'est pas pris en charge : les clés sont des textes, écrivez « dict[texte, liste[entier]] »."),
        ("dict[texte]", "n'est pas pris en charge : écrivez le type des clés et celui des valeurs (dict[texte, entier]…), ou « dict »."),
        ("dict[texte, liste]", "n'est pas pris en charge : écrivez le type des éléments (dict[texte, liste[entier]]…), ou « dict »."),
        ("dict[texte, dict]", "n'est pas pris en charge : un dictionnaire typé ne contient pas de dictionnaire ; annotez « dict »."),
        ("dict[texte, dict[texte, entier]]", "n'est pas pris en charge : un dictionnaire typé ne contient pas de dictionnaire ; annotez « dict »."),
        ("dict[texte, nombre]", "n'est pas encore pris en charge : annotez « dict », sans le type des éléments."),
        ("liste[dict[texte, entier]]", "n'est pas encore pris en charge : annotez « liste », sans le type des éléments."),
    ] {
        erreur(&format!("quet d: {t} <- {{}}\n"), 1, &format!("Le type « {t} » {message}"));
        erreur(&format!("dist 1\nsavir f(d: {t}):\n    rendre d\nci fine\n"), 2, &format!("Le type « {t} » {message}"));
    }
    let profond = format!("dict[texte, {}entier{}]", "liste[".repeat(63), "]".repeat(63));
    erreur(&format!("quet d: {profond} <- {{}}\n"), 1, &format!("Le type « {profond} » a trop de niveaux (63 au plus)."));
    let permis = format!("dict[texte, {}entier{}]", "liste[".repeat(62), "]".repeat(62));
    sortie("62 niveaux", &format!("quet d: {permis} <- {{}}\ndist d\n"), "{}\n");
    for t in ["reel", "liste[entier]", "nombre"] {
        erreur(&format!("de i: {t} <- 1 jusques a 3:\n    dist i\nci fine\n"), 1, &format!(
            "La variable d'une boucle « de » ne s'annote que « entier » : de i: entier <- <debut> jusques a <fin> (reçu « {t} »)."));
    }
}

#[test]
fn boucle_entier_portee() {
    // Après la boucle, `i` n'existe plus (un nom inconnu vaut son texte), et
    // un `i` de dehors, même d'un autre type, a gardé sa valeur et son type.
    sortie("après la boucle", "de i: entier <- 1 jusques a 2:\n    dist i\nci fine\ndist i\n", "1\n2\ni\n");
    sortie("un autre i dehors",
        "quet i: texte <- \"dehors\"\nde i: entier <- 1 jusques a 1:\n    dist i + 1\nci fine\ni <- i + \"!\"\ndist i\n",
        "2\ndehors!\n");
    erreur("quet i: texte <- \"a\"\nde i: entier <- 1 jusques a 1:\n    dist i\nci fine\ni <- 5\n", 5,
        "Variable 'i' : type 'texte' attendu, reçu 'entier' (valeur : 5).");
}

#[test]
fn erreurs_avec_leur_ligne() {
    erreur("quet d: dict[texte, entier] <- {}\nd[\"a\"] <- \"x\"\n", 2,
        "Clé 'a' : valeur de dict[texte, entier] — type 'entier' attendu, reçu 'texte' (valeur : x).");
    erreur("quet d: dict[texte, entier] <- {\n    \"a\": 1,\n    \"b\": vrai\n}\n", 1,
        "Variable 'd' : clé 'b' — type 'entier' attendu, reçu 'bool' (valeur : vrai).");
    erreur("savir f(d: dict[texte, entier]):\n    rendre d\nci fine\n\nf({\"a\": 1.5})\n", 5,
        "'f' : argument 'd', clé 'a' — type 'entier' attendu, reçu 'reel' (valeur : 1.5).");
    erreur("dist 1\nde i: entier <- 1 jusques a 2.5:\n    dist i\nci fine\n", 2,
        "Fin du 'de' — type 'entier' attendu, reçu 'reel' (valeur : 2.5).");
}

#[test]
fn controle_des_marques_eprouve() {
    // Sans l'effacement des marques, le contrôle s'arrête (code 70) : une
    // liste créée par `u[…] <- […]` est arrivée dans un dictionnaire sans
    // type, dans un programme qui écrit un `dict[texte, liste[entier]]`.
    let source = "quet d: dict[texte, liste[entier]] <- {\"a\": [1]}\nquet u <- {}\nu[\"a\"] <- [5]\ndist u\n";
    let (s, e, code) = lancer_avec(source, "oubli");
    assert_eq!(code, Some(70), "{s}\n{e}");
    assert!(e.contains("Contrôle des marques : une liste marquée est accessible par « u » (ligne 3)."), "{e}");
    let (s, e, code) = lancer_avec(source, "1");
    assert_eq!((s.as_str(), code), ("{a: [5]}\n", Some(0)), "{e}");
}
