//! Listes typées (`liste[entier]`, `liste[reel]`, `liste[bool]`,
//! `liste[texte]`, et imbriquées : `liste[liste[entier]]`…) : ce que
//! l'interpréteur et la compilation partagent.
//!
//! Règle (voir Fari.md, « Listes typées ») : **une nouvelle liste naît
//! typée ; une liste qui existe déjà ne change jamais de type.** Les listes
//! qu'une expression *crée* (littéral, compréhension, `+`, `*`, tranche,
//! méthode ou prédéfinie créatrice), à chaque niveau, sont marquées ; quand
//! la valeur arrive à une place typée (variable, paramètre, valeur par
//! défaut ou résultat annotés, `ajouter`, `inserer`, `etendre`, `m[i] <- …`,
//! tranche), elles prennent le type de leur niveau, chaque élément vérifié ;
//! à une place sans type, elles redeviennent sans type. Une liste qui
//! existait déjà doit déjà avoir le bon type.
//!
//! Les dictionnaires typés (`dict[texte, entier]`,
//! `dict[texte, liste[reel]]`…) suivent la même règle. Un dictionnaire typé
//! ne va dans aucun conteneur typé : il ne naît qu'à une place annotée, dont
//! le type est connu avant l'expression, et n'a pas besoin de marque ; les
//! listes que ses valeurs créent, si (aussi avec `d[cle] <- …`,
//! `d.definir(…)` et `d.mettre_a_jour({…})`).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::LazyLock;

use crate::ast::{BinOp, Expr};
use fari_commun::types_liste::TypeConteneur;

/// Une annotation `liste[T]` ou `dict[texte, V]` a-t-elle été lue dans ce
/// processus ? Tant que non, l'interpréteur ne cherche pas de contexte typé
/// (aucun coût pour les programmes sans conteneurs typés).
static VUES: AtomicBool = AtomicBool::new(false);

/// Une annotation dont les éléments sont des listes (`liste[liste[T]]`…,
/// `dict[texte, liste[T]]`) a-t-elle été lue ? Tant que non, aucune liste
/// typée ne peut être dans un conteneur typé : les affectations indexées et
/// les ajouts ne marquent rien.
static IMBRIQUEES: AtomicBool = AtomicBool::new(false);

/// Note que l'annotation d'un conteneur de type `t` a été lue (par
/// l'analyseur).
pub fn noter(t: TypeConteneur) {
    VUES.store(true, Ordering::Relaxed);
    if t.elements().profondeur() > 1 {
        IMBRIQUEES.store(true, Ordering::Relaxed);
    }
}

/// Une annotation `liste[T]` ou `dict[texte, V]` a-t-elle été lue ?
pub fn vues() -> bool {
    VUES.load(Ordering::Relaxed)
}

