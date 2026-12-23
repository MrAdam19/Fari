//! Socle des programmes compilés : la runtime seule, dans laquelle
//! `fari compiler` insère le code d'un programme.

use fari_abi::{InfoSocle, MAGIQUE_SOCLE, VERSION};

/// Lu par `fari compiler` (section `.fari_socle`, `__DATA,__fari_socle`
/// sous macOS), qui y écrit l'adresse du point d'entrée du programme,
/// relative à la structure.
#[used]
#[no_mangle]
#[cfg_attr(not(target_vendor = "apple"), link_section = ".fari_socle")]
#[cfg_attr(target_vendor = "apple", link_section = "__DATA,__fari_socle")]
pub static FARI_SOCLE: InfoSocle = InfoSocle { magique: MAGIQUE_SOCLE, version: VERSION, reserve: 0, entree: 0 };

fn main() {
    std::process::exit(fari_runtime::demarrage::lancer(&FARI_SOCLE));
}
