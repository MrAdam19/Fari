//! Niveau 4 : les listes de listes typées (`liste[liste[entier]]`,
//! `liste[liste[liste[texte]]]`…) — littéraux, lignes partagées, index à
//! plusieurs niveaux, `+`, `*`, tranches, `copier`, `copie_profonde`, `=` et
//! `in` entre profondeurs et types, mise en texte, méthodes, parcours,
//! paramètres, valeurs par défaut, résultats : comparées à l'interpréteur et
//! au socle, instrumentées (aucune fuite, même après une erreur) ; refus,
//! charge sous plafond.

use super::textes::{compiler_instrumente, textes_verifies};
use super::*;

/// Le programme des matrices (voir le module).
const MATRICES: &str = r#"quet m: liste[liste[entier]] <- [[1, 2], [3], []]
quet r: liste[liste[reel]] <- [[], [1.5, -0.0], [1e20]]
quet b: liste[liste[bool]] <- [[vrai], []]
quet t: liste[liste[texte]] <- [["a\"b", ""], ["été ☀"]]
quet c: liste[liste[liste[entier]]] <- [[[1], []], [], [[2, 3]]]
quet v: liste[liste[entier]] <- []
dist(m, r, b, t, c, v)
dist(m[1], m[-1], m[1][2], m[-3][-1], c[3][1][2], t[1][1], longueur(m), longueur(m[3]), len(c[1]))
dist(texte(m) + "|" + texte(c), "m = " + texte(t))
m[1][2] <- 20
m[3] <- [7, 8]
c[1][2].ajouter(9)
t[2][1] <- "x" * 3
dist(m, c, t)
savir somme(a: liste[liste[entier]]) rend entier:
    quet s: entier <- 0
    por cadhuna ligne in a:
        por cadhuna x in ligne:
            quet k: entier <- x
            s <- s + k
        ci fine
    ci fine
    rendre s
ci fine
savir identite(n: entier) rend liste[liste[entier]]:
    quet i: liste[liste[entier]] <- []
    quet k: entier <- 0
    in quant k < n:
        quet ligne: liste[entier] <- [0] * n
        ligne[k + 1] <- 1
        i.ajouter(ligne)
        k <- k + 1
    ci fine
    rendre i
ci fine
savir transposee(a: liste[liste[entier]]) rend liste[liste[entier]]:
    quet resultat: liste[liste[entier]] <- []
    quet j: entier <- 1
    in quant j <= longueur(a[1]):
        quet colonne: liste[entier] <- []
        por cadhuna ligne in a:
            colonne.ajouter(ligne[j])
        ci fine
        resultat.ajouter(colonne)
        j <- j + 1
    ci fine
    rendre resultat
ci fine
savir doubler(a: liste[liste[entier]]):
    por cadhuna ligne in a:
        quet k: entier <- 1
        in quant k <= longueur(ligne):
            quet x: entier <- ligne[k]
            ligne[k] <- x * 2
            k <- k + 1
        ci fine
    ci fine
ci fine
savir defaut(p: liste[liste[texte]] <- [["d"]]) rend liste[liste[texte]]:
    p[1].ajouter("e")
    p.ajouter([])
    rendre p
