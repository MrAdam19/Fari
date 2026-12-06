//! Tests d'intégration des fonctions SQL de Fari (`ouvrir_bd`, `executer_sql`,
//! `requete_sql`, `requete_une_sql`, `fermer_bd`) — moteur Turso, compatible
//! SQLite, écrit en Rust.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

static COMPTEUR: AtomicU32 = AtomicU32::new(0);

/// Dossier temporaire propre à un test.
fn dossier(nom: &str) -> PathBuf {
    let id = COMPTEUR.fetch_add(1, Ordering::SeqCst);
    let d = std::env::temp_dir().join(format!("fari_sql_{}_{}_{}", std::process::id(), id, nom));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn run(dir: &Path, src: &str) -> String {
    let f = dir.join("essai.fari");
    std::fs::write(&f, src).unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_fari")).arg(&f).output().expect("lancement de fari");
    let out = String::from_utf8_lossy(&o.stdout).into_owned();
    assert!(o.status.success(), "fari a échoué :\n{}\n{}", out, String::from_utf8_lossy(&o.stderr));
    out
}

#[test]
fn types_parametres_et_erreurs() {
    let d = dossier("types");
    let out = run(&d, r#"
quet bd <- ouvrir_bd(":memory:")
executer_sql(bd, "CREATE TABLE t (id INTEGER PRIMARY KEY, nom TEXT, prix REAL, note INTEGER, donnees BLOB)")
executer_sql(bd, "INSERT INTO t (nom, prix, note, donnees) VALUES (?1, ?2, ?3, ?4)", "Pomme é ✦", 1.5, 3, octets("abc"))
executer_sql(bd, "INSERT INTO t (nom, prix, note, donnees) VALUES (?1, ?2, ?3, ?4)", "Poire", 2.25, nul, nul)
dist requete_sql(bd, "SELECT * FROM t ORDER BY id")
dist requete_une_sql(bd, "SELECT count(*) AS n, sum(prix) AS total FROM t")
dist requete_une_sql(bd, "SELECT * FROM t WHERE id = 99")
dist requete_une_sql(bd, "SELECT length(donnees) AS l, typeof(donnees) AS ty FROM t WHERE id = 1")
assaier:
    executer_sql(bd, "INSERT INTO inexistante VALUES (1)")
si damno e:
    dist "erreur attrapée"
ci fine
fermer_bd(bd)
assaier:
    requete_sql(bd, "SELECT 1")
si damno e:
    dist "connexion fermée"
ci fine
"#);
    assert_eq!(out, concat!(
        "[{id: 1, nom: \"Pomme é ✦\", prix: 1.5, note: 3, donnees: Octets(3)}, {id: 2, nom: \"Poire\", prix: 2.25, note: nul, donnees: nul}]\n",
        "{n: 2, total: 3.75}\n",
        "nul\n",
        "{l: 3, ty: \"blob\"}\n",
        "erreur attrapée\n",
        "connexion fermée\n",
    ));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn fichier_persistant_et_format_sqlite() {
    let d = dossier("fichier");
    let bd = d.join("donnees.db");
    run(&d, &format!(r#"
quet bd <- ouvrir_bd("{bd}")
executer_sql(bd, "CREATE TABLE notes (id INTEGER PRIMARY KEY AUTOINCREMENT, texte TEXT)")
executer_sql(bd, "INSERT INTO notes (texte) VALUES (?1)", "première")
executer_sql(bd, "INSERT INTO notes (texte) VALUES (?1)", "seconde")
fermer_bd(bd)
"#, bd = bd.display()));
    // Format de fichier SQLite standard (en-tête de 16 octets).
    let octets = std::fs::read(&bd).unwrap();
    assert_eq!(&octets[..16], b"SQLite format 3\0");
    // Relu par un autre processus.
    let out = run(&d, &format!(r#"
quet bd <- ouvrir_bd("{bd}")
dist requete_sql(bd, "SELECT id, texte FROM notes ORDER BY id")
"#, bd = bd.display()));
    assert_eq!(out, "[{id: 1, texte: \"première\"}, {id: 2, texte: \"seconde\"}]\n");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn deux_ouvertures_du_meme_fichier() {
    let d = dossier("partage");
    let bd = d.join("partage.db");
    let out = run(&d, &format!(r#"
quet a <- ouvrir_bd("{bd}")
quet b <- ouvrir_bd("{bd}")
executer_sql(a, "CREATE TABLE t (x INTEGER)")
executer_sql(a, "INSERT INTO t VALUES (?1)", 7)
dist requete_une_sql(b, "SELECT x FROM t")
fermer_bd(a)
executer_sql(b, "INSERT INTO t VALUES (?1)", 8)
dist requete_une_sql(b, "SELECT sum(x) AS s FROM t")
fermer_bd(b)
"#, bd = bd.display()));
    assert_eq!(out, "{x: 7}\n{s: 15}\n");
    let _ = std::fs::remove_dir_all(&d);
}
