//! Aiguillage : une ligne tapée dans le shell est-elle du Fari ou une commande ?
//!
//! Dans l'ordre :
//!
//! 1. `$…` est toujours du Fari (`$ cmd` y est une instruction) ;
//! 2. un chemin (`./prog`, `/bin/ls`, `~/x`) ou `NOM=valeur` est une commande ;
//! 3. un mot-clé Fari (`quet`, `si`, `savir`…), une affectation `x <- …` ou un
//!    appel collé `f(…)` sont du Fari ;
//! 4. un alias ou une commande interne est une commande ;
//! 5. une fonction Fari suivie d'arguments (ou seule) est une commande
//!    (`salut Adam`) ; une autre variable Fari est du Fari (`x`, `x + 1`) ;
//! 6. un programme du `PATH` est une commande ;
//! 7. sinon : dans un bloc Fari, du Fari ; seul, un mot inconnu est une
//!    commande introuvable ; le reste est du Fari s'il se lit comme tel.

use super::{commandes, syntaxe};
use crate::lexer::{is_command, lex, Tok, Token};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Genre {
    Fari,
    Commande,
}

/// Mots qui ouvrent une instruction Fari ou en font partie, et littéraux.
pub const MOTS_CLES: &[&str] = &[
    "quet", "que", "soit", "dist", "dire", "si", "altresi", "in", "por", "de", "savir", "archet",
    "selon", "cas", "autrement", "sinon", "defaut", "assaier", "finalement", "en", "returnar",
    "rendre", "lever", "cessar", "avant", "global", "partout", "querre", "ci", "fin", "nouveau",
    "vrai", "faux", "nul", "VRAI", "FAUX", "NOIENT", "nulz", "non",
];

/// Ce que le shell sait des noms, pour aiguiller.
pub struct Indices<'a> {
    /// `Some(est_fonction)` si le nom est une variable Fari.
    pub fari: &'a dyn Fn(&str) -> Option<bool>,
    pub alias: &'a dyn Fn(&str) -> bool,
    pub programme: &'a dyn Fn(&str) -> bool,
}

/// Premier mot de la ligne au sens du shell (jusqu'à un blanc ou un opérateur).
pub fn premier_mot(ligne: &str) -> &str {
    let t = ligne.trim_start();
    let fin = t.find(syntaxe::est_meta).unwrap_or(t.len());
    &t[..fin]
}

pub fn aiguiller(ligne: &str, dans_bloc: bool, ind: &Indices) -> Genre {
    let t = ligne.trim();
    if t.is_empty() || t.starts_with('#') || t.starts_with('$') { return Genre::Fari; }
    let mot = premier_mot(t);
    if mot == "!" || mot.starts_with(['/', '~']) || mot.starts_with("./") || mot.starts_with("../") {
        return Genre::Commande;
    }
    if let Some((nom, _)) = mot.split_once('=') {
        if syntaxe::est_nom(nom) && nom.is_ascii() { return Genre::Commande; }
    }
    let toks = lex(t);
    let Some(premier) = toks.first() else { return Genre::Fari };
    let Tok::Ident(w) = &premier.kind else { return Genre::Fari };
    let suivant: Option<&Token> = toks.get(1);
    let suivant_k = suivant.map(|s| &s.kind);

    if MOTS_CLES.contains(&w.as_str()) { return Genre::Fari; }
    if is_command(w, &t[premier.end..]) { return Genre::Fari; }
    if matches!(suivant_k, Some(Tok::Arrow | Tok::OpArrow(_))) { return Genre::Fari; }
    if matches!(suivant_k, Some(Tok::LParen)) && suivant.is_some_and(|s| !s.space_before) { return Genre::Fari; }

    // Le mot du shell est exactement l'identifiant (pas `python3.11`, `a-b`).
    if mot == w {
        if (ind.alias)(w) || commandes::trouver(w).is_some() { return Genre::Commande; }
        match (ind.fari)(w) {
            Some(true) => {
                let style_commande = match suivant {
                    None => true,
                    Some(s) => matches!(s.kind, Tok::Newline | Tok::Eof)
                        || (s.space_before && matches!(s.kind,
                            Tok::Ident(_) | Tok::Str(_) | Tok::Int(_) | Tok::Float(_) | Tok::BadNumber(_)
                            | Tok::Exact(_) | Tok::Minus | Tok::Dot | Tok::Slash | Tok::Unknown(_)
                            // `f || g`, `f | tr` : tuyaux du shell, pas valeur absolue.
                            | Tok::Barre | Tok::Bang)),
                };
                return if style_commande { Genre::Commande } else { Genre::Fari };
            }
            Some(false) => return Genre::Fari,
            None => {}
        }
    }
    if (ind.programme)(mot) { return Genre::Commande; }
    if dans_bloc { return Genre::Fari; }
    // Mot inconnu seul : « commande introuvable » plutôt que « variable inconnue ».
    let seul = toks.iter().skip(1).all(|t| matches!(t.kind, Tok::Newline | Tok::Eof));
    if seul && mot == w { return Genre::Commande; }
    if crate::parser::parse(t).is_ok() { Genre::Fari } else { Genre::Commande }
}

