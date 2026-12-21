//! Serveur HTTP d'un acteur ActivityPub (`tiny_http`, un acteur par appel).
//! Bloquant par conception — à lancer via `fil(...)` côté Fari, comme
//! `accepter_tcp` en boucle. Un `arreter` (cellule) optionnel permet de
//! sortir proprement de la boucle (poll toutes les 200 ms) — sinon la boucle
//! est infinie (déploiement réel, façon serveur web classique).

use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{json, Value as Json};
use tiny_http::{Header, Method, Response, Server};

use super::{actor, crypto, delivery, storage};
use crate::value::Value;

pub fn listen(
    nom: &str, domaine: &str, db_path: &str, hote: &str, port: u16,
    stop: Option<Arc<Mutex<Value>>>,
) -> Result<(), String> {
    let addr = format!("{}:{}", hote, port);
    let server = Server::http(&addr).map_err(|e| format!("serveur_ap_ecouter '{}': {}", addr, e))?;
    {
        let conn = storage::open(db_path)?;
        storage::get_or_create_actor(&conn, nom, domaine)?;
    }
    loop {
        if let Some(s) = &stop {
            // Sans attendre : la cellule peut être tenue par un `modifier`
            // qui attend ce fil ; on la relira au tour suivant.
            let arret = match s.try_lock() {
                Ok(v) => v.is_truthy(),
                Err(std::sync::TryLockError::Poisoned(e)) => e.into_inner().is_truthy(),
                Err(std::sync::TryLockError::WouldBlock) => false,
            };
            if arret { break; }
        }
        let request = match server.recv_timeout(Duration::from_millis(200)) {
            Ok(Some(r)) => r,
            Ok(None) => continue,
            Err(_) => continue,
        };
        handle(request, nom, domaine, db_path);
    }
    Ok(())
}

fn handle(mut request: tiny_http::Request, nom: &str, domaine: &str, db_path: &str) {
    let raw_url = request.url().to_string();
    let method = request.method().clone();
    let path = raw_url.split('?').next().unwrap_or(&raw_url).to_string();

    let result = route(&mut request, &method, &path, &raw_url, nom, domaine, db_path);
    match result {
        Ok((status, body, content_type)) => {
            let header = Header::from_bytes(&b"Content-Type"[..], content_type.as_bytes())
                .unwrap_or_else(|_| Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]).unwrap());
            let _ = request.respond(Response::from_string(body).with_status_code(status).with_header(header));
        }
        Err((status, msg)) => {
            let _ = request.respond(Response::from_string(msg).with_status_code(status));
        }
    }
}

type RouteOk = (u16, String, String);
type RouteErr = (u16, String);

fn route(
    request: &mut tiny_http::Request, method: &Method, path: &str, raw_url: &str,
    nom: &str, domaine: &str, db_path: &str,
) -> Result<RouteOk, RouteErr> {
    let user_path = format!("/users/{}", nom);
    match (method, path) {
        (Method::Get, "/.well-known/webfinger") => {
            let doc = actor::webfinger_document(nom, domaine);
            Ok((200, doc.to_string(), "application/jrd+json".to_string()))
        }
        (Method::Get, p) if p == user_path => {
            let conn = storage::open(db_path).map_err(|e| (500, e))?;
            let row = storage::get_or_create_actor(&conn, nom, domaine).map_err(|e| (500, e))?;
            let doc = actor::actor_document(nom, domaine, &row.public_pem);
            Ok((200, doc.to_string(), "application/activity+json".to_string()))
        }
        (Method::Get, p) if p == format!("{}/outbox", user_path) => {
            let conn = storage::open(db_path).map_err(|e| (500, e))?;
            let items = storage::list_outbox(&conn, nom, domaine, 50).map_err(|e| (500, e))?;
            let ordered: Vec<Json> = items.iter()
                .map(|it| serde_json::from_str::<Json>(&it.raw_json).unwrap_or(Json::Null))
                .collect();
            let doc = json!({
                "@context": "https://www.w3.org/ns/activitystreams",
                "id": actor::outbox_uri(nom, domaine),
                "type": "OrderedCollection",
                "totalItems": ordered.len(),
                "orderedItems": ordered,
            });
            Ok((200, doc.to_string(), "application/activity+json".to_string()))
        }
        (Method::Get, p) if p == format!("{}/followers", user_path) => {
            let conn = storage::open(db_path).map_err(|e| (500, e))?;
            let items = storage::list_followers(&conn, nom, domaine).map_err(|e| (500, e))?;
            let uris: Vec<String> = items.into_iter().map(|(uri, _)| uri).collect();
            let doc = json!({
                "@context": "https://www.w3.org/ns/activitystreams",
                "id": actor::followers_uri(nom, domaine),
                "type": "OrderedCollection",
                "totalItems": uris.len(),
                "orderedItems": uris,
            });
            Ok((200, doc.to_string(), "application/activity+json".to_string()))
        }
        (Method::Get, p) if p == format!("{}/following", user_path) => {
            let conn = storage::open(db_path).map_err(|e| (500, e))?;
            let items = storage::list_following(&conn, nom, domaine).map_err(|e| (500, e))?;
            let uris: Vec<String> = items.into_iter()
                .filter(|(_, statut)| statut == "accepte")
                .map(|(uri, _)| uri).collect();
            let doc = json!({
                "@context": "https://www.w3.org/ns/activitystreams",
                "id": actor::following_uri(nom, domaine),
                "type": "OrderedCollection",
                "totalItems": uris.len(),
                "orderedItems": uris,
            });
            Ok((200, doc.to_string(), "application/activity+json".to_string()))
        }
        (Method::Post, p) if p == format!("{}/inbox", user_path) => {
            handle_inbox(request, raw_url, nom, domaine, db_path)
        }
        _ => Err((404, json!({"erreur": "introuvable"}).to_string())),
    }
}

