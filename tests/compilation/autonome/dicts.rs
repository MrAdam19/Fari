//! Niveau 4 : les dictionnaires typés sans runtime (`dict[texte, V]`) :
//! ordre des clés (y compris retirées puis remises, et quand le
//! dictionnaire change pendant un parcours), valeurs de chaque type,
//! agrandissements, clés qui se heurtent dans la table de hachage, erreurs,
//! refus, programmes au hasard, mémoire bornée ou épuisée. Comparés à
//! l'interpréteur et au socle, puis instrumentés (fuites, doubles
//! libérations), et de même avec une seule empreinte pour toutes les clés.

use super::textes::{compiler_instrumente, textes_verifies};
use super::*;

/// Comme [`textes_verifies`] ; puis le même programme où toutes les clés
/// ont la même empreinte (`FARI_INSTRUMENTE=collisions`) doit faire
/// exactement de même.
fn dicts_verifies(nom: &str, source: &str) -> Execution {
    let r = textes_verifies(nom, source);
    let d = dossier(&format!("n4c_{nom}"));
    std::fs::write(d.join("prog.fari"), source).unwrap();
    compiler_instrumente(&d, "collisions", "prog");
    if windows() {
        exporter(&format!("n4_collisions_{nom}"), &d, "egal", &r);
    }
    if lancable() {
        let i = executer(natif(d.join(exe("prog"))).current_dir(&d));
        assert_eq!(i, r, "[{nom}] différent quand toutes les clés se heurtent");
    }
    r
}

/// `clefs` et `a_clef`, noms principaux, et leurs anciens noms `cles` et
/// `a_cle`, sans runtime.
#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn clefs_et_cles_sans_runtime() {
    let r = dicts_verifies("clefs", r#"quet d: dict[texte, entier] <- {"b": 2, "a": 1}
dist(d.clefs(), d.cles(), d.keys(), d.clefs() = d.cles())
dist(d.a_clef("a"), d.a_cle("a"), d.a_clef("z"), d.a_cle("z"), d.contient("a"))
quet l: liste[texte] <- d.clefs()
l.ajouter("c")
quet m: liste[texte] <- d.cles()
m.ajouter("c")
dist(l = m, l, d)
por cadhuna k in d.clefs():
    si d.a_clef(k): d.retirer(k)
ci fine
dist(d, longueur(d.clefs()))
"#);
    assert_eq!(r.sortie, "[\"b\", \"a\"] [\"b\", \"a\"] [\"b\", \"a\"] vrai\nvrai vrai faux faux vrai\n\
                          vrai [\"b\", \"a\", \"c\"] {b: 2, a: 1}\n{} 0\n");
    assert_eq!(r.code, Some(0), "{}", r.erreurs);
}

/// Chaque opération, avec chaque type de valeurs simples.
const DICTS: &str = r#"quet e: dict[texte, entier] <- {"b": 2, "a": 1, "été ☀": 3}
quet r: dict[texte, reel] <- {"x": 1.5, "nul": -0.0, "g": 1e20}
quet b: dict[texte, bool] <- {"v": vrai, "f": faux}
quet t: dict[texte, texte] <- {"a\"b": "c\"d", "": "", "n": "1"}
quet v: dict[texte, entier] <- {}
dist(e, r, b, t, v)
dist(e["b"], r["x"], b["f"], t["a\"b"], t[""], longueur(e), len(v))
dist(texte(e) + "|" + texte(t), "e = " + b, b + "!", "{e}<{r}>")
e["a"] <- 10
e["z"] <- 26
dist(e)
e.retirer("b")
e.supprimer("absente")
dist(e, longueur(e))
e["b"] <- 22
dist(e, e.cles(), e.valeurs(), e.keys(), e.values())
quet n: dict[texte, entier] <- {"1": 11, "2.5": 25, "vrai": 7}
dist(n[1], n[2.5], n[vrai], 1 in n, 2 in n, vrai in n, "1" in n, 1 non in n)
dist(n.obtenir("1", 0), n.obtenir("x", -1), n.get(1, 0), n.contient("2.5"), n.a_cle("y"), n.contains(1))
n.retirer(1)
dist(n)
n.mettre_a_jour({"vrai": 8, "k": 9})
n.update(e)
n.definir("d", 4)
n.set("k", 5)
n.mettre_a_jour(n)
dist(n, n.longueur(), n.len())
quet c: dict[texte, entier] <- n.copier()
quet m <- n
c["seul"] <- 1
m["deux"] <- 2
dist(longueur(n), longueur(c), longueur(m), n = m, n = c, n != c)
n.vider()
dist(n, m, longueur(c), n = {}, {} = t)
n["neuf"] <- 9
dist(n, m)
quet x1: dict[texte, entier] <- {"a": 1, "b": 2}
quet x2: dict[texte, entier] <- {"b": 2, "a": 1}
quet x3: dict[texte, reel] <- {"b": 2.0, "a": 1.0}
dist(x1 = x2, x1 = x3, x1 != x3, x3 = x2, x1 = {"a": 1, "b": 2}, x1 = {"a": 1}, x1 = 5, x1 = {}, x1 = b, x1 != "a")
dist({"a": 1, "a": 2, "b": 3, "a": 4}, {1: "é", 2.5: "q\"", vrai: ""}, {"a": 1}["a"], {"r": 0.5}.valeurs())
dist([1, 2] = b, {"a": 1} in ["a"], x1 in "x {{a: 1, b: 2}} y", longueur({"a": 1, "a": 2}), copie_profonde(x1))
quet choisi: dict[texte, entier] <- x1 si longueur(x1) = 3 autrement {"autre": 3}
quet double: dict[texte, texte] <- {"a": "x" * 2, "a": "y" * 2}
double["a"] <- double["a"]
double["b"] <- double["a"] + double["a"]
dist(choisi, double)
"#;

#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_dicts() {
    if !niveau_4() {
        return;
    }
    let r = dicts_verifies("dicts", DICTS);
    assert_eq!(r.code, Some(0), "{}", r.erreurs);
    let lignes: Vec<&str> = r.sortie.lines().collect();
    assert_eq!(lignes, [
        "{b: 2, a: 1, été ☀: 3} {x: 1.5, nul: -0.0, g: 100000000000000000000.0} {v: vrai, f: faux} {a\"b: \"c\\\"d\", : \"\", n: \"1\"} {}",
        "2 1.5 faux c\"d  3 0",
        "{b: 2, a: 1, été ☀: 3}|{a\"b: \"c\\\"d\", : \"\", n: \"1\"} e = {v: vrai, f: faux} {v: vrai, f: faux}! \
         {b: 2, a: 1, été ☀: 3}<{x: 1.5, nul: -0.0, g: 100000000000000000000.0}>",
        "{b: 2, a: 10, été ☀: 3, z: 26}",
        "{a: 10, été ☀: 3, z: 26} 3",
        "{a: 10, été ☀: 3, z: 26, b: 22} [\"a\", \"été ☀\", \"z\", \"b\"] [10, 3, 26, 22] [\"a\", \"été ☀\", \"z\", \"b\"] [10, 3, 26, 22]",
        "11 25 7 vrai faux vrai vrai faux",
        "11 -1 11 vrai faux vrai",
        "{2.5: 25, vrai: 7}",
        "{2.5: 25, vrai: 8, k: 5, a: 10, été ☀: 3, z: 26, b: 22, d: 4} 8 8",
        "9 9 9 vrai faux vrai",
        "{} {} 9 vrai faux",
        "{neuf: 9} {neuf: 9}",
        "vrai vrai faux vrai vrai faux faux faux faux vrai",
        "{a: 4, b: 3} {1: \"é\", 2.5: \"q\\\"\", vrai: \"\"} 1 [0.5]",
        "faux faux vrai 1 {a: 1, b: 2}",
        "{autre: 3} {a: \"yy\", b: \"yyyy\"}",
    ]);
}

