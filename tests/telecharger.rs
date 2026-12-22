//! Téléchargements (`telecharger`, `telecharger_octets`) et octets traités
//! comme une liste — de bout en bout, contre un petit serveur HTTP local
//! (aucun accès à Internet).

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

static COMPTEUR: AtomicU32 = AtomicU32::new(0);

/// Sert `/binaire` (les 256 valeurs d'octet, deux fois), `/latin1`
/// (« café » en latin-1), `/texte` (UTF-8) et 404 pour le reste.
fn serveur() -> u16 {
    let ecoute = TcpListener::bind("127.0.0.1:0").expect("port local");
    let port = ecoute.local_addr().expect("adresse").port();
    std::thread::spawn(move || {
        for flux in ecoute.incoming() {
            let Ok(mut flux) = flux else { continue };
            let mut lecteur = BufReader::new(flux.try_clone().expect("flux"));
            let mut demande = String::new();
            if lecteur.read_line(&mut demande).is_err() {
                continue;
            }
            // Reste de l'en-tête de la demande.
            loop {
                let mut l = String::new();
                if lecteur.read_line(&mut l).map(|n| n == 0).unwrap_or(true) || l == "\r\n" {
                    break;
                }
            }
            let chemin = demande.split_whitespace().nth(1).unwrap_or("").to_string();
            let (statut, corps): (&str, Vec<u8>) = match chemin.as_str() {
                "/binaire" => ("200 OK", (0..512).map(|i| (i % 256) as u8).collect()),
                "/latin1" => ("200 OK", b"caf\xe9".to_vec()),
                "/texte" => ("200 OK", "Crème brûlée".as_bytes().to_vec()),
                _ => ("404 Not Found", b"introuvable".to_vec()),
            };
            let entete = format!("HTTP/1.1 {statut}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", corps.len());
            let _ = flux.write_all(entete.as_bytes());
            let _ = flux.write_all(&corps);
        }
    });
    port
}

/// (sortie, erreurs, succès), le programme étant lancé dans un dossier vide.
fn lancer(src: &str) -> (String, String, bool) {
    let id = COMPTEUR.fetch_add(1, Ordering::SeqCst);
    let d = std::env::temp_dir().join(format!("fari_telecharger_{}_{id}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("dossier temporaire");
    std::fs::write(d.join("essai.fari"), src).expect("écriture du programme");
    let sortie = Command::new(env!("CARGO_BIN_EXE_fari")).arg("essai.fari").current_dir(&d).output().expect("lancement de fari");
    let _ = std::fs::remove_dir_all(&d);
    (
        String::from_utf8_lossy(&sortie.stdout).into_owned(),
        String::from_utf8_lossy(&sortie.stderr).into_owned(),
        sortie.status.success(),
    )
}

#[test]
fn telechargements() {
    let port = serveur();
    let src = r#"
U <- "http://127.0.0.1:PORT"
dist telecharger(U + "/binaire", "f.bin")
o <- lire_octets("f.bin")
dist [longueur(o), o[1], o[256], o[257], o[-1]]
dist existe("f.bin.partiel")
dist octets_vers_texte(telecharger_octets(U + "/latin1"), "latin-1")
dist telecharger(U + "/texte")
dist telecharger(U + "/texte", nul)
assaier:
    telecharger(U + "/absent", "a.bin")
si damno e:
    dist texte(e)
ci fine
dist [existe("a.bin"), existe("a.bin.partiel")]
assaier:
    telecharger_octets(U + "/absent")
si damno e:
    dist texte(e)
ci fine
"#
    .replace("PORT", &port.to_string());
    let (out, err, ok) = lancer(&src);
    assert!(ok, "le programme a échoué :\n{err}\n{out}");
    let l: Vec<&str> = out.lines().collect();
    assert_eq!(l[0], "512");
    assert_eq!(l[1], "[512, 0, 255, 0, 255]");
    assert_eq!(l[2], "faux");
    assert_eq!(l[3], "café");
    assert_eq!(l[4], "Crème brûlée");
    assert_eq!(l[5], "Crème brûlée");
    assert!(l[6].contains("telecharger : le serveur a répondu 404 (introuvable) pour http://127.0.0.1:"), "{}", l[6]);
    assert_eq!(l[7], "[faux, faux]");
    assert!(l[8].contains("telecharger_octets : le serveur a répondu 404"), "{}", l[8]);
}

#[test]
fn adresse_injoignable() {
    // Un port fermé : l'erreur dit qu'on ne peut pas joindre l'adresse.
    let port = TcpListener::bind("127.0.0.1:0").expect("port").local_addr().expect("adresse").port();
    let (out, err, ok) = lancer(&format!("telecharger(\"http://127.0.0.1:{port}/x\", \"x.bin\")\n"));
    assert!(!ok, "devait échouer : {out}");
    assert!(err.contains("telecharger : impossible de joindre http://127.0.0.1:"), "{err}");
}

#[test]
fn octets_comme_une_liste() {
    let (out, err, ok) = lancer(
        r#"o <- octets("aé€z")
dist [o[1], o[-1], longueur(o[2..3]), longueur(o[..2]), longueur(o[-2..])]
dist [x por cadhuna x in o]
dist [x por cadhuna x in o[1..7 pas 2]]
dist octets_vers_texte(o[4..6])
dist longueur(o[5..2])
"#,
    );
    assert!(ok, "le programme a échoué :\n{err}\n{out}");
    let l: Vec<&str> = out.lines().collect();
    assert_eq!(l, ["[97, 122, 2, 2, 2]", "[97, 195, 169, 226, 130, 172, 122]", "[97, 169, 130, 122]", "€", "0"]);
    let (_, err, ok) = lancer("o <- octets(\"ab\")\ndist o[3]\n");
    assert!(!ok);
    assert!(err.contains("Index 3 hors bornes (2 octets)"), "{err}");
}
