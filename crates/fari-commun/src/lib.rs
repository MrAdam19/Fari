//! Calculs communs à l'interpréteur de Fari et à la runtime des programmes
//! compilés (`fari-runtime`).
//!
//! Les deux ont leur propre représentation des valeurs ; ce crate ne
//! travaille donc que sur des types de Rust. Ce qu'il calcule est fait une
//! seule fois, ce qui garantit des résultats identiques dans les deux modes
//! (y compris l'ordre des comparaisons d'un tri, donc la première erreur).

#![cfg_attr(not(feature = "nombres"), no_std)]

extern crate alloc;

pub mod encodage;
pub mod environnement;
pub mod hasard;
#[cfg(feature = "nombres")]
pub mod nombres;
pub mod reel;
pub mod suggestion;
pub mod texte;
pub mod tranche;
pub mod tri;
pub mod types_liste;
