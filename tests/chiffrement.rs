//! Chiffrement : AES-256-GCM, relecture des données de Fari 2.34.0 et plus
//! ancien (qui étaient un simple XOR), octets et base64, empreintes et
//! signatures, empreintes de mots de passe.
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

/// Le nonce et le sel viennent du système, pas du hasard que
/// `aleatoire_graine` rend prévisible : neufs à chaque appel et à chaque
/// lancement.
#[test]
fn le_nonce_et_le_sel_ne_suivent_pas_aleatoire_graine() {
    let source = "aleatoire_graine(7)\n\
        por cadhuna i in intervalle(3):\n\
        \x20   dist(base64_encoder(chiffrer_aes(\"a\", \"@clef\")), base64_encoder(chiffrer_aes(\"a\", \"mot de passe\")), hacher_mdp(\"a\"), aleatoire_entier(1, 1000000000))\n\
        ci fine\n\
        aleatoire_graine(7)\n\
        dist aleatoire_entier(1, 1000000000)\n";
    let (mut nonces, mut sels, mut tirages) = (vec![], vec![], vec![]);
    for _ in 0..2 {
        use base64::Engine;
        let s = sortie(source, &[]);
        let lignes: Vec<Vec<&str>> = s.lines().map(|l| l.split(' ').collect()).collect();
        tirages.push(lignes.iter().map(|l| l.last().unwrap().to_string()).collect::<Vec<_>>());
        for l in lignes.iter().filter(|l| l.len() == 4) {
            let d = |i: usize| base64::engine::general_purpose::STANDARD.decode(l[i]).unwrap();
            nonces.extend([d(0)[7..19].to_vec(), d(1)[23..35].to_vec()]);
            sels.extend([d(1)[7..23].to_vec(), l[2].split('$').nth(4).unwrap().as_bytes().to_vec()]);
        }
    }
    // La graine marche bien : les deux lancements tirent les mêmes nombres.
    assert_eq!(tirages[0], tirages[1]);
    for v in [&mut nonces, &mut sels] {
        let n = v.len();
        v.sort();
        v.dedup();
        assert!(n >= 8 && v.len() == n, "{n}");
    }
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
    assert_eq!(message("dechiffrer_aes_ancien(lire_fichier(\"@1\"), \"abc\")\n", &["efbfbdefbfbd17efbfbdefbfbd"]),
        "Ligne 1 — dechiffrer_aes_ancien() : ce texte est abîmé : octets_vers_texte y a remplacé des octets par « � ». \
         Cherchez les données d'origine, dans un fichier écrit avec ecrire_octets ou dans une base.");
}

/// Un résultat gardé en JSON, en base64, dans un texte, ou par `ecrire` avant la
/// 2.31.1 : seul le mot « Octets(18) » a été écrit. Donné en octets, il rendait
/// un texte illisible, sans erreur.
#[test]
fn le_mot_octets_seul_est_une_erreur() {
    let mot = "4f6374657473283138290a";
    for donnees in [
        "\"Octets(18)\"",
        "octets(\"Octets(18)\")",
        "lire_octets(\"@1\")",
        "lire_fichier(\"@1\")",
        "lire_octets(\"@2\")",
        "lire_fichier(\"@2\")",
        "base64_vers_octets(\"T2N0ZXRzKDE4KQ==\")",
        "base64_decoder(\"T2N0ZXRzKDE4KQ==\")",
        "lire_json(\"@3\")[\"note\"]",
    ] {
        for clef in ["\"abc\"", "\"@clef\"", "7"] {
            assert_eq!(message(&format!("dist(dechiffrer_aes_ancien({donnees}, {clef}))\n"),
                &[&mot[..20], mot, "7b226e6f7465223a20224f637465747328313829227d"]),
                "Ligne 1 — dechiffrer_aes_ancien() : il n'y a ici que le mot « Octets(18) » : \
                 les données chiffrées n'ont pas été enregistrées, elles sont perdues.", "{donnees}");
        }
    }
}

