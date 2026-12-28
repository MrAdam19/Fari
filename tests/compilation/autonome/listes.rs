//! Niveau 4 : les listes typées sans runtime (`liste[entier]`,
//! `liste[reel]`, `liste[bool]`, `liste[texte]`) — littéraux, index,
//! tranches, `+`, `*`, `=`, `in`, `ajouter`, `inserer`, `pop`, `vider`,
//! `copier`, parcours, paramètres, résultats, valeurs par défaut, copies du
//! niveau principal : comparées à l'interpréteur et au socle, instrumentées
//! (fuites, doubles libérations) ; règles de partage, liste changée pendant
//! son parcours, erreurs, refus, mémoire épuisée et charge.

use super::textes::textes_verifies;
use super::*;

/// Chaque opération sur les quatre types d'éléments : littéraux (vide
/// compris), index négatifs, écriture, longueur, mise en texte (`texte`,
/// `+` avec un texte, `dist`), tranches avec pas, `+`, `*` (0 et négatif),
/// `=` et `!=` (entiers et réels, booléens et entiers, listes vides), `in`
/// (types mêlés, liste cherchée dans un texte), méthodes, copie, parcours,
/// listes sans type employées sur-le-champ.
const OPERATIONS: &str = r#"quet l: liste[entier] <- [1, 2, 3]
quet r: liste[reel] <- [1.5, -0.0, 2.0, 1e20, 0.1]
quet b: liste[bool] <- [vrai, faux]
quet t: liste[texte] <- ["a\"b", "", "été ☀"]
quet v: liste[entier] <- []
dist(l, r, b, t, v)
dist(l[1], l[-1], r[2], b[2], t[3], t[-3])
dist(longueur(l), len(v), longueur(t))
l[2] <- 20
t[1] <- "x"
r[-1] <- 3.25
b[1] <- faux
dist(l, t, r, b)
dist(texte(l), str(t), "<" + texte(b) + ">")
dist("l = " + l, t + "!", l[1..2], l[..], l[2..], l[..2], l[1..3 pas 2], l[3..1 pas -1], l[.. pas 2])
dist(l + [4, 5], [0] + l, l + l, l * 2, l * 0, l * -3, v + v, [] + l, l + [])
dist(l = [1, 20, 3], l != [1, 20, 3], l = [1.0, 20.0, 3.0], [vrai] = [1], [] = [], l = l, l = 3, t = ["x", "", "été ☀"])
dist(2 in l, 20 in l, 20.0 in l, "a" in l, vrai in [1], 1.5 in r, "x" in t, "y" non in t, l in "a[1, 20, 3]b")
l.ajouter(4)
l.inserer(1, 0)
l.inserer(-5, -1)
l.inserer(100, 99)
dist(l)
dist(l.pop(), l.pop(1), l.pop(2), l)
quet c: liste[entier] <- l.copier()
c.ajouter(7)
dist(l, c)
c.vider()
dist(c, longueur(c))
quet k: entier <- l[1]
dist(k + 1)
por cadhuna x in t:
    dist("<" + x + ">")
ci fine
por cadhuna x in l:
    dist(x)
ci fine
dist([1, 2], [1.5], [vrai], ["z"], [])
"#;

#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_listes() {
    if !niveau_4() {
        return;
    }
    let r = textes_verifies("listes", OPERATIONS);
    assert_eq!(r.code, Some(0), "{}", r.erreurs);
    let lignes: Vec<&str> = r.sortie.lines().collect();
    assert_eq!(lignes, [
        "[1, 2, 3] [1.5, -0.0, 2.0, 100000000000000000000.0, 0.1] [vrai, faux] [\"a\\\"b\", \"\", \"été ☀\"] []",
        "1 3 -0.0 faux été ☀ a\"b",
        "3 0 3",
        "[1, 20, 3] [\"x\", \"\", \"été ☀\"] [1.5, -0.0, 2.0, 100000000000000000000.0, 3.25] [faux, faux]",
        "[1, 20, 3] [\"x\", \"\", \"été ☀\"] <[faux, faux]>",
        "l = [1, 20, 3] [\"x\", \"\", \"été ☀\"]! [1, 20] [1, 20, 3] [20, 3] [1, 20] [1, 3] [] [1, 3]",
        "[1, 20, 3, 4, 5] [0, 1, 20, 3] [1, 20, 3, 1, 20, 3] [1, 20, 3, 1, 20, 3] [] [] [] [1, 20, 3] [1, 20, 3]",
        "vrai faux vrai vrai vrai vrai faux vrai",
        "faux vrai vrai faux vrai vrai vrai vrai vrai",
        "[-1, 0, 1, 20, 3, 4, 99]",
        "99 -1 1 [0, 20, 3, 4]",
        "[0, 20, 3, 4] [0, 20, 3, 4, 7]",
        "[] 0",
        "1",
        "<x>", "<>", "<été ☀>",
        "0", "20", "3", "4",
        "[1, 2] [1.5] [vrai] [\"z\"] []",
    ]);
}

