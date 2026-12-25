//! Validation messages and the outcome of parsing a module document.

use std::fmt;

use crate::protocol::ModuleDefinition;

/// One validation message for a module source file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    /// Path within the module document, empty at the root.
    pub path: String,
    /// Human-readable explanation.
    pub message: String,
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.path.is_empty() {
            formatter.write_str(&self.message)
        } else {
            write!(formatter, "{}: {}", self.path, self.message)
        }
    }
}

/// Outcome of parsing and validating a module document.
#[derive(Debug, Clone)]
pub struct ModuleParseResult {
    /// Parsed module when there are no errors.
    pub module: Option<ModuleDefinition>,
    /// Validation errors that prevent use of the module.
    pub errors: Vec<Diagnostic>,
    /// Validation warnings that do not prevent use of the module.
    pub warnings: Vec<Diagnostic>,
}

impl ModuleParseResult {
    /// Returns true when the module is usable.
    #[must_use]
    pub const fn is_valid(&self) -> bool {
        self.module.is_some() && self.errors.is_empty()
    }
}

#[derive(Debug, Default)]
pub struct Diagnostics {
    pub(crate) errors: Vec<Diagnostic>,
    pub(crate) warnings: Vec<Diagnostic>,
}

impl Diagnostics {
    pub(crate) fn error(&mut self, path: impl Into<String>, message: impl Into<String>) {
        self.errors.push(Diagnostic {
            path: path.into(),
            message: message.into(),
        });
    }

    pub(crate) fn warning(&mut self, path: impl Into<String>, message: impl Into<String>) {
        self.warnings.push(Diagnostic {
            path: path.into(),
            message: message.into(),
        });
    }
}
