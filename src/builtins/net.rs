//! Sockets bruts — TCP (client + serveur) et UDP. Au-delà du client HTTP déjà
//! présent (io.rs). Poignées entières (i64) sur `Interpreter.tcp_streams` /
//! `tcp_listeners` / `udp_sockets`, même schéma que les connexions SQL
//! (`db_connections`) : compteur `handle_next_id` partagé.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream, UdpSocket};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use indexmap::IndexMap;

use crate::error::{FariError, FariResult};
use crate::interpreter::Interpreter;
use crate::value::{FariDict, Value};

fn str_arg(args: &[Value], i: usize, fname: &str, line: usize) -> FariResult<String> {
    args.get(i).map(|v| v.to_display())
        .ok_or_else(|| FariError::at(format!("{}(): argument {} (texte) requis.", fname, i + 1), line))
}
fn int_arg(args: &[Value], i: usize, fname: &str, line: usize) -> FariResult<i64> {
    args.get(i).and_then(|v| v.to_int())
        .ok_or_else(|| FariError::at(format!("{}(): argument {} (entier) requis.", fname, i + 1), line))
}
fn opt_int_arg(args: &[Value], i: usize) -> Option<i64> {
    args.get(i).and_then(|v| v.to_int())
}
/// Données à envoyer : `Bytes` telles quelles, tout autre type via `to_display()`
/// (texte → UTF-8) — cohérent avec `vers_octets`/`octets_vers_texte` (text.rs).
fn to_bytes(v: &Value) -> Vec<u8> {
    match v {
        Value::Bytes(b) => b.clone(),
        other => other.to_display().into_bytes(),
    }
}

/// `set_read_timeout` expiré → `WouldBlock`/`TimedOut` selon l'OS ; message
/// clair (« délai dépassé ») plutôt que l'errno brut, cohérent avec
/// `accepter_tcp()`.
fn io_err(e: std::io::Error, fname: &str, line: usize) -> FariError {
    use std::io::ErrorKind;
    if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) {
        FariError::at(format!("{}(): délai dépassé.", fname), line)
    } else {
        FariError::at(format!("{}: {}", fname, e), line)
    }
}

// ─── TCP client ─────────────────────────────────────────────────────────────

pub fn connecter_tcp(interp: &mut Interpreter, args: Vec<Value>, line: usize) -> FariResult<Value> {
    let hote = str_arg(&args, 0, "connecter_tcp", line)?;
    let port = int_arg(&args, 1, "connecter_tcp", line)?;
    let addr = format!("{}:{}", hote, port);
    let stream = TcpStream::connect(&addr)
        .map_err(|e| FariError::at(format!("connecter_tcp '{}': {}", addr, e), line))?;
    let id = interp.handle_next_id;
    interp.handle_next_id += 1;
    interp.tcp_streams.insert(id, stream);
    Ok(Value::Int(id))
}

pub fn envoyer_tcp(interp: &mut Interpreter, args: Vec<Value>, line: usize) -> FariResult<Value> {
    let id = int_arg(&args, 0, "envoyer_tcp", line)?;
    let data = args.get(1).map(to_bytes)
        .ok_or_else(|| FariError::at("envoyer_tcp(): donnée à envoyer requise.", line))?;
    let stream = interp.tcp_streams.get_mut(&id)
        .ok_or_else(|| FariError::at("envoyer_tcp(): connexion TCP invalide (fermée ou jamais ouverte).", line))?;
    stream.write_all(&data).map_err(|e| FariError::at(format!("envoyer_tcp: {}", e), line))?;
    Ok(Value::Int(data.len() as i64))
}

pub fn recevoir_tcp(interp: &mut Interpreter, args: Vec<Value>, line: usize) -> FariResult<Value> {
    let id = int_arg(&args, 0, "recevoir_tcp", line)?;
    let max = opt_int_arg(&args, 1).filter(|n| *n > 0).unwrap_or(4096) as usize;
    let timeout_ms = opt_int_arg(&args, 2);
    let stream = interp.tcp_streams.get_mut(&id)
        .ok_or_else(|| FariError::at("recevoir_tcp(): connexion TCP invalide (fermée ou jamais ouverte).", line))?;
    stream.set_read_timeout(timeout_ms.map(|ms| Duration::from_millis(ms.max(0) as u64)))
        .map_err(|e| FariError::at(format!("recevoir_tcp: {}", e), line))?;
    let mut buf = vec![0u8; max];
    let n = stream.read(&mut buf).map_err(|e| io_err(e, "recevoir_tcp", line))?;
    buf.truncate(n);
    Ok(Value::Bytes(buf))
}

pub fn fermer_tcp(interp: &mut Interpreter, args: Vec<Value>, _line: usize) -> FariResult<Value> {
    if let Some(id) = args.first().and_then(|v| v.to_int()) {
        interp.tcp_streams.remove(&id);
    }
    Ok(Value::Null)
}

// ─── TCP serveur ────────────────────────────────────────────────────────────

pub fn ecouter_tcp(interp: &mut Interpreter, args: Vec<Value>, line: usize) -> FariResult<Value> {
    let port = int_arg(&args, 0, "ecouter_tcp", line)?;
    // Par défaut local uniquement (127.0.0.1) — l'ouverture au réseau ("0.0.0.0")
    // doit être explicite.
    let hote = args.get(1).map(|v| v.to_display()).unwrap_or_else(|| "127.0.0.1".to_string());
    let addr = format!("{}:{}", hote, port);
    let listener = TcpListener::bind(&addr)
        .map_err(|e| FariError::at(format!("ecouter_tcp '{}': {}", addr, e), line))?;
    let id = interp.handle_next_id;
    interp.handle_next_id += 1;
    interp.tcp_listeners.insert(id, listener);
    Ok(Value::Int(id))
}

