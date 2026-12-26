pub mod ast;
pub mod attente;
pub mod error;
pub mod expr;
pub mod lexer;
pub mod listes_typees;
pub mod parser;
pub mod value;
pub mod interpreter;
pub mod bd;
pub mod builtins;
pub mod activitypub;
pub mod fenetres;
pub mod gui;
pub mod hasard;
pub mod ia;
pub mod jeu;
pub mod maths;
pub mod mise_a_jour;
pub mod paquet;
pub mod science;
pub mod musique;
pub mod interruption;
pub mod shell;
pub mod terminal;
pub mod tui;
pub mod typage;
pub mod compilateur;
pub mod web;

use interpreter::Interpreter;

pub fn run_source(source: &str, file: &str) -> Result<(), error::FariError> {
    run_source_avec(source, file, vec![file.to_string()])
}

/// Exécute un script ; `arguments` (le script puis ses arguments) sont `$0`,
/// `$1`… dans ses commandes `$ …`.
pub fn run_source_avec(source: &str, file: &str, arguments: Vec<String>) -> Result<(), error::FariError> {
    let ast = parser::parse(source).map_err(|e| e.with_file_si_absent(file))?;
    let mut interp = Interpreter::new();
    interp.shell.arguments = arguments;
    interp.fichier_script = Some(file.to_string());
    interp.exec_program(&ast).map_err(|e| e.with_file_si_absent(file))
}

/// Fait tourner uniquement le lexage + le parsing (sans exécution), pour le
/// fuzzing du parser : une entrée qui fait paniquer `parse_program` est un
/// vrai bug (erreur de syntaxe = `Err`, jamais une panique).
pub fn parse_only(source: &str) -> error::FariResult<Vec<ast::Stmt>> {
    parser::parse(source)
}
