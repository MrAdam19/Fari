//! Exécution des commandes : tuyaux, redirections, commandes internes, fonctions
//! Fari, programmes externes, contrôle des tâches.
//!
//! Une commande se résout, dans l'ordre, en fonction Fari (`savir salut(nom)`
//! s'appelle `salut Adam`), en commande interne (`cd`, `export`…), puis en
//! programme du `PATH`.
//!
//! En mode interactif, chaque tuyau est un groupe de processus qui reçoit le
//! terminal : Ctrl-C et Ctrl-Z ne touchent que lui, `fg` / `bg` le reprennent.
//! Ailleurs (scripts, captures), les processus restent dans le groupe de Fari.

use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::os::fd::{AsRawFd, BorrowedFd, OwnedFd, RawFd};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::rc::Rc;

use super::syntaxe::{Commande, EtOu, GenreRedir, Lien, Pipeline};
use super::{commandes, expansion, Etat, Processus, Tache};
use crate::error::{FariError, FariResult};
use crate::interpreter::Interpreter;
use crate::value::Value;

/// Ce vers quoi pointe un descripteur de la commande.
#[derive(Clone)]
pub(crate) enum Source {
    /// Descripteur `n` de Fari lui-même.
    Herite(RawFd),
    Fd(Rc<OwnedFd>),
    Ferme,
}

/// Descripteurs d'une commande : 0, 1, 2, et ceux qu'ouvrent ses redirections.
#[derive(Clone)]
pub(crate) struct Table(Vec<(RawFd, Source)>);

impl Table {
    fn base(ctx: &Contexte) -> Table {
        let sortie = ctx.sortie.clone().map_or(Source::Herite(1), Source::Fd);
        Table(vec![(0, Source::Herite(0)), (1, sortie), (2, Source::Herite(2))])
    }

    fn get(&self, fd: RawFd) -> Option<&Source> {
        self.0.iter().find(|(f, _)| *f == fd).map(|(_, s)| s)
    }

    fn set(&mut self, fd: RawFd, s: Source) {
        match self.0.iter_mut().find(|(f, _)| *f == fd) {
            Some(e) => e.1 = s,
            None => self.0.push((fd, s)),
        }
    }
}

/// Cadre d'exécution d'une ligne.
pub struct Contexte {
    /// Sortie standard par défaut (capture `$(…)`), sinon celle de Fari.
    pub sortie: Option<Rc<OwnedFd>>,
    /// Groupes de processus et terminal (shell interactif seulement).
    pub controle: bool,
}

/// Redirection dont la cible est développée.
enum Redir {
    Lire(String),
    Ecrire(String),
    Ajouter(String),
    Dup(RawFd),
    Fermer,
    Contenu(String),
}

/// Commande développée, prête à lancer.
struct Prete {
    args: Vec<String>,
    env: Vec<(String, String)>,
    redirs: Vec<(RawFd, Redir)>,
}

/// Ce qu'est le premier mot d'une commande.
pub(crate) enum Genre {
    Fonction(Value),
    Interne(commandes::Interne),
    Externe(PathBuf),
    Introuvable,
}

// ─── Listes et chaînes ───────────────────────────────────────────────────────

pub(crate) fn etou(interp: &mut Interpreter, e: &EtOu, ctx: &Contexte, ligne: usize) -> FariResult<i32> {
    if e.fond {
        if !e.suite.is_empty() {
            return Err(FariError::at(
                "shell : « & » s'applique à un tuyau seul, pas à une chaîne && / || — utiliser fil() en Fari", ligne));
        }
        return pipeline(interp, &e.premier, ctx, &e.texte, true, ligne);
    }
    let mut statut = pipeline(interp, &e.premier, ctx, &e.texte, false, ligne)?;
    for (lien, p) in &e.suite {
        interp.shell.statut = statut;
        crate::interruption::verifier()?;
        let suivre = match lien { Lien::Et => statut == 0, Lien::Ou => statut != 0 };
        if suivre {
            statut = pipeline(interp, p, ctx, &e.texte, false, ligne)?;
        }
    }
    Ok(statut)
}

