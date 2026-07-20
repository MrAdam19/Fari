mod ast;
mod error;
mod parser;
mod value;
mod interpreter;
mod builtins;
mod activitypub;
mod gui;
mod ia;

use interpreter::Interpreter;
use parser::Parser;

fn run_source(source: &str, file: &str) -> Result<(), error::FariError> {
    let raw: Vec<String> = source.lines().map(|l| l.to_string()).collect();
    let lines = parser::preprocess_lines(&raw);
    let mut parser = Parser::new(&lines, file);
    let ast = parser.parse_program()?;
    let mut interp = Interpreter::new();
    interp.exec_program(&ast)
}

fn repl() {
    use rustyline::DefaultEditor;
    println!("✦ Fari 2.7 — Serments de Strasbourg, 842");
    println!("  'sortir()' pour quitter, 'aide()' pour l'aide.\n");

    let mut rl = match DefaultEditor::new() {
        Ok(r) => r,
        Err(e) => { eprintln!("REPL: {}", e); return; }
    };

    let mut interp = Interpreter::new();
    let mut buf = String::new();
    let mut in_block = false;
    let mut depth: i32 = 0;

    loop {
        let prompt = if in_block { "... " } else { ">>> " };
        let line = match rl.readline(prompt) {
            Ok(l) => l,
            Err(rustyline::error::ReadlineError::Interrupted) => break,
            Err(rustyline::error::ReadlineError::Eof) => break,
            Err(e) => { eprintln!("{}", e); break; }
        };

        let _ = rl.add_history_entry(&line);
        let trimmed = line.trim();

        // Track block depth
        if opens_block(trimmed) { depth += 1; in_block = true; }
        if is_block_end(trimmed) { depth -= 1; if depth <= 0 { depth = 0; in_block = false; } }

        if !buf.is_empty() { buf.push('\n'); }
        buf.push_str(&line);

        if !in_block && !buf.trim().is_empty() {
            let source = buf.trim().to_string();
            buf.clear();

            // REPL special commands
            if source == "aide()" { print_help(); continue; }
            if source == ":aide" || source == ":help" { print_help(); continue; }
            if source == ":vars" || source == ":variables" {
                let vars = interp.env.all_vars();
                if vars.is_empty() { println!("(aucune variable)"); }
                else { for (k, v) in &vars { println!("  {} = {}", k, v.to_display()); } }
                continue;
            }
            if source == ":clear" || source == ":vider" {
                interp = Interpreter::new();
                println!("(environnement réinitialisé)");
                continue;
            }
            if source == ":archets" {
                let classes: Vec<String> = interp.env.classes.keys().cloned().collect();
                if classes.is_empty() { println!("(aucun archet)"); }
                else { for c in &classes { println!("  archet {}", c); } }
                continue;
            }
            if source.starts_with(":charger ") || source.starts_with(":load ") {
                let path = source.split_once(' ').map(|x| x.1).unwrap_or("").trim();
                match std::fs::read_to_string(path) {
                    Err(_) => eprintln!("Impossible de lire '{}'", path),
                    Ok(src) => {
                        let raw: Vec<String> = src.lines().map(|l| l.to_string()).collect();
                        let ls = parser::preprocess_lines(&raw);
                        let mut p = Parser::new(&ls, path);
                        match p.parse_program() {
                            Err(e) => eprintln!("{}", e),
                            Ok(ast) => { if let Err(e) = interp.exec_program(&ast) { eprintln!("{}", e); } }
                        }
                        println!("'{}' chargé.", path);
                    }
                }
                continue;
            }

            let raw: Vec<String> = source.lines().map(|l| l.to_string()).collect();
            let lines = parser::preprocess_lines(&raw);
            let mut p = Parser::new(&lines, "<repl>");
            match p.parse_program() {
                Err(e) => eprintln!("{}", e),
                Ok(ast) => {
                    if let Err(e) = interp.exec_program(&ast) {
                        eprintln!("{}", e);
                    }
                }
            }
        }
    }
    // Même correctif que pour le mode script (voir commentaire dans `main`) :
    // ferme la session Fari-Navigator par du code normal avant que le REPL
    // ne retourne, pour éviter le crash au tear-down des thread-locals.
    let _ = builtins::navigator::fermer(vec![], 0);
    println!("Au revoir.");
}

