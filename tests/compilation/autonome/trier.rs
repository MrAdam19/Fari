//! Niveau 4 : `trier(l)` (une liste neuve) et `l.trier()` (sur place), des
//! quatre types d'éléments et des listes de listes — même ordre que
//! l'interpréteur (tri stable ; zéros signés et NaN, où l'ordre des
//! comparaisons compte), naissance à une place typée, lignes partagées :
//! comparés à l'interpréteur et au socle, instrumentés ; erreurs, refus,
//! programmes au hasard, charge.

use super::textes::textes_verifies;
use super::*;

/// Les listes d'entiers, de réels, de booléens et de textes.
const TRIS: &str = r#"quet l: liste[entier] <- [3, -1, 2, 9223372036854775807, 3, -9223372036854775807, 0]
quet r: liste[reel] <- [1.5, 0.0, 2.0, -0.0, -1e300, 0.0, 1e-5]
quet b: liste[bool] <- [vrai, faux, vrai, faux]
quet t: liste[texte] <- ["été", "a", "", "z", "ab", "Zèbre", "a\"b", "😀", "a", "abc" * 2]
quet v: liste[entier] <- []
quet a: liste[entier] <- trier(l)
a.ajouter(5)
dist(a, l)
dist(trier(r), sort(b), trier(t), trier(v), trier([]), trier([2, 1, 3]), trier(["b", "a"]), trier([1.5]))
dist(trier(l)[1], trier(l)[-1], longueur(trier(t)), trier(l)[2..3], trier([2, 1]) = [1, 2], 3 in trier(l))
dist(texte(trier(b)) + "!", "r = " + trier(r), trier(trier(t)) = trier(t), [9] + trier([2, 1]), trier([2, 1]) + [0], trier([2, 1]) * 2)
quet alias: liste[entier] <- l
l.trier()
dist(alias, l)
alias.ajouter(-5)
l.sort()
dist(alias, l)
t.trier()
r.sort()
b.trier()
v.trier()
dist(t, r, b, v)
[3, 1].trier()
savir tries(x: liste[texte]) rend liste[texte]:
    rendre trier(x)
ci fine
savir range(x: liste[entier]):
    x.trier()
ci fine
savir defaut(x: liste[entier] <- trier([3, 1, 2])) rend liste[entier]:
    x.ajouter(0)
    rendre x
ci fine
quet w: liste[texte] <- ["b" * 2, "a" * 3, "b"]
dist(tries(w), w, tries(["d", "c"]), tries(trier(w)), defaut(), defaut(), defaut(trier([8, 7])))
quet z: liste[entier] <- [2, 1]
range(z)
range(trier(z))
dist(z)
z <- trier([6, 5]) + z
z <- z + trier([4, 3])
dist(z, z + trier(z))
z <- trier(z) si longueur(z) > 2 autrement z
quet s: liste[entier] <- trier(z)[2..4]
quet c: liste[entier] <- trier(z).copier()
quet e: liste[texte] <- trier([])
e.ajouter("fin")
dist(z, s, c, e)
z.ajouter(1)
por cadhuna x in z:
    z.trier()
    dist(x)
ci fine
por cadhuna x in trier(z):
    z.ajouter(x)
ci fine
dist(z)
quet i: entier <- 0
in quant i < 3:
    w <- trier(w + [texte(i)])
    i <- i + 1
ci fine
dist(w)
"#;

/// Les listes de listes : les lignes comparées élément par élément puis par
/// la longueur, partagées et non copiées (deux lignes égales gardent leur
/// ordre), à deux et trois niveaux.
const LIGNES: &str = r#"quet m: liste[liste[entier]] <- [[3, 1], [2], [], [2, 5], [2], [1, 9, 9], [2, -5]]
quet seconde: liste[entier] <- m[2]
quet n: liste[liste[entier]] <- trier(m)
dist(n, m)
n[3].ajouter(100)
dist(n, m, seconde)
quet petite: liste[entier] <- trier(m)[2]
petite.ajouter(7)
dist(m, petite)
por cadhuna ligne in trier(m):
    ligne.ajouter(longueur(ligne))
