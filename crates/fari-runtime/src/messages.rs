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

/// Où une liste typée (`liste[entier]`, `liste[liste[entier]]`…) refuse un
/// élément.
#[derive(Clone, Copy, Debug)]
pub enum OuElement<'a> {
    /// Dans une liste neuve arrivée à cet endroit
    /// (`quet l: liste[entier] <- [1, "a"]`) : le chemin commence par le
    /// numéro de l'élément dans cette liste.
    Lieu(Lieu<'a>),
    /// Ajout par une méthode (« ajouter », « inserer », « etendre »).
    Methode(&'a str),
    /// `l[i] <- v` ; l'indice tel qu'affiché.
    Index(&'a str),
    /// Affectation de tranche (`l[a..b] <- …`).
    Tranche,
    /// Opération entre listes (`+`).
    Operation(&'a str),
}

/// Numéros (à partir de 1) qui mènent, de liste en liste, à l'élément
/// refusé : du plus extérieur au plus intérieur. Chaîné sur la pile pendant
/// le parcours d'une valeur, il ne coûte rien tant qu'aucun élément n'est
/// refusé.
#[derive(Clone, Copy, Debug)]
pub enum Chemin<'a> {
    Racine,
    Dans(&'a Chemin<'a>, usize),
}

impl Chemin<'_> {
    /// Numéros, du plus extérieur au plus intérieur.
    pub fn numeros(&self) -> Vec<usize> {
        let mut n = Vec::new();
        let mut c = self;
        while let Chemin::Dans(parent, i) = c {
            n.push(*i);
            c = parent;
        }
        n.reverse();
        n
    }
}

/// Début d'un message d'élément refusé. `liste` : annotation de la liste
/// qui reçoit à cet endroit (`liste[liste[entier]]`).
fn debut_element(ou: OuElement, liste: &str, chemin: &Chemin) -> String {
    let numeros = chemin.numeros();
    let suite = |n: &[usize]| n.iter().map(|i| format!("élément {i}")).collect::<Vec<_>>().join(", ");
    let puis = |n: &[usize]| n.iter().map(|i| format!(", élément {i}")).collect::<String>();
    match ou {
        OuElement::Lieu(Lieu::Variable { nom }) => format!("Variable '{nom}' : {}", suite(&numeros)),
        OuElement::Lieu(Lieu::Parametre { fonction, parametre }) => format!("'{fonction}' : argument '{parametre}', {}", suite(&numeros)),
        OuElement::Lieu(Lieu::Retour { fonction }) => format!("'{fonction}' doit rendre '{liste}' : {}", suite(&numeros)),
        OuElement::Lieu(Lieu::Defaut { fonction, parametre }) => format!("'{fonction}' : valeur par défaut de '{parametre}', {}", suite(&numeros)),
        OuElement::Methode(m) => format!("{m}(): élément de {liste}{}", puis(&numeros)),
        OuElement::Index(i) => format!("Index {i} : élément de {liste}{}", puis(&numeros)),
        OuElement::Tranche => format!("Tranche : élément de {liste}{}", puis(&numeros)),
        OuElement::Operation(op) => format!("Opération '{op}' : élément de {liste}{}", puis(&numeros)),
    }
}

/// Élément d'un autre type que celui attendu par une liste typée. `liste` :
/// annotation de la liste qui reçoit à l'endroit `ou` ; `chemin` : où est
/// l'élément, à partir de là ; `attendu` : son type (`entier`,
/// `liste[entier]`…) ; `recu` : nom du type reçu ; `valeur` : son affichage.
pub fn element_mauvais_type(ou: OuElement, liste: &str, chemin: &Chemin, attendu: &str, recu: &str, valeur: &str) -> String {
    format!("{} — type '{attendu}' attendu, reçu '{recu}' (valeur : {valeur}).", debut_element(ou, liste, chemin))
}

/// Entier sans limite proposé à une liste d'entiers (64 bits).
pub fn element_trop_grand(ou: OuElement, liste: &str, chemin: &Chemin, valeur: &str) -> String {
    format!("{} — entier de 64 bits attendu, reçu un entier trop grand (valeur : {valeur}).", debut_element(ou, liste, chemin))
}

/// `+` entre deux listes typées de types différents (`a`, `b` : leurs
/// annotations, `liste[entier]`…).
pub fn listes_incompatibles(op: &str, a: &str, b: &str) -> String {
    format!("Opération '{op}' invalide entre {a} et {b}")
}
