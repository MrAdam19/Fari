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

/// Où un conteneur typé (`liste[entier]`, `liste[liste[entier]]`,
/// `dict[texte, reel]`…) refuse un élément ou une valeur.
#[derive(Clone, Copy, Debug)]
pub enum OuElement<'a> {
    /// Dans un conteneur neuf arrivé à cet endroit
    /// (`quet l: liste[entier] <- [1, "a"]`) : le chemin commence par le
    /// numéro de l'élément dans cette liste (ou la clé de la valeur).
    Lieu(Lieu<'a>),
    /// Ajout par une méthode (« ajouter », « inserer », « etendre »,
    /// « definir »…) ou une prédéfinie.
    Methode(&'a str),
    /// `l[i] <- v` ; l'indice tel qu'affiché.
    Index(&'a str),
    /// `d[cle] <- v` ; la clé.
    Cle(&'a str),
    /// Affectation de tranche (`l[a..b] <- …`).
    Tranche,
    /// Opération entre listes (`+`).
    Operation(&'a str),
}

/// Ce qui mène, de conteneur en conteneur, à l'élément refusé : du plus
/// extérieur au plus intérieur. Chaîné sur la pile pendant le parcours
/// d'une valeur, il ne coûte rien tant qu'aucun élément n'est refusé.
#[derive(Clone, Copy, Debug)]
pub enum Chemin<'a> {
    Racine,
    /// Élément d'une liste : son numéro (à partir de 1).
    Dans(&'a Chemin<'a>, usize),
    /// Valeur d'un dictionnaire : sa clé.
    Cle(&'a Chemin<'a>, &'a str),
}

impl Chemin<'_> {
    /// Les pas (« élément 2 », « clé 'a' »), du plus extérieur au plus
    /// intérieur.
    fn pas(&self) -> Vec<String> {
        let mut pas = Vec::new();
        let mut c = self;
        loop {
            c = match c {
                Chemin::Racine => break,
                Chemin::Dans(parent, i) => {
                    pas.push(format!("élément {i}"));
                    parent
                }
                Chemin::Cle(parent, cle) => {
                    pas.push(format!("clé '{cle}'"));
                    parent
                }
            };
        }
        pas.reverse();
        pas
    }
}

/// Début d'un message d'élément refusé. `conteneur` : annotation de la
/// liste ou du dictionnaire qui reçoit à cet endroit
/// (`liste[liste[entier]]`, `dict[texte, reel]`).
fn debut_element(ou: OuElement, conteneur: &str, chemin: &Chemin) -> String {
    let pas = chemin.pas();
    let suite = pas.join(", ");
    let puis: String = pas.iter().map(|p| format!(", {p}")).collect();
    let quoi = if conteneur.starts_with("dict") { "valeur" } else { "élément" };
    match ou {
        OuElement::Lieu(Lieu::Variable { nom }) => format!("Variable '{nom}' : {suite}"),
        OuElement::Lieu(Lieu::Parametre { fonction, parametre }) => format!("'{fonction}' : argument '{parametre}', {suite}"),
        OuElement::Lieu(Lieu::Retour { fonction }) => format!("'{fonction}' doit rendre '{conteneur}' : {suite}"),
        OuElement::Lieu(Lieu::Defaut { fonction, parametre }) => format!("'{fonction}' : valeur par défaut de '{parametre}', {suite}"),
        OuElement::Methode(m) => format!("{m}(): {quoi} de {conteneur}{puis}"),
        OuElement::Index(i) => format!("Index {i} : {quoi} de {conteneur}{puis}"),
        OuElement::Cle(c) => format!("Clé '{c}' : {quoi} de {conteneur}{puis}"),
        OuElement::Tranche => format!("Tranche : {quoi} de {conteneur}{puis}"),
        OuElement::Operation(op) => format!("Opération '{op}' : {quoi} de {conteneur}{puis}"),
    }
}

/// Élément (ou valeur) d'un autre type que celui attendu par un conteneur
/// typé. `conteneur` : annotation de celui qui reçoit à l'endroit `ou` ; `chemin` : où est
/// l'élément, à partir de là ; `attendu` : son type (`entier`,
/// `liste[entier]`…) ; `recu` : nom du type reçu ; `valeur` : son affichage.
pub fn element_mauvais_type(ou: OuElement, conteneur: &str, chemin: &Chemin, attendu: &str, recu: &str, valeur: &str) -> String {
    format!("{} — type '{attendu}' attendu, reçu '{recu}' (valeur : {valeur}).", debut_element(ou, conteneur, chemin))
}

/// Clé qui n'est pas un texte, donnée à un dictionnaire typé (`dict` : son
/// annotation). `recu` : nom du type de la clé ; `valeur` : son affichage.
pub fn cle_pas_texte(dict: &str, recu: &str, valeur: &str) -> String {
    format!("Clé de {dict} — type 'texte' attendu, reçu '{recu}' (valeur : {valeur}).")
}

/// Borne ou pas d'une boucle typée (`de i: entier <- …`) qui n'est pas un
/// entier : là, aucune conversion (`1.9`, `"3"`).
pub fn borne_mauvais_type(borne: Borne, recu: &str, valeur: &str) -> String {
    format!("{} — type 'entier' attendu, reçu '{recu}' (valeur : {valeur}).", borne.nom())
}

/// Borne ou pas d'une boucle typée au-delà de 64 bits.
pub fn borne_trop_grande(borne: Borne, valeur: &str) -> String {
    format!("{} — entier de 64 bits attendu, reçu un entier trop grand (valeur : {valeur}).", borne.nom())
}

/// Ce qui règle une boucle `de … jusques a …`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Borne {
    Debut,
    Fin,
    Pas,
}

impl Borne {
    fn nom(self) -> &'static str {
        match self {
            Borne::Debut => "Début du 'de'",
            Borne::Fin => "Fin du 'de'",
            Borne::Pas => "Pas du 'de'",
        }
    }

    /// Sans annotation : la borne ne se convertit pas en entier.
    pub fn pas_un_entier(self) -> &'static str {
        match self {
            Borne::Debut => "Début du 'de' doit être un entier.",
            Borne::Fin => "Fin du 'de' doit être un entier.",
            Borne::Pas => "Le pas doit être un entier.",
        }
    }
}

/// Entier sans limite proposé à un conteneur d'entiers (64 bits).
pub fn element_trop_grand(ou: OuElement, conteneur: &str, chemin: &Chemin, valeur: &str) -> String {
    format!("{} — entier de 64 bits attendu, reçu un entier trop grand (valeur : {valeur}).", debut_element(ou, conteneur, chemin))
}

/// `+` entre deux listes typées de types différents (`a`, `b` : leurs
/// annotations, `liste[entier]`…).
pub fn listes_incompatibles(op: &str, a: &str, b: &str) -> String {
    format!("Opération '{op}' invalide entre {a} et {b}")
}