fn pipeline(interp: &mut Interpreter, p: &Pipeline, ctx: &Contexte, texte: &str, fond: bool, ligne: usize) -> FariResult<i32> {
    let mut pretes = Vec::with_capacity(p.commandes.len());
    for c in &p.commandes {
        pretes.push(preparer(interp, c, ligne)?);
    }
    let statut = lancer(interp, pretes, ctx, texte, fond, ligne)?;
    Ok(if p.negation { i32::from(statut == 0) } else { statut })
}

fn preparer(interp: &mut Interpreter, c: &Commande, ligne: usize) -> FariResult<Prete> {
    let args = expansion::mots(interp, &c.mots, ligne)?;
    let mut env = Vec::with_capacity(c.affectations.len());
    for (nom, valeur) in &c.affectations {
        env.push((nom.clone(), expansion::unique(interp, valeur, ligne)?));
    }
    let mut redirs = Vec::with_capacity(c.redirections.len());
    for r in &c.redirections {
        let cible = match &r.genre {
            GenreRedir::Lire(m) => Redir::Lire(cible(interp, m, ligne)?),
            GenreRedir::Ecrire(m) => Redir::Ecrire(cible(interp, m, ligne)?),
            GenreRedir::Ajouter(m) => Redir::Ajouter(cible(interp, m, ligne)?),
            GenreRedir::Dupliquer(n) => Redir::Dup(*n),
            GenreRedir::Fermer => Redir::Fermer,
            GenreRedir::Texte(m) => Redir::Contenu(expansion::unique(interp, m, ligne)? + "\n"),
            GenreRedir::Document(ps) => Redir::Contenu(expansion::parties_citees(interp, ps, ligne)?),
        };
        redirs.push((r.fd, cible));
    }
    Ok(Prete { args, env, redirs })
}

/// Fichier visé par une redirection : exactement un mot après expansion.
fn cible(interp: &mut Interpreter, m: &super::syntaxe::Mot, ligne: usize) -> FariResult<String> {
    let mut mots = expansion::mots(interp, std::slice::from_ref(m), ligne)?;
    match mots.len() {
        1 => Ok(mots.remove(0)),
        0 => Err(FariError::at("shell : redirection sans fichier (valeur vide)", ligne)),
        n => Err(FariError::at(format!("shell : redirection ambiguë ({n} fichiers : {})", mots.join(" ")), ligne)),
    }
}

// ─── Lancement ───────────────────────────────────────────────────────────────

