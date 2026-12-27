//! Listes typées dans l'interpréteur : `liste[entier]`, `liste[reel]`,
//! `liste[bool]`, `liste[texte]` (voir Fari.md, « Listes typées »).
//!
//! Règle : une nouvelle liste naît typée ; une liste qui existe déjà ne
//! change jamais de type. Le type vit sur la liste : chaque ajout est
//! vérifié, par n'importe quel nom ; un ajout refusé laisse la liste
//! intacte. Les programmes sans `liste[T]` se comportent comme avant.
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
    let chemin = std::env::temp_dir().join(format!("fari_listes_typees_{}_{id}.fari", std::process::id()));
    std::fs::write(&chemin, source).unwrap();
    // Contrôle des marques (réservé aux tests) : après chaque instruction,
    // aucune liste accessible n'attend encore le type de sa place.
    let mut enfant = Command::new(env!("CARGO_BIN_EXE_fari"))
        .arg(&chemin)
        .env("FARI_CONTROLE_MARQUES", "1")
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
    assert!(e.contains(&format!("Ligne {ligne} — {message}\n")), "{source}\n--- erreurs ---\n{e}");
}

/// `instruction` sous `assaier` : son erreur est affichée (« refus : … »).
fn refus(instruction: &str) -> String {
    format!("assaier:\n    {instruction}\nsi damno e:\n    dist \"refus : \" + e\nci fine\n")
}

#[test]
fn litteraux_et_listes_vides() {
    sortie(
        "quet l: liste[entier] <- [1, 2, 3]\nquet r: liste[reel] <- [1.5, -0.0]\nquet b: liste[bool] <- [vrai, faux]\n\
         quet t: liste[texte] <- [\"a\", \"b\\\"c\"]\nquet v: liste[texte] <- []\nv.ajouter(\"x\")\n\
         dist l\ndist r\ndist b\ndist t\ndist v\ndist type(l)\n",
        "[1, 2, 3]\n[1.5, -0.0]\n[vrai, faux]\n[\"a\", \"b\\\"c\"]\n[\"x\"]\nliste\n",
    );
    // Hors de toute annotation, rien ne change : liste sans type.
    sortie("quet u <- [1, \"a\"]\nu.ajouter(nul)\nquet w <- []\nw.ajouter(2.5)\ndist u\ndist w\n", "[1, \"a\", nul]\n[2.5]\n");
    // Espaces permis dans l'annotation.
    sortie("quet l: liste[ entier ] <- [1]\ndist l\n", "[1]\n");
}

#[test]
fn elements_refuses_a_la_naissance() {
    erreur("quet m: liste[entier] <- [1, \"a\"]\n", "", 1,
        "Variable 'm' : élément 2 — type 'entier' attendu, reçu 'texte' (valeur : a).");
    // Pas de conversion : un entier n'entre pas dans une liste[reel].
    erreur("quet r: liste[reel] <- [1.5, 2]\n", "", 1,
        "Variable 'r' : élément 2 — type 'reel' attendu, reçu 'entier' (valeur : 2).");
    erreur("quet n: liste[entier] <- [1, 2 ** 70]\n", "", 1,
        "Variable 'n' : élément 2 — entier de 64 bits attendu, reçu un entier trop grand (valeur : 1180591620717411303424).");
    erreur("quet b: liste[bool] <- [vrai, 1]\n", "", 1,
        "Variable 'b' : élément 2 — type 'bool' attendu, reçu 'entier' (valeur : 1).");
    erreur("savir f(l: liste[texte]):\n    rendre l\nci fine\ndist f([\"a\", 3])\n", "", 4,
        "'f' : argument 'l', élément 2 — type 'texte' attendu, reçu 'entier' (valeur : 3).");
    erreur("savir f() rend liste[entier]:\n    rendre [1, 2.5]\nci fine\ndist f()\n", "", 2,
        "'f' doit rendre 'liste[entier]' : élément 2 — type 'entier' attendu, reçu 'reel' (valeur : 2.5).");
    erreur("savir f(l: liste[entier] <- [\"x\"]):\n    rendre l\nci fine\ndist f()\n", "", 4,
        "'f' : valeur par défaut de 'l', élément 1 — type 'entier' attendu, reçu 'texte' (valeur : x).");
}

