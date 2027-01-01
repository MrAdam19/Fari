//! Chiffrement : AES-256-GCM, relecture des données de Fari 2.34.0 et plus
//! ancien (qui étaient un simple XOR), octets et base64, empreintes de mots de
//! passe.
//!
//! Les données « d'avant » ont été écrites par le programme publié 2.34.0 ;
//! celles du format actuel, par OpenSSL (Argon2id) et Node (AES-256-GCM), sans
//! Fari. (Le format octet par octet : src/builtins/chiffrement.rs.)

use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

static COMPTEUR: AtomicU32 = AtomicU32::new(0);

/// Une clef inventée, de la forme que rend `generer_clef_aes`.
const CLEF: &str = "3q2+78r+ur4BI0VniavN7wARIjNEVWZ3iJmqu8zd7v8=";

/// (sortie, erreurs) d'un programme, où `@1`, `@2`… sont les chemins de
/// fichiers qui contiennent `donnees` (écrites en hexadécimal).
fn lancer(source: &str, donnees: &[&str]) -> (String, String) {
    let id = COMPTEUR.fetch_add(1, Ordering::SeqCst);
    let dossier = std::env::temp_dir().join(format!("fari_chiffrement_{}_{id}", std::process::id()));
    std::fs::create_dir_all(&dossier).expect("dossier d'essai");
    let mut source = source.replace("@clef", CLEF);
    for (i, d) in donnees.iter().enumerate() {
        let octets: Vec<u8> = (0..d.len() / 2).map(|i| u8::from_str_radix(&d[2 * i..2 * i + 2], 16).unwrap()).collect();
        let chemin = dossier.join(format!("d{}.bin", i + 1));
        std::fs::write(&chemin, octets).expect("écriture des données");
        source = source.replace(&format!("@{}", i + 1), &chemin.to_string_lossy().replace('\\', "/"));
    }
    source = source.replace("@dossier", &dossier.to_string_lossy().replace('\\', "/"));
    let chemin = dossier.join("essai.fari");
    std::fs::write(&chemin, &source).expect("écriture du programme");
    let r = Command::new(env!("CARGO_BIN_EXE_fari")).arg(&chemin).output().expect("lancement de fari");
    let _ = std::fs::remove_dir_all(&dossier);
    (String::from_utf8_lossy(&r.stdout).into_owned(), String::from_utf8_lossy(&r.stderr).into_owned())
}

/// La sortie d'un programme qui doit réussir sans rien écrire en erreur.
fn sortie(source: &str, donnees: &[&str]) -> String {
    let (s, e) = lancer(source, donnees);
    assert_eq!(e, "", "{source}");
    s
}

/// Le message d'un programme qui doit échouer, sans le nom du fichier.
fn message(source: &str, donnees: &[&str]) -> String {
    let (s, e) = lancer(source, donnees);
    assert_eq!(s, "", "{source}");
    let (_, m) = e.trim_end().split_once("] ").unwrap_or_else(|| panic!("pas d'erreur : {source}\n{e}"));
    m.to_string()
}

// ─── Aller-retour ─────────────────────────────────────────────────────────────

#[test]
fn un_texte_redevient_le_meme_texte() {
    assert_eq!(sortie(
        "quet g <- generer_clef_aes()\n\
         por cadhuna t in [\"bonjour le monde\", \"été à Noël ☀ 日本\", \"\", \"a\\nb\\tc\"]:\n\
         \x20   quet c <- chiffrer_aes(t, g)\n\
         \x20   quet d <- dechiffrer_aes(c, g)\n\
         \x20   dist(type(c), type(d), d = t)\n\
         ci fine\n", &[]),
        "octets texte vrai\n".repeat(4));
}

#[test]
fn des_octets_redeviennent_les_memes_octets() {
    assert_eq!(sortie(
        "quet g <- generer_clef_aes()\n\
         quet o <- lire_octets(\"@1\")\n\
         quet d <- dechiffrer_aes(chiffrer_aes(o, g), g)\n\
         dist(type(d), longueur(d), d = o)\n\
         quet vide <- octets(\"\")\n\
         dist(dechiffrer_aes(chiffrer_aes(vide, g), g) = vide)\n", &["0001fe80ff00c328"]),
        "octets 8 vrai\nvrai\n");
}

