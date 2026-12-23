use fari::builtins;
use fari::interpreter::Interpreter;
use fari::parser;

fn repl() {
    use rustyline::DefaultEditor;
    println!("✦ Fari {} — Serments de Strasbourg, 842", env!("CARGO_PKG_VERSION"));
    println!("  'sortir()' pour quitter, 'aide()' pour l'aide.\n");

    let mut rl = match DefaultEditor::new() {
        Ok(r) => r,
        Err(e) => { eprintln!("REPL: {}", e); return; }
    };

    let mut interp = Interpreter::new();
    let mut buf = String::new();
    let mut in_block = false;
    // Ctrl-C interrompt le code en cours au lieu de quitter le REPL.
    fari::interruption::installer();

    loop {
        let prompt = if in_block { "... " } else { ">>> " };
        let line = match rl.readline(prompt) {
            Ok(l) => l,
            Err(rustyline::error::ReadlineError::Interrupted) => break,
            Err(rustyline::error::ReadlineError::Eof) => break,
            Err(e) => { eprintln!("{}", e); break; }
        };

        let _ = rl.add_history_entry(&line);

        if !buf.is_empty() { buf.push('\n'); }
        buf.push_str(&line);

        // Après une erreur de syntaxe, on lit quand même le bloc jusqu'au bout :
        // ses lignes suivantes ne doivent pas s'exécuter une à une.
        in_block = parser::wants_more(&buf).unwrap_or_else(|| block_depth(&buf) > 0);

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
                        // Le message de réussite n'apparaît que si l'analyse
                        // ET l'exécution ont réussi.
                        let resultat = interp.analyser_entree(&src)
                            .and_then(|ast| interp.executer_entree(&ast));
                        match resultat {
                            Ok(_) => println!("'{}' chargé.", path),
                            Err(e) => eprintln!("{}", e.with_file_si_absent(path)),
                        }
                    }
                }
                continue;
            }

            match interp.analyser_entree(&source) {
                Err(e) => eprintln!("{}", e),
                Ok(ast) => {
                    if let Err(e) = interp.executer_entree(&ast) {
                        eprintln!("{}", e);
                    }
                }
            }
            fari::interruption::effacer();
            fari::tui::restaurer();
        }
    }
    // Même correctif que pour le mode script (voir commentaire dans `main`) :
    // ferme la session Fari-Navigator par du code normal avant que le REPL
    // ne retourne, pour éviter le crash au tear-down des thread-locals.
    let _ = builtins::navigator::fermer(vec![], 0);
    fari::jeu::fin();
    println!("Au revoir.");
}

/// Nombre de blocs ouverts, estimé ligne par ligne : ne sert que si la source ne
/// se laisse pas analyser.
fn block_depth(src: &str) -> i32 {
    src.lines().map(str::trim).fold(0, |depth, l| {
        if opens_block(l) { depth + 1 } else if is_block_end(l) { (depth - 1).max(0) } else { depth }
    })
}

fn strip_colon(l: &str) -> &str {
    l.strip_suffix(':').map_or(l, str::trim_end)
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
    // Programme autonome (`fari --empaqueter`) : il exécute son script avec
    // tous les arguments, sans lire d'option de fari.
    if let Some(paquet) = fari::paquet::embarque() {
        let (nom, source) = paquet.principal();
        std::process::exit(executer(source, nom, args));
    }
    let code = match args.get(1).map(String::as_str) {
        None => { repl(); 0 }
        Some("--version" | "-V") => {
            println!("fari {}", env!("CARGO_PKG_VERSION"));
            0
        }
        Some("--help" | "-h") => {
            println!("Fari — langage de script (syntaxe IXe siècle)");
            println!();
            println!("Usage:");
            println!("  fari                          Lance le REPL interactif");
            println!("  fari <fichier.fari> [args]    Exécute un script");
            println!("  fari --shell, -s              Shell interactif : commandes Linux et Fari mêlées");
            println!("  fari --shell -c \"commande\"    Exécute une ligne du shell");
            println!("  fari --shell <script> [args]  Exécute un script du shell (lignes aiguillées)");
            println!("  fari --terminal, -t           Terminal graphique (onglets ; « fari -t --help »)");
            println!("  fari --empaqueter <script>    Fait du script un programme autonome (« fari --empaqueter -h »)");
            println!("  fari compiler <script> -o <x> Compile le script en exécutable natif, sans interpréteur");
            println!("  fari --mettre-a-jour          Installe la dernière version publiée sur GitHub");
            println!("  fari --version, -V            Affiche la version");
            println!("  fari --help, -h               Affiche cette aide");
            0
        }
        Some("--shell" | "-s") => shell(&args[2..]),
        Some("--terminal" | "-t") => fari::terminal::lancer(&args[2..]),
        Some("--mettre-a-jour" | "--update") => fari::mise_a_jour::lancer(&args[2..]),
        Some("--empaqueter") => fari::paquet::empaqueter(&args[2..]),
        Some("compiler" | "--compiler") => fari::compilateur::lancer(&args[2..]),
        Some(option) if option.starts_with('-') && option.len() > 1 => {
            eprintln!("fari : option inconnue « {option} » (voir fari --help)");
            2
        }
        Some(path) => script(path, &args[2..]),
    };
    std::process::exit(code);
}

fn script(path: &str, arguments: &[String]) -> i32 {
    let source = match std::fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) => { eprintln!("✦ Sagrament rompu — impossible de lire '{}': {}", path, e); return 1; }
    };
    let mut argv = vec![path.to_string()];
    argv.extend_from_slice(arguments);
    executer(&source, path, argv)
}

/// Exécute un script (`nom` sert aux messages d'erreur ; `argv` est ce que
/// rend `arguments()`) et rend le code de sortie.
fn executer(source: &str, nom: &str, argv: Vec<String>) -> i32 {
    let resultat = fari::run_source_avec(source, nom, argv);
    fari::tui::restaurer();
    // Ferme explicitement la session Fari-Navigator (si ouverte) par
    // du code normal, AVANT que le processus ne se termine — sinon
    // sa fermeture n'arrive qu'au tear-down des thread-locals à la
    // sortie de `main()`, qui accède alors à une autre TLS déjà
    // détruite et fait paniquer/SIGABRT tout le processus (code de
    // sortie 134 au lieu de 0/1, même quand le script a réussi).
    let _ = builtins::navigator::fermer(vec![], 0);
    fari::jeu::fin();
    match resultat {
        Ok(()) => 0,
        // `fari script.fari | head` : sortie fermée, on s'arrête sans bruit.
        Err(e) if e.message == fari::interpreter::SORTIE_FERMEE => 141,
        // Ctrl-C (installé par tui_ouvrir) : code 130, comme un shell.
        Err(e) if fari::interruption::demandee() => { eprintln!("{}", e); 130 }
        Err(e) => { eprintln!("{}", e); 1 }
    }
}

fn shell(args: &[String]) -> i32 {
    use fari::shell::interactif;
    match args.first().map(String::as_str) {
        None => interactif::lancer(),
        Some("-c") => match args.get(1) {
            Some(texte) => {
                let mut argv = vec!["fari".to_string()];
                argv.extend_from_slice(&args[2..]);
                interactif::lancer_texte(texte, "-c", argv)
            }
            None => { eprintln!("fari --shell -c : commande attendue"); 2 }
        },
        Some(fichier) => match std::fs::read_to_string(fichier) {
            Ok(texte) => interactif::lancer_texte(&texte, fichier, args.to_vec()),
            Err(e) => { eprintln!("fari : {} : {}", fichier, e); 127 }
        },
    }
}