/// Ordre des clés : une clé remise garde sa place, retirée puis remise
/// elle va à la fin ; un parcours suit les clés (et les valeurs) du départ,
/// même si le corps les retire, en ajoute, vide le dictionnaire ou réaffecte
/// la variable.
const ORDRE: &str = r#"quet d: dict[texte, entier] <- {"a": 1, "b": 2, "c": 3}
por cadhuna k in d:
    d.retirer("b")
    d["n" + k] <- 9
    dist(k, k in d, longueur(d))
ci fine
dist(d)
quet f: dict[texte, texte] <- {"a": "x" * 2, "b": "y" * 2}
por cadhuna k, v in f:
    f.vider()
    f["z"] <- v
    dist(k, v, f)
ci fine
dist(f)
quet g: dict[texte, entier] <- {"a": 1, "b": 2}
por cadhuna k, v in g.items():
    g[k + "a"] <- 2
    g <- {"neuf": 5}
    dist(k, v, g)
    k <- "changée"
    dist(k)
ci fine
dist(g)
quet l: dict[texte, liste[entier]] <- {"p": [1], "q": []}
por cadhuna k, v in l:
    v.ajouter(7)
    l["p"] <- [0]
    dist(k, v, l)
ci fine
dist(l)
quet s: dict[texte, entier] <- {"a": 1, "b": 2, "c": 3, "d": 4, "e": 5}
por cadhuna k in s.cles():
    s.retirer(k)
    s[k] <- 0
    dist(s)
    si k = "c":
        cessar
    ci fine
ci fine
s["b"] <- 7
dist(s)
por cadhuna k, v in s:
    si k = "e":
        avant
    ci fine
    por cadhuna j in s:
        s.retirer(j)
    ci fine
    dist(k, v, longueur(s))
ci fine
por cadhuna k in s:
    dist("jamais")
ci fine
por cadhuna k, v in {"x": 1.5, "y": 2.5}:
    dist(k + "=" + v)
ci fine
savir premiere(d: dict[texte, entier]) rend texte:
    por cadhuna k, v in d:
        rendre k + v
    ci fine
    rendre "vide"
ci fine
dist(premiere({"u": 3, "w": 4}), premiere({}))
de i: entier <- 1 jusques a 40:
    s["t" + (i % 7)] <- i
    s.retirer("t" + (i % 5))
ci fine
dist(s)
"#;

#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_dicts_ordre() {
    if !niveau_4() {
        return;
    }
    let r = dicts_verifies("dicts_ordre", ORDRE);
    assert_eq!(r.code, Some(0), "{}", r.erreurs);
    let lignes: Vec<&str> = r.sortie.lines().collect();
    assert_eq!(lignes, [
        "a vrai 3", "b faux 4", "c vrai 5", "{a: 1, c: 3, na: 9, nb: 9, nc: 9}",
        "a xx {z: \"xx\"}", "b yy {z: \"yy\"}", "{z: \"yy\"}",
        "a 1 {neuf: 5}", "changée", "b 2 {neuf: 5}", "changée", "{neuf: 5}",
        "p [1, 7] {p: [0], q: []}", "q [7] {p: [0], q: [7]}", "{p: [0], q: [7]}",
        "{b: 2, c: 3, d: 4, e: 5, a: 0}", "{c: 3, d: 4, e: 5, a: 0, b: 0}", "{d: 4, e: 5, a: 0, b: 0, c: 0}",
        "{d: 4, e: 5, a: 0, b: 7, c: 0}",
        "d 4 0", "a 0 0", "b 7 0", "c 0 0",
        "x=1.5", "y=2.5",
        "u3 vide",
        "{t5: 40, t6: 34}",
    ]);
}

/// Une clé qui est une liste ou un dictionnaire, changés pendant que le
/// reste de l'expression est calculé : elle est mise en texte au même
/// moment que dans l'interpréteur. Puis des réels particuliers (`NaN`,
/// zéros signés) et des entiers extrêmes comme valeurs.
const CLES_CHANGEES: &str = r#"quet d: dict[texte, entier] <- {"[1, 2]": 12, "[1]": 1, "{{a: 5}}": 7}
quet l: liste[entier] <- [1, 2]
dist(d.obtenir(l, l.pop()), l)
quet g: dict[texte, entier] <- {"a": 5, "b": 6}
savir oter(x: dict[texte, entier]) rend entier:
    x.retirer("b")
    rendre 0
ci fine
dist(d.obtenir(g, oter(g)))
quet l2: liste[entier] <- [1, 2]
savir vide(x: dict[texte, entier], y: liste[entier]) rend dict[texte, entier]:
    y.pop()
    rendre x
ci fine
dist(l2 in vide(d, l2), l2)
dist({l: l.pop(), "z": 3}, l)
d["n"] <- vide(d, [1, 3])[l2]
dist(d)
quet inf: reel <- 1e300 * 1e300
quet nan: reel <- inf - inf
quet r: dict[texte, reel] <- {"a": nan, "z": 0.0}
quet m <- r
dist(r, r = r, r = m, r != m, r = r.copier(), {"x": 0.0} = {"x": -0.0}, {"x": 1} = {"x": 1.0})
quet ln: liste[reel] <- [nan]
quet a: dict[texte, liste[reel]] <- {"a": ln}
quet b: dict[texte, liste[reel]] <- {"a": ln}
dist(a = a, a = b, a = copie_profonde(a))
quet e: dict[texte, entier] <- {"max": 9223372036854775807, "min": -9223372036854775807}
dist(e, e = {"max": 9223372036854775808.0, "min": 1.0}, {"x": vrai} = {"x": 1}, {"x": vrai} = {"x": 1.0})
"#;

#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_dicts_cles_changees() {
    if !niveau_4() {
        return;
    }
    let r = dicts_verifies("dicts_cles_changees", CLES_CHANGEES);
    assert_eq!(r.code, Some(0), "{}", r.erreurs);
    let lignes: Vec<&str> = r.sortie.lines().collect();
    assert_eq!(lignes, [
        "1 [1]",
        "7",
        "vrai [1]",
        "{[1]: 1, z: 3} []",
        "{[1, 2]: 12, [1]: 1, {a: 5}: 7, n: 1}",
        "{a: NaN, z: 0.0} vrai vrai faux faux vrai vrai",
        "vrai vrai faux",
        "{max: 9223372036854775807, min: -9223372036854775807} faux vrai faux",
    ]);
}