/// Une annotation dont les éléments sont des listes a-t-elle été lue ?
#[inline]
pub fn imbriquees_vues() -> bool {
    IMBRIQUEES.load(Ordering::Relaxed)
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
/// `l.sous_liste(a, b)`, `t.diviser(" ")`, `d.clefs()`…).
pub fn methode_creatrice(nom: &str) -> bool {
    matches!(
        nom,
        "copier" | "copy" | "sous_liste" | "slice" | "diviser" | "split" | "lignes" | "mots" | "clefs" | "cles"
            | "keys" | "valeurs" | "values"
    )
}

/// Fonctions prédéfinies qui rendent toujours un dictionnaire neuf.
pub fn fonction_creatrice_de_dict(nom: &str) -> bool {
    matches!(
        nom,
        "dict" | "dictionnaire" | "frequences" | "compter_occurrences" | "zip_dict" | "dict_de" | "listes_vers_dict"
            | "pivoter_dict" | "inverser_dict"
    )
}

/// `copie_profonde(u)` : toutes les listes de la copie sont neuves ; à une
/// place typée, elles naissent typées à tous les niveaux (c'est la façon de
/// convertir une liste sans type, voir Fari.md).
pub fn copie_profonde(nom: &str, args: &[Expr]) -> bool {
    matches!(nom, "copie_profonde" | "clone_profond") && args.len() == 1
}

/// L'expression crée-t-elle une liste neuve (qui naît typée dans un
/// contexte `liste[T]`) ? `predefinie(nom)` : le nom désigne-t-il la
/// fonction prédéfinie, et non une fonction ou une variable du programme ?
pub fn cree_une_liste(e: &Expr, predefinie: &impl Fn(&str) -> bool) -> bool {
    match e {
        Expr::List(_) | Expr::ListComp { .. } | Expr::Slice { .. } => true,
        Expr::BinOp { op: BinOp::Add | BinOp::Mul, .. } => true,
        Expr::Call { name, args, .. } => (fonction_creatrice(name) || copie_profonde(name, args)) && predefinie(name),
        Expr::MethodCall { method, .. } => methode_creatrice(method),
        Expr::Ternary { then_val, else_val, .. } => cree_une_liste(then_val, predefinie) || cree_une_liste(else_val, predefinie),
        _ => false,
    }
}

/// L'expression crée-t-elle un dictionnaire neuf (qui naît typé à une place
/// `dict[texte, V]`) ? `predefinie` : comme pour [`cree_une_liste`].
pub fn cree_un_dict(e: &Expr, predefinie: &impl Fn(&str) -> bool) -> bool {
    match e {
        Expr::Dict(_) | Expr::DictComp { .. } => true,
        Expr::Call { name, args, .. } => (fonction_creatrice_de_dict(name) || copie_profonde(name, args)) && predefinie(name),
        Expr::MethodCall { method, .. } => methode_copie(method),
        Expr::Ternary { then_val, else_val, .. } => cree_un_dict(then_val, predefinie) || cree_un_dict(else_val, predefinie),
        _ => false,
    }
}

/// L'expression crée-t-elle un conteneur neuf ?
pub fn cree_un_conteneur(e: &Expr, predefinie: &impl Fn(&str) -> bool) -> bool {
    cree_une_liste(e, predefinie) || cree_un_dict(e, predefinie)
}

/// `u.copier()` : une copie neuve (d'une liste ou d'un dictionnaire).
pub fn methode_copie(nom: &str) -> bool {
    matches!(nom, "copier" | "copy")
}

/// Numéro de l'argument de `d.nom(…)` dont les listes entrent dans le
/// dictionnaire `d` : la valeur de `definir`, le dictionnaire de
/// `mettre_a_jour`.
pub fn argument_entrant_dict(methode: &str) -> Option<usize> {
    match methode {
        "definir" | "set" => Some(1),
        "mettre_a_jour" | "update" => Some(0),
        _ => None,
    }
}

/// Une variable ou un paramètre ainsi annoté garde-t-il son type (chaque
/// affectation vérifiée) ? Les types statiques (`entier`…), `liste[T]` et
/// `dict[texte, V]`.
pub fn garde_son_type(annotation: &str) -> bool {
    crate::typage::est_statique(annotation) || TypeConteneur::de_annotation(annotation).is_some()
}

// ─── Contrôle des marques (réservé aux tests) ─────────────────────────────

/// `FARI_CONTROLE_MARQUES=1` : après chaque instruction terminée et chaque
/// erreur attrapée, l'interpréteur vérifie qu'aucune liste accessible par
/// une variable ne porte la marque des listes en cours de naissance (voir
/// `fari_commun::types_liste::CODE_MARQUE`) ; sinon il s'arrête (code 70).
/// `FARI_CONTROLE_MARQUES=oubli` fait de même mais n'efface jamais les
/// marques : pour éprouver le contrôle lui-même.
static CONTROLE: LazyLock<u8> = LazyLock::new(|| match std::env::var("FARI_CONTROLE_MARQUES").as_deref() {
    Ok("1") => 1,
    Ok("oubli") => 2,
    _ => 0,
});

/// Le contrôle des marques est-il demandé ?
#[inline]
pub fn controle() -> bool {
    *CONTROLE != 0
}

/// Éprouver le contrôle : les marques ne sont jamais effacées.
pub fn controle_oubli() -> bool {
    *CONTROLE == 2
}

/// Première variable (parmi `racines`) d'où l'on atteint une liste marquée.
pub fn variable_marquee<'a>(racines: impl IntoIterator<Item = (&'a str, &'a crate::value::Value)>) -> Option<String> {
    use crate::value::Value;
    let mut vus = std::collections::HashSet::new();
    for (nom, v) in racines {
        let mut pile = vec![v.clone()];
        while let Some(v) = pile.pop() {
            match v {
                Value::List(l) => {
                    if vus.insert(std::sync::Arc::as_ptr(&l.0) as usize) {
                        if l.marquee() {
                            return Some(nom.to_string());
                        }
                        pile.extend(l.elements());
                    }
                }
                Value::Dict(d) => {
                    if vus.insert(std::sync::Arc::as_ptr(&d.0) as usize) {
                        pile.extend(d.0.verrou().values().cloned());
                    }
                }
                Value::Set(crate::value::FariSet(d)) => {
                    if vus.insert(std::sync::Arc::as_ptr(&d) as *const u8 as usize) {
                        pile.extend(d.lock().map(|d| d.values().cloned().collect::<Vec<_>>()).unwrap_or_default());
                    }
                }
                Value::Instance(i) => {
                    if vus.insert(std::sync::Arc::as_ptr(&i.attrs) as *const u8 as usize) {
                        pile.extend(i.attrs.lock().map(|a| a.values().cloned().collect::<Vec<_>>()).unwrap_or_default());
                    }
                }
                Value::Func(f) => {
                    if vus.insert(std::sync::Arc::as_ptr(&f) as *const u8 as usize) {
                        pile.extend(f.captured.values().cloned());
                    }
                }
                Value::Queue(q) => {
                    if vus.insert(std::sync::Arc::as_ptr(&q.0) as *const u8 as usize) {
                        pile.extend(q.0.lock().map(|q| q.iter().cloned().collect::<Vec<_>>()).unwrap_or_default());
                    }
                }
                Value::Stack(p) => {
                    if vus.insert(std::sync::Arc::as_ptr(&p.0) as *const u8 as usize) {
                        pile.extend(p.0.lock().map(|p| p.clone()).unwrap_or_default());
                    }
                }
                Value::Cellule(c) if vus.insert(std::sync::Arc::as_ptr(&c) as *const u8 as usize) => {
                    pile.extend(c.lock().map(|v| v.clone()).ok());
                }
                _ => {}
            }
        }
    }
    None
}