fn lancer(interp: &mut Interpreter, pretes: Vec<Prete>, ctx: &Contexte, texte: &str, fond: bool, ligne: usize) -> FariResult<i32> {
    let n = pretes.len();
    // `NOM=valeur` seul : variable d'environnement de la session.
    if n == 1 && pretes[0].args.is_empty() {
        for (k, v) in &pretes[0].env { std::env::set_var(k, v); }
        let mut table = Table::base(ctx);
        return Ok(match appliquer(&mut table, &pretes[0].redirs) {
            Ok(()) => 0,
            Err(m) => { erreur(&m); 1 }
        });
    }

    let controle = ctx.controle && interp.shell.controle.is_some();
    let mut pgid: Option<i32> = None;
    let mut processus: Vec<Processus> = Vec::new();
    let mut differes: Vec<(usize, Prete, Table, Genre)> = Vec::new();
    let mut statuts: Vec<Option<i32>> = vec![None; n];
    let mut entree: Option<Source> = None;

    for (i, prete) in pretes.into_iter().enumerate() {
        let (lecteur, ecrivain) = if i + 1 < n {
            let (r, w) = io::pipe().map_err(|e| FariError::at(format!("shell : tuyau : {e}"), ligne))?;
            (Some(Source::Fd(Rc::new(r.into()))), Some(Source::Fd(Rc::new(w.into()))))
        } else {
            (None, None)
        };
        let mut table = Table::base(ctx);
        if let Some(e) = entree.take() { table.set(0, e); }
        if let Some(w) = ecrivain { table.set(1, w); }
        entree = lecteur;
        if let Err(m) = appliquer(&mut table, &prete.redirs) {
            erreur(&m);
            statuts[i] = Some(1);
            continue;
        }
        if prete.args.is_empty() {
            statuts[i] = Some(0);
            continue;
        }
        match classer(interp, &prete.args[0]) {
            Genre::Externe(chemin) => {
                let tty = interp.shell.controle.as_ref().map_or(-1, |c| c.tty);
                match demarrer(&chemin, &prete.args, &prete.env, &table, &mut pgid, controle.then_some(tty), fond) {
                    Ok(pid) => processus.push(Processus { pid, statut: None, stoppe: false }),
                    Err(code) => statuts[i] = Some(code),
                }
            }
            Genre::Introuvable => {
                introuvable(interp, &prete.args[0]);
                statuts[i] = Some(127);
            }
            g => {
                if n == 1 && !fond {
                    statuts[i] = Some(executer_interne(interp, g, &prete, &table, ligne)?);
                } else {
                    differes.push((i, prete, table, g));
                }
            }
        }
    }
    drop(entree);

    // Commandes internes au milieu d'un tuyau : après le lancement des
    // programmes qui lisent leur sortie.
    let mut erreur_interne = None;
    for (i, prete, table, g) in differes {
        match executer_interne(interp, g, &prete, &table, ligne) {
            Ok(s) => statuts[i] = Some(s),
            Err(e) => { erreur_interne.get_or_insert(e); statuts[i] = Some(1); }
        }
    }

    if processus.is_empty() {
        if let Some(e) = erreur_interne { return Err(e); }
        return Ok(statuts[n - 1].unwrap_or(0));
    }
    let dernier_pid = processus.last().map_or(0, |p| p.pid);
    let tache = Tache {
        numero: 0,
        pgid: pgid.unwrap_or(processus[0].pid),
        processus,
        texte: texte.to_string(),
        stoppee: false,
    };
    if fond {
        interp.shell.dernier_fond = Some(dernier_pid);
        let interactif = interp.shell.interactif;
        let numero = interp.shell.ajouter_tache(tache);
        if interactif { eprintln!("[{numero}] {dernier_pid}"); }
        return Ok(0);
    }
    let statut = if controle { attendre_premier_plan(interp, tache) } else { attendre_simple(tache) };
    if let Some(e) = erreur_interne { return Err(e); }
    Ok(statuts[n - 1].unwrap_or(statut))
}

/// Applique des redirections à une table, dans l'ordre.
fn appliquer(table: &mut Table, redirs: &[(RawFd, Redir)]) -> Result<(), String> {
    for (fd, r) in redirs {
        let ouvrir = |chemin: &str, o: &mut OpenOptions| o.open(chemin)
            .map(|f| Source::Fd(Rc::new(f.into())))
            .map_err(|e| format!("{chemin} : {}", texte_erreur(&e)));
        let source = match r {
            Redir::Lire(c) => ouvrir(c, OpenOptions::new().read(true))?,
            Redir::Ecrire(c) => ouvrir(c, OpenOptions::new().write(true).create(true).truncate(true))?,
            Redir::Ajouter(c) => ouvrir(c, OpenOptions::new().append(true).create(true))?,
            Redir::Dup(n) => table.get(*n).cloned().ok_or_else(|| format!("{n} : mauvais descripteur"))?,
            Redir::Fermer => Source::Ferme,
            Redir::Contenu(t) => {
                let (r, mut w) = io::pipe().map_err(|e| e.to_string())?;
                let t = t.clone();
                std::thread::spawn(move || { let _ = w.write_all(t.as_bytes()); });
                Source::Fd(Rc::new(r.into()))
            }
        };
        table.set(*fd, source);
    }
    Ok(())
}