#[test]
fn ajouts_verifies() {
    erreur("quet v: liste[texte] <- []\nv.ajouter(3)\n", "", 2,
        "ajouter(): élément de liste[texte] — type 'texte' attendu, reçu 'entier' (valeur : 3).");
    erreur("quet r: liste[reel] <- [1.5]\nr.ajouter(reel(3))\ndist r\nr.ajouter(3)\n", "[1.5, 3.0]\n", 4,
        "ajouter(): élément de liste[reel] — type 'reel' attendu, reçu 'entier' (valeur : 3).");
    erreur("quet n: liste[entier] <- [1]\nn.ajouter(2 ** 70)\n", "", 2,
        "ajouter(): élément de liste[entier] — entier de 64 bits attendu, reçu un entier trop grand (valeur : 1180591620717411303424).");
    erreur("quet l: liste[entier] <- [1]\nl[1] <- \"a\"\n", "", 2,
        "Index 1 : élément de liste[entier] — type 'entier' attendu, reçu 'texte' (valeur : a).");
    // L'erreur d'indice passe avant celle du type, comme avant.
    erreur("quet l: liste[entier] <- [1]\nl[5] <- \"a\"\n", "", 2, "Index 5 hors bornes (longueur 1).");
    // Retirer, trier, inverser, vider : rien n'est ajouté, rien n'est vérifié.
    sortie("quet l: liste[entier] <- [3, 1, 2]\nl.trier()\nl.inverser()\ndist l.pop()\nl.retirer(3)\ndist l\nl.vider()\nl.ajouter(7)\ndist l\n",
        "1\n[2]\n[7]\n");
}

/// Une modification refusée est sans effet : la liste reste intacte.
#[test]
fn modifications_refusees_sans_effet() {
    let mut source = String::from("quet l: liste[entier] <- [1, 2, 3]\nquet x: liste <- l\n");
    for instruction in [
        "l.etendre([4, \"x\", 5])",
        "l[1..2] <- [7, \"y\"]",
        "l[1..3 pas 2] <- [7, \"y\"]",
        "l +<- [8, \"z\"]",
        "x +<- [9, \"w\"]",
        "l.ajouter(1.5)",
        "l.inserer(1, \"a\")",
        "l[2] <- vrai",
        "x.etendre([\"a\"])",
    ] {
        source.push_str(&refus(instruction));
        source.push_str("dist l\ndist x\n");
    }
    let refus_l = |m: &str| format!("refus : {m}\n[1, 2, 3]\n[1, 2, 3]\n");
    let attendu = [
        "etendre(): élément de liste[entier] — type 'entier' attendu, reçu 'texte' (valeur : x).",
        "Tranche : élément de liste[entier] — type 'entier' attendu, reçu 'texte' (valeur : y).",
        "Tranche : élément de liste[entier] — type 'entier' attendu, reçu 'texte' (valeur : y).",
        "Opération '+' : élément de liste[entier] — type 'entier' attendu, reçu 'texte' (valeur : z).",
        "Opération '+' : élément de liste[entier] — type 'entier' attendu, reçu 'texte' (valeur : w).",
        "ajouter(): élément de liste[entier] — type 'entier' attendu, reçu 'reel' (valeur : 1.5).",
        "inserer(): élément de liste[entier] — type 'entier' attendu, reçu 'texte' (valeur : a).",
        "Index 2 : élément de liste[entier] — type 'entier' attendu, reçu 'bool' (valeur : vrai).",
        "etendre(): élément de liste[entier] — type 'entier' attendu, reçu 'texte' (valeur : a).",
    ]
    .map(refus_l)
    .concat();
    sortie(&source, &attendu);
}

