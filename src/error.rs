use std::fmt;

#[derive(Debug, Clone)]
pub struct FariError {
    pub message: String,
    pub line: Option<usize>,
    pub file: Option<String>,
}

impl FariError {
    pub fn new(msg: impl Into<String>) -> Self {
        FariError { message: msg.into(), line: None, file: None }
    }
    pub fn at(msg: impl Into<String>, line: usize) -> Self {
        FariError { message: msg.into(), line: Some(line), file: None }
    }
    pub fn with_file(mut self, file: &str) -> Self {
        self.file = Some(file.to_string());
        self
    }
}

impl fmt::Display for FariError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let loc_file = self.file.as_deref().map(|s| format!("[{}] ", s)).unwrap_or_default();
        let loc_line = self.line.map(|n| format!("Ligne {} — ", n)).unwrap_or_default();
        write!(f, "✦ Sagrament rompu — {}{}{}", loc_file, loc_line, self.message)
    }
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
