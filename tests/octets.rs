//! Des octets comptent pour leur contenu, pas pour ce que `dist` affiche
//! (« Octets(4) ») : dans un ensemble, dans `unique` et comme clef d'un
//! dictionnaire. Les fonctions qui écrivent du texte les refusent.

use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

static COMPTEUR: AtomicU32 = AtomicU32::new(0);

/// Lance le programme dans un dossier neuf, où `avant.txt` contient « avant » :
/// la sortie, les erreurs, et ce que `avant.txt` contient à la fin.
fn lancer(source: &str) -> (String, String, String) {
    let id = COMPTEUR.fetch_add(1, Ordering::SeqCst);
    let dossier = std::env::temp_dir().join(format!("fari_octets_{}_{id}", std::process::id()));
    std::fs::create_dir_all(&dossier).unwrap();
    std::fs::write(dossier.join("avant.txt"), "avant").unwrap();
    std::fs::write(dossier.join("essai.fari"), source).unwrap();
    let mut fari = Command::new(env!("CARGO_BIN_EXE_fari")).arg("essai.fari").current_dir(&dossier)
        .stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    let debut = Instant::now();
    while fari.try_wait().unwrap().is_none() {
        if debut.elapsed() > Duration::from_secs(60) {
            fari.kill().unwrap();
            panic!("ne finit pas : {source}");
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let r = fari.wait_with_output().unwrap();
    let avant = std::fs::read_to_string(dossier.join("avant.txt")).unwrap();
    let _ = std::fs::remove_dir_all(&dossier);
    let texte = |o: &[u8]| String::from_utf8_lossy(o).replace("\r\n", "\n");
    (texte(&r.stdout), texte(&r.stderr), avant)
}

/// Ce qu'affiche un programme où `a`, `a2` (mêmes octets) et `b` (autant
/// d'octets, mais d'autres) existent déjà.
fn sortie(source: &str) -> String {
    let (s, e, _) = lancer(&format!(
        "quet a <- octets(\"aaaa\")\nquet a2 <- octets(\"aaaa\")\nquet b <- octets(\"bbbb\")\n{source}"));
    assert_eq!(e, "", "{source}");
    s
}

// ─── Ensembles, unique ────────────────────────────────────────────────────────

#[test]
fn un_ensemble_distingue_les_octets_par_leur_contenu() {
    assert_eq!(sortie("\
quet s <- ensemble([a, b, a2])
dist(longueur(s), ensemble_contient(s, a2), ensemble_contient(s, octets(\"cccc\")))
dist(a2 in s, octets(\"cccc\") in s, octets(\"cccc\") non in s)
dist [octets_vers_texte(o) por cadhuna o in ensemble_liste(s)]
ensemble_retirer(s, a2)
dist(longueur(s), a in s, b in s)
ensemble_ajouter(s, a)
ensemble_ajouter(s, a2)
dist longueur(s)
"), "2 vrai faux\nvrai faux vrai\n[\"aaaa\", \"bbbb\"]\n1 faux vrai\n2\n");
}

#[test]
fn les_methodes_d_un_ensemble_aussi() {
    assert_eq!(sortie("\
quet s <- ensemble([a])
s.ajouter(a2)
dist(s.longueur(), s.contient(a2), s.contient(b))
s.ajouter(b)
dist s.longueur()
s.retirer(b)
dist(s.longueur(), s.contient(a))
quet t <- ensemble([b])
dist(s.union(t).longueur(), s.intersection(t).longueur(), s.difference(t).longueur())
"), "1 vrai faux\n2\n1 vrai\n2 0 1\n");
}

#[test]
fn unique_garde_des_octets_differents() {
    assert_eq!(sortie("\
dist [octets_vers_texte(o) por cadhuna o in unique([b, a, a2, b])]
dist longueur(dedoublonner([a, b, a2]))
dist longueur(unique([[a], [b], [a2]]))
dist longueur(unique([{\"k\": a}, {\"k\": b}, {\"k\": a2}]))
"), "[\"bbbb\", \"aaaa\"]\n2\n2\n2\n");
}

// ─── Clefs d'un dictionnaire ──────────────────────────────────────────────────

#[test]
fn un_dictionnaire_distingue_les_octets_par_leur_contenu() {
    assert_eq!(sortie("\
quet d <- {a: 1, b: 2}
dist(longueur(d), d[a2], d[b])
d[a2] <- 10
d[octets(\"cccc\")] <- 3
dist(longueur(d), d[a], d[b], d[octets(\"cccc\")])
dist(a2 in d, octets(\"dddd\") in d, octets(\"dddd\") non in d)
dist(d.contient(a), d.a_clef(octets(\"dddd\")), d.obtenir(b, 0), d.obtenir(octets(\"dddd\"), 0))
dist(d.retirer(b), longueur(d), b in d)
d.definir(b, 5)
dist(d[b], d[a])
quet c <- {o: longueur(o) por cadhuna o in [a, b, a2]}
dist(longueur(c), c[b])
"), "2 1 2\n3 10 2 3\nvrai faux vrai\nvrai faux 2 0\n2 2 faux\n5 10\n2 4\n");
}

#[test]
fn les_fonctions_qui_font_un_dictionnaire_aussi() {
    assert_eq!(sortie("\
savir soi_meme(o):
    rendre o
ci fine
quet f <- frequences([a, b, a2])
dist(longueur(f), f[a], f[b])
quet g <- grouper_par([a, b, a2], soi_meme)
dist(longueur(g), longueur(g[a]), longueur(g[b]))
quet z <- zip_dict([a, b], [1, 2])
dist(longueur(z), z[a], z[b])
quet p <- pivoter_dict({\"x\": a, \"y\": b})
dist(longueur(p), p[a], p[b])
quet c <- config_creer()
config_definir(c, a, 1)
config_definir(c, b, 2)
dist(longueur(c), config_obtenir(c, a2), c[b])
"), "2 2 1\n2 2 1\n2 1 2\n2 x y\n2 1 2\n");
}

#[test]
fn les_noeuds_d_un_graphe_aussi() {
    assert_eq!(sortie("\
quet g <- graphe_creer()
graphe_ajouter_noeud(g, a)
graphe_ajouter_noeud(g, b)
graphe_ajouter_noeud(g, octets(\"cccc\"))
graphe_ajouter_arete(g, a, b)
dist(graphe_degre(g, a2), graphe_degre(g, b), graphe_degre(g, octets(\"cccc\")))
dist(longueur(graphe_bfs(g, a)), longueur(graphe_dfs(g, a)))
"), "1 1 0\n2 2\n");
}

/// Les clefs restent du texte : celle d'octets les écrit tous, en hexadécimal,
/// et sert à relire la valeur.
#[test]
fn la_clef_ecrit_tous_les_octets() {
    assert_eq!(sortie("\
quet d <- {a: 1, octets(\"\"): 2, [b, 1]: 3}
dist d.clefs()
dist(d[d.clefs()[1]], d[\"Octets(4, 61616161)\"], d[octets(\"\")], d[[b, 1]])
dist(a, [a])
"), "[\"Octets(4, 61616161)\", \"Octets(0, )\", \"[Octets(4, 62626262), 1]\"]\n1 1 2 3\nOctets(4) [Octets(4)]\n");
    let (_, e, _) = lancer("quet d <- {\"x\": 1}\ndist d[octets(\"aaaa\")]\n");
    assert!(e.contains("Clé 'Octets(4)' introuvable."), "{e}");
}

/// Un texte, un nombre, une liste : les mêmes clefs que dans la 2.34.0.
#[test]
fn les_autres_clefs_ne_changent_pas() {
    assert_eq!(sortie("\
quet d <- {\"t\": 1, 2: 1, 2.5: 1, vrai: 1, nul: 1, [1, \"x\"]: 1, {\"k\": [1]}: 1}
dist d.clefs()
dist(longueur(ensemble([1, \"1\", 1.0, [1], [1]])), unique([3, 1, 3, \"1\"]))
"), "[\"t\", \"2\", \"2.5\", \"vrai\", \"nul\", \"[1, \\\"x\\\"]\", \"{k: [1]}\"]\n3 [3, 1]\n");
}

// ─── Ce qui s'écrit en texte ──────────────────────────────────────────────────

const REFUS: &str = "des octets ne s'écrivent pas dans un texte";

/// Une erreur claire, et le fichier d'avant reste intact.
#[test]
fn json_csv_yaml_et_reglages_refusent_des_octets() {
    for (appel, nom, lieu) in [
        ("dist json_texte(o)", "json_texte", "Octets(4)"),
        ("dist json_texte({\"nom\": \"Léa\", \"photo\": o})", "json_texte", "Octets(4), à [\"photo\"]"),
        ("dist json_texte([1, {\"p\": [2, o]}], faux)", "json_texte", "Octets(4), à [2][\"p\"][2]"),
        ("dist json_texte({\"s\": ensemble([o])})", "json_texte", "Octets(4), à [\"s\"]"),
        ("dist json_texte([partage(o)])", "json_texte", "Octets(4), à [1]"),
        ("ecrire_json(\"avant.txt\", {\"p\": o})", "ecrire_json", "Octets(4), à [\"p\"]"),
        ("dist ecrire_yaml({\"p\": o})", "ecrire_yaml", "Octets(4), à [\"p\"]"),
        ("config_sauvegarder(\"avant.txt\", {\"p\": o})", "config_sauvegarder", "Octets(4), à [\"p\"]"),
        ("ecrire_csv(\"avant.txt\", [[\"a\", \"b\"], [1, o]])", "ecrire_csv", "Octets(4), à [2][2]"),
        ("ecrire_csv(\"avant.txt\", [{\"p\": 1}, {\"p\": o}])", "ecrire_csv", "Octets(4), à [2][\"p\"]"),
        ("ecrire_csv(\"avant.txt\", [[1, [o]]])", "ecrire_csv", "Octets(4), à [1][2][1]"),
        ("env_definir(\"FARI_ESSAI\", o)", "env_definir", "Octets(4)"),
        ("env_definir(o, \"1\")", "env_definir", "Octets(4)"),
        ("http_post(\"http://127.0.0.1:9/\", {\"p\": o})", "http_post", "Octets(4), à [\"p\"]"),
    ] {
        let (s, e, avant) = lancer(&format!("quet o <- octets(\"abcd\")\n{appel}\n"));
        assert_eq!((s.as_str(), avant.as_str()), ("", "avant"), "{appel}");
        assert!(e.contains(&format!("Ligne 2 — {nom}() : {REFUS} ({lieu}). Convertissez-les d'abord : \
            base64_encoder(o) garde leur contenu exact ; octets_vers_texte(o) convient si c'est du texte.")), "{appel}\n{e}");
    }
}

/// Une liste qui se contient ne bloque pas la recherche des octets.
#[test]
fn des_octets_dans_une_liste_qui_se_contient() {
    let (_, e, _) = lancer("quet l <- [1]\nl.ajouter(l)\nl.ajouter(octets(\"abcd\"))\ndist json_texte(l)\n");
    assert!(e.contains("(Octets(4), à [3])"), "{e}");
}

/// Ce que le message conseille garde le contenu, et le reste s'écrit comme
/// dans la 2.34.0.
#[test]
fn les_conversions_conseillees_marchent() {
    assert_eq!(sortie("\
quet t <- json_texte({\"p\": base64_encoder(a), \"t\": octets_vers_texte(b)}, faux)
dist t
dist base64_vers_octets(json_analyser(t)[\"p\"]) = a
dist json_texte([1, 2.5, \"é\", vrai, nul, ensemble([1]), {a: 1}], faux)
env_definir(\"FARI_ESSAI\", 12)
dist env_var(\"FARI_ESSAI\")
ecrire_csv(\"x.csv\", [{\"n\": 1, \"l\": [1, 2]}])
dist lire(\"x.csv\")
"), "{\"p\":\"YWFhYQ==\",\"t\":\"bbbb\"}\nvrai\n\
[1,2.5,\"é\",true,null,\"Ensemble([1])\",{\"Octets(4, 61616161)\":1}]\n12\nn,l\n1,\"[1, 2]\"\n\n");
}

/// `http_post` envoie les octets eux-mêmes, comme un texte.
#[test]
fn http_post_envoie_les_vrais_octets() {
    for (corps, attendu) in [
        ("base64_vers_octets(\"AP+ACg==\")", &[0, 255, 128, 10][..]),
        ("\"été\"", "été".as_bytes()),
        ("json_texte({\"x\": 1}, faux)", b"{\"x\":1}"),
    ] {
        let serveur = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = serveur.local_addr().unwrap().port();
        let fil = std::thread::spawn(move || {
            let (mut c, _) = serveur.accept().unwrap();
            let (mut recu, mut bloc) = (Vec::new(), [0; 4096]);
            loop {
                let n = c.read(&mut bloc).unwrap();
                recu.extend_from_slice(&bloc[..n]);
                let Some(fin) = recu.windows(4).position(|f| f == b"\r\n\r\n") else { continue };
                let entete = String::from_utf8_lossy(&recu[..fin]).to_lowercase();
                let taille: usize = entete.lines().find_map(|l| l.strip_prefix("content-length:")).unwrap().trim().parse().unwrap();
                if recu.len() >= fin + 4 + taille {
                    c.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok").unwrap();
                    return (entete, recu[fin + 4..].to_vec());
                }
            }
        });
        assert_eq!(sortie(&format!("dist http_post(\"http://127.0.0.1:{port}/\", {corps}, \"image/png\")\n")), "ok\n");
        let (entete, recu) = fil.join().unwrap();
        assert_eq!(recu, attendu, "{corps}");
        assert!(entete.contains("content-type: image/png"), "{entete}");
    }
}