ci fine
dist(somme(m), identite(3), transposee([[1, 2, 3], [4, 5, 6]]))
quet id: liste[liste[entier]] <- identite(2)
doubler(id)
dist(id, defaut(), defaut(), defaut([["z"]]))
# Partage des lignes.
quet p: liste[liste[entier]] <- [[0] * 2] * 2
p[1][1] <- 5
quet q <- p + [[1]]
quet s <- p[1..1]
quet k <- p.copier()
q[1].ajouter(6)
dist(p, q, s, k)
quet ligne: liste[entier] <- [4]
quet w: liste[liste[entier]] <- [ligne, ligne, [4]]
ligne.ajouter(5)
w.ajouter(ligne)
dist(w, w[1] = w[3], w = [[4, 5], [4, 5], [4], [4, 5]])
# Copies profondes : chaque ligne copiée, même partagée.
quet cp: liste[liste[entier]] <- copie_profonde(p)
cp[1][1] <- 7
quet cc <- copie_profonde(c)
cc[1][1].ajouter(10)
dist(p, cp, c, cc, copie_profonde(t) = t)
quet conv: liste[liste[entier]] <- copie_profonde([[2], [1]][1..2])
conv[1].ajouter(3)
dist(conv)
# Égalité et appartenance, profondeurs et types mêlés.
quet entiers: liste[liste[entier]] <- [[1], [2, 3]]
quet reels: liste[liste[reel]] <- [[1.0], [2.0, 3.0]]
dist(entiers = reels, entiers != reels, entiers = [[1]], [[]] = [[]], c = [[]], entiers = [1], [] = v)
dist([2, 3] in entiers, [2.0, 3.0] in entiers, [2] in entiers, 2 in entiers, [] in entiers, [[1], []] in c, [1] non in entiers)
dist(t = [["a\"b", ""], ["xxx"]], b = [[vrai], []], b = [[1], []])
# Méthodes.
quet n: liste[liste[texte]] <- [["a" * 2], ["b"], ["c"]]
quet x <- n.pop(1)
quet y <- n.pop()
n.inserer(1, ["i"])
n.inserer(9, [])
quet garde <- n[2]
dist(x, y, n, longueur(n))
n.vider()
dist(n, garde)
# Parcours d'une matrice changée pendant le parcours (une copie est parcourue).
quet z: liste[liste[entier]] <- [[1], [2]]
por cadhuna l in z:
    l.ajouter(0)
    z.ajouter([9])
    dist(l, longueur(z))
ci fine
dist(z)
# Branches, `+` d'une matrice et de lignes neuves.
quet oui: bool <- vrai
quet tern: liste[liste[entier]] <- [[1]] si oui autrement []
quet tern2: liste[liste[entier]] <- [[1]] si non oui autrement []
dist(tern, tern2, m + [[10]], [[0]] + m, [[5]] * 2 + m[1..1])
"#;

#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_listes_imbriquees() {
    if !niveau_4() {
        return;
    }
    let r = textes_verifies("listes_imbriquees", MATRICES);
    assert_eq!(r.code, Some(0), "{}", r.erreurs);
    let lignes: Vec<&str> = r.sortie.lines().collect();
    assert_eq!(lignes, [
        "[[1, 2], [3], []] [[], [1.5, -0.0], [100000000000000000000.0]] [[vrai], []] [[\"a\\\"b\", \"\"], [\"été ☀\"]] [[[1], []], [], [[2, 3]]] []",
        "[1, 2] [] 2 2 3 a\"b 3 0 2",
        "[[1, 2], [3], []]|[[[1], []], [], [[2, 3]]] m = [[\"a\\\"b\", \"\"], [\"été ☀\"]]",
        "[[1, 20], [3], [7, 8]] [[[1], [9]], [], [[2, 3]]] [[\"a\\\"b\", \"\"], [\"xxx\"]]",
        "39 [[1, 0, 0], [0, 1, 0], [0, 0, 1]] [[1, 4], [2, 5], [3, 6]]",
        "[[2, 0], [0, 2]] [[\"d\", \"e\"], []] [[\"d\", \"e\"], []] [[\"z\", \"e\"], []]",
        "[[5, 0, 6], [5, 0, 6]] [[5, 0, 6], [5, 0, 6], [1]] [[5, 0, 6]] [[5, 0, 6], [5, 0, 6]]",
        "[[4, 5], [4, 5], [4], [4, 5]] faux vrai",
        "[[5, 0, 6], [5, 0, 6]] [[7, 0, 6], [5, 0, 6]] [[[1], [9]], [], [[2, 3]]] [[[1, 10], [9]], [], [[2, 3]]] vrai",
        "[[2, 3], [1]]",
        "vrai faux faux vrai faux faux vrai",
        "vrai vrai faux faux faux faux faux",
        "vrai vrai vrai",
        "[\"aa\"] [\"c\"] [[\"i\"], [\"b\"], []] 3",
        "[] [\"b\"]",
        "[1, 0] 3",
        "[2, 0] 4",
        "[[1, 0], [2, 0], [9], [9]]",
        "[[1]] [] [[1, 20], [3], [7, 8], [10]] [[0], [1, 20], [3], [7, 8]] [[5], [5], [1, 20]]",
    ]);
}

