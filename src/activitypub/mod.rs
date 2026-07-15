//! ActivityPub — serveur fédéré pur Rust, un acteur par appel de
//! `serveur_ap_ecouter` (à lancer dans un `fil`, comme un serveur TCP brut).
//! Aucun état côté `Interpreter` : chaque verbe reçoit `(nom, domaine,
//! chemin_bd)` et rouvre sa propre connexion SQLite — nécessaire puisque
//! `fil()` ne fait traverser que les `Value` Fari, pas les ressources
//! internes de l'interpréteur (mêmes contraintes que les sockets bruts,
//! voir net.rs). SQLite gère nativement l'accès concurrent multi-connexions
//! sur un même fichier, ce qui rend ce choix sûr entre le thread serveur et
//! le thread appelant.

pub mod actor;
pub mod crypto;
pub mod delivery;
pub mod server;
pub mod storage;

use indexmap::IndexMap;
use serde_json::json;
use std::sync::{Arc, Mutex};

use crate::error::{FariError, FariResult};
use crate::value::{FariDict, FariList, Value};

fn str_arg(args: &[Value], i: usize, fname: &str, line: usize) -> FariResult<String> {
    args.get(i).map(|v| v.to_display())
        .ok_or_else(|| FariError::at(format!("{}(): argument {} (texte) requis.", fname, i + 1), line))
}
fn int_arg(args: &[Value], i: usize, fname: &str, line: usize) -> FariResult<i64> {
    args.get(i).and_then(|v| v.to_int())
        .ok_or_else(|| FariError::at(format!("{}(): argument {} (entier) requis.", fname, i + 1), line))
}

/// Crée l'acteur s'il n'existe pas encore (idempotent) ; renvoie son profil
/// public. Les autres verbes appellent aussi `get_or_create_actor` en
/// interne, donc cet appel explicite est surtout utile pour connaître l'URI/
/// clé publique sans rien publier ni démarrer de serveur.
pub fn ap_acteur_creer(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let nom = str_arg(&args, 0, "ap_acteur_creer", line)?;
    let domaine = str_arg(&args, 1, "ap_acteur_creer", line)?;
    let db_path = str_arg(&args, 2, "ap_acteur_creer", line)?;
    let conn = storage::open(&db_path).map_err(|e| FariError::at(e, line))?;
    let row = storage::get_or_create_actor(&conn, &nom, &domaine).map_err(|e| FariError::at(e, line))?;
    Ok(actor_info_value(&nom, &domaine, &row.public_pem))
}

pub fn ap_acteur_info(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let nom = str_arg(&args, 0, "ap_acteur_info", line)?;
    let domaine = str_arg(&args, 1, "ap_acteur_info", line)?;
    let db_path = str_arg(&args, 2, "ap_acteur_info", line)?;
    let conn = storage::open(&db_path).map_err(|e| FariError::at(e, line))?;
    let row = storage::get_or_create_actor(&conn, &nom, &domaine).map_err(|e| FariError::at(e, line))?;
    Ok(actor_info_value(&nom, &domaine, &row.public_pem))
}

fn actor_info_value(nom: &str, domaine: &str, public_pem: &str) -> Value {
    let mut map = IndexMap::new();
    map.insert("nom".to_string(), Value::Str(nom.to_string()));
    map.insert("domaine".to_string(), Value::Str(domaine.to_string()));
    map.insert("uri".to_string(), Value::Str(actor::actor_uri(nom, domaine)));
    map.insert("inbox".to_string(), Value::Str(actor::inbox_uri(nom, domaine)));
    map.insert("outbox".to_string(), Value::Str(actor::outbox_uri(nom, domaine)));
    map.insert("cle_publique_pem".to_string(), Value::Str(public_pem.to_string()));
    Value::Dict(FariDict(Arc::new(Mutex::new(map))))
}