/// Des listes comme valeurs : partagées comme dans l'interpréteur (une
/// copie du dictionnaire garde les mêmes, `copie_profonde` en fait de
/// neuves), nées typées là où elles sont écrites.
const LISTES: &str = r#"quet d: dict[texte, liste[entier]] <- {"a": [1, 2], "b": [], "c": [3] * 2}
quet l: liste[entier] <- [5]
d["d"] <- l
d["e"] <- [6]
l.ajouter(50)
d["a"].ajouter(3)
d["a"][1] <- 100
dist(d, d["a"][1], longueur(d["b"]), 100 in d["a"])
quet a <- d["a"]
d.retirer("a")
a.ajouter(4)
dist(a, d)
quet c <- d.copier()
quet p <- copie_profonde(d)
d["e"].ajouter(60)
dist(d["e"], c["e"], p["e"], d = c, d = p)
dist(d.valeurs(), d.cles())
quet vs: liste[liste[entier]] <- d.valeurs()
vs[1].ajouter(-1)
dist(vs, d)
quet m: dict[texte, liste[liste[texte]]] <- {"m": [["a"], []], "n": [["é\""]]}
m["m"][1].ajouter("b" * 2)
m["o"] <- [["x"], ["y"]]
quet pm <- copie_profonde(m)
pm["m"][1][1] <- "autre"
dist(m, m["n"][1][1], pm["m"], m = pm, m = m.copier())
d.mettre_a_jour({"f": [9], "e": []})
d.definir("g", [8])
dist(d, d.obtenir("f", []), d.obtenir("zz", []), d.obtenir("zz", [1]))
quet q: liste[entier] <- d.obtenir("zz", l)
q.ajouter(5)
dist(q = l, d["d"])
d["g"] <- d["g"]
d["h"] <- d["g"] + d["g"]
d["g"] <- d["h"][1..1]
dist(d["g"], d["h"], {"a": [1]} = {"a": [1.0]}, {"a": []} = m, {"a": [1]}["a"])
quet rs: dict[texte, liste[reel]] <- {"u": [0.5, 1e300 / 1e300], "v": []}
quet bs: dict[texte, liste[bool]] <- {"u": [vrai], "v": [faux, vrai]}
dist(rs, bs, rs = {"u": [0.5, 1.0], "v": []}, rs = bs, "{rs}" + bs)
por cadhuna k, v in rs:
    v.ajouter(2.0)
    rs.vider()
    dist(k, v)
ci fine
dist(rs, rs = {})
"#;

#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_dicts_de_listes() {
    if !niveau_4() {
        return;
    }
    let r = dicts_verifies("dicts_de_listes", LISTES);
    assert_eq!(r.code, Some(0), "{}", r.erreurs);
    let lignes: Vec<&str> = r.sortie.lines().collect();
    assert_eq!(lignes, [
        "{a: [100, 2, 3], b: [], c: [3, 3], d: [5, 50], e: [6]} 100 0 vrai",
        "[100, 2, 3, 4] {b: [], c: [3, 3], d: [5, 50], e: [6]}",
        "[6, 60] [6, 60] [6] vrai faux",
        "[[], [3, 3], [5, 50], [6, 60]] [\"b\", \"c\", \"d\", \"e\"]",
        "[[-1], [3, 3], [5, 50], [6, 60]] {b: [-1], c: [3, 3], d: [5, 50], e: [6, 60]}",
        "{m: [[\"a\", \"bb\"], []], n: [[\"é\\\"\"]], o: [[\"x\"], [\"y\"]]} é\" [[\"autre\", \"bb\"], []] faux vrai",
        "{b: [-1], c: [3, 3], d: [5, 50], e: [], f: [9], g: [8]} [9] [] [1]",
        "vrai [5, 50, 5]",
        "[8] [8, 8] vrai faux [1]",
        "{u: [0.5, 1.0], v: []} {u: [vrai], v: [faux, vrai]} vrai faux {u: [0.5, 1.0], v: []}{u: [vrai], v: [faux, vrai]}",
        "u [0.5, 1.0, 2.0]", "v [2.0]",
        "{} vrai",
    ]);
}

/// À travers les fonctions : le même dictionnaire (pas une copie), rendu,
/// valeur par défaut neuve à chaque appel, copies du niveau principal,
/// récursion ; valeurs jetées.
const FONCTIONS: &str = r#"quet global: dict[texte, entier] <- {"g": 1}
savir f(d: dict[texte, entier], e: dict[texte, entier] <- {"defaut": 0}) rend dict[texte, entier]:
    e["n" + longueur(e)] <- longueur(d)
    d["vu"] <- longueur(global)
    global["f"] <- 5
    rendre e
ci fine
dist(f({"x": 1}), f(global), global)
dist(f(global, global), global)
quet r <- f({}, {"a": 1})
r["fin"] <- 9
dist(r, f({}))
savir choix(b: bool) rend dict[texte, liste[reel]]:
    quet d: dict[texte, liste[reel]] <- {"a": [1.5]} si b autrement {}
    rendre d si b autrement {"b": [0.1, 2.0], "c": []}
ci fine
dist(choix(vrai), choix(faux), choix(vrai) = {"a": [1.5]}, choix(faux) != {})
savir efface(d: dict[texte, bool]):
    d.vider()
ci fine
quet b: dict[texte, bool] <- {"v": vrai}
efface(b)
dist(b, b = {}, b = {"v": vrai})
savir rec(d: dict[texte, entier], n: entier) rend dict[texte, entier]:
    si n = 0:
        rendre d
    ci fine
    d["p{n}"] <- n
    rendre rec(d, n - 1)
ci fine
dist(rec({}, 12))
savir compter(mots: liste[texte]) rend dict[texte, entier]:
    quet c: dict[texte, entier] <- {}
    por cadhuna m in mots:
        quet n: entier <- c.obtenir(m, 0)
        c[m] <- n + 1
    ci fine
    rendre c
ci fine
dist(compter(["et", "li", "rois", "et", "li", "et"]))
global.copier()
f(global)
compter(["a"]).valeurs()
trier(compter(["b", "a"]).cles())
dist(trier(compter(["b", "a", "b"]).cles()), global)
global <- global.copier()
global["g"] <- 0
dist(global, f({}), global)
"#;

#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_dicts_fonctions() {
    if !niveau_4() {
        return;
    }
    let r = dicts_verifies("dicts_fonctions", FONCTIONS);
    assert_eq!(r.code, Some(0), "{}", r.erreurs);
    let lignes: Vec<&str> = r.sortie.lines().collect();
    assert_eq!(lignes, [
        "{defaut: 0, n1: 1} {defaut: 0, n1: 2} {g: 1, f: 5, vu: 2}",
        "{g: 1, f: 5, vu: 4, n3: 3} {g: 1, f: 5, vu: 4, n3: 3}",
        "{a: 1, n1: 0, fin: 9} {defaut: 0, n1: 0}",
        "{a: [1.5]} {b: [0.1, 2.0], c: []} vrai vrai",
        "{} vrai faux",
        "{p12: 12, p11: 11, p10: 10, p9: 9, p8: 8, p7: 7, p6: 6, p5: 5, p4: 4, p3: 3, p2: 2, p1: 1}",
        "{et: 3, li: 2, rois: 1}",
        "[\"a\", \"b\"] {g: 1, f: 5, vu: 4, n3: 3}",
        "{g: 0, f: 5, vu: 4, n3: 3} {defaut: 0, n1: 0} {g: 0, f: 5, vu: 4, n3: 3}",
    ]);
}