/// Cas limites : une ligne remise à sa place, copiée dans la même matrice,
/// retirée ; une ligne rendue par une fonction (partagée) ; cinq niveaux ;
/// une matrice du niveau principal changée par une fonction ; une valeur
/// par défaut changée (neuve à chaque appel) ; `cessar` et `rendre` au
/// milieu d'un parcours ; `[[]]` devant une matrice de textes ; `=` et `in`
/// entre profondeurs ; matrices sans type employées sur-le-champ ;
/// `copie_profonde` d'une liste simple.
const LIMITES: &str = r#"quet m: liste[liste[texte]] <- [["a" * 2], ["b" * 2]]
m[1] <- m[1]
m[2] <- m[1]
m[1].ajouter("c")
dist m
m.ajouter(m[2])
m.pop()
m.pop(1)
dist m
quet i: entier <- 1
m[i] <- m[i] + ["d"]
dist m
savir premiere(a: liste[liste[entier]]) rend liste[entier]:
    rendre a[1]
ci fine
quet e: liste[liste[entier]] <- [[1]]
quet r <- premiere(e)
r.ajouter(2)
dist(e, premiere([[3]]))
quet p: liste[liste[liste[liste[liste[texte]]]]] <- [[[[["x" * 2]]], [[[]]]]]
p[1][2][1][1].ajouter("y")
quet c <- copie_profonde(p)
c[1][1][1][1][1] <- "z"
dist(p, c, p = c, [[[["xx"]]]] in p, texte(p[1][1]))
quet g: liste[liste[texte]] <- [["a"]]
savir f(x: texte) rend entier:
    g.ajouter([x * 2])
    g[1] <- g[-1]
    rendre longueur(g)
ci fine
dist(f("b"), f("c"), g)
savir d(q: liste[liste[texte]] <- [["d" * 2], []]):
    q[2].ajouter("e")
    dist q
ci fine
d()
d()
d([["z"]] * 2)
quet s: liste[liste[entier]] <- [[1], [2], [3]]
por cadhuna l in s:
    si l[1] = 2:
        cessar
    ci fine
    dist l
ci fine
savir longue(a: liste[liste[entier]]) rend liste[entier]:
    por cadhuna l in a:
        si longueur(l) > 1:
            rendre l
        ci fine
    ci fine
    rendre []
ci fine
dist(longue([[1], [2, 3]]), longue(s))
quet t: liste[liste[texte]] <- [["a"]]
dist(t + [[]], [[]] + t, t + [[], ["b"]])
quet u <- [[]] + t
u[1].ajouter("z")
dist(u, t)
quet e2: liste[liste[liste[entier]]] <- [[]]
quet v: liste[liste[entier]] <- [[1], []]
dist(e2 = [[]], [[1]] in v, [[]] in v, [] in v, v[2] in v, v[1] = [1], v = [[1], []], e2 != [[]])
dist([[1], []], [[]], [[[1]]], [["a"], ["b", "c"]], texte([[1.5]]) + "!")
quet l1: liste[texte] <- ["a" * 2]
quet l2 <- copie_profonde(l1)
l2.ajouter("b")
dist(l1, l2, copie_profonde([1, 2]), copie_profonde([]))
"#;