/// Cas limites : une liste écrite après l'évaluation de toutes les valeurs
/// de `dist` ; `t[i][j] <- …` dans une liste de textes ; textes et réels
/// particuliers ; ternaires et valeurs par défaut à un endroit annoté ;
/// fonctions qui rendent une liste ; listes vides de tous types ; booléens
/// cherchés parmi des entiers ; liste qui grandit par les deux bouts.
const LIMITES: &str = r#"quet l: liste[entier] <- [1, 2, 3]
dist(l, l.pop(), l)
quet t: liste[texte] <- ["abc", "a\nb", "c\\d", "\t", "😀"]
t[1][2] <- "X"
dist(t)
dist(t[2], longueur(t[5]))
quet grand: reel <- 1e308
quet r: liste[reel] <- [1e16, 1.5e-7, 123456789012345678.0, grand * 10.0, -grand * 10.0, 0.0 / 1.0, 1.0 / 3.0, -2.5]
dist(r)
quet m: liste[entier] <- l si longueur(l) > 5 autrement [7, 8]
quet m2: liste[entier] <- [] si vrai autrement l
dist(m, m2)
savir somme(p: liste[entier] <- [10, 20]) rend entier:
    quet s: entier <- 0
    por cadhuna x in p:
        quet y: entier <- x
        s <- s + y
    ci fine
    rendre s
ci fine
dist(somme(), somme([1, 2, 3]), somme([]), somme(l))
savir premiers(n: entier) rend liste[entier]:
    quet p: liste[entier] <- []
    quet k: entier <- 2
    in quant longueur(p) < n:
        quet premier: bool <- vrai
        por cadhuna d in p:
            quet q: entier <- d
            si k % q = 0:
                premier <- faux
                cessar
            ci fine
        ci fine
        si premier:
            p.ajouter(k)
        ci fine
        k <- k + 1
    ci fine
    rendre p
ci fine
dist(premiers(10))
quet vide: liste[texte] <- []
dist(vide, vide + ["a"], vide * 3, vide = [], [] = vide, "" in vide, vide = l, [] + [], [] = [1])
quet bb: liste[bool] <- [vrai] * 3
dist(bb, vrai in bb, faux in bb, 1 in bb, 0 in bb, 1.0 in bb)
dist([1, 2] + l, [1.5] + r)
quet cpt: entier <- 0
por cadhuna c in ["x", "y"] + t[..2]:
    cpt <- cpt + 1
ci fine
dist(cpt)
quet ll: liste[entier] <- []
quet i: entier <- 0
in quant i < 1000:
    ll.ajouter(i)
    ll.inserer(1, i)
    i <- i + 1
ci fine
dist(longueur(ll), ll[1], ll[1000], ll[-1], ll[2000])
ll.vider()
ll.ajouter(5)
dist(ll)
"#;

#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_listes_limites() {
    if !niveau_4() {
        return;
    }
    let r = textes_verifies("listes_limites", LIMITES);
    assert_eq!(r.code, Some(0), "{}", r.erreurs);
    let lignes: Vec<&str> = r.sortie.lines().collect();
    assert_eq!(lignes, [
        "[1, 2] 3 [1, 2]",
        "[\"aXc\", \"a", "b\", \"c\\d\", \"\t\", \"😀\"]",
        "a", "b 1",
        "[10000000000000000.0, 0.00000015, 123456789012345680.0, ∞, -∞, 0.0, 0.3333333333, -2.5]",
        "[7, 8] []",
        "30 6 0 3",
        "[2, 3, 5, 7, 11, 13, 17, 19, 23, 29]",
        "[] [\"a\"] [] vrai vrai faux faux [] faux",
        "[vrai, vrai, vrai] vrai faux vrai faux faux",
        "[1, 2, 1, 2] [1.5, 10000000000000000.0, 0.00000015, 123456789012345680.0, ∞, -∞, 0.0, 0.3333333333, -2.5]",
        "4",
        "2000 999 0 999 999",
        "[5]",
    ]);
}

/// Les cinq règles de partage, comme l'interpréteur :
/// 1. `m <- l` et le passage en argument partagent la liste ; `p <- …` dans
///    une fonction ne change que `p` ;
/// 2. une fonction voit la liste du niveau principal telle qu'elle était à
///    sa définition : `g <- …` ensuite ne lui est pas visible, et elle
///    change toujours l'ancienne liste ;
/// 3. réaffectée dans une fonction (`g <- g.copier()`), la variable du
///    niveau principal ne change pas (`g <- [7]` y est refusé : voir
///    [`autonome_listes_refus`]) ;
/// 4. `+`, tranches, `copier()` et `*` font des listes neuves ;
/// 5. le parcours prend les éléments au départ ; l'égalité compare les
///    valeurs (`[1, 2] = [1.0, 2.0]`).
const PARTAGE: &str = r#"quet l: liste[entier] <- [1, 2]
quet m <- l
m.ajouter(3)
dist(l, m, l = m)
savir ajoute(p: liste[entier], x: entier):
    p.ajouter(x)
    p <- [0]
    p.ajouter(x)
    dist("dans ajoute", p)
ci fine
ajoute(l, 9)
dist(l, m)
quet g: liste[texte] <- ["a"]
savir voit():
    dist("voit", g)
    g.ajouter("b")
    g <- g.copier()
    g.ajouter("c")
    dist("voit après", g)
ci fine
voit()
dist(g)
quet ancienne <- g
g <- ["z"]
voit()
dist(g, ancienne)
quet a: liste[texte] <- ["x", "y"]
quet c <- a + ["w"]
quet d: liste[texte] <- a[..]
quet e: liste[texte] <- a.copier()
quet f: liste[texte] <- a * 2
quet h: liste[texte] <- a[2..1 pas -1]
a[1] <- "z"
a.ajouter("q")
dist(a, c, d, e, f, h)
quet n: liste[entier] <- [1, 2, 3]
por cadhuna x in n:
    quet y: entier <- x
    n.ajouter(y * 10)
    n[1] <- 100
    dist(x, n)
