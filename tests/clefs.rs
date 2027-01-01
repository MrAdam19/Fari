//! « clef » est l'écriture principale dans les noms de Fari ; « cle », la
//! première, reste acceptée partout et fait exactement la même chose.
//! (La compilation des mêmes noms : tests/compilation.rs et
//! tests/compilation/autonome/dicts.rs ; les fenêtres : src/gui.rs.)

use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

static COMPTEUR: AtomicU32 = AtomicU32::new(0);

/// (sortie, erreurs) d'un programme.
fn lancer(source: &str) -> (String, String) {
    let id = COMPTEUR.fetch_add(1, Ordering::SeqCst);
    let chemin = std::env::temp_dir().join(format!("fari_clefs_{}_{id}.fari", std::process::id()));
    std::fs::write(&chemin, source).expect("écriture du programme");
    let r = Command::new(env!("CARGO_BIN_EXE_fari"))
        .arg(&chemin)
        .env("FARI_SON", "silencieux")
        .env("FARI_JEU_SANS_FENETRE", "1")
        .output()
        .expect("lancement de fari");
    let _ = std::fs::remove_file(&chemin);
    (String::from_utf8_lossy(&r.stdout).into_owned(), String::from_utf8_lossy(&r.stderr).into_owned())
}

/// La sortie d'un programme qui doit réussir sans rien écrire en erreur.
fn sortie(source: &str) -> String {
    let (s, e) = lancer(source);
    assert_eq!(e, "", "{source}");
    s
}

/// Le message d'un programme qui doit échouer, sans le nom du fichier.
fn message(source: &str) -> String {
    let (_, e) = lancer(source);
    let (_, m) = e.trim_end().split_once("] ").unwrap_or_else(|| panic!("pas d'erreur : {source}\n{e}"));
    m.to_string()
}

/// Le nom en « clef » d'un nom en « cle » : `a_cle` → `a_clef`.
fn en_clef(nom: &str) -> Option<String> {
    let mots: Vec<&str> = nom.split('_').collect();
    if !mots.iter().any(|m| matches!(*m, "cle" | "cles")) {
        return None;
    }
    let mots: Vec<&str> = mots.iter().map(|m| match *m { "cle" => "clef", "cles" => "clefs", m => m }).collect();
    Some(mots.join("_"))
}

#[test]
fn chaque_fonction_a_ses_deux_noms() {
    let noms = fari::builtins::noms();
    let anciens: Vec<(&str, String)> = noms.iter().filter_map(|n| Some((*n, en_clef(n)?))).collect();
    let attendus = ["cle_depuis_mdp", "config_cles", "generer_cle_aes", "rsa_generer_cles"];
    assert_eq!(anciens.iter().map(|a| a.0).collect::<Vec<_>>(), attendus);
    for (ancien, nouveau) in &anciens {
        assert!(noms.contains(&nouveau.as_str()), "« {ancien} » n'a pas de nom en « clef » ({nouveau})");
    }
    // Et aucun nom en « clef » sans son ancien nom.
    assert_eq!(noms.iter().filter(|n| n.split('_').any(|m| matches!(m, "clef" | "clefs"))).count(), anciens.len());
}

#[test]
fn methodes_des_dictionnaires() {
    assert_eq!(sortie(
        "quet d <- {\"b\": 2, \"a\": 1}\n\
         dist(d.clefs(), d.cles(), d.keys(), d.clefs() = d.cles())\n\
         dist(d.a_clef(\"a\"), d.a_cle(\"a\"), d.a_clef(\"z\"), d.a_cle(\"z\"))\n\
         quet l: liste[texte] <- d.clefs()\nl.ajouter(\"c\")\ndist(l, d)\n\
         quet m: liste[texte] <- d.cles()\nm.ajouter(\"c\")\ndist(m, d)\n\
         por cadhuna k in d.clefs():\n    dist(k)\nci fine\n"),
        "[\"b\", \"a\"] [\"b\", \"a\"] [\"b\", \"a\"] vrai\nvrai vrai faux faux\n\
         [\"b\", \"a\", \"c\"] {b: 2, a: 1}\n[\"b\", \"a\", \"c\"] {b: 2, a: 1}\nb\na\n");
}

#[test]
fn fonctions_de_configuration_et_de_chiffrement() {
    assert_eq!(sortie(
        "quet c <- {\"hote\": \"ici\", \"port\": 80}\n\
         dist(config_clefs(c), config_clefs(c) = config_cles(c))\n\
         dist(clef_depuis_mdp(\"secret\", \"sel\") = cle_depuis_mdp(\"secret\", \"sel\"))\n\
         dist(clef_depuis_mdp(\"secret\", \"sel\") = hacher_mdp(\"secret\", \"sel\"))\n\
         dist(longueur(generer_clef_aes()), longueur(generer_cle_aes()), generer_clef_aes() != generer_clef_aes())\n"),
        "[\"hote\", \"port\"] vrai\nvrai\nvrai\n44 44 vrai\n");
    // Chaque nom est repris tel que le programme l'a écrit.
    assert_eq!(message("config_clefs(3)\n"), "Ligne 1 — config_clefs(): config (dict) requise.");
    assert_eq!(message("config_cles(3)\n"), "Ligne 1 — config_cles(): config (dict) requise.");
    let rsa = "Ligne 1 — RSA: utilisez 'hmac_signer' ou 'sha256' en Rust.";
    assert_eq!(message("rsa_generer_clefs()\n"), rsa);
    assert_eq!(message("rsa_generer_cles()\n"), rsa);
}