ci fine
dist(m)
m.trier()
dist(m, m = n, trier(m) = m)
quet copie: liste[liste[entier]] <- trier(m).copier()
quet debut: liste[liste[entier]] <- trier(n)[1..2]
quet double: liste[liste[entier]] <- trier(m) + trier(n)
quet fois: liste[liste[entier]] <- trier(debut) * 2
quet branche: liste[liste[entier]] <- trier(m) si vrai autrement []
quet derniere: liste[entier] <- (trier(m) si longueur(m) > 2 autrement m)[-1]
quet autre: liste[entier] <- (trier(m) + trier(debut))[1]
quet encore: liste[entier] <- trier(trier(m)[..])[2]
debut[1].ajouter(42)
derniere.ajouter(43)
autre.ajouter(44)
encore.ajouter(45)
dist(copie, debut, longueur(double), fois, branche)
dist(m, trier([[2], [1, 5], []]), trier([[2, 1]])[1], trier([[], []]))
quet k: liste[liste[entier]] <- copie_profonde(trier([[2], [1]]))
k.ajouter(trier([9, 8]))
k[1] <- trier([7, 6])
k.inserer(1, trier([5, 4]))
k <- trier(k) + [trier([1, 0])]
dist(k)
quet t: liste[liste[texte]] <- [["b"], ["a", "z" * 2], ["a"], [], ["é"], ["a", ""]]
t.trier()
dist(t, trier(t)[-1])
quet r: liste[liste[reel]] <- [[0.0, 2.0], [-0.0, 1.0], [0.0], [-0.0], [-1.5]]
quet b: liste[liste[bool]] <- [[vrai], [faux, vrai], [faux], [vrai, faux]]
dist(trier(r), trier(b))
quet c: liste[liste[liste[entier]]] <- [[[2], [1]], [[2]], [], [[1, 1], [0]], [[1], [5]], [[2], [0]]]
quet d: liste[liste[liste[entier]]] <- trier(c)
d[2][1].ajouter(9)
dist(d, c)
d[-1].trier()
c.trier()
dist(d, c, trier(c)[1], trier(c[2]))
quet g: liste[liste[liste[texte]]] <- [[["b"], ["a"]], [["b"]], [["a", "c"]], [["a"], ["z"]]]
g.trier()
dist(g)
quet p: liste[entier] <- [1]
quet q: liste[liste[entier]] <- [p, p, [0]] * 2
q.trier()
p.ajouter(2)
dist(q)
"#;

#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_trier() {
    if !niveau_4() {
        return;
    }
    let r = textes_verifies("trier", TRIS);
    assert_eq!(r.code, Some(0), "{}", r.erreurs);
    let lignes: Vec<&str> = r.sortie.lines().collect();
    assert_eq!(lignes[0], "[-9223372036854775807, -1, 0, 2, 3, 3, 9223372036854775807, 5] \
        [3, -1, 2, 9223372036854775807, 3, -9223372036854775807, 0]");
    // Stable : les zéros, égaux, gardent leur ordre.
    assert!(lignes[1].contains(", 0.0, -0.0, 0.0, "), "{}", lignes[1]);
    assert!(lignes[1].contains("[\"\", \"Zèbre\", \"a\", \"a\", \"a\\\"b\", \"ab\", \"abcabc\", \"z\", \"été\", \"😀\"]"), "{}", lignes[1]);
}

#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_trier_listes_de_listes() {
    if !niveau_4() {
        return;
    }
    let r = textes_verifies("trier_lignes", LIGNES);
    assert_eq!(r.code, Some(0), "{}", r.erreurs);
    let lignes: Vec<&str> = r.sortie.lines().collect();
    assert_eq!(lignes[0], "[[], [1, 9, 9], [2], [2], [2, -5], [2, 5], [3, 1]] [[3, 1], [2], [], [2, 5], [2], [1, 9, 9], [2, -5]]");
    // La première des deux lignes `[2]` reste la première.
    assert!(lignes[1].ends_with(" [2, 100]"), "{}", lignes[1]);
}

/// Des fonctions et une variable du programme qui s'appellent `trier` ou
/// `sort` passent avant les prédéfinies.
#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_trier_noms_du_programme() {
    if !niveau_4() {
        return;
    }
    let r = textes_verifies("trier_noms", "savir trier(l: liste[entier]) rend liste[entier]:\n    rendre l + [7]\nci fine\n\
        quet a: liste[entier] <- trier([3, 1])\ndist(a, trier(a))\na.trier()\ndist(a, sort([2, 1]))\n");
    assert_eq!(r.sortie, "[3, 1, 7] [3, 1, 7, 7]\n[1, 3, 7] [1, 2]\n");
}

