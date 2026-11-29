pub mod ast;
pub mod error;
pub mod expr;
pub mod lexer;
pub mod parser;
pub mod value;
pub mod interpreter;
pub mod builtins;
pub mod activitypub;
pub mod gui;
pub mod ia;

use interpreter::Interpreter;

pub fn run_source(source: &str, _file: &str) -> Result<(), error::FariError> {
    let ast = parser::parse(source)?;
    let mut interp = Interpreter::new();
    interp.exec_program(&ast)
}

/// Fait tourner uniquement le lexage + le parsing (sans exécution), pour le
/// fuzzing du parser : une entrée qui fait paniquer `parse_program` est un
/// vrai bug (erreur de syntaxe = `Err`, jamais une panique).
pub fn parse_only(source: &str) -> error::FariResult<Vec<ast::Stmt>> {
    parser::parse(source)
}