ci fine
dist(n, [1, 2] = [1.0, 2.0], [1] = [vrai], [0] = [faux], [1.5] = [1], n = n, [] = a[3..2], [vrai] = [1.0])
savir double(p: liste[reel]) rend liste[reel]:
    quet q: liste[reel] <- []
    por cadhuna x in p:
        q.ajouter(x * 2.0)
    ci fine
    rendre q
ci fine
quet r: liste[reel] <- [1.5, 2.5]
quet r2 <- double(r)
dist(double(r), double([]), r2 = r, r2 = double(r))
"#;

#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_listes_partage() {
    if !niveau_4() {
        return;
    }
    let r = textes_verifies("listes_partage", PARTAGE);
    assert_eq!(r.code, Some(0), "{}", r.erreurs);
    let lignes: Vec<&str> = r.sortie.lines().collect();
    assert_eq!(lignes, [
        "[1, 2, 3] [1, 2, 3] vrai",
        "dans ajoute [0, 9]",
        "[1, 2, 3, 9] [1, 2, 3, 9]",
        "voit [\"a\"]",
        "voit après [\"a\", \"b\", \"c\"]",
        "[\"a\", \"b\"]",
        "voit [\"a\", \"b\"]",
        "voit après [\"a\", \"b\", \"b\", \"c\"]",
        "[\"z\"] [\"a\", \"b\", \"b\"]",
        "[\"z\", \"y\", \"q\"] [\"x\", \"y\", \"w\"] [\"x\", \"y\"] [\"x\", \"y\"] [\"x\", \"y\", \"x\", \"y\"] []",
        "1 [100, 2, 3, 10]",
        "2 [100, 2, 3, 10, 20]",
        "3 [100, 2, 3, 10, 20, 30]",
        "[100, 2, 3, 10, 20, 30] vrai vrai vrai faux vrai vrai faux",
        "[3.0, 5.0] [] faux vrai",
    ]);
}

/// Une liste changée pendant son parcours (ajout, `vider`, réaffectation,
/// `pop`, avec `avant` et `cessar`), deux parcours imbriqués de la même
/// liste, `rendre` au milieu d'un parcours, parcours d'une liste
/// temporaire (`t * 3`, `[]`, `[…] + t`).
const PARCOURS: &str = r#"quet t: liste[texte] <- ["a", "b", "c"]
por cadhuna x in t:
    t.ajouter(x + x)
    si x = "b":
        t.vider()
        t.ajouter("v")
    ci fine
    dist(x, t)
ci fine
dist(t)
quet u: liste[texte] <- ["p", "q"]
por cadhuna x in u:
    u <- ["r"] + u
    dist(x, u)
ci fine
quet w: liste[entier] <- [1, 2, 3, 4]
por cadhuna x in w:
    si x = 2:
        avant
    ci fine
    dist(w.pop(1))
    si x = 4:
        cessar
    ci fine
ci fine
dist(w)
quet s: liste[entier] <- [1, 2]
por cadhuna a in s:
    por cadhuna b in s:
        s.ajouter(0)
        dist(a, b, longueur(s))
    ci fine
ci fine
savir trouve(l: liste[texte], x: texte) rend entier:
    quet i: entier <- 0
    por cadhuna y in l:
        i <- i + 1
        si y = x:
            rendre i
        ci fine
    ci fine
    rendre -1
ci fine
dist(trouve(t, "v"), trouve(t, "zz"), trouve([], "a"), trouve(u, "q"))
quet tours: entier <- 0
por cadhuna x in t * 3:
    tours <- tours + 1
ci fine
por cadhuna x in []:
    dist("jamais")
ci fine
por cadhuna x in ["é", "😀"] + t:
    dist(x, longueur(x))
ci fine
dist(tours)
"#;

#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_listes_parcours() {
    if !niveau_4() {
        return;
    }
    let r = textes_verifies("listes_parcours", PARCOURS);
    assert_eq!(r.code, Some(0), "{}", r.erreurs);
    let lignes: Vec<&str> = r.sortie.lines().collect();
    assert_eq!(lignes, [
        "a [\"a\", \"b\", \"c\", \"aa\"]",
        "b [\"v\"]",
        "c [\"v\", \"cc\"]",
        "[\"v\", \"cc\"]",
        "p [\"r\", \"p\", \"q\"]",
        "q [\"r\", \"r\", \"p\", \"q\"]",
        "1", "2", "3", "[4]",
        "1 1 3", "1 2 4", "2 1 5", "2 2 6", "2 0 7", "2 0 8",
        "1 -1 -1 4",
        "é 1", "😀 1", "v 1", "cc 2",
        "6",
    ]);
}

