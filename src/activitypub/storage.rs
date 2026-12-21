//! Stockage d'un acteur ActivityPub (base compatible SQLite, `crate::bd`) :
//! clés, abonnés, suivis, boîtes de réception/envoi. Une connexion par appel
//! (ouverte/fermée à chaque fonction) ; les ouvertures d'un même fichier
//! partagent une seule base dans le processus (`crate::bd`), ce qui est
//! exactement ce qu'il faut ici : le thread serveur (dans un `fil`) et le
//! thread appelant peuvent toucher la même base sans état Rust partagé de
//! leur côté (indispensable puisque `fil()` ne fait pas traverser les
//! ressources internes de l'Interpreter — seulement les `Value` Fari).

use crate::bd::{lire_texte, texte, texte_ou_nul, Connexion, Valeur};

pub struct ActorRow {
    pub private_pem: String,
    pub public_pem: String,
}

pub fn open(db_path: &str) -> Result<Connexion, String> {
    let conn = crate::bd::ouvrir(db_path)?;
    // Sans ça, `SQLITE_BUSY` (par défaut : échec immédiat) peut survenir dès
    // qu'une autre connexion tient le verrou d'écriture au même instant — le
    // commentaire ci-dessus décrit cet accès multi-connexions comme voulu,
    // donc il faut laisser SQLite réessayer plutôt qu'échouer tout de suite.
    // Exemple concret évité : `add_follower` réussit puis `add_inbox_item`
    // échoue sous contention → abonné enregistré mais Accept jamais construit
    // ni livré (état métier incohérent, pair distant voit un 500 confus).
    // (Délai d'attente de 5 s fixé par `crate::bd::ouvrir`.)
    conn.executer_lot(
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
    )?;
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
///
/// Dans un même processus, un verrou par acteur évite en plus de générer deux
/// paires de clés RSA pour rien : le second appelant attend la clé du premier.
/// Sans lui, le serveur (qui crée l'acteur au démarrage) restait occupé à
/// générer une clé destinée à être jetée — plusieurs secondes sur une machine
/// chargée — et ne répondait pas aux pairs qui venaient lire le profil pour
/// vérifier une signature (délai dépassé → 401).
pub fn get_or_create_actor(conn: &Connexion, nom: &str, domaine: &str) -> Result<ActorRow, String> {
    if let Some(row) = get_actor(conn, nom, domaine)? {
        return Ok(row);
    }
    let verrou = verrou_creation(nom, domaine);
    let _garde = verrou.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(row) = get_actor(conn, nom, domaine)? {
        return Ok(row);
    }
    let (priv_pem, pub_pem) = crate::activitypub::crypto::generate_keypair()?;
    let now = chrono::Utc::now().to_rfc3339();
    conn.executer(
        "INSERT OR IGNORE INTO acteur (nom, domaine, cle_privee_pem, cle_publique_pem, cree_le) VALUES (?1, ?2, ?3, ?4, ?5)",
        vec![texte(nom), texte(domaine), texte(&priv_pem), texte(&pub_pem), texte(&now)],
    )?;
    get_actor(conn, nom, domaine)?
        .ok_or_else(|| "get_or_create_actor(): échec inattendu après insertion.".to_string())
}

pub fn get_actor(conn: &Connexion, nom: &str, domaine: &str) -> Result<Option<ActorRow>, String> {
    let (_, lignes) = conn.requete(
        "SELECT cle_privee_pem, cle_publique_pem FROM acteur WHERE nom = ?1 AND domaine = ?2",
        vec![texte(nom), texte(domaine)],
    )?;
    match lignes.first() {
        None => Ok(None),
        Some(l) => Ok(Some(ActorRow { private_pem: requis(&l[0])?, public_pem: requis(&l[1])? })),
    }
}

pub fn add_follower(conn: &Connexion, nom: &str, domaine: &str, actor_uri: &str, inbox_uri: &str) -> Result<(), String> {
    let now = chrono::Utc::now().to_rfc3339();
    conn.executer(
        "INSERT OR REPLACE INTO abonnes (nom, domaine, acteur_uri, inbox_uri, ajoute_le) VALUES (?1, ?2, ?3, ?4, ?5)",
        vec![texte(nom), texte(domaine), texte(actor_uri), texte(inbox_uri), texte(&now)],
    )?;
    Ok(())
}

pub fn remove_follower(conn: &Connexion, nom: &str, domaine: &str, actor_uri: &str) -> Result<(), String> {
    conn.executer(
        "DELETE FROM abonnes WHERE nom = ?1 AND domaine = ?2 AND acteur_uri = ?3",
        vec![texte(nom), texte(domaine), texte(actor_uri)],
    )?;
    Ok(())
}

pub fn list_followers(conn: &Connexion, nom: &str, domaine: &str) -> Result<Vec<(String, String)>, String> {
    paires(conn, "SELECT acteur_uri, inbox_uri FROM abonnes WHERE nom = ?1 AND domaine = ?2 ORDER BY ajoute_le", nom, domaine)
}

pub fn add_following(conn: &Connexion, nom: &str, domaine: &str, actor_uri: &str, inbox_uri: &str, statut: &str) -> Result<(), String> {
    let now = chrono::Utc::now().to_rfc3339();
    conn.executer(
        "INSERT OR REPLACE INTO suivis (nom, domaine, acteur_uri, inbox_uri, statut, ajoute_le) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        vec![texte(nom), texte(domaine), texte(actor_uri), texte(inbox_uri), texte(statut), texte(&now)],
    )?;
    Ok(())
}

pub fn mark_following_accepted(conn: &Connexion, nom: &str, domaine: &str, actor_uri: &str) -> Result<(), String> {
    conn.executer(
        "UPDATE suivis SET statut = 'accepte' WHERE nom = ?1 AND domaine = ?2 AND acteur_uri = ?3",
        vec![texte(nom), texte(domaine), texte(actor_uri)],
    )?;
    Ok(())
}

pub fn list_following(conn: &Connexion, nom: &str, domaine: &str) -> Result<Vec<(String, String)>, String> {
    paires(conn, "SELECT acteur_uri, statut FROM suivis WHERE nom = ?1 AND domaine = ?2 ORDER BY ajoute_le", nom, domaine)
}

/// Activité reçue, à ranger dans la boîte de réception.
pub struct Recu<'a> {
    pub activity_id: &'a str,
    pub activity_type: &'a str,
    pub sender: Option<&'a str>,
    pub content: Option<&'a str>,
    pub raw_json: &'a str,
}

