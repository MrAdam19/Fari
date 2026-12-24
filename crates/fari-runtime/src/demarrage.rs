//! Démarrage d'un programme compilé, dans le socle.
//!
//! Le socle (`src/bin/fari-socle.rs`) est cette runtime compilée en
//! exécutable statique. `fari compiler` y ajoute le code du programme (des
//! segments ELF de plus) et écrit dans sa structure [`InfoSocle`] où se
//! trouve le point d'entrée.

use std::io::Write;

use fari_abi::{Contexte, InfoSocle};

use crate::messages;
use crate::services;

/// Point d'entrée inséré, s'il y en a un.
pub fn entree(info: &'static InfoSocle) -> Option<unsafe extern "C" fn(*mut Contexte)> {
    // Lecture en mémoire : la valeur écrite dans le fichier par `fari
    // compiler` n'est pas celle que voit le compilateur Rust.
    let decalage = unsafe { std::ptr::read_volatile(&info.entree) };
    if decalage == 0 {
        return None;
    }
    let adresse = (info as *const InfoSocle as isize).wrapping_add(decalage as isize);
    // SAFETY : `fari compiler` a écrit là l'adresse d'une fonction
    // `extern "C" fn(*mut Contexte)` du segment qu'il a ajouté.
    Some(unsafe { std::mem::transmute::<isize, unsafe extern "C" fn(*mut Contexte)>(adresse) })
}

/// Pile du programme compilé. Réservée, pas occupée : la mémoire n'est
/// prise qu'au fur et à mesure. Une récursion profonde va ainsi bien plus
/// loin que dans l'interpréteur.
const PILE: usize = 256 << 20;

/// Lance le programme inséré et rend le code de sortie : 0, 1 après une
/// erreur (affichée comme par l'interpréteur), 141 si la sortie standard a
/// été fermée.
///
/// Le programme tourne sur un fil à grande pile, nommé « main ». Si la
/// récursion l'épuise quand même, Rust l'arrête avec le message de
/// l'interpréteur (« thread 'main' has overflowed its stack », code 134),
/// pas sur une erreur de segmentation muette.
pub fn lancer(info: &'static InfoSocle) -> i32 {
    let fil = std::thread::Builder::new().name("main".into()).stack_size(PILE).spawn(move || executer(info));
    match fil {
        Ok(fil) => fil.join().unwrap_or(101),
        // Pas de fil possible (limite du système) : sur la pile du processus.
        Err(_) => executer(info),
    }
}

fn executer(info: &'static InfoSocle) -> i32 {
    let Some(entree) = entree(info) else {
        eprintln!("fari-socle : ce socle ne contient aucun programme (il sert à « fari compiler »).");
        return 2;
    };
    let mut ctx = services::contexte();
    // SAFETY : le contexte vit pendant tout le programme.
    unsafe { entree(&mut ctx) };
    let _ = std::io::stdout().flush();
    match unsafe { services::prendre_erreur(&mut ctx) } {
        None => 0,
        Some(e) if e.message == messages::SORTIE_FERMEE => 141,
        Some(e) => {
            let (fichier, ligne) = services::fichier_et_ligne(e.ligne);
            let mut rapport = messages::rapport(fichier, ligne, &e.message);
            if let Some(indice) = e.indice {
                rapport.push_str(&format!("\n  ↳ Vouliez-vous dire « {indice} » ?"));
            }
            eprintln!("{rapport}");
            1
        }
    }
}