/// Publie une Note (statut public) et la livre à tous les abonnés connus.
/// Livraison "best effort" par destinataire (un échec isolé n'empêche ni la
/// publication locale ni la livraison aux autres abonnés).
pub fn ap_publier_note(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let nom = str_arg(&args, 0, "ap_publier_note", line)?;
    let domaine = str_arg(&args, 1, "ap_publier_note", line)?;
    let db_path = str_arg(&args, 2, "ap_publier_note", line)?;
    let texte = str_arg(&args, 3, "ap_publier_note", line)?;

    let conn = storage::open(&db_path).map_err(|e| FariError::at(e, line))?;
    let row = storage::get_or_create_actor(&conn, &nom, &domaine).map_err(|e| FariError::at(e, line))?;

    let base = actor::base_url(&domaine);
    let note_id = format!("{}/notes/{}", base, uuid::Uuid::new_v4());
    let activity_id = format!("{}/activities/{}", base, uuid::Uuid::new_v4());
    let published = chrono::Utc::now().to_rfc3339();
    let note = json!({
        "id": note_id,
        "type": "Note",
        "attributedTo": actor::actor_uri(&nom, &domaine),
        "content": texte,
        "published": published,
        "to": ["https://www.w3.org/ns/activitystreams#Public"],
    });
    let create = json!({
        "@context": "https://www.w3.org/ns/activitystreams",
        "id": activity_id,
        "type": "Create",
        "actor": actor::actor_uri(&nom, &domaine),
        "published": published,
        "to": ["https://www.w3.org/ns/activitystreams#Public"],
        "object": note,
    });
    let raw = create.to_string();
    storage::add_outbox_item(&conn, &nom, &domaine, &activity_id, "Create", Some(&texte), &raw)
        .map_err(|e| FariError::at(e, line))?;

    let followers = storage::list_followers(&conn, &nom, &domaine).map_err(|e| FariError::at(e, line))?;
    for (_uri, inbox) in &followers {
        let _ = delivery::deliver(&row.private_pem, &actor::key_id(&nom, &domaine), inbox, &raw);
    }
    Ok(Value::Str(activity_id))
}

/// Résout `cible` (URI ou `@user@domaine`), envoie un Follow signé à son
/// inbox, enregistre la demande comme "en_attente" (passera à "accepte" à
/// réception d'un Accept, traité par `serveur_ap_ecouter`).
pub fn ap_suivre(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let nom = str_arg(&args, 0, "ap_suivre", line)?;
    let domaine = str_arg(&args, 1, "ap_suivre", line)?;
    let db_path = str_arg(&args, 2, "ap_suivre", line)?;
    let cible = str_arg(&args, 3, "ap_suivre", line)?;

    let target_uri = delivery::resolve(&cible).map_err(|e| FariError::at(e, line))?;
    let target_doc = delivery::fetch_actor(&target_uri).map_err(|e| FariError::at(e, line))?;
    let target_inbox = target_doc["inbox"].as_str()
        .ok_or_else(|| FariError::at("ap_suivre(): acteur distant sans inbox déclarée.", line))?
        .to_string();

    let conn = storage::open(&db_path).map_err(|e| FariError::at(e, line))?;
    let row = storage::get_or_create_actor(&conn, &nom, &domaine).map_err(|e| FariError::at(e, line))?;

    let activity_id = format!("{}/activities/{}", actor::base_url(&domaine), uuid::Uuid::new_v4());
    let follow = json!({
        "@context": "https://www.w3.org/ns/activitystreams",
        "id": activity_id,
        "type": "Follow",
        "actor": actor::actor_uri(&nom, &domaine),
        "object": target_uri,
    });
    storage::add_following(&conn, &nom, &domaine, &target_uri, &target_inbox, "en_attente")
        .map_err(|e| FariError::at(e, line))?;
    delivery::deliver(&row.private_pem, &actor::key_id(&nom, &domaine), &target_inbox, &follow.to_string())
        .map_err(|e| FariError::at(e, line))?;
    Ok(Value::Str(activity_id))
}

pub fn ap_abonnes(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let nom = str_arg(&args, 0, "ap_abonnes", line)?;
    let domaine = str_arg(&args, 1, "ap_abonnes", line)?;
    let db_path = str_arg(&args, 2, "ap_abonnes", line)?;
    let conn = storage::open(&db_path).map_err(|e| FariError::at(e, line))?;
    let items = storage::list_followers(&conn, &nom, &domaine).map_err(|e| FariError::at(e, line))?;
    let list: Vec<Value> = items.into_iter().map(|(uri, _inbox)| Value::Str(uri)).collect();
    Ok(Value::List(FariList(Arc::new(Mutex::new(list)))))
}

