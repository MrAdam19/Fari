//! Requêtes HTTP **sortantes** : récupération de documents d'acteurs distants
//! (WebFinger, profil) et livraison signée d'activités dans un inbox distant.
//! Basé sur le client HTTP(S) commun de Fari (`crate::web`, tout en Rust).

use serde_json::Value as Json;
use std::time::Duration;

use super::actor::split_url;
use crate::web;
use super::crypto;

/// Toutes les requêtes sortantes ont un délai borné : un pair distant qui ne
/// répond pas ne doit jamais bloquer indéfiniment un verbe Fari.
const HTTP_TIMEOUT: Duration = Duration::from_secs(8);

/// Récupère le document JSON-LD d'un acteur (profil) à son URI.
pub fn fetch_actor(actor_uri: &str) -> Result<Json, String> {
    let resp = web::delai(web::get(actor_uri).header("Accept", "application/activity+json"), HTTP_TIMEOUT)
        .call()
        .map_err(|e| format!("récupération de l'acteur '{}': {}", actor_uri, e))?;
    web::json(resp).map_err(|e| e.to_string())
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
    let resp = web::delai(web::get(&wf_url), HTTP_TIMEOUT).call().map_err(|e| format!("webfinger '{}': {}", wf_url, e))?;
    let doc: Json = web::json(resp).map_err(|e| e.to_string())?;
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
    let requete = web::post(target_inbox)
        .header("Host", &host)
        .header("Date", &date)
        .header("Digest", &digest)
        .header("Signature", &sig_header)
        .header("Content-Type", "application/activity+json");
    let reponse = web::sans_erreur_de_statut(web::delai(requete, HTTP_TIMEOUT))
        .send(body)
        .map_err(|e| format!("livraison vers '{}': {}", target_inbox, e))?;
    let statut = reponse.status();
    if statut.is_client_error() || statut.is_server_error() {
        // Le corps d'erreur du serveur distant dit pourquoi il refuse
        // (signature, digest, clé introuvable…) : le garder dans le message.
        let raison = web::texte(reponse).unwrap_or_default();
        let raison: String = raison.trim().chars().take(300).collect();
        return Err(if raison.is_empty() {
            format!("livraison vers '{}': statut HTTP {}", target_inbox, statut.as_u16())
        } else {
            format!("livraison vers '{}': statut HTTP {} — {}", target_inbox, statut.as_u16(), raison)
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    /// Un serveur muet ne bloque que 8 secondes, même si une autre requête du
    /// même client (les agents IA) a un délai bien plus long.
    #[test]
    fn un_serveur_muet_est_abandonne_apres_huit_secondes() {
        // Connexions acceptées par le système, jamais de réponse.
        let muet = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let domaine = muet.local_addr().unwrap().to_string();
        let url = format!("http://{domaine}/users/a");
        let (cle, _) = crypto::generate_keypair().unwrap();
        let _requete_longue = web::delai(web::get(&url), Duration::from_secs(600));

        let mesurer = |nom: &str, requete: &dyn Fn() -> Result<(), String>| {
            let debut = Instant::now();
            let erreur = requete().expect_err(nom);
            let duree = debut.elapsed();
            assert!(erreur.contains("timeout"), "{nom} : {erreur}");
            assert!(duree >= HTTP_TIMEOUT && duree < Duration::from_secs(60), "{nom} : {duree:?}");
        };
        // En même temps, pour ne durer que 8 secondes en tout.
        std::thread::scope(|s| {
            s.spawn(|| mesurer("acteur", &|| fetch_actor(&url).map(drop)));
            s.spawn(|| mesurer("webfinger", &|| resolve(&format!("@a@{domaine}")).map(drop)));
            s.spawn(|| mesurer("livraison", &|| deliver(&cle, "http://exemple.test/users/b#main-key", &url, "{}")));
        });
        assert_eq!(HTTP_TIMEOUT, Duration::from_secs(8));
    }
}