#[test]
fn un_mot_de_passe_marche_comme_une_clef() {
    assert_eq!(sortie(
        "quet c <- chiffrer_aes(\"été\", \"mot de passe ☀\")\n\
         dist(dechiffrer_aes(c, \"mot de passe ☀\"))\n\
         dist(dechiffrer_aes(chiffrer_aes(\"été\", 1234), 1234))\n", &[]),
        "été\nété\n");
}

#[test]
fn une_autre_valeur_est_chiffree_comme_son_affichage() {
    assert_eq!(sortie("dist(dechiffrer_aes(chiffrer_aes([1, 2.5, \"a\"], \"@clef\"), \"@clef\"))\n", &[]),
        sortie("dist(texte([1, 2.5, \"a\"]))\n", &[]));
}

/// Deux fois le même texte ne donne jamais les mêmes octets, et le texte n'y
/// est pas lisible.
#[test]
fn chaque_chiffrement_est_different() {
    assert_eq!(sortie(
        "quet a <- chiffrer_aes(\"bonjour le monde\", \"@clef\")\n\
         quet b <- chiffrer_aes(\"bonjour le monde\", \"@clef\")\n\
         dist(a = b, longueur(a) = longueur(b), longueur(a) - longueur(\"bonjour le monde\"))\n\
         dist(a = chiffrer_xor(\"bonjour le monde\", \"@clef\"))\n", &[]),
        "faux vrai 35\nfaux\n");
}

/// La clef lue dans un fichier, avec son retour à la ligne, et la même clef en
/// octets sont la même clef.
#[test]
fn la_clef_sous_ses_trois_formes() {
    assert_eq!(sortie(
        "quet c <- chiffrer_aes(\"oui\", \"@clef\")\n\
         dist(dechiffrer_aes(c, \"@clef\\n\"), dechiffrer_aes(c, base64_vers_octets(\"@clef\")))\n", &[]),
        "oui oui\n");
}

/// Par un fichier, une base de données, du JSON ou du texte en base64.
#[test]
fn les_donnees_chiffrees_se_gardent() {
    assert_eq!(sortie(
        "quet g <- \"@clef\"\n\
         quet c <- chiffrer_aes(\"été ☀\", g)\n\
         ecrire_octets(\"@dossier/a.bin\", c)\n\
         dist(dechiffrer_aes(lire_octets(\"@dossier/a.bin\"), g))\n\
         ecrire(\"@dossier/b.json\", json_texte({\"secret\": base64_encoder(c)}))\n\
         quet j <- lire_json(\"@dossier/b.json\")\n\
         dist(dechiffrer_aes(base64_vers_octets(j[\"secret\"]), g))\n\
         quet bd <- ouvrir_bd(\":memory:\")\n\
         executer_sql(bd, \"CREATE TABLE t (c BLOB)\")\n\
         executer_sql(bd, \"INSERT INTO t VALUES (?)\", c)\n\
         dist(dechiffrer_aes(requete_une_sql(bd, \"SELECT c FROM t\")[\"c\"], g))\n", &[]),
        "été ☀\n".repeat(3));
}

// ─── Données écrites sans Fari (OpenSSL et Node) ──────────────────────────────

#[test]
fn lit_des_donnees_ecrites_par_un_autre_programme() {
    assert_eq!(sortie(
        "dist(dechiffrer_aes(lire_octets(\"@1\"), \"@clef\"))\n\
         dist([o por cadhuna o in dechiffrer_aes(lire_octets(\"@2\"), \"@clef\")])\n\
         dist(dechiffrer_aes(lire_octets(\"@3\"), \"mot de passe é ☀\"))\n\
         dist(dechiffrer_aes(lire_octets(\"@4\"), \"@clef\") = \"\")\n", &[
            "46415249010100000102030405060708090a0b0ec7b9e355c26bcb0ca6408dc5e0092651989c62e0be0170d50618be076ead9b922d",
            "46415249010101000102030405060708090a0bcd6fcfde030b9839223184e36b22011d5b0d811fbe",
            "46415249010200a0a1a2a3a4a5a6a7a8a9aaabacadaeaf000102030405060708090a0bcdc1986275ff4f407bf609d235a5bb8179b07dbdc46a2795c0ebc495efd5e3adac96",
            "46415249010100000102030405060708090a0b33917c7ccd57d7c415c8a8135bc0c7fd",
        ]),
        "été à Noël ☀\n[0, 1, 2, 254, 255]\nété à Noël ☀\nvrai\n");
}