/// Un NaN n'est ni inférieur ni supérieur à rien : le résultat dépend de
/// l'ordre des comparaisons, le même que celui de l'interpréteur.
#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_trier_nan() {
    if !niveau_4() {
        return;
    }
    let r = textes_verifies("trier_nan", "quet z <- 1e308 * 10.0\nquet n <- z - z\n\
        quet l: liste[reel] <- [3.0, n, 1.0, z, 2.0, n, -z, 0.5, n, -1.0, 4.0]\n\
        dist(trier(l), trier([n, 2.0, 1.0]), trier([2.0, 1.0, n]), trier([2.0, n, 1.0]))\n\
        quet m: liste[liste[reel]] <- [[n, 2.0], [1.0], [n], [n, 1.0], [0.0, n], [0.0]]\n\
        dist(trier(m))\nm.trier()\nl.trier()\nl.trier()\ndist(m, l)\n");
    assert_eq!(r.code, Some(0), "{}", r.erreurs);
    // Un tri qui rangerait les NaN d'un côté donnerait autre chose.
    assert!(r.sortie.contains("[2.0, NaN, 1.0]"), "{}", r.sortie);
}

/// Erreurs pendant que des listes triées, neuves, sont vivantes : le message
/// de l'interpréteur, et rien ne fuit.
#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_trier_erreurs() {
    if !niveau_4() {
        return;
    }
    let debut = "quet t: liste[texte] <- [\"b\" * 2, \"a\" * 3]\nquet m: liste[liste[texte]] <- [t, [\"a\" * 2]]\n\
        savir f(l: liste[texte]) rend texte:\n    quet s: liste[texte] <- trier(l)\n    quet n: entier <- longueur(s)\n    rendre s[n + 1]\nci fine\n";
    for (nom, suite, attendu) in [
        ("index", "dist(trier(t)[3])\n", "Ligne 8 — Index 3 hors bornes."),
        ("ligne", "dist(trier(m)[1][5])\n", "Ligne 8 — Index 5 hors bornes."),
        ("fonction", "dist(trier(t) + [f(trier(t) + [\"c\" * 2])])\n", "Ligne 6 — Index 4 hors bornes."),
        ("pop", "dist(trier(m)[-1].pop(9))\n", "Ligne 8 — pop(): indice 9 hors limites (liste de 2 élément(s))."),
        ("parcours", "por cadhuna l in trier(m):\n    l.trier()\n    dist(l, l[2])\nci fine\n", "Ligne 10 — Index 2 hors bornes."),
    ] {
        let r = textes_verifies(&format!("trier_erreur_{nom}"), &format!("{debut}{suite}"));
        assert_eq!(r.code, Some(1), "[{nom}] {r:?}");
        assert!(r.erreurs.contains(attendu), "[{nom}] {}", r.erreurs);
    }
}

