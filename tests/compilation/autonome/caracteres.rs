//! Niveau 4 : les caractères des textes sans runtime — index (`t[i]`),
//! tranches avec pas, `in`, parcours (`por cadhuna c in t`) et remplacement
//! d'un caractère (`t[i] <- x`) : comparés à l'interpréteur et au socle,
//! instrumentés (fuites, doubles libérations), textes partagés, erreurs,
//! programmes au hasard et charge.

use super::textes::textes_verifies;
use super::*;

/// Chaque opération et ses cas limites : caractères de 1 à 4 octets, index
/// négatifs, bornes absentes, hors du texte ou croisées, pas de 2, 3, -1,
/// -2, 4 et extrêmes, texte vide, `in` avec un texte, un nombre ou un
/// booléen à gauche (et un motif long), parcours avec `avant` et `cessar`,
/// texte changé pendant son parcours, boucles imbriquées, texte temporaire,
/// `rendre` dans un parcours, remplacements par un texte plus long, vide,
/// un nombre, un booléen, `t[i][j] <- …`, copie du niveau principal changée
/// dans une fonction.
const CARACTERES: &str = r#"quet t <- "Hé, ça va ? 日本語 😀 ok"
quet vide <- ""
quet un <- "a"
quet m: entier <- -1
quet grand: entier <- 9223372036854775807
quet petit: entier <- -9223372036854775807
petit <- petit - 1
quet n: entier <- longueur(t)
dist(t[1], t[2], t[5], t[13], t[17], t[-1], t[-4], t[n], t[-n], un[1], un[-1])
dist(t[1..3], t[..2], t[-3..], t[..], t[3..3], t[4..3], t[0..2], t[-99..2], t[2..99], t[n..], t[..-n])
dist(t[.. pas 2], t[.. pas 3], t[.. pas m], t[1..-1 pas -2], t[-1..1 pas -2], t[2..-2 pas 4], t[.. pas grand], t[.. pas petit])
dist("[" + vide[.. pas 2] + vide[.. pas m] + "]", un[.. pas m], un[1..1], un[2..], t[-2..-1], t[-2..-3])
dist("ça" in t, "日本" in t, "😀 ok" in t, "x" in t, "" in t, "" in vide, "a" in vide, 1 in "a1b", 2.5 in "x2.5y", vrai in "est vrai", faux in "vrai")
dist("ok" non in t, "zz" non in t, t in t, (t + "!") in t, 0 in "10", "日" in t[..13], "日" in t[..12])
quet aa <- "a" * 3000 + "b"
dist(("a" * 1000 + "b") in aa, ("a" * 1000 + "c") in aa, ("b" + "a") in aa, aa[-1] in aa, aa in aa[2..])
quet compte: entier <- 0
quet envers <- ""
por cadhuna c in t:
    si c = " ":
        avant
    ci fine
    si c = "😀":
        cessar
    ci fine
    envers <- c + envers
    compte <- compte + 1
ci fine
dist(compte, envers)
por cadhuna c in vide:
    dist("jamais")
ci fine
quet s <- "abc"
por cadhuna c in s:
    s <- s + c
    s[1] <- "Z"
ci fine
dist(s)
quet paires <- ""
por cadhuna x in "ab":
    por cadhuna y in "é😀":
        x <- x + y
        paires <- paires + x + ","
    ci fine
ci fine
dist(paires)
quet n2: entier <- 0
por cadhuna c in t * 3 + "日":
    si c = "日":
        n2 <- n2 + 1
    ci fine
ci fine
dist(n2)
quet lettres <- ""
de i <- 1 jusques a longueur(un + "bcd"):
    lettres <- lettres + (un + "bcd")[i] + "."
ci fine
dist(lettres)
savir premier(p: texte) rend texte:
    por cadhuna c in p:
        rendre c
    ci fine
    rendre "rien"
ci fine
savir compter(p: texte, x: texte) rend entier:
    quet k: entier <- 0
    por cadhuna c in p:
        si c = x:
            k <- k + 1
        ci fine
    ci fine
    rendre k
ci fine
savir masquer(p: texte, k: entier) rend texte:
    quet i: entier <- 1
    in quant i <= k:
        p[i] <- "*"
        i <- i + 1
    ci fine
    rendre p
ci fine
dist(premier(t), premier(vide), compter(t, "a"), compter("😀😀x😀", "😀"), masquer(t, 3), t)
quet u <- t
u[1] <- "J"
u[-1] <- "K!"
u[2] <- ""
u[3] <- 42
u[4] <- 2.5
u[5] <- vrai
u[-2] <- u[1]
dist(u, t)
quet w: texte <- "日本"
w[1] <- "Nihon "
w[-1][1] <- "ho"
dist(w)
quet seul <- "x"
seul[1] <- ""
dist("[" + seul + "]", longueur(seul))
savir globale():
    t[1] <- "G"
    dist(t[1..3])