fn stdio(s: Option<&Source>, cible: RawFd) -> io::Result<Stdio> {
    match s {
        None | Some(Source::Ferme) => Ok(Stdio::null()),
        Some(Source::Herite(n)) if *n == cible => Ok(Stdio::inherit()),
        // SAFETY : `n` est un descripteur de ce processus (0, 1 ou 2), valide
        // le temps de le dupliquer.
        Some(Source::Herite(n)) => Ok(Stdio::from(unsafe { BorrowedFd::borrow_raw(*n) }.try_clone_to_owned()?)),
        Some(Source::Fd(fd)) => Ok(Stdio::from(fd.try_clone()?)),
    }
}

/// Lance un programme externe ; renvoie son pid, ou le statut d'échec.
fn demarrer(
    chemin: &Path, args: &[String], env: &[(String, String)], table: &Table,
    pgid: &mut Option<i32>, tty: Option<RawFd>, fond: bool,
) -> Result<i32, i32> {
    let mut cmd = Command::new(chemin);
    cmd.arg0(&args[0]).args(&args[1..]);
    for (k, v) in env { cmd.env(k, v); }
    let es = (|| -> io::Result<_> {
        Ok((stdio(table.get(0), 0)?, stdio(table.get(1), 1)?, stdio(table.get(2), 2)?))
    })();
    let (e0, e1, e2) = match es {
        Ok(es) => es,
        Err(e) => { erreur(&format!("{} : {}", args[0], texte_erreur(&e))); return Err(1); }
    };
    cmd.stdin(e0).stdout(e1).stderr(e2);

    // Descripteurs au-delà de 2 (`3>f`) : posés dans l'enfant par dup2.
    let mut garder: Vec<OwnedFd> = Vec::new();
    let mut extras: Vec<(RawFd, RawFd)> = Vec::new();
    for (fd, s) in &table.0 {
        if *fd <= 2 { continue; }
        match s {
            Source::Herite(n) => extras.push((*fd, *n)),
            Source::Fd(o) => match o.try_clone() {
                Ok(c) => { extras.push((*fd, c.as_raw_fd())); garder.push(c); }
                Err(e) => { erreur(&e.to_string()); return Err(1); }
            },
            Source::Ferme => extras.push((*fd, -1)),
        }
    }
    let groupe = tty.map(|_| pgid.unwrap_or(0));
    let tty_fd = tty.unwrap_or(-1);
    let premier_plan = !fond;
    // SAFETY : entre fork et exec, seulement des appels système
    // async-signal-safe (setpgid, tcsetpgrp, signal, dup2, close), sans
    // allocation.
    unsafe {
        cmd.pre_exec(move || {
            if let Some(g) = groupe {
                let g = if g == 0 { libc::getpid() } else { g };
                libc::setpgid(0, g);
                if premier_plan { libc::tcsetpgrp(tty_fd, g); }
            }
            for sig in [libc::SIGINT, libc::SIGQUIT, libc::SIGTSTP, libc::SIGTTIN, libc::SIGTTOU, libc::SIGCHLD, libc::SIGPIPE] {
                libc::signal(sig, libc::SIG_DFL);
            }
            for &(cible, source) in &extras {
                if source < 0 {
                    libc::close(cible);
                } else if libc::dup2(source, cible) < 0 {
                    return Err(io::Error::last_os_error());
                }
            }
            Ok(())
        });
    }
    match cmd.spawn() {
        Ok(enfant) => {
            let pid = enfant.id() as i32;
            if let Some(g) = groupe {
                let g = if g == 0 { pid } else { g };
                // Aussi dans le parent : l'ordre entre les deux n'est pas garanti.
                unsafe { libc::setpgid(pid, g); }
                if pgid.is_none() && premier_plan { unsafe { libc::tcsetpgrp(tty_fd, g); } }
                *pgid = Some(g);
            }
            Ok(pid)
        }
        // Script sans `#!` : le confier à /bin/sh, comme les autres shells.
        Err(e) if e.raw_os_error() == Some(libc::ENOEXEC) => {
            let mut argv = vec!["sh".to_string(), chemin.display().to_string()];
            argv.extend_from_slice(&args[1..]);
            demarrer(Path::new("/bin/sh"), &argv, env, table, pgid, tty, fond)
        }
        Err(e) => {
            erreur(&format!("{} : {}", args[0], texte_erreur(&e)));
            Err(if e.kind() == io::ErrorKind::NotFound { 127 } else { 126 })
        }
    }
}

