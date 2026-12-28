//! Calcul direct sur un entier lu dans une liste ou un dictionnaire : le
//! message qui le refuse propose la variable typée à écrire, avec le code
//! du programme.

use super::textes::textes_verifies;
use super::*;

/// Les morceaux « … » d'un message, dans l'ordre.
fn cites(message: &str) -> Vec<&str> {
    message.split("« ").skip(1).map(|m| m.split_once(" »").expect("un « fermé").0).collect()
}

/// Corrige `source` comme le message le dit : la ligne fautive est précédée
/// de la variable typée, puis l'affectation proposée la remplace, ou
/// « lu » y devient la variable (une seule fois pour `pop`, qui change la
/// liste ; seulement dans la valeur si le résultat est à ranger).
fn suivre_le_conseil(source: &str, message: &str) -> String {
    let ligne: usize = message.split_once("Ligne ").unwrap().1.split(' ').next().unwrap().parse().unwrap();
    let (lu, declaration, suite, rangee) = match cites(message)[..] {
        [lu, declaration, suite] => (lu, declaration, suite, None),
        [lu, declaration, suite, rangee] => (lu, declaration, suite, Some(rangee)),
        _ => panic!("trois ou quatre morceaux attendus : {message}"),
    };
    let mut lignes: Vec<String> = source.lines().map(str::to_string).collect();
    let fautive = &lignes[ligne - 1];
    let marge = &fautive[..fautive.len() - fautive.trim_start().len()];
    let corrigee = if suite.contains(" <- ") {
        format!("{marge}{suite}")
    } else if let Some(r) = rangee {
        let (_, valeur) = fautive.split_once(" <- ").unwrap();
        format!("{marge}{}", r.replace('…', &valeur.replace(lu, suite)))
    } else {
        fautive.replacen(lu, suite, if lu.contains(".pop(") { 1 } else { usize::MAX })
    };
    lignes[ligne - 1] = format!("{marge}{declaration}\n{corrigee}");
    lignes.join("\n") + "\n"
}