#[test]
fn reglages_de_musique() {
    // Dans un texte en notation : `clef_de:` et `cle_de:` sont `tonalite:`.
    assert_eq!(sortie(
        "savir voir(t): rendre notation(morceau(t + \" la3:1 si do4 ré | mi:4 |\"))\n\
         dist(voir(\"clef_de:la_mineur\") = voir(\"tonalite:la_mineur\"))\n\
         dist(voir(\"cle_de:la_mineur\") = voir(\"tonalite:la_mineur\"))\n\
         dist(voir(\"clef_de:la_mineur\") = voir(\"tonalite:ré_majeur\"))\n"),
        "vrai\nvrai\nfaux\n");
    // L'option d'une piste, avec ou sans accent, règle la même partition.
    let abc = |option: &str| {
        let f = std::env::temp_dir().join(format!("fari_clefs_{}_{}.abc", std::process::id(), COMPTEUR.fetch_add(1, Ordering::SeqCst)));
        sortie(&format!(
            "enregistrer(morceau({{\"chant\": \"do4:1 ré mi fa\", \"voix\": \"sol4:4\"}}, {option}), r\"{}\")\n", f.display()));
        let t = std::fs::read_to_string(&f).expect("la partition ABC");
        let _ = std::fs::remove_file(&f);
        t
    };
    let clef = abc("{\"clef\": \"fa\"}");
    assert!(clef.contains("clef=bass") && !abc("{}").contains("clef=bass"), "{clef}");
    for ancien in ["{\"cle\": \"fa\"}", "{\"clé\": \"fa\"}"] {
        assert_eq!(abc(ancien), clef, "{ancien}");
    }
    // Une option inconnue : la liste donne le nom principal.
    let m = message("morceau(\"do\", {\"cleff\": \"fa\"})\n");
    assert!(m.contains("muette, clef, effets") && m.contains("Vouliez-vous dire « clef » ?"), "{m}");
}

/// Un programme qui avait pris un nouveau nom pour lui garde le sien.
#[test]
fn les_noms_du_programme_passent_avant() {
    assert_eq!(sortie(
        "savir config_clefs(x): rendre \"la mienne\"\n\
         savir generer_clef_aes(): rendre \"la mienne\"\n\
         dist(config_clefs(1), generer_clef_aes())\n\
         quet clefs <- [1]\nquet clef <- 2\ndist(clefs, clef)\n\
         archet Trousseau:\n    savir __init__(soi):\n        soi.noms <- [\"b\", \"a\"]\n    ci fine\n    \
         savir clefs(soi):\n        rendre soi.noms\n    ci fine\n    savir a_clef(soi, n):\n        rendre 7\n    ci fine\nci fine\n\
         quet t <- nouveau Trousseau()\ndist(t.clefs(), t.a_clef(\"x\"))\n\
         quet l <- t.clefs()\nl.ajouter(\"c\")\ndist(t.noms)\n"),
        "la mienne la mienne\n[1] 2\n[\"b\", \"a\"] 7\n[\"b\", \"a\", \"c\"]\n");
    // Une liste déjà tenue par l'objet n'est pas une liste neuve, même
    // quand la méthode s'appelle `clefs`.
    let classe = "archet T:\n    savir __init__(soi):\n        soi.noms <- [\"b\"]\n    ci fine\n    \
                  savir clefs(soi):\n        rendre soi.noms\n    ci fine\n    savir autre(soi):\n        rendre soi.noms\n    ci fine\nci fine\n\
                  quet t <- nouveau T()\n";
    assert_eq!(message(&format!("{classe}quet l: liste[texte] <- t.clefs()\n")), message(&format!("{classe}quet l: liste[texte] <- t.autre()\n")));
}

/// Ce qui est enregistré ou rendu par Fari ne change pas de nom : un
/// programme, un fichier ou une base d'avant y cherchent « cle ».
#[test]
fn les_donnees_gardent_leurs_noms() {
    let base = std::env::temp_dir().join(format!("fari_clefs_{}.db", std::process::id()));
    let chemin = base.to_string_lossy().replace('\\', "/");
    let s = sortie(&format!(
        "quet a <- ap_acteur_creer(\"ana\", \"exemple.test\", \"{chemin}\")\n\
         dist(a.clefs())\n\
         quet bd <- ouvrir_bd(\"{chemin}\")\n\
         quet l <- requete_une_sql(bd, \"SELECT cle_publique_pem FROM acteur WHERE nom = 'ana'\")\n\
         dist(l[\"cle_publique_pem\"] = a[\"cle_publique_pem\"])\nfermer_bd(bd)\n"));
    let _ = std::fs::remove_file(&base);
    assert_eq!(s, "[\"nom\", \"domaine\", \"uri\", \"inbox\", \"outbox\", \"cle_publique_pem\"]\nvrai\n");
}
