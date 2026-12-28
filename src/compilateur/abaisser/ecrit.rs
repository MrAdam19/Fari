//! Sans runtime : une expression du programme, récrite en Fari pour le
//! message qui la refuse (« quet n: entier <- scores["ana"] »).

use crate::ast::{BinOp, Expr, UnOp};
use crate::compilateur::modules;

/// Au-delà, le message donne un exemple au lieu du code du programme.
const LONGUEUR_MAX: usize = 60;

/// `e` comme le fichier numéro `fichier` pourrait l'écrire ; `None` si elle
/// est trop longue ou trop compliquée pour un message.
pub(super) fn ecrire(e: &Expr, fichier: usize) -> Option<String> {
    court(calcul(e, fichier)?)
}

/// `obj[index]`.
pub(super) fn ecrire_index(obj: &Expr, index: &Expr, fichier: usize) -> Option<String> {
    court(format!("{}[{}]", terme(obj, fichier)?, calcul(index, fichier)?))
}

/// Le calcul `e`, où « `lue` » s'écrit `nom` ; `None` si elle n'en est pas
/// un terme.
pub(super) fn ecrire_calcul_avec(e: &Expr, lue: &str, nom: &str, fichier: usize) -> Option<String> {
    let Expr::BinOp { left, op, right } = e else { return None };
    let (a, b) = (terme(left, fichier)?, terme(right, fichier)?);
    if a != lue && b != lue {
        return None;
    }
    let remplacer = |t: String| if t == lue { nom.to_string() } else { t };
    court(format!("{} {} {}", remplacer(a), signe(op)?, remplacer(b)))
}

fn court(t: String) -> Option<String> {
    (t.chars().count() <= LONGUEUR_MAX).then_some(t)
}

/// Un terme, son opposé, ou un seul calcul entre deux termes (sans
/// parenthèses à placer).
fn calcul(e: &Expr, fichier: usize) -> Option<String> {
    match e {
        Expr::Int(n) => Some(n.to_string()),
        Expr::BinOp { left, op, right } | Expr::EntierBin { left, op, right } => {
            Some(format!("{} {} {}", terme(left, fichier)?, signe(op)?, terme(right, fichier)?))
        }
        Expr::UnaryOp { op: UnOp::Neg, expr } | Expr::EntierNeg(expr) => Some(format!("-{}", terme(expr, fichier)?)),
        _ => terme(e, fichier),
    }
}

fn terme(e: &Expr, fichier: usize) -> Option<String> {
    match e {
        Expr::Int(n) if *n >= 0 => Some(n.to_string()),
        Expr::Str(s) if !s.contains(|c: char| c.is_control() || matches!(c, '"' | '\\' | '{' | '}')) => Some(format!("\"{s}\"")),
        Expr::Ident(n) => modules::nom_dans_le_fichier(n, fichier).map(str::to_string),
        Expr::Index { obj, index } => ecrire_index(obj, index, fichier),
        Expr::MethodCall { obj, method, args, .. } => Some(format!("{}.{method}({})", terme(obj, fichier)?, arguments(args, fichier)?)),
        // Les noms en « # » sont ceux des appels créés par le parseur.
        Expr::Call { name, args, .. } if !name.starts_with('#') => {
            Some(format!("{}({})", modules::nom_dans_le_fichier(name, fichier)?, arguments(args, fichier)?))
        }
        _ => None,
    }
}

fn arguments(args: &[Expr], fichier: usize) -> Option<String> {
    Some(args.iter().map(|a| calcul(a, fichier)).collect::<Option<Vec<_>>>()?.join(", "))
}

fn signe(op: &BinOp) -> Option<&'static str> {
    Some(match op {
        BinOp::Add => "+",
        BinOp::Sub => "-",
        BinOp::Mul => "*",
        BinOp::Div => "/",
        BinOp::FloorDiv => "//",
        BinOp::Mod => "%",
        BinOp::Pow => "**",
        _ => return None,
    })
}
