//! Génération de clés RSA + HTTP Signatures (draft-cavage-http-signatures,
//! `rsa-sha256`) — le mécanisme d'authentification standard utilisé par
//! ActivityPub/Mastodon pour signer les requêtes S2S (inbox POST).

use base64::{engine::general_purpose::STANDARD, Engine as _};
use rsa::pkcs1::DecodeRsaPublicKey;
use rsa::pkcs8::{DecodePrivateKey, DecodePublicKey, EncodePrivateKey, EncodePublicKey, LineEnding};
use rsa::{Pkcs1v15Sign, RsaPrivateKey, RsaPublicKey};
use sha2::{Digest, Sha256};

pub fn generate_keypair() -> Result<(String, String), String> {
    let mut rng = rand::thread_rng();
    let priv_key = RsaPrivateKey::new(&mut rng, 2048).map_err(|e| e.to_string())?;
    let pub_key = RsaPublicKey::from(&priv_key);
    let priv_pem = priv_key.to_pkcs8_pem(LineEnding::LF).map_err(|e| e.to_string())?.to_string();
    let pub_pem = pub_key.to_public_key_pem(LineEnding::LF).map_err(|e| e.to_string())?;
    Ok((priv_pem, pub_pem))
}

/// `Digest: SHA-256=<base64>` — en-tête couvrant le corps, inclus dans la
/// chaîne signée pour garantir l'intégrité du corps (pas seulement des en-têtes).
pub fn digest_header(body: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(body);
    format!("SHA-256={}", STANDARD.encode(h.finalize()))
}

/// Chaîne canonique signée : `(request-target)`, `host`, `date`, `digest` —
/// ordre et casse imposés par la spec (method en minuscule, un en-tête par
/// ligne `nom: valeur`, jointure `\n`).
pub fn signing_string(method: &str, path: &str, host: &str, date: &str, digest: &str) -> String {
    format!(
        "(request-target): {} {}\nhost: {}\ndate: {}\ndigest: {}",
        method.to_lowercase(), path, host, date, digest
    )
}

pub fn sign(priv_pem: &str, signing_str: &str) -> Result<String, String> {
    let priv_key = RsaPrivateKey::from_pkcs8_pem(priv_pem).map_err(|e| e.to_string())?;
    let mut h = Sha256::new();
    h.update(signing_str.as_bytes());
    let hashed = h.finalize();
    let sig = priv_key.sign(Pkcs1v15Sign::new::<Sha256>(), &hashed).map_err(|e| e.to_string())?;
    Ok(STANDARD.encode(sig))
}

/// Accepte la clé publique distante en SPKI (`BEGIN PUBLIC KEY`, la forme la
/// plus courante publiée par les acteurs ActivityPub) ou, en repli, PKCS#1
/// (`BEGIN RSA PUBLIC KEY`) — maximise l'interopérabilité en lecture sans
/// complexifier l'écriture (nos propres clés sont toujours en SPKI).
pub fn parse_public_key(pem: &str) -> Result<RsaPublicKey, String> {
    RsaPublicKey::from_public_key_pem(pem)
        .or_else(|_| RsaPublicKey::from_pkcs1_pem(pem))
        .map_err(|e| e.to_string())
}

pub fn verify(pub_pem: &str, signing_str: &str, signature_b64: &str) -> Result<bool, String> {
    let pub_key = parse_public_key(pub_pem)?;
    let sig_bytes = STANDARD.decode(signature_b64).map_err(|e| e.to_string())?;
    let mut h = Sha256::new();
    h.update(signing_str.as_bytes());
    let hashed = h.finalize();
    Ok(pub_key.verify(Pkcs1v15Sign::new::<Sha256>(), &hashed, &sig_bytes).is_ok())
}

/// Parse `keyId="...",algorithm="...",headers="...",signature="..."` (ordre
/// libre, guillemets requis) — tolérant aux espaces après les virgules.
pub struct ParsedSignature {
    pub key_id: String,
    pub headers: Vec<String>,
    pub signature: String,
}

pub fn parse_signature_header(value: &str) -> Option<ParsedSignature> {
    let mut key_id = None;
    let mut headers = None;
    let mut signature = None;
    for part in value.split(',') {
        let part = part.trim();
        let (k, v) = part.split_once('=')?;
        let v = v.trim().trim_matches('"');
        match k.trim() {
            "keyId" => key_id = Some(v.to_string()),
            "headers" => headers = Some(v.split(' ').map(|s| s.to_string()).collect()),
            "signature" => signature = Some(v.to_string()),
            _ => {}
        }
    }
    Some(ParsedSignature {
        key_id: key_id?,
        headers: headers.unwrap_or_else(|| vec!["(request-target)".into(), "host".into(), "date".into()]),
        signature: signature?,
    })
}