/// L'empreinte d'une clé de 16 octets, comme dans le code produit
/// (`fari-gen-cranelift/src/autonome/dicts.rs`).
fn melanger(h: u64, mot: u64) -> u64 {
    let h = (h ^ mot).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    h ^ (h >> 32)
}

/// `n` clés de 16 caractères ordinaires, de même empreinte (64 bits).
fn cles_qui_se_heurtent(n: usize) -> Vec<String> {
    let mut h = Hasard(0x1234_5678_9abc_def1);
    let permis = |mot: u64| mot.to_le_bytes().iter().all(|c| matches!(c, 0x20..=0x7e) && !b"\"\\{}".contains(c));
    let depart = 16u64.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    // La même valeur avant le dernier mélange : la même après.
    let commune = melanger(depart, u64::from_le_bytes(*b"premiere")) ^ u64::from_le_bytes(*b" partie.");
    let mut cles = Vec::new();
    while cles.len() < n {
        let mot = u64::from_le_bytes(std::array::from_fn(|_| b' ' + (h.suivant() >> 20) as u8 % 95));
        let second = melanger(depart, mot) ^ commune;
        if permis(mot) && permis(second) {
            let octets = [mot.to_le_bytes(), second.to_le_bytes()].concat();
            cles.push(String::from_utf8(octets).unwrap());
        }
    }
    cles
}

/// Des clés vraiment de même empreinte : ajoutées, retirées, remises,
/// lues, absentes.
#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_dicts_heurts() {
    if !niveau_4() {
        return;
    }
    let cles = cles_qui_se_heurtent(24);
    let mut p = String::from("quet d: dict[texte, texte] <- {}\n");
    for (i, c) in cles[..20].iter().enumerate() {
        p.push_str(&format!("d[\"{c}\"] <- \"v\" + {i}\n"));
    }
    p.push_str("dist(d, longueur(d))\n");
    for c in cles[..20].iter().step_by(3) {
        p.push_str(&format!("d.retirer(\"{c}\")\n"));
    }
    p.push_str("dist(d, longueur(d))\n");
    for c in cles[..20].iter().step_by(6) {
        p.push_str(&format!("d[\"{c}\"] <- \"remise\"\n"));
    }
    p.push_str("dist(d, longueur(d), d = d.copier())\n");
    for c in &cles {
        p.push_str(&format!("dist(\"{c}\" in d, d.obtenir(\"{c}\", \"-\"))\n"));
    }
    p.push_str(&format!("dist(d[\"{}\"])\n", cles[3]));
    let r = dicts_verifies("dicts_heurts", &p);
    assert_eq!(r.code, Some(1));
    assert!(r.erreurs.ends_with(&format!("Clé '{}' introuvable.\n", cles[3])), "{}", r.erreurs);
    let lignes: Vec<&str> = r.sortie.lines().collect();
    assert_eq!(lignes.len(), 3 + 24);
    let present = |i: usize| i < 20 && (!i.is_multiple_of(3) || i.is_multiple_of(6));
    for (i, l) in lignes[3..].iter().enumerate() {
        let attendu = match i {
            _ if !present(i) => "faux -".to_string(),
            _ if i % 6 == 0 => "vrai remise".to_string(),
            _ => format!("vrai v{i}"),
        };
        assert_eq!(*l, attendu, "clé {i}");
    }
}

/// Beaucoup de clés : agrandissements, retraits pendant un parcours,
/// tassements, copies, égalité, mise à jour ; valeurs de chaque espèce.
const GRANDS: &str = r#"savir remplir(n: entier, pas: entier) rend dict[texte, entier]:
    quet d: dict[texte, entier] <- {}
    de i: entier <- 1 jusques a n:
        quet k: entier <- i * pas
        d["c" + k] <- k
    ci fine
    rendre d
ci fine
quet d: dict[texte, entier] <- remplir(1000, 7)
quet s: entier <- 0
por cadhuna k, v in d:
    quet w: entier <- v
    si w % 3 = 0:
        d.retirer(k)
    altresi:
        s +<- w
    ci fine
ci fine
dist(longueur(d), s)
de i: entier <- 1 jusques a 1000:
    d["n" + i] <- i
    d.retirer("n" + (i - 1))
ci fine
dist(longueur(d), d)
quet t: dict[texte, texte] <- {}
de i: entier <- 1 jusques a 400:
    t["clé numéro " + i] <- "valeur " * (i % 4) + i
ci fine
quet u: dict[texte, texte] <- t.copier()
dist(t = u, longueur(u))
u["clé numéro 70"] <- "autre"
dist(t = u, t != u)
t.mettre_a_jour(u)
dist(t = u, t["clé numéro 70"], t["clé numéro 7"])
quet l: dict[texte, liste[entier]] <- {}
de i: entier <- 1 jusques a 300:
    l["k" + (i % 50)] <- l.obtenir("k" + (i % 50), []) + [i]
ci fine
dist(l)
quet pl <- copie_profonde(l)
l["k1"].ajouter(0)
dist(longueur(pl), pl["k1"], pl = l)
"#;

#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_dicts_grands() {
    if !niveau_4() {
        return;
    }
    let r = dicts_verifies("dicts_grands", GRANDS);
    assert_eq!(r.code, Some(0), "{}", r.erreurs);
    let lignes: Vec<&str> = r.sortie.lines().collect();
    let restes: Vec<i64> = (1..=1000).map(|i| i * 7).filter(|k| k % 3 != 0).collect();
    assert_eq!(lignes[0], format!("{} {}", restes.len(), restes.iter().sum::<i64>()));
    let d: Vec<String> = restes.iter().map(|k| format!("c{k}: {k}")).chain(["n1000: 1000".into()]).collect();
    assert_eq!(lignes[1], format!("{} {{{}}}", d.len(), d.join(", ")));
    assert_eq!(lignes[2..5], ["vrai 400", "faux vrai", "vrai autre valeur valeur valeur 7"]);
    let l: Vec<String> = (1..=50).map(|k| {
        let e: Vec<String> = (0..6).map(|j| (k + 50 * j).to_string()).collect();
        format!("k{}: [{}]", k % 50, e.join(", "))
    }).collect();
    assert_eq!(lignes[5], format!("{{{}}}", l.join(", ")));
    assert_eq!(lignes[6], "50 [1, 51, 101, 151, 201, 251] faux");
}

