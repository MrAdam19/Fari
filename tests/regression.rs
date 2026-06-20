//! Test d'intégration : exécute la suite de régression Fari et vérifie qu'elle
//! se termine avec succès (« TOUS LES TESTS PASSENT », code de sortie 0).
//!
//! La suite elle-même est écrite en Fari : `tests/fari/regression.fari`.

use std::process::Command;

#[test]
fn suite_regression_fari() {
    let exe = env!("CARGO_BIN_EXE_fari");
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fari/regression.fari");

    let output = Command::new(exe)
        .arg(script)
        .output()
        .expect("échec du lancement du binaire fari");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(
        output.status.success(),
        "la suite de régression a échoué (code {:?})\n--- stdout ---\n{}\n--- stderr ---\n{}",
        output.status.code(),
        stdout,
        stderr,
    );
    assert!(
        stdout.contains("TOUS LES TESTS PASSENT"),
        "message de succès absent\n--- stdout ---\n{}\n--- stderr ---\n{}",
        stdout,
        stderr,
    );
}
