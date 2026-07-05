//! Fari-Navigator — client du pont Electron/Blink (voir `navigator/fari_navigator.js`).
//!
//! L'interpréteur Fari (synchrone) parle à un processus Electron qui pilote un
//! véritable moteur Blink. Transport : WebSocket + messages JSON. Une connexion
//! persistante (thread-local) est ouverte paresseusement à la première commande,
//! et refermée automatiquement en cas d'erreur (la suivante se reconnecte).
//!
//! Protocole
//!   Fari → Electron : {"cmd": "<verbe>", "args": [ ... ]}
//!   Electron → Fari : {"ok": true, "result": <valeur>}
//!                   | {"ok": false, "error": "<message>"}

use std::cell::RefCell;
use std::net::TcpStream;
use tungstenite::{connect, Message, WebSocket};
use tungstenite::stream::MaybeTlsStream;

use crate::error::{FariError, FariResult};
use crate::value::Value;
use super::io::{json_to_value, value_to_json};

thread_local! {
    /// Connexion WebSocket courante vers le serveur Electron (None = déconnecté).
    static CONN: RefCell<Option<WebSocket<MaybeTlsStream<TcpStream>>>> = const { RefCell::new(None) };
}

/// URL du serveur Electron, surchargée par `FARI_NAVIGATOR_URL`.
fn nav_url() -> String {
    std::env::var("FARI_NAVIGATOR_URL")
        .unwrap_or_else(|_| "ws://127.0.0.1:8477".to_string())
}

/// Envoie une commande et renvoie le champ `result` de la réponse. Toute erreur
/// (connexion, I/O, réponse `ok:false`) devient un « Sagrament rompu » et laisse
/// la connexion fermée pour forcer une reconnexion propre au prochain appel.
fn send_cmd(cmd: &str, args: Vec<Value>, line: usize) -> FariResult<Value> {
    let payload = serde_json::json!({
        "cmd": cmd,
        "args": args.into_iter().map(value_to_json).collect::<Vec<_>>(),
    });
    let text = payload.to_string();

    CONN.with(|cell| -> FariResult<Value> {
        let mut guard = cell.borrow_mut();

        // Connexion paresseuse.
        if guard.is_none() {
            let url = nav_url();
            let (socket, _resp) = connect(url.as_str()).map_err(|e| FariError::at(
                format!("Navigateur injoignable ({url}). Le processus Electron est-il lancé ? — {e}"),
                line,
            ))?;
            *guard = Some(socket);
        }

        // On sort la connexion : si l'un des `?` ci-dessous échoue, `socket` est
        // droppé (connexion fermée) et `guard` reste None → reconnexion suivante.
        let mut socket = guard.take().unwrap();

        socket.send(Message::Text(text)).map_err(|e|
            FariError::at(format!("Échec d'envoi au navigateur : {e}"), line))?;

        // Lecture de la réponse texte (on ignore ping/pong/binaire).
        let reply = loop {
            match socket.read() {
                Ok(Message::Text(s)) => break s,
                Ok(Message::Close(_)) =>
                    return Err(FariError::at("Le navigateur a fermé la connexion.", line)),
                Ok(_) => continue,
                Err(e) =>
                    return Err(FariError::at(format!("Échec de lecture depuis le navigateur : {e}"), line)),
            }
        };

        let jv: serde_json::Value = serde_json::from_str(&reply).map_err(|e|
            FariError::at(format!("Réponse du navigateur illisible : {e}"), line))?;

        if !jv.get("ok").and_then(|v| v.as_bool()).unwrap_or(false) {
            let msg = jv.get("error").and_then(|v| v.as_str())
                .unwrap_or("erreur inconnue du navigateur").to_string();
            return Err(FariError::at(format!("Navigateur : {msg}"), line));
        }

        let result = json_to_value(jv.get("result").cloned().unwrap_or(serde_json::Value::Null));
        // Succès : la connexion est saine, on la conserve pour la réutiliser.
        *guard = Some(socket);
        Ok(result)
    })
}

// ─── Verbes exposés à Fari ──────────────────────────────────────────────────

/// `visita(url)` — navigue vers l'URL ; renvoie l'URL finale (après redirections).
pub fn visita(args: Vec<Value>, line: usize) -> FariResult<Value> {
    if args.is_empty() {
        return Err(FariError::at("visita(url): une URL est requise.", line));
    }
    send_cmd("visita", args, line)
}

/// `atende(quoi)` — attend un état de la page. « cargament »/« chargement » (défaut)
/// attend la fin du chargement ; sinon `quoi` est un sélecteur CSS à voir apparaître.
pub fn atende(args: Vec<Value>, line: usize) -> FariResult<Value> {
    send_cmd("atende", args, line)
}

/// `lit(quoi)` — lit la page. « titre » → titre, « url » → URL, « texte » → corps ;
/// sinon `quoi` est un sélecteur CSS et renvoie le texte du premier élément (ou nul).
pub fn lit(args: Vec<Value>, line: usize) -> FariResult<Value> {
    send_cmd("lit", args, line)
}

/// `clic(selecteur)` — clique le premier élément correspondant au sélecteur CSS.
pub fn clic(args: Vec<Value>, line: usize) -> FariResult<Value> {
    if args.is_empty() {
        return Err(FariError::at("clic(selecteur): un sélecteur CSS est requis.", line));
    }
    send_cmd("clic", args, line)
}

/// `escriu(selecteur, texte)` — saisit `texte` dans le champ ciblé (input/textarea).
pub fn escriu(args: Vec<Value>, line: usize) -> FariResult<Value> {
    if args.len() < 2 {
        return Err(FariError::at("escriu(selecteur, texte): sélecteur et texte requis.", line));
    }
    send_cmd("escriu", args, line)
}

/// `navigateur_fermer()` — ferme la connexion au navigateur (sans quitter Electron).
pub fn fermer(_args: Vec<Value>, _line: usize) -> FariResult<Value> {
    CONN.with(|cell| {
        if let Some(mut s) = cell.borrow_mut().take() {
            let _ = s.close(None);
        }
    });
    Ok(Value::Null)
}