/// Des opérations tirées au hasard sur des dictionnaires d'entiers, de
/// textes et de listes, avec peu de clés différentes : beaucoup de retraits
/// et de remises.
fn programme_au_hasard(graine: u64, operations: usize) -> String {
    let mut h = Hasard(graine);
    let mut p = String::from(
        "quet a: dict[texte, entier] <- {}\nquet b: dict[texte, entier] <- {\"k1\": 1}\n\
         quet t: dict[texte, texte] <- {}\nquet u: dict[texte, texte] <- {}\n\
         quet l: dict[texte, liste[entier]] <- {}\nquet m: dict[texte, liste[entier]] <- {}\n");
    for tour in 0..operations {
        let mut de = |n: u64| (h.suivant() >> 7) % n;
        let genre = de(3) as usize;
        let (x, y) = [("a", "b"), ("t", "u"), ("l", "m")][genre];
        let (x, y) = if de(3) == 0 { (y, x) } else { (x, y) };
        let k = match de(12) {
            0 => "\"\"".to_string(),
            1 => "\"clé \" * 5".to_string(),
            n => format!("\"k\" + {}", n * 3 % 23 + de(6)),
        };
        let v = match genre {
            0 => format!("{}", de(9) as i64 - 4),
            1 => ["\"\"", "\"v\" * 3", "\"é\\\"\"", "\"autre valeur\""][de(4) as usize].to_string(),
            _ => ["[]", "[1]", "[2, 3] * 2", "[4]"][de(4) as usize].to_string(),
        };
        let ligne = match de(24) {
            0..=8 => format!("{x}[{k}] <- {v}"),
            9..=13 => format!("{x}.retirer({k})"),
            14 => format!("{x}.definir({k}, {v})"),
            15 => format!("{x}.mettre_a_jour({y})"),
            16 => format!("{x} <- {}.copier()", if de(2) == 0 { x } else { y }),
            17 => format!("{x} <- copie_profonde({y})"),
            18 if de(3) == 0 => format!("{x}.vider()"),
            18 | 19 => format!("{x} <- {{{k}: {v}, \"k4\": {v}, \"k\" + 5: {v}}}"),
            20 => format!("por cadhuna k, v in {x}:\n    {x}.retirer(k)\n    si longueur({x}) % 2 = 0:\n        {x}[k] <- v\n    ci fine\nci fine")
                .replace(&format!("longueur({x}) % 2 = 0"), &format!("k < \"k{}\"", de(20))),
            21 if genre == 2 => format!("por cadhuna k, v in {x}:\n    v.ajouter({tour})\n    {y}[k] <- v\nci fine"),
            _ => format!("dist({k} in {x}, {x}.obtenir({k}, {v}), {x} = {y}, {x}.cles(), {x}.valeurs())"),
        };
        p.push_str(&ligne);
        p.push('\n');
        if tour % 4 == 0 {
            p.push_str(&format!("dist({x}, longueur({x}), {x} = {y})\n"));
        }
    }
    p.push_str("dist(a, b, t, u, l, m)\n");
    p
}

#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_dicts_au_hasard() {
    if !niveau_4() {
        return;
    }
    for graine in 1..=3u64 {
        let source = programme_au_hasard(graine.wrapping_mul(0x9e37_79b9_7f4a_7c15), 350);
        let r = dicts_verifies(&format!("dicts_hasard_{graine}"), &source);
        assert_eq!(r.code, Some(0), "{}", r.erreurs);
        assert!(r.sortie.lines().count() > 100, "{}", r.sortie);
    }
}

/// Clé absente : le message et la ligne de l'interpréteur, avec tout ce
/// qui était en cours d'emploi rendu (clé calculée, temporaires, parcours).
#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_dicts_erreurs() {
    if !niveau_4() {
        return;
    }
    let debut = "quet d: dict[texte, texte] <- {\"a\": \"un\" * 2, \"é\": \"deux\"}\n\
        quet l: dict[texte, liste[texte]] <- {\"a\": [\"x\" * 3]}\n\
        savir lire(d: dict[texte, texte], k: texte) rend texte:\n    rendre \"<\" + d[k] + \">\"\nci fine\n\
        dist(d[\"a\"], lire(d, \"é\"))\n";
    let longue = "clé ".repeat(300);
    for (nom, suite, fin) in [
        ("constante", "dist(d[\"b\"])\n", "Ligne 7 — Clé 'b' introuvable.\n".to_string()),
        ("vide", "dist(\"avant\", d[\"\"])\n", "Ligne 7 — Clé '' introuvable.\n".into()),
        ("calculee", "dist(\"a\" + d[\"é\" * 2] + \"b\")\n", "Ligne 7 — Clé 'éé' introuvable.\n".into()),
        ("fonction", "dist(1)\ndist(lire(d, \"q\\\"\" + 1))\n", "Ligne 4 — Clé 'q\"1' introuvable.\n".into()),
        ("longue", "dist(lire(d, \"clé \" * 300))\n", format!("Ligne 4 — Clé '{longue}' introuvable.\n")),
        ("nombre", "dist(d[1.50], 2)\n", "Ligne 7 — Clé '1.5' introuvable.\n".into()),
        ("retiree", "d.retirer(\"a\")\ndist(d)\ndist(d[\"a\"])\n", "Ligne 9 — Clé 'a' introuvable.\n".into()),
        ("parcours", "por cadhuna k, v in l:\n    l.vider()\n    v.ajouter(k)\n    dist(l, v)\n    dist(l[k])\nci fine\n",
            "Ligne 11 — Clé 'a' introuvable.\n".into()),
        ("dans_une_liste", "dist(l[\"a\"][2])\n", "Ligne 7 — Index 2 hors bornes.\n".into()),
        ("ecriture", "l[\"b\"][1] <- \"z\"\n", "Ligne 7 — Clé 'b' introuvable.\n".into()),
        ("litteral", "dist({\"x\": \"a\" * 3, \"y\": d[\"non\"]})\n", "Ligne 7 — Clé 'non' introuvable.\n".into()),
        ("sans_type", "dist({\"x\": 1}[\"z\"])\n", "Ligne 7 — Clé 'z' introuvable.\n".into()),
        ("sans_rendre", "savir f(b: bool) rend dict[texte, entier]:\n    si b:\n        rendre {}\n    ci fine\nci fine\ndist(f(vrai))\ndist(f(faux))\n",
            "'f' doit rendre 'dict[texte, entier]', a rendu 'noient' (valeur : nul).\n".into()),
    ] {
        let r = dicts_verifies(&format!("dicts_erreur_{nom}"), &format!("{debut}{suite}"));
        assert_eq!(r.code, Some(1), "[{nom}] {}", r.erreurs);
        assert!(r.erreurs.ends_with(&fin), "[{nom}] {}", r.erreurs);
        assert!(r.sortie.starts_with("unun <deux>\n"), "[{nom}] {}", r.sortie);
    }
}

