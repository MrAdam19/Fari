//! Édition de ligne du shell : complétion, coloration, suggestions tirées de
//! l'historique.

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::rc::Rc;
use std::time::{Duration, Instant};

use rustyline::completion::{Completer, Pair};
use rustyline::highlight::Highlighter;
use rustyline::hint::{Hinter, HistoryHinter};
use rustyline::validate::Validator;
use rustyline::{Context, Helper};

use super::aiguillage::{self, Genre, Indices, MOTS_CLES};
use super::{commandes, syntaxe};
use crate::lexer::{lex, Tok};

/// Ce que l'éditeur sait de l'état du shell, mis à jour avant chaque ligne.
#[derive(Default)]
pub struct Instantane {
    /// Variables Fari : nom → est une fonction.
    pub fari: HashMap<String, bool>,
    pub alias: HashSet<String>,
}

impl Instantane {
    // Trois fermetures `impl Fn` : pas de type nommable plus simple.
    #[allow(clippy::type_complexity)]
    pub fn indices<'a>(
        &'a self,
        programmes: &'a HashSet<String>,
    ) -> (impl Fn(&str) -> Option<bool> + 'a, impl Fn(&str) -> bool + 'a, impl Fn(&str) -> bool + 'a) {
        (
            move |n: &str| self.fari.get(n).copied(),
            move |n: &str| self.alias.contains(n),
            move |n: &str| programme_connu(programmes, n),
        )
    }
}

fn programme_connu(programmes: &HashSet<String>, n: &str) -> bool {
    if n.contains('/') { return super::execution::est_executable(std::path::Path::new(n)); }
    programmes.contains(n)
}

thread_local! {
    static PROGRAMMES: RefCell<(String, Option<Instant>, Rc<HashSet<String>>)> = RefCell::default();
}

/// Programmes du `PATH` (liste relue au plus toutes les 5 secondes, ou quand
/// le `PATH` change).
pub fn programmes() -> Rc<HashSet<String>> {
    let path = std::env::var("PATH").unwrap_or_default();
    PROGRAMMES.with(|c| {
        let mut c = c.borrow_mut();
        let frais = c.1.is_some_and(|t| t.elapsed() < Duration::from_secs(5));
        if c.0 != path || !frais {
            let mut noms = HashSet::new();
            for dossier in path.split(':').filter(|d| !d.is_empty()) {
                let Ok(entrees) = std::fs::read_dir(dossier) else { continue };
                for e in entrees.flatten() {
                    let chemin = e.path();
                    if super::execution::est_executable(&chemin) {
                        if let Some(n) = e.file_name().to_str() { noms.insert(n.to_string()); }
                    }
                }
            }
            *c = (path, Some(Instant::now()), Rc::new(noms));
        }
        c.2.clone()
    })
}

pub fn programmes_du_path() -> Vec<String> {
    programmes().iter().cloned().collect()
}

/// L'assistant d'édition de rustyline.
pub struct Aide {
    pub etat: Rc<RefCell<Instantane>>,
    historique: HistoryHinter,
    couleurs: bool,
}

impl Aide {
    pub fn nouveau(etat: Rc<RefCell<Instantane>>, couleurs: bool) -> Aide {
        Aide { etat, historique: HistoryHinter::new(), couleurs }
    }

    fn genre(&self, ligne: &str) -> Genre {
        let progs = programmes();
        let etat = self.etat.borrow();
        let (fari, alias, programme) = etat.indices(&progs);
        aiguillage::aiguiller(ligne, false, &Indices { fari: &fari, alias: &alias, programme: &programme })
    }

    fn commande_connue(&self, nom: &str, progs: &HashSet<String>) -> bool {
        let etat = self.etat.borrow();
        commandes::trouver(nom).is_some()
            || etat.alias.contains(nom)
            || etat.fari.get(nom) == Some(&true)
            || programme_connu(progs, nom)
    }
}

impl Helper for Aide {}
impl Validator for Aide {}