/// Suivi à la lettre, le conseil mène à un programme qui se compile sans
/// runtime et fait ce que le programme de départ fait interprété.
#[test]
#[cfg_attr(fari_test_macos, ignore = "niveau 4 : pas encore pour macOS")]
fn autonome_conseils_suivis() {
    let d = "quet scores: dict[texte, entier] <- {\"ana\": 3, \"bo\": 5}\n";
    let l = "quet l: liste[entier] <- [4, 5, 6]\n";
    // Programme, premier message, nombre de conseils à suivre.
    let cas: &[(&str, String, &str, usize)] = &[
        ("compose", format!("{d}scores[\"ana\"] +<- 1\ndist(scores)\n"),
            "Ligne 2 — calcul sur « scores[\"ana\"] », valeur d'un dictionnaire : c'est un entier sans type (sans limite). \
             Passez par une variable typée : « quet n: entier <- scores[\"ana\"] », puis écrivez « scores[\"ana\"] <- n + 1 ».", 1),
        ("valeur", format!("{d}dist(scores[\"ana\"] * 2)\n"),
            "Ligne 2 — calcul sur « scores[\"ana\"] », valeur d'un dictionnaire : c'est un entier sans type (sans limite). \
             Passez par une variable typée : « quet n: entier <- scores[\"ana\"] », puis calculez avec « n ».", 1),
        ("inverse", format!("{d}scores[\"bo\"] <- 10 - scores[\"bo\"]\ndist(scores)\n"), "puis écrivez « scores[\"bo\"] <- 10 - n ».", 1),
        ("carre", format!("{d}scores[\"bo\"] *<- scores[\"bo\"]\ndist(scores)\n"), "puis écrivez « scores[\"bo\"] <- n * n ».", 1),
        ("long", format!("{d}scores[\"bo\"] <- scores[\"bo\"] * 2 + 1\ndist(scores)\n"),
            "puis calculez avec « n » et rangez le résultat (« scores[\"bo\"] <- … »).", 1),
        ("autre_place", format!("{d}scores[\"bo\"] <- scores[\"ana\"] + 1\ndist(scores)\n"), "« quet n: entier <- scores[\"ana\"] », puis calculez avec « n ».", 1),
        ("obtenir", format!("{d}dist(scores.obtenir(\"cy\", 0) + 1)\n"), "calcul sur « scores.obtenir(\"cy\", 0) », valeur d'un dictionnaire", 1),
        ("cle_variable", format!("{d}por cadhuna k in scores.cles():\n    scores[k] +<- 1\nci fine\ndist(scores)\n"),
            "Ligne 3 — calcul sur « scores[k] », valeur d'un dictionnaire : c'est un entier sans type (sans limite). Passez par \
             une variable typée : « quet n: entier <- scores[k] », puis écrivez « scores[k] <- n + 1 ».", 1),
        ("deux", format!("{d}dist(scores[\"ana\"] + scores[\"bo\"])\n"), "calcul sur « scores[\"ana\"] »", 2),
        // « n » est pris, par une variable, un paramètre ou une fonction.
        ("nom_pris", format!("{d}quet n: entier <- 7\nscores[\"ana\"] +<- n\ndist(scores, n)\n"),
            "« quet k: entier <- scores[\"ana\"] », puis écrivez « scores[\"ana\"] <- k + n ».", 1),
        ("noms_pris", format!("{d}savir n(k: entier) rend entier:\n    rendre k\nci fine\ndist(n(2), scores[\"ana\"] + 1)\n"),
            "« quet m: entier <- scores[\"ana\"] », puis calculez avec « m ».", 1),
        ("element", format!("{l}l[1] +<- 1\nl[-1] -<- 2\ndist(l)\n"),
            "Ligne 2 — calcul sur « l[1] », élément d'une liste : c'est un entier sans type (sans limite). Passez par une \
             variable typée : « quet n: entier <- l[1] », puis écrivez « l[1] <- n + 1 ».", 2),
        ("index_calcule", format!("{l}de i: entier <- 1 jusques a 2:\n    l[i] <- l[i + 1] * 2\nci fine\ndist(l)\n"),
            "calcul sur « l[i + 1] », élément d'une liste", 1),
        ("imbriquee", "quet m: liste[liste[entier]] <- [[1, 2], [3]]\nm[1][2] *<- 3\ndist(m)\n".into(),
            "« quet n: entier <- m[1][2] », puis écrivez « m[1][2] <- n * 3 ».", 1),
        ("pop", format!("{l}dist(l.pop() - l.pop())\n"), "calcul sur « l.pop() », élément d'une liste", 2),
        ("oppose", format!("{l}dist(-l[2])\n"), "« quet n: entier <- l[2] », puis calculez avec « n ».", 1),
    ];
    for (nom, source, attendu, conseils) in cas {
        let mut corrige = source.clone();
        for tour in 0..*conseils {
            let c = ir_autonome(&format!("conseil_{nom}_{tour}"), &corrige);
            let e = texte(&c.stderr);
            assert_eq!(c.status.code(), Some(1), "[{nom}] devait être refusé :\n{corrige}\n{e}");
            if tour == 0 {
                assert!(e.contains(attendu), "[{nom}] attendu « {attendu} », reçu :\n{e}");
            }
            corrige = suivre_le_conseil(&corrige, &e);
        }
        let d = dossier(&format!("conseil_{nom}_depart"));
        std::fs::write(d.join("prog.fari"), source).unwrap();
        let depart = executer(Command::new(FARI).arg("prog.fari").current_dir(&d));
        assert_eq!(depart.code, Some(0), "[{nom}] {}", depart.erreurs);
        assert_eq!(textes_verifies(&format!("conseil_{nom}"), &corrige), depart, "[{nom}] conseil suivi :\n{corrige}");
    }
}

