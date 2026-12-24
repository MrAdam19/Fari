//! Commandes internes du shell Fari.

use std::io::Write;

use super::execution::{self, attendre_premier_plan};
use crate::error::FariResult;
use crate::interpreter::Interpreter;
use crate::value::Value;

/// Sorties d'une commande interne (détournées par les redirections).
pub struct Es<'a> {
    pub sortie: &'a mut dyn Write,
    pub erreur: &'a mut dyn Write,
}

pub type Interne = fn(&mut Interpreter, &[String], &mut Es) -> FariResult<i32>;

/// Noms des commandes internes (complétion, coloration, suggestions).
pub const NOMS: &[&str] = &[
    "cd", "pwd", "echo", "exit", "sortir", "quitter", "export", "unset", "alias", "unalias",
    "history", "historique", "jobs", "taches", "fg", "bg", "kill", "wait", "type", "source", ".",
    "true", "false", ":", "aide", "help",
];

pub fn trouver(nom: &str) -> Option<Interne> {
    Some(match nom {
        "cd" => cd,
        "pwd" => pwd,
        "echo" => echo,
        "exit" | "sortir" | "quitter" => exit,
        "export" => export,
        "unset" => unset,
        "alias" => alias,
        "unalias" => unalias,
        "history" | "historique" => history,
        "jobs" | "taches" => jobs,
        "fg" => fg,
        "bg" => bg,
        "kill" => kill,
        "wait" => wait,
        "type" => type_,
        "source" | "." => source,
        "true" | ":" => |_, _, _| Ok(0),
        "false" => |_, _, _| Ok(1),
        "aide" | "help" => aide,
        _ => return None,
    })
}

macro_rules! dire {
    ($es:expr, $($t:tt)*) => {{ let _ = writeln!($es.sortie, $($t)*); }};
}
macro_rules! plainte {
    ($es:expr, $($t:tt)*) => {{ let _ = writeln!($es.erreur, $($t)*); }};
}

fn cd(interp: &mut Interpreter, args: &[String], es: &mut Es) -> FariResult<i32> {
    let ancien = std::env::current_dir().ok();
    let (cible, afficher) = match args.get(1).map(String::as_str) {
        None => match std::env::var("HOME") {
            Ok(h) => (h, false),
            Err(_) => { plainte!(es, "cd : HOME n'est pas défini"); return Ok(1); }
        },
        Some("-") => match interp.shell.ancien_dossier.clone().or_else(|| std::env::var("OLDPWD").ok()) {
            Some(d) => (d, true),
            None => { plainte!(es, "cd : pas de dossier précédent"); return Ok(1); }
        },
        Some(d) => (d.to_string(), false),
    };
    if args.len() > 2 {
        plainte!(es, "cd : trop d'arguments");
        return Ok(1);
    }
    if let Err(e) = std::env::set_current_dir(&cible) {
        plainte!(es, "cd : {} : {}", cible, execution::texte_erreur(&e));
        return Ok(1);
    }
    if let Some(a) = ancien {
        let a = a.display().to_string();
        std::env::set_var("OLDPWD", &a);
        interp.shell.ancien_dossier = Some(a);
    }
    if let Ok(nouveau) = std::env::current_dir() {
        std::env::set_var("PWD", &nouveau);
        if afficher { dire!(es, "{}", nouveau.display()); }
    }
    Ok(0)
}

fn pwd(_: &mut Interpreter, _: &[String], es: &mut Es) -> FariResult<i32> {
    match std::env::current_dir() {
        Ok(d) => { dire!(es, "{}", d.display()); Ok(0) }
        Err(e) => { plainte!(es, "pwd : {}", execution::texte_erreur(&e)); Ok(1) }
    }
}