/// Erreurs des listes, au milieu de textes rangés dans des listes (dans
/// une fonction, un parcours) : index hors bornes en lecture et en écriture
/// (0, négatif, extrêmes ; avec la longueur), `pop()` d'une liste vide,
/// `pop(n)` hors limites, `+` de deux types d'éléments, pas nul, fonction
/// qui ne rend pas sa liste. La même erreur, à la même ligne, et rien de
/// perdu (le programme instrumenté le vérifie).
#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_listes_erreurs() {
    if !niveau_4() {
        return;
    }
    // Lignes 1 à 9 : des textes dans des listes, avant l'erreur.
    let debut = "savir lire(l: liste[texte], i: entier) rend texte:\n    rendre l[i]\nci fine\n\
        savir rien(b: bool) rend liste[texte]:\n    si b:\n        rendre [\"x\" * 3]\n    ci fine\nci fine\n\
        quet t: liste[texte] <- [\"a\" * 5, \"b\"]\n";
    let m = "quet m0: entier <- -9223372036854775807\nquet m: entier <- m0 - 1\n";
    for (nom, suite, message) in [
        ("lire", "dist(lire(t, 2))\ndist(lire(t, 3))\n", "Ligne 2 — Index 3 hors bornes.\n"),
        ("lire_zero", "dist(t[0])\n", "Ligne 10 — Index 0 hors bornes.\n"),
        ("lire_negatif", "dist(t[-2], t[-3])\n", "Ligne 10 — Index -3 hors bornes.\n"),
        ("lire_min", &format!("{m}dist(t[m])\n"), "Ligne 12 — Index -9223372036854775808 hors bornes.\n"),
        ("lire_max", "quet n: entier <- 9223372036854775807\ndist(t[n])\n", "Ligne 11 — Index 9223372036854775807 hors bornes.\n"),
        ("ecrire", "t[2] <- \"c\" * 2\nt[3] <- \"d\"\n", "Ligne 11 — Index 3 hors bornes (longueur 2).\n"),
        ("ecrire_negatif", "t[-3] <- \"d\"\n", "Ligne 10 — Index -3 hors bornes (longueur 2).\n"),
        ("ecrire_min", &format!("{m}t[m] <- \"d\"\n"), "Ligne 12 — Index -9223372036854775808 hors bornes (longueur 2).\n"),
        ("pop_vide", "quet v: liste[texte] <- [\"z\"]\ndist(v.pop())\ndist(v.pop())\n", "Ligne 12 — pop(): liste vide.\n"),
        ("pop_indice", "dist(t.pop(3))\n", "Ligne 10 — pop(): indice 3 hors limites (liste de 2 élément(s)).\n"),
        ("pop_zero", "dist(t.pop(0))\n", "Ligne 10 — pop(): indice 0 hors limites (liste de 2 élément(s)).\n"),
        ("pop_negatif", "dist(t.pop(-1))\n", "Ligne 10 — pop(): indice -1 hors limites (liste de 2 élément(s)).\n"),
        ("incompatibles", "quet e: liste[entier] <- [1]\nquet r: liste[reel] <- [1.0]\ndist(t + t, e + r)\n",
            "Ligne 12 — Opération '+' invalide entre liste[entier] et liste[reel]\n"),
        ("pas_nul", "quet z: entier <- 0\ndist(t[.. pas 2], t[.. pas z])\n", "Ligne 11 — Tranche: le pas ne peut pas être zéro.\n"),
        ("parcours", "por cadhuna x in t:\n    quet k: entier <- longueur(x)\n    dist(x, lire(t, k))\nci fine\n", "Ligne 2 — Index 5 hors bornes.\n"),
        ("sans_rendre", "dist(rien(vrai))\ndist(rien(faux))\n", "Ligne 11 — 'rien' doit rendre 'liste[texte]', a rendu 'noient' (valeur : nul).\n"),
    ] {
        let r = textes_verifies(&format!("listes_erreur_{nom}"), &format!("{debut}{suite}"));
        assert_eq!(r.code, Some(1), "[{nom}] {}", r.erreurs);
        assert!(r.erreurs.ends_with(message), "[{nom}] {}", r.erreurs);
    }
    // L'erreur arrive pendant que des listes temporaires (de textes neufs)
    // sont vivantes : opérandes d'un `+`, arguments, liste parcourue,
    // variables locales d'une fonction traversée par l'erreur.
    let debut = "quet t: liste[texte] <- [\"a\" * 3, \"b\" * 3]\n\
        savir g(p: liste[texte], i: entier) rend texte:\n    quet loc: liste[texte] <- p + [\"z\" * 2]\n\
        \x20   quet u: liste[texte] <- loc * 2\n    rendre u[i]\nci fine\n";
    for (nom, suite, message) in [
        ("operande", "dist([\"x\" * 3] + t, t[9])\n", "Ligne 7 — Index 9 hors bornes.\n"),
        ("element", "quet u: liste[texte] <- t + [t[9]]\n", "Ligne 7 — Index 9 hors bornes.\n"),
        ("argument", "dist(g(t, 3), g(t + t, 99))\n", "Ligne 5 — Index 99 hors bornes.\n"),
        ("parcours", "por cadhuna x in t * 2:\n    quet w: liste[texte] <- [x + x]\n    dist(w[1], g(w, 5))\nci fine\n",
            "Ligne 5 — Index 5 hors bornes.\n"),
        ("texte", "dist(texte(t) + t[1], (t + t)[0])\n", "Ligne 7 — Index 0 hors bornes.\n"),
        ("plus", "quet e: liste[entier] <- [1]\nquet r: liste[reel] <- [2.0]\ndist(t + [\"q\" * 2], e + r)\n",
            "Ligne 9 — Opération '+' invalide entre liste[entier] et liste[reel]\n"),
        ("pop", "dist(t.pop(1), t.pop(5))\n", "Ligne 7 — pop(): indice 5 hors limites (liste de 1 élément(s)).\n"),
        ("tranche", "quet v: liste[texte] <- t[.. pas 2]\nquet z: entier <- 0\ndist(v[.. pas z])\n",
            "Ligne 9 — Tranche: le pas ne peut pas être zéro.\n"),
    ] {
        let r = textes_verifies(&format!("listes_erreur_temporaire_{nom}"), &format!("{debut}{suite}"));
        assert_eq!(r.code, Some(1), "[{nom}] {}", r.erreurs);
        assert!(r.erreurs.ends_with(message), "[{nom}] {}", r.erreurs);
    }
}

