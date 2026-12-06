//! Bases de données SQL de Fari : Turso, moteur compatible SQLite (mêmes
//! fichiers `.db`, même SQL) écrit en Rust — plus de SQLite en C.
//!
//! Interface synchrone (l'API de Turso est asynchrone ; `pollster` attend
//! chaque opération). Toutes les ouvertures d'un même fichier dans un
//! processus partagent un seul objet `Database` — le thread serveur
//! d'ActivityPub et le thread appelant écrivent donc dans la même base sans se
//! gêner ; il est fermé (journal WAL reporté dans le fichier) quand sa
//! dernière connexion se ferme.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::time::Duration;

use pollster::block_on;

pub use turso::Value as Valeur;

/// Une base ouverte, partagée par ses connexions.
struct Base {
    db: turso::Database,
    /// Fichier sur disque (`None` : base en mémoire).
    fichier: Option<PathBuf>,
}

impl Drop for Base {
    fn drop(&mut self) {
        // Dernière connexion fermée : reporter le journal WAL dans le fichier,
        // pour que le `.db` seul contienne tout (copie, autre outil SQLite).
        if self.fichier.is_some() {
            if let Ok(c) = self.db.connect() {
                let _ = block_on(c.execute("PRAGMA wal_checkpoint(TRUNCATE)", ()));
            }
        }
    }
}

fn ouvertes() -> &'static Mutex<HashMap<PathBuf, Weak<Base>>> {
    static OUVERTES: OnceLock<Mutex<HashMap<PathBuf, Weak<Base>>>> = OnceLock::new();
    OUVERTES.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Chemin absolu servant de clé (le fichier peut ne pas exister encore).
fn cle(chemin: &str) -> PathBuf {
    let p = Path::new(chemin);
    let absolu = if p.is_absolute() { p.to_path_buf() } else { std::env::current_dir().unwrap_or_default().join(p) };
    match (absolu.parent().and_then(|d| d.canonicalize().ok()), absolu.file_name()) {
        (Some(d), Some(n)) => d.join(n),
        _ => absolu,
    }
}

/// Connexion à une base.
pub struct Connexion {
    conn: turso::Connection,
    _base: Arc<Base>,
}

/// Ouvre (ou crée) la base `chemin` ; `:memory:` ou `""` : base en mémoire,
/// propre à cette connexion.
pub fn ouvrir(chemin: &str) -> Result<Connexion, String> {
    let base = if chemin.is_empty() || chemin == ":memory:" {
        let db = block_on(turso::Builder::new_local(":memory:").build()).map_err(|e| e.to_string())?;
        Arc::new(Base { db, fichier: None })
    } else {
        let cle = cle(chemin);
        let mut table = ouvertes().lock().unwrap_or_else(|e| e.into_inner());
        table.retain(|_, b| b.strong_count() > 0);
        match table.get(&cle).and_then(Weak::upgrade) {
            Some(b) => b,
            None => {
                let db = block_on(turso::Builder::new_local(chemin).build()).map_err(|e| e.to_string())?;
                let b = Arc::new(Base { db, fichier: Some(cle.clone()) });
                table.insert(cle, Arc::downgrade(&b));
                b
            }
        }
    };
    let conn = base.db.connect().map_err(|e| e.to_string())?;
    // Une autre connexion qui écrit au même instant : attendre plutôt
    // qu'échouer tout de suite.
    let _ = conn.busy_timeout(Duration::from_secs(5));
    Ok(Connexion { conn, _base: base })
}

impl Connexion {
    /// Exécute une instruction ; renvoie le nombre de lignes modifiées.
    pub fn executer(&self, sql: &str, params: Vec<Valeur>) -> Result<u64, String> {
        block_on(self.conn.execute(sql, params)).map_err(|e| e.to_string())
    }

    /// Exécute plusieurs instructions séparées par `;` (sans paramètres).
    pub fn executer_lot(&self, sql: &str) -> Result<(), String> {
        block_on(self.conn.execute_batch(sql)).map_err(|e| e.to_string())
    }

