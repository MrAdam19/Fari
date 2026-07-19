//! Stockage SQLite d'un acteur ActivityPub : clés, abonnés, suivis, boîtes de
//! réception/envoi. Une connexion par appel (ouverte/fermée à chaque fonction) —
//! SQLite gère nativement l'accès concurrent multi-connexions sur un même
//! fichier, ce qui est exactement ce qu'il faut ici : le thread serveur
//! (dans un `fil`) et le thread appelant peuvent toucher la même base sans
//! état Rust partagé (indispensable puisque `fil()` ne fait pas traverser les
//! ressources internes de l'Interpreter — seulement les `Value` Fari).

use rusqlite::{params, Connection};

pub struct ActorRow {
    pub private_pem: String,
    pub public_pem: String,
}

pub fn open(db_path: &str) -> Result<Connection, String> {
    let conn = Connection::open(db_path).map_err(|e| e.to_string())?;
    // Sans ça, `SQLITE_BUSY` (par défaut : échec immédiat) peut survenir dès
    // qu'une autre connexion tient le verrou d'écriture au même instant — le
    // commentaire ci-dessus décrit cet accès multi-connexions comme voulu,
    // donc il faut laisser SQLite réessayer plutôt qu'échouer tout de suite.
    // Exemple concret évité : `add_follower` réussit puis `add_inbox_item`
    // échoue sous contention → abonné enregistré mais Accept jamais construit
    // ni livré (état métier incohérent, pair distant voit un 500 confus).
    conn.busy_timeout(std::time::Duration::from_secs(5)).map_err(|e| e.to_string())?;
    conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS acteur (
            nom TEXT NOT NULL,
            domaine TEXT NOT NULL,
            cle_privee_pem TEXT NOT NULL,
            cle_publique_pem TEXT NOT NULL,
            cree_le TEXT NOT NULL,
            PRIMARY KEY (nom, domaine)
        );
        CREATE TABLE IF NOT EXISTS abonnes (
            nom TEXT NOT NULL,
            domaine TEXT NOT NULL,
            acteur_uri TEXT NOT NULL,
            inbox_uri TEXT NOT NULL,
            ajoute_le TEXT NOT NULL,
            PRIMARY KEY (nom, domaine, acteur_uri)
        );
        CREATE TABLE IF NOT EXISTS suivis (
            nom TEXT NOT NULL,
            domaine TEXT NOT NULL,
            acteur_uri TEXT NOT NULL,
            inbox_uri TEXT NOT NULL,
            statut TEXT NOT NULL,
            ajoute_le TEXT NOT NULL,
            PRIMARY KEY (nom, domaine, acteur_uri)
        );
        CREATE TABLE IF NOT EXISTS boite_reception (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            nom TEXT NOT NULL,
            domaine TEXT NOT NULL,
            activite_id TEXT NOT NULL,
            type_activite TEXT NOT NULL,
            expediteur TEXT,
            contenu TEXT,
            json_brut TEXT NOT NULL,
            recu_le TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS boite_envoi (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            nom TEXT NOT NULL,
            domaine TEXT NOT NULL,
            activite_id TEXT NOT NULL,
            type_activite TEXT NOT NULL,
            contenu TEXT,
            json_brut TEXT NOT NULL,
            publie_le TEXT NOT NULL
        );
        "
    ).map_err(|e| e.to_string())?;
    Ok(conn)
}

/// Crée l'acteur (clés générées) s'il n'existe pas encore ; renvoie ses clés
/// dans tous les cas (idempotent — appelé au début de chaque verbe AP pour
/// garantir que l'acteur existe sans exiger un appel de "création" séparé).
/// Idempotent **et** sûr sous concurrence : deux connexions (ex. le thread
/// serveur qui démarre + un appel explicite `ap_acteur_creer` au même
/// instant) peuvent toutes les deux voir "n'existe pas" avant qu'aucune n'ait
/// inséré (TOCTOU). `INSERT OR IGNORE` rend l'insertion elle-même sûre (la
/// perdante ne fait rien au lieu d'échouer sur la contrainte UNIQUE), et la
/// relecture systématique après coup renvoie toujours la ligne canonique
/// (les clés de la perdante, si elle en a généré, sont simplement jetées).
pub fn get_or_create_actor(conn: &Connection, nom: &str, domaine: &str) -> Result<ActorRow, String> {
    if let Some(row) = get_actor(conn, nom, domaine)? {
        return Ok(row);
    }
    let (priv_pem, pub_pem) = crate::activitypub::crypto::generate_keypair()?;
    let now = chrono::Utc::now().to_rfc3339();
    conn.execute(
        "INSERT OR IGNORE INTO acteur (nom, domaine, cle_privee_pem, cle_publique_pem, cree_le) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![nom, domaine, priv_pem, pub_pem, now],
    ).map_err(|e| e.to_string())?;
    get_actor(conn, nom, domaine)?
        .ok_or_else(|| "get_or_create_actor(): échec inattendu après insertion.".to_string())
}

pub fn get_actor(conn: &Connection, nom: &str, domaine: &str) -> Result<Option<ActorRow>, String> {
    conn.query_row(
        "SELECT cle_privee_pem, cle_publique_pem FROM acteur WHERE nom = ?1 AND domaine = ?2",
        params![nom, domaine],
        |row| Ok(ActorRow { private_pem: row.get(0)?, public_pem: row.get(1)? }),
    ).map_or_else(
        |e| if e == rusqlite::Error::QueryReturnedNoRows { Ok(None) } else { Err(e.to_string()) },
        |r| Ok(Some(r)),
    )
}