/// Comptage des références : un élément remis à sa place ou copié dans
/// la même liste, une valeur par défaut changée (neuve à chaque appel), une
/// liste rendue telle quelle par une fonction (partagée), des valeurs
/// jetées (`t.pop()`, `t.copier()` seuls), la récursion qui fait grandir une
/// liste, un élément qui sert d'index.
const REFERENCES: &str = r#"savir f(p: liste[entier] <- []):
    p.ajouter(1)
    dist(p)
ci fine
f()
f()
quet base: liste[entier] <- [5]
f(base)
f(base)
dist(base)
savir id(p: liste[texte]) rend liste[texte]:
    rendre p
ci fine
quet t: liste[texte] <- ["a" * 2, "b" * 2, "c" * 2]
quet m <- id(t)
m.ajouter("d" * 2)
dist(t)
t[1] <- t[1]
t[2] <- t[2] + ""
t[3] <- t[1]
t.ajouter(t[1])
t.inserer(1, t.pop())
dist(t)
quet s: texte <- t.pop()
t.pop()
t.copier()
dist(t.pop(), s, t)
por cadhuna x in t:
    t[1] <- x
    t.ajouter(x + "!")
ci fine
dist(t)
t <- t + t
t <- t[2..]
t <- t * 2
dist(t, longueur(t))
quet l: liste[entier] <- [3, 1, 2]
dist(l[l[2]], l[1] = 3, l[-1] != 2)
quet b: liste[bool] <- [vrai, faux]
si b[1] et non b[2]:
    dist("ok")
ci fine
quet r: liste[reel] <- [1.5, 2.0]
dist(r[1] * 2.0 + r[2], r + [3.0])
savir compte(n: entier) rend liste[entier]:
    si n = 0:
        rendre []
    ci fine
    quet q: liste[entier] <- compte(n - 1)
    q.ajouter(n)
    rendre q
ci fine
dist(compte(5))
dist([].copier(), ["a"] + [], [vrai] * 2)
dist(longueur([1, 2, 3]), [1, 2][2], ["a", "b"][-1], [1.5, 2.5][..1])
quet u: texte <- "ab"
dist(l = u, l != 1.5, l = vrai, l in l, u in l, l non in u, "{l}<{u}>")
por cadhuna x in l + [2]:
    x <- 5
    dist(x)
ci fine
"#;

#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_listes_references() {
    if !niveau_4() {
        return;
    }
    let r = textes_verifies("listes_references", REFERENCES);
    assert_eq!(r.code, Some(0), "{}", r.erreurs);
    let lignes: Vec<&str> = r.sortie.lines().collect();
    assert_eq!(lignes, [
        "[1]", "[1]", "[5, 1]", "[5, 1, 1]", "[5, 1, 1]",
        "[\"aa\", \"bb\", \"cc\", \"dd\"]",
        "[\"aa\", \"aa\", \"bb\", \"aa\", \"dd\"]",
        "bb dd [\"aa\", \"aa\"]",
        "[\"aa\", \"aa\", \"aa!\", \"aa!\"]",
        "[\"aa\", \"aa!\", \"aa!\", \"aa\", \"aa\", \"aa!\", \"aa!\", \"aa\", \"aa!\", \"aa!\", \"aa\", \"aa\", \"aa!\", \"aa!\"] 14",
        "3 vrai faux",
        "ok",
        "5.0 [1.5, 2.0, 3.0]",
        "[1, 2, 3, 4, 5]",
        "[] [\"a\"] [vrai, vrai]",
        "3 2 b [1.5]",
        "faux vrai faux faux faux vrai [3, 1, 2]<ab>",
        "5", "5", "5", "5",
    ]);
}

/// Une modification refusée laisse la liste intacte. Sans runtime, une
/// erreur arrête le programme (« assaier » n'y est pas encore) : le message
/// donne la longueur au moment du refus, et le programme instrumenté
/// vérifie que rien n'est perdu ni libéré deux fois. Avec « assaier », le
/// mode automatique prend le socle, comparé à l'interpréteur : la liste
/// est montrée intacte après chaque refus (élément d'un autre type, index
/// hors bornes, `pop()` d'une liste vide).
#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_listes_modification_refusee() {
    if !niveau_4() {
        return;
    }
    let r = textes_verifies(
        "listes_refusee",
        "quet t: liste[texte] <- [\"a\", \"b\" * 2, \"c\"]\nt.ajouter(\"d\")\nt.pop()\ndist(t)\nt[4] <- \"x\"\ndist(\"jamais\")\n",
    );
    assert_eq!((r.sortie.as_str(), r.code), ("[\"a\", \"bb\", \"c\"]\n", Some(1)), "{}", r.erreurs);
    assert!(r.erreurs.ends_with("Ligne 5 — Index 4 hors bornes (longueur 3).\n"), "{}", r.erreurs);
    let source = "quet l: liste[entier] <- [1, 2, 3]\n\
        assaier:\n    l.ajouter(\"x\")\nsi damno e:\n    dist(\"refus : \" + e)\nci fine\n\
        assaier:\n    l[5] <- 4\nsi damno e:\n    dist(\"refus : \" + e)\nci fine\n\
        quet v: liste[texte] <- []\nassaier:\n    v.pop()\nsi damno e:\n    dist(\"refus : \" + e)\nci fine\n\
        dist(l, v)\n";
    let d = dossier("n4_listes_refusee_socle");
    std::fs::write(d.join("prog.fari"), source).unwrap();
    let c = compiler(&d);
    assert!(c.status.success() && !mode_autonome(&c), "le socle devait être choisi : {}", texte(&c.stderr));
    let r = deux_fois("listes_refusee_socle", source);
    assert_eq!(r.sortie, "refus : ajouter(): élément de liste[entier] — type 'entier' attendu, reçu 'texte' (valeur : x).\n\
        refus : Index 5 hors bornes (longueur 3).\nrefus : pop(): liste vide.\n[1, 2, 3] []\n");
}