fn strip_colon(l: &str) -> &str {
    if l.ends_with(':') { l[..l.len()-1].trim_end() } else { l }
}

fn opens_block(l: &str) -> bool {
    if l.contains(':') && !l.ends_with(':') { return false; }
    let l = strip_colon(l);
    (l.starts_with("si ") && !l.starts_with("si damno")) || l.starts_with("in quant ")
    || l.starts_with("por cadhuna ") || l.starts_with("de ") || l.starts_with("savir ")
    || l == "assaier" || l.starts_with("archet ") || l.starts_with("selon ")
}

fn is_block_end(l: &str) -> bool {
    matches!(l, "ci fine" | "fin" | "ci fine." | "fin.")
}

fn print_help() {
    println!("╔══════════════════════════════════════════════════╗");
    println!("║           Fari — Aide rapide                     ║");
    println!("╠══════════════════════════════════════════════════╣");
    println!("║ Déclaration  : quet x <- 42                      ║");
    println!("║ Affichage    : dist \"Bonjour {{nom}}\"           ║");
    println!("║ Condition    : si x > 0 ... altresi ... ci fine  ║");
    println!("║ Boucle       : in quant x < 10 ... ci fine       ║");
    println!("║ Pour chaque  : por cadhuna v in liste ... ci fine ║");
    println!("║ Plage        : de i <- 1 jusques a 10 ... ci fine ║");
    println!("║ Fonction     : savir nom(a, b) ... ci fine        ║");
    println!("║ Classe       : archet Nom ... savir creer(soi)    ║");
    println!("║ Instance     : x <- nouveau Nom(args)            ║");
    println!("║ Retour       : returnar valeur                   ║");
    println!("║ Interrompre  : cessar  |  Continuer : avant      ║");
    println!("║ Essayer      : assaier ... si damno e ... ci fine ║");
    println!("╚══════════════════════════════════════════════════╝");
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.len() {
        1 => repl(),
        2 if args[1] == "--version" || args[1] == "-V" => {
            println!("fari {}", env!("CARGO_PKG_VERSION"));
        }
        2 if args[1] == "--help" || args[1] == "-h" => {
            println!("Fari — langage de script (syntaxe IXe siècle)");
            println!();
            println!("Usage:");
            println!("  fari                 Lance le REPL interactif");
            println!("  fari <fichier.fari>  Exécute un script");
            println!("  fari --version, -V   Affiche la version");
            println!("  fari --help, -h      Affiche cette aide");
        }
        2 => {
            let path = &args[1];
            let source = match std::fs::read_to_string(path) {
                Ok(s) => s,
                Err(e) => { eprintln!("✦ Sagrament rompu — impossible de lire '{}': {}", path, e); std::process::exit(1); }
            };
            let resultat = run_source(&source, path);
            // Ferme explicitement la session Fari-Navigator (si ouverte) par
            // du code normal, AVANT que le processus ne se termine — sinon
            // sa fermeture n'arrive qu'au tear-down des thread-locals à la
            // sortie de `main()`, qui accède alors à une autre TLS déjà
            // détruite et fait paniquer/SIGABRT tout le processus (code de
            // sortie 134 au lieu de 0/1, même quand le script a réussi).
            let _ = builtins::navigator::fermer(vec![], 0);
            if let Err(e) = resultat {
                eprintln!("{}", e);
                std::process::exit(1);
            }
        }
        _ => {
            eprintln!("Usage: fari [fichier.fari]");
            std::process::exit(1);
        }
    }
}
