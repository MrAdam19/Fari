use std::fmt;

#[derive(Debug, Clone)]
pub struct FariError {
    pub message: String,
    pub line: Option<usize>,
    pub file: Option<String>,
    pub hint: Option<String>,
}

impl FariError {
    pub fn new(msg: impl Into<String>) -> Self {
        FariError { message: msg.into(), line: None, file: None, hint: None }
    }
    pub fn at(msg: impl Into<String>, line: usize) -> Self {
        FariError { message: msg.into(), line: Some(line), file: None, hint: None }
    }
    /// Ajoute la ligne si l'erreur n'en a pas encore (et si `line > 0`).
    pub fn with_line(mut self, line: usize) -> Self {
        if self.line.is_none() && line > 0 { self.line = Some(line); }
        self
    }
    pub fn with_file(mut self, file: &str) -> Self {
        self.file = Some(file.to_string());
        self
    }
    /// Comme `with_file`, mais garde le fichier déjà connu (une erreur venue
    /// d'un module importé nomme ce module, pas le script appelant).
    pub fn with_file_si_absent(self, file: &str) -> Self {
        if self.file.is_some() { self } else { self.with_file(file) }
    }
    pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }
}

impl fmt::Display for FariError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let loc_file = self.file.as_deref().map(|s| format!("[{}] ", s)).unwrap_or_default();
        let loc_line = self.line.filter(|n| *n > 0).map(|n| format!("Ligne {} — ", n)).unwrap_or_default();
        write!(f, "✦ Sagrament rompu — {}{}{}", loc_file, loc_line, self.message)?;
        if let Some(h) = &self.hint {
            write!(f, "\n  ↳ Vouliez-vous dire « {} » ?", h)?;
        }
        Ok(())
    }
}

/// Cherche, parmi `candidates`, le nom le plus proche de `target` (typo probable).
/// Renvoie `None` si rien n'est assez proche pour être une suggestion utile
/// (calcul de `fari-commun`, le même dans les programmes compilés).
pub fn suggest<'a, I: IntoIterator<Item = &'a str>>(target: &str, candidates: I) -> Option<String> {
    fari_commun::suggestion::suggerer(target, candidates)
}

/// Ce que disent, ailleurs que sous Linux, les parties de Fari qui parlent au
/// noyau Linux (manettes, ALSA, ports série). L'appelant nomme la partie.
pub(crate) fn pas_disponible() -> String {
    let systeme = match std::env::consts::OS {
        "macos" => "macOS",
        "windows" => "Windows",
        autre => autre,
    };
    format!("pas disponible sur ce système ({systeme}), seulement sous Linux")
}

/// Erreur [`pas_disponible`] ailleurs que sous Linux ; rien sous Linux.
pub(crate) fn linux_seulement() -> Result<(), String> {
    if cfg!(target_os = "linux") { Ok(()) } else { Err(pas_disponible()) }
}

impl std::error::Error for FariError {}

pub type FariResult<T> = Result<T, FariError>;

// Control-flow signals (not real errors)
#[derive(Debug)]
pub enum Signal {
    Return(crate::value::Value),
    Break,
    Continue,
}