fn echo(_: &mut Interpreter, args: &[String], es: &mut Es) -> FariResult<i32> {
    let mut retour = true;
    let mut echappements = false;
    let mut i = 1;
    while let Some(a) = args.get(i) {
        let options = a.len() > 1 && a.starts_with('-') && a[1..].chars().all(|c| matches!(c, 'n' | 'e' | 'E'));
        if !options { break; }
        for c in a[1..].chars() {
            match c { 'n' => retour = false, 'e' => echappements = true, _ => echappements = false }
        }
        i += 1;
    }
    let mut texte = args[i..].join(" ");
    if echappements {
        let (t, arret) = interpreter_echappements(&texte);
        texte = t;
        if arret { retour = false; }
    }
    let _ = write!(es.sortie, "{}{}", texte, if retour { "\n" } else { "" });
    Ok(0)
}

/// Échappements de `echo -e` ; vrai si `\c` demande d'arrêter là.
fn interpreter_echappements(s: &str) -> (String, bool) {
    let mut out = String::new();
    let mut cs = s.chars().peekable();
    while let Some(c) = cs.next() {
        if c != '\\' { out.push(c); continue; }
        match cs.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some('a') => out.push('\x07'),
            Some('b') => out.push('\x08'),
            Some('e') | Some('E') => out.push('\x1b'),
            Some('f') => out.push('\x0c'),
            Some('v') => out.push('\x0b'),
            Some('\\') => out.push('\\'),
            Some('c') => return (out, true),
            Some('0') => {
                let mut v = 0u32;
                for _ in 0..3 {
                    match cs.peek().and_then(|c| c.to_digit(8)) {
                        Some(d) => { v = v * 8 + d; cs.next(); }
                        None => break,
                    }
                }
                out.extend(char::from_u32(v));
            }
            Some('x') => {
                let mut v = 0u32;
                let mut n = 0;
                while n < 2 {
                    match cs.peek().and_then(|c| c.to_digit(16)) {
                        Some(d) => { v = v * 16 + d; cs.next(); n += 1; }
                        None => break,
                    }
                }
                if n == 0 { out.push_str("\\x"); } else { out.extend(char::from_u32(v)); }
            }
            Some(o) => { out.push('\\'); out.push(o); }
            None => out.push('\\'),
        }
    }
    (out, false)
}

fn exit(interp: &mut Interpreter, args: &[String], es: &mut Es) -> FariResult<i32> {
    let code = match args.get(1) {
        None => interp.shell.statut,
        Some(a) => match a.parse::<i64>() {
            Ok(n) => (n & 0xff) as i32,
            Err(_) => { plainte!(es, "exit : {} : nombre attendu", a); 2 }
        },
    };
    if interp.shell.interactif && interp.shell.taches.iter().any(|t| t.stoppee) && !interp.shell.sortie_avertie {
        interp.shell.sortie_avertie = true;
        plainte!(es, "Des tâches sont stoppées (« jobs » pour les voir). Refaire « exit » pour quitter quand même.");
        return Ok(1);
    }
    let _ = es.sortie.flush();
    super::quitter(interp, code)
}

fn export(interp: &mut Interpreter, args: &[String], es: &mut Es) -> FariResult<i32> {
    if args.len() == 1 || args[1..].iter().all(|a| a == "-p") {
        // Nom ou valeur qui n'est pas en UTF-8 : affiché avec « � ».
        let mut vars: Vec<(String, String)> = std::env::vars_os()
            .map(|(k, v)| (k.to_string_lossy().into_owned(), v.to_string_lossy().into_owned()))
            .collect();
        vars.sort();
        for (k, v) in vars {
            dire!(es, "export {}={}", k, citer(&v));
        }
        return Ok(0);
    }
    let mut statut = 0;
    for a in args[1..].iter().filter(|a| *a != "-p") {
        let (nom, valeur) = match a.split_once('=') {
            Some((n, v)) => (n, Some(v.to_string())),
            // `export x` : exporte la variable Fari `x`, si elle existe.
            None => (a.as_str(), interp.env.get(a).map(|v| match v {
                Value::Str(s) => s,
                v => interp.display_value(&v),
            })),
        };
        if !super::syntaxe::est_nom(nom) || !nom.is_ascii() {
            plainte!(es, "export : « {} » : nom invalide", nom);
            statut = 1;
            continue;
        }
        if let Some(v) = valeur { std::env::set_var(nom, v); }
    }
    Ok(statut)
}

