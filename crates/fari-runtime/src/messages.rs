//! Messages d'erreur communs à la runtime et à l'interpréteur (qui les
//! emprunte pour le sous-ensemble typé) : les deux modes disent la même chose.

/// Sortie standard fermée (`programme | head`) : arrêt silencieux, code 141.
pub const SORTIE_FERMEE: &str = "Sortie standard fermée (tuyau rompu).";

pub const CESSAR_HORS_BOUCLE: &str = "'cessar' en dehors d'une boucle.";
pub const AVANT_HORS_BOUCLE: &str = "'avant' en dehors d'une boucle.";

/// Ligne d'erreur affichée sur la sortie d'erreur (`FariError` de l'interpréteur).
pub fn rapport(fichier: Option<&str>, ligne: Option<u64>, message: &str) -> String {
    let fichier = fichier.map(|f| format!("[{f}] ")).unwrap_or_default();
    let ligne = ligne.filter(|n| *n > 0).map(|n| format!("Ligne {n} — ")).unwrap_or_default();
    format!("✦ Sagrament rompu — {fichier}{ligne}{message}")
}

/// Où une valeur doit avoir un type donné.
#[derive(Clone, Copy, Debug)]
pub enum Lieu<'a> {
    /// Argument d'un paramètre annoté.
    Parametre { fonction: &'a str, parametre: &'a str },
    /// Variable typée (`quet x: entier <- …`).
    Variable { nom: &'a str },
    /// Résultat d'une fonction typée (`savir f() rend entier`).
    Retour { fonction: &'a str },
    /// Valeur par défaut d'un paramètre annoté (`savir f(n: entier <- …)`).
    Defaut { fonction: &'a str, parametre: &'a str },
}

/// Valeur d'un mauvais type. `recu` : nom du type reçu, `valeur` : son affichage.
pub fn mauvais_type(lieu: Lieu, attendu: &str, recu: &str, valeur: &str) -> String {
    match lieu {
        Lieu::Parametre { fonction, parametre } => format!(
            "'{fonction}' : argument '{parametre}' — type '{attendu}' attendu, reçu '{recu}' (valeur : {valeur})."),
        Lieu::Variable { nom } => format!(
            "Variable '{nom}' : type '{attendu}' attendu, reçu '{recu}' (valeur : {valeur})."),
        Lieu::Retour { fonction } => format!(
            "'{fonction}' doit rendre '{attendu}', a rendu '{recu}' (valeur : {valeur})."),
        Lieu::Defaut { fonction, parametre } => format!(
            "'{fonction}' : valeur par défaut de '{parametre}' — type '{attendu}' attendu, reçu '{recu}' (valeur : {valeur})."),
    }
}

/// Entier sans limite là où un entier typé (64 bits) est attendu.
pub fn entier_trop_grand(lieu: Lieu, valeur: &str) -> String {
    match lieu {
        Lieu::Parametre { fonction, parametre } => format!(
            "'{fonction}' : argument '{parametre}' — entier de 64 bits attendu, reçu un entier trop grand (valeur : {valeur})."),
        Lieu::Variable { nom } => format!(
            "Variable '{nom}' : entier de 64 bits attendu, reçu un entier trop grand (valeur : {valeur})."),
        Lieu::Retour { fonction } => format!(
            "'{fonction}' doit rendre un entier de 64 bits, a rendu un entier trop grand (valeur : {valeur})."),
        Lieu::Defaut { fonction, parametre } => format!(
            "'{fonction}' : valeur par défaut de '{parametre}' — entier de 64 bits attendu, reçu un entier trop grand (valeur : {valeur})."),
    }
}

/// Où une liste typée (`liste[entier]`…) refuse un élément.
#[derive(Clone, Copy, Debug)]
pub enum OuElement<'a> {
    /// Élément numéro `n` (à partir de 1) d'une liste née à cet endroit
    /// (`quet l: liste[entier] <- [1, "a"]`).
    Lieu(Lieu<'a>, usize),
    /// Ajout par une méthode (« ajouter », « inserer », « etendre »).
    Methode(&'a str),
    /// `l[i] <- v` ; l'indice tel qu'affiché.
    Index(&'a str),
    /// Affectation de tranche (`l[a..b] <- …`).
    Tranche,
    /// Opération entre listes (`+`).
    Operation(&'a str),
}

fn debut_element(ou: OuElement, type_liste: &str) -> String {
    match ou {
        OuElement::Lieu(Lieu::Variable { nom }, n) => format!("Variable '{nom}' : élément {n}"),
        OuElement::Lieu(Lieu::Parametre { fonction, parametre }, n) => format!("'{fonction}' : argument '{parametre}', élément {n}"),
        OuElement::Lieu(Lieu::Retour { fonction }, n) => format!("'{fonction}' doit rendre 'liste[{type_liste}]' : élément {n}"),
        OuElement::Lieu(Lieu::Defaut { fonction, parametre }, n) => format!("'{fonction}' : valeur par défaut de '{parametre}', élément {n}"),
        OuElement::Methode(m) => format!("{m}(): élément de liste[{type_liste}]"),
        OuElement::Index(i) => format!("Index {i} : élément de liste[{type_liste}]"),
        OuElement::Tranche => format!("Tranche : élément de liste[{type_liste}]"),
        OuElement::Operation(op) => format!("Opération '{op}' : élément de liste[{type_liste}]"),
    }
}

/// Élément d'un autre type que celui d'une liste typée. `type_liste` : le
/// type des éléments (`entier`…), `recu` : nom du type reçu, `valeur` : son
/// affichage.
pub fn element_mauvais_type(ou: OuElement, type_liste: &str, recu: &str, valeur: &str) -> String {
    format!("{} — type '{type_liste}' attendu, reçu '{recu}' (valeur : {valeur}).", debut_element(ou, type_liste))
}

/// Entier sans limite proposé à une `liste[entier]` (64 bits).
pub fn element_trop_grand(ou: OuElement, valeur: &str) -> String {
    format!("{} — entier de 64 bits attendu, reçu un entier trop grand (valeur : {valeur}).", debut_element(ou, "entier"))
}

/// `+` entre deux listes typées de types différents (`a`, `b` : leurs
/// annotations, `liste[entier]`…).
pub fn listes_incompatibles(op: &str, a: &str, b: &str) -> String {
    format!("Opération '{op}' invalide entre {a} et {b}")
}
