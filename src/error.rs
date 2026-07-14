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
    pub fn with_file(mut self, file: &str) -> Self {
        self.file = Some(file.to_string());
        self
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

/// Distance de Levenshtein (édition) entre deux chaînes — utilisée pour les
/// suggestions « vouliez-vous dire… ? » sur les noms inconnus.
fn levenshtein(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let (la, lb) = (a.len(), b.len());
    if la == 0 { return lb; }
    if lb == 0 { return la; }
    let mut dp = vec![vec![0usize; lb + 1]; la + 1];
    for i in 0..=la { dp[i][0] = i; }
    for j in 0..=lb { dp[0][j] = j; }
    for i in 1..=la {
        for j in 1..=lb {
            let cost = if a[i - 1] == b[j - 1] { 0 } else { 1 };
            dp[i][j] = (dp[i - 1][j] + 1)
                .min(dp[i][j - 1] + 1)
                .min(dp[i - 1][j - 1] + cost);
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
    let mut best: Option<(usize, &str)> = None;
    for c in candidates {
        if c == target { continue; }
        let d = levenshtein(target, c);
        if d <= threshold && best.map_or(true, |(bd, _)| d < bd) {
            best = Some((d, c));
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