#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_listes_imbriquees_limites() {
    if !niveau_4() {
        return;
    }
    let r = textes_verifies("listes_imbriquees_limites", LIMITES);
    assert_eq!(r.code, Some(0), "{}", r.erreurs);
    let lignes: Vec<&str> = r.sortie.lines().collect();
    assert_eq!(lignes, [
        "[[\"aa\", \"c\"], [\"aa\", \"c\"]]",
        "[[\"aa\", \"c\"]]",
        "[[\"aa\", \"c\", \"d\"]]",
        "[[1, 2]] [3]",
        "[[[[[\"xx\"]]], [[[\"y\"]]]]] [[[[[\"z\"]]], [[[\"y\"]]]]] faux faux [[[\"xx\"]]]",
        "2 3 [[\"cc\"], [\"bb\"], [\"cc\"]]",
        "[[\"dd\"], [\"e\"]]",
        "[[\"dd\"], [\"e\"]]",
        "[[\"z\", \"e\"], [\"z\", \"e\"]]",
        "[1]",
        "[2, 3] []",
        "[[\"a\"], []] [[], [\"a\"]] [[\"a\"], [], [\"b\"]]",
        "[[\"z\"], [\"a\"]] [[\"a\"]]",
        "vrai faux faux vrai vrai vrai vrai faux",
        "[[1], []] [[]] [[[1]]] [[\"a\"], [\"b\", \"c\"]] [[1.5]]!",
        "[\"aa\"] [\"aa\", \"b\"] [1, 2] []",
    ]);
}

/// Des matrices à travers un module (`querre`) : une matrice du module lue
/// et changée par le programme, une fonction du module qui change et rend
/// la matrice qu'on lui donne, une ligne du module partagée. Comparé à
/// l'interpréteur, puis instrumenté.
#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_listes_imbriquees_module() {
    if !niveau_4() {
        return;
    }
    let d = dossier("n4_listes_imbriquees_module");
    std::fs::write(d.join("mat.fari"), "quet lignes: liste[liste[texte]] <- [[\"a\" * 2], []]\n\
        savir ajoute(m: liste[liste[texte]], x: texte) rend liste[liste[texte]]:\n    m[1].ajouter(x)\n    m.ajouter([x])\n    rendre m\nci fine\n\
        savir toutes() rend liste[liste[texte]]:\n    rendre lignes\nci fine\n").unwrap();
    std::fs::write(d.join("prog.fari"), "querre \"mat\"\nquet m: liste[liste[texte]] <- ajoute([[\"z\"]], \"y\")\n\
        dist(m, toutes())\nlignes[2].ajouter(\"b\")\nquet r <- lignes[1]\nr.ajouter(\"c\")\nlignes.ajouter(r)\n\
        dist(lignes, toutes(), ajoute(toutes(), \"w\"))\n").unwrap();
    compiler_n4(&d);
    let interprete = executer(Command::new(FARI).arg("prog.fari").current_dir(&d));
    // `dist` calcule toutes ses valeurs avant d'écrire : `ajoute` change
    // aussi les deux premières (la même matrice).
    let apres = "[[\"aa\", \"c\", \"w\"], [\"b\"], [\"aa\", \"c\", \"w\"], [\"w\"]]";
    assert_eq!(interprete.sortie, format!("[[\"z\", \"y\"], [\"y\"]] [[\"aa\"], []]\n{apres} {apres} {apres}\n"));
    compiler_instrumente(&d, "1", "prog_i");
    if lancable() {
        assert_eq!(executer(natif(d.join(exe("prog"))).current_dir(&d)), interprete);
        assert_eq!(executer(natif(d.join(exe("prog_i"))).current_dir(&d)), interprete);
    }
}

/// Le mode instrumenté voit une fuite ou une double libération dans le code
/// des matrices (blocs des lignes, copies profondes, mises en texte).
#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_listes_imbriquees_instrumente() {
    if !niveau_4() {
        return;
    }
    for (valeur, code, fin) in [
        ("fuite", 98, " octet(s).\n"),
        ("double", 99, "fari (instrumenté) : double libération d'un bloc.\n"),
    ] {
        let d = dossier(&format!("n4i_listes_imbriquees_{valeur}"));
        std::fs::write(d.join("prog.fari"), MATRICES).unwrap();
        compiler_instrumente(&d, valeur, "prog");
        if !lancable() {
            continue;
        }
        let x = executer(natif(d.join(exe("prog"))).current_dir(&d));
        assert_eq!(x.code, Some(code), "[{valeur}] {}", x.erreurs);
        assert!(x.erreurs.ends_with(fin), "[{valeur}] {}", x.erreurs);
    }
}

