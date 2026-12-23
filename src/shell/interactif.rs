//! Le shell interactif (`fari --shell`) et les scripts du shell (`source`,
//! `~/.farirc`, `fari --shell script`, `fari --shell -c "…"`).

use std::cell::RefCell;
use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use rustyline::config::{CompletionType, Config, EditMode};
use rustyline::error::ReadlineError;
use rustyline::history::FileHistory;
use rustyline::Editor;

use super::aiguillage::{self, Genre, Indices};
use super::completion::{Aide, Instantane};
use super::{execution, syntaxe};
use crate::ast::Stmt;
use crate::error::{FariError, FariResult};
use crate::interpreter::Interpreter;
use crate::value::Value;

/// Nombre de lignes gardées dans l'historique.
const HISTORIQUE_MAX: usize = 10_000;

/// Une unité tapée est-elle complète ? Sinon, quelle invite de suite afficher.
enum Suite {
    Complete(Genre),
    Fari,
    Commande,
}

#[allow(clippy::type_complexity)]
fn indices_interp(interp: &Interpreter) -> (impl Fn(&str) -> Option<bool> + '_, impl Fn(&str) -> bool + '_, impl Fn(&str) -> bool) {
    (
        move |n: &str| interp.env.get(n).map(|v| matches!(v, Value::Func(_))),
        move |n: &str| interp.shell.alias.contains_key(n),
        |n: &str| dans_path(n),
    )
}

/// Le programme existe-t-il (sans passer par le cache) ?
fn dans_path(nom: &str) -> bool {
    if nom.contains('/') { return execution::est_executable(Path::new(nom)); }
    std::env::var("PATH").unwrap_or_default().split(':').filter(|d| !d.is_empty())
        .any(|d| execution::est_executable(&Path::new(d).join(nom)))
}

fn genre(interp: &Interpreter, ligne: &str) -> Genre {
    let (fari, alias, programme) = indices_interp(interp);
    aiguillage::aiguiller(ligne, false, &Indices { fari: &fari, alias: &alias, programme: &programme })
}

/// Le texte accumulé est-il complet ?
fn suite(interp: &Interpreter, texte: &str) -> Suite {
    let premiere = texte.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    match genre(interp, premiere) {
        Genre::Commande => {
            let alias = &interp.shell.alias;
            match syntaxe::analyser_avec(texte, &|n| alias.get(n).cloned()) {
                Err(syntaxe::Erreur::Incomplete) => Suite::Commande,
                _ => Suite::Complete(Genre::Commande),
            }
        }
        Genre::Fari => {
            let source = preparer(interp, texte);
            // Après une erreur de syntaxe, on lit quand même le bloc jusqu'au
            // bout : ses lignes suivantes ne doivent pas s'exécuter une à une.
            let ouvert = crate::parser::wants_more(&source).unwrap_or_else(|| profondeur_approx(&source) > 0);
            if ouvert { Suite::Fari } else { Suite::Complete(Genre::Fari) }
        }
    }
}

fn preparer(interp: &Interpreter, texte: &str) -> String {
    let (fari, alias, programme) = indices_interp(interp);
    aiguillage::preparer_bloc(texte, &Indices { fari: &fari, alias: &alias, programme: &programme })
}

/// Blocs ouverts, estimés ligne par ligne (source illisible).
fn profondeur_approx(src: &str) -> i32 {
    src.lines().map(str::trim).fold(0, |p, l| {
        let ouvre = !l.contains(':') || l.ends_with(':');
        let tete = l.trim_end_matches(':');
        let ouvre = ouvre && ((tete.starts_with("si ") && !tete.starts_with("si damno")) || tete.starts_with("in quant ")
            || tete.starts_with("por cadhuna ") || tete.starts_with("de ") || tete.starts_with("savir ")
            || tete == "assaier" || tete.starts_with("archet ") || tete.starts_with("selon "));
        if ouvre { p + 1 } else if matches!(l, "ci fine" | "fin" | "ci fine." | "fin.") { (p - 1).max(0) } else { p }
    })
}