    /// Requête : noms des colonnes et lignes.
    pub fn requete(&self, sql: &str, params: Vec<Valeur>) -> Result<(Vec<String>, Vec<Vec<Valeur>>), String> {
        block_on(async {
            let mut st = self.conn.prepare(sql).await.map_err(|e| e.to_string())?;
            let noms = st.column_names();
            let mut lignes_lues = st.query(params).await.map_err(|e| e.to_string())?;
            let n = noms.len();
            let mut lignes = Vec::new();
            while let Some(r) = lignes_lues.next().await.map_err(|e| e.to_string())? {
                let mut ligne = Vec::with_capacity(n);
                for i in 0..n {
                    ligne.push(r.get_value(i).map_err(|e| e.to_string())?);
                }
                lignes.push(ligne);
            }
            Ok((noms, lignes))
        })
    }
}

/// Valeur texte.
pub fn texte(s: &str) -> Valeur {
    Valeur::Text(s.to_string())
}

/// Texte facultatif (`NULL` si absent).
pub fn texte_ou_nul(s: Option<&str>) -> Valeur {
    s.map_or(Valeur::Null, texte)
}

/// Lit une colonne texte (`NULL` → `None`).
pub fn lire_texte(v: &Valeur) -> Result<Option<String>, String> {
    match v {
        Valeur::Null => Ok(None),
        Valeur::Text(s) => Ok(Some(s.clone())),
        Valeur::Integer(n) => Ok(Some(n.to_string())),
        Valeur::Real(f) => Ok(Some(f.to_string())),
        Valeur::Blob(_) => Err("colonne binaire là où un texte est attendu.".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memoire_et_types() {
        let c = ouvrir(":memory:").unwrap();
        c.executer_lot("CREATE TABLE t (a INTEGER, b REAL, c TEXT, d BLOB); INSERT INTO t VALUES (1, 2.5, 'é', x'00ff');").unwrap();
        assert_eq!(c.executer("INSERT INTO t VALUES (?1, ?2, ?3, ?4)", vec![Valeur::Integer(-7), Valeur::Null, texte("x"), Valeur::Blob(vec![1])]).unwrap(), 1);
        let (noms, lignes) = c.requete("SELECT a, b, c, d FROM t ORDER BY a", vec![]).unwrap();
        assert_eq!(noms, ["a", "b", "c", "d"]);
        assert_eq!(lignes.len(), 2);
        assert_eq!(lignes[1][0], Valeur::Integer(1));
        assert_eq!(lignes[1][1], Valeur::Real(2.5));
        assert_eq!(lignes[1][2], texte("é"));
        assert_eq!(lignes[1][3], Valeur::Blob(vec![0, 255]));
        assert_eq!(lignes[0][1], Valeur::Null);
        // Deux bases en mémoire sont indépendantes.
        assert!(ouvrir(":memory:").unwrap().requete("SELECT * FROM t", vec![]).is_err());
    }

    #[test]
    fn fichier_partage_entre_ouvertures() {
        let f = std::env::temp_dir().join(format!("fari_bd_{}.db", std::process::id()));
        let _ = std::fs::remove_file(&f);
        let chemin = f.to_string_lossy().into_owned();
        {
            let a = ouvrir(&chemin).unwrap();
            let b = ouvrir(&chemin).unwrap();
            a.executer_lot("CREATE TABLE t (x INTEGER); INSERT INTO t VALUES (1);").unwrap();
            assert_eq!(b.requete("SELECT count(*) FROM t", vec![]).unwrap().1[0][0], Valeur::Integer(1));
        }
        // Rouverte après fermeture : les données sont dans le fichier.
        let c = ouvrir(&chemin).unwrap();
        assert_eq!(c.requete("SELECT x FROM t", vec![]).unwrap().1[0][0], Valeur::Integer(1));
        drop(c);
        let _ = std::fs::remove_file(&f);
        let _ = std::fs::remove_file(format!("{chemin}-wal"));
    }
}