/// Les erreurs, pendant que des matrices (de textes neufs) sont vivantes :
/// variables, opérandes, locales d'une fonction traversée, ligne parcourue.
/// Mêmes messages que l'interpréteur ; instrumenté, aucune fuite.
#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_listes_imbriquees_erreurs() {
    if !niveau_4() {
        return;
    }
    let debut = "savir lire(m: liste[liste[texte]], i: entier, j: entier) rend texte:\n\
        \x20   quet loc: liste[liste[texte]] <- m + [[\"z\" * 2]]\n    rendre loc[i][j]\nci fine\n\
        quet m: liste[liste[texte]] <- [[\"a\" * 3, \"b\"], [], [\"c\" * 2]]\n\
        quet p: liste[liste[liste[entier]]] <- [[[1]], [[2, 3], []]]\n";
    for (nom, suite, sortie, message) in [
        ("lire", "dist(lire(m, 1, 2))\ndist(lire(m, 2, 1))\n", "b\n", "Ligne 3 — Index 1 hors bornes."),
        ("ligne", "dist(m[4][1])\n", "", "Ligne 7 — Index 4 hors bornes."),
        ("colonne", "dist(m[1][3])\n", "", "Ligne 7 — Index 3 hors bornes."),
        ("profond", "dist(p[2][1][3])\n", "", "Ligne 7 — Index 3 hors bornes."),
        ("ecrire", "m[2] <- [\"d\" * 2]\nm[5] <- []\n", "", "Ligne 8 — Index 5 hors bornes (longueur 3)."),
        ("ecrire_case", "m[1][9] <- \"x\"\n", "", "Ligne 7 — Index 9 hors bornes (longueur 2)."),
        ("pop_ligne", "quet r <- m[2]\ndist(r.pop())\n", "", "Ligne 8 — pop(): liste vide."),
        ("pop_matrice", "dist(m.pop(7))\n", "", "Ligne 7 — pop(): indice 7 hors limites (liste de 3 élément(s))."),
        ("plus", "quet e: liste[liste[entier]] <- [[1]]\nquet r: liste[liste[reel]] <- [[1.0]]\ndist(m + m, e + r)\n", "",
            "Ligne 9 — Opération '+' invalide entre liste[liste[entier]] et liste[liste[reel]]"),
        ("plus_profondeur", "quet e: liste[liste[entier]] <- [[1]]\nquet l: liste[entier] <- [1]\ndist(e + l)\n", "",
            "Ligne 9 — Opération '+' invalide entre liste[liste[entier]] et liste[entier]"),
        ("pas_nul", "quet z: entier <- 0\ndist(m[.. pas z])\n", "", "Ligne 8 — Tranche: le pas ne peut pas être zéro."),
        ("parcours", "por cadhuna ligne in m:\n    quet k: entier <- longueur(ligne)\n    dist(ligne, lire(m, k, 1))\nci fine\n", "",
            "Ligne 3 — Index 1 hors bornes."),
        ("texte", "dist(texte(m) + m[9][1])\n", "", "Ligne 7 — Index 9 hors bornes."),
        ("copie", "quet c <- copie_profonde(m)\ndist(c[3][1], c[5])\n", "", "Ligne 8 — Index 5 hors bornes."),
        ("inserer", "m.inserer(1, [texte(p)])\ndist(m, p[0])\n", "", "Ligne 8 — Index 0 hors bornes."),
    ] {
        let r = textes_verifies(&format!("listes_imbriquees_erreur_{nom}"), &format!("{debut}{suite}"));
        assert_eq!((r.sortie.as_str(), r.code), (sortie, Some(1)), "[{nom}] {}", r.erreurs);
        assert_eq!(r.erreurs, format!("✦ Sagrament rompu — [prog.fari] {message}\n"), "[{nom}]");
    }
}

