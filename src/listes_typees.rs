//! Listes typées (`liste[entier]`, `liste[reel]`, `liste[bool]`,
//! `liste[texte]`) : ce que l'interpréteur et la compilation partagent.
//!
//! Règle (voir Fari.md, « Listes typées ») : **une nouvelle liste naît
//! typée ; une liste qui existe déjà ne change jamais de type.** Là où le
//! programme écrit `liste[T]` (variable, paramètre, valeur par défaut,
//! résultat), une expression qui *crée* une liste la crée de type `T`, en
//! vérifiant chaque élément ; une liste qui existe déjà doit être une
//! `liste[T]`.

use std::sync::atomic::{AtomicBool, Ordering};

use crate::ast::{BinOp, Expr};

/// Une annotation `liste[T]` a-t-elle été lue dans ce processus ? Tant que
/// non, l'interpréteur ne cherche pas de contexte typé (aucun coût pour les
/// programmes sans listes typées).
static VUES: AtomicBool = AtomicBool::new(false);

/// Note qu'une annotation `liste[T]` a été lue (par l'analyseur).
pub fn noter() {
    VUES.store(true, Ordering::Relaxed);
}

/// Une annotation `liste[T]` a-t-elle été lue ?
pub fn vues() -> bool {
    VUES.load(Ordering::Relaxed)
}

/// Fonctions prédéfinies qui rendent toujours une liste neuve.
pub fn fonction_creatrice(nom: &str) -> bool {
    matches!(
        nom,
        "intervalle" | "portee" | "trier" | "sort" | "inverser" | "reverse" | "unique" | "dedoublonner"
            | "diviser" | "split" | "lignes" | "mots"
    )
}

/// Méthodes qui rendent toujours une liste neuve (`l.copier()`,
/// `l.sous_liste(a, b)`, `t.diviser(" ")`, `d.cles()`…).
pub fn methode_creatrice(nom: &str) -> bool {
    matches!(
        nom,
        "copier" | "copy" | "sous_liste" | "slice" | "diviser" | "split" | "lignes" | "mots" | "cles" | "keys"
            | "valeurs" | "values"
    )
}

/// L'expression crée-t-elle une liste neuve (qui naît typée dans un
/// contexte `liste[T]`) ? `predefinie(nom)` : le nom désigne-t-il la
/// fonction prédéfinie, et non une fonction ou une variable du programme ?
pub fn cree_une_liste(e: &Expr, predefinie: &impl Fn(&str) -> bool) -> bool {
    match e {
        Expr::List(_) | Expr::ListComp { .. } | Expr::Slice { .. } => true,
        Expr::BinOp { op: BinOp::Add | BinOp::Mul, .. } => true,
        Expr::Call { name, .. } => fonction_creatrice(name) && predefinie(name),
        Expr::MethodCall { method, .. } => methode_creatrice(method),
        Expr::Ternary { then_val, else_val, .. } => cree_une_liste(then_val, predefinie) || cree_une_liste(else_val, predefinie),
        _ => false,
    }
}

/// Une variable ou un paramètre ainsi annoté garde-t-il son type (chaque
/// affectation vérifiée) ? Les types statiques (`entier`…) et `liste[T]`.
pub fn garde_son_type(annotation: &str) -> bool {
    crate::typage::est_statique(annotation) || fari_commun::types_liste::TypeElement::de_annotation(annotation).is_some()
}