pub fn accepter_tcp(interp: &mut Interpreter, args: Vec<Value>, line: usize) -> FariResult<Value> {
    let id = int_arg(&args, 0, "accepter_tcp", line)?;
    let timeout_ms = opt_int_arg(&args, 1);
    let listener = interp.tcp_listeners.get(&id)
        .ok_or_else(|| FariError::at("accepter_tcp(): écoute TCP invalide (fermée ou jamais ouverte).", line))?;
    // `TcpListener` n'a pas de `set_read_timeout` natif (contrairement à
    // `TcpStream`) : on simule le délai via non-bloquant + attente courte.
    let (stream, peer) = if let Some(ms) = timeout_ms {
        listener.set_nonblocking(true).map_err(|e| FariError::at(format!("accepter_tcp: {}", e), line))?;
        let deadline = std::time::Instant::now() + Duration::from_millis(ms.max(0) as u64);
        let result = loop {
            match listener.accept() {
                Ok(r) => break Ok(r),
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    if std::time::Instant::now() >= deadline {
                        break Err(FariError::at("accepter_tcp(): délai dépassé.", line));
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(e) => break Err(FariError::at(format!("accepter_tcp: {}", e), line)),
            }
        };
        let _ = listener.set_nonblocking(false);
        result?
    } else {
        listener.accept().map_err(|e| FariError::at(format!("accepter_tcp: {}", e), line))?
    };
    let cid = interp.handle_next_id;
    interp.handle_next_id += 1;
    interp.tcp_streams.insert(cid, stream);
    let mut map = IndexMap::new();
    map.insert("id".to_string(), Value::Int(cid));
    map.insert("hote".to_string(), Value::Str(peer.ip().to_string()));
    map.insert("port".to_string(), Value::Int(peer.port() as i64));
    Ok(Value::Dict(FariDict(Arc::new(Mutex::new(map)))))
}

pub fn fermer_ecoute_tcp(interp: &mut Interpreter, args: Vec<Value>, _line: usize) -> FariResult<Value> {
    if let Some(id) = args.first().and_then(|v| v.to_int()) {
        interp.tcp_listeners.remove(&id);
    }
    Ok(Value::Null)
}

// ─── UDP ────────────────────────────────────────────────────────────────────

pub fn socket_udp(interp: &mut Interpreter, args: Vec<Value>, line: usize) -> FariResult<Value> {
    // Sans argument : port éphémère côté client (`0.0.0.0:0`). Avec hôte/port :
    // liaison précise, façon serveur.
    let hote = args.first().map(|v| v.to_display()).unwrap_or_else(|| "0.0.0.0".to_string());
    let port = opt_int_arg(&args, 1).unwrap_or(0);
    let addr = format!("{}:{}", hote, port);
    let sock = UdpSocket::bind(&addr)
        .map_err(|e| FariError::at(format!("socket_udp '{}': {}", addr, e), line))?;
    let id = interp.handle_next_id;
    interp.handle_next_id += 1;
    interp.udp_sockets.insert(id, sock);
    Ok(Value::Int(id))
}

pub fn envoyer_udp(interp: &mut Interpreter, args: Vec<Value>, line: usize) -> FariResult<Value> {
    let id = int_arg(&args, 0, "envoyer_udp", line)?;
    let hote = str_arg(&args, 1, "envoyer_udp", line)?;
    let port = int_arg(&args, 2, "envoyer_udp", line)?;
    let data = args.get(3).map(to_bytes)
        .ok_or_else(|| FariError::at("envoyer_udp(): donnée à envoyer requise.", line))?;
    let sock = interp.udp_sockets.get(&id)
        .ok_or_else(|| FariError::at("envoyer_udp(): socket UDP invalide (fermé ou jamais ouvert).", line))?;
    let addr = format!("{}:{}", hote, port);
    let n = sock.send_to(&data, &addr)
        .map_err(|e| FariError::at(format!("envoyer_udp '{}': {}", addr, e), line))?;
    Ok(Value::Int(n as i64))
}

pub fn recevoir_udp(interp: &mut Interpreter, args: Vec<Value>, line: usize) -> FariResult<Value> {
    let id = int_arg(&args, 0, "recevoir_udp", line)?;
    let max = opt_int_arg(&args, 1).filter(|n| *n > 0).unwrap_or(4096) as usize;
    let timeout_ms = opt_int_arg(&args, 2);
    let sock = interp.udp_sockets.get(&id)
        .ok_or_else(|| FariError::at("recevoir_udp(): socket UDP invalide (fermé ou jamais ouvert).", line))?;
    sock.set_read_timeout(timeout_ms.map(|ms| Duration::from_millis(ms.max(0) as u64)))
        .map_err(|e| FariError::at(format!("recevoir_udp: {}", e), line))?;
    let mut buf = vec![0u8; max];
    let (n, from) = sock.recv_from(&mut buf)
        .map_err(|e| io_err(e, "recevoir_udp", line))?;
    buf.truncate(n);
    let mut map = IndexMap::new();
    map.insert("donnees".to_string(), Value::Bytes(buf));
    map.insert("hote".to_string(), Value::Str(from.ip().to_string()));
    map.insert("port".to_string(), Value::Int(from.port() as i64));
    Ok(Value::Dict(FariDict(Arc::new(Mutex::new(map)))))
}

pub fn fermer_udp(interp: &mut Interpreter, args: Vec<Value>, _line: usize) -> FariResult<Value> {
    if let Some(id) = args.first().and_then(|v| v.to_int()) {
        interp.udp_sockets.remove(&id);
    }
    Ok(Value::Null)
}