/// Ce qui n'est pas pris en charge est refusé, à sa ligne, avec ce qu'il
/// faudrait écrire.
#[test]
fn autonome_dicts_refus() {
    let d = "quet d: dict[texte, entier] <- {\"a\": 1}\n";
    let cas: &[(&str, String, &str)] = &[
        ("range", "quet m <- {\"a\": 1.5}\ndist(m)\n".into(), "Ligne 1 — « m » reçoit un dictionnaire sans type (écrit hors d'un endroit annoté « dict[texte, V] ») : pas encore pris en charge sans runtime (niveau 4). Déclarez une variable annotée (« quet m: dict[texte, reel] <- … »)."),
        ("copie_reaffectee", format!("{d}savir f():\n    d <- {{\"b\": 2}}\n    dist(d)\nci fine\nf()\n"), "Ligne 3 — « d » reçoit un dictionnaire sans type"),
        ("sans_type", "quet m: dict <- {}\n".into(), "Ligne 1 — « m » est annotée « dict » : sans runtime, écrivez entier, reel, bool, texte, une liste typée (liste[entier], liste[liste[texte]]…) ou un dictionnaire typé (dict[texte, entier]…)."),
        ("mele", "dist({\"a\": 1, \"b\": \"c\"})\n".into(), "Ligne 1 — un dictionnaire qui mêle des « entier » et des « texte » : pas encore pris en charge sans runtime (niveau 4). Un dictionnaire typé (« dict[texte, entier] »…) n'a qu'un type de valeurs."),
        ("nul", "dist({\"a\": nul})\n".into(), "Ligne 1 — un dictionnaire qui contient une valeur « sans type »"),
        ("imbrique", "dist({\"a\": {\"b\": 1}})\n".into(), "Ligne 1 — un dictionnaire qui contient une valeur « dict[texte, entier] »"),
        ("dans_une_liste", format!("{d}dist([d])\n"), "Ligne 2 — une liste qui contient une valeur « dict[texte, entier] »"),
        ("valeur", "quet m: dict[texte, reel] <- {\"a\": 1}\n".into(), "Ligne 1 — un « entier » parmi les valeurs d'un « dict[texte, reel] » (l'interpréteur refuse cette valeur)"),
        ("cle", "quet m: dict[texte, entier] <- {1: 1}\n".into(), "Ligne 1 — une clé « entier » dans un « dict[texte, entier] » (l'interpréteur la refuse : les clés sont des textes) : pas encore pris en charge sans runtime (niveau 4). Écrivez « texte(k) »."),
        ("valeur_ecrite", format!("{d}d[\"b\"] <- 1.5\n"), "Ligne 2 — un « reel » parmi les valeurs d'un « dict[texte, entier] »"),
        ("cle_ecrite", format!("{d}d[2] <- 1\n"), "Ligne 2 — une clé « entier » dans un « dict[texte, entier] »"),
        ("cle_definie", format!("{d}d.definir(vrai, 1)\n"), "Ligne 2 — une clé « bool » dans un « dict[texte, entier] »"),
        ("autre_dict", format!("{d}quet r: dict[texte, reel] <- d\n"), "Ligne 2 — un « dict[texte, entier] » là où « dict[texte, reel] » est attendu"),
        ("liste_attendue", format!("{d}quet l: liste[entier] <- d\n"), "Ligne 2 — un « dict[texte, entier] » là où « liste[entier] » est attendue"),
        ("dict_attendu", "quet m: dict[texte, entier] <- [1]\n".into(), "Ligne 1 — une liste sans type d'éléments là où « dict[texte, entier] » est attendu"),
        ("vers_entier", format!("{d}quet n: entier <- d\n"), "Ligne 2 — un « dict[texte, entier] » là où « entier » est attendu"),
        ("argument", format!("{d}savir f(r: dict[texte, reel]):\n    dist(r)\nci fine\nf(d)\n"), "Ligne 5 — un « dict[texte, entier] » là où « dict[texte, reel] » est attendu"),
        ("liste_sans_type", "savir f(u: liste[entier]) rend dict[texte, liste[entier]]:\n    rendre {\"a\": u, \"b\": [[1]][1]}\nci fine\ndist(f([]))\n".into(), "Ligne 2 — une valeur sans type (écrite hors d'un endroit annoté, ou prise dans un conteneur sans type) dans un « dict[texte, liste[entier]] » (l'interpréteur la refuse)"),
        ("copie_sans_type", "quet m: dict[texte, liste[entier]] <- {\"a\": [1]}.copier()\n".into(), "Ligne 1 — un dictionnaire dont les listes sont sans type là où « dict[texte, liste[entier]] » est attendu"),
        ("calcul_valeur", format!("{d}d[\"a\"] +<- 1\n"), "Ligne 2 — calcul sur « d[\"a\"] », valeur d'un dictionnaire : c'est un entier sans type (sans limite). Passez par une variable typée : « quet n: entier <- d[\"a\"] », puis écrivez « d[\"a\"] <- n + 1 »."),
        ("calcul_obtenir", format!("{d}dist(d.obtenir(\"a\", 0) + 1)\n"), "Ligne 2 — calcul sur « d.obtenir(\"a\", 0) », valeur d'un dictionnaire"),
        ("calcul_parcours", format!("{d}por cadhuna k, v in d:\n    dist(v * 2)\nci fine\n"), "Ligne 3 — calcul sur « v », variable de boucle"),
        ("calcul_longueur", format!("{d}dist(d.longueur() + 1)\n"), "Ligne 2 — calcul sur le résultat de « longueur »"),
        ("obtenir_sans_defaut", format!("{d}dist(d.obtenir(\"a\"))\n"), "Ligne 2 — « obtenir » sans valeur par défaut (nul si la clé est absente) : pas encore pris en charge sans runtime (niveau 4). Écrivez « d.obtenir(k, défaut) »."),
        ("obtenir_autre", format!("{d}dist(d.obtenir(\"a\", 1.5))\n"), "Ligne 2 — « obtenir » d'un « dict[texte, entier] » avec un défaut « reel » (le résultat serait de l'un ou l'autre type)"),
        ("obtenir_liste", "quet m: dict[texte, liste[entier]] <- {}\nquet l: liste[entier] <- m.obtenir(\"a\", [1])\n".into(), "Ligne 2 — une liste sans type d'éléments là où « liste[entier] » est attendue"),
        ("valeur_retirer", format!("{d}quet n: entier <- d.retirer(\"a\")\n"), "Ligne 2 — la valeur de « retirer » (nul si la clé est absente) : pas encore pris en charge sans runtime (niveau 4). Lisez-la d'abord (« d[k] »)."),
        ("valeur_vider", format!("{d}dist(d.vider())\n"), "Ligne 2 — la valeur de « vider », qui ne rend rien (nul)"),
        ("maj_autre", format!("{d}quet r: dict[texte, reel] <- {{}}\nd.mettre_a_jour(r)\n"), "Ligne 3 — « mettre_a_jour » d'un « dict[texte, entier] » avec un « dict[texte, reel] »"),
        ("maj_liste", format!("{d}d.mettre_a_jour([1])\n"), "Ligne 2 — « mettre_a_jour » d'un « dict[texte, entier] » avec une « liste[entier] »"),
        ("maj_cle", format!("{d}d.mettre_a_jour({{1: 2}})\n"), "Ligne 2 — une clé « entier » dans un « dict[texte, entier] »"),
        ("items", format!("{d}dist(d.items())\n"), "Ligne 2 — « items » d'un dictionnaire hors d'un parcours à deux variables (des paires qui mêlent textes et valeurs) : pas encore pris en charge sans runtime (niveau 4). Écrivez « por cadhuna k, v in d »."),
        ("items_une_variable", format!("{d}por cadhuna p in d.items():\n    dist(p)\nci fine\n"), "Ligne 2 — « items » d'un dictionnaire"),
        ("trois_variables", format!("{d}por cadhuna a, b, c in d:\n    dist(a)\nci fine\n"), "Ligne 2 — « por cadhuna » à plus de deux variables sur un dictionnaire"),
        ("parcours_sans_type", "por cadhuna k, v in {\"a\": [1]}:\n    dist(v)\nci fine\n".into(), "Ligne 1 — « v » reçoit une liste sans type d'éléments"),
        ("methode", format!("{d}d.inverser()\n"), "Ligne 2 — la méthode « inverser » d'un dictionnaire"),
        ("arite", format!("{d}d.retirer()\n"), "Ligne 2 — « retirer » avec 0 argument : sans runtime, il en faut un seul (la clé)."),
        ("arite_definir", format!("{d}d.definir(\"a\")\n"), "Ligne 2 — « definir » avec 1 argument : sans runtime, il en faut deux (la clé, puis la valeur)."),
        ("arite_cles", format!("{d}dist(d.cles(1))\n"), "Ligne 2 — « cles » avec 1 argument : sans runtime, il n'en faut aucun."),
        ("arite_clefs", format!("{d}dist(d.clefs(1))\n"), "Ligne 2 — « clefs » avec 1 argument : sans runtime, il n'en faut aucun."),
        ("arite_a_clef", format!("{d}dist(d.a_clef())\n"), "Ligne 2 — « a_clef » avec 0 argument : sans runtime, il en faut un seul (la clé)."),
        ("vider_sans_type", "{\"a\": 1}.vider()\n".into(), "Ligne 1 — « vider » d'un dictionnaire sans type"),
        ("plus", format!("{d}dist(d + d)\n"), "Ligne 2 — ce calcul avec un dictionnaire et une valeur « dict[texte, entier] » : pas encore pris en charge sans runtime (niveau 4). Écrivez « a.mettre_a_jour(b) »."),
        ("plus_liste", format!("{d}dist([1] + d)\n"), "Ligne 2 — ce calcul avec un dictionnaire et une valeur « liste[entier] »"),
        ("comparaison", format!("{d}dist(d < d)\n"), "Ligne 2 — comparer (<, >) un dictionnaire"),
        ("verite", format!("{d}si d:\n    dist(1)\nci fine\n"), "Ligne 2 — la valeur de vérité d'un dictionnaire (vrai s'il n'est pas vide) : pas encore pris en charge sans runtime (niveau 4). Écrivez « longueur(d) > 0 »."),
        ("negation", format!("{d}dist(-d)\n"), "Ligne 2 — « - » devant un dictionnaire"),
        ("tranche", format!("{d}dist(d[1..2])\n"), "Ligne 2 — une tranche d'un dictionnaire (« d[a..b] »)"),
        ("tranche_ecrite", format!("{d}d[1..1] <- [2]\n"), "Ligne 2 — une tranche d'un dictionnaire (« d[a..b] <- … »)"),
        ("in_nombre", format!("{d}dist(d in 5)\n"), "Ligne 2 — « in » dans un « entier » (ce n'est pas une collection)"),
        ("comprehension", "dist({k: 1 por cadhuna k in [\"a\"]})\n".into(), "Ligne 1 — les compréhensions"),
        ("trier", format!("{d}dist(trier(d))\n"), "Ligne 2 — « trier » d'un « dict[texte, entier] » (seule une liste se trie)"),
        ("predefinie", format!("{d}dist(abs(d))\n"), "Ligne 2 — « abs » d'un dictionnaire"),
        ("change_de_type", format!("{d}quet m <- d\nm <- 2.5\n"), "Ligne 3 — « m » change de type (dict[texte, entier] puis reel)"),
    ];
    for (nom, source, attendu) in cas {
        let c = ir_autonome(&format!("refus_dict_{nom}"), source);
        let e = texte(&c.stderr);
        assert_eq!(c.status.code(), Some(1), "[{nom}] devait être refusé : {e}");
        assert!(e.starts_with("✦ Compilation impossible sans runtime — [prog.fari] "), "[{nom}] {e}");
        assert!(e.contains(attendu), "[{nom}] attendu « {attendu} », reçu :\n{e}");
    }
    // Refusés, ils prennent le socle, qui fait comme l'interpréteur (avec
    // ses messages pour les écritures refusées).
    let r = deux_fois("dicts_refus_socle", "quet m <- {\"a\": 1}\nm[\"b\"] <- \"x\"\nm[2] <- nul\ndist(m)\n\
        quet d: dict[texte, entier] <- {\"a\": 1}\nd[\"a\"] +<- 1\nd.mettre_a_jour({1: 7})\ndist(d, d.retirer(\"a\"), d.items(), d.obtenir(\"z\"))\n");
    assert_eq!((r.sortie.as_str(), r.code), ("{a: 1, b: \"x\", 2: nul}\n{1: 7} 2 [[\"1\", 7]] nul\n", Some(0)), "{}", r.erreurs);
    for (nom, ligne) in [("cle", "d[2] <- 1"), ("valeur", "d[\"b\"] <- 1.5"), ("definir", "d.definir(\"b\", \"x\")")] {
        let r = deux_fois(&format!("dicts_refus_socle_{nom}"), &format!("{d}{ligne}\n"));
        assert_eq!(r.code, Some(1), "[{nom}] {r:?}");
        assert!(r.erreurs.contains("dict[texte, entier]"), "[{nom}] {}", r.erreurs);
    }
}

