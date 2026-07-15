//! Requêtes HTTP **sortantes** : récupération de documents d'acteurs distants
//! (WebFinger, profil) et livraison signée d'activités dans un inbox distant.
//! Basé sur `ureq` (déjà utilisé par le client HTTP — io.rs), pas de nouvelle
//! dépendance HTTP.

use serde_json::Value as Json;
use std::time::Duration;

use super::actor::split_url;
use super::crypto;

/// Toutes les requêtes sortantes ont un délai borné : un pair distant qui ne
/// répond pas ne doit jamais bloquer indéfiniment un verbe Fari.
const HTTP_TIMEOUT: Duration = Duration::from_secs(8);

/// Récupère le document JSON-LD d'un acteur (profil) à son URI.
pub fn fetch_actor(actor_uri: &str) -> Result<Json, String> {
    let resp = ureq::get(actor_uri)
        .set("Accept", "application/activity+json")
        .timeout(HTTP_TIMEOUT)
        .call()
        .map_err(|e| format!("récupération de l'acteur '{}': {}", actor_uri, e))?;
    resp.into_json::<Json>().map_err(|e| e.to_string())
}

/// Résout `@nom@domaine` (ou une URI directe) en URI d'acteur via WebFinger.
pub fn resolve(identifier: &str) -> Result<String, String> {
    if identifier.starts_with("http://") || identifier.starts_with("https://") {
        return Ok(identifier.to_string());
    }
    let handle = identifier.trim_start_matches('@');
    let (user, domain) = handle.split_once('@')
        .ok_or_else(|| format!("identifiant invalide (attendu @user@domaine ou URI) : '{}'", identifier))?;
    let base = super::actor::base_url(domain);
    let wf_url = format!("{}/.well-known/webfinger?resource=acct:{}@{}", base, user, domain);
    let resp = ureq::get(&wf_url).timeout(HTTP_TIMEOUT).call().map_err(|e| format!("webfinger '{}': {}", wf_url, e))?;
    let doc: Json = resp.into_json().map_err(|e| e.to_string())?;
    doc["links"].as_array()
        .and_then(|links| links.iter().find(|l| l["rel"] == "self"))
        .and_then(|l| l["href"].as_str())
        .map(|s| s.to_string())
        .ok_or_else(|| format!("webfinger '{}': lien 'self' introuvable dans la réponse.", wf_url))
}

/// Récupère la clé publique d'un acteur à partir d'un `keyId` (`uri#fragment`).
pub fn fetch_public_key(key_id: &str) -> Result<String, String> {
    let actor_uri = key_id.split('#').next().unwrap_or(key_id);
    let doc = fetch_actor(actor_uri)?;
    doc["publicKey"]["publicKeyPem"].as_str()
        .map(|s| s.to_string())
        .ok_or_else(|| format!("clé publique introuvable pour '{}'.", actor_uri))
}

/// POST signé (HTTP Signatures, rsa-sha256) d'une activité dans un inbox distant.
pub fn deliver(sender_priv_pem: &str, sender_key_id: &str, target_inbox: &str, body: &str) -> Result<(), String> {
    let (host, path) = split_url(target_inbox);
    let date = chrono::Utc::now().format("%a, %d %b %Y %H:%M:%S GMT").to_string();
    let digest = crypto::digest_header(body.as_bytes());
    let signing_str = crypto::signing_string("post", &path, &host, &date, &digest);
    let signature = crypto::sign(sender_priv_pem, &signing_str)?;
    let sig_header = format!(
        "keyId=\"{}\",algorithm=\"rsa-sha256\",headers=\"(request-target) host date digest\",signature=\"{}\"",
        sender_key_id, signature
    );
    ureq::post(target_inbox)
        .set("Host", &host)
        .set("Date", &date)
        .set("Digest", &digest)
        .set("Signature", &sig_header)
        .set("Content-Type", "application/activity+json")
        .timeout(HTTP_TIMEOUT)
        .send_string(body)
        .map_err(|e| format!("livraison vers '{}': {}", target_inbox, e))?;
    Ok(())
}
