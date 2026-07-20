//! Construction des documents JSON-LD ActivityPub (acteur, WebFinger) et
//! résolution d'URLs — un seul acteur par processus/appel de `serveur_ecouter`
//! (pas de multi-tenant : chaque acteur Fari tourne dans son propre appel,
//! éventuellement son propre `fil`).

use serde_json::{json, Value as Json};

/// `"127.0.0.1:PORT"`/`"localhost..."` → `http://` (dev local) ; sinon `https://`
/// (déploiement réel). Évite d'exiger TLS pour les tests/l'usage local.
pub fn base_url(domaine: &str) -> String {
    if domaine.starts_with("127.0.0.1") || domaine.starts_with("localhost") || domaine.starts_with("0.0.0.0") {
        format!("http://{}", domaine)
    } else {
        format!("https://{}", domaine)
    }
}

pub fn actor_uri(nom: &str, domaine: &str) -> String {
    format!("{}/users/{}", base_url(domaine), nom)
}
pub fn inbox_uri(nom: &str, domaine: &str) -> String {
    format!("{}/inbox", actor_uri(nom, domaine))
}
pub fn outbox_uri(nom: &str, domaine: &str) -> String {
    format!("{}/outbox", actor_uri(nom, domaine))
}
pub fn followers_uri(nom: &str, domaine: &str) -> String {
    format!("{}/followers", actor_uri(nom, domaine))
}
pub fn following_uri(nom: &str, domaine: &str) -> String {
    format!("{}/following", actor_uri(nom, domaine))
}
pub fn key_id(nom: &str, domaine: &str) -> String {
    format!("{}#main-key", actor_uri(nom, domaine))
}

/// Document d'acteur `Person` — le cœur de l'identité ActivityPub.
pub fn actor_document(nom: &str, domaine: &str, public_pem: &str) -> Json {
    json!({
        "@context": ["https://www.w3.org/ns/activitystreams", "https://w3id.org/security/v1"],
        "id": actor_uri(nom, domaine),
        "type": "Person",
        "preferredUsername": nom,
        "name": nom,
        "inbox": inbox_uri(nom, domaine),
        "outbox": outbox_uri(nom, domaine),
        "followers": followers_uri(nom, domaine),
        "following": following_uri(nom, domaine),
        "publicKey": {
            "id": key_id(nom, domaine),
            "owner": actor_uri(nom, domaine),
            "publicKeyPem": public_pem,
        }
    })
}

/// Réponse WebFinger (`GET /.well-known/webfinger?resource=acct:nom@domaine`).
pub fn webfinger_document(nom: &str, domaine: &str) -> Json {
    json!({
        "subject": format!("acct:{}@{}", nom, domaine),
        "links": [{
            "rel": "self",
            "type": "application/activity+json",
            "href": actor_uri(nom, domaine),
        }]
    })
}

/// Host[:port] + chemin depuis une URL complète, sans dépendance à un
/// parseur d'URL dédié (schéma connu, cas simples suffisent ici).
pub fn split_url(url: &str) -> (String, String) {
    let after_scheme = url.split_once("://").map(|x| x.1).unwrap_or(url);
    match after_scheme.find('/') {
        Some(i) => (after_scheme[..i].to_string(), after_scheme[i..].to_string()),
        None => (after_scheme.to_string(), "/".to_string()),
    }
}