/// Une expression trop longue ou trop compliquée pour le message : un
/// exemple à la place. Dans une boucle, le nom proposé n'est jamais celui
/// d'une variable du programme.
#[test]
fn autonome_conseils_sans_le_code() {
    let d = "quet d: dict[texte, entier] <- {\"a\": 1}\n";
    let l = "quet l: liste[entier] <- [1]\n";
    let exemple_d = "calcul sur une valeur de dictionnaire (« d[k] », « d.obtenir(k, …) ») : c'est un entier sans type (sans \
        limite). Passez par une variable typée : « quet n: entier <- d[k] », puis calculez avec « n ».";
    let exemple_l = "calcul sur un élément de liste (« l[i] », « l.pop() ») : c'est un entier sans type (sans limite). Passez \
        par une variable typée : « quet n: entier <- l[i] », puis calculez avec « n ».";
    let cas: &[(&str, String, &str)] = &[
        ("cle_longue", format!("{d}d[\"{}\"] +<- 1\n", "clé ".repeat(20)), exemple_d),
        ("cle_guillemet", format!("{d}d[\"a\\\"b\"] +<- 1\n"), exemple_d),
        ("cle_accolade", format!("{d}d[\"{{{{a}}}}\"] +<- 1\n"), exemple_d),
        ("cle_reelle", format!("{d}dist(d[1.5] + 1)\n"), exemple_d),
        ("compose_long", format!("{d}quet x: entier <- 2\nd[\"a\"] +<- x * 3\n"),
            "« quet n: entier <- d[\"a\"] », puis calculez avec « n » et rangez le résultat (« d[\"a\"] <- … »)."),
        ("index_long", format!("{l}dist(l[(1 si vrai autrement 2)] + 1)\n"), exemple_l),
        ("parcours", format!("{d}por cadhuna k, v in d:\n    dist(k, v * 2)\nci fine\n"),
            "Ligne 3 — calcul sur « v », variable de boucle : c'est un entier sans type (sans limite). Copiez-la dans une \
             variable typée (« quet n: entier <- v ») et calculez avec elle."),
    ];
    for (nom, source, attendu) in cas {
        let c = ir_autonome(&format!("conseil_exemple_{nom}"), source);
        let e = texte(&c.stderr);
        assert_eq!(c.status.code(), Some(1), "[{nom}] devait être refusé : {e}");
        assert!(e.contains(attendu), "[{nom}] attendu « {attendu} », reçu :\n{e}");
    }
}

/// Dans un module, le code du module ; pour la variable d'un module lue
/// d'un autre fichier (`M.l[1]`), l'exemple.
#[test]
fn autonome_conseils_dans_un_module() {
    let d = dossier("conseil_module");
    std::fs::write(d.join("m.fari"), "quet ml: liste[entier] <- [1, 2]\n").unwrap();
    std::fs::write(d.join("f.fari"), "quet ml: liste[entier] <- [1, 2]\nsavir premier() rend entier:\n    rendre ml[1] + 1\nci fine\n").unwrap();
    std::fs::write(d.join("alias.fari"), "querre \"m\" comme M\ndist(M.ml[1] + 1)\n").unwrap();
    std::fs::write(d.join("fonction.fari"), "querre \"f\"\ndist(premier())\n").unwrap();
    for (prog, attendu) in [
        ("alias.fari", "[alias.fari] Ligne 2 — calcul sur un élément de liste (« l[i] », « l.pop() »)"),
        ("fonction.fari", "[f.fari] Ligne 3 — calcul sur « ml[1] », élément d'une liste"),
    ] {
        let c = Command::new(FARI).args(["compiler", prog, "--autonome", "--ir"]).current_dir(&d).output().unwrap();
        let e = texte(&c.stderr);
        assert_eq!(c.status.code(), Some(1), "[{prog}] devait être refusé : {e}");
        assert!(e.contains(attendu), "[{prog}] attendu « {attendu} », reçu :\n{e}");
    }
}
