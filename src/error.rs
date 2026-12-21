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

/// Distance d'édition (Levenshtein, inversions de voisines comprises) entre deux chaînes — utilisée pour les
/// suggestions « vouliez-vous dire… ? » sur les noms inconnus.
fn levenshtein(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let (la, lb) = (a.len(), b.len());
    if la == 0 { return lb; }
    if lb == 0 { return la; }
    let mut dp = vec![vec![0usize; lb + 1]; la + 1];
    for (i, ligne) in dp.iter_mut().enumerate() { ligne[0] = i; }
    for (j, case) in dp[0].iter_mut().enumerate() { *case = j; }
    for i in 1..=la {
        for j in 1..=lb {
            let cost = if a[i - 1] == b[j - 1] { 0 } else { 1 };
            dp[i][j] = (dp[i - 1][j] + 1)
                .min(dp[i][j - 1] + 1)
                .min(dp[i - 1][j - 1] + cost);
            // Deux lettres voisines inversées (`gti` → `git`) : une seule faute.
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                dp[i][j] = dp[i][j].min(dp[i - 2][j - 2] + 1);
            }
        }
    }
    dp[la][lb]
}

fn suggestion_threshold(len: usize) -> usize {
    match len {
        0..=3 => 1,
        4..=6 => 2,
        _ => 3,
    }
}

/// Cherche, parmi `candidates`, le nom le plus proche de `target` (typo probable).
/// Renvoie `None` si rien n'est assez proche pour être une suggestion utile.
pub fn suggest<'a, I: IntoIterator<Item = &'a str>>(target: &str, candidates: I) -> Option<String> {
    let threshold = suggestion_threshold(target.chars().count());
    let first = target.chars().next();
    // À distance égale : même première lettre d'abord, puis l'ordre alphabétique
    // (résultat stable, quel que soit l'ordre des candidats).
    let mut best: Option<((usize, bool, &str), &str)> = None;
    for c in candidates {
        if c == target { continue; }
        let d = levenshtein(target, c);
        let key = (d, c.chars().next() != first, c);
        if d <= threshold && best.is_none_or(|(bk, _)| key < bk) {
            best = Some((key, c));
        }
    }
    best.map(|(_, s)| s.to_string())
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
