#![no_main]

use libfuzzer_sys::fuzz_target;

// Cible : le parser Fari ne doit jamais paniquer, quelle que soit l'entrée.
// Une erreur de syntaxe est un `Err` normal (FariError) ; toute panique ici
// est un vrai bug (cf. les bugs de bornes/slicing trouvés manuellement dans
// parser.rs cette session — ce fuzzer vise le même angle mort, mais en
// continu plutôt qu'à la relecture).
fuzz_target!(|data: &str| {
    let _ = fari::parse_only(data);
});