fn unset(_: &mut Interpreter, args: &[String], _: &mut Es) -> FariResult<i32> {
    for a in &args[1..] {
        if !a.is_empty() && !a.contains(['=', '\0']) { std::env::remove_var(a); }
    }
    Ok(0)
}

fn alias(interp: &mut Interpreter, args: &[String], es: &mut Es) -> FariResult<i32> {
    if args.len() == 1 {
        for (k, v) in &interp.shell.alias { dire!(es, "alias {}={}", k, citer(v)); }
        return Ok(0);
    }
    let mut statut = 0;
    for a in &args[1..] {
        match a.split_once('=') {
            Some((nom, valeur)) if !nom.is_empty() && !nom.contains(['/', '$', '`', '"', '\'', ' ']) => {
                interp.shell.alias.insert(nom.to_string(), valeur.to_string());
            }
            Some((nom, _)) => { plainte!(es, "alias : « {} » : nom invalide", nom); statut = 1; }
            None => match interp.shell.alias.get(a.as_str()) {
                Some(v) => dire!(es, "alias {}={}", a, citer(v)),
                None => { plainte!(es, "alias : {} : introuvable", a); statut = 1; }
            },
        }
    }
    Ok(statut)
}

fn unalias(interp: &mut Interpreter, args: &[String], es: &mut Es) -> FariResult<i32> {
    let mut statut = 0;
    for a in &args[1..] {
        if a == "-a" {
            interp.shell.alias.clear();
        } else if interp.shell.alias.shift_remove(a.as_str()).is_none() {
            plainte!(es, "unalias : {} : introuvable", a);
            statut = 1;
        }
    }
    Ok(statut)
}

fn history(interp: &mut Interpreter, args: &[String], es: &mut Es) -> FariResult<i32> {
    if args.get(1).is_some_and(|a| a == "-c") {
        interp.shell.historique.clear();
        interp.shell.historique_efface = true;
        return Ok(0);
    }
    let h = &interp.shell.historique;
    let combien = args.get(1).and_then(|a| a.parse::<usize>().ok()).unwrap_or(h.len());
    let depart = h.len().saturating_sub(combien);
    for (i, ligne) in h.iter().enumerate().skip(depart) {
        dire!(es, "{:5}  {}", i + 1, ligne.replace('\n', "\n       "));
    }
    Ok(0)
}

/// Tâche désignée par `%n`, `%+`, `%-`, `%texte` ou un pid ; la plus récente
/// sans argument.
fn designer(interp: &Interpreter, arg: Option<&String>) -> Result<usize, String> {
    let taches = &interp.shell.taches;
    if taches.is_empty() { return Err("pas de tâche en cours".to_string()); }
    let Some(a) = arg else { return Ok(taches.len() - 1) };
    let spec = a.strip_prefix('%').unwrap_or(a);
    let trouve = match spec {
        "" | "+" | "%" => Some(taches.len() - 1),
        "-" => taches.len().checked_sub(2),
        s if a.starts_with('%') => match s.parse::<usize>() {
            Ok(n) => taches.iter().position(|t| t.numero == n),
            Err(_) => taches.iter().position(|t| t.texte.starts_with(s)),
        },
        s => s.parse::<i32>().ok().and_then(|pid| taches.iter().position(|t| t.processus.iter().any(|p| p.pid == pid))),
    };
    trouve.ok_or_else(|| format!("{a} : tâche introuvable"))
}

fn jobs(interp: &mut Interpreter, args: &[String], es: &mut Es) -> FariResult<i32> {
    for m in execution::surveiller(&mut interp.shell) { dire!(es, "{}", m); }
    let pids = args.iter().any(|a| a == "-l" || a == "-p");
    let n = interp.shell.taches.len();
    for (i, t) in interp.shell.taches.iter().enumerate() {
        let marque = if i + 1 == n { '+' } else if i + 2 == n { '-' } else { ' ' };
        let etat = if t.stoppee { "Stoppé" } else { "En cours" };
        if pids {
            let liste: Vec<String> = t.processus.iter().map(|p| p.pid.to_string()).collect();
            dire!(es, "[{}]{} {} {:<22}  {}", t.numero, marque, liste.join(","), etat, t.texte);
        } else {
            dire!(es, "[{}]{}  {:<22}  {}", t.numero, marque, etat, t.texte);
        }
    }
    Ok(0)
}

