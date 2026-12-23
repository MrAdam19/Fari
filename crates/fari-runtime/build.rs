//! Réglages de l'édition des liens du socle.

fn main() {
    // macOS : de la place après les commandes de chargement de l'en-tête
    // Mach-O, où `fari compiler` ajoute celles des segments du programme.
    if std::env::var("CARGO_CFG_TARGET_VENDOR").as_deref() == Ok("apple") {
        println!("cargo:rustc-link-arg-bin=fari-socle=-Wl,-headerpad,0x4000");
    }
    println!("cargo:rerun-if-changed=build.rs");
}