/// Ce qui n'est pas encore pris en charge sans runtime est refusé, à sa
/// ligne, avec ce qu'il faudrait écrire (le mode automatique prend alors le
/// socle). Une liste sans type d'éléments n'est jamais rangée : dans
/// l'interpréteur, elle accepterait ensuite n'importe quoi.
#[test]
fn autonome_listes_refus() {
    let l = "quet l: liste[entier] <- [1]\n";
    let cas: &[(&str, String, &str)] = &[
        ("rangee", "quet m <- [1, 2]\ndist(m)\n".into(), "Ligne 1 — « m » reçoit une liste sans type d'éléments (écrite hors d'un endroit annoté « liste[T] ») : pas encore pris en charge sans runtime (niveau 4). Déclarez une variable annotée (« quet m: liste[entier] <- … »)."),
        ("copie_reaffectee", format!("{l}savir f():\n    l <- [7]\n    dist(l)\nci fine\nf()\n"), "Ligne 3 — « l » reçoit une liste sans type d'éléments"),
        ("ternaire_rangee", format!("{l}quet m <- l si vrai autrement [2]\n"), "Ligne 2 — « m » reçoit une liste sans type d'éléments"),
        ("melee", "dist([1, \"a\"])\n".into(), "Ligne 1 — une liste qui mêle des « entier » et des « texte » : pas encore pris en charge sans runtime (niveau 4). Une liste typée (« liste[entier] »…) n'a qu'un type d'éléments."),
        ("imbriquee_rangee", "quet u <- [[1], [2]]\n".into(), "Ligne 1 — « u » reçoit une liste sans type d'éléments"),
        ("nul", "dist([nul])\n".into(), "Ligne 1 — une liste qui contient une valeur « sans type »"),
        ("element", format!("{l}l.ajouter(1.5)\n"), "Ligne 2 — « ajouter » d'une valeur « reel » dans une « liste[entier] » (l'interpréteur la refuse)"),
        ("element_index", format!("{l}l[1] <- \"a\"\n"), "Ligne 2 — « l[i] <- … » d'une valeur « texte » dans une « liste[entier] »"),
        ("element_inserer", format!("{l}l.inserer(1, vrai)\n"), "Ligne 2 — « inserer » d'une valeur « bool » dans une « liste[entier] »"),
        ("litteral", "quet r: liste[reel] <- [1]\n".into(), "Ligne 1 — une liste d'éléments « entier » là où « liste[reel] » est attendue (l'interpréteur refuse ses éléments)"),
        ("autre_liste", format!("{l}quet r: liste[reel] <- l\n"), "Ligne 2 — une « liste[entier] » là où « liste[reel] » est attendue"),
        ("argument", format!("{l}savir f(r: liste[reel]):\n    dist(r)\nci fine\nf(l)\n"), "Ligne 5 — une « liste[entier] » là où « liste[reel] » est attendue"),
        ("resultat", "savir f() rend liste[entier]:\n    rendre [1.5]\nci fine\ndist(f())\n".into(), "Ligne 2 — une liste d'éléments « reel » là où « liste[entier] » est attendue"),
        ("plus_sans_type", format!("{l}dist(l + [1.5])\n"), "Ligne 2 — « + » d'une « liste[entier] » et d'une liste sans type d'éléments « reel »"),
        ("plus_melee", "dist([1] + [\"a\"])\n".into(), "Ligne 1 — « + » de deux listes sans type, d'éléments « entier » et « texte » (une liste mêlée)"),
        ("plus_nombre", format!("{l}dist(l + 1)\n"), "Ligne 2 — ce calcul avec une liste et une valeur « entier »"),
        ("fois_inverse", format!("{l}dist(2 * l)\n"), "Ligne 2 — « n * l » (un entier, puis une liste)"),
        ("fois_reel", format!("{l}dist(l * 2.0)\n"), "Ligne 2 — ce calcul avec une liste et une valeur « reel »"),
        ("comparaison", format!("{l}dist(l < l)\n"), "Ligne 2 — comparer (<, >) une liste"),
        ("verite", format!("{l}si l:\n    dist(1)\nci fine\n"), "Ligne 2 — la valeur de vérité d'une liste (vrai si elle n'est pas vide) : pas encore pris en charge sans runtime (niveau 4). Écrivez « longueur(l) > 0 »."),
        ("index_reel", format!("{l}dist(l[1.0])\n"), "Ligne 2 — l'index d'une liste par un « reel » (l'interpréteur le convertit en entier)"),
        ("tranche_bool", format!("{l}dist(l[vrai..])\n"), "Ligne 2 — le début d'une tranche d'une liste de type « bool »"),
        ("tranche_ecrite", format!("{l}l[1..1] <- [2]\n"), "Ligne 2 — l'affectation d'une tranche d'une liste (« l[a..b] <- … »)"),
        ("calcul_element", format!("{l}dist(l[1] + 1)\n"), "Ligne 2 — calcul sur « l[1] », élément d'une liste : c'est un entier sans type (sans limite). Passez par une variable typée : « quet n: entier <- l[1] », puis calculez avec « n »."),
        ("calcul_parcours", format!("{l}por cadhuna x in l:\n    dist(x * 2)\nci fine\n"), "Ligne 3 — calcul sur « x », variable de boucle"),
        ("methode", format!("{l}l.inverser()\n"), "Ligne 2 — la méthode « inverser » d'une liste"),
        ("arite", format!("{l}l.ajouter(1, 2)\n"), "Ligne 2 — « ajouter » avec 2 arguments : sans runtime, il en faut un seul."),
        ("pop_reel", format!("{l}dist(l.pop(1.0))\n"), "Ligne 2 — la place de « pop » de type « reel »"),
        ("valeur_ajouter", format!("{l}quet x <- l.ajouter(2)\n"), "Ligne 2 — la valeur de « ajouter », qui ne rend rien (nul)"),
        ("parcours_paires", format!("{l}por cadhuna a, b in l:\n    dist(a)\nci fine\n"), "Ligne 2 — « por cadhuna » à plusieurs variables sur une liste"),
        ("in_nombre", format!("{l}dist(l in 5)\n"), "Ligne 2 — « in » avec une liste et un « entier »"),
        ("comprehension", "dist([x * 2 por cadhuna x in [1, 2]])\n".into(), "Ligne 1 — les compréhensions (« [x por cadhuna x in l] »)"),
        ("predefinie", format!("{l}dist(somme(l))\n"), "Ligne 2 — la fonction prédéfinie « somme »"),
        ("predefinie_vide", "dist(min([]))\n".into(), "Ligne 1 — « min » d'une liste : pas encore pris en charge sans runtime (niveau 4)."),
        ("conversion", format!("{l}dist(entier(l), reel(l))\n"), "Ligne 2 — « entier » d'une liste"),
        ("arrondi", "dist(arrondir([1.5], 1))\n".into(), "Ligne 1 — « arrondir » d'une liste"),
        ("valeur_absolue", format!("{l}dist(|l|)\n"), "Ligne 2 — « abs » d'une liste"),
        ("negation", format!("{l}dist(-l)\n"), "Ligne 2 — « - » devant une liste"),
        ("arite_aucun", format!("{l}l.vider(1)\n"), "Ligne 2 — « vider » avec 1 argument : sans runtime, il n'en faut aucun."),
        ("arite_pop", format!("{l}dist(l.pop(1, 2))\n"), "Ligne 2 — « pop » avec 2 arguments : sans runtime, il en faut zéro ou un (la place)."),
        ("vers_entier", format!("{l}quet x: entier <- l\n"), "Ligne 2 — une « liste[entier] » là où « entier » est attendu"),
    ];
    for (nom, source, attendu) in cas {
        let c = ir_autonome(&format!("refus_liste_{nom}"), source);
        let e = texte(&c.stderr);
        assert_eq!(c.status.code(), Some(1), "[{nom}] devait être refusé : {e}");
        assert!(e.starts_with("✦ Compilation impossible sans runtime — [prog.fari] "), "[{nom}] {e}");
        assert!(e.contains(attendu), "[{nom}] attendu « {attendu} », reçu :\n{e}");
    }
    // Refusés, ils prennent le socle, qui fait comme l'interpréteur (une
    // liste sans type rangée puis mêlée ; une copie du niveau principal
    // réaffectée dans une fonction).
    let r = deux_fois("listes_refus_socle", "quet m <- [1, 2]\nm.ajouter(\"a\")\ndist(m)\n\
        quet g: liste[entier] <- [1]\nsavir f():\n    g <- [7]\n    g.ajouter(2.5)\n    dist(g)\nci fine\nf()\ndist(g)\n");
    assert_eq!(r.sortie, "[1, 2, \"a\"]\n[7, 2.5]\n[1]\n");
}