ci fine
globale()
dist(t[1..3])
"#;

#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_textes_caracteres() {
    if !niveau_4() {
        return;
    }
    let r = textes_verifies("caracteres", CARACTERES);
    assert_eq!(r.code, Some(0), "{}", r.erreurs);
    let lignes: Vec<&str> = r.sortie.lines().collect();
    assert_eq!(lignes, [
        "H é ç 日 😀 k 😀 k H a a",
        "Hé, Hé  ok Hé, ça va ? 日本語 😀 ok ,  Hé Hé é, ça va ? 日本語 😀 ok k H",
        "H,ç a?日語😀o H   日 o ko 😀 語本日 ? av aç ,éH k  本  va é  éa 本  H k",
        "[] a a  ok ",
        "vrai vrai vrai faux vrai vrai faux vrai vrai vrai faux",
        "faux vrai vrai faux vrai vrai faux",
        "vrai faux faux vrai faux",
        "11 語本日?avaç,éH",
        "Zbcabc",
        "aé,aé😀,bé,bé😀,",
        "4",
        "a.b.c.d.",
        "H rien 2 3 *** ça va ? 日本語 😀 ok Hé, ça va ? 日本語 😀 ok",
        "J,42vrai5ça va ? 日本語 😀 oJ! Hé, ça va ? 日本語 😀 ok",
        "Nihon ho",
        "[] 0",
        "Gé,",
        "Hé,",
    ]);
}

/// `t[i] <- x` sur un texte partagé : copie dans une variable, argument
/// (changé dans la fonction, puis dans un parcours de lui-même), copie du
/// niveau principal dans une fonction (qui la lit ou la change), `t[i][j]`,
/// texte changé pendant son parcours par une copie. Les autres copies ne
/// changent jamais, comme dans l'interpréteur ; le programme instrumenté le
/// vérifie aussi (aucune fuite, aucune double libération).
const PARTAGES: &str = r#"quet g <- "abc"
quet copie <- g
copie[1] <- "X"
dist(g, copie)
savir arg(p: texte) rend texte:
    p[2] <- "YY"
    p[-1] <- p
    rendre p
ci fine
dist(arg(g), g)
quet r <- arg(copie)
dist(r, copie)
savir globale() rend texte:
    quet h <- g
    h[3] <- "Z"
    rendre h + g
ci fine
dist(globale(), g)
savir ecrit():
    g[1] <- "W"
    dist(g)
ci fine
ecrit()
dist(g)
quet l <- g
l[1][1] <- "QR"
dist(l, g)
quet x <- g
quet y <- x
por cadhuna c in x:
    x[1] <- c + c
    y[-1] <- x
ci fine
dist(x, y, g)
savir boucle(p: texte) rend texte:
    por cadhuna c in p:
        p[1] <- c
    ci fine
    rendre p
ci fine
quet z <- "日本😀"
dist(boucle(z), z)
savir voir() rend texte:
    rendre g[1..2]
ci fine
dist(voir())
g[1] <- "N"
dist(voir(), g)
"#;

#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_textes_partages() {
    if !niveau_4() {
        return;
    }
    let r = textes_verifies("partages", PARTAGES);
    assert_eq!(r.code, Some(0), "{}", r.erreurs);
    let lignes: Vec<&str> = r.sortie.lines().collect();
    assert_eq!(lignes, [
        "abc Xbc",
        "aYYaYYc abc",
        "XYYXYYc Xbc",
        "abZabc abc",
        "Wbc",
        "abc",
        "QRbc abc",
        "ccbabc abaabbbabccbabc abc",
        "😀本😀 日本😀",
        "ab",
        "ab Nbc",
    ]);
}

