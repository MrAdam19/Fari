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
use parser::Parser;

pub fn run_source(source: &str, file: &str) -> Result<(), error::FariError> {
    let raw: Vec<String> = source.lines().map(|l| l.to_string()).collect();
    let lines = parser::preprocess_lines(&raw);
    let mut parser = Parser::new(&lines, file);
    let ast = parser.parse_program()?;
    let mut interp = Interpreter::new();
    interp.exec_program(&ast)
}

/// Fait tourner uniquement le lexage + le parsing (sans exécution), pour le
/// fuzzing du parser : une entrée qui fait paniquer `parse_program` est un
/// vrai bug (erreur de syntaxe = `Err`, jamais une panique).
pub fn parse_only(source: &str) -> error::FariResult<Vec<ast::Stmt>> {
    let raw: Vec<String> = source.lines().map(|l| l.to_string()).collect();
    let lines = parser::preprocess_lines(&raw);
    let mut parser = Parser::new(&lines, "<fuzz>");
    parser.parse_program()
}