// ─── Refus ────────────────────────────────────────────────────────────────────

const REFUS: &str = "dechiffrer_aes() : mauvaise clef, ou données modifiées ou abîmées. Rien n'a été déchiffré.";

#[test]
fn une_mauvaise_clef_est_refusee() {
    assert_eq!(message("quet c <- chiffrer_aes(\"secret\", generer_clef_aes())\ndechiffrer_aes(c, generer_clef_aes())\n", &[]),
        format!("Ligne 2 — {REFUS}"));
    assert_eq!(message("quet c <- chiffrer_aes(\"secret\", \"un\")\ndechiffrer_aes(c, \"deux\")\n", &[]),
        format!("Ligne 2 — {REFUS}"));
    // Une clef là où il fallait un mot de passe, et l'inverse.
    assert_eq!(message("quet c <- chiffrer_aes(\"secret\", \"@clef\")\ndechiffrer_aes(c, \"un\")\n", &[]),
        "Ligne 2 — dechiffrer_aes() : ces données ont été chiffrées avec une clef de 32 octets (generer_clef_aes), pas avec un mot de passe.");
    assert_eq!(message("quet c <- chiffrer_aes(\"secret\", \"un\")\ndechiffrer_aes(c, \"@clef\")\n", &[]),
        "Ligne 2 — dechiffrer_aes() : ces données ont été chiffrées avec un mot de passe, pas avec une clef de 32 octets.");
}

#[test]
fn les_clefs_impossibles_sont_refusees() {
    for (clef, attendu) in [
        ("\"\"", "clef vide."),
        ("nul", "la clef doit être un texte, un entier ou 32 octets (ici : noient)."),
        ("[1, 2]", "la clef doit être un texte, un entier ou 32 octets (ici : liste)."),
        ("octets(\"court\")", "une clef en octets doit en avoir 32 (ici : 5). Pour un mot de passe, donnez un texte."),
    ] {
        assert_eq!(message(&format!("chiffrer_aes(\"a\", {clef})\n"), &[]), format!("Ligne 1 — chiffrer_aes() : {attendu}"));
        assert_eq!(message(&format!("dechiffrer_aes(lire_octets(\"@1\"), {clef})\n"),
            &["46415249010100000102030405060708090a0b33917c7ccd57d7c415c8a8135bc0c7fd"]),
            format!("Ligne 1 — dechiffrer_aes() : {attendu}"));
    }
    assert_eq!(message("chiffrer_aes(\"a\")\n", &[]), "Ligne 1 — chiffrer_aes(donnees, clef) : 2 arguments attendus.");
    assert_eq!(message("dechiffrer_aes(\"a\")\n", &[]), "Ligne 1 — dechiffrer_aes(donnees, clef) : 2 arguments attendus.");
}

/// Un message d'erreur ne répète ni la clef ni les données.
#[test]
fn les_messages_ne_montrent_pas_la_clef() {
    for source in [
        "dechiffrer_aes(chiffrer_aes(\"zzsecretzz\", \"zzun\"), \"zzdeux\")\n",
        "dechiffrer_aes(\"zzsecretzz\", \"zzun\")\n",
        "dechiffrer_aes(octets(\"zzsecretzz\"), \"zzun\")\n",
        "chiffrer_aes(\"zzsecretzz\", [\"zzun\"])\n",
        "dechiffrer_aes_ancien(base64_vers_octets(\"//8=\"), \"zzun\")\n",
    ] {
        let (_, e) = lancer(source, &[]);
        assert!(e.contains("Ligne 1") && !e.contains("zz"), "{source}\n{e}");
    }
}