/// Erreurs : index hors bornes (positif, négatif, 0, extrêmes ; en écriture,
/// avec la longueur en caractères), pas nul, et des erreurs au milieu d'un
/// parcours ou d'une fonction qui parcourt un texte : la même erreur, à la
/// même ligne, et rien de perdu (le programme instrumenté le vérifie).
#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_textes_caracteres_erreurs() {
    if !niveau_4() {
        return;
    }
    let fonctions = "savir div(x: entier) rend texte:\n    quet q: entier <- 10 // x\n    rendre \"q\" * q\nci fine\n";
    for (nom, suite, message) in [
        ("index", "quet t <- \"日本\"\nquet i: entier <- 3\ndist(t[1])\ndist(t[i])\n", "Ligne 8 — Index 3 hors bornes.\n"),
        ("index_negatif", "quet t <- \"日本\"\nquet i: entier <- -3\ndist(t[i])\n", "Ligne 7 — Index -3 hors bornes.\n"),
        ("index_zero", "quet t <- \"a\"\ndist(t[0])\n", "Ligne 6 — Index 0 hors bornes.\n"),
        ("index_min", "quet t <- \"a\"\nquet i: entier <- -9223372036854775807\ni <- i - 1\ndist(t[i])\n",
            "Ligne 8 — Index -9223372036854775808 hors bornes.\n"),
        ("index_max", "quet t <- \"a\"\nquet i: entier <- 9223372036854775807\ndist(t[i])\n", "Ligne 7 — Index 9223372036854775807 hors bornes.\n"),
        ("ecriture", "quet t <- \"é😀\"\nquet i: entier <- 3\nt[i] <- \"x\"\n", "Ligne 7 — Index 3 hors bornes (longueur 2).\n"),
        ("ecriture_negative", "quet t <- \"é😀\"\nquet i: entier <- -3\nt[i] <- \"x\"\n", "Ligne 7 — Index -3 hors bornes (longueur 2).\n"),
        ("ecriture_vide", "quet t <- \"\"\nt[1] <- \"x\"\n", "Ligne 6 — Index 1 hors bornes (longueur 0).\n"),
        ("pas_nul", "quet t <- \"abc\"\nquet p: entier <- 0\ndist(t[.. pas p])\n", "Ligne 7 — Tranche: le pas ne peut pas être zéro.\n"),
        ("parcours", "quet t <- \"abc\"\nquet k: entier <- 2\npor cadhuna c in t:\n    dist(c * (10 // k))\n    k <- k - 1\nci fine\n",
            "Ligne 8 — Division entière par zéro.\n"),
        ("parcours_fonction", "quet t <- \"é日😀\"\nquet k: entier <- 2\npor cadhuna c in t + t:\n    quet u <- c + div(k)\n    dist(u)\n    k <- k - 1\nci fine\n",
            "Ligne 2 — Division entière par zéro.\n"),
        ("parcours_ecriture", "quet t <- \"abc\"\nquet i: entier <- 1\npor cadhuna c in t:\n    t[i * 2] <- c + c\n    i <- i + 1\n    dist(t)\nci fine\n",
            "Ligne 8 — Index 6 hors bornes (longueur 5).\n"),
        ("rendre_parcours", "savir f(p: texte) rend texte:\n    por cadhuna c in p:\n        si c = \"x\":\n            rendre c + div(0)\n        ci fine\n    ci fine\n    rendre p\nci fine\ndist(f(\"abc\"))\ndist(f(\"abxc\"))\n",
            "Ligne 2 — Division entière par zéro.\n"),
    ] {
        let r = textes_verifies(&format!("caracteres_erreur_{nom}"), &format!("{fonctions}{suite}"));
        assert_eq!(r.code, Some(1), "[{nom}] {}", r.erreurs);
        assert!(r.erreurs.ends_with(message), "[{nom}] {}", r.erreurs);
    }
}

/// Programmes au hasard (germe fixe) qui lisent des caractères et des
/// tranches, cherchent avec `in`, parcourent et remplacent des caractères
/// de textes courts aux caractères de 1 à 4 octets : chacun comparé à
/// l'interpréteur et au socle, puis instrumenté.
#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_textes_caracteres_au_hasard() {
    if !niveau_4() {
        return;
    }
    let mut germe: u64 = 0xca_7ac7e5;
    let mut hasard = move |n: usize| {
        germe = germe.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (germe >> 33) as usize % n
    };
    let morceaux = ["\"\"", "\"a\"", "\"é\"", "\"😀\"", "\"bc\"", "\"日本\"", "\"x😀y\""];
    let bornes = ["", "1", "2", "-1", "-2", "3", "0", "5", "-5", "k", "-k"];
    // Un pas négatif dans une variable : après « .. », « pas -1 » se lit
    // « (pas - 1) », la fin de la tranche.
    let pas = ["", " pas 2", " pas 3", " pas m1", " pas m2", " pas k + 1"];
    let (programmes, instructions) = if lancable() && std::env::var_os("FARI_TEST_LANCEUR").is_some() { (3, 60) } else { (10, 60) };
    for p in 0..programmes {
        let mut s = String::from(
            "quet v0 <- \"x\"\nquet v1 <- \"é😀a\"\nquet v2 <- \"日本語\"\nquet k: entier <- 2\nquet l: entier <- 0\nquet s <- \"\"\n\
             quet m1: entier <- -1\nquet m2: entier <- -2\n");
        for _ in 0..instructions {
            let terme = |h: &mut dyn FnMut(usize) -> usize| -> String {
                let v = h(3);
                match h(6) {
                    0 | 1 => morceaux[h(morceaux.len())].to_string(),
                    2 => format!("v{v}"),
                    3 => format!("v{v}[2..3]"),
                    4 => "k".to_string(),
                    _ => "(k > 3)".to_string(),
                }
            };
            let (a, b) = (hasard(3), hasard(3));
            match hasard(7) {
                0 | 1 => {
                    let (d, f) = (bornes[hasard(bornes.len())], bornes[hasard(bornes.len())]);
                    s.push_str(&format!("v{a} <- v{b}[{d}..{f}{}]\n", pas[hasard(pas.len())]));
                }
                2 => s.push_str(&format!("l <- longueur(v{a})\nsi l > 0:\n    dist(v{a}[k % l + 1], v{a}[-(k % l + 1)])\nci fine\n")),
                3 => s.push_str(&format!("l <- longueur(v{a})\nsi l > 0:\n    v{a}[(k * 3) % l + 1] <- {}\nci fine\n", terme(&mut hasard))),
                4 => s.push_str(&format!("dist({} in v{a}, {} non in v{b})\n", terme(&mut hasard), terme(&mut hasard))),
                5 => s.push_str(&format!(
                    "s <- \"\"\npor cadhuna c in v{a}:\n    si c = \"😀\":\n        avant\n    ci fine\n    s <- c + s\n    \
                     si longueur(s) > 30:\n        cessar\n    ci fine\nci fine\ndist(s)\n")),
                _ => s.push_str("k <- (k * 5 + 3) % 17\n"),
            }
            for v in 0..3 {
                s.push_str(&format!("si longueur(v{v}) > 40:\n    v{v} <- \"r\"\nci fine\n"));
            }
        }
        s.push_str("dist(v0, v1, v2, s)\n");
        let r = textes_verifies(&format!("caracteres_hasard_{p}"), &s);
        assert_eq!(r.code, Some(0), "[{p}] {}\n{s}", r.erreurs);
    }
}