impl Hinter for Aide {
    type Hint = String;
    fn hint(&self, line: &str, pos: usize, ctx: &Context<'_>) -> Option<String> {
        // Une entrée sur plusieurs lignes (bloc Fari) : seulement la fin de sa
        // première ligne.
        let h = self.historique.hint(line, pos, ctx)?;
        let h = h.split('\n').next().unwrap_or("").to_string();
        (!h.is_empty()).then_some(h)
    }
}

// ─── Complétion ──────────────────────────────────────────────────────────────

/// Mot sous le curseur : (début en octets, texte brut, guillemet ouvert).
fn mot_courant(avant: &str) -> (usize, Option<char>) {
    let mut debut = 0;
    let mut guillemet: Option<char> = None;
    let mut echappe = false;
    for (i, c) in avant.char_indices() {
        if echappe { echappe = false; continue; }
        match (guillemet, c) {
            (_, '\\') if guillemet != Some('\'') => echappe = true,
            (Some(q), c) if c == q => guillemet = None,
            (Some(_), _) => {}
            (None, '\'' | '"') => guillemet = Some(c),
            (None, c) if syntaxe::est_meta(c) || c == '=' && !avant[debut..i].contains('/') && i > debut && syntaxe::est_nom(&avant[debut..i]) => debut = i + c.len_utf8(),
            _ => {}
        }
    }
    (debut, guillemet)
}

/// Le texte avant le mot finit-il là où une commande commence ?
fn position_commande(avant: &str) -> bool {
    let t = avant.trim_end();
    let t = t.strip_prefix('$').map(str::trim_start).unwrap_or(t);
    t.is_empty() || t.ends_with(['|', '&', ';', '(', '`'])
        || ["sudo", "time", "nohup", "exec", "env", "nice", "watch", "which", "type", "man"]
            .iter().any(|m| t == *m || t.ends_with(&format!(" {m}")) || t.ends_with(&format!("|{m}")))
}

/// Retire échappements et guillemets d'un mot tapé.
fn deproteger(mot: &str) -> String {
    let mut out = String::new();
    let mut guillemet: Option<char> = None;
    let mut cs = mot.chars();
    while let Some(c) = cs.next() {
        match (guillemet, c) {
            (None, '\\') | (Some('"'), '\\') => out.extend(cs.next()),
            (None, '\'' | '"') => guillemet = Some(c),
            (Some(q), c) if c == q => guillemet = None,
            (_, c) => out.push(c),
        }
    }
    out
}

fn proteger(nom: &str, guillemet: Option<char>) -> String {
    match guillemet {
        Some(q) => nom.replace(q, &format!("\\{q}")),
        None => {
            let mut out = String::new();
            for c in nom.chars() {
                if " \t'\"\\$&;|<>()*?[]#!{}`".contains(c) { out.push('\\'); }
                out.push(c);
            }
            out
        }
    }
}

/// Fichiers et dossiers commençant par `mot` (déjà déprotégé).
fn chemins(mot: &str, dossiers_seuls: bool, executables: bool) -> Vec<(String, bool)> {
    let (dossier, prefixe) = match mot.rfind('/') {
        Some(i) => (&mot[..=i], &mot[i + 1..]),
        None => ("", mot),
    };
    let reel = if let Some(reste) = dossier.strip_prefix('~') {
        let (nom, apres) = reste.split_once('/').unwrap_or((reste, ""));
        let maison = if nom.is_empty() { std::env::var("HOME").ok() } else { super::expansion::dossier_utilisateur(nom) };
        match maison { Some(m) => format!("{m}/{apres}"), None => dossier.to_string() }
    } else {
        dossier.to_string()
    };
    let Ok(entrees) = std::fs::read_dir(if reel.is_empty() { "." } else { reel.as_str() }) else { return Vec::new() };
    let mut out: Vec<(String, bool)> = entrees.flatten()
        .filter_map(|e| {
            let n = e.file_name().into_string().ok()?;
            if !n.starts_with(prefixe) || (n.starts_with('.') && !prefixe.starts_with('.')) { return None; }
            let dir = std::fs::metadata(e.path()).is_ok_and(|m| m.is_dir());
            if dossiers_seuls && !dir { return None; }
            if executables && !dir && !super::execution::est_executable(&e.path()) { return None; }
            Some((format!("{dossier}{n}"), dir))
        })
        .collect();
    out.sort();
    out
}