/// Refus du niveau 4 (le mode automatique prend alors le socle, qui fait
/// comme l'interpréteur) : une liste de listes neuve dont les lignes ne le
/// sont pas, une ligne d'une liste sans type à une place typée, une liste
/// de listes sans type rangée ou parcourue, une liste qui mêle des lignes
/// de types différents.
#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_listes_imbriquees_refus() {
    if !niveau_4() {
        return;
    }
    let m = "quet m: liste[liste[entier]] <- [[1], [2]]\n";
    let cas: [(&str, String, &str); 9] = [
        ("tranche", "quet t: liste[liste[entier]] <- [[1], [2]][1..2]\ndist t\n".into(),
            "Ligne 1 — une liste de listes neuve dont les lignes ne le sont pas (tranche, « copier() » ou « trier » d'une liste sans type) \
             là où « liste[liste[entier]] » est attendue"),
        ("copier", "quet t: liste[liste[entier]] <- [[1], [2]].copier()\ndist t\n".into(),
            "Ligne 1 — une liste de listes neuve dont les lignes ne le sont pas"),
        ("ligne", "quet r: liste[entier] <- [[1], [2]][1]\ndist r\n".into(),
            "Ligne 1 — une liste sans type d'éléments là où « liste[entier] » est attendue"),
        ("plus_tranche", format!("{m}dist(m + [[10], [3]][1..1])\n"),
            "Ligne 2 — une liste de listes neuve dont les lignes ne le sont pas"),
        ("ajouter_ligne", format!("{m}m.ajouter([[5], [6]][1])\n"),
            "Ligne 2 — « ajouter » d'une liste sans type d'éléments dans une « liste[liste[entier]] » (l'interpréteur la refuse)"),
        ("rangee", "quet u <- [[1], [2]]\ndist u\n".into(), "Ligne 1 — « u » reçoit une liste sans type d'éléments"),
        ("parcours", "por cadhuna r in [[1], [2]]:\n    dist r\nci fine\n".into(), "Ligne 1 — « r » reçoit une liste sans type d'éléments"),
        ("melee", "dist([[1], [1.5]])\n".into(), "Ligne 1 — une liste qui mêle des « liste[entier] » et des « liste[reel] »"),
        ("element_reel", format!("{m}m[1] <- [7, 8.5]\n"), "Ligne 2 — une liste qui mêle des « entier » et des « reel »"),
    ];
    for (nom, source, attendu) in &cas {
        let c = ir_autonome(&format!("refus_listes_imbriquees_{nom}"), source);
        let e = texte(&c.stderr);
        assert_eq!(c.status.code(), Some(1), "[{nom}] devait être refusé : {e}");
        assert!(e.starts_with("✦ Compilation impossible sans runtime — [prog.fari] "), "[{nom}] {e}");
        assert!(e.contains(attendu), "[{nom}] attendu « {attendu} », reçu :\n{e}");
    }
    // Le mode automatique prend le socle : mêmes résultats et mêmes erreurs
    // que l'interpréteur.
    for (nom, source, _) in &cas {
        let r = deux_fois(&format!("socle_listes_imbriquees_{nom}"), source);
        assert!(r.code == Some(0) || r.code == Some(1), "[{nom}] {r:?}");
    }
}

/// Charge : une matrice de 300 × 300 entiers construite ligne à ligne, le
/// produit de son coin 40 × 40 par l'identité, puis 50 000 petites matrices
/// (entiers et textes, lignes partagées) créées, copiées en profondeur et
/// lâchées — plus de 64 Mo en tout —, dans une mémoire bornée (sous Linux,
/// 64 Mo d'espace d'adresses ; sur le vrai Windows, la CI les lance dans un
/// « job » limité). Puis le même programme instrumenté, plus court.
#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_listes_imbriquees_charge() {
    if !niveau_4() {
        return;
    }
    let (n, q, petites) = (300, 40, 50_000);
    let r = sans_runtime("listes_imbriquees_charge", &charge(n, q, petites));
    assert_eq!(r.code, Some(0), "{}", r.erreurs);
    let somme = |n: i64| -> i64 { (0..n).map(|i| (0..n).map(|j| (i * j) % 7).sum::<i64>()).sum() };
    let total: i64 = (0..petites).map(|i| 2 * i.to_string().len() as i64 + 200).sum();
    assert_eq!(r.sortie, format!("{q} {} {} vrai {} {total}\n", somme(q), somme(q), somme(n)));
    let d = dossier("n4_charge_listes_imbriquees");
    std::fs::write(d.join("prog.fari"), charge(n, q, petites)).unwrap();
    compiler_n4(&d);
    if windows() {
        exporter("n4_charge_listes_imbriquees", &d, "charge", &r);
        let s = compiler_avec(&d, &["--socle"], "prog_socle");
        assert!(s.status.success(), "{}", texte(&s.stderr));
        exporter_exe("socle_charge_listes_imbriquees", &d, "prog_socle", "charge", &r);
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
    textes_verifies("listes_imbriquees_charge_instrumente", &charge(30, 10, 2_000));
}

