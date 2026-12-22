//! `fari --empaqueter` : le programme produit se lance seul, ailleurs, avec
//! ses modules, ses arguments et son code de sortie.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU32, Ordering};

static COMPTEUR: AtomicU32 = AtomicU32::new(0);

fn dossier() -> PathBuf {
    let id = COMPTEUR.fetch_add(1, Ordering::SeqCst);
    let d = std::env::temp_dir().join(format!("fari_paquet_{}_{id}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("dossier temporaire");
    d
}

fn ecrire(d: &Path, nom: &str, texte: &str) {
    let p = d.join(nom);
    std::fs::create_dir_all(p.parent().expect("parent")).expect("dossier");
    std::fs::write(p, texte).expect("écriture");
}

fn fari(d: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_fari")).args(args).current_dir(d).output().expect("lancement de fari")
}

fn texte(o: &[u8]) -> String {
    String::from_utf8_lossy(o).into_owned()
}

#[test]
fn programme_autonome() {
    let d = dossier();
    ecrire(&d, "jeu.fari", r#"querre "outils/salut" comme S
querre double de "calcul"
a <- arguments()
dist a[2..]
dist S.salut("monde")
dist double(21)
si longueur(a) > 1 et a[2] == "--sortie-3": sortir(3)
"#);
    ecrire(&d, "outils/salut.fari", "savir salut(n):\n    rendre \"Bonjour, \" + n\nci fine\n");
    ecrire(&d, "calcul.fari", "querre \"outils/facteur\"\nsavir double(x):\n    rendre x * FACTEUR\nci fine\n");
    ecrire(&d, "outils/facteur.fari", "FACTEUR <- 2\n");

    let o = fari(&d, &["--empaqueter", "jeu.fari", "-o", "jeu"]);
    assert!(o.status.success(), "{}{}", texte(&o.stdout), texte(&o.stderr));
    assert!(texte(&o.stdout).contains("jeu : programme autonome (jeu.fari, 3 modules,"), "{}", texte(&o.stdout));

    // Lancé d'un autre dossier, où aucun module n'existe.
    let ailleurs = dossier();
    let prog = d.join("jeu");
    let o = Command::new(&prog).args(["un", "deux"]).current_dir(&ailleurs).output().expect("lancement du programme");
    assert!(o.status.success(), "{}", texte(&o.stderr));
    assert_eq!(texte(&o.stdout), "[\"un\", \"deux\"]\nBonjour, monde\n42\n");

    // Les options de fari vont au script.
    let o = Command::new(&prog).arg("--help").current_dir(&ailleurs).output().expect("programme");
    assert!(texte(&o.stdout).starts_with("[\"--help\"]\n"), "{}", texte(&o.stdout));
    let o = Command::new(&prog).arg("--sortie-3").current_dir(&ailleurs).output().expect("programme");
    assert_eq!(o.status.code(), Some(3));

    let _ = std::fs::remove_dir_all(&d);
    let _ = std::fs::remove_dir_all(&ailleurs);
}

#[test]
fn erreurs_avant_d_empaqueter() {
    let d = dossier();
    ecrire(&d, "a.fari", "dist 1\nquerre \"absent\"\n");
    let o = fari(&d, &["--empaqueter", "a.fari"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(texte(&o.stderr).contains("module « absent.fari » introuvable (a.fari, ligne 2)"), "{}", texte(&o.stderr));
    assert!(!d.join("a").exists() && !d.join("a.partiel").exists());

    ecrire(&d, "b.fari", "querre \"m\"\n");
    ecrire(&d, "m.fari", "dist (1 +\n");
    let o = fari(&d, &["--empaqueter", "b.fari"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(texte(&o.stderr).contains("m.fari"), "{}", texte(&o.stderr));

    let o = fari(&d, &["--empaqueter"]);
    assert_eq!(o.status.code(), Some(2));
    let o = fari(&d, &["--empaqueter", "a.fari", "-o"]);
    assert_eq!(o.status.code(), Some(2));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn nom_par_defaut() {
    let d = dossier();
    ecrire(&d, "bonjour.fari", "dist \"bonjour\"\n");
    let o = fari(&d, &["--empaqueter", "bonjour.fari"]);
    assert!(o.status.success(), "{}", texte(&o.stderr));
    let o = Command::new(d.join("bonjour")).output().expect("programme");
    assert_eq!(texte(&o.stdout), "bonjour\n");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn fichiers_embarques() {
    let d = dossier();
    ecrire(&d, "lecteur.fari", r#"dist lire("donnees/message.txt")
dist longueur(lire_octets("./donnees/sous/octets.bin"))
dist trier(lister_dossier("donnees"))
dist [existe("donnees/message.txt"), existe("donnees/absent.txt")]
dist lire_csv("donnees/table.csv")[1]["nom"]
ecrire("sortie.txt", "écrit sur le disque")
dist lire("sortie.txt")
"#);
    ecrire(&d, "donnees/message.txt", "Bonjour depuis le paquet");
    ecrire(&d, "donnees/table.csv", "nom,age\nAda,36\n");
    std::fs::create_dir_all(d.join("donnees/sous")).expect("dossier");
    std::fs::write(d.join("donnees/sous/octets.bin"), [0u8, 255, 128, 7]).expect("binaire");

    let o = fari(&d, &["--empaqueter", "lecteur.fari", "--avec", "donnees", "-o", "lecteur"]);
    assert!(o.status.success(), "{}", texte(&o.stderr));
    assert!(texte(&o.stdout).contains("(lecteur.fari, 3 fichiers,"), "{}", texte(&o.stdout));

    let ailleurs = dossier();
    let cache = dossier();
    let lancer = || Command::new(d.join("lecteur")).current_dir(&ailleurs).env("XDG_CACHE_HOME", &cache).output().expect("programme");
    let attendu = "Bonjour depuis le paquet\n4\n[\"message.txt\", \"sous\", \"table.csv\"]\n[vrai, faux]\nAda\nécrit sur le disque\n";
    let o = lancer();
    assert!(o.status.success(), "{}", texte(&o.stderr));
    assert_eq!(texte(&o.stdout), attendu);
    // Extraits une seule fois, dans le cache donné.
    let extraits: Vec<_> = std::fs::read_dir(cache.join("fari/paquets")).expect("cache").filter_map(Result::ok).collect();
    assert_eq!(extraits.len(), 1, "{extraits:?}");
    let o = lancer();
    assert_eq!(texte(&o.stdout), attendu);
    assert_eq!(std::fs::read_dir(cache.join("fari/paquets")).expect("cache").count(), 1);
    assert!(ailleurs.join("sortie.txt").is_file());

    // Un chemin absolu ou qui remonte est refusé.
    let o = fari(&d, &["--empaqueter", "lecteur.fari", "--avec", "../x"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(texte(&o.stderr).contains("chemin relatif"), "{}", texte(&o.stderr));
    let o = fari(&d, &["--empaqueter", "lecteur.fari", "--avec", "absent"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(texte(&o.stderr).contains("« absent » introuvable"), "{}", texte(&o.stderr));
    for x in [&d, &ailleurs, &cache] {
        let _ = std::fs::remove_dir_all(x);
    }
}

#[test]
fn arguments_du_script() {
    // `arguments()` : le script puis ses arguments, quel que soit le
    // lancement ; un fil les voit aussi, et `attendre(fil)` rend son résultat.
    let d = dossier();
    ecrire(&d, "a.fari", "dist arguments()\nsavir g():\n    rendre arguments()[2..]\nci fine\ndist attendre(fil(g))\n");
    let attendu = "[\"a.fari\", \"x\", \"y\"]\n[\"x\", \"y\"]\n";
    let o = fari(&d, &["a.fari", "x", "y"]);
    assert_eq!(texte(&o.stdout), attendu, "{}", texte(&o.stderr));
    let o = fari(&d, &["--shell", "a.fari", "x", "y"]);
    assert_eq!(texte(&o.stdout), attendu, "{}", texte(&o.stderr));
    let _ = std::fs::remove_dir_all(&d);
}

/// Le système de cette machine, écrit comme `--cible`.
fn ici() -> String {
    format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH)
}

/// Un autre système Linux que celui-ci.
fn autre_linux() -> &'static str {
    if ici() == "linux-x86_64" { "linux-aarch64" } else { "linux-x86_64" }
}

/// Un faux fari : l'en-tête d'un exécutable de `cible`, la signature des
/// paquets (celle que tout fari récent contient), du remplissage.
fn faux_fari(cible: &str) -> Vec<u8> {
    let mut o = vec![0u8; 4096];
    if cible.starts_with("windows") {
        o[..2].copy_from_slice(b"MZ");
        o[0x3C] = 0x80;
        o[0x80..0x84].copy_from_slice(b"PE\0\0");
        o[0x84..0x86].copy_from_slice(&0x8664u16.to_le_bytes());
    } else {
        o[..4].copy_from_slice(b"\x7fELF");
        o[5] = 1;
        o[18] = if cible == "linux-aarch64" { 0xB7 } else { 0x3E };
    }
    o[1000..1016].copy_from_slice(b"\0FARI-PAQUET-v1\0");
    o
}

/// Archive .tar.gz d'une release : un seul fichier, « fari ».
fn archive(programme: &[u8]) -> Vec<u8> {
    let mut tar = vec![0u8; 512];
    tar[..4].copy_from_slice(b"fari");
    tar[124..136].copy_from_slice(format!("{:011o}\0", programme.len()).as_bytes());
    tar[156] = b'0';
    tar.extend_from_slice(programme);
    tar.resize(tar.len().div_ceil(512) * 512 + 1024, 0);
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    std::io::Write::write_all(&mut gz, &tar).expect("gzip");
    gz.finish().expect("gzip")
}

/// Petit serveur HTTP local : sert `fichiers` (chemin → contenu), 404 pour
/// le reste ; rend son port et le compteur des demandes.
fn serveur(fichiers: Vec<(String, Vec<u8>)>) -> (u16, std::sync::Arc<AtomicU32>) {
    use std::io::{BufRead, BufReader, Write};
    let ecoute = std::net::TcpListener::bind("127.0.0.1:0").expect("port local");
    let port = ecoute.local_addr().expect("adresse").port();
    let demandes = std::sync::Arc::new(AtomicU32::new(0));
    let compte = demandes.clone();
    std::thread::spawn(move || {
        for flux in ecoute.incoming() {
            let Ok(mut flux) = flux else { continue };
            let mut lecteur = BufReader::new(flux.try_clone().expect("flux"));
            let mut demande = String::new();
            if lecteur.read_line(&mut demande).is_err() {
                continue;
            }
            loop {
                let mut l = String::new();
                if lecteur.read_line(&mut l).map(|n| n == 0).unwrap_or(true) || l == "\r\n" {
                    break;
                }
            }
            compte.fetch_add(1, Ordering::SeqCst);
            let chemin = demande.split_whitespace().nth(1).unwrap_or("");
            let (statut, corps) = match fichiers.iter().find(|(c, _)| c == chemin) {
                Some((_, o)) => ("200 OK", o.clone()),
                None => ("404 Not Found", b"introuvable".to_vec()),
            };
            let _ = flux.write_all(format!("HTTP/1.1 {statut}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", corps.len()).as_bytes());
            let _ = flux.write_all(&corps);
        }
    });
    (port, demandes)
}

/// `fari` avec un cache et une adresse de releases donnés.
fn fari_avec(d: &Path, cache: &Path, source: &str, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_fari")).args(args).current_dir(d)
        .env("XDG_CACHE_HOME", cache).env("LOCALAPPDATA", cache).env("FARI_EMPAQUETER_SOURCE", source)
        .output().expect("lancement de fari")
}

#[test]
fn pour_un_autre_systeme() {
    use sha2::Digest;
    let d = dossier();
    let cache = dossier();
    ecrire(&d, "jeu.fari", "dist \"bonjour d'ailleurs\"\n");
    let cible = autre_linux();
    let base = faux_fari(cible);
    let gz = archive(&base);
    let empreinte: String = sha2::Sha256::digest(&gz).iter().map(|o| format!("{o:02x}")).collect();
    let v = env!("CARGO_PKG_VERSION");
    let chemin = format!("/v{v}/fari-{cible}.tar.gz");
    let (port, demandes) = serveur(vec![(chemin.clone(), gz.clone()), (format!("{chemin}.sha256"), format!("{empreinte}  fari-{cible}.tar.gz\n").into_bytes())]);
    let source = format!("http://127.0.0.1:{port}");

    // Téléchargé une fois (archive + empreinte), puis repris du cache.
    let o = fari_avec(&d, &cache, &source, &["--empaqueter", "jeu.fari", "--cible", cible, "-o", "prog"]);
    assert!(o.status.success(), "{}", texte(&o.stderr));
    assert!(texte(&o.stdout).contains(&format!("prog : programme autonome pour {cible} (jeu.fari,")), "{}", texte(&o.stdout));
    let prog = std::fs::read(d.join("prog")).expect("programme");
    assert!(prog.starts_with(&base));
    assert!(prog.ends_with(b"\0FARI-PAQUET-v1\0"));
    assert!(prog.windows(9).any(|w| w == b"bonjour d"));
    assert_eq!(std::fs::read(cache.join(format!("fari/bases/{v}/{cible}/fari"))).expect("base gardée"), base);
    assert_eq!(demandes.load(Ordering::SeqCst), 2);
    let o = fari_avec(&d, &cache, &source, &["--empaqueter", "jeu.fari", "-c", cible, "-o", "prog2"]);
    assert!(o.status.success(), "{}", texte(&o.stderr));
    assert_eq!(demandes.load(Ordering::SeqCst), 2);
    assert_eq!(std::fs::read(d.join("prog2")).expect("programme"), prog);

    // Empreinte fausse, ou version pas publiée : rien n'est écrit.
    let (port, _) = serveur(vec![(chemin.clone(), gz), (format!("{chemin}.sha256"), b"0000".to_vec())]);
    let vide = dossier();
    let o = fari_avec(&d, &vide, &format!("http://127.0.0.1:{port}"), &["--empaqueter", "jeu.fari", "--cible", cible, "-o", "mauvais"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(texte(&o.stderr).contains("empreinte SHA-256") && texte(&o.stderr).contains("--base"), "{}", texte(&o.stderr));
    let (port, _) = serveur(vec![]);
    let o = fari_avec(&d, &vide, &format!("http://127.0.0.1:{port}"), &["--empaqueter", "jeu.fari", "--cible", cible, "-o", "mauvais"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(texte(&o.stderr).contains(&format!("pas de Fari {v} prêt pour {cible}")), "{}", texte(&o.stderr));
    assert!(!d.join("mauvais").exists());
    for x in [&d, &cache, &vide] {
        let _ = std::fs::remove_dir_all(x);
    }
}

#[test]
fn base_donnee() {
    let d = dossier();
    ecrire(&d, "jeu.fari", "dist \"avec une base\"\n");
    // Un vrai fari donné comme base : le programme se lance.
    std::fs::copy(env!("CARGO_BIN_EXE_fari"), d.join("mon_fari")).expect("copie de fari");
    let o = fari(&d, &["--empaqueter", "jeu.fari", "--base", "mon_fari", "-o", "prog"]);
    assert!(o.status.success(), "{}", texte(&o.stderr));
    let ailleurs = dossier();
    let o = Command::new(d.join("prog")).current_dir(&ailleurs).output().expect("programme");
    assert_eq!(texte(&o.stdout), "avec une base\n");

    // Le système vient de la base : « .exe » pour Windows.
    std::fs::write(d.join("fari.exe"), faux_fari("windows-x86_64")).expect("faux fari");
    let o = fari(&d, &["--empaqueter", "jeu.fari", "--base", "fari.exe"]);
    assert!(o.status.success(), "{}", texte(&o.stderr));
    assert!(texte(&o.stdout).contains("jeu.exe : programme autonome pour windows-x86_64"), "{}", texte(&o.stdout));
    assert!(std::fs::read(d.join("jeu.exe")).expect("programme").starts_with(b"MZ"));

    // Erreurs : pas un programme, mauvais système, système inconnu, vieux fari.
    ecrire(&d, "texte.txt", "pas un programme");
    let o = fari(&d, &["--empaqueter", "jeu.fari", "--base", "texte.txt"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(texte(&o.stderr).contains("n'est pas un programme pour l'un des systèmes connus"), "{}", texte(&o.stderr));
    let o = fari(&d, &["--empaqueter", "jeu.fari", "--base", "mon_fari", "--cible", autre_linux()]);
    assert_eq!(o.status.code(), Some(1));
    assert!(texte(&o.stderr).contains(&format!("pas pour {}", autre_linux())), "{}", texte(&o.stderr));
    let o = fari(&d, &["--empaqueter", "jeu.fari", "--cible", "amiga-68000"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(texte(&o.stderr).contains("système inconnu « amiga-68000 »"), "{}", texte(&o.stderr));
    let mut vieux = faux_fari(autre_linux());
    vieux[1000..1016].fill(0);
    std::fs::write(d.join("vieux"), vieux).expect("vieux fari");
    let o = fari(&d, &["--empaqueter", "jeu.fari", "--base", "vieux"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(texte(&o.stderr).contains("sait porter un programme"), "{}", texte(&o.stderr));
    for x in [&d, &ailleurs] {
        let _ = std::fs::remove_dir_all(x);
    }
}