impl Completer for Aide {
    type Candidate = Pair;

    fn complete(&self, line: &str, pos: usize, _ctx: &Context<'_>) -> rustyline::Result<(usize, Vec<Pair>)> {
        let avant = &line[..pos];
        let (debut, guillemet) = mot_courant(avant);
        let brut = &avant[debut..];
        let mot = deproteger(brut);
        let progs = programmes();
        let etat = self.etat.borrow();
        let fari_ligne = self.genre_sans_emprunt(line, &etat, &progs) == Genre::Fari && !line.trim_start().starts_with('$');

        let mut noms: BTreeSet<String> = BTreeSet::new();
        let mut paires: Vec<Pair> = Vec::new();

        if let Some(v) = brut.strip_prefix("${").or_else(|| brut.strip_prefix('$')) {
            let accolade = brut.starts_with("${");
            let mut vars: BTreeSet<String> = etat.fari.keys().filter(|k| k.starts_with(v)).cloned().collect();
            vars.extend(std::env::vars_os().filter_map(|(k, _)| k.into_string().ok()).filter(|k| k.starts_with(v)));
            let start = debut + brut.len() - v.len();
            let paires = vars.into_iter().map(|n| Pair {
                display: n.clone(),
                replacement: if accolade { format!("{n}}}") } else { n },
            }).collect();
            return Ok((start, paires));
        }

        if fari_ligne {
            // Dans une chaîne Fari : des chemins ; sinon des noms Fari.
            let ouvertes = avant.chars().filter(|&c| c == '"').count() % 2 == 1;
            if ouvertes {
                let debut_chaine = avant.rfind('"').map_or(0, |i| i + 1);
                let m = &avant[debut_chaine..];
                let paires = chemins(m, false, false).into_iter().map(|(c, dir)| Pair {
                    display: c.rsplit('/').next().unwrap_or(&c).to_string() + if dir { "/" } else { "" },
                    replacement: c + if dir { "/" } else { "" },
                }).collect();
                return Ok((debut_chaine, paires));
            }
            let debut_ident = avant.char_indices().rev()
                .find(|(_, c)| !(c.is_alphanumeric() || *c == '_'))
                .map_or(0, |(i, c)| i + c.len_utf8());
            let prefixe = &avant[debut_ident..];
            if prefixe.is_empty() { return Ok((pos, Vec::new())); }
            let apres_point = avant[..debut_ident].ends_with('.');
            if !apres_point {
                noms.extend(etat.fari.keys().filter(|k| k.starts_with(prefixe)).cloned());
                noms.extend(MOTS_CLES.iter().filter(|k| k.starts_with(prefixe)).map(|s| s.to_string()));
                noms.extend(crate::builtins::noms().iter().filter(|k| k.starts_with(prefixe)).map(|s| s.to_string()));
            }
            let paires = noms.into_iter().map(|n| Pair { display: n.clone(), replacement: n }).collect();
            return Ok((debut_ident, paires));
        }

        let commande = position_commande(&avant[..debut]);
        if commande && !mot.contains('/') && !mot.starts_with('~') {
            noms.extend(commandes::NOMS.iter().filter(|n| n.starts_with(&mot)).map(|s| s.to_string()));
            noms.extend(etat.alias.iter().filter(|n| n.starts_with(&mot)).cloned());
            noms.extend(etat.fari.iter().filter(|(n, f)| **f && n.starts_with(&mot)).map(|(n, _)| n.clone()));
            if !mot.is_empty() {
                noms.extend(progs.iter().filter(|n| n.starts_with(&mot)).cloned());
                noms.extend(MOTS_CLES.iter().filter(|n| n.starts_with(&mot)).map(|s| s.to_string()));
            }
            let seul = noms.len() == 1;
            paires = noms.into_iter().map(|n| Pair {
                replacement: proteger(&n, guillemet) + if seul { " " } else { "" },
                display: n,
            }).collect();
            return Ok((debut, paires));
        }

        let premier = aiguillage::premier_mot(line);
        let dossiers_seuls = matches!(premier, "cd" | "pushd" | "rmdir");
        let trouves = chemins(&mot, dossiers_seuls, commande);
        let seul = trouves.len() == 1;
        for (chemin, dir) in trouves {
            let nom = chemin.rsplit('/').next().unwrap_or(&chemin).to_string();
            let mut remplacement = proteger(&chemin, guillemet);
            if dir {
                remplacement.push('/');
            } else if seul {
                if let Some(q) = guillemet { remplacement.push(q); }
                remplacement.push(' ');
            }
            paires.push(Pair { display: nom + if dir { "/" } else { "" }, replacement: remplacement });
        }
        // `~` / `~/` : garder la forme tapée.
        Ok((debut, paires))
    }
}

