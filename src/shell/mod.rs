//! Le shell Fari : commandes Linux et code Fari dans la même ligne de commande.
//!
//! Deux faces :
//!
//! - **dans le langage** : `$ commande` est une instruction (`$ ls -la | wc -l`)
//!   et `$(commande)` une expression qui vaut la sortie de la commande. Dans
//!   la commande, `$x` est la variable Fari `x` (sinon d'environnement) et
//!   `${expr}` une expression Fari ;
//! - **en interactif** (`fari --shell`) : chaque ligne tapée est aiguillée vers
//!   Fari ou vers le shell (`ls` est une commande, `quet x <- 2` du Fari), avec
//!   complétion, coloration, historique et contrôle des tâches.

pub mod aiguillage;
pub mod commandes;
pub mod completion;
pub mod execution;
pub mod expansion;
pub mod interactif;
pub mod syntaxe;

use std::collections::HashMap;
use std::io::{Read, Write};
use std::os::fd::RawFd;
use std::path::PathBuf;
use std::rc::Rc;

use indexmap::IndexMap;

use crate::error::{FariError, FariResult};
use crate::interpreter::Interpreter;
pub use execution::Contexte;

/// État du shell, porté par l'interpréteur.
#[derive(Default)]
pub struct Etat {
    /// `$?` : statut de la dernière commande.
    pub statut: i32,
    pub alias: IndexMap<String, String>,
    /// Tâches de fond ou stoppées.
    pub taches: Vec<Tache>,
    /// `$!` : pid du dernier processus lancé en fond.
    pub dernier_fond: Option<i32>,
    /// Pour `cd -`.
    pub ancien_dossier: Option<String>,
    /// Shell interactif (`fari --shell` sur un terminal).
    pub interactif: bool,
    /// Contrôle des tâches actif (terminal, groupe de processus du shell).
    pub controle: Option<Controle>,
    /// Lignes exécutées, pour `history`.
    pub historique: Vec<String>,
    /// `history -c` demandé : le mode interactif vide aussi son fichier.
    pub historique_efface: bool,
    /// `$0`, `$1`… d'un script lancé par `fari --shell script`.
    pub arguments: Vec<String>,
    /// `exit` a déjà prévenu que des tâches sont stoppées.
    pub sortie_avertie: bool,
    pub(crate) cache_programmes: HashMap<String, PathBuf>,
    pub(crate) cache_path: String,
}

/// Terminal du shell interactif.
#[derive(Clone, Copy)]
pub struct Controle {
    /// Copie du descripteur du terminal (fermée à l'exec des enfants).
    pub tty: RawFd,
    /// Groupe de processus du shell.
    pub pgid: i32,
    /// Réglages du terminal à rétablir après chaque tâche.
    pub termios: libc::termios,
}

/// Tâche : un tuyau de processus (un groupe en mode interactif).
pub struct Tache {
    pub numero: usize,
    pub pgid: i32,
    pub processus: Vec<Processus>,
    pub texte: String,
    pub stoppee: bool,
}

pub struct Processus {
    pub pid: i32,
    /// Statut brut de `waitpid` une fois terminé.
    pub statut: Option<i32>,
    pub stoppe: bool,
}

impl Processus {
    pub fn termine(&self) -> bool {
        self.statut.is_some()
    }
}

impl Etat {
    /// Range une tâche et lui donne un numéro (`[1]`, `[2]`…).
    pub fn ajouter_tache(&mut self, mut t: Tache) -> usize {
        if t.numero == 0 {
            t.numero = self.taches.iter().map(|t| t.numero).max().unwrap_or(0) + 1;
        }
        let n = t.numero;
        let place = self.taches.iter().position(|x| x.numero > n).unwrap_or(self.taches.len());
        self.taches.insert(place, t);
        n
    }
}

/// Exécute une ligne de commande (instruction `$ …`) ; renvoie son statut.
pub fn executer(interp: &mut Interpreter, texte: &str, ligne: usize) -> FariResult<i32> {
    let ctx = Contexte { sortie: None, controle: interp.shell.controle.is_some() };
    executer_avec(interp, texte, &ctx, ligne)
}

pub fn executer_avec(interp: &mut Interpreter, texte: &str, ctx: &Contexte, ligne: usize) -> FariResult<i32> {
    let liste = {
        let alias = &interp.shell.alias;
        syntaxe::analyser_avec(texte, &|n| alias.get(n).cloned())
    }
    .map_err(|e| FariError::at(format!("shell : {}", e.message()), ligne))?;
    let mut statut = 0;
    for etou in &liste {
        crate::interruption::verifier()?;
        statut = execution::etou(interp, etou, ctx, ligne)?;
        interp.shell.statut = statut;
    }
    Ok(statut)
}

