//! Listes typées imbriquées dans l'interpréteur : `liste[liste[entier]]`,
//! `liste[liste[liste[texte]]]`… (voir Fari.md, « Listes typées »).
//!
//! Règles : chaque liste vérifie son propre niveau ; les listes qu'une
//! expression crée, à chaque niveau, naissent du type de leur place ; une
//! liste qui existe déjà ne change jamais de type (une ligne sans type est
//! refusée). Une modification refusée est sans effet, à tous les niveaux.
//!
//! Tous les programmes tournent avec le contrôle des marques
//! (`FARI_CONTROLE_MARQUES=1`) : après chaque instruction et chaque erreur
//! attrapée, aucune liste accessible n'attend encore son type.

use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

static COMPTEUR: AtomicU32 = AtomicU32::new(0);

/// Sortie standard, erreurs et code de retour d'un programme, avec le
/// contrôle des marques `controle` (« 1 » ou « oubli »).
fn lancer_avec(source: &str, controle: &str) -> (String, String, Option<i32>) {
    let id = COMPTEUR.fetch_add(1, Ordering::SeqCst);
    let chemin = std::env::temp_dir().join(format!("fari_listes_imbriquees_{}_{id}.fari", std::process::id()));
    std::fs::write(&chemin, source).unwrap();
    let mut enfant = Command::new(env!("CARGO_BIN_EXE_fari"))
        .arg(&chemin)
        .env("FARI_CONTROLE_MARQUES", controle)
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

fn lancer(source: &str) -> (String, String, Option<i32>) {
    lancer_avec(source, "1")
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
    let corps = instruction.replace('\n', "\n    ");
    format!("assaier:\n    {corps}\nsi damno e:\n    dist \"refus : \" + e\nci fine\n")
}

#[test]
fn types_et_profondeur() {
    sortie(
        "quet m: liste[liste[entier]] <- [[1, 2], [3], []]\nquet c: liste[liste[liste[texte]]] <- [[[\"a\"]], []]\n\
         quet e: liste[ liste[ reel ] ] <- []\ndist m\ndist c\ndist e\ndist(type(m), type(m[1]))\n",
        "[[1, 2], [3], []]\n[[[\"a\"]], []]\n[]\nliste liste\n",
    );
    // 63 niveaux au plus.
    let type_de = |n: usize| format!("{}entier{}", "liste[".repeat(n), "]".repeat(n));
    sortie(&format!("quet p: {} <- []\ndist p\n", type_de(63)), "[]\n");
    erreur(&format!("quet p: {} <- []\n", type_de(64)), "", 1, &format!("Le type « {} » a trop de niveaux (63 au plus).", type_de(64)));
    // `liste[liste]` : le type des éléments manque.
    for source in ["quet m: liste[liste] <- []\n", "savir f(m: liste[liste[liste]]):\n    rendre m\nci fine\n"] {
        let t = if source.contains("liste[liste[liste]]") { "liste[liste[liste]]" } else { "liste[liste]" };
        erreur(source, "", 1, &format!(
            "Le type « {t} » n'est pas pris en charge : écrivez le type des éléments (liste[liste[entier]]…), ou « liste »."));
    }
    // Les autres types paramétrés gardent leur message.
    erreur("quet m: liste[liste[nombre]] <- []\n", "", 1,
        "Le type « liste[liste[nombre]] » n'est pas encore pris en charge : annotez « liste », sans le type des éléments.");
}

#[test]
fn naissance_a_chaque_place() {
    // Chaque place typée : les lignes créées par l'expression naissent
    // liste[entier] (un ajout de texte y est refusé).
    let ligne_typee = |nom: &str| refus(&format!("{nom}[1].ajouter(\"x\")"));
    let mut source = String::from(
        "quet m: liste[liste[entier]] <- [[1], [2] + [3], [4] * 2, [x por cadhuna x in [5]], [6, 7][1..1]]\n");
    source.push_str("dist m\n");
    source.push_str(&ligne_typee("m"));
    for i in 2..=5 {
        source.push_str(&refus(&format!("m[{i}].ajouter(\"x\")")));
    }
    source.push_str(
        "m <- [[8]]\nsavir f(p: liste[liste[entier]]) rend liste[liste[entier]]:\n    p[1].ajouter(9)\n    rendre p + [[10]]\nci fine\n\
         quet r <- f([[1]])\ndist r\n");
    source.push_str(&ligne_typee("r"));
    source.push_str(&refus("r[2].ajouter(\"x\")"));
    source.push_str(
        "savir d(p: liste[liste[entier]] <- [[0]]):\n    rendre p\nci fine\nquet q <- d()\ndist q\n\
         quet g <- savir(p: liste[liste[entier]]) rend liste[liste[entier]]: p\nquet s <- g([[1], [2]])\ndist s\n");
    source.push_str(&ligne_typee("q"));
    source.push_str(&ligne_typee("s"));
    source.push_str("m.ajouter([1])\nm.inserer(1, [2])\nm.etendre([[3], [4]])\nm[1] <- [5]\nm[2..2] <- [[6]]\ndist m\n");
    for i in 1..=5 {
        source.push_str(&refus(&format!("m[{i}].ajouter(\"x\")")));
    }
    let refus_x = "refus : ajouter(): élément de liste[entier] — type 'entier' attendu, reçu 'texte' (valeur : x).\n";
    let attendu = format!(
        "[[1], [2, 3], [4, 4], [5], [6]]\n{}[[1, 9], [10]]\n{refus_x}{refus_x}[[0]]\n[[1], [2]]\n{refus_x}{refus_x}\
         [[5], [6], [1], [3], [4]]\n{}",
        refus_x.repeat(5),
        refus_x.repeat(5),
    );
    sortie(&source, &attendu);
}

#[test]
fn ligne_existante_sans_type_refusee() {
    // Règle E : une liste qui existe déjà sans type ne devient pas typée,
    // même dans un littéral neuf ; elle n'est jamais modifiée.
    let mut source = String::from("quet u <- [1]\nquet m: liste[liste[entier]] <- [[0]]\n");
    for i in ["quet n: liste[liste[entier]] <- [u, [1]]", "m.ajouter(u)", "m[1] <- u", "m <- [[1], u]", "m.etendre([[2], u])", "m +<- [u]"] {
        source.push_str(&refus(i));
    }
    source.push_str("u.ajouter(\"texte\")\ndist u\ndist m\n");
    let recu = "type 'liste[entier]' attendu, reçu 'liste' (valeur : [1]).";
    let attendu = format!(
        "refus : Variable 'n' : élément 1 — {recu}\nrefus : ajouter(): élément de liste[liste[entier]] — {recu}\n\
         refus : Index 1 : élément de liste[liste[entier]] — {recu}\nrefus : Variable 'm' : élément 2 — {recu}\n\
         refus : etendre(): élément de liste[liste[entier]] — {recu}\nrefus : Opération '+' : élément de liste[liste[entier]] — {recu}\n\
         [1, \"texte\"]\n[[0]]\n");
    sortie(&source, &attendu);
}

#[test]
fn messages_a_chemin() {
    erreur("quet m: liste[liste[entier]] <- [[1], [2.5]]\n", "", 1,
        "Variable 'm' : élément 2, élément 1 — type 'entier' attendu, reçu 'reel' (valeur : 2.5).");
    erreur("quet c: liste[liste[liste[entier]]] <- [[[1]], [[2], [3, \"a\"]]]\n", "", 1,
        "Variable 'c' : élément 2, élément 2, élément 2 — type 'entier' attendu, reçu 'texte' (valeur : a).");
    erreur("quet m: liste[liste[entier]] <- [[1], 2]\n", "", 1,
        "Variable 'm' : élément 2 — type 'liste[entier]' attendu, reçu 'entier' (valeur : 2).");
    erreur("quet m: liste[liste[entier]] <- [[1], [2 ** 70]]\n", "", 1,
        "Variable 'm' : élément 2, élément 1 — entier de 64 bits attendu, reçu un entier trop grand (valeur : 1180591620717411303424).");
    let mut source = String::from(
        "quet m: liste[liste[entier]] <- [[1]]\nquet r: liste[reel] <- [1.5]\nquet u <- [1]\nquet rr: liste[liste[reel]] <- [[1.5]]\n\
         savir f(p: liste[liste[entier]]):\n    rendre p\nci fine\n");
    for i in ["m.ajouter(r)", "m.ajouter(u)", "m.ajouter([1.5])", "m[1] <- 3", "m[1] <- [1, vrai]", "f(rr)", "f([[1], [\"a\"]])", "m[1..1] <- [[2], 3]"] {
        source.push_str(&refus(i));
    }
    source.push_str("dist m\n");
    let attendu = "refus : ajouter(): élément de liste[liste[entier]] — type 'liste[entier]' attendu, reçu 'liste[reel]' (valeur : [1.5]).\n\
        refus : ajouter(): élément de liste[liste[entier]] — type 'liste[entier]' attendu, reçu 'liste' (valeur : [1]).\n\
        refus : ajouter(): élément de liste[liste[entier]], élément 1 — type 'entier' attendu, reçu 'reel' (valeur : 1.5).\n\
        refus : Index 1 : élément de liste[liste[entier]] — type 'liste[entier]' attendu, reçu 'entier' (valeur : 3).\n\
        refus : Index 1 : élément de liste[liste[entier]], élément 2 — type 'entier' attendu, reçu 'bool' (valeur : vrai).\n\
        refus : 'f' : argument 'p' — type 'liste[liste[entier]]' attendu, reçu 'liste[liste[reel]]' (valeur : [[1.5]]).\n\
        refus : 'f' : argument 'p', élément 2, élément 1 — type 'entier' attendu, reçu 'texte' (valeur : a).\n\
        refus : Tranche : élément de liste[liste[entier]] — type 'liste[entier]' attendu, reçu 'entier' (valeur : 3).\n\
        [[1]]\n";
    sortie(&source, attendu);
}

#[test]
fn modifications_refusees_sans_effet() {
    // Une modification refusée laisse la liste intacte, à tous les niveaux.
    let mut source = String::from("quet m: liste[liste[entier]] <- [[1, 2], [3]]\nquet x: liste <- m\n");
    for i in [
        "m.ajouter([4, \"x\"])",
        "m.inserer(1, [[1]])",
        "m[1] <- [1, 2.5]",
        "m[1..1] <- [[7], [\"y\"]]",
        "m[1..2 pas 2] <- [[7.5]]",
        "m.etendre([[5], [6.5]])",
        "m +<- [[8], [vrai]]",
        "x.ajouter([9, \"w\"])",
        "m[1].ajouter(\"z\")",
        "m[1][1] <- \"w\"",
        "m[2].etendre([4, 4.5])",
        "m <- [[1], [2], 3]",
    ] {
        source.push_str(&refus(i));
        source.push_str("dist m\n");
    }
    let (s, e, code) = lancer(&source);
    assert_eq!(code, Some(0), "{source}\n{e}");
    let lignes: Vec<&str> = s.lines().collect();
    assert_eq!(lignes.len(), 24, "{s}");
    for paire in lignes.chunks(2) {
        assert!(paire[0].starts_with("refus : "), "{s}");
        assert_eq!(paire[1], "[[1, 2], [3]]", "{s}");
    }
}

#[test]
fn partage_et_copie_profonde() {
    // Le littéral répété partage ses lignes (typé ou non) ; copie_profonde
    // les sépare, et ne touche pas l'original.
    sortie(
        "quet m: liste[liste[entier]] <- [[0] * 2] * 2\nm[1][1] <- 5\ndist m\n\
         quet u <- [[0] * 2] * 2\nu[1][1] <- 5\ndist u\n\
         quet v <- [[0] * 2] * 2\nquet c <- copie_profonde(v)\nc[1][1] <- 5\ndist v\ndist c\n\
         quet t: liste[liste[entier]] <- [[0] * 2] * 2\nquet d: liste[liste[entier]] <- copie_profonde(t)\nd[1][1] <- 5\ndist t\ndist d\n",
        "[[5, 0], [5, 0]]\n[[5, 0], [5, 0]]\n[[0, 0], [0, 0]]\n[[5, 0], [0, 0]]\n[[0, 0], [0, 0]]\n[[5, 0], [0, 0]]\n",
    );
    // `+`, tranche, copier() et `*` : une nouvelle liste extérieure, des
    // lignes partagées.
    sortie(
        "quet m: liste[liste[entier]] <- [[1], [2]]\nquet a <- m + []\nquet b <- m[1..2]\nquet c <- m.copier()\nquet d <- m * 1\n\
         m[1].ajouter(9)\ndist(a, b, c, d)\n",
        "[[1, 9], [2]] [[1, 9], [2]] [[1, 9], [2]] [[1, 9], [2]]\n",
    );
}

#[test]
fn copie_profonde_convertit() {
    // Dans un contexte typé, copie_profonde(u) crée des listes typées à tous
    // les niveaux, chaque élément vérifié, sans toucher à u.
    let mut source = String::from(
        "quet u <- [[1, 2], [3]]\nquet t: liste[liste[entier]] <- copie_profonde(u)\ndist t\n\
         u[1].ajouter(\"u reste sans type\")\ndist u\ndist t\n");
    source.push_str(&refus("t.ajouter([\"x\"])"));
    source.push_str(&refus("t[1].ajouter(\"x\")"));
    // Lignes partagées dans u : la copie les sépare.
    source.push_str("quet p <- [[0] * 2] * 2\nquet q: liste[liste[entier]] <- copie_profonde(p)\nq[1][1] <- 5\ndist p\ndist q\n");
    // Un seul niveau, et un paramètre.
    source.push_str(
        "quet w <- [1, 2]\nquet s: liste[entier] <- copie_profonde(w)\nsavir f(x: liste[liste[entier]]):\n    x[1].ajouter(0)\n    \
         rendre x\nci fine\ndist f(copie_profonde([[7]]))\n");
    source.push_str(&refus("s.ajouter(1.5)"));
    // Un élément du mauvais type : refus, u intacte.
    source.push_str("quet v <- [[1], [\"a\"]]\n");
    source.push_str(&refus("quet r: liste[liste[entier]] <- copie_profonde(v)"));
    source.push_str("v[2].ajouter(4)\ndist v\n");
    // u + [] et copier() ne convertissent pas : les lignes restent sans type.
    source.push_str(&refus("quet r: liste[liste[entier]] <- u + []"));
    source.push_str(&refus("quet r: liste[liste[entier]] <- u.copier()"));
    let attendu = "[[1, 2], [3]]\n[[1, 2, \"u reste sans type\"], [3]]\n[[1, 2], [3]]\n\
        refus : ajouter(): élément de liste[liste[entier]], élément 1 — type 'entier' attendu, reçu 'texte' (valeur : x).\n\
        refus : ajouter(): élément de liste[entier] — type 'entier' attendu, reçu 'texte' (valeur : x).\n\
        [[0, 0], [0, 0]]\n[[5, 0], [0, 0]]\n[[7, 0]]\n\
        refus : ajouter(): élément de liste[entier] — type 'entier' attendu, reçu 'reel' (valeur : 1.5).\n\
        refus : Variable 'r' : élément 2, élément 1 — type 'entier' attendu, reçu 'texte' (valeur : a).\n\
        [[1], [\"a\", 4]]\n\
        refus : Variable 'r' : élément 1 — type 'liste[entier]' attendu, reçu 'liste' (valeur : [1, 2, \"u reste sans type\"]).\n\
        refus : Variable 'r' : élément 1 — type 'liste[entier]' attendu, reçu 'liste' (valeur : [1, 2, \"u reste sans type\"]).\n";
    sortie(&source, attendu);
}

#[test]
fn trier_puis_copie_profonde() {
    // trier crée la liste extérieure, mais ses lignes restent celles de
    // l'argument : sans type, refusées à une place typée.
    // copie_profonde(trier(…)) les fait naître typées.
    let mut source = String::from("quet u <- [[3, 1], [2]]\n");
    source.push_str(&refus("quet a: liste[liste[entier]] <- trier([[2], [1]])"));
    source.push_str(&refus("quet b: liste[liste[entier]] <- trier(u)"));
    source.push_str(&refus("quet g: liste[liste[entier]] <- inverser([[2], [1]])"));
    source.push_str(
        "quet c: liste[liste[entier]] <- copie_profonde(trier([[2], [1]]))\nquet d: liste[liste[entier]] <- copie_profonde(trier(u))\n\
         d[1].ajouter(4)\ndist(c, d, u)\n");
    source.push_str(&refus("c[1].ajouter(\"x\")"));
    source.push_str(&refus("d[2].ajouter(\"x\")"));
    // Une matrice déjà typée : trier garde ses lignes typées (partagées).
    source.push_str("quet m: liste[liste[entier]] <- [[5], [4]]\nquet e: liste[liste[entier]] <- trier(m)\ne[1].ajouter(6)\ndist(e, m)\n");
    source.push_str(&refus("e[2].ajouter(\"x\")"));
    let refus_x = "refus : ajouter(): élément de liste[entier] — type 'entier' attendu, reçu 'texte' (valeur : x).\n";
    sortie(&source, &format!(
        "refus : Variable 'a' : élément 1 — type 'liste[entier]' attendu, reçu 'liste' (valeur : [1]).\n\
         refus : Variable 'b' : élément 1 — type 'liste[entier]' attendu, reçu 'liste' (valeur : [2]).\n\
         refus : Variable 'g' : élément 1 — type 'liste[entier]' attendu, reçu 'liste' (valeur : [1]).\n\
         [[1], [2]] [[2, 4], [3, 1]] [[3, 1], [2]]\n{refus_x}{refus_x}[[4, 6], [5]] [[5], [4, 6]]\n{refus_x}"));
}

#[test]
fn affectation_indexee_et_tranche() {
    // m[i] <- […] : la valeur est évaluée d'abord ; les listes qu'elle crée
    // prennent leur type une fois m et l'indice connus.
    let mut source = String::from(
        "quet c: liste[liste[liste[entier]]] <- [[[1]], [[2]]]\nquet u <- [1]\n\
         c[1] <- [[1, 2]]\nc[2] <- [[0] * 2] * 2\nc[2][1][1] <- 5\ndist c\n");
    source.push_str(&refus("c[1][1].ajouter(\"x\")"));
    source.push_str(&refus("c[1] <- [u, [1]]"));
    source.push_str("u.ajouter(\"u\")\ndist u\ndist c\n");
    // Une liste reçue par un paramètre « liste » garde son type.
    source.push_str(
        "quet m: liste[liste[entier]] <- [[0]]\nsavir g(x: liste):\n    x[1] <- [7]\n    x.ajouter([8])\n    x[1..1] <- [[6]]\n    \
         x.ajouter([8.5])\nci fine\n");
    source.push_str(&refus("g(m)"));
    source.push_str("dist m\n");
    source.push_str(&refus("m[1].ajouter(\"x\")"));
    source.push_str(&refus("m[2].ajouter(\"x\")"));
    // Une liste sans type, un dictionnaire : les listes créées restent sans type.
    source.push_str(
        "quet n <- [[1]]\nn[1] <- [2]\nn[1].ajouter(\"x\")\nn[1..1] <- [[3]]\nn[1].ajouter(\"y\")\n\
         quet d <- {\"a\": 1}\nd[\"a\"] <- [[4]]\nd[\"a\"][1].ajouter(\"z\")\ndist(n, d)\n");
    // Hors bornes : l'erreur d'indice d'abord, rien ne change.
    source.push_str(&refus("c[9] <- [[\"a\"]]"));
    let refus_x = "refus : ajouter(): élément de liste[entier] — type 'entier' attendu, reçu 'texte' (valeur : x).\n";
    let attendu = format!(
        "[[[1, 2]], [[5, 0], [5, 0]]]\n{refus_x}\
         refus : Index 1 : élément de liste[liste[liste[entier]]], élément 1 — type 'liste[entier]' attendu, reçu 'liste' (valeur : [1]).\n\
         [1, \"u\"]\n[[[1, 2]], [[5, 0], [5, 0]]]\n\
         refus : ajouter(): élément de liste[liste[entier]], élément 1 — type 'entier' attendu, reçu 'reel' (valeur : 8.5).\n\
         [[6], [8]]\n{refus_x}{refus_x}\
         [[3, \"y\"]] {{a: [[4, \"z\"]]}}\n\
         refus : Index 9 hors bornes (longueur 2).\n");
    sortie(&source, &attendu);
}

#[test]
fn cycles_egalite_et_operations() {
    let mut source = String::from("quet l: liste[liste[entier]] <- []\n");
    source.push_str(&refus("l.ajouter(l)"));
    source.push_str("quet u <- []\nu.ajouter(u)\ndist u\nquet m: liste[liste[entier]] <- [[1], [2]]\nquet v <- [m, 5]\ndist v\n");
    source.push_str("dist(m = [[1], [2]], [2] in m, [2.0] in m, \"{m}\")\n");
    source.push_str("quet r: liste[liste[reel]] <- [[1.5]]\n");
    source.push_str(&refus("dist m + r"));
    source.push_str("quet s <- m + [[3]]\ndist s\n");
    source.push_str(&refus("s[3].ajouter(\"x\")"));
    source.push_str(&refus("dist m + [[3.5]]"));
    source.push_str(&refus("dist [[\"a\"]] + m"));
    let attendu = "refus : ajouter(): élément de liste[liste[entier]] — type 'liste[entier]' attendu, reçu 'liste[liste[entier]]' (valeur : []).\n\
        [[...]]\n[[[1], [2]], 5]\nvrai vrai vrai [[1], [2]]\n\
        refus : Opération '+' invalide entre liste[liste[entier]] et liste[liste[reel]]\n[[1], [2], [3]]\n\
        refus : ajouter(): élément de liste[entier] — type 'entier' attendu, reçu 'texte' (valeur : x).\n\
        refus : Opération '+' : élément de liste[liste[entier]], élément 1 — type 'entier' attendu, reçu 'reel' (valeur : 3.5).\n\
        refus : Opération '+' : élément de liste[liste[entier]], élément 1 — type 'entier' attendu, reçu 'texte' (valeur : a).\n";
    sortie(&source, attendu);
}

#[test]
fn interruptions_pendant_la_construction() {
    // Erreur ou lever au milieu d'un littéral imbriqué, attrapés : aucune
    // liste marquée ne reste (contrôle des marques), la variable ne change pas.
    let mut source = String::from(
        "quet m: liste[liste[entier]] <- [[0]]\nsavir boum():\n    lever \"boum\"\nci fine\n");
    source.push_str(&refus("m <- [[1], [2, 1 // 0]]"));
    source.push_str(&refus("m <- [[1], [boum()]]"));
    source.push_str(&refus("m.ajouter([[1], boum()][1])"));
    source.push_str(&refus("m[1] <- [3, boum()]"));
    source.push_str("dist m\n");
    // Des fonctions appelées pendant la construction gardent leur argument.
    source.push_str(
        "quet garde <- []\nsavir garder(x):\n    garde.ajouter(x)\n    rendre x\nci fine\n\
         savir garder_t(x: liste[entier]) rend liste[entier]:\n    garde.ajouter(x)\n    rendre x\nci fine\n\
         quet h <- savir(x): garde.ajouter(x)\nquet k <- savir(x): x\n");
    source.push_str(&refus("m <- [garder([1]), [2]]"));
    source.push_str("m <- [garder_t([3]), [4]]\n");
    source.push_str(&refus("m <- [h([5])]"));
    source.push_str(&refus("m <- [k([6])]"));
    source.push_str("dist(m, garde)\n");
    source.push_str("garde[1].ajouter(\"sans type\")\n");
    source.push_str(&refus("garde[2].ajouter(\"x\")"));
    source.push_str("garde[3].ajouter(\"sans type\")\ndist garde\n");
    let attendu = "refus : Division entière par zéro.\nrefus : boum\nrefus : boum\nrefus : boum\n[[0]]\n\
        refus : Variable 'm' : élément 1 — type 'liste[entier]' attendu, reçu 'liste' (valeur : [1]).\n\
        refus : Variable 'm' : élément 1 — type 'liste[entier]' attendu, reçu 'noient' (valeur : nul).\n\
        refus : Variable 'm' : élément 1 — type 'liste[entier]' attendu, reçu 'liste' (valeur : [6]).\n\
        [[3], [4]] [[1], [3], [5]]\n\
        refus : ajouter(): élément de liste[entier] — type 'entier' attendu, reçu 'texte' (valeur : x).\n\
        [[1, \"sans type\"], [3], [5, \"sans type\"]]\n";
    sortie(&source, attendu);
}

#[test]
fn controle_des_marques_eprouve() {
    // Sans l'effacement des marques, le contrôle s'arrête (code 70) : une
    // liste créée pour une liste typée est arrivée dans une liste sans type.
    let source = "quet m: liste[liste[entier]] <- [[1]]\nquet u <- [[0]]\nu[1] <- [5]\ndist u\n";
    let (s, e, code) = lancer_avec(source, "oubli");
    assert_eq!(code, Some(70), "{s}\n{e}");
    assert!(e.contains("Contrôle des marques : une liste marquée est accessible par « u » (ligne 3)."), "{e}");
    let (s, e, code) = lancer_avec(source, "1");
    assert_eq!((s.as_str(), code), ("[[5]]\n", Some(0)), "{e}");
    // Programmes sans liste imbriquée : rien n'est marqué.
    let (s, _, code) = lancer_avec("quet u <- [[0]]\nu[1] <- [5]\nu.ajouter([6])\ndist u\n", "oubli");
    assert_eq!((s.as_str(), code), ("[[5], [6]]\n", Some(0)));
}

#[test]
fn programmes_sans_liste_typee_inchanges() {
    // Sans annotation liste[T], les listes imbriquées restent libres.
    sortie(
        "quet m <- [[1, 2], [3]]\nm[1].ajouter(\"x\")\nm.ajouter(5)\nm[2] <- [[1.5]]\nquet n <- [[0] * 2] * 2\nn[1][1] <- 1\ndist(m, n, type(m))\n",
        "[[1, 2, \"x\"], [[1.5]], 5] [[1, 0], [1, 0]] liste\n",
    );
}
