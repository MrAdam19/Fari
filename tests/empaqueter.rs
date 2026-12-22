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