// ─── Attente ────────────────────────────────────────────────────────────────

/// `waitpid` en reprenant après une interruption. `None` : plus d'enfant.
fn attendre_pid(pid: i32, options: i32) -> Option<i32> {
    loop {
        let mut st = 0;
        let r = unsafe { libc::waitpid(pid, &mut st, options) };
        if r > 0 { return Some(st); }
        if r == 0 { return None; }
        if io::Error::last_os_error().raw_os_error() != Some(libc::EINTR) { return None; }
    }
}

fn attendre_simple(mut tache: Tache) -> i32 {
    for p in &mut tache.processus {
        p.statut = Some(attendre_pid(p.pid, 0).unwrap_or(0));
    }
    statut_final(&tache, true)
}

/// Attend une tâche au premier plan : elle reçoit le terminal jusqu'à sa fin
/// ou son arrêt (Ctrl-Z), puis le shell le reprend.
pub(crate) fn attendre_premier_plan(interp: &mut Interpreter, mut tache: Tache) -> i32 {
    let Some(ctl) = interp.shell.controle.as_ref() else { return attendre_simple(tache) };
    let (tty, pgid_shell, termios) = (ctl.tty, ctl.pgid, ctl.termios);
    unsafe { libc::tcsetpgrp(tty, tache.pgid); }
    while !tache.processus.iter().all(Processus::termine) {
        let mut st = 0;
        let r = unsafe { libc::waitpid(-tache.pgid, &mut st, libc::WUNTRACED) };
        if r < 0 {
            if io::Error::last_os_error().raw_os_error() == Some(libc::EINTR) { continue; }
            // Plus d'enfant dans le groupe (déjà attendu ailleurs).
            for p in tache.processus.iter_mut().filter(|p| !p.termine()) { p.statut = Some(0); }
            break;
        }
        if let Some(p) = tache.processus.iter_mut().find(|p| p.pid == r) {
            if libc::WIFSTOPPED(st) {
                p.stoppe = true;
                tache.stoppee = true;
            } else {
                p.statut = Some(st);
                p.stoppe = false;
            }
        }
        if tache.stoppee { break; }
    }
    unsafe {
        libc::tcsetpgrp(tty, pgid_shell);
        libc::tcsetattr(tty, libc::TCSADRAIN, &termios);
    }
    if tache.stoppee {
        let texte = tache.texte.clone();
        let numero = interp.shell.ajouter_tache(tache);
        eprintln!("\n[{numero}]+  Stoppé                  {texte}");
        return 128 + libc::SIGTSTP;
    }
    statut_final(&tache, true)
}

/// Statut d'une tâche finie : celui de son dernier processus.
fn statut_final(tache: &Tache, afficher: bool) -> i32 {
    tache.processus.last().and_then(|p| p.statut).map_or(0, |st| decoder(st, afficher))
}

/// Statut d'attente → code de sortie (128 + signal si tué par un signal).
pub(crate) fn decoder(st: i32, afficher: bool) -> i32 {
    if libc::WIFEXITED(st) {
        libc::WEXITSTATUS(st)
    } else if libc::WIFSIGNALED(st) {
        let sig = libc::WTERMSIG(st);
        if afficher {
            if let Some(m) = message_signal(sig, libc::WCOREDUMP(st)) { eprintln!("{m}"); }
        }
        128 + sig
    } else {
        0
    }
}