/// Dans un bloc Fari tapé sur plusieurs lignes, la ligne `ligne` commence-t-elle
/// une nouvelle instruction après `avant` (et non la suite d'une expression) ?
pub fn nouvelle_instruction(avant: &str, ligne: &str) -> bool {
    if ligne.trim().is_empty() { return false; }
    let source = format!("{avant}\n{ligne}");
    let debut = avant.len() + 1;
    let toks = lex(&source);
    let Some(i) = toks.iter().position(|t| t.start >= debut && !matches!(t.kind, Tok::Newline | Tok::Eof)) else {
        return false;
    };
    i == 0 || matches!(toks[i - 1].kind, Tok::Newline)
}

/// Prépare un bloc Fari tapé sur plusieurs lignes : les lignes qui sont des
/// commandes deviennent des instructions `$ …`.
pub fn preparer_bloc(texte: &str, ind: &Indices) -> String {
    let mut out = String::new();
    for (i, ligne) in texte.split('\n').enumerate() {
        if i > 0 {
            if nouvelle_instruction(&out, ligne) && aiguiller(ligne, true, ind) == Genre::Commande {
                let retrait = &ligne[..ligne.len() - ligne.trim_start().len()];
                out.push('\n');
                out.push_str(retrait);
                out.push_str("$ ");
                out.push_str(ligne.trim_start());
                continue;
            }
            out.push('\n');
        }
        out.push_str(ligne);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn avec<R>(f: impl FnOnce(&Indices) -> R) -> R {
        let fari = |n: &str| match n {
            "x" | "liste" => Some(false),
            "salut" => Some(true),
            _ => None,
        };
        let alias = |n: &str| n == "ll";
        let programme = |n: &str| matches!(n, "ls" | "git" | "grep" | "cargo" | "python3.11");
        f(&Indices { fari: &fari, alias: &alias, programme: &programme })
    }

    fn g(ligne: &str) -> Genre {
        avec(|ind| aiguiller(ligne, false, ind))
    }

    #[test]
    fn commandes() {
        for l in ["ls", "ls -la", "git status", "ll", "cd /tmp", "./prog", "/bin/ls", "~/bin/x", "A=1 cargo run",
                  "echo $x", "salut Adam", "salut", "cargo build --release", "python3.11 x.py", "gti status", "sl",
                  "export A=1", "ls | grep x", "grep -r \"x\" .", "! grep x f"] {
            assert_eq!(g(l), Genre::Commande, "{l}");
        }
    }

    #[test]
    fn fari() {
        for l in ["quet n <- 3", "x", "x + 1", "dist \"a\"", "2 + 3", "\"abc\".majuscules()", "[1, 2]", "f(2)",
                  "salut(\"Adam\")", "liste.ajouter(3)", "si x > 2: dist x", "savir f(x): x * 2", "$ ls", "y <- 4",
                  "por cadhuna f in liste:", "ci fine", "vrai", "# commentaire", "", "inconnu + 1", "aide()"] {
            assert_eq!(g(l), Genre::Fari, "{l}");
        }
    }

    #[test]
    fn blocs() {
        avec(|ind| {
            let b = preparer_bloc("de i <- 1 jusques a 3\n    ls -la\n    dist i\n    git status\nci fine", ind);
            assert_eq!(b, "de i <- 1 jusques a 3\n    $ ls -la\n    dist i\n    $ git status\nci fine");
            // Suite d'une expression ouverte : jamais une commande.
            let b = preparer_bloc("quet l <- [\n    ls,\n    2]", ind);
            assert_eq!(b, "quet l <- [\n    ls,\n    2]");
            // Mot inconnu dans un bloc : du Fari (variable définie plus haut).
            let b = preparer_bloc("si vrai\n    total\nci fine", ind);
            assert_eq!(b, "si vrai\n    total\nci fine");
        });
    }
}
