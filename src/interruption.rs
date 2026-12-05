//! Ctrl-C : interrompt le code Fari en cours au lieu de tuer le processus.
//!
//! Le gestionnaire de SIGINT (installé par le REPL et le shell interactif, pas
//! pour un script) lève un drapeau ; l'interpréteur le consulte avant chaque
//! instruction et s'arrête avec une erreur que `assaier` n'attrape pas. Le
//! drapeau reste levé jusqu'à ce que le mode interactif l'efface : toute la pile
//! d'appels se défait.

use std::sync::atomic::{AtomicBool, Ordering};

use crate::error::{FariError, FariResult};

static DEMANDEE: AtomicBool = AtomicBool::new(false);

extern "C" fn gestionnaire(_: libc::c_int) {
    DEMANDEE.store(true, Ordering::Relaxed);
}

/// Installe le gestionnaire de SIGINT.
pub fn installer() {
    // SAFETY : le gestionnaire ne fait qu'une écriture atomique
    // (async-signal-safe) ; `sa` est entièrement initialisée.
    unsafe {
        let mut sa: libc::sigaction = std::mem::zeroed();
        sa.sa_sigaction = gestionnaire as extern "C" fn(libc::c_int) as libc::sighandler_t;
        libc::sigemptyset(&mut sa.sa_mask);
        sa.sa_flags = libc::SA_RESTART;
        libc::sigaction(libc::SIGINT, &sa, std::ptr::null_mut());
    }
}

/// Une interruption est-elle en cours ?
pub fn demandee() -> bool {
    DEMANDEE.load(Ordering::Relaxed)
}

/// Lève le drapeau (tests, ou interruption demandée par du code).
pub fn demander() {
    DEMANDEE.store(true, Ordering::Relaxed);
}

pub fn effacer() {
    DEMANDEE.store(false, Ordering::Relaxed);
}

/// Erreur si une interruption est en cours.
pub fn verifier() -> FariResult<()> {
    if demandee() { Err(FariError::new("Interrompu (Ctrl-C).")) } else { Ok(()) }
}

/// Dort `ms` millisecondes, en se réveillant si Ctrl-C est pressé.
pub fn dormir(ms: u64) -> FariResult<()> {
    let fin = std::time::Instant::now() + std::time::Duration::from_millis(ms);
    loop {
        verifier()?;
        let reste = fin.saturating_duration_since(std::time::Instant::now());
        if reste.is_zero() { return Ok(()); }
        std::thread::sleep(reste.min(std::time::Duration::from_millis(20)));
    }
}