#[test]
fn operations_entre_listes() {
    // +, *, tranche, copier(), sous_liste() : une liste tirée d'une liste[T]
    // est une liste[T].
    let mut source = String::from("quet l: liste[entier] <- [1, 2, 3]\n");
    for (expr, nom) in [("l + [4]", "a"), ("[0] + l", "b"), ("l * 2", "c"), ("l[2..3]", "d"), ("l.copier()", "e"), ("l.sous_liste(1, 2)", "f")] {
        source.push_str(&format!("quet {nom} <- {expr}\ndist {nom}\n{}", refus(&format!("{nom}.ajouter(\"x\")"))));
    }
    let refus_x = "refus : ajouter(): élément de liste[entier] — type 'entier' attendu, reçu 'texte' (valeur : x).\n";
    let attendu = ["[1, 2, 3, 4]", "[0, 1, 2, 3]", "[1, 2, 3, 1, 2, 3]", "[2, 3]", "[1, 2, 3]", "[1, 2]"]
        .map(|v| format!("{v}\n{refus_x}"))
        .concat();
    sortie(&source, &attendu);
    erreur("quet l: liste[entier] <- [1]\ndist l + [\"x\"]\n", "", 2,
        "Opération '+' : élément de liste[entier] — type 'entier' attendu, reçu 'texte' (valeur : x).");
    erreur("quet l: liste[entier] <- [1]\ndist [\"x\"] + l\n", "", 2,
        "Opération '+' : élément de liste[entier] — type 'entier' attendu, reçu 'texte' (valeur : x).");
    // Deux types différents : refus, même si l'une est vide ; pas de
    // conversion d'entier en réel.
    erreur("quet l: liste[entier] <- [1]\nquet t: liste[texte] <- []\ndist l + t\n", "", 3,
        "Opération '+' invalide entre liste[entier] et liste[texte]");
    erreur("quet l: liste[entier] <- [1]\nquet r: liste[reel] <- [1.5]\ndist r + l\n", "", 3,
        "Opération '+' invalide entre liste[reel] et liste[entier]");
    // Le type ne compte ni dans les comparaisons, ni dans l'affichage.
    sortie("quet l: liste[entier] <- [1, 2]\nquet r: liste[reel] <- [1.0, 2.0]\ndist l = r\ndist l = [1, 2]\ndist 2 in l\ndist \"{l}\"\n",
        "vrai\nvrai\nvrai\n[1, 2]\n");
}

/// Liste typée + liste sans type, hors contexte : une liste[T] dans les deux
/// ordres.
#[test]
fn liste_sans_type_plus_liste_typee() {
    let source = format!(
        "quet l: liste[entier] <- [1, 2]\nquet u <- [3, 4]\nquet a <- u + l\nquet b <- l + u\ndist a\ndist b\n{}{}\
         quet total <- []\ntotal <- total + l\ndist total\n{}dist total\n",
        refus("a.ajouter(\"x\")"),
        refus("b.ajouter(\"x\")"),
        refus("total.ajouter(\"trois\")"),
    );
    sortie(
        &source,
        "[3, 4, 1, 2]\n[1, 2, 3, 4]\n\
         refus : ajouter(): élément de liste[entier] — type 'entier' attendu, reçu 'texte' (valeur : x).\n\
         refus : ajouter(): élément de liste[entier] — type 'entier' attendu, reçu 'texte' (valeur : x).\n\
         [1, 2]\n\
         refus : ajouter(): élément de liste[entier] — type 'entier' attendu, reçu 'texte' (valeur : trois).\n\
         [1, 2]\n",
    );
}