pub fn add_follower(conn: &Connection, nom: &str, domaine: &str, actor_uri: &str, inbox_uri: &str) -> Result<(), String> {
    let now = chrono::Utc::now().to_rfc3339();
    conn.execute(
        "INSERT OR REPLACE INTO abonnes (nom, domaine, acteur_uri, inbox_uri, ajoute_le) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![nom, domaine, actor_uri, inbox_uri, now],
    ).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn remove_follower(conn: &Connection, nom: &str, domaine: &str, actor_uri: &str) -> Result<(), String> {
    conn.execute(
        "DELETE FROM abonnes WHERE nom = ?1 AND domaine = ?2 AND acteur_uri = ?3",
        params![nom, domaine, actor_uri],
    ).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn list_followers(conn: &Connection, nom: &str, domaine: &str) -> Result<Vec<(String, String)>, String> {
    let mut stmt = conn.prepare(
        "SELECT acteur_uri, inbox_uri FROM abonnes WHERE nom = ?1 AND domaine = ?2 ORDER BY ajoute_le"
    ).map_err(|e| e.to_string())?;
    let rows = stmt.query_map(params![nom, domaine], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    }).map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

pub fn add_following(conn: &Connection, nom: &str, domaine: &str, actor_uri: &str, inbox_uri: &str, statut: &str) -> Result<(), String> {
    let now = chrono::Utc::now().to_rfc3339();
    conn.execute(
        "INSERT OR REPLACE INTO suivis (nom, domaine, acteur_uri, inbox_uri, statut, ajoute_le) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![nom, domaine, actor_uri, inbox_uri, statut, now],
    ).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn mark_following_accepted(conn: &Connection, nom: &str, domaine: &str, actor_uri: &str) -> Result<(), String> {
    conn.execute(
        "UPDATE suivis SET statut = 'accepte' WHERE nom = ?1 AND domaine = ?2 AND acteur_uri = ?3",
        params![nom, domaine, actor_uri],
    ).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn list_following(conn: &Connection, nom: &str, domaine: &str) -> Result<Vec<(String, String)>, String> {
    let mut stmt = conn.prepare(
        "SELECT acteur_uri, statut FROM suivis WHERE nom = ?1 AND domaine = ?2 ORDER BY ajoute_le"
    ).map_err(|e| e.to_string())?;
    let rows = stmt.query_map(params![nom, domaine], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    }).map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

pub fn add_inbox_item(conn: &Connection, nom: &str, domaine: &str, activity_id: &str, activity_type: &str, sender: Option<&str>, content: Option<&str>, raw_json: &str) -> Result<(), String> {
    let now = chrono::Utc::now().to_rfc3339();
    conn.execute(
        "INSERT INTO boite_reception (nom, domaine, activite_id, type_activite, expediteur, contenu, json_brut, recu_le) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![nom, domaine, activity_id, activity_type, sender, content, raw_json, now],
    ).map_err(|e| e.to_string())?;
    Ok(())
}

pub struct InboxItem {
    pub activity_id: String,
    pub activity_type: String,
    pub sender: Option<String>,
    pub content: Option<String>,
    pub received_at: String,
}

pub fn list_inbox(conn: &Connection, nom: &str, domaine: &str, limit: i64) -> Result<Vec<InboxItem>, String> {
    let mut stmt = conn.prepare(
        "SELECT activite_id, type_activite, expediteur, contenu, recu_le FROM boite_reception \
         WHERE nom = ?1 AND domaine = ?2 ORDER BY id DESC LIMIT ?3"
    ).map_err(|e| e.to_string())?;
    let rows = stmt.query_map(params![nom, domaine, limit], |row| {
        Ok(InboxItem {
            activity_id: row.get(0)?, activity_type: row.get(1)?,
            sender: row.get(2)?, content: row.get(3)?, received_at: row.get(4)?,
        })
    }).map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

pub fn add_outbox_item(conn: &Connection, nom: &str, domaine: &str, activity_id: &str, activity_type: &str, content: Option<&str>, raw_json: &str) -> Result<(), String> {
    let now = chrono::Utc::now().to_rfc3339();
    conn.execute(
        "INSERT INTO boite_envoi (nom, domaine, activite_id, type_activite, contenu, json_brut, publie_le) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![nom, domaine, activity_id, activity_type, content, raw_json, now],
    ).map_err(|e| e.to_string())?;
    Ok(())
}

pub struct OutboxItem {
    pub activity_id: String,
    pub activity_type: String,
    pub content: Option<String>,
    pub raw_json: String,
    pub published_at: String,
}

pub fn list_outbox(conn: &Connection, nom: &str, domaine: &str, limit: i64) -> Result<Vec<OutboxItem>, String> {
    let mut stmt = conn.prepare(
        "SELECT activite_id, type_activite, contenu, json_brut, publie_le FROM boite_envoi \
         WHERE nom = ?1 AND domaine = ?2 ORDER BY id DESC LIMIT ?3"
    ).map_err(|e| e.to_string())?;
    let rows = stmt.query_map(params![nom, domaine, limit], |row| {
        Ok(OutboxItem {
            activity_id: row.get(0)?, activity_type: row.get(1)?, content: row.get(2)?,
            raw_json: row.get(3)?, published_at: row.get(4)?,
        })
    }).map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}