/// Exécute une unité complète. `afficher` : montrer la valeur d'une
/// expression seule (mode interactif).
fn executer_unite(interp: &mut Interpreter, texte: &str, g: Genre, ligne: usize, afficher: bool) -> FariResult<i32> {
    match g {
        Genre::Commande => super::executer(interp, texte, ligne),
        Genre::Fari => {
            let source = preparer(interp, texte);
            let decaler = |mut e: FariError| {
                if let Some(l) = e.line.as_mut() { *l += ligne.saturating_sub(1); }
                e
            };
            let prog = interp.analyser_entree(&source).map_err(decaler)?;
            match prog.as_slice() {
                [Stmt::Expr { expr, .. }] if afficher => {
                    interp.typage.confirmer();
                    let v = interp.eval_expr(expr).map_err(decaler)?;
                    if !matches!(v, Value::Null) {
                        let t = interp.display_value(&v);
                        let _ = writeln!(std::io::stdout(), "{t}");
                    }
                }
                _ => interp.executer_entree(&prog).map_err(decaler)?,
            }
            Ok(0)
        }
    }
}

/// Exécute un texte ligne à ligne comme s'il était tapé (aiguillage compris).
/// Une erreur est affichée et l'exécution continue ; Ctrl-C arrête tout.
pub fn executer_script(interp: &mut Interpreter, texte: &str, nom: &str) -> FariResult<i32> {
    let mut tampon = String::new();
    let mut debut = 1;
    let lignes: Vec<&str> = texte.lines().collect();
    let mut statut = 0;
    for (i, ligne) in lignes.iter().enumerate() {
        // `#!` en tête de fichier.
        if i == 0 && ligne.starts_with("#!") { continue; }
        if tampon.is_empty() {
            if ligne.trim().is_empty() { continue; }
            debut = i + 1;
        } else {
            tampon.push('\n');
        }
        tampon.push_str(ligne);
        let fin_fichier = i + 1 == lignes.len();
        let g = match suite(interp, &tampon) {
            Suite::Complete(g) => g,
            _ if !fin_fichier => continue,
            Suite::Commande => Genre::Commande,
            _ => Genre::Fari,
        };
        let unite = std::mem::take(&mut tampon);
        statut = match executer_unite(interp, &unite, g, debut, false) {
            Ok(s) => s,
            Err(e) if crate::interruption::demandee() => return Err(e),
            Err(e) => {
                eprintln!("{}", e.with_file(nom));
                1
            }
        };
        interp.shell.statut = statut;
    }
    Ok(statut)
}

// ─── Invite ──────────────────────────────────────────────────────────────────

/// Dossier courant, `~` pour le dossier personnel, abrégé s'il est long
/// (`…/a/b/c`).
fn dossier_court() -> String {
    let d = std::env::current_dir().map(|d| d.display().to_string()).unwrap_or_else(|_| "?".to_string());
    let d = match std::env::var("HOME") {
        Ok(h) if !h.is_empty() && (d == h || d.starts_with(&format!("{h}/"))) => format!("~{}", &d[h.len()..]),
        _ => d,
    };
    let parties: Vec<&str> = d.split('/').collect();
    if d.chars().count() > 40 && parties.len() > 4 {
        format!("…/{}", parties[parties.len() - 3..].join("/"))
    } else {
        d
    }
}

/// Branche git du dossier courant, lue dans `.git/HEAD` (sans lancer git).
fn branche_git() -> Option<String> {
    let mut d: PathBuf = std::env::current_dir().ok()?;
    loop {
        let git = d.join(".git");
        let dossier_git = if git.is_dir() {
            Some(git)
        } else if git.is_file() {
            // Sous-module ou arbre de travail : « gitdir: chemin ».
            let t = std::fs::read_to_string(&git).ok()?;
            let chemin = t.trim().strip_prefix("gitdir:")?.trim().to_string();
            Some(d.join(chemin))
        } else {
            None
        };
        if let Some(g) = dossier_git {
            let head = std::fs::read_to_string(g.join("HEAD")).ok()?;
            let head = head.trim();
            return Some(match head.strip_prefix("ref: refs/heads/") {
                Some(b) => b.to_string(),
                None => head.chars().take(7).collect(),
            });
        }
        if !d.pop() { return None; }
    }
}