#[test]
fn listes_nees_typees() {
    // Dans un contexte typé, une expression qui crée une liste la crée typée.
    sortie(
        "quet z: liste[entier] <- [0] * 3\nquet c: liste[entier] <- [x * 2 por cadhuna x in [1, 2]]\n\
         quet a <- [5, 6]\nquet d: liste[entier] <- a + a\nquet e: liste[entier] <- [] + a\n\
         quet f: liste[entier] <- [1] si vrai autrement []\nquet g: liste[entier] <- a[1..1]\ndist z\ndist c\ndist d\ndist e\ndist f\ndist g\n\
         a.ajouter(\"a ne change pas\")\ndist a\n",
        "[0, 0, 0]\n[2, 4]\n[5, 6, 5, 6]\n[5, 6]\n[1]\n[5]\n[5, 6, \"a ne change pas\"]\n",
    );
    // Fonctions et méthodes prédéfinies qui créent une liste neuve.
    sortie(
        "quet a: liste[entier] <- intervalle(1, 4)\nquet b: liste[texte] <- mots(\"un deux\")\n\
         quet c: liste[texte] <- \"x,y\".diviser(\",\")\nquet d: liste[texte] <- {\"k\": 1}.cles()\n\
         quet e: liste[entier] <- {\"k\": 1}.valeurs()\nquet f: liste[entier] <- trier([3, 1])\n\
         quet g: liste[entier] <- unique([1, 1])\nquet h: liste[entier] <- inverser([1, 2])\nquet i: liste[texte] <- lignes(\"p\\nq\")\n\
         dist a\ndist b\ndist c\ndist d\ndist e\ndist f\ndist g\ndist h\ndist i\n",
        "[1, 2, 3]\n[\"un\", \"deux\"]\n[\"x\", \"y\"]\n[\"k\"]\n[1]\n[1, 3]\n[1]\n[2, 1]\n[\"p\", \"q\"]\n",
    );
    erreur("quet b: liste[entier] <- mots(\"un deux\")\n", "", 1,
        "Variable 'b' : élément 1 — type 'entier' attendu, reçu 'texte' (valeur : un).");
    // Valeur par défaut : une liste neuve à chaque appel.
    sortie("savir f(l: liste[entier] <- []):\n    l.ajouter(1)\n    rendre l\nci fine\ndist f()\ndist f()\n", "[1]\n[1]\n");
}

#[test]
fn copies_profondes_et_graphes() {
    // copie_profonde garde le type ; une liste typée mise dans un graphe
    // garde le sien quand une prédéfinie y ajoute.
    sortie(
        &format!(
            "quet l: liste[entier] <- [1, 2]\nquet c <- copie_profonde(l)\n{}quet u <- copie_profonde([l])\n{}dist(c, u)\n\
             quet g <- graphe_creer(faux)\nquet n: liste[texte] <- []\ng[\"noeuds\"] <- n\ngraphe_ajouter_noeud(g, \"a\")\n{}dist n\n\
             quet v: liste[texte] <- []\ng[\"aretes\"][\"a\"] <- v\n{}dist v\n",
            refus("c.ajouter(\"x\")"),
            refus("u[1].ajouter(\"x\")"),
            refus("graphe_ajouter_noeud(g, 5)"),
            refus("graphe_ajouter_arete(g, \"a\", \"b\")"),
        ),
        "refus : ajouter(): élément de liste[entier] — type 'entier' attendu, reçu 'texte' (valeur : x).\n\
         refus : ajouter(): élément de liste[entier] — type 'entier' attendu, reçu 'texte' (valeur : x).\n[1, 2] [[1, 2]]\n\
         refus : graphe_ajouter_noeud(): élément de liste[texte] — type 'texte' attendu, reçu 'entier' (valeur : 5).\n[\"a\"]\n\
         refus : graphe_ajouter_arete(): élément de liste[texte] — type 'texte' attendu, reçu 'dict' (valeur : {a: \"b\", poids: 1}).\n[]\n",
    );
}