/// Des textes très courts, chiffrés par les programmes 2.24.0, 2.30.2, 2.31.1 et
/// 2.34.0 (qui écrivent tous la même chose), avec la clef « abc ».
#[test]
fn les_anciennes_donnees_tres_courtes_se_relisent() {
    for (texte, donnees) in [
        ("", ""), ("a", "00"), ("é", "a2cb"), ("☀", "83fae3"), ("O", "2e"), ("ok", "0e09"), ("non", "0f0d0d"),
        ("Oct", "2e0117"), ("Octets", "2e0117041610"), ("Octets(", "2e011704161049"),
        ("Octets(1", "2e01170416104953"), ("Octets()", "2e0117041610494b"), ("Octets(x)", "2e0117041610491a4a"),
        ("12345678", "505050555755565a"), ("123456789", "505050555755565a5a"), ("1234567890", "505050555755565a5a51"),
    ] {
        assert_eq!(sortie("quet t <- dechiffrer_aes_ancien(lire_octets(\"@1\"), \"abc\")\ndist(\"[\" + t + \"]\")\n", &[donnees]),
            format!("[{texte}]\n"));
    }
    // Des données chiffrées qui ressemblent au mot sans l'être se déchiffrent :
    // « Octets », « Octets( », « Octets(1 », « Octets() », « Octets(x) », « octets(1) », « Octets(1) ! ».
    for donnees in ["4f6374657473", "4f637465747328", "4f63746574732831", "4f63746574732829", "4f6374657473287829",
        "6f6374657473283129", "4f637465747328312921"] {
        assert_eq!(sortie("quet o <- lire_octets(\"@1\")\n\
             quet t <- dechiffrer_aes_ancien(o, \"abc\")\n\
             dist(type(t), chiffrer_xor(t, \"abc\") = o)\n", &[donnees]), "texte vrai\n", "{donnees}");
    }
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

// ─── Empreintes et signatures ─────────────────────────────────────────────────

/// Des octets donnent l'empreinte de leur contenu. Valeurs officielles du NIST
/// (CAVP, SHA256ShortMsg.rsp et SHA256LongMsg.rsp).
#[test]
fn sha256_des_vrais_octets_comme_le_nist() {
    for (octets, attendu) in [
        ("",
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"),
        ("d3",
            "28969cdfa74a12c82f3bad960b0b000aca2ac329deea5c2328ebc6f2ba9802c1"),
        ("11af",
            "5ca7133fa735326081558ac312c620eeca9970d1e70a4b95533d956f072d1f98"),
        ("74ba2521",
            "b16aa56be3880d18cd41e68384cf1ec8c17680c45a02b1575dc1518923ae8b0e"),
        ("5738c929c4f4ccb6",
            "963bb88f27f512777aab6c8b1a02c70ec0ad651d428f870036e1917120fb48bf"),
        ("3ebfb06db8c38d5ba037f1363e118550aad94606e26835a01af05078533cc25f2f39573c04b632f62f68c294ab31f2a3e2a1a0d8c2be51",
            "6595a2ef537a69ba8583dfbf7f5bec0ab1f93ce4c8ee1916eff44a93af5749c4"),
        ("2d52447d1244d2ebc28650e7b05654bad35b3a68eedc7f8515306b496d75f3e73385dd1b002625024b81a02f2fd6dffb6e6d561cb7d0bd7a",
            "cfb88d6faf2de3a69d36195acec2e255e2af2b7d933997f348e09f6ce5758360"),
        ("5a86b737eaea8ee976a0a24da63e7ed7eefad18a101c1211e2b3650c5187c2a8a650547208251f6d4237e661c7bf4c77f335390394c37fa1a9f9be836ac28509",
            "42e61e174fbb3897d6dd6cef3dd2802fe67b331953b06114a65c772859dfc1aa"),
        ("451101250ec6f26652249d59dc974b7361d571a8101cdfd36aba3b5854d3ae086b5fdd4597721b66e3c0dc5d8c606d9657d0e323283a5217d1f53f2f284f57b85c8a61ac8924711f895c5ed90ef17745ed2d728abd22a5f7a13479a462d71b56c19a74a40b655c58edfe0a188ad2cf46cbf30524f65d423c837dd1ff2bf462ac4198007345bb44dbb7b1c861298cdf61982a833afc728fae1eda2f87aa2c9480858bec",
            "3c593aa539fdcdae516cdf2f15000f6634185c88f505b39775fb9ab137a10aa2"),
    ] {
        assert_eq!(sortie("dist(sha256(lire_octets(\"@1\")))\n", &[octets]), format!("{attendu}\n"), "{octets}");
    }
}

/// Les sept valeurs de la RFC 1321 (annexe A.5), en texte et en octets, puis
/// des octets qui ne sont pas un texte (calculé par OpenSSL et md5sum).
#[test]
fn md5_des_vrais_octets_comme_la_rfc_1321() {
    for (texte, attendu) in [
        ("", "d41d8cd98f00b204e9800998ecf8427e"),
        ("a", "0cc175b9c0f1b6a831c399e269772661"),
        ("abc", "900150983cd24fb0d6963f7d28e17f72"),
        ("message digest", "f96b697d7cb7938d525a2f31aaf161d0"),
        ("abcdefghijklmnopqrstuvwxyz", "c3fcd3d76192e4007dfb496cca67e13b"),
        ("ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789", "d174ab98d277d9f5a5611c2c9f419d9f"),
        (&"1234567890".repeat(8), "57edf4a22be3c955ac49da2e2107b67a"),
    ] {
        assert_eq!(sortie(&format!("dist(md5(\"{texte}\"), md5(octets(\"{texte}\")))\n"), &[]), format!("{attendu} {attendu}\n"), "{texte}");
    }
    assert_eq!(sortie("dist(md5(lire_octets(\"@1\")))\n", &["0001fe80ff"]), "a38384d642f99a6b730294605f42e709\n");
}

/// Clef et message en octets : les sept cas de la RFC 4231. (Le cinquième ne
/// donne que les 16 premiers octets du résultat.)
#[test]
fn hmac_signer_des_vrais_octets_comme_la_rfc_4231() {
    for (clef, message, attendu) in [
        (&*"0b".repeat(20),
            "4869205468657265",
            "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7"),
        ("4a656665",
            "7768617420646f2079612077616e7420666f72206e6f7468696e673f",
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"),
        (&*"aa".repeat(20),
            &*"dd".repeat(50),
            "773ea91e36800e46854db8ebd09181a72959098b3ef8c122d9635514ced565fe"),
        ("0102030405060708090a0b0c0d0e0f10111213141516171819",
            &*"cd".repeat(50),
            "82558a389a443c0ea4cc819899f2083a85f0faa3e578f8077a2e3ff46729665b"),
        (&*"0c".repeat(20),
            "546573742057697468205472756e636174696f6e",
            "a3b6167473100ee06e0c796c2955552b"),
        (&*"aa".repeat(131),
            "54657374205573696e67204c6172676572205468616e20426c6f636b2d53697a65204b6579202d2048617368204b6579204669727374",
            "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54"),
        (&*"aa".repeat(131),
            "5468697320697320612074657374207573696e672061206c6172676572207468616e20626c6f636b2d73697a65206b657920616e642061206c6172676572207468616e20626c6f636b2d73697a6520646174612e20546865206b6579206e6565647320746f20626520686173686564206265666f7265206265696e6720757365642062792074686520484d414320616c676f726974686d2e",
            "9b09ffa71b942fcb27635fbcd5b0e944bfdc63644f0713938a7f51535c3a35e2"),
    ] {
        let s = sortie("dist(hmac_signer(lire_octets(\"@1\"), lire_octets(\"@2\")))\n", &[clef, message]);
        assert!(s.len() == 65 && s.starts_with(attendu), "{message}\n{s}");
    }
    // Cas 2, qui est du texte : chaque argument en texte ou en octets.
    for (clef, message) in [("\"Jefe\"", "octets(\"what do ya want for nothing?\")"), ("octets(\"Jefe\")", "\"what do ya want for nothing?\"")] {
        assert_eq!(sortie(&format!("dist(hmac_signer({clef}, {message}))\n"), &[]),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843\n");
    }
}

/// Le défaut des versions publiées : deux fichiers de même taille avaient la
/// même empreinte, celle du mot « Octets(4) ».
#[test]
fn deux_fichiers_de_meme_taille_ont_des_empreintes_differentes() {
    assert_eq!(sortie(
        "quet a <- lire_octets(\"@1\")\n\
         quet b <- lire_octets(\"@2\")\n\
         dist(sha256(a) = sha256(b), md5(a) = md5(b), hmac_signer(\"k\", a) = hmac_signer(\"k\", b), hmac_signer(a, \"m\") = hmac_signer(b, \"m\"))\n\
         dist(sha256(a) = sha256(\"Octets(4)\"), md5(a) = md5(\"Octets(4)\"))\n\
         dist(hacher_sha256(a) = sha256(a), hacher_md5(a) = md5(a))\n", &["00010203", "fffefdfc"]),
        "faux faux faux faux\nfaux faux\nvrai vrai\n");
}

/// Rien ne change pour le reste : valeurs écrites par la 2.34.0 publiée.
#[test]
fn les_empreintes_des_textes_et_des_nombres_ne_changent_pas() {
    assert_eq!(sortie(
        "dist(sha256(\"été\"))\ndist(sha256(12))\ndist(sha256([1, 2]))\ndist(sha256(nul))\ndist(md5(\"été\"))\ndist(md5(1.5))\n\
         dist(hmac_signer(\"clef\", \"été\"))\ndist(hmac_signer(12, 34))\n", &[]), "\
bd010c64132bf5cae8aea89f6762515727dcf68a5dd1de813c87f50a16c4513c
6b51d431df5d7f141cbececcf79edf3dd861c3b4069f0b11661a3eefacbba918
3a316d6d3226f84c1e46e4447fa8d5fd800bff4a1bc6498152523cd4a602b69b
99e6242759016035192f8efe5f53878a355026b61b0da04e0b56942148936eb2
deaf6a1e9612a4d8c221e68ee23d58d2
6008647277c4454cecd97d33c069f0ca
489778883d82da066e1ffa6ddc9f893458f7e5ae7a16535e90f99c6e707eead7
05063b666014df7341be1fa79ac2164ed360a7eec62be6b917045fed44df1f16
");
    for f in ["sha256", "md5", "hmac_signer"] {
        assert_eq!(message(&format!("{f}()\n"), &[]), format!("Ligne 1 — {f}(): argument requis."));
    }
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

/// Une empreinte fabriquée ne peut pas bloquer la machine : au plus 256 Mio de
/// mémoire, et mémoire × passes au plus 1 Gio. Refusée avant tout calcul, même
/// juste au-dessus de la limite ou avec d'autres variantes d'Argon2.
#[test]
fn des_reglages_demesures_sont_refuses() {
    for (r, (mio, passes)) in [
        ("m=4294967295,t=4294967295,p=16777215", (4194304, 4294967295u32)),
        ("m=2097152,t=1,p=1", (2048, 1)),
        ("m=262145,t=1,p=1", (257, 1)),
        ("m=262144,t=5,p=1", (256, 5)),
        ("m=19456,t=4000000000,p=1", (19, 4000000000)),
        ("m=8,t=131073,p=1", (1, 131073)),
    ] {
        for sorte in ["argon2id", "argon2i", "argon2d"] {
            let debut = std::time::Instant::now();
            assert_eq!(message(&format!(
                "verifier_mdp(\"a\", \"${sorte}$v=19${r}$oKGio6SlpqeoqaqrrK2urw$Uy5fADtzPIxVD4fyVaFiDhfAlypfrd6mY1ZkWJQf5Fc\")\n"), &[]),
                format!("Ligne 1 — verifier_mdp() : cette empreinte Argon2 demande trop de calcul (mémoire : {mio} Mio, passes : {passes}). \
                    Limites : 256 Mio, et 1024 Mio pour la mémoire multipliée par les passes."), "{sorte} {r}");
            assert!(debut.elapsed().as_secs() < 20, "{sorte} {r}");
        }
    }
}

/// Le plus grand réglage « modéré » de libsodium (256 Mio, 3 passes) reste
/// accepté. Empreinte calculée par OpenSSL.
#[test]
fn un_grand_reglage_courant_est_accepte() {
    let e = "$argon2id$v=19$m=262144,t=3,p=1$oKGio6SlpqeoqaqrrK2urw$VbxIlsIgKyPeqoNfdhR37sfSWUIdz9QqXFarr7y5dfM";
    assert_eq!(sortie(&format!("dist verifier_mdp(\"motdepasse\", \"{e}\")\n"), &[]), "vrai\n");
}

/// Un mot de passe en octets est pris pour ses octets, pas pour « Octets(8) ».
#[test]
fn un_mot_de_passe_en_octets() {
    assert_eq!(sortie(
        "quet e <- hacher_mdp(octets(\"12345678\"))\n\
         dist(verifier_mdp(octets(\"12345678\"), e), verifier_mdp(\"12345678\", e), verifier_mdp(octets(\"abcdefgh\"), e))\n", &[]),
        "vrai vrai faux\n");
}

/// Avec un sel choisi aussi : un mauvais mot de passe de même longueur est
/// refusé. Empreintes calculées à part (Python, `hashlib`).
#[test]
fn un_mot_de_passe_en_octets_avec_un_sel_choisi() {
    for nom in ["hacher_mdp", "clef_depuis_mdp", "cle_depuis_mdp"] {
        assert_eq!(sortie(&format!(
            "quet e <- {nom}(octets(\"12345678\"), \"sel\")\n\
             dist e\n\
             dist(verifier_mdp(octets(\"12345678\"), e), verifier_mdp(\"12345678\", e))\n\
             dist(verifier_mdp(octets(\"abcdefgh\"), e), verifier_mdp(octets(\"12345679\"), e), verifier_mdp(\"abcdefgh\", e))\n\
             dist {nom}(lire_octets(\"@1\"), \"sel\")\n\
             dist {nom}(\"12345678\", \"sel\") = e\n"), &["00ff800a"]),
            "sel$39145aa16e384a0b3c07399dc5e5cbfb842ef8e78e450d765a66a3ad89bc741a\n\
             vrai vrai\nfaux faux faux\n\
             sel$c1435cb9182b267a0494efcd5c3b94d3bf020b8aa87323ae35694f897e61306e\nvrai\n");
    }
}

/// Une empreinte que la 2.34.0 a faite d'un mot de passe en octets ne contient
/// que sa longueur : elle n'accepte plus rien, pas même « Octets(8) » écrit en
/// toutes lettres, qui donnerait la même empreinte.
#[test]
fn une_empreinte_de_la_2_34_0_faite_sur_des_octets_n_accepte_rien() {
    let e = "sel$44eb6328125271b2e266716e413fa588e1f7e3dbae44f8edd18e9c220b32788a";
    assert_eq!(sortie(&format!(
        "dist(verifier_mdp(octets(\"12345678\"), \"{e}\"), verifier_mdp(octets(\"abcdefgh\"), \"{e}\"), verifier_mdp(\"12345678\", \"{e}\"))\n\
         dist(verifier_mdp(\"Octets(8)\", \"{e}\"), verifier_mdp(octets(\"Octets(8)\"), \"{e}\"))\n"), &[]),
        "faux faux faux\nfaux faux\n");
}

/// Un sel en octets devenait « Octets(4) », le même pour tous les sels de
/// quatre octets.
#[test]
fn un_sel_en_octets_est_refuse() {
    assert_eq!(message("dist hacher_mdp(\"12345678\", octets(\"sel1\"))\n", &[]),
        "Ligne 1 — hacher_mdp() : le sel doit être un texte, pas des octets. \
         Le plus sûr est de ne pas le choisir : hacher_mdp(mdp) en tire un au hasard.");
    // Un nombre : comme avant.
    assert_eq!(sortie("dist hacher_mdp(12345678, 42)\n", &[]),
        "42$aa0d7215881f14f900610708ba86466d00d3059577753edc974507b9c3e2ecae\n");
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
        "vrai\n",
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad\n",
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
