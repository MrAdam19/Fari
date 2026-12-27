//! Runtime des programmes Fari compilés (`fari compiler`).
//!
//! Elle fournit au code généré ce qui ne se calcule pas sans elle : les
//! valeurs dynamiques (textes, entiers sans limite, listes, dictionnaires,
//! valeurs dont le
//! type n'est connu qu'à l'exécution), leurs opérations selon les règles de
//! l'interpréteur, l'affichage et les erreurs. Le code généré l'appelle par
//! la table de services décrite dans `fari-abi`.
//!
//! Compilée en statique (musl), elle forme le **socle** (`fari-socle`) dans
//! lequel `fari compiler` insère le code du programme : voir [`demarrage`].
//!
//! Les règles de calcul sont celles de l'interpréteur (`src/value.rs`,
//! `src/maths/nombre.rs`), reprises à l'identique pour les types qu'un
//! programme compilé peut manipuler ; les tests différentiels du compilateur
//! comparent les deux.

pub mod controle;
pub mod demarrage;
pub mod dicts;
pub mod entiers;
pub mod listes;
pub mod messages;
pub mod fonctionnelles;
pub mod numeriques;
pub mod objets;
pub mod operations;
pub mod predefinies;
pub mod services;
pub mod systeme;
pub mod textes;
pub mod valeur;