/// Le but du lot : `exemples/tris.fari`, annoté, compile sans runtime et
/// fait exactement comme l'original dans l'interpréteur.
#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_tris_annotes() {
    if !niveau_4() {
        return;
    }
    let original = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("exemples/tris.fari")).unwrap().replace("\r\n", "\n");
    // Chaque annotation, avec ce qu'elle remplace dans l'original.
    let mut annote = original.clone();
    for (avant, apres) in [
        ("(entree):", "(entree: liste[entier]) rend liste[entier]:"),
        ("savir tri_rapide(liste):", "savir tri_rapide(liste: liste[entier]) rend liste[entier]:"),
        ("savir tri_fusion(liste):", "savir tri_fusion(liste: liste[entier]) rend liste[entier]:"),
        ("(a, b):", "(a: liste[entier], b: liste[entier]) rend liste[entier]:"),
        ("(liste, cible):", "(liste: liste[entier], cible: entier) rend entier:"),
        ("quet liste <-", "quet liste: liste[entier] <-"),
        ("quet res <-", "quet res: liste[entier] <-"),
        ("quet petits <-", "quet petits: liste[entier] <-"),
        ("quet grands <-", "quet grands: liste[entier] <-"),
        ("quet gauche <-", "quet gauche: liste[entier] <-"),
        ("quet droite <-", "quet droite: liste[entier] <-"),
        ("quet donnees <-", "quet donnees: liste[entier] <-"),
        ("quet attendu <-", "quet attendu: liste[entier] <-"),
        ("quet algos <-", "quet algos: dict[texte, liste[entier]] <-"),
        ("quet n <-", "quet n: entier <-"),
        ("quet i <-", "quet i: entier <-"),
        ("quet j <-", "quet j: entier <-"),
        ("quet tmp <-", "quet tmp: entier <-"),
        ("quet cle <-", "quet cle: entier <-"),
        ("quet pivot <-", "quet pivot: entier <-"),
        ("quet milieu <-", "quet milieu: entier <-"),
        ("quet bas <-", "quet bas: entier <-"),
        ("quet haut <-", "quet haut: entier <-"),
        ("de i <-", "de i: entier <-"),
        ("de j <-", "de j: entier <-"),
    ] {
        assert!(annote.contains(avant), "« {avant} » n'est plus dans exemples/tris.fari");
        annote = annote.replace(avant, apres);
    }
    let r = dicts_verifies("tris_annotes", &annote);
    let d = dossier("tris_original");
    std::fs::write(d.join("prog.fari"), &original).unwrap();
    let o = executer(Command::new(FARI).arg("prog.fari").current_dir(&d));
    assert_eq!(r, o);
    assert!(r.sortie.contains("Tous les tris concordent. ✓"), "{}", r.sortie);
}