pub fn add_inbox_item(conn: &Connexion, nom: &str, domaine: &str, r: &Recu) -> Result<(), String> {
    let now = chrono::Utc::now().to_rfc3339();
    conn.executer(
        "INSERT INTO boite_reception (nom, domaine, activite_id, type_activite, expediteur, contenu, json_brut, recu_le) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        vec![texte(nom), texte(domaine), texte(r.activity_id), texte(r.activity_type), texte_ou_nul(r.sender), texte_ou_nul(r.content), texte(r.raw_json), texte(&now)],
    )?;
    Ok(())
}

pub struct InboxItem {
    pub activity_id: String,
    pub activity_type: String,
    pub sender: Option<String>,
    pub content: Option<String>,
    pub received_at: String,
}

pub fn list_inbox(conn: &Connexion, nom: &str, domaine: &str, limit: i64) -> Result<Vec<InboxItem>, String> {
    let (_, lignes) = conn.requete(
        "SELECT activite_id, type_activite, expediteur, contenu, recu_le FROM boite_reception \
         WHERE nom = ?1 AND domaine = ?2 ORDER BY id DESC LIMIT ?3",
        vec![texte(nom), texte(domaine), Valeur::Integer(limit)],
    )?;
    lignes.iter().map(|l| Ok(InboxItem {
        activity_id: requis(&l[0])?, activity_type: requis(&l[1])?,
        sender: lire_texte(&l[2])?, content: lire_texte(&l[3])?, received_at: requis(&l[4])?,
    })).collect()
}

pub fn add_outbox_item(conn: &Connexion, nom: &str, domaine: &str, activity_id: &str, activity_type: &str, content: Option<&str>, raw_json: &str) -> Result<(), String> {
    let now = chrono::Utc::now().to_rfc3339();
    conn.executer(
        "INSERT INTO boite_envoi (nom, domaine, activite_id, type_activite, contenu, json_brut, publie_le) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        vec![texte(nom), texte(domaine), texte(activity_id), texte(activity_type), texte_ou_nul(content), texte(raw_json), texte(&now)],
    )?;
    Ok(())
}

pub struct OutboxItem {
    pub activity_id: String,
    pub activity_type: String,
    pub content: Option<String>,
    pub raw_json: String,
    pub published_at: String,
}

pub fn list_outbox(conn: &Connexion, nom: &str, domaine: &str, limit: i64) -> Result<Vec<OutboxItem>, String> {
    let (_, lignes) = conn.requete(
        "SELECT activite_id, type_activite, contenu, json_brut, publie_le FROM boite_envoi \
         WHERE nom = ?1 AND domaine = ?2 ORDER BY id DESC LIMIT ?3",
        vec![texte(nom), texte(domaine), Valeur::Integer(limit)],
    )?;
    lignes.iter().map(|l| Ok(OutboxItem {
        activity_id: requis(&l[0])?, activity_type: requis(&l[1])?, content: lire_texte(&l[2])?,
        raw_json: requis(&l[3])?, published_at: requis(&l[4])?,
    })).collect()
}

/// Verrous de création, par acteur (`nom`, `domaine`).
type Verrous = std::sync::Mutex<std::collections::HashMap<(String, String), std::sync::Arc<std::sync::Mutex<()>>>>;

/// Verrou de création propre à un acteur (`nom`, `domaine`).
fn verrou_creation(nom: &str, domaine: &str) -> std::sync::Arc<std::sync::Mutex<()>> {
    use std::sync::OnceLock;
    static VERROUS: OnceLock<Verrous> = OnceLock::new();
    let mut table = VERROUS.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    table.entry((nom.to_string(), domaine.to_string())).or_default().clone()
}

/// Colonne texte obligatoire.
fn requis(v: &Valeur) -> Result<String, String> {
    lire_texte(v)?.ok_or_else(|| "valeur NULL inattendue dans la base ActivityPub.".to_string())
}

/// Requête rendant deux colonnes texte, filtrée par `nom` et `domaine`.
fn paires(conn: &Connexion, sql: &str, nom: &str, domaine: &str) -> Result<Vec<(String, String)>, String> {
    let (_, lignes) = conn.requete(sql, vec![texte(nom), texte(domaine)])?;
    lignes.iter().map(|l| Ok((requis(&l[0])?, requis(&l[1])?))).collect()
}