/// Les données de Fari 2.34.0 ne se lisent pas par mégarde : le message dit
/// quelle fonction employer.
#[test]
fn l_ancien_format_est_refuse_et_explique() {
    let attendu = "Ligne 1 — dechiffrer_aes() : ces octets ne viennent pas du chiffrer_aes actuel. \
        S'ils ont été chiffrés avec Fari 2.34.0 ou plus ancien, relisez-les avec dechiffrer_aes_ancien(donnees, clef), \
        puis chiffrez-les de nouveau avec chiffrer_aes.";
    for d in ["511e5c41584d000b1917142f265e320b", "", "4641", "46415258010100"] {
        assert_eq!(message("dechiffrer_aes(lire_octets(\"@1\"), \"@clef\")\n", &[d]), attendu, "{d}");
    }
    assert_eq!(message("dechiffrer_aes(octets_vers_texte(octets(\"abc\")), \"abc\")\n", &[]),
        "Ligne 1 — dechiffrer_aes() : des octets sont attendus, pas un texte. Donnez ce que rend chiffrer_aes, \
         sans passer par octets_vers_texte ; pour le garder dans un texte, utilisez base64_encoder puis base64_vers_octets. \
         Des données chiffrées avec Fari 2.34.0 ou plus ancien se relisent avec dechiffrer_aes_ancien(donnees, clef).");
}

#[test]
fn des_donnees_coupees_ou_plus_recentes_sont_refusees() {
    for (d, attendu) in [
        ("46415249", "données incomplètes (4 octets)."),
        ("46415249010100000102030405060708090a0b33917c7c", "données incomplètes (23 octets)."),
        ("46415249020100000102030405060708090a0b33917c7ccd57d7c415c8a8135bc0c7fd",
            "format 2 inconnu : ces données viennent d'une version de Fari plus récente, ou sont abîmées."),
    ] {
        assert_eq!(message("dechiffrer_aes(lire_octets(\"@1\"), \"@clef\")\n", &[d]), format!("Ligne 1 — dechiffrer_aes() : {attendu}"));
    }
}

// ─── Données de Fari 2.34.0 et plus ancien ────────────────────────────────────

#[test]
fn relit_les_donnees_de_la_2_34_0() {
    assert_eq!(sortie(
        "dist(dechiffrer_aes_ancien(lire_octets(\"@1\"), \"clé ☀\"))\n\
         dist(dechiffrer_aes_ancien(lire_octets(\"@2\"), \"@clef\"))\n\
         dist(dechiffrer_aes_ancien(lire_octets(\"@3\"), 1234))\n\
         dist(dechiffrer_aes_ancien(lire_octets(\"@4\"), octets(\"12345678901234567890123456789012\")))\n\
         dist(dechiffrer_aes_ancien(lire_octets(\"@5\"), \"abc\") = \"\")\n\
         dist(dechiffrer_aes_ancien(lire_fichier(\"@6\"), \"abc\"))\n\
         dist(type(dechiffrer_aes_ancien(lire_octets(\"@1\"), \"clé ☀\")))\n", &[
            "a0c5b76a89c25b204322ac6a8b8eb862fbece34fb7477e1ccf",
            "511e5c41584d000b1917142f265e320b",
            "535d5d5e5e4741145d5713595e5c5751",
            "2d0c1a0f1b065a135e4c6f0e1b0b1016",
            "",
            "030d0d0b0d1613420f04420e0e0c0704",
        ]),
        "été à Noël ☀ 日本\nbonjour le monde\nbonjour le monde\nbonjour le monde\nvrai\nbonjour le monde\ntexte\n");
}

/// Le chemin que les messages conseillent : relire, chiffrer, vérifier.
#[test]
fn passer_de_l_ancien_format_au_nouveau() {
    assert_eq!(sortie(
        "quet clair <- dechiffrer_aes_ancien(lire_octets(\"@1\"), \"clé ☀\")\n\
         ecrire_octets(\"@dossier/neuf.bin\", chiffrer_aes(clair, \"@clef\"))\n\
         dist(dechiffrer_aes(lire_octets(\"@dossier/neuf.bin\"), \"@clef\") = \"été à Noël ☀ 日本\")\n",
        &["a0c5b76a89c25b204322ac6a8b8eb862fbece34fb7477e1ccf"]), "vrai\n");
}