/// Les autres formes sont refusées, à leur ligne, avec la raison ; le mode
/// automatique prend alors le socle, qui fait comme l'interpréteur.
#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_trier_refus() {
    if !niveau_4() {
        return;
    }
    let l = "quet l: liste[entier] <- [2, 1]\n";
    let cas: &[(&str, String, &str)] = &[
        ("cle", format!("{l}savir cle(x: entier) rend entier:\n    rendre -x\nci fine\ndist(trier(l, cle))\n"),
            "Ligne 2 — « cle » est employée comme valeur"),
        ("cle_anonyme", format!("{l}dist(trier(l, savir(x): -x))\n"), "Ligne 2 — « trier » avec 2 arguments : sans runtime, il en faut un seul (la liste)."),
        ("second", format!("{l}dist(sort(l, vrai))\n"), "Ligne 2 — « sort » avec 2 arguments"),
        ("aucun", "dist(trier())\n".into(), "Ligne 1 — « trier » avec 0 argument : sans runtime, il en faut un seul (la liste)."),
        ("texte", "dist(trier(\"abc\"))\n".into(), "Ligne 1 — « trier » d'un « texte » (seule une liste se trie) : pas encore pris en charge sans runtime (niveau 4)."),
        ("entier", "dist(1)\nquet t: liste[texte] <- trier(5)\n".into(), "Ligne 2 — « trier » d'un « entier » (seule une liste se trie)"),
        ("melee", "dist(trier([1, \"a\"]))\n".into(), "Ligne 1 — une liste qui mêle des « entier » et des « texte »"),
        ("nombres_meles", "dist(trier([2, 1.5]))\n".into(), "Ligne 1 — une liste qui mêle des « entier » et des « reel »"),
        ("rangee", format!("{l}quet u <- trier(l)\nu.ajouter(\"a\")\ndist(u)\n"), "Ligne 2 — « u » reçoit une liste sans type d'éléments"),
        ("autre_type", "quet r: liste[reel] <- trier([2, 1])\n".into(), "Ligne 1 — une liste d'éléments « entier » là où « liste[reel] » est attendue"),
        ("lignes_sans_type", "quet m: liste[liste[entier]] <- trier([[2], [1]])\n".into(),
            "Ligne 1 — une liste de listes neuve dont les lignes ne le sont pas (tranche, « copier() » ou « trier » d'une liste sans type)"),
        ("ligne_sans_type", "quet r: liste[entier] <- trier([[2], [1]])[1]\n".into(), "Ligne 1 — une liste sans type d'éléments là où « liste[entier] »"),
        ("branche_sans_type", format!("{l}quet m: liste[liste[entier]] <- [l]\nquet r: liste[entier] <- (trier(m) si faux autrement [[3]])[1]\n"),
            "Ligne 3 — une liste sans type d'éléments là où « liste[entier] »"),
        ("lignes_rangees", format!("{l}quet m: liste[liste[entier]] <- [l]\nquet u <- trier(m)\nu.ajouter(3)\ndist(u)\n"),
            "Ligne 3 — « u » reçoit une liste sans type d'éléments"),
        ("methode_argument", format!("{l}l.trier(1)\ndist(l)\n"), "Ligne 2 — « trier » avec 1 argument : sans runtime, il n'en faut aucun."),
        ("methode_valeur", format!("{l}dist(l.trier())\n"), "Ligne 2 — la valeur de « trier », qui ne rend rien (nul)"),
        ("trier_par", format!("{l}dist(trier_par(l, savir(x): -x))\n"), "Ligne 2 — la fonction prédéfinie « trier_par »"),
    ];
    for (nom, source, attendu) in cas {
        let c = ir_autonome(&format!("refus_trier_{nom}"), source);
        let e = texte(&c.stderr);
        assert_eq!(c.status.code(), Some(1), "[{nom}] devait être refusé : {e}");
        assert!(e.starts_with("✦ Compilation impossible sans runtime — [prog.fari] "), "[{nom}] {e}");
        assert!(e.contains(attendu), "[{nom}] attendu « {attendu} », reçu :\n{e}");
        let r = deux_fois(&format!("socle_trier_{nom}"), source);
        let erreur = match *nom {
            "aucun" => "trier(): argument requis.",
            "texte" | "entier" => "trier(): liste requise.",
            "melee" => "Comparaison '<' invalide entre texte et entier",
            "autre_type" | "lignes_sans_type" | "ligne_sans_type" | "branche_sans_type" => "attendu",
            _ => "",
        };
        assert_eq!(r.code, Some(i32::from(!erreur.is_empty())), "[{nom}] {r:?}");
        assert!(r.erreurs.contains(erreur), "[{nom}] {}", r.erreurs);
    }
}

/// Programme qui trie des listes au hasard de chaque longueur de 0 à 33 :
/// réels (dont NaN, infinis et zéros signés), entiers, booléens et textes
/// avec beaucoup d'égaux, puis leurs listes de listes.
fn programme_de_tris(graine: u64) -> String {
    let mut h = Hasard(graine);
    let mut p = String::from("quet z <- 1e308 * 10.0\nquet n <- z - z\n");
    let reels = ["n", "z", "-z", "0.0", "-0.0", "1.5", "-2.0", "1e-300", "3.0", "7.25"];
    let textes = ["\"\"", "\"a\"", "\"ab\"", "\"é\"", "\"b\"", "\"Z\"", "\"😀\"", "\"a\" * 9"];
    let mut element = |genre: usize| -> String {
        let k = h.suivant();
        match genre {
            0 => reels[(k % 10) as usize].to_string(),
            1 => ((k % 9) as i64 - 4).to_string(),
            2 => if k.is_multiple_of(2) { "vrai".into() } else { "faux".into() },
            _ => textes[(k % 8) as usize].to_string(),
        }
    };
    let mut tailles = Hasard(graine ^ 0x5bd1_e995);
    for (genre, t) in ["reel", "entier", "bool", "texte"].iter().enumerate() {
        for longueur in 0..=33 {
            let e: Vec<String> = (0..longueur).map(|_| element(genre)).collect();
            p.push_str(&format!("quet {t}_{longueur}: liste[{t}] <- [{}]\ndist(trier({t}_{longueur}))\n{t}_{longueur}.trier()\ndist({t}_{longueur})\n", e.join(", ")));
        }
        for essai in 0..6 {
            let lignes: Vec<String> = (0..tailles.suivant() % 14)
                .map(|_| {
                    let e: Vec<String> = (0..tailles.suivant() % 4).map(|_| element(genre)).collect();
                    format!("[{}]", e.join(", "))
                })
                .collect();
            p.push_str(&format!("quet m_{t}_{essai}: liste[liste[{t}]] <- [{}]\ndist(trier(m_{t}_{essai}))\n", lignes.join(", ")));
            p.push_str(&format!("quet c_{t}_{essai}: liste[liste[liste[{t}]]] <- [m_{t}_{essai}, trier(m_{t}_{essai}), [], m_{t}_{essai}[..2]]\nc_{t}_{essai}.trier()\ndist(c_{t}_{essai})\n"));
        }
    }
    p
}