impl Aide {
    fn genre_sans_emprunt(&self, ligne: &str, etat: &Instantane, progs: &HashSet<String>) -> Genre {
        let (fari, alias, programme) = etat.indices(progs);
        aiguillage::aiguiller(ligne, false, &Indices { fari: &fari, alias: &alias, programme: &programme })
    }
}

// ─── Coloration ──────────────────────────────────────────────────────────────

const VERT: &str = "\x1b[32m";
const ROUGE: &str = "\x1b[31m";
const JAUNE: &str = "\x1b[33m";
const CYAN: &str = "\x1b[36m";
const MAGENTA: &str = "\x1b[35m";
const MOTCLE: &str = "\x1b[1;35m";
const BLEU: &str = "\x1b[34m";
const GRIS: &str = "\x1b[90m";
const FIN: &str = "\x1b[0m";

impl Highlighter for Aide {
    fn highlight<'l>(&self, line: &'l str, _pos: usize) -> Cow<'l, str> {
        if !self.couleurs || line.is_empty() { return Cow::Borrowed(line); }
        let progs = programmes();
        let out = if self.genre(line) == Genre::Commande {
            self.colorer_shell(line, &progs)
        } else {
            self.colorer_fari(line, &progs)
        };
        Cow::Owned(out)
    }

    fn highlight_hint<'h>(&self, hint: &'h str) -> Cow<'h, str> {
        if !self.couleurs { return Cow::Borrowed(hint); }
        Cow::Owned(format!("{GRIS}{hint}{FIN}"))
    }

    fn highlight_char(&self, _line: &str, _pos: usize, _forced: bool) -> bool {
        self.couleurs
    }
}

