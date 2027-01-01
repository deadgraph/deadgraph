use serde::{Deserialize, Serialize};
use std::fmt;

/// Issue codes from SPEC section 3, in the table's order. The order is
/// used as a sort key in reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Code {
    UnusedFile,
    UnusedExport,
    UnnecessaryExport,
    UnusedTypeExport,
    TestOnly,
    UnusedDependency,
    UnlistedDependency,
    UnresolvedImport,
    NestUnusedProvider,
    NestUnusedModuleExport,
}

impl Code {
    pub const ALL: [Code; 10] = [
        Code::UnusedFile,
        Code::UnusedExport,
        Code::UnnecessaryExport,
        Code::UnusedTypeExport,
        Code::TestOnly,
        Code::UnusedDependency,
        Code::UnlistedDependency,
        Code::UnresolvedImport,
        Code::NestUnusedProvider,
        Code::NestUnusedModuleExport,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Code::UnusedFile => "unused-file",
            Code::UnusedExport => "unused-export",
            Code::UnnecessaryExport => "unnecessary-export",
            Code::UnusedTypeExport => "unused-type-export",
            Code::TestOnly => "test-only",
            Code::UnusedDependency => "unused-dependency",
            Code::UnlistedDependency => "unlisted-dependency",
            Code::UnresolvedImport => "unresolved-import",
            Code::NestUnusedProvider => "nest-unused-provider",
            Code::NestUnusedModuleExport => "nest-unused-module-export",
        }
    }

    pub fn parse(s: &str) -> Option<Code> {
        Code::ALL.iter().copied().find(|c| c.as_str() == s)
    }
}

impl fmt::Display for Code {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// SPEC section 3. Higher is more certain.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Confidence {
    Low,
    Medium,
    High,
}

impl Confidence {
    pub fn as_str(self) -> &'static str {
        match self {
            Confidence::High => "high",
            Confidence::Medium => "medium",
            Confidence::Low => "low",
        }
    }

    pub fn parse(s: &str) -> Option<Confidence> {
        match s {
            "high" => Some(Confidence::High),
            "medium" => Some(Confidence::Medium),
            "low" => Some(Confidence::Low),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warn,
}

impl Severity {
    pub fn as_str(self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warn => "warn",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issue {
    pub code: Code,
    pub severity: Severity,
    pub confidence: Confidence,
    /// Project-relative path with `/` separators.
    pub file: String,
    pub line: u32,
    pub col: u32,
    pub end_line: u32,
    pub symbol: Option<String>,
    pub reason: String,
    /// Short reason tag for the agent format, such as `near-dynamic-import`.
    pub tag: Option<&'static str>,
    /// Another symbol that depends on this one, shown as `X < Y` in the agent format.
    pub related: Option<String>,
}

impl Issue {
    pub fn new(code: Code, file: &str, reason: impl Into<String>) -> Self {
        Issue {
            code,
            severity: Severity::Error,
            confidence: Confidence::High,
            file: file.to_string(),
            line: 0,
            col: 0,
            end_line: 0,
            symbol: None,
            reason: reason.into(),
            tag: None,
            related: None,
        }
    }

    /// Stable identity used by baselines: code, path and symbol, with no line
    /// number (SPEC section 10).
    pub fn fingerprint(&self) -> (String, String, String) {
        (
            self.code.as_str().to_string(),
            self.file.clone(),
            self.symbol.clone().unwrap_or_default(),
        )
    }
}