/// Le mode instrumenté voit une fuite et une double libération voulues
/// dans un programme de dictionnaires.
#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_dicts_instrumente() {
    if !niveau_4() {
        return;
    }
    // Un texte que deux clés partagent : relâché une fois de trop s'il n'est
    // pas retenu.
    let double = "quet d: dict[texte, texte] <- {\"a\": \"x\" * 2}\nd[\"b\"] <- d[\"a\"]\nd.vider()\ndist(d)\n";
    for (valeur, source, code, fin) in [
        ("fuite", LISTES, 98, " octet(s).\n"),
        ("double", double, 99, "fari (instrumenté) : double libération d'un bloc.\n"),
    ] {
        let d = dossier(&format!("n4i_dicts_{valeur}"));
        std::fs::write(d.join("prog.fari"), source).unwrap();
        compiler_instrumente(&d, valeur, "prog");
        if !lancable() {
            continue;
        }
        let x = executer(natif(d.join(exe("prog"))).current_dir(&d));
        assert_eq!(x.code, Some(code), "[{valeur}] {}", x.erreurs);
        assert!(x.erreurs.ends_with(fin), "[{valeur}] {}", x.erreurs);
    }
}

/// Mémoire épuisée par un dictionnaire qui grandit toujours : le message de
/// Rust et l'arrêt (SIGABRT), comme le socle (sous Linux, dans 100 Mo
/// d'espace d'adresses ; la taille dite dépend de l'allocateur).
#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_dicts_memoire() {
    if !niveau_4() || !linux() || !lancable() || std::env::var_os("FARI_TEST_LANCEUR").is_some() {
        return;
    }
    let d = dossier("n4_dicts_memoire");
    std::fs::write(d.join("prog.fari"), "dist(\"avant\")\nquet d: dict[texte, entier] <- {}\nquet i: entier <- 0\n\
        in quant vrai:\n    d[\"clé \" + i] <- i\n    i <- i + 1\nci fine\n").unwrap();
    compiler_n4(&d);
    let s = compiler_avec(&d, &["--socle"], "prog_socle");
    assert!(s.status.success(), "{}", texte(&s.stderr));
    for x in ["prog", "prog_socle"] {
        let o = Command::new("sh")
            .args(["-c", &format!("ulimit -v 100000 && exec ./{x}")])
            .current_dir(&d)
            .stdin(Stdio::null())
            .output()
            .unwrap();
        let e = texte(&o.stderr);
        assert_eq!(texte(&o.stdout), "avant\n", "{x}");
        assert!(e.starts_with("memory allocation of ") && e.contains(" bytes failed\n"), "{x} : {e}");
        assert_eq!(o.status.code(), None, "{x} : SIGABRT attendu");
    }
}

/// Charge : 200 000 clés, dont quelques-unes retirées (dans l'interpréteur,
/// chaque retrait déplace les clés qui suivent), un petit dictionnaire dont
/// les clés sont sans cesse remplacées (la place des clés retirées est
/// reprise), des milliers de petits dictionnaires créés et lâchés, dans une
/// mémoire bornée (sous Linux, 64 Mo d'espace d'adresses ;
/// sur le vrai Windows, la CI les lance dans un « job » limité). Puis le
/// même programme instrumenté, plus court.
#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_dicts_charge() {
    if !niveau_4() {
        return;
    }
    let source = |cles: i64, remplacees: i64, petits: i64| format!(
        "quet d: dict[texte, entier] <- {{}}\nde i: entier <- 1 jusques a {cles}:\n    d[\"c\" + i] <- i\nci fine\n\
         quet somme: entier <- 0\npor cadhuna k, v in d:\n    quet n: entier <- v\n    somme +<- n\n    si n % 1000 = 0:\n        d.retirer(k)\n    ci fine\nci fine\n\
         dist(longueur(d), somme, d[\"c1001\"], \"c1000\" in d)\n\
         quet f: dict[texte, texte] <- {{}}\nde i: entier <- 1 jusques a {remplacees}:\n    f[\"k\" + i] <- \"v\" + i\n    f.retirer(\"k\" + (i - 5))\nci fine\n\
         dist(f)\n\
         quet total: entier <- 0\nde i: entier <- 1 jusques a {petits}:\n\
         \x20   quet p: dict[texte, liste[entier]] <- {{\"a\": [i], \"b\": []}}\n    p[\"c\" + i] <- [i, 1]\n    p[\"a\"].ajouter(2)\n\
         \x20   quet n: entier <- longueur(p[\"a\"])\n    quet m: entier <- p.longueur()\n    total <- total + n + m\nci fine\ndist(total)\n");
    let (cles, remplacees, petits) = (200_000i64, 200_000i64, 30_000i64);
    let r = sans_runtime("dicts_charge", &source(cles, remplacees, petits));
    assert_eq!(r.code, Some(0), "{}", r.erreurs);
    let f: Vec<String> = (remplacees - 4..=remplacees).map(|i| format!("k{i}: \"v{i}\"")).collect();
    assert_eq!(r.sortie, format!("{} {} 1001 faux\n{{{}}}\n{}\n", cles - cles / 1000, cles * (cles + 1) / 2, f.join(", "), petits * 5));
    let d = dossier("n4_charge_dicts");
    std::fs::write(d.join("prog.fari"), source(cles, remplacees, petits)).unwrap();
    compiler_n4(&d);
    if windows() {
        exporter("n4_charge_dicts", &d, "charge", &r);
        let s = compiler_avec(&d, &["--socle"], "prog_socle");
        assert!(s.status.success(), "{}", texte(&s.stderr));
        exporter_exe("socle_charge_dicts", &d, "prog_socle", "charge", &r);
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
    textes_verifies("dicts_charge_instrumente", &source(3_000, 3_000, 1_000));
}

/// Des dictionnaires à travers un module (`querre`).
#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_dicts_module() {
    if !niveau_4() {
        return;
    }
    let d = dossier("n4_dicts_module");
    std::fs::write(d.join("outils.fari"), "quet table: dict[texte, texte] <- {\"a\": \"x\" * 2}\n\
        savir ajoute(d: dict[texte, texte], k: texte) rend dict[texte, texte]:\n    d[k] <- table.obtenir(k, \"?\")\n    rendre d\nci fine\n\
        savir toute() rend dict[texte, texte]:\n    rendre table\nci fine\n").unwrap();
    std::fs::write(d.join("prog.fari"), "querre \"outils\"\nquet m: dict[texte, texte] <- ajoute({\"z\": \"z\"}, \"a\")\n\
        dist(m, toute())\ntable[\"b\"] <- \"y\"\ndist(table, toute(), ajoute(m, \"b\"), ajoute({}, \"c\"))\n").unwrap();
    compiler_n4(&d);
    let interprete = executer(Command::new(FARI).arg("prog.fari").current_dir(&d));
    assert_eq!(interprete.sortie, "{z: \"z\", a: \"xx\"} {a: \"xx\"}\n\
        {a: \"xx\", b: \"y\"} {a: \"xx\", b: \"y\"} {z: \"z\", a: \"xx\", b: \"y\"} {c: \"?\"}\n", "{}", interprete.erreurs);
    compiler_instrumente(&d, "1", "prog_i");
    if lancable() {
        assert_eq!(executer(natif(d.join(exe("prog"))).current_dir(&d)), interprete);
        assert_eq!(executer(natif(d.join(exe("prog_i"))).current_dir(&d)), interprete);
    }
}