/// Le mode instrumenté voit une fuite et une double libération voulues
/// dans un programme de listes.
#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_listes_instrumente() {
    if !niveau_4() {
        return;
    }
    for (valeur, code, fin) in [
        ("fuite", 98, " octet(s).\n"),
        ("double", 99, "fari (instrumenté) : double libération d'un bloc.\n"),
    ] {
        let d = dossier(&format!("n4i_listes_{valeur}"));
        std::fs::write(d.join("prog.fari"), PARTAGE).unwrap();
        let c = Command::new(FARI)
            .args(["compiler", "prog.fari", "-o", &exe("prog")])
            .args(option_cible())
            .env("FARI_SOCLE", socle())
            .env("FARI_INSTRUMENTE", valeur)
            .current_dir(&d)
            .output()
            .unwrap();
        assert!(c.status.success(), "{}", texte(&c.stderr));
        if !lancable() {
            continue;
        }
        let x = executer(natif(d.join(exe("prog"))).current_dir(&d));
        assert_eq!(x.code, Some(code), "[{valeur}] {}", x.erreurs);
        assert!(x.erreurs.ends_with(fin), "[{valeur}] {}", x.erreurs);
    }
}

/// Mémoire épuisée par une liste répétée (`l * n`) : la forme du message
/// de Rust et l'arrêt (SIGABRT), comme le socle et l'interpréteur (sous
/// Linux, dans 1 Go d'espace d'adresses). La taille dite dépend de
/// l'allocateur (l'interpréteur et le socle font grandir leur liste ; le
/// niveau 4 demande la taille entière, ou la plus grande possible si elle
/// dépasse) : elle n'est pas comparée.
#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_listes_memoire() {
    if !niveau_4() || !linux() || !lancable() || std::env::var_os("FARI_TEST_LANCEUR").is_some() {
        return;
    }
    let forme = |e: &str| -> bool {
        let Some(reste) = e.strip_prefix("memory allocation of ") else { return false };
        let chiffres = reste.bytes().take_while(u8::is_ascii_digit).count();
        chiffres > 0
            && &reste[chiffres..] == " bytes failed\nnote: run with `RUST_BACKTRACE=1` environment variable to display a backtrace\n"
    };
    for (nom, n) in [("epuisee", "1000000000000000"), ("impossible", "4611686018427387904")] {
        let d = dossier(&format!("n4_listes_memoire_{nom}"));
        let source = format!("dist(\"avant\")\nquet n: entier <- {n}\nquet l: liste[texte] <- [\"a\", \"b\"]\ndist(l * n)\ndist(\"jamais\")\n");
        std::fs::write(d.join("prog.fari"), &source).unwrap();
        compiler_n4(&d);
        let s = compiler_avec(&d, &["--socle"], "prog_socle");
        assert!(s.status.success(), "{}", texte(&s.stderr));
        let plafond = |commande: String| {
            Command::new("sh").args(["-c", &format!("ulimit -v 1000000 && exec {commande}")]).current_dir(&d).stdin(Stdio::null()).output().unwrap()
        };
        for (x, o) in [
            ("n4", plafond("./prog".into())),
            ("socle", plafond("./prog_socle".into())),
            ("interpréteur", plafond(format!("{FARI} prog.fari"))),
        ] {
            assert_eq!(texte(&o.stdout), "avant\n", "[{nom}] {x}");
            assert!(forme(&texte(&o.stderr)), "[{nom}] {x} : {}", texte(&o.stderr));
            assert_eq!((o.status.code(), signal(&o)), (None, Some(6)), "[{nom}] {x} : SIGABRT attendu");
        }
    }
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

