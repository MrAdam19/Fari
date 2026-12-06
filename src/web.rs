//! Client HTTP(S) de Fari, entièrement en Rust : `ureq` 3 + `rustls`, avec
//! la cryptographie de RustCrypto (`rustls-rustcrypto`) et les certificats
//! racines de Mozilla (`webpki-roots`) — sans `ring`, `aws-lc` ni OpenSSL.
//!
//! Sert à `http_get`/`http_post`/`telecharger_json`, aux agents IA, à
//! ActivityPub et au téléchargement de Chromium par Fari-Navigator.

use std::sync::OnceLock;
use std::time::Duration;

use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

/// Corps de réponse lus en texte : au plus 64 Mio.
pub const LIMITE_TEXTE: u64 = 64 * 1024 * 1024;

/// Agent partagé (connexions réutilisées). Un statut HTTP 4xx/5xx est une
/// erreur, comme avant ; `sans_erreur_de_statut` permet de lire le corps.
pub fn agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        // Une seule fois par processus ; si un autre fournisseur est déjà
        // installé, c'est lui qui sert (il n'y en a pas d'autre dans Fari).
        let _ = rustls::crypto::CryptoProvider::install_default(rustls_rustcrypto::provider());
        ureq::Agent::config_builder()
            .tls_config(TlsConfig::builder().provider(TlsProvider::Rustls).root_certs(RootCerts::WebPki).build())
            .user_agent(concat!("fari/", env!("CARGO_PKG_VERSION")))
            .build()
            .into()
    })
}

/// Requête GET.
pub fn get(url: &str) -> ureq::RequestBuilder<ureq::typestate::WithoutBody> {
    agent().get(url)
}

/// Requête POST.
pub fn post(url: &str) -> ureq::RequestBuilder<ureq::typestate::WithBody> {
    agent().post(url)
}

/// Délai global d'une requête (connexion, envoi et réception compris).
pub fn delai<B>(r: ureq::RequestBuilder<B>, d: Duration) -> ureq::RequestBuilder<B> {
    r.config().timeout_global(Some(d)).build()
}

/// Rend les statuts 4xx/5xx comme des réponses ordinaires (pour lire le corps
/// d'erreur d'une API).
pub fn sans_erreur_de_statut<B>(r: ureq::RequestBuilder<B>) -> ureq::RequestBuilder<B> {
    r.config().http_status_as_error(false).build()
}

/// Corps d'une réponse en texte.
pub fn texte(reponse: ureq::http::Response<ureq::Body>) -> Result<String, ureq::Error> {
    reponse.into_body().with_config().limit(LIMITE_TEXTE).read_to_string()
}

/// Corps d'une réponse en JSON.
pub fn json(reponse: ureq::http::Response<ureq::Body>) -> Result<serde_json::Value, ureq::Error> {
    reponse.into_body().with_config().limit(LIMITE_TEXTE).read_json()
}
