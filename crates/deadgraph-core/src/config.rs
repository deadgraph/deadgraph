//! Configuration file (`deadgraph.json`, JSON with comments). SPEC section 10.

use crate::error::Error;
use crate::issue::{Code, Confidence, Severity};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RuleSetting {
    Error,
    Warn,
    Off,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkspaceOverride {
    #[serde(default)]
    pub rules: BTreeMap<String, RuleSetting>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConfigFile {
    #[serde(rename = "$schema", default)]
    pub schema: Option<String>,
    #[serde(default)]
    pub entry: Vec<String>,
    #[serde(default)]
    pub project: Vec<String>,
    #[serde(default)]
    pub ignore: Vec<String>,
    #[serde(default)]
    pub ignore_dependencies: Vec<String>,
    #[serde(default)]
    pub ignore_exports: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    pub rules: BTreeMap<String, RuleSetting>,
    #[serde(default)]
    pub frameworks: BTreeMap<String, serde_json::Value>,
    #[serde(default)]
    pub min_confidence: Option<String>,
    #[serde(default)]
    pub production: bool,
    #[serde(default = "yes")]
    pub auto_entries: bool,
    #[serde(default)]
    pub workspaces: BTreeMap<String, WorkspaceOverride>,
}

fn yes() -> bool {
    true
}

/// Resolved settings used by the analysis.
#[derive(Debug, Clone)]
pub struct Config {
    pub file: ConfigFile,
    pub min_confidence: Confidence,
    pub nest_mode: NestMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NestMode {
    Auto,
    On,
    Off,
}

pub fn default_rule(code: Code) -> Severity {
    match code {
        Code::UnnecessaryExport | Code::TestOnly => Severity::Warn,
        _ => Severity::Error,
    }
}

impl Config {
    /// Load from a path. Missing file returns defaults when `explicit` is false.
    pub fn load(path: &Path, explicit: bool) -> Result<Config, Error> {
        let file = match std::fs::read_to_string(path) {
            Ok(text) => {
                let value = crate::jsonc::parse(&text)
                    .map_err(|e| Error::Config(format!("{}: {e}", path.display())))?;
                serde_json::from_value::<ConfigFile>(value)
                    .map_err(|e| Error::Config(format!("{}: {e}", path.display())))?
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound && !explicit => ConfigFile {
                auto_entries: true,
                ..Default::default()
            },
            Err(e) => return Err(Error::Config(format!("{}: {e}", path.display()))),
        };
        Config::from_file(file)
    }

    pub fn from_file(file: ConfigFile) -> Result<Config, Error> {
        let min_confidence = match file.min_confidence.as_deref() {
            None => Confidence::Medium,
            Some(s) => Confidence::parse(s).ok_or_else(|| {
                Error::Config(format!(
                    "minConfidence must be high, medium or low, got {s:?}"
                ))
            })?,
        };
        let nest_mode = match file.frameworks.get("nestjs") {
            None => NestMode::Auto,
            Some(serde_json::Value::Bool(true)) => NestMode::On,
            Some(serde_json::Value::Bool(false)) => NestMode::Off,
            Some(serde_json::Value::String(s)) if s == "auto" => NestMode::Auto,
            Some(other) => {
                return Err(Error::Config(format!(
                    "frameworks.nestjs: unsupported value {other}"
                )));
            }
        };
        for key in file.frameworks.keys() {
            if key != "nestjs" {
                return Err(Error::Config(format!(
                    "frameworks.{key}: unknown framework"
                )));
            }
        }
        // A misspelled code would otherwise be ignored without a word.
        for key in file
            .rules
            .keys()
            .chain(file.workspaces.values().flat_map(|w| w.rules.keys()))
        {
            if crate::issue::Code::parse(key).is_none() {
                return Err(Error::Config(format!("rules.{key}: unknown issue code")));
            }
        }
        Ok(Config {
            file,
            min_confidence,
            nest_mode,
        })
    }

    /// Severity for a code, or None when the rule is off. Workspace overrides
    /// apply to files under `workspace_dir`, and win over top-level rules.
    pub fn severity(
        &self,
        code: Code,
        package_dir: Option<&str>,
        workspace_key_dirs: &BTreeMap<String, String>,
    ) -> Option<Severity> {
        let mut setting = self.file.rules.get(code.as_str()).copied();
        if let Some(dir) = package_dir {
            for (key, ov) in &self.file.workspaces {
                let key_dir = workspace_key_dirs
                    .get(key)
                    .map(String::as_str)
                    .unwrap_or(key.as_str());
                if key_dir == dir
                    && let Some(s) = ov.rules.get(code.as_str())
                {
                    setting = Some(*s);
                }
            }
        }
        match setting {
            Some(RuleSetting::Off) => None,
            Some(RuleSetting::Error) => Some(Severity::Error),
            Some(RuleSetting::Warn) => Some(Severity::Warn),
            None => Some(default_rule(code)),
        }
    }
}

#[cfg(test)]
mod schema_tests {
    use crate::issue::Code;

    /// The schema's list of rule keys must be exactly the issue codes.
    #[test]
    fn schema_lists_every_issue_code() {
        let text = include_str!("../../../schemas/deadgraph.schema.json");
        let schema: serde_json::Value = serde_json::from_str(text).unwrap();
        let listed: Vec<String> = schema["properties"]["rules"]["propertyNames"]["enum"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_string())
            .collect();
        let mut expected: Vec<String> = Code::ALL.iter().map(|c| c.as_str().to_string()).collect();
        let mut listed = listed;
        expected.sort();
        listed.sort();
        assert_eq!(listed, expected);
    }
}