fn invite(interp: &mut Interpreter, couleurs: bool) -> String {
    if let Some(f @ Value::Func(_)) = interp.env.get("invite") {
        match interp.call_value(f, Vec::new(), 0) {
            Ok(v) => return interp.display_value(&v),
            Err(e) => eprintln!("invite() : {e}"),
        }
        crate::interruption::effacer();
    }
    let (m, b, j, r, g, f) = if couleurs {
        ("\x1b[1;35m", "\x1b[1;34m", "\x1b[33m", "\x1b[1;31m", "\x1b[1;32m", "\x1b[0m")
    } else {
        ("", "", "", "", "", "")
    };
    let mut s = format!("{m}✦{f} {b}{}{f}", dossier_court());
    if let Some(br) = branche_git() { s.push_str(&format!(" {j}({br}){f}")); }
    let taches = interp.shell.taches.len();
    if taches > 0 { s.push_str(&format!(" {j}[{taches} tâche{}]{f}", if taches > 1 { "s" } else { "" })); }
    let statut = interp.shell.statut;
    if statut != 0 {
        s.push_str(&format!(" {r}✗ {statut}{f} {r}›{f} "));
    } else {
        s.push_str(&format!(" {g}›{f} "));
    }
    s
}

fn fichier_historique() -> Option<PathBuf> {
    std::env::var_os("FARI_HISTORIQUE").map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join(".fari_historique")))
}

fn mettre_a_jour(instantane: &Rc<RefCell<Instantane>>, interp: &Interpreter) {
    let mut i = instantane.borrow_mut();
    i.fari = interp.env.all_vars().into_iter().map(|(k, v)| (k, matches!(v, Value::Func(_)))).collect();
    i.alias = interp.shell.alias.keys().cloned().collect();
}

/// Commandes du mode interactif (`:vars`…), comme dans le REPL.
fn commande_speciale(interp: &mut Interpreter, ligne: &str) -> bool {
    match ligne.trim() {
        ":vars" | ":variables" => {
            let vars = interp.env.all_vars();
            if vars.is_empty() { println!("(aucune variable)"); }
            for (k, v) in &vars {
                let t = interp.display_value(v);
                println!("  {k} = {t}");
            }
            true
        }
        ":archets" => {
            let classes: Vec<String> = interp.env.classes.keys().cloned().collect();
            if classes.is_empty() { println!("(aucun archet)"); }
            for c in classes { println!("  archet {c}"); }
            true
        }
        ":vider" | ":clear" => {
            let shell = std::mem::take(&mut interp.shell);
            *interp = Interpreter::new();
            interp.shell = shell;
            println!("(variables Fari effacées)");
            true
        }
        _ => false,
    }
}