#[test]
fn ce_qui_est_perdu_est_dit() {
    // Une image donnée à la 2.34.0 : seul son affichage a été chiffré.
    assert_eq!(message("dechiffrer_aes_ancien(lire_octets(\"@1\"), \"abc\")\n", &["2e011704161049505148"]),
        "Ligne 1 — dechiffrer_aes_ancien() : la clef est bonne, mais ces données contiennent seulement « Octets(22) ». \
         Fari 2.34.0 et plus ancien chiffrait l'affichage des octets, pas leur contenu, qui n'est donc pas ici.");
    // Un résultat gardé en JSON, en base64 ou dans un texte.
    assert_eq!(message("dechiffrer_aes_ancien(\"Octets(16)\", \"abc\")\n", &[]),
        "Ligne 1 — dechiffrer_aes_ancien() : ce texte est seulement l'affichage « Octets(16) » ; \
         les données chiffrées n'ont pas été enregistrées, elles sont perdues.");
    assert_eq!(message("dechiffrer_aes_ancien(lire_fichier(\"@1\"), \"abc\")\n", &["efbfbdefbfbd17efbfbdefbfbd"]),
        "Ligne 1 — dechiffrer_aes_ancien() : ce texte est abîmé : octets_vers_texte y a remplacé des octets par « � ». \
         Cherchez les données d'origine, dans un fichier écrit avec ecrire_octets ou dans une base.");
}

#[test]
fn une_mauvaise_clef_sur_d_anciennes_donnees() {
    let attendu = "Ligne 1 — dechiffrer_aes_ancien() : le résultat n'est pas un texte. Mauvaise clef, \
        ou données qui ne viennent pas du chiffrer_aes de Fari 2.34.0 ou plus ancien.";
    assert_eq!(message("dechiffrer_aes_ancien(lire_octets(\"@1\"), \"autre\")\n",
        &["a0c5b76a89c25b204322ac6a8b8eb862fbece34fb7477e1ccf"]), attendu);
    assert_eq!(message("dechiffrer_aes_ancien(chiffrer_aes(\"a\", \"@clef\"), \"@clef\")\n", &[]),
        "Ligne 1 — dechiffrer_aes_ancien() : ces données viennent du chiffrer_aes actuel ; relisez-les avec dechiffrer_aes(donnees, clef).");
    assert_eq!(message("dechiffrer_aes_ancien(octets(\"a\"), \"\")\n", &[]), "Ligne 1 — dechiffrer_aes_ancien() : clef vide.");
    assert_eq!(message("dechiffrer_aes_ancien(12, \"a\")\n", &[]),
        "Ligne 1 — dechiffrer_aes_ancien() : des octets sont attendus (ou le texte qui en a été fait).");
    assert_eq!(message("dechiffrer_aes_ancien(octets(\"a\"))\n", &[]),
        "Ligne 1 — dechiffrer_aes_ancien(donnees, clef) : 2 arguments attendus.");
}

// ─── XOR et base64 sur des octets ─────────────────────────────────────────────

#[test]
fn xor_travaille_sur_les_vrais_octets() {
    assert_eq!(sortie(
        "quet t <- \"été à Noël ☀\"\n\
         dist(octets_vers_texte(dechiffrer_xor(chiffrer_xor(t, \"clé\"), \"clé\")) = t)\n\
         quet o <- lire_octets(\"@1\")\n\
         dist(dechiffrer_xor(chiffrer_xor(o, \"clé\"), \"clé\") = o)\n\
         dist(chiffrer_xor(\"abc\", octets(\"k\")) = chiffrer_xor(\"abc\", \"k\"))\n\
         dist(chiffrer_xor(\"bonjour le monde\", \"@clef\") = lire_octets(\"@2\"))\n",
        &["0001fe80ff", "511e5c41584d000b1917142f265e320b"]), "vrai\nvrai\nvrai\nvrai\n");
    assert_eq!(message("chiffrer_xor(\"a\", \"\")\n", &[]), "Ligne 1 — chiffrer_xor(): clé vide.");
}

#[test]
fn base64_travaille_sur_les_vrais_octets() {
    assert_eq!(sortie(
        "quet o <- lire_octets(\"@1\")\n\
         dist(base64_encoder(o), base64_encoder(\"été\"))\n\
         dist(base64_vers_octets(base64_encoder(o)) = o, type(base64_vers_octets(\"\")))\n\
         dist(base64_vers_octets(\" AAH+\\ngP8= \\n\") = o)\n\
         dist(base64_decoder(base64_encoder(\"été\")))\n", &["0001fe80ff"]),
        "AAH+gP8= w6l0w6k=\nvrai octets\nvrai\nété\n");
    assert_eq!(message("base64_vers_octets(\"é\")\n", &[]), "Ligne 1 — base64_vers_octets() : ce texte n'est pas du base64.");
    assert_eq!(message("base64_vers_octets(octets(\"AAAA\"))\n", &[]), "Ligne 1 — base64_vers_octets(texte) : un texte est attendu.");
}