/// `$(commande)` : sortie standard de la commande, sans ses sauts de ligne
/// finaux.
pub fn capturer(interp: &mut Interpreter, texte: &str, ligne: usize) -> FariResult<String> {
    let (mut lecteur, ecrivain) = std::io::pipe()
        .map_err(|e| FariError::at(format!("shell : tuyau : {e}"), ligne))?;
    let lecture = std::thread::spawn(move || {
        let mut octets = Vec::new();
        let _ = lecteur.read_to_end(&mut octets);
        octets
    });
    let ctx = Contexte { sortie: Some(Rc::new(ecrivain.into())), controle: false };
    let r = executer_avec(interp, texte, &ctx, ligne);
    drop(ctx);
    let octets = lecture.join().unwrap_or_default();
    r?;
    let mut s = String::from_utf8_lossy(&octets).into_owned();
    while s.ends_with('\n') { s.pop(); }
    Ok(s)
}

/// Vérifie la syntaxe d'une commande, pour le parser Fari.
pub fn verifier_syntaxe(texte: &str) -> Result<(), String> {
    match syntaxe::analyser(texte) {
        Ok(_) => Ok(()),
        Err(syntaxe::Erreur::Incomplete) => Err("commande incomplète (guillemet, « | », « && » ou document <<FIN non fermé)".to_string()),
        Err(syntaxe::Erreur::Invalide(m)) => Err(m),
    }
}

/// Quitte Fari proprement : tâches stoppées raccrochées, terminal rétabli,
/// navigateur et écran plein fermés.
pub fn quitter(interp: &mut Interpreter, code: i32) -> ! {
    for t in interp.shell.taches.iter().filter(|t| t.stoppee) {
        unsafe {
            libc::kill(-t.pgid, libc::SIGHUP);
            libc::kill(-t.pgid, libc::SIGCONT);
        }
    }
    if let Some(c) = &interp.shell.controle {
        unsafe { libc::tcsetattr(c.tty, libc::TCSADRAIN, &c.termios); }
    }
    crate::tui::restaurer();
    let _ = std::io::stdout().flush();
    let _ = std::io::stderr().flush();
    let _ = crate::builtins::navigator::fermer(vec![], 0);
    std::process::exit(code)
}

/// Prend le terminal pour le contrôle des tâches. `None` si l'entrée n'est pas
/// un terminal.
pub fn activer_controle() -> Option<Controle> {
    unsafe {
        if libc::isatty(0) == 0 { return None; }
        // Lancé en arrière-plan : attendre d'être au premier plan.
        loop {
            let pg = libc::tcgetpgrp(0);
            let moi = libc::getpgrp();
            if pg < 0 || pg == moi { break; }
            libc::kill(-moi, libc::SIGTTIN);
        }
        for s in [libc::SIGQUIT, libc::SIGTSTP, libc::SIGTTIN, libc::SIGTTOU] {
            libc::signal(s, libc::SIG_IGN);
        }
        // Son propre groupe (échoue sans mal pour un chef de session).
        if libc::getpgrp() != libc::getpid() { libc::setpgid(0, 0); }
        let pgid = libc::getpgrp();
        libc::tcsetpgrp(0, pgid);
        let tty = libc::fcntl(0, libc::F_DUPFD_CLOEXEC, 10);
        if tty < 0 { return None; }
        let mut termios: libc::termios = std::mem::zeroed();
        if libc::tcgetattr(tty, &mut termios) != 0 {
            libc::close(tty);
            return None;
        }
        Some(Controle { tty, pgid, termios })
    }
}

pub const AIDE: &str = "\
Shell Fari — commandes Linux et code Fari mêlés

  Commandes     ls -la | grep .rs > liste.txt
                make && ./prog || echo raté ;  sleep 60 &
  Fari          quet n <- 3      dist n * 2      savir f(x): x + 1
  Mélange       echo $n ${n * 2}        quet fichiers <- $(ls)
                por cadhuna f in lister_dossier(\".\"): $ wc -l $f
  Forcer        $ commande       la ligne est toujours une commande
  Fonctions     savir salut(nom): dist \"Salut {nom}\"
                salut Adam       une fonction Fari s'appelle comme une commande
  Variables     $x               variable Fari x, sinon d'environnement
                                 une liste Fari donne un argument par élément
                ${expression}    expression Fari
  Redirections  >  >>  <  2>  2>&1  &>  <<<texte  <<FIN … FIN
  Tâches        Ctrl-Z   jobs   fg %1   bg   kill %1   wait
  Internes      cd pwd echo export unset alias unalias type history source exit
  Invite        savir invite(): rendre \"{chemin_courant()} > \"
  Démarrage     ~/.farirc, lu comme des lignes tapées
  Langage       aide()
";