#[test]
fn liste_sans_type_refusee() {
    erreur("quet a <- [1, 2]\nquet b: liste[entier] <- a\n", "", 2,
        "Variable 'b' : type 'liste[entier]' attendu, reçu 'liste' (valeur : [1, 2]).");
    erreur("savir f(l: liste[entier]):\n    rendre l\nci fine\nquet a <- [1]\ndist f(a)\n", "", 5,
        "'f' : argument 'l' — type 'liste[entier]' attendu, reçu 'liste' (valeur : [1]).");
    erreur("savir f() rend liste[entier]:\n    quet r <- [1]\n    rendre r\nci fine\ndist f()\n", "", 3,
        "'f' doit rendre 'liste[entier]', a rendu 'liste' (valeur : [1]).");
    // Le résultat d'une fonction du programme est une liste qui existe déjà.
    erreur("savir f() rend liste:\n    rendre [1]\nci fine\nquet b: liste[entier] <- f()\n", "", 4,
        "Variable 'b' : type 'liste[entier]' attendu, reçu 'liste' (valeur : [1]).");
    // `liste(a)` rend la même liste : elle n'est pas neuve.
    erreur("quet a <- [1]\nquet b: liste[entier] <- liste(a)\n", "", 2,
        "Variable 'b' : type 'liste[entier]' attendu, reçu 'liste' (valeur : [1]).");
    // Une méthode d'archet nommée « copier » qui rend une liste partagée :
    // la liste n'est pas typée après coup.
    erreur("archet B:\n    savir creer(soi):\n        soi.l <- [1]\n    ci fine\n    savir copier(soi):\n        rendre soi.l\n    ci fine\nci fine\n\
            quet o <- nouveau B()\nquet b: liste[entier] <- o.copier()\n", "", 10,
        "Variable 'b' : type 'liste[entier]' attendu, reçu 'liste' (valeur : [1]).");
    // Conversion : une copie vérifiée ; l'originale reste sans type.
    sortie("quet a <- [1, 2]\nquet b: liste[entier] <- a.copier()\nb.ajouter(3)\na.ajouter(\"x\")\ndist a\ndist b\n",
        "[1, 2, \"x\"]\n[1, 2, 3]\n");
    erreur("quet a <- [1, \"x\"]\nquet b: liste[entier] <- a.copier()\n", "", 2,
        "Variable 'b' : élément 2 — type 'entier' attendu, reçu 'texte' (valeur : x).");
    // Une liste typée d'un autre type.
    erreur("quet t: liste[texte] <- [\"a\"]\nquet b: liste[entier] <- t\n", "", 2,
        "Variable 'b' : type 'liste[entier]' attendu, reçu 'liste[texte]' (valeur : [\"a\"]).");
    erreur("quet t: liste[texte] <- []\nsavir f(l: liste[reel]):\n    rendre l\nci fine\ndist f(t)\n", "", 5,
        "'f' : argument 'l' — type 'liste[reel]' attendu, reçu 'liste[texte]' (valeur : []).");
}

#[test]
fn liste_typee_recue_par_liste() {
    // Même liste, qui garde son type ; « liste » seul n'est pas un type fixe.
    sortie(
        &format!(
            "quet l: liste[entier] <- [1, 2]\nquet x: liste <- l\n{}x.ajouter(3)\ndist l\nx <- [\"a\"]\ndist x\ndist l\n\
             savir f(p: liste):\n    p[1] <- \"a\"\nci fine\n{}savir g(p):\n    p.ajouter(4)\nci fine\ng(l)\ndist l\n",
            refus("x.ajouter(\"a\")"),
            refus("f(l)"),
        ),
        "refus : ajouter(): élément de liste[entier] — type 'entier' attendu, reçu 'texte' (valeur : a).\n[1, 2, 3]\n[\"a\"]\n[1, 2, 3]\n\
         refus : Index 1 : élément de liste[entier] — type 'entier' attendu, reçu 'texte' (valeur : a).\n[1, 2, 3, 4]\n",
    );
    // « liste » sans type d'éléments garde son sens : pas de type fixe.
    sortie("quet l: liste <- [1]\nl <- 5\ndist l\n", "5\n");
}

#[test]
fn variables_typees() {
    erreur("quet l: liste[entier] <- [1]\nl <- 5\n", "", 2,
        "Variable 'l' : type 'liste[entier]' attendu, reçu 'entier' (valeur : 5).");
    erreur("quet l: liste[entier] <- [1]\nl <- [\"a\"]\n", "", 2,
        "Variable 'l' : élément 1 — type 'entier' attendu, reçu 'texte' (valeur : a).");
    erreur("quet l: liste[entier] <- [1]\nquet m <- [2]\nl <- m\n", "", 3,
        "Variable 'l' : type 'liste[entier]' attendu, reçu 'liste' (valeur : [2]).");
    sortie("quet l: liste[entier] <- [1]\nl <- []\nl +<- [2]\nl <- l + [3]\ndist l\n", "[2, 3]\n");
    // Paramètre : garde son type dans la fonction.
    erreur("savir f(l: liste[entier]):\n    l <- [\"a\"]\nci fine\nf([1])\n", "", 2,
        "Variable 'l' : élément 1 — type 'entier' attendu, reçu 'texte' (valeur : a).");
}