// ─── Mots de passe ────────────────────────────────────────────────────────────

/// Empreintes calculées par OpenSSL pour « motdepasse » et le sel a0a1…af.
const PAR_OPENSSL: [&str; 3] = [
    "$argon2id$v=19$m=19456,t=2,p=1$oKGio6SlpqeoqaqrrK2urw$Uy5fADtzPIxVD4fyVaFiDhfAlypfrd6mY1ZkWJQf5Fc",
    "$argon2id$v=19$m=8192,t=1,p=1$oKGio6SlpqeoqaqrrK2urw$0DipTtTxcPLC5PAsUuQWl0r+9dtPMpm4SInEOdszMBA",
    "$argon2id$v=19$m=65536,t=3,p=4$oKGio6SlpqeoqaqrrK2urw$kPwsXOZg5UWiNx4DUK1qLK1qaMGL23NmaSG72ZcAd5Q",
];

#[test]
fn une_empreinte_sans_sel_choisi_est_argon2id() {
    for nom in ["hacher_mdp", "clef_depuis_mdp", "cle_depuis_mdp"] {
        let s = sortie(&format!(
            "quet e <- {nom}(\"mot de passe ☀\")\n\
             dist e\n\
             dist(verifier_mdp(\"mot de passe ☀\", e), verifier_mdp(\"mot de passe\", e), e = {nom}(\"mot de passe ☀\"))\n"), &[]);
        let (e, reste) = s.split_once('\n').unwrap();
        assert!(e.starts_with("$argon2id$v=19$m=19456,t=2,p=1$") && e.len() == 97, "{e}");
        assert_eq!(reste, "vrai faux faux\n");
    }
}

#[test]
fn verifie_les_empreintes_d_un_autre_programme() {
    for e in PAR_OPENSSL {
        assert_eq!(sortie(&format!("dist(verifier_mdp(\"motdepasse\", \"{e}\"), verifier_mdp(\"motdepassf\", \"{e}\"))\n"), &[]),
            "vrai faux\n", "{e}");
    }
}

/// Avec un sel choisi, le résultat est celui des versions publiées (écrit ici
/// par la 2.34.0), et les empreintes d'avant se vérifient toujours.
#[test]
fn les_anciennes_empreintes_marchent_toujours() {
    let choisi = "sel$8112412953782d561563f0b65375a9ca9f848a76c6351f384e7a728c2eeee4f3";
    let hasard = "39dbebec-acf7-499c-8bb2-960e3ff52b74$3b567fda7d8d1ee414ea057476482c33a81f536082bded54877fb67b64bb244d";
    assert_eq!(sortie(&format!(
        "dist(hacher_mdp(\"motdepasse\", \"sel\") = \"{choisi}\", clef_depuis_mdp(\"motdepasse\", \"sel\") = \"{choisi}\")\n\
         dist(verifier_mdp(\"motdepasse\", \"{choisi}\"), verifier_mdp(\"autre\", \"{choisi}\"))\n\
         dist(verifier_mdp(\"motdepasse\", \"{hasard}\"), verifier_mdp(\"autre\", \"{hasard}\"))\n"), &[]),
        "vrai vrai\nvrai faux\nvrai faux\n");
    // Un sel choisi qui contient « $ » : la 2.34.0 répondait toujours faux.
    assert_eq!(sortie("quet e <- hacher_mdp(\"motdepasse\", \"a$b\")\n\
        dist(e = \"a$b$6d02b53ded470852f37b87dae22480cdbaa1cbff3690cb6e0880f4fb5acd6701\", verifier_mdp(\"motdepasse\", e), verifier_mdp(\"non\", e))\n", &[]),
        "vrai vrai faux\n");
}

/// Ce que conseille la documentation : à la connexion, remplacer l'ancienne.
#[test]
fn passer_une_ancienne_empreinte_a_argon2id() {
    assert_eq!(sortie(
        "quet e <- hacher_mdp(\"motdepasse\", \"sel\")\n\
         si verifier_mdp(\"motdepasse\", e) et non e.commence_par(\"$argon2id$\"):\n\
         \x20   e <- hacher_mdp(\"motdepasse\")\n\
         ci fine\n\
         dist(e.commence_par(\"$argon2id$\"), verifier_mdp(\"motdepasse\", e))\n", &[]),
        "vrai vrai\n");
}