fn message_signal(sig: i32, image: bool) -> Option<String> {
    let mut m = match sig {
        libc::SIGINT => return Some(String::new()),
        libc::SIGPIPE => return None,
        libc::SIGSEGV => "Erreur de segmentation".to_string(),
        libc::SIGABRT => "Abandon".to_string(),
        libc::SIGKILL => "Processus tué".to_string(),
        libc::SIGTERM => "Processus terminé".to_string(),
        libc::SIGBUS => "Erreur de bus".to_string(),
        libc::SIGFPE => "Exception de calcul".to_string(),
        libc::SIGILL => "Instruction illégale".to_string(),
        libc::SIGQUIT => "Quitter".to_string(),
        libc::SIGHUP => "Raccrochage".to_string(),
        libc::SIGALRM => "Minuterie".to_string(),
        s => format!("Signal {s}"),
    };
    if image { m.push_str(" (image mémoire écrite)"); }
    Some(m)
}

/// Relève l'état des tâches de fond sans bloquer ; renvoie les annonces
/// (« [1]+ Fini … ») et retire les tâches finies.
pub fn surveiller(etat: &mut Etat) -> Vec<String> {
    let mut annonces = Vec::new();
    for t in &mut etat.taches {
        for p in t.processus.iter_mut().filter(|p| !p.termine()) {
            let mut st = 0;
            let r = unsafe { libc::waitpid(p.pid, &mut st, libc::WNOHANG | libc::WUNTRACED | libc::WCONTINUED) };
            if r == p.pid {
                if libc::WIFSTOPPED(st) {
                    p.stoppe = true;
                } else if libc::WIFCONTINUED(st) {
                    p.stoppe = false;
                } else {
                    p.statut = Some(st);
                    p.stoppe = false;
                }
            } else if r < 0 && io::Error::last_os_error().raw_os_error() == Some(libc::ECHILD) {
                p.statut = Some(0);
            }
        }
        let stoppee = t.processus.iter().any(|p| p.stoppe && !p.termine());
        if stoppee && !t.stoppee {
            annonces.push(format!("[{}]+  Stoppé                  {}", t.numero, t.texte));
        }
        t.stoppee = stoppee;
    }
    let mut i = 0;
    while i < etat.taches.len() {
        let t = &etat.taches[i];
        if t.processus.iter().all(Processus::termine) {
            let code = statut_final(t, false);
            let etat_texte = if code == 0 { "Fini".to_string() } else { format!("Sortie {code}") };
            annonces.push(format!("[{}]+  {:<22}  {}", t.numero, etat_texte, t.texte));
            etat.taches.remove(i);
        } else {
            i += 1;
        }
    }
    annonces
}

/// Attend la fin d'une tâche de fond (`wait`), sans lui donner le terminal.
pub(crate) fn attendre_tache(tache: &mut Tache) -> i32 {
    for p in tache.processus.iter_mut().filter(|p| !p.termine()) {
        p.statut = Some(attendre_pid(p.pid, 0).unwrap_or(0));
    }
    statut_final(tache, false)
}

// ─── Commandes internes et fonctions Fari ───────────────────────────────────

pub(crate) fn classer(interp: &mut Interpreter, nom: &str) -> Genre {
    if !nom.contains('/') {
        if let Some(v @ Value::Func(_)) = interp.env.get(nom) { return Genre::Fonction(v); }
        if let Some(f) = commandes::trouver(nom) { return Genre::Interne(f); }
    }
    match chercher_programme(&mut interp.shell, nom) {
        Some(p) => Genre::Externe(p),
        None => Genre::Introuvable,
    }
}