impl Aide {
    /// Colore une commande : commandes connues en vert, inconnues en rouge,
    /// chaînes, variables, opérateurs et commentaires.
    fn colorer_shell(&self, ligne: &str, progs: &HashSet<String>) -> String {
        let mut out = String::with_capacity(ligne.len() * 2);
        let cs: Vec<(usize, char)> = ligne.char_indices().collect();
        let mut i = 0;
        let mut commande = true;
        while i < cs.len() {
            let (p, c) = cs[i];
            match c {
                ' ' | '\t' => { out.push(c); i += 1; }
                // Ligne suivante (texte collé) : une nouvelle commande.
                '\n' | '\r' => { out.push(c); i += 1; commande = true; }
                '#' if i == 0 || matches!(cs[i - 1].1, ' ' | '\t' | ';' | '|' | '&') => {
                    out.push_str(GRIS);
                    out.push_str(&ligne[p..]);
                    out.push_str(FIN);
                    break;
                }
                '|' | '&' | ';' | '<' | '>' | '(' | ')' => {
                    let mut j = i;
                    while j < cs.len() && matches!(cs[j].1, '|' | '&' | ';' | '<' | '>' | '(' | ')') { j += 1; }
                    let fin = cs.get(j).map_or(ligne.len(), |x| x.0);
                    let op = &ligne[p..fin];
                    out.push_str(MAGENTA);
                    out.push_str(op);
                    out.push_str(FIN);
                    commande = !op.contains(['<', '>']) || op.contains(['|', ';']) || op == "&" || op == "&&";
                    i = j;
                }
                _ => {
                    // Un mot entier, avec ses guillemets et expansions.
                    let debut = i;
                    let mut guillemet: Option<char> = None;
                    let mut j = i;
                    while j < cs.len() {
                        let c = cs[j].1;
                        match guillemet {
                            Some(q) if c == q => guillemet = None,
                            Some(_) => if c == '\\' { j += 1; },
                            None if c == '\'' || c == '"' => guillemet = Some(c),
                            None if c == '\\' => j += 1,
                            None if syntaxe::est_meta(c) => break,
                            None => {}
                        }
                        j += 1;
                    }
                    if j == debut {
                        // Séparateur non prévu : recopié tel quel, pour avancer.
                        out.push(c);
                        i += 1;
                        continue;
                    }
                    let fin = cs.get(j.min(cs.len())).map_or(ligne.len(), |x| x.0);
                    let mot = &ligne[cs[debut].0..fin];
                    if commande && !mot.contains('=') {
                        let nom = deproteger(mot);
                        let connu = self.commande_connue(&nom, progs);
                        out.push_str(if connu { VERT } else { ROUGE });
                        out.push_str(mot);
                        out.push_str(FIN);
                        commande = false;
                    } else {
                        colorer_mot(mot, &mut out);
                    }
                    i = j;
                }
            }
        }
        out
    }

    /// Colore du Fari d'après les jetons du lexer.
    fn colorer_fari(&self, ligne: &str, progs: &HashSet<String>) -> String {
        let toks = lex(ligne);
        let mut out = String::with_capacity(ligne.len() * 2);
        let mut fin_prec = 0;
        for (k, t) in toks.iter().enumerate() {
            if matches!(t.kind, Tok::Eof) || t.start < fin_prec { continue; }
            let entre = &ligne[fin_prec..t.start];
            colorer_blanc(entre, &mut out);
            let texte = &ligne[t.start..t.end];
            match &t.kind {
                Tok::Newline => out.push_str(texte),
                Tok::Shell(cmd) => {
                    out.push_str(MAGENTA);
                    out.push('$');
                    out.push_str(FIN);
                    let reste = &texte[1..];
                    let blancs = &reste[..reste.len() - reste.trim_start().len()];
                    out.push_str(blancs);
                    let _ = cmd;
                    out.push_str(&self.colorer_shell(reste.trim_start(), progs));
                }
                Tok::Capture { .. } => { out.push_str(CYAN); out.push_str(texte); out.push_str(FIN); }
                Tok::Str(_) => { out.push_str(JAUNE); out.push_str(texte); out.push_str(FIN); }
                Tok::Int(_) | Tok::Float(_) | Tok::IntOverflow(_) => { out.push_str(CYAN); out.push_str(texte); out.push_str(FIN); }
                Tok::BadNumber(_) | Tok::Unknown(_) => { out.push_str(ROUGE); out.push_str(texte); out.push_str(FIN); }
                Tok::Ident(w) if MOTS_CLES.contains(&w.as_str())
                    && !matches!(toks.get(k + 1).map(|t| &t.kind), Some(Tok::Arrow | Tok::OpArrow(_))) => {
                    out.push_str(MOTCLE); out.push_str(texte); out.push_str(FIN);
                }
                Tok::Ident(_) if matches!(toks.get(k + 1), Some(n) if n.kind == Tok::LParen && !n.space_before) => {
                    out.push_str(BLEU); out.push_str(texte); out.push_str(FIN);
                }
                Tok::Arrow | Tok::OpArrow(_) => { out.push_str(MAGENTA); out.push_str(texte); out.push_str(FIN); }
                _ => out.push_str(texte),
            }
            fin_prec = t.end;
        }
        colorer_blanc(&ligne[fin_prec.min(ligne.len())..], &mut out);
        out
    }
}