/// Une empreinte abîmée ou inconnue ne correspond à aucun mot de passe.
#[test]
fn une_empreinte_illisible_repond_faux() {
    for e in ["", "abc", "$", "$argon2id$", "$argon2id$v=19$m=19456,t=2,p=1$oKGio6SlpqeoqaqrrK2urw", "$argon2id$v=19$m=1,t=2,p=1$oKGio6SlpqeoqaqrrK2urw$Uy5fADtzPIxVD4fyVaFiDhfAlypfrd6mY1ZkWJQf5Fc",
              "$argon2x$v=19$m=19456,t=2,p=1$oKGio6SlpqeoqaqrrK2urw$Uy5fADtzPIxVD4fyVaFiDhfAlypfrd6mY1ZkWJQf5Fc", "$2b$12$abcdefghijklmnopqrstuv"] {
        assert_eq!(sortie(&format!("dist verifier_mdp(\"motdepasse\", \"{e}\")\n"), &[]), "faux\n", "{e}");
    }
}

/// Une empreinte fabriquée ne peut pas réclamer toute la mémoire ou des
/// heures de calcul.
#[test]
fn des_reglages_demesures_sont_refuses() {
    for r in ["m=4194304,t=2,p=1", "m=19456,t=4000000000,p=1", "m=1048576,t=64,p=1"] {
        assert_eq!(message(&format!(
            "verifier_mdp(\"a\", \"$argon2id$v=19${r}$oKGio6SlpqeoqaqrrK2urw$Uy5fADtzPIxVD4fyVaFiDhfAlypfrd6mY1ZkWJQf5Fc\")\n"), &[]),
            "Ligne 1 — verifier_mdp() : cette empreinte Argon2 demande trop de mémoire ou de calcul.", "{r}");
    }
}

/// Un mot de passe en octets est pris pour ses octets, pas pour « Octets(8) ».
#[test]
fn un_mot_de_passe_en_octets() {
    assert_eq!(sortie(
        "quet e <- hacher_mdp(octets(\"12345678\"))\n\
         dist(verifier_mdp(octets(\"12345678\"), e), verifier_mdp(\"12345678\", e), verifier_mdp(octets(\"abcdefgh\"), e))\n", &[]),
        "vrai vrai faux\n");
}

// ─── Documentation ────────────────────────────────────────────────────────────

/// Chaque programme de CHIFFREMENT.md marche tel quel, seul, dans un dossier
/// vide, et affiche ce que dit son commentaire quand il y en a un.
#[test]
fn les_programmes_de_la_documentation_marchent() {
    let page = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/CHIFFREMENT.md")).unwrap().replace("\r\n", "\n");
    let programmes: Vec<&str> = page.split("\n```\n").skip(1).step_by(2).collect();
    let sorties: Vec<String> = programmes.iter().enumerate().map(|(i, p)| {
        let dossier = std::env::temp_dir().join(format!("fari_chiffrement_page_{}_{i}", std::process::id()));
        std::fs::create_dir_all(&dossier).unwrap();
        std::fs::write(dossier.join("essai.fari"), p).unwrap();
        let r = Command::new(env!("CARGO_BIN_EXE_fari")).arg("essai.fari").current_dir(&dossier).output().unwrap();
        let _ = std::fs::remove_dir_all(&dossier);
        assert!(r.stderr.is_empty(), "{p}\n{}", String::from_utf8_lossy(&r.stderr));
        String::from_utf8_lossy(&r.stdout).replace("\r\n", "\n")
    }).collect();
    assert_eq!(sorties, [
        "octets été à Noël ☀\n",
        "refusé\n",
        "rendez-vous à midi\n",
        "été\nété\n",
        "été à Noël ☀\nvrai\n",
        "vrai\nfaux\n",
        "bienvenue\nvrai\n",
    ]);
}

#[test]
fn l_exemple_marche() {
    let r = Command::new(env!("CARGO_BIN_EXE_fari"))
        .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/exemples/chiffrement.fari"))
        .output()
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&r.stderr), "");
    assert_eq!(String::from_utf8_lossy(&r.stdout).replace("\r\n", "\n"), "\
« télescope » visible dans le fichier : faux
bon mot de passe     : Un télescope pour Léa ☀
mauvais mot de passe : (refusé)
note modifiée        : (refusé)
ancienne note        : note d'hier : été à Noël
");
}