fn reprendre(interp: &mut Interpreter, args: &[String], es: &mut Es, premier_plan: bool) -> FariResult<i32> {
    let nom = &args[0];
    if interp.shell.controle.is_none() {
        plainte!(es, "{} : pas de contrôle des tâches (shell non interactif)", nom);
        return Ok(1);
    }
    let i = match designer(interp, args.get(1)) {
        Ok(i) => i,
        Err(m) => { plainte!(es, "{} : {}", nom, m); return Ok(1); }
    };
    let mut tache = interp.shell.taches.remove(i);
    tache.stoppee = false;
    for p in &mut tache.processus { p.stoppe = false; }
    if premier_plan {
        dire!(es, "{}", tache.texte);
        let _ = es.sortie.flush();
        unsafe { libc::kill(-tache.pgid, libc::SIGCONT); }
        Ok(attendre_premier_plan(interp, tache))
    } else {
        dire!(es, "[{}]+ {} &", tache.numero, tache.texte);
        unsafe { libc::kill(-tache.pgid, libc::SIGCONT); }
        interp.shell.taches.insert(i, tache);
        Ok(0)
    }
}

fn fg(interp: &mut Interpreter, args: &[String], es: &mut Es) -> FariResult<i32> {
    reprendre(interp, args, es, true)
}

fn bg(interp: &mut Interpreter, args: &[String], es: &mut Es) -> FariResult<i32> {
    reprendre(interp, args, es, false)
}

const SIGNAUX: &[(&str, i32)] = &[
    ("HUP", libc::SIGHUP), ("INT", libc::SIGINT), ("QUIT", libc::SIGQUIT), ("KILL", libc::SIGKILL),
    ("TERM", libc::SIGTERM), ("STOP", libc::SIGSTOP), ("CONT", libc::SIGCONT), ("TSTP", libc::SIGTSTP),
    ("USR1", libc::SIGUSR1), ("USR2", libc::SIGUSR2), ("ALRM", libc::SIGALRM), ("PIPE", libc::SIGPIPE),
    ("CHLD", libc::SIGCHLD), ("WINCH", libc::SIGWINCH), ("ABRT", libc::SIGABRT), ("SEGV", libc::SIGSEGV),
];

fn signal_nomme(s: &str) -> Option<i32> {
    if let Ok(n) = s.parse::<i32>() { return (0..65).contains(&n).then_some(n); }
    let s = s.to_ascii_uppercase();
    let s = s.strip_prefix("SIG").unwrap_or(&s);
    SIGNAUX.iter().find(|(n, _)| *n == s).map(|(_, v)| *v)
}

fn kill(interp: &mut Interpreter, args: &[String], es: &mut Es) -> FariResult<i32> {
    let mut sig = libc::SIGTERM;
    let mut i = 1;
    match args.get(1).map(String::as_str) {
        Some("-l") => {
            let noms: Vec<String> = SIGNAUX.iter().map(|(n, v)| format!("{v}) SIG{n}")).collect();
            dire!(es, "{}", noms.join("  "));
            return Ok(0);
        }
        Some("-s") => {
            match args.get(2).and_then(|s| signal_nomme(s)) {
                Some(s) => sig = s,
                None => { plainte!(es, "kill : signal invalide"); return Ok(1); }
            }
            i = 3;
        }
        Some(a) if a.starts_with('-') && a.len() > 1 => {
            match signal_nomme(&a[1..]) {
                Some(s) => sig = s,
                None => { plainte!(es, "kill : {} : signal invalide", &a[1..]); return Ok(1); }
            }
            i = 2;
        }
        _ => {}
    }
    if args.len() <= i {
        plainte!(es, "Usage : kill [-SIGNAL | -s SIGNAL] pid | %tâche …");
        return Ok(2);
    }
    let mut statut = 0;
    for a in &args[i..] {
        let cible = if a.starts_with('%') {
            match designer(interp, Some(a)) {
                Ok(t) => -interp.shell.taches[t].pgid,
                Err(m) => { plainte!(es, "kill : {}", m); statut = 1; continue; }
            }
        } else {
            match a.parse::<i32>() {
                Ok(p) => p,
                Err(_) => { plainte!(es, "kill : {} : pid ou %tâche attendu", a); statut = 1; continue; }
            }
        };
        if unsafe { libc::kill(cible, sig) } != 0 {
            plainte!(es, "kill : {} : {}", a, execution::texte_erreur(&std::io::Error::last_os_error()));
            statut = 1;
        } else if a.starts_with('%') && sig != libc::SIGCONT && sig != libc::SIGSTOP {
            // Une tâche stoppée ne réagit qu'une fois relancée.
            unsafe { libc::kill(cible, libc::SIGCONT); }
        }
    }
    Ok(statut)
}