/// Lance le shell interactif ; renvoie le code de sortie.
pub fn lancer() -> i32 {
    let mut interp = Interpreter::new();
    let terminal = std::io::stdin().is_terminal();
    interp.shell.interactif = terminal;
    interp.shell.arguments = vec!["fari".to_string()];
    if terminal {
        interp.shell.controle = super::activer_controle();
    }
    crate::interruption::installer();
    let niveau = std::env::var("SHLVL").ok().and_then(|v| v.parse::<i64>().ok()).unwrap_or(0) + 1;
    std::env::set_var("SHLVL", niveau.to_string());
    std::env::set_var("FARI_SHELL", "1");

    if !terminal {
        // Entrée redirigée : un script lu sur l'entrée standard.
        let mut texte = String::new();
        let _ = std::io::Read::read_to_string(&mut std::io::stdin(), &mut texte);
        let code = match executer_script(&mut interp, &texte, "<entrée>") {
            Ok(s) => s,
            Err(e) => { eprintln!("{e}"); 130 }
        };
        super::quitter(&mut interp, code);
    }

    if let Some(maison) = std::env::var_os("HOME") {
        let rc = Path::new(&maison).join(".farirc");
        if let Ok(texte) = std::fs::read_to_string(&rc) {
            if let Err(e) = executer_script(&mut interp, &texte, &rc.display().to_string()) {
                eprintln!("{e}");
            }
            crate::interruption::effacer();
        }
    }

    let couleurs = std::env::var("TERM").map_or(true, |t| t != "dumb") && std::env::var_os("NO_COLOR").is_none();
    let instantane = Rc::new(RefCell::new(Instantane::default()));
    let config = Config::builder()
        .history_ignore_dups(true).unwrap_or_else(|_| Config::builder())
        .history_ignore_space(true)
        .max_history_size(HISTORIQUE_MAX).unwrap_or_else(|_| Config::builder())
        .completion_type(CompletionType::List)
        .edit_mode(EditMode::Emacs)
        .auto_add_history(false)
        .build();
    let mut rl: Editor<Aide, FileHistory> = match Editor::with_config(config) {
        Ok(r) => r,
        Err(e) => { eprintln!("shell : {e}"); return 1; }
    };
    rl.set_helper(Some(Aide::nouveau(instantane.clone(), couleurs)));
    let historique = fichier_historique();
    if let Some(h) = &historique {
        let _ = rl.load_history(h);
        interp.shell.historique = rl.history().iter().cloned().collect();
    }

    println!("✦ Shell Fari {} — commandes Linux et Fari mêlées. « aide » pour l'aide, Ctrl-D pour quitter.",
        env!("CARGO_PKG_VERSION"));

    let titre = std::io::stdout().is_terminal() && couleurs;
    let mut tampon = String::new();
    loop {
        for annonce in execution::surveiller(&mut interp.shell) { eprintln!("{annonce}"); }
        mettre_a_jour(&instantane, &interp);
        let prompt = if tampon.is_empty() {
            if titre { print!("\x1b]0;fari : {}\x07", dossier_court()); }
            invite(&mut interp, couleurs)
        } else {
            match suite(&interp, &tampon) {
                Suite::Commande => "> ".to_string(),
                _ => "… ".to_string(),
            }
        };
        let _ = std::io::stdout().flush();
        let ligne = match rl.readline(&prompt) {
            Ok(l) => l,
            Err(ReadlineError::Interrupted) => {
                // Ctrl-C : abandonne la ligne (et le bloc) en cours.
                tampon.clear();
                interp.shell.statut = 130;
                continue;
            }
            Err(ReadlineError::Eof) => {
                if !tampon.is_empty() { tampon.clear(); println!(); continue; }
                if interp.shell.taches.iter().any(|t| t.stoppee) && !interp.shell.sortie_avertie {
                    interp.shell.sortie_avertie = true;
                    eprintln!("Des tâches sont stoppées (« jobs » pour les voir). Refaire Ctrl-D pour quitter quand même.");
                    continue;
                }
                println!("exit");
                break;
            }
            Err(e) => { eprintln!("shell : {e}"); break; }
        };
        interp.shell.sortie_avertie = false;
        if tampon.is_empty() && commande_speciale(&mut interp, &ligne) {
            let _ = rl.add_history_entry(ligne.as_str());
            continue;
        }
        if !tampon.is_empty() { tampon.push('\n'); }
        tampon.push_str(&ligne);
        let g = match suite(&interp, &tampon) {
            Suite::Complete(g) => g,
            _ => continue,
        };
        let unite = std::mem::take(&mut tampon);
        if unite.trim().is_empty() { continue; }

        if !unite.starts_with(' ') {
            let _ = rl.add_history_entry(unite.as_str());
            interp.shell.historique.push(unite.clone());
            if let Some(h) = &historique { let _ = rl.append_history(h); }
        }
        let statut = match executer_unite(&mut interp, &unite, g, 1, true) {
            Ok(s) => s,
            Err(_) if crate::interruption::demandee() => {
                eprintln!("\n✦ Interrompu.");
                130
            }
            Err(e) => {
                eprintln!("{e}");
                1
            }
        };
        crate::interruption::effacer();
        crate::tui::restaurer();
        interp.shell.statut = statut;
        if std::mem::take(&mut interp.shell.historique_efface) {
            let _ = rl.clear_history();
            if let Some(h) = &historique { let _ = rl.save_history(h); }
        }
    }
    let statut = interp.shell.statut;
    super::quitter(&mut interp, statut)
}

/// `fari --shell -c "texte"` ou `fari --shell script [args]`.
pub fn lancer_texte(texte: &str, nom: &str, arguments: Vec<String>) -> i32 {
    let mut interp = Interpreter::new();
    interp.shell.arguments = arguments;
    match executer_script(&mut interp, texte, nom) {
        Ok(s) => super::quitter(&mut interp, s),
        Err(e) => {
            eprintln!("{e}");
            super::quitter(&mut interp, 130)
        }
    }
}