/// Une activité forgée peut prétendre qu'un acteur distant a pour URI/`keyId`
/// notre propre domaine. Le serveur est mono-thread (une requête à la fois) :
/// un `fetch` HTTP synchrone vers cette URL bloquerait alors indéfiniment (jusqu'au
/// timeout) ce même thread qui est justement en train de traiter la requête
/// courante — DoS trivial à répéter (une requête forgée immobilise le serveur
/// `HTTP_TIMEOUT` secondes). Rejeté avant tout appel réseau sortant.
fn est_auto_reference(url: &str, domaine: &str) -> bool {
    actor::split_url(url).0.eq_ignore_ascii_case(domaine)
}

fn get_header(request: &tiny_http::Request, name: &str) -> Option<String> {
    request.headers().iter()
        .find(|h| h.field.as_str().as_str().eq_ignore_ascii_case(name))
        .map(|h| h.value.as_str().to_string())
}

fn handle_inbox(
    request: &mut tiny_http::Request, raw_url: &str, nom: &str, domaine: &str, db_path: &str,
) -> Result<RouteOk, RouteErr> {
    let host = get_header(request, "Host").unwrap_or_default();
    let date = get_header(request, "Date").unwrap_or_default();
    let digest_received = get_header(request, "Digest").unwrap_or_default();
    let sig_header = get_header(request, "Signature")
        .ok_or_else(|| (401, json!({"erreur": "en-tête Signature manquant"}).to_string()))?;

    let mut body = String::new();
    request.as_reader().read_to_string(&mut body)
        .map_err(|e| (400, json!({"erreur": format!("lecture du corps: {}", e)}).to_string()))?;

    let digest_computed = crypto::digest_header(body.as_bytes());
    if digest_received != digest_computed {
        return Err((401, json!({"erreur": "digest invalide (corps altéré ou en-tête manquant)"}).to_string()));
    }

    let parsed = crypto::parse_signature_header(&sig_header)
        .ok_or_else(|| (401, json!({"erreur": "en-tête Signature illisible"}).to_string()))?;

    // Reconstruit la chaîne signée EXACTEMENT dans l'ordre annoncé par
    // l'émetteur (`headers=`), avec les valeurs reçues (pas recalculées),
    // sauf `(request-target)` qui est dérivé de la requête elle-même.
    let mut lines = Vec::new();
    for h in &parsed.headers {
        let line = match h.as_str() {
            "(request-target)" => format!("(request-target): post {}", raw_url),
            "host" => format!("host: {}", host),
            "date" => format!("date: {}", date),
            "digest" => format!("digest: {}", digest_received),
            other => format!("{}: {}", other, get_header(request, other).unwrap_or_default()),
        };
        lines.push(line);
    }
    let signing_str = lines.join("\n");

    if est_auto_reference(&parsed.key_id, domaine) {
        return Err((401, json!({"erreur": "signature : keyId auto-référencé rejeté"}).to_string()));
    }
    let public_pem = delivery::fetch_public_key(&parsed.key_id)
        .map_err(|e| (401, json!({"erreur": format!("clé de l'émetteur introuvable: {}", e)}).to_string()))?;
    let ok = crypto::verify(&public_pem, &signing_str, &parsed.signature)
        .map_err(|e| (401, json!({"erreur": format!("vérification de signature: {}", e)}).to_string()))?;
    if !ok {
        return Err((401, json!({"erreur": "signature invalide"}).to_string()));
    }

    let activity: Json = serde_json::from_str(&body)
        .map_err(|e| (400, json!({"erreur": format!("JSON invalide: {}", e)}).to_string()))?;
    process_activity(&activity, &body, nom, domaine, db_path)
        .map_err(|e| (500, json!({"erreur": e}).to_string()))?;

    Ok((202, json!({"statut": "accepté"}).to_string(), "application/json".to_string()))
}

