//! Pour les tests seulement : `FARI_TEST_CIBLE` (le système que vise
//! `tests/compilation.rs`) donne `fari_test_windows` ou `fari_test_macos`.
//! Les tests du niveau 4 que ce système ne fait pas encore tourner s'y
//! marquent ainsi « ignored », au lieu de passer pour réussis sans rien
//! vérifier. Sans `FARI_TEST_CIBLE`, rien ne change.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=FARI_TEST_CIBLE");
    println!("cargo:rustc-check-cfg=cfg(fari_test_windows)");
    println!("cargo:rustc-check-cfg=cfg(fari_test_macos)");
    let cible = std::env::var("FARI_TEST_CIBLE").unwrap_or_default();
    if cible.starts_with("windows") {
        println!("cargo:rustc-cfg=fari_test_windows");
    } else if cible.starts_with("macos") {
        println!("cargo:rustc-cfg=fari_test_macos");
    }
}
