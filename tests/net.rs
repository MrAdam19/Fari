//! Tests d'intégration des **sockets bruts** (TCP client/serveur + UDP),
//! au-delà du client HTTP déjà présent (io.rs). Le serveur et le client
//! tournent dans le même script Fari via `fil` (vrais threads), synchronisés
//! par une `cellule` partagée — pas de dépendance à un service externe.
//!
//! Ports : chaque test réserve une plage dédiée (compteur atomique × 10) pour
//! éviter les collisions quand `cargo test` exécute les tests en parallèle.

use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

static COUNTER: AtomicU32 = AtomicU32::new(0);

fn run(src: &str) -> String {
    let exe = env!("CARGO_BIN_EXE_fari");
    let id = COUNTER.fetch_add(1, Ordering::SeqCst);
    let path = std::env::temp_dir().join(format!("fari_net_{}_{}.fari", std::process::id(), id));
    std::fs::write(&path, src).expect("écriture du fichier temporaire");

    let output = Command::new(exe)
        .arg(&path)
        .output()
        .expect("échec du lancement du binaire fari");
    let _ = std::fs::remove_file(&path);

    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    )
}

/// Port de base dédié à ce process de test, espacé pour ne pas collisionner
/// avec les autres appels de `port()` dans le même run.
fn port() -> u16 {
    18000 + (COUNTER.fetch_add(1, Ordering::SeqCst) as u16) * 7
}

#[test]
fn tcp_aller_retour_client_serveur() {
    let p = port();
    let src = format!(r#"
quet pret <- partage(faux)
savir serveur():
    quet ecoute <- ecouter_tcp({p})
    pret.ecrire(vrai)
    quet conn <- accepter_tcp(ecoute)
    quet msg <- recevoir_tcp(conn["id"])
    envoyer_tcp(conn["id"], "echo: " + octets_vers_texte(msg))
    fermer_tcp(conn["id"])
    fermer_ecoute_tcp(ecoute)
ci fine
quet fs <- fil(serveur)
in quant non pret.lire():
    attendre(1)
ci fine
quet c <- connecter_tcp("127.0.0.1", {p})
envoyer_tcp(c, "bonjour")
dist octets_vers_texte(recevoir_tcp(c))
fermer_tcp(c)
attendre_fil(fs)
"#, p = p);
    let out = run(&src);
    assert!(out.contains("echo: bonjour"), "{}", out);
}

#[test]
fn tcp_envoyer_retourne_le_nombre_doctets() {
    let p = port();
    let src = format!(r#"
quet pret <- partage(faux)
savir serveur():
    quet ecoute <- ecouter_tcp({p})
    pret.ecrire(vrai)
    quet conn <- accepter_tcp(ecoute)
    recevoir_tcp(conn["id"])
    fermer_tcp(conn["id"])
    fermer_ecoute_tcp(ecoute)
ci fine
quet fs <- fil(serveur)
in quant non pret.lire():
    attendre(1)
ci fine
quet c <- connecter_tcp("127.0.0.1", {p})
dist envoyer_tcp(c, "12345")
fermer_tcp(c)
attendre_fil(fs)
"#, p = p);
    let out = run(&src);
    assert!(out.contains('5'), "{}", out);
}

#[test]
fn udp_aller_retour() {
    let p = port();
    let p2 = p + 1;
    let src = format!(r#"
quet a <- socket_udp("127.0.0.1", {p})
quet b <- socket_udp("127.0.0.1", {p2})
envoyer_udp(b, "127.0.0.1", {p}, "coucou udp")
quet r <- recevoir_udp(a, 4096, 2000)
dist octets_vers_texte(r["donnees"])
dist r["port"]
fermer_udp(a)
fermer_udp(b)
"#, p = p, p2 = p2);
    let out = run(&src);
    assert!(out.contains("coucou udp"), "{}", out);
    assert!(out.contains(&p2.to_string()), "{}", out);
}

#[test]
fn tcp_connexion_refusee_erreur_claire() {
    // Port local presque certainement fermé (pas de serveur en écoute).
    let out = run("connecter_tcp(\"127.0.0.1\", 1)\n");
    assert!(out.contains("Sagrament rompu"), "{}", out);
    assert!(out.contains("connecter_tcp"), "{}", out);
}

#[test]
fn tcp_poignee_invalide_erreur_claire() {
    let out = run("envoyer_tcp(999999, \"x\")\n");
    assert!(out.contains("invalide"), "{}", out);
}

#[test]
fn tcp_accepter_delai_depasse() {
    let p = port();
    let src = format!(
        "quet ecoute <- ecouter_tcp({p})\ndist accepter_tcp(ecoute, 150)\n",
        p = p
    );
    let out = run(&src);
    assert!(out.contains("délai dépassé"), "{}", out);
}

#[test]
fn tcp_recevoir_delai_depasse() {
    let p = port();
    let src = format!(r#"
quet ecoute <- ecouter_tcp({p})
quet c <- connecter_tcp("127.0.0.1", {p})
quet conn <- accepter_tcp(ecoute)
dist recevoir_tcp(conn["id"], 4096, 150)
"#, p = p);
    let out = run(&src);
    assert!(out.contains("délai dépassé"), "{}", out);
}