#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_trier_au_hasard() {
    if !niveau_4() {
        return;
    }
    for graine in 1..=2u64 {
        let source = programme_de_tris(graine.wrapping_mul(0x9e37_79b9_7f4a_7c15));
        let r = interprete_et_autonome(&format!("trier_hasard_{graine}"), &source);
        assert_eq!(r.code, Some(0), "{}", r.erreurs);
        assert_eq!(r.sortie.lines().count(), 4 * (34 * 2 + 6 * 2));
        assert!(r.sortie.contains("NaN"));
    }
}

/// Charge : 200 000 entiers et 50 000 textes triés, puis des milliers de
/// petites listes triées et lâchées, dans une mémoire bornée (sous Linux,
/// 64 Mo d'espace d'adresses). Puis le même programme instrumenté, plus
/// court.
#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_trier_charge() {
    if !niveau_4() {
        return;
    }
    let source = |n: i64, q: i64, petites: i64| format!(
        "quet l: liste[entier] <- []\nquet t: liste[texte] <- []\nquet x: entier <- 12345\nquet i: entier <- 0\n\
         in quant i < {n}:\n    x <- (x * 1103515245 + 12345) % 2147483648\n    l.ajouter(x)\n\
         \x20   si i < {q}:\n        t.ajouter(texte(x))\n    ci fine\n    i <- i + 1\nci fine\n\
         quet s: liste[entier] <- trier(l)\nl.trier()\nt.trier()\nquet bon: bool <- s = l\n\
         quet avant: entier <- -1\npor cadhuna v in s:\n    si v < avant:\n        bon <- faux\n    ci fine\n    avant <- v\nci fine\n\
         quet a: texte <- \"\"\npor cadhuna v in t:\n    si v < a:\n        bon <- faux\n    ci fine\n    a <- v\nci fine\n\
         dist(bon, longueur(s), longueur(t), s[1], s[-1], t[1], t[-1])\n\
         quet total: entier <- 0\ni <- 0\n\
         in quant i < {petites}:\n    quet m: liste[liste[entier]] <- [[i % 7, 1], [3], [i % 5]]\n    m.trier()\n\
         \x20   quet p: liste[entier] <- trier(m)[1]\n    quet k: entier <- p[1]\n    total <- total + k\n    i <- i + 1\nci fine\n\
         dist(total)\n");
    let r = sans_runtime("trier_charge", &source(200_000, 50_000, 30_000));
    assert_eq!(r.code, Some(0), "{}", r.erreurs);
    let total: i64 = (0..30_000i64).map(|i| 3.min(i % 5).min(i % 7)).sum();
    assert!(r.sortie.starts_with("vrai 200000 50000 ") && r.sortie.ends_with(&format!("\n{total}\n")), "{}", r.sortie);
    if lancable() && linux() && std::env::var_os("FARI_TEST_LANCEUR").is_none() {
        let d = dossier("n4_charge_trier");
        std::fs::write(d.join("prog.fari"), source(200_000, 50_000, 30_000)).unwrap();
        compiler_n4(&d);
        let o = Command::new("sh")
            .args(["-c", "ulimit -v 65536 && exec ./prog"])
            .current_dir(&d)
            .stdin(Stdio::null())
            .output()
            .unwrap();
        assert_eq!(texte(&o.stdout), r.sortie, "{}", texte(&o.stderr));
        assert!(o.status.success());
    }
    textes_verifies("trier_charge_instrumente", &source(3_000, 800, 500));
}