fn process_activity(activity: &Json, raw_json: &str, nom: &str, domaine: &str, db_path: &str) -> Result<(), String> {
    let atype = activity["type"].as_str().unwrap_or("Inconnu").to_string();
    let actor_uri = activity["actor"].as_str().map(|s| s.to_string());
    let activity_id = activity["id"].as_str().unwrap_or("").to_string();

    let conn = storage::open(db_path)?;

    match atype.as_str() {
        "Follow" => {
            let follower_uri = actor_uri.clone().ok_or("Follow sans 'actor'")?;
            if est_auto_reference(&follower_uri, domaine) {
                return Err("Follow : acteur auto-référencé rejeté".to_string());
            }
            let follower_doc = delivery::fetch_actor(&follower_uri)?;
            let follower_inbox = follower_doc["inbox"].as_str()
                .ok_or("acteur distant sans inbox déclarée")?.to_string();
            storage::add_follower(&conn, nom, domaine, &follower_uri, &follower_inbox)?;
            storage::add_inbox_item(&conn, nom, domaine, &storage::Recu { activity_id: &activity_id, activity_type: &atype, sender: actor_uri.as_deref(), content: None, raw_json })?;

            // Accepte automatiquement (politique par défaut, simple et prévisible).
            let row = storage::get_or_create_actor(&conn, nom, domaine)?;
            let accept_id = format!("{}/activities/{}", actor::base_url(domaine), uuid::Uuid::new_v4());
            let accept = json!({
                "@context": "https://www.w3.org/ns/activitystreams",
                "id": accept_id,
                "type": "Accept",
                "actor": actor::actor_uri(nom, domaine),
                "object": activity,
            });
            // Livraison sur un thread détaché : le pair distant peut, pour
            // vérifier NOTRE signature, avoir besoin de GET notre profil —
            // s'il fallait attendre ici (synchrone), notre propre serveur
            // (mono-thread, une requête à la fois) resterait bloqué sur CETTE
            // requête et ne pourrait pas répondre à ce GET → interblocage
            // circulaire. Best-effort : un échec de livraison de l'Accept ne
            // doit pas faire échouer la réception du Follow.
            let priv_pem = row.private_pem.clone();
            let key_id = actor::key_id(nom, domaine);
            let accept_body = accept.to_string();
            std::thread::spawn(move || {
                let _ = delivery::deliver(&priv_pem, &key_id, &follower_inbox, &accept_body);
            });
            Ok(())
        }
        "Undo" => {
            if activity["object"]["type"] == "Follow" {
                if let Some(uri) = &actor_uri {
                    storage::remove_follower(&conn, nom, domaine, uri)?;
                }
            }
            storage::add_inbox_item(&conn, nom, domaine, &storage::Recu { activity_id: &activity_id, activity_type: &atype, sender: actor_uri.as_deref(), content: None, raw_json })?;
            Ok(())
        }
        "Accept" => {
            if activity["object"]["type"] == "Follow" {
                if let Some(uri) = &actor_uri {
                    storage::mark_following_accepted(&conn, nom, domaine, uri)?;
                }
            }
            storage::add_inbox_item(&conn, nom, domaine, &storage::Recu { activity_id: &activity_id, activity_type: &atype, sender: actor_uri.as_deref(), content: None, raw_json })?;
            Ok(())
        }
        "Create" => {
            let content = activity["object"]["content"].as_str().map(|s| s.to_string());
            storage::add_inbox_item(&conn, nom, domaine, &storage::Recu { activity_id: &activity_id, activity_type: &atype, sender: actor_uri.as_deref(), content: content.as_deref(), raw_json })?;
            Ok(())
        }
        _ => {
            storage::add_inbox_item(&conn, nom, domaine, &storage::Recu { activity_id: &activity_id, activity_type: &atype, sender: actor_uri.as_deref(), content: None, raw_json })?;
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn est_auto_reference_detecte_le_meme_domaine() {
        assert!(est_auto_reference("https://mondomaine.exemple/users/nom#main-key", "mondomaine.exemple"));
        assert!(est_auto_reference("http://mondomaine.exemple/users/nom", "mondomaine.exemple"));
    }

    #[test]
    fn est_auto_reference_ignore_la_casse_du_domaine() {
        assert!(est_auto_reference("https://MonDomaine.Exemple/users/nom", "mondomaine.exemple"));
    }

    #[test]
    fn est_auto_reference_faux_pour_un_domaine_distant() {
        assert!(!est_auto_reference("https://ailleurs.exemple/users/nom#main-key", "mondomaine.exemple"));
    }
}
