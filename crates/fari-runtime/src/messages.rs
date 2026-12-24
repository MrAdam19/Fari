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
