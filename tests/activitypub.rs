//! Tests d'intégration du **serveur fédéré ActivityPub** (module
//! `src/activitypub/`) : deux acteurs Fari locaux (chacun dans son propre
//! `fil`, comme un serveur TCP brut) échangent de vraies requêtes HTTP
//! signées (RSA-SHA256, HTTP Signatures) — pas de mock, le pipeline complet
//! WebFinger + profil JSON-LD + inbox/outbox + vérification de signature est
//! exercé de bout en bout.
//!
//! Ports dédiés (20000+, espacés) pour éviter les collisions avec les autres
//! suites (net.rs : 18000+, regression.fari : 19500+) quand `cargo test`
//! exécute les binaires en parallèle.

use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

static COUNTER: AtomicU32 = AtomicU32::new(0);

fn run(src: &str) -> String {
    let exe = env!("CARGO_BIN_EXE_fari");
    let id = COUNTER.fetch_add(1, Ordering::SeqCst);
    let path = std::env::temp_dir().join(format!("fari_ap_{}_{}.fari", std::process::id(), id));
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

fn port() -> u16 {
    20000 + (COUNTER.fetch_add(1, Ordering::SeqCst) as u16) * 11
}

fn db_path(label: &str) -> String {
    let id = COUNTER.fetch_add(1, Ordering::SeqCst);
    std::env::temp_dir().join(format!("fari_ap_{}_{}_{}.db", std::process::id(), id, label))
        .to_string_lossy().to_string()
}

#[test]
fn follow_accept_et_publication_note_bout_en_bout() {
    let pa = port();
    let pb = port();
    let dba = db_path("alice");
    let dbb = db_path("bob");
    let _ = std::fs::remove_file(&dba);
    let _ = std::fs::remove_file(&dbb);

    let src = format!(r#"
quet stop_a <- partage(faux)
quet stop_b <- partage(faux)
savir lancer(nom, domaine, bd, port, stop):
    ap_serveur_ecouter(nom, domaine, bd, port, "127.0.0.1", stop)
ci fine
quet ta <- fil(lancer, "alice", "127.0.0.1:{pa}", "{dba}", {pa}, stop_a)
quet tb <- fil(lancer, "bob", "127.0.0.1:{pb}", "{dbb}", {pb}, stop_b)
attendre(400)

quet info_a <- ap_acteur_creer("alice", "127.0.0.1:{pa}", "{dba}")
quet info_b <- ap_acteur_creer("bob", "127.0.0.1:{pb}", "{dbb}")

ap_suivre("alice", "127.0.0.1:{pa}", "{dba}", info_b["uri"])
attendre(600)

dist "ABONNES:" + texte(ap_abonnes("bob", "127.0.0.1:{pb}", "{dbb}"))
dist "SUIVIS:" + texte(ap_suivis("alice", "127.0.0.1:{pa}", "{dba}"))

ap_publier_note("bob", "127.0.0.1:{pb}", "{dbb}", "coucou fediverse")
attendre(600)

quet inbox <- ap_boite_reception("alice", "127.0.0.1:{pa}", "{dba}")
dist "INBOX:" + texte(inbox)

quet outbox <- ap_boite_envoi("bob", "127.0.0.1:{pb}", "{dbb}")
dist "OUTBOX:" + texte(outbox)

stop_a.ecrire(vrai)
stop_b.ecrire(vrai)
attendre_fil(ta)
attendre_fil(tb)
"#, pa = pa, pb = pb, dba = dba, dbb = dbb);

    let out = run(&src);
    assert!(out.contains(&format!("ABONNES:[\"http://127.0.0.1:{}/users/alice\"]", pa)), "{}", out);
    assert!(out.contains("SUIVIS:") && out.contains("statut: \"accepte\""), "{}", out);
    assert!(out.contains("coucou fediverse"), "{}", out);
    assert!(out.contains("INBOX:") && out.contains("type: \"Create\""), "{}", out);
    assert!(out.contains("OUTBOX:") && out.contains("type: \"Create\""), "{}", out);

    let _ = std::fs::remove_file(&dba);
    let _ = std::fs::remove_file(&dbb);
}

#[test]
fn webfinger_profil_et_resolution() {
    let p = port();
    let db = db_path("carol");
    let _ = std::fs::remove_file(&db);

    let src = format!(r#"
quet stop <- partage(faux)
savir lancer(nom, domaine, bd, port, s):
    ap_serveur_ecouter(nom, domaine, bd, port, "127.0.0.1", s)
ci fine
quet t <- fil(lancer, "carol", "127.0.0.1:{p}", "{db}", {p}, stop)
attendre(400)

dist http_get("http://127.0.0.1:{p}/users/carol")
dist http_get("http://127.0.0.1:{p}/.well-known/webfinger?resource=acct:carol@127.0.0.1:{p}")
dist ap_resoudre("@carol@127.0.0.1:{p}")

stop.ecrire(vrai)
attendre_fil(t)
"#, p = p, db = db);

    let out = run(&src);
    assert!(out.contains("\"type\":\"Person\""), "{}", out);
    assert!(out.contains("publicKeyPem"), "{}", out);
    assert!(out.contains("acct:carol@127.0.0.1"), "{}", out);
    assert!(out.contains(&format!("http://127.0.0.1:{}/users/carol", p)), "{}", out);

    let _ = std::fs::remove_file(&db);
}

#[test]
fn inbox_rejette_une_requete_non_signee() {
    let p = port();
    let db = db_path("dave");
    let _ = std::fs::remove_file(&db);

    let src = format!(r#"
quet stop <- partage(faux)
savir lancer(nom, domaine, bd, port, s):
    ap_serveur_ecouter(nom, domaine, bd, port, "127.0.0.1", s)
ci fine
quet t <- fil(lancer, "dave", "127.0.0.1:{p}", "{db}", {p}, stop)
attendre(400)
http_post("http://127.0.0.1:{p}/users/dave/inbox", '{{{{"type": "Follow"}}}}')
stop.ecrire(vrai)
attendre_fil(t)
"#, p = p, db = db);

    let out = run(&src);
    assert!(out.contains("401"), "{}", out);

    let _ = std::fs::remove_file(&db);
}