/// Le programme de charge : la matrice `n` × `n`, le produit de son coin
/// `q` × `q`, puis `petites` matrices.
fn charge(n: i64, q: i64, petites: i64) -> String {
    format!(
        "savir produit(a: liste[liste[entier]], b: liste[liste[entier]]) rend liste[liste[entier]]:\n\
         \x20   quet c: liste[liste[entier]] <- []\n    quet n: entier <- longueur(a)\n    quet i: entier <- 1\n\
         \x20   in quant i <= n:\n        quet ligne: liste[entier] <- [0] * n\n        quet j: entier <- 1\n\
         \x20       in quant j <= n:\n            quet s: entier <- 0\n            quet k: entier <- 1\n\
         \x20           in quant k <= n:\n                quet x: entier <- a[i][k]\n                quet y: entier <- b[k][j]\n\
         \x20               s <- s + x * y\n                k <- k + 1\n            ci fine\n\
         \x20           ligne[j] <- s\n            j <- j + 1\n        ci fine\n        c.ajouter(ligne)\n        i <- i + 1\n\
         \x20   ci fine\n    rendre c\nci fine\n\
         savir somme(a: liste[liste[entier]]) rend entier:\n    quet s: entier <- 0\n\
         \x20   por cadhuna ligne in a:\n        por cadhuna x in ligne:\n            quet k: entier <- x\n            s <- s + k\n\
         \x20       ci fine\n    ci fine\n    rendre s\nci fine\n\
         quet n: entier <- {n}\nquet q: entier <- {q}\nquet m: liste[liste[entier]] <- []\nquet i: entier <- 0\n\
         in quant i < n:\n    quet ligne: liste[entier] <- []\n    quet j: entier <- 0\n\
         \x20   in quant j < n:\n        ligne.ajouter((i * j) % 7)\n        j <- j + 1\n    ci fine\n    m.ajouter(ligne)\n\
         \x20   i <- i + 1\nci fine\n\
         quet coin: liste[liste[entier]] <- []\nquet id: liste[liste[entier]] <- []\ni <- 0\n\
         in quant i < q:\n    coin.ajouter(m[i + 1][1..q])\n    quet un: liste[entier] <- [0] * q\n    un[i + 1] <- 1\n\
         \x20   id.ajouter(un)\n    i <- i + 1\nci fine\n\
         quet p: liste[liste[entier]] <- produit(coin, id)\n\
         quet total: entier <- 0\ni <- 0\n\
         in quant i < {petites}:\n    quet a: liste[liste[texte]] <- [[texte(i)], [\"x\"]]\n\
         \x20   quet b <- copie_profonde(a)\n    b[1].ajouter(texte(i))\n    quet c: liste[liste[entier]] <- [[i, i], []] * 100\n\
         \x20   c[2].ajouter(i)\n    quet t: texte <- b[1][1] + b[1][2]\n    quet l: entier <- longueur(t)\n\
         \x20   quet l1: entier <- longueur(b[2][1])\n    quet l2: entier <- longueur(c)\n    quet l3: entier <- longueur(b[1])\n\
         \x20   quet l4: entier <- longueur(c[3])\n    quet l5: entier <- longueur(c[4])\n\
         \x20   total <- total + l + l1 + l2 - 2 + l3 - 2 + l4 - 1 + l5 - 1\n\
         \x20   i <- i + 1\nci fine\n\
         dist(longueur(p), somme(coin), somme(p), p = coin, somme(m), total)\n")
}