/// Charge : le parcours d'un long texte aux caractères de 1 à 4 octets, des
/// centaines de milliers d'index, de tranches avec pas, de `in` et de
/// remplacements sur des textes neufs, un texte changé caractère par
/// caractère, et un `in` au motif long et presque partout présent, dans une
/// mémoire bornée (sous Linux, 64 Mo d'espace d'adresses ; sur le vrai
/// Windows, sous le plafond de la CI, avec la version socle). Puis le même
/// programme instrumenté, plus court.
#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_textes_caracteres_charge() {
    if !niveau_4() {
        return;
    }
    let source = |base: i64, tours: i64, ecritures: i64, motif: i64| r#"quet base <- "é日a😀" * BASE
quet n: entier <- 0
quet m: entier <- 0
por cadhuna c in base:
    si c = "😀":
        n <- n + 1
    ci fine
    m <- m + 1
ci fine
quet total: entier <- 0
quet i: entier <- 0
in quant i < TOURS:
    quet t <- "x" * (i % 50) + "é日" + i
    quet c <- t[-1]
    quet u <- t[2.. pas 2]
    si "日" in t:
        quet lu: entier <- longueur(u)
        total <- total + lu
    ci fine
    t[1] <- c + "!"
    quet lt: entier <- longueur(t)
    total <- total + lt
    i <- i + 1
ci fine
quet s <- "abc" * ECRITURES
i <- 1
in quant i <= ECRITURES:
    s[i] <- "é"
    i <- i + 1
ci fine
quet aa <- "a" * MOTIF * 100 + "b"
quet trouve <- ("a" * MOTIF + "b") in aa
quet absent <- ("a" * MOTIF + "c") in aa
dist(n, m, total, longueur(s), s[AVANT..APRES], trouve, absent, base[-4..])
"#
    .replace("BASE", &base.to_string())
    .replace("TOURS", &tours.to_string())
    .replace("ECRITURES", &ecritures.to_string())
    .replace("AVANT", &(ecritures - 1).to_string())
    .replace("APRES", &(ecritures + 2).to_string())
    .replace("MOTIF", &motif.to_string());
    let r = sans_runtime("caracteres_charge", &source(50000, 100000, 3000, 1000));
    assert_eq!(r.code, Some(0), "{}", r.erreurs);
    assert!(r.sortie.starts_with("50000 200000 ") && r.sortie.ends_with(" 9000 ééab vrai faux é日a😀\n"), "{}", r.sortie);
    let d = dossier("n4_caracteres_charge");
    std::fs::write(d.join("prog.fari"), source(50000, 100000, 3000, 1000)).unwrap();
    compiler_n4(&d);
    if windows() {
        exporter("n4_charge_caracteres", &d, "charge", &r);
        let s = compiler_avec(&d, &["--socle"], "prog_socle");
        assert!(s.status.success(), "{}", texte(&s.stderr));
        exporter_exe("socle_charge_caracteres", &d, "prog_socle", "charge", &r);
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
    textes_verifies("caracteres_charge_instrumente", &source(500, 2000, 300, 50));
}