fn executer_interne(interp: &mut Interpreter, g: Genre, prete: &Prete, table: &Table, ligne: usize) -> FariResult<i32> {
    // `NOM=v cmd` : variables posées le temps de la commande.
    let anciennes: Vec<_> = prete.env.iter().map(|(k, _)| (k.clone(), std::env::var_os(k))).collect();
    for (k, v) in &prete.env { std::env::set_var(k, v); }
    let r = match g {
        Genre::Interne(f) => {
            let mut sortie = ecrivain(table.get(1));
            let mut err = ecrivain(table.get(2));
            let r = f(interp, &prete.args, &mut commandes::Es { sortie: &mut *sortie, erreur: &mut *err });
            let _ = sortie.flush();
            let _ = err.flush();
            r
        }
        Genre::Fonction(f) => executer_fonction(interp, f, &prete.args, table, ligne),
        Genre::Externe(_) | Genre::Introuvable => Ok(127),
    };
    for (k, v) in anciennes {
        match v { Some(v) => std::env::set_var(&k, v), None => std::env::remove_var(&k) }
    }
    r
}

fn ecrivain(s: Option<&Source>) -> Box<dyn Write> {
    match s {
        Some(Source::Herite(1)) => Box::new(io::stdout()),
        Some(Source::Herite(2)) => Box::new(io::stderr()),
        Some(Source::Herite(n)) => match unsafe { BorrowedFd::borrow_raw(*n) }.try_clone_to_owned() {
            Ok(fd) => Box::new(File::from(fd)),
            Err(_) => Box::new(io::sink()),
        },
        Some(Source::Fd(fd)) => match fd.try_clone() {
            Ok(fd) => Box::new(File::from(fd)),
            Err(_) => Box::new(io::sink()),
        },
        None | Some(Source::Ferme) => Box::new(io::sink()),
    }
}

/// Appelle une fonction Fari comme une commande : arguments en textes,
/// descripteurs 0-2 détournés le temps de l'appel. Un entier renvoyé est le
/// statut, `faux` vaut 1, toute autre valeur est affichée.
fn executer_fonction(interp: &mut Interpreter, f: Value, args: &[String], table: &Table, ligne: usize) -> FariResult<i32> {
    let detour = match Detournement::nouveau(table) {
        Ok(d) => d,
        Err(e) => { erreur(&format!("{} : {}", args[0], texte_erreur(&e))); return Ok(1); }
    };
    let valeurs = args[1..].iter().map(|a| Value::Str(a.clone())).collect();
    let code = match interp.call_value(f, valeurs, ligne) {
        Ok(Value::Null) => 0,
        Ok(Value::Int(n)) => n.clamp(0, 255) as i32,
        Ok(Value::Bool(b)) => i32::from(!b),
        Ok(v) => {
            let t = interp.display_value(&v);
            let _ = writeln!(io::stdout(), "{t}");
            0
        }
        Err(e) if crate::interruption::demandee() => return Err(e),
        Err(e) => {
            let _ = writeln!(io::stderr(), "{e}");
            1
        }
    };
    drop(detour);
    Ok(code)
}

/// Détourne les descripteurs 0-2 de Fari vers ceux d'une table ; les rétablit
/// en sortant de portée.
struct Detournement {
    sauves: Vec<(RawFd, RawFd)>,
    _nul: Option<File>,
}

impl Detournement {
    fn nouveau(table: &Table) -> io::Result<Detournement> {
        let _ = io::stdout().flush();
        let _ = io::stderr().flush();
        let mut d = Detournement { sauves: Vec::new(), _nul: None };
        for fd in 0..=2 {
            let source = match table.get(fd) {
                Some(Source::Herite(n)) if *n == fd => continue,
                Some(Source::Herite(n)) => *n,
                Some(Source::Fd(o)) => o.as_raw_fd(),
                None | Some(Source::Ferme) => {
                    let nul = OpenOptions::new().read(true).write(true).open("/dev/null")?;
                    let brut = nul.as_raw_fd();
                    d._nul = Some(nul);
                    brut
                }
            };
            let sauve = unsafe { libc::fcntl(fd, libc::F_DUPFD_CLOEXEC, 10) };
            if sauve < 0 { return Err(io::Error::last_os_error()); }
            if unsafe { libc::dup2(source, fd) } < 0 {
                let e = io::Error::last_os_error();
                unsafe { libc::close(sauve); }
                return Err(e);
            }
            d.sauves.push((fd, sauve));
        }
        Ok(d)
    }
}

