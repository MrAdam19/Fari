//! `fari --mettre-a-jour` de bout en bout, contre un faux serveur de
//! releases local : rien n'est demandé à GitHub.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use sha2::{Digest, Sha256};

fn nom_archive() -> String {
    format!("fari-{}-{}.tar.gz", std::env::consts::OS, std::env::consts::ARCH)
}

/// Archive comme celles des releases : un « programme » qui donne `version`.
fn archive(dossier: &Path, version: &str) -> Vec<u8> {
    let d = dossier.join(format!("archive-{version}"));
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("fari"), format!("#!/bin/sh\necho 'fari {version}'\n")).unwrap();
    let a = dossier.join(format!("{version}.tar.gz"));
    let ok = Command::new("tar").arg("-C").arg(&d).arg("-czf").arg(&a).arg("fari").status().expect("tar");
    assert!(ok.success());
    std::fs::read(a).unwrap()
}

fn release(port: u16, cas: &str, avec_fichiers: bool) -> Vec<u8> {
    let n = nom_archive();
    let fichiers = if avec_fichiers {
        format!(r#"[{{"name": "{n}", "size": 1000, "browser_download_url": "http://127.0.0.1:{port}/{cas}/{n}"}}, {{"name": "{n}.sha256", "size": 90, "browser_download_url": "http://127.0.0.1:{port}/{cas}/{n}.sha256"}}]"#)
    } else {
        "[]".into()
    };
    format!(r#"{{"tag_name": "v9.9.9", "html_url": "https://example.org/v9.9.9", "assets": {fichiers}}}"#).into_bytes()
}

/// Une copie de fari hors du dossier `target` (sinon il refuse, à raison).
fn copie(dossier: &Path, nom: &str) -> PathBuf {
    let d = dossier.join(nom);
    std::fs::create_dir_all(&d).unwrap();
    let p = d.join("fari");
    std::fs::copy(env!("CARGO_BIN_EXE_fari"), &p).unwrap();
    p
}

/// (sortie, erreurs, succès)
fn mettre_a_jour(fari: &Path, port: u16, cas: &str, env: &[(&str, &str)]) -> (String, String, bool) {
    let mut c = Command::new(fari);
    c.arg("--mettre-a-jour").env("FARI_MISE_A_JOUR_SOURCE", format!("http://127.0.0.1:{port}/{cas}/latest"));
    for (k, v) in env {
        c.env(k, v);
    }
    let o = c.output().expect("lancement de fari");
    (String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned(), o.status.success())
}

fn version(fari: &Path) -> String {
    String::from_utf8_lossy(&Command::new(fari).arg("--version").output().unwrap().stdout).trim().to_string()
}

#[test]
#[cfg_attr(
    not(all(any(target_os = "linux", target_os = "macos"), any(target_arch = "x86_64", target_arch = "aarch64"))),
    ignore = "les programmes des releases sont pour Linux et macOS, x86-64 et ARM64"
)]
fn mise_a_jour_de_bout_en_bout() {
    let d = std::env::temp_dir().join(format!("fari_mise_a_jour_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let bonne = archive(&d, "9.9.9");
    let fausse = archive(&d, "1.0.0");
    let empreinte = |a: &[u8]| format!("{:x}  {}\n", Sha256::digest(a), nom_archive()).into_bytes();
    let n = nom_archive();
    let mut f: HashMap<String, Vec<u8>> = HashMap::new();
    for (cas, contenu, emp) in [("ok", &bonne, empreinte(&bonne)), ("empreinte", &bonne, vec![b'0'; 64]), ("version", &fausse, empreinte(&fausse))] {
        f.insert(format!("/{cas}/{n}"), contenu.clone());
        f.insert(format!("/{cas}/{n}.sha256"), emp);
    }
    // Faux serveur de releases. Les releases citent son port : elles
    // s'ajoutent une fois qu'il est démarré.
    let fichiers = std::sync::Arc::new(std::sync::Mutex::new(f));
    let partage = fichiers.clone();
    let s = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let port = s.server_addr().to_ip().unwrap().port();
    std::thread::spawn(move || {
        for r in s.incoming_requests() {
            let c = partage.lock().unwrap().get(r.url()).cloned();
            let _ = match c {
                Some(c) => r.respond(tiny_http::Response::from_data(c)),
                None => r.respond(tiny_http::Response::empty(404)),
            };
        }
    });
    {
        let mut f = fichiers.lock().unwrap();
        for cas in ["ok", "empreinte", "version"] {
            f.insert(format!("/{cas}/latest"), release(port, cas, true));
        }
        f.insert("/vide/latest".into(), release(port, "vide", false));
    }
    let actuelle = format!("fari {}", env!("CARGO_PKG_VERSION"));

    // Le programme de `cargo build` ne se remplace pas.
    let (_, err, ok) = mettre_a_jour(Path::new(env!("CARGO_BIN_EXE_fari")), port, "ok", &[]);
    assert!(!ok && err.contains("compilé depuis son code") && err.contains("git pull"), "{err}");

    // Déjà à jour : rien ne change.
    let p = copie(&d, "a_jour");
    let (out, err, ok) = mettre_a_jour(&p, port, "ok", &[("FARI_MISE_A_JOUR_VERSION", "9.9.9")]);
    assert!(ok && out.contains("Fari 9.9.9 est à jour."), "{out}{err}");
    assert_eq!(version(&p), actuelle);

    // Empreinte fausse, programme qui ne donne pas la bonne version, programme
    // pas encore prêt : refusé, l'ancien reste, aucun fichier provisoire.
    for (cas, attendu) in [("empreinte", "empreinte SHA-256"), ("version", "version attendue"), ("vide", "pas encore prêt")] {
        let p = copie(&d, cas);
        let (out, err, ok) = mettre_a_jour(&p, port, cas, &[]);
        assert!(!ok && err.contains(attendu), "{cas} : {out}{err}");
        assert_eq!(version(&p), actuelle, "{cas}");
        assert_eq!(std::fs::read_dir(p.parent().unwrap()).unwrap().count(), 1, "{cas} : fichier provisoire resté");
    }

    // Nouvelle version : téléchargée, vérifiée, installée à la place.
    let p = copie(&d, "nouvelle");
    let (out, err, ok) = mettre_a_jour(&p, port, "ok", &[]);
    assert!(ok, "{out}{err}");
    for a in ["Nouvelle version : 9.9.9", "Empreinte vérifiée.", "Fari 9.9.9 est installé", "Nouveautés : https://example.org/v9.9.9"] {
        assert!(out.contains(a), "{a} : {out}");
    }
    assert_eq!(version(&p), "fari 9.9.9");
    assert_eq!(std::fs::read_dir(p.parent().unwrap()).unwrap().count(), 1);
    let _ = std::fs::remove_dir_all(&d);
}