/// Charge : un million d'`ajouter` dans une liste, puis 100 000 petites
/// listes (entiers et textes) créées et lâchées, dans une mémoire bornée
/// (sous Linux, 64 Mo d'espace d'adresses ; sur le vrai Windows, la CI les
/// lance dans un « job » limité). Puis le même programme instrumenté, plus
/// court.
#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_listes_charge() {
    if !niveau_4() {
        return;
    }
    let source = |ajouts: i64, petites: i64| format!(
        "quet l: liste[entier] <- []\nquet i: entier <- 0\n\
         in quant i < {ajouts}:\n    l.ajouter(i)\n    i <- i + 1\nci fine\n\
         quet total: entier <- 0\ni <- 0\n\
         in quant i < {petites}:\n    quet p: liste[entier] <- [i, i + 1, i + 2]\n    p.ajouter(i)\n\
         \x20   quet q: liste[texte] <- [\"a\", texte(i)]\n    q.ajouter(\"b\" * 3)\n    quet k: entier <- p[2]\n\
         \x20   quet n: entier <- longueur(q)\n    total <- total + k + n\n    i <- i + 1\nci fine\n\
         quet n: entier <- longueur(l)\nquet dernier: entier <- l[-1]\ndist(n, dernier, total)\n");
    let r = sans_runtime("listes_charge", &source(1_000_000, 100_000));
    assert_eq!(r.code, Some(0), "{}", r.erreurs);
    let total: i64 = (0..100_000i64).map(|i| i + 1 + 3).sum();
    assert_eq!(r.sortie, format!("1000000 999999 {total}\n"));
    let d = dossier("n4_charge_listes");
    std::fs::write(d.join("prog.fari"), source(1_000_000, 100_000)).unwrap();
    compiler_n4(&d);
    if windows() {
        // Sur le vrai Windows, sous plafond, avec la version socle pour
        // comparer les pics de mémoire.
        exporter("n4_charge_listes", &d, "charge", &r);
        let s = compiler_avec(&d, &["--socle"], "prog_socle");
        assert!(s.status.success(), "{}", texte(&s.stderr));
        exporter_exe("socle_charge_listes", &d, "prog_socle", "charge", &r);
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
    textes_verifies("listes_charge_instrumente", &source(20_000, 2_000));
}

/// Des listes à travers un module (`querre`) : une liste du module lue et
/// changée par le programme, une fonction du module qui change et rend la
/// liste qu'on lui donne. Comparé à l'interpréteur, puis instrumenté.
#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_listes_module() {
    if !niveau_4() {
        return;
    }
    let d = dossier("n4_listes_module");
    std::fs::write(d.join("outils.fari"), "quet noms: liste[texte] <- [\"a\" * 2]\n\
        savir ajoute(l: liste[texte], x: texte) rend liste[texte]:\n    l.ajouter(x)\n    rendre l\nci fine\n\
        savir tous() rend liste[texte]:\n    rendre noms\nci fine\n").unwrap();
    std::fs::write(d.join("prog.fari"), "querre \"outils\"\nquet m: liste[texte] <- ajoute([\"z\"], \"y\")\n\
        dist(m, tous())\nnoms.ajouter(\"b\")\ndist(noms, tous())\n").unwrap();
    compiler_n4(&d);
    let interprete = executer(Command::new(FARI).arg("prog.fari").current_dir(&d));
    assert_eq!(interprete.sortie, "[\"z\", \"y\"] [\"aa\"]\n[\"aa\", \"b\"] [\"aa\", \"b\"]\n");
    let c = Command::new(FARI)
        .args(["compiler", "prog.fari", "-o", &exe("prog_i")])
        .args(option_cible())
        .env("FARI_SOCLE", socle())
        .env("FARI_INSTRUMENTE", "1")
        .current_dir(&d)
        .output()
        .unwrap();
    assert!(c.status.success(), "{}", texte(&c.stderr));
    if lancable() {
        assert_eq!(executer(natif(d.join(exe("prog"))).current_dir(&d)), interprete);
        assert_eq!(executer(natif(d.join(exe("prog_i"))).current_dir(&d)), interprete);
    }
}
