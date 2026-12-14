use std::fmt;

/// A source error with a one-based location and an English message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    /// The one-based source line.
    pub line: usize,
    /// The one-based source column, counted in Unicode characters.
    pub column: usize,
    /// The error message.
    pub message: String,
}

impl Diagnostic {
    /// Creates a diagnostic at the given one-based source line and column.
    pub fn new(line: usize, column: usize, message: impl Into<String>) -> Self {
        Self {
            line,
            column,
            message: message.into(),
        }
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}: {}", self.line, self.column, self.message)
    }
}

impl std::error::Error for Diagnostic {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_source_location_and_message() {
        let diagnostic = Diagnostic::new(2, 4, "unknown body");
        let error: &dyn std::error::Error = &diagnostic;
        assert_eq!(error.to_string(), "2:4: unknown body");
    }
}