#[test]
fn arguments_nes_types() {
    // Fonction nommée, fonction anonyme, appel d'une valeur, méthode et
    // constructeur d'archet.
    sortie(
        "savir f(l: liste[entier]):\n    l.ajouter(9)\n    rendre l\nci fine\ndist f([1])\ndist f([] + [2])\n\
         quet g <- savir(l: liste[reel]) rend liste[reel]: l + [0.5]\ndist g([1.5])\nquet h <- [g]\ndist h[1]([2.5])\n\
         archet A:\n    savir creer(soi, l: liste[texte]):\n        soi.l <- l\n    ci fine\n    savir plus(soi, m: liste[texte]):\n        rendre soi.l + m\n    ci fine\nci fine\n\
         quet a <- nouveau A([\"x\"])\ndist a.plus([\"y\"])\n",
        "[1, 9]\n[2, 9]\n[1.5, 0.5]\n[2.5, 0.5]\n[\"x\", \"y\"]\n",
    );
    erreur("quet g <- savir(l: liste[reel]): l\ndist g([1])\n", "", 2,
        "'<lambda>' : argument 'l', élément 1 — type 'reel' attendu, reçu 'entier' (valeur : 1).");
}

/// Pour typer `f([1, 2])`, l'interpréteur cherche `f` avant de calculer les
/// arguments ; l'appel la cherche de nouveau après, comme toujours : un
/// argument qui réaffecte ou redéfinit `f` donne le même résultat qu'avant.
#[test]
fn fonction_cherchee_avant_ses_arguments() {
    let programme = "savir f(l):\n    rendre \"ancienne f : \" + texte(l)\nci fine\n\
                     savir nouvelle(l):\n    rendre \"nouvelle f : \" + texte(l)\nci fine\n\
                     savir g():\n    global f\n    f <- nouvelle\n    rendre 1\nci fine\n\
                     dist f([g(), 2])\ndist f([3])\n\
                     savir h(l):\n    rendre \"ancienne h\"\nci fine\n\
                     savir k():\n    global h\n    savir h(l):\n        rendre \"h redéfinie : \" + texte(l)\n    ci fine\n    rendre 5\nci fine\n\
                     dist h([k()])\n";
    let attendu = "nouvelle f : [1, 2]\nnouvelle f : [3]\nh redéfinie : [5]\n";
    sortie(programme, attendu);
    // Même programme, une annotation liste[T] ailleurs : la recherche
    // anticipée a lieu, le résultat ne change pas.
    let avec_liste_typee = format!("savir inutile(l: liste[entier]):\n    rendre l\nci fine\n{programme}");
    sortie(&avec_liste_typee, attendu);
    // Une fonction inconnue et un argument en erreur : l'erreur de
    // l'argument d'abord, comme avant.
    for prefixe in ["", "savir inutile(l: liste[entier]):\n    rendre l\nci fine\n"] {
        let lignes = prefixe.lines().count();
        erreur(&format!("{prefixe}dist inconnue([x_inconnu])\n"), "", lignes + 1, "Variable 'x_inconnu' inconnue.");
    }
}

#[test]
fn types_parametres_encore_refuses() {
    for (source, t, base) in [
        ("quet l: liste[nombre] <- [1]\n", "liste[nombre]", "liste"),
        ("quet l: liste[liste[nombre]] <- [[1]]\n", "liste[liste[nombre]]", "liste"),
        ("savir f() rend liste[quelconque]:\n    rendre []\nci fine\n", "liste[quelconque]", "liste"),
        ("savir f(d: dict[texte, entier]):\n    rendre d\nci fine\n", "dict[texte, entier]", "dict"),
    ] {
        erreur(source, "", 1, &format!("Le type « {t} » n'est pas encore pris en charge : annotez « {base} », sans le type des éléments."));
    }
}