pub fn ap_suivis(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let nom = str_arg(&args, 0, "ap_suivis", line)?;
    let domaine = str_arg(&args, 1, "ap_suivis", line)?;
    let db_path = str_arg(&args, 2, "ap_suivis", line)?;
    let conn = storage::open(&db_path).map_err(|e| FariError::at(e, line))?;
    let items = storage::list_following(&conn, &nom, &domaine).map_err(|e| FariError::at(e, line))?;
    let list: Vec<Value> = items.into_iter().map(|(uri, statut)| {
        let mut m = IndexMap::new();
        m.insert("uri".to_string(), Value::Str(uri));
        m.insert("statut".to_string(), Value::Str(statut));
        Value::Dict(FariDict(Arc::new(Mutex::new(m))))
    }).collect();
    Ok(Value::List(FariList(Arc::new(Mutex::new(list)))))
}

pub fn ap_boite_reception(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let nom = str_arg(&args, 0, "ap_boite_reception", line)?;
    let domaine = str_arg(&args, 1, "ap_boite_reception", line)?;
    let db_path = str_arg(&args, 2, "ap_boite_reception", line)?;
    let limite = args.get(3).and_then(|v| v.to_int()).unwrap_or(50);
    let conn = storage::open(&db_path).map_err(|e| FariError::at(e, line))?;
    let items = storage::list_inbox(&conn, &nom, &domaine, limite).map_err(|e| FariError::at(e, line))?;
    let list: Vec<Value> = items.into_iter().map(|it| {
        let mut m = IndexMap::new();
        m.insert("id".to_string(), Value::Str(it.activity_id));
        m.insert("type".to_string(), Value::Str(it.activity_type));
        m.insert("expediteur".to_string(), it.sender.map(Value::Str).unwrap_or(Value::Null));
        m.insert("contenu".to_string(), it.content.map(Value::Str).unwrap_or(Value::Null));
        m.insert("recu_le".to_string(), Value::Str(it.received_at));
        Value::Dict(FariDict(Arc::new(Mutex::new(m))))
    }).collect();
    Ok(Value::List(FariList(Arc::new(Mutex::new(list)))))
}

pub fn ap_boite_envoi(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let nom = str_arg(&args, 0, "ap_boite_envoi", line)?;
    let domaine = str_arg(&args, 1, "ap_boite_envoi", line)?;
    let db_path = str_arg(&args, 2, "ap_boite_envoi", line)?;
    let limite = args.get(3).and_then(|v| v.to_int()).unwrap_or(50);
    let conn = storage::open(&db_path).map_err(|e| FariError::at(e, line))?;
    let items = storage::list_outbox(&conn, &nom, &domaine, limite).map_err(|e| FariError::at(e, line))?;
    let list: Vec<Value> = items.into_iter().map(|it| {
        let mut m = IndexMap::new();
        m.insert("id".to_string(), Value::Str(it.activity_id));
        m.insert("type".to_string(), Value::Str(it.activity_type));
        m.insert("contenu".to_string(), it.content.map(Value::Str).unwrap_or(Value::Null));
        m.insert("publie_le".to_string(), Value::Str(it.published_at));
        Value::Dict(FariDict(Arc::new(Mutex::new(m))))
    }).collect();
    Ok(Value::List(FariList(Arc::new(Mutex::new(list)))))
}

pub fn ap_resoudre(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let identifiant = str_arg(&args, 0, "ap_resoudre", line)?;
    let uri = delivery::resolve(&identifiant).map_err(|e| FariError::at(e, line))?;
    Ok(Value::Str(uri))
}

/// Bloquant — sert WebFinger + profil + inbox + outbox + followers/following
/// pour UN acteur. À lancer via `fil(...)` ; `arreter` (cellule, optionnel)
/// permet un arrêt propre (poll 200ms), sinon boucle infinie.
pub fn ap_serveur_ecouter(args: Vec<Value>, line: usize) -> FariResult<Value> {
    let nom = str_arg(&args, 0, "ap_serveur_ecouter", line)?;
    let domaine = str_arg(&args, 1, "ap_serveur_ecouter", line)?;
    let db_path = str_arg(&args, 2, "ap_serveur_ecouter", line)?;
    let port = int_arg(&args, 3, "ap_serveur_ecouter", line)? as u16;
    let hote = args.get(4).map(|v| v.to_display()).unwrap_or_else(|| "127.0.0.1".to_string());
    let stop = match args.get(5) {
        Some(Value::Cellule(c)) => Some(c.clone()),
        _ => None,
    };
    server::listen(&nom, &domaine, &db_path, &hote, port, stop)
        .map_err(|e| FariError::at(e, line))?;
    Ok(Value::Null)
}