fn wait(interp: &mut Interpreter, args: &[String], es: &mut Es) -> FariResult<i32> {
    let mut statut = 0;
    if args.len() == 1 {
        while !interp.shell.taches.is_empty() {
            crate::interruption::verifier()?;
            let mut t = interp.shell.taches.remove(0);
            statut = execution::attendre_tache(&mut t);
        }
        return Ok(statut);
    }
    for a in &args[1..] {
        match designer(interp, Some(a)) {
            Ok(i) => {
                let mut t = interp.shell.taches.remove(i);
                statut = execution::attendre_tache(&mut t);
            }
            Err(m) => { plainte!(es, "wait : {}", m); statut = 127; }
        }
    }
    Ok(statut)
}

fn type_(interp: &mut Interpreter, args: &[String], es: &mut Es) -> FariResult<i32> {
    let mut statut = 0;
    for nom in &args[1..] {
        if let Some(v) = interp.shell.alias.get(nom.as_str()) {
            dire!(es, "{} est un alias de {}", nom, citer(v));
        } else if let Some(Value::Func(_)) = interp.env.get(nom) {
            dire!(es, "{} est une fonction Fari", nom);
        } else if trouver(nom).is_some() {
            dire!(es, "{} est une commande interne du shell", nom);
        } else if super::aiguillage::MOTS_CLES.contains(&nom.as_str()) {
            dire!(es, "{} est un mot-clé Fari", nom);
        } else if let Some(p) = execution::chercher_programme(&mut interp.shell, nom) {
            dire!(es, "{} est {}", nom, p.display());
        } else if interp.env.get(nom).is_some() {
            dire!(es, "{} est une variable Fari", nom);
        } else if crate::builtins::noms().contains(&nom.as_str()) {
            dire!(es, "{} est une fonction prédéfinie de Fari (à appeler : {}(…))", nom, nom);
        } else {
            plainte!(es, "type : {} : introuvable", nom);
            statut = 1;
        }
    }
    Ok(statut)
}

fn source(interp: &mut Interpreter, args: &[String], es: &mut Es) -> FariResult<i32> {
    let Some(chemin) = args.get(1) else {
        plainte!(es, "{} : nom de fichier attendu", args[0]);
        return Ok(2);
    };
    let texte = match std::fs::read_to_string(chemin) {
        Ok(t) => t,
        Err(e) => { plainte!(es, "{} : {} : {}", args[0], chemin, execution::texte_erreur(&e)); return Ok(1); }
    };
    let anciens = std::mem::replace(&mut interp.shell.arguments, args[1..].to_vec());
    let r = super::interactif::executer_script(interp, &texte, chemin);
    interp.shell.arguments = anciens;
    r
}

fn aide(_: &mut Interpreter, _: &[String], es: &mut Es) -> FariResult<i32> {
    let _ = write!(es.sortie, "{}", super::AIDE);
    Ok(0)
}

/// Met une valeur entre apostrophes si elle en a besoin.
pub fn citer(v: &str) -> String {
    if !v.is_empty() && v.chars().all(|c| c.is_alphanumeric() || "-_./:=+,@%^".contains(c)) {
        v.to_string()
    } else {
        format!("'{}'", v.replace('\'', "'\\''"))
    }
}