impl Drop for Detournement {
    fn drop(&mut self) {
        let _ = io::stdout().flush();
        let _ = io::stderr().flush();
        for &(fd, sauve) in self.sauves.iter().rev() {
            unsafe {
                libc::dup2(sauve, fd);
                libc::close(sauve);
            }
        }
    }
}

// ─── Recherche des programmes ───────────────────────────────────────────────

pub(crate) fn est_executable(p: &Path) -> bool {
    std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

/// Chemin d'un programme : tel quel s'il contient `/`, sinon cherché dans le
/// `PATH` (résultats gardés en cache tant que le `PATH` ne change pas).
pub fn chercher_programme(etat: &mut Etat, nom: &str) -> Option<PathBuf> {
    if nom.is_empty() { return None; }
    if nom.contains('/') {
        let p = PathBuf::from(nom);
        return p.exists().then_some(p);
    }
    let path = std::env::var("PATH").unwrap_or_default();
    if etat.cache_path != path {
        etat.cache_programmes.clear();
        etat.cache_path = path.clone();
    }
    if let Some(p) = etat.cache_programmes.get(nom) {
        if est_executable(p) { return Some(p.clone()); }
    }
    for dossier in path.split(':') {
        let p = Path::new(if dossier.is_empty() { "." } else { dossier }).join(nom);
        if est_executable(&p) {
            etat.cache_programmes.insert(nom.to_string(), p.clone());
            return Some(p);
        }
    }
    None
}

/// « commande introuvable », avec une suggestion parmi les commandes connues.
fn introuvable(interp: &mut Interpreter, nom: &str) {
    let mut candidats: Vec<String> = super::completion::programmes_du_path();
    candidats.extend(commandes::NOMS.iter().map(|s| s.to_string()));
    candidats.extend(interp.shell.alias.keys().cloned());
    candidats.extend(interp.env.all_vars().into_iter().filter(|(_, v)| matches!(v, Value::Func(_))).map(|(k, _)| k));
    let mut m = format!("fari : commande introuvable : {nom}");
    if let Some(s) = crate::error::suggest(nom, candidats.iter().map(String::as_str)) {
        m.push_str(&format!("\n  ↳ Vouliez-vous dire « {s} » ?"));
    }
    let _ = writeln!(io::stderr(), "{m}");
}

pub(crate) fn erreur(m: &str) {
    let _ = writeln!(io::stderr(), "fari : {m}");
}

/// Message d'erreur système en français pour les cas courants.
pub(crate) fn texte_erreur(e: &io::Error) -> String {
    match e.raw_os_error() {
        Some(libc::ENOENT) => "aucun fichier ou dossier de ce nom".to_string(),
        Some(libc::EACCES) | Some(libc::EPERM) => "permission refusée".to_string(),
        Some(libc::EISDIR) => "c'est un dossier".to_string(),
        Some(libc::ENOTDIR) => "n'est pas un dossier".to_string(),
        Some(libc::EEXIST) => "existe déjà".to_string(),
        Some(libc::ENOSPC) => "plus de place sur le disque".to_string(),
        Some(libc::EROFS) => "système de fichiers en lecture seule".to_string(),
        Some(libc::ETXTBSY) => "fichier exécutable occupé".to_string(),
        Some(libc::E2BIG) => "liste d'arguments trop longue".to_string(),
        Some(libc::EBADF) => "mauvais descripteur".to_string(),
        _ => e.to_string(),
    }
}