/// Texte entre deux jetons : blancs, ou commentaire.
fn colorer_blanc(s: &str, out: &mut String) {
    match s.find('#') {
        Some(i) => {
            out.push_str(&s[..i]);
            out.push_str(GRIS);
            out.push_str(&s[i..]);
            out.push_str(FIN);
        }
        None => out.push_str(s),
    }
}

/// Argument de commande : chaînes en jaune, expansions en cyan.
fn colorer_mot(mot: &str, out: &mut String) {
    let mut guillemet: Option<char> = None;
    let mut cs = mot.chars().peekable();
    let mut dans_var = false;
    while let Some(c) = cs.next() {
        match (guillemet, c) {
            (None, '\'' | '"') => { guillemet = Some(c); out.push_str(JAUNE); out.push(c); }
            (Some(q), c) if c == q => { out.push(c); out.push_str(FIN); guillemet = None; }
            (Some('\''), c) => out.push(c),
            (_, '$') => {
                out.push_str(CYAN);
                out.push('$');
                dans_var = true;
                if let Some(&o) = cs.peek() {
                    if o == '(' || o == '{' {
                        let ferme = if o == '(' { ')' } else { '}' };
                        let mut niveau = 0;
                        for d in cs.by_ref() {
                            out.push(d);
                            if d == o { niveau += 1; }
                            if d == ferme { niveau -= 1; if niveau == 0 { break; } }
                        }
                        out.push_str(FIN);
                        dans_var = false;
                        if guillemet.is_some() { out.push_str(JAUNE); }
                    }
                }
            }
            (_, c) if dans_var && !(c.is_alphanumeric() || c == '_' || c == '?') => {
                out.push_str(FIN);
                dans_var = false;
                if guillemet.is_some() { out.push_str(JAUNE); }
                out.push(c);
            }
            (_, c) => out.push(c),
        }
    }
    if dans_var || guillemet.is_some() { out.push_str(FIN); }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mot_sous_le_curseur() {
        assert_eq!(mot_courant("ls -la src/ma"), (7, None));
        assert_eq!(mot_courant("cat 'mon fi"), (4, Some('\'')));
        assert_eq!(mot_courant("cat mon\\ fi"), (4, None));
        assert_eq!(mot_courant("ls|gr"), (3, None));
        assert_eq!(mot_courant("A=/us"), (2, None));
    }

    #[test]
    fn protection() {
        assert_eq!(deproteger("mon\\ fichier"), "mon fichier");
        assert_eq!(deproteger("'a b'c"), "a bc");
        assert_eq!(proteger("a b&c", None), "a\\ b\\&c");
        assert_eq!(proteger("l'eau", Some('\'')), "l\\'eau");
    }

    /// Texte collé sur plusieurs lignes : le coloriage se termine et garde
    /// tout le texte (il bouclait sur le saut de ligne).
    #[test]
    fn coloriage_multiligne() {
        let aide = Aide::nouveau(Rc::new(RefCell::new(Instantane::default())), true);
        let progs = HashSet::from(["ls".to_string(), "echo".to_string()]);
        let sans_couleur = |t: &str| {
            let mut out = String::new();
            let mut cs = t.chars().peekable();
            while let Some(c) = cs.next() {
                if c == '\x1b' { for d in cs.by_ref() { if d == 'm' { break; } } } else { out.push(c); }
            }
            out
        };
        for t in ["echo a\necho b", "ls\r\n| wc", "echo 'x\ny' && ls\n", "\n\n", "quet a <- 1\n$ ls\n"] {
            assert_eq!(sans_couleur(&aide.colorer_shell(t, &progs)), t);
            assert_eq!(sans_couleur(&aide.colorer_fari(t, &progs)), t);
            assert_eq!(sans_couleur(&aide.highlight(t, 0)), t);
        }
    }

    #[test]
    fn positions_de_commande() {
        assert!(position_commande(""));
        assert!(position_commande("ls | "));
        assert!(position_commande("a && "));
        assert!(position_commande("sudo "));
        assert!(position_commande("$ "));
        assert!(!position_commande("ls "));
    }
}
