//! `ablint.toml`: which rules run, and with which limits.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use miette::{NamedSource, SourceSpan};
use serde::Deserialize;

use crate::rules::Rule;

/// The file read from the current directory when `--config` names none.
pub const FILE_NAME: &str = "ablint.toml";

#[derive(Debug, thiserror::Error, miette::Diagnostic)]
pub enum Error {
    #[error("cannot read {}", path.display())]
    Read {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("invalid configuration: {message}")]
    Invalid {
        message: String,
        #[source_code]
        text: NamedSource<String>,
        #[label]
        span: Option<SourceSpan>,
    },
}

/// The settings of every rule. A rule the file does not name runs with its default limit.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    #[serde(default)]
    rules: BTreeMap<Rule, Setting>,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(untagged, expecting = "expected true, false or a limit")]
enum Setting {
    Enabled(bool),
    Limit(usize),
}

impl Config {
    /// Reads `path`, or `ablint.toml` here when that is `None`; without either, every rule is on.
    ///
    /// # Errors
    ///
    /// When the file cannot be read, names an unknown rule, or gives a rule a value it cannot take.
    pub fn load(path: Option<&Path>) -> Result<Self, Error> {
        let file = path.unwrap_or(Path::new(FILE_NAME));
        match fs::read_to_string(file) {
            Ok(text) => Self::parse(file, &text),
            Err(error) if path.is_none() && error.kind() == io::ErrorKind::NotFound => {
                Ok(Self::default())
            }
            Err(source) => Err(Error::Read {
                path: file.to_owned(),
                source,
            }),
        }
    }

    fn parse(path: &Path, text: &str) -> Result<Self, Error> {
        let invalid = |message: String, span: Option<SourceSpan>| Error::Invalid {
            message,
            text: NamedSource::new(path.display().to_string(), text.to_owned()),
            span,
        };
        let config: Self = toml::from_str(text)
            .map_err(|error| invalid(error.message().to_owned(), error.span().map(Into::into)))?;
        for (rule, setting) in &config.rules {
            if matches!(setting, Setting::Limit(_)) && rule.default_limit().is_none() {
                return Err(invalid(format!("`{rule}` has no limit to set"), None));
            }
        }
        Ok(config)
    }

    #[must_use]
    pub fn is_enabled(&self, rule: Rule) -> bool {
        !matches!(self.rules.get(&rule), Some(Setting::Enabled(false)))
    }

    /// The largest value `rule` accepts, or `None` when it is off or has no limit.
    #[must_use]
    pub fn limit(&self, rule: Rule) -> Option<usize> {
        match self.rules.get(&rule) {
            Some(Setting::Enabled(false)) => None,
            Some(Setting::Limit(limit)) => Some(*limit),
            Some(Setting::Enabled(true)) | None => rule.default_limit(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Result<Config, String> {
        Config::parse(Path::new(FILE_NAME), text).map_err(|error| error.to_string())
    }

    #[test]
    fn a_rule_left_out_keeps_its_default() {
        let config = parse("[rules]\nnesting-depth = 2\n").unwrap();
        assert_eq!(config.limit(Rule::NestingDepth), Some(2));
        assert_eq!(config.limit(Rule::CognitiveComplexity), Some(15));
        assert!(config.is_enabled(Rule::MutableGlobal));
    }

    #[test]
    fn true_and_false_turn_a_rule_on_and_off() {
        let config = parse(
            "[rules]\nfunction-lines = false\nmutable-global = false\nparameter-count = true\n",
        )
        .unwrap();
        assert_eq!(config.limit(Rule::FunctionLines), None);
        assert!(!config.is_enabled(Rule::MutableGlobal));
        assert_eq!(config.limit(Rule::ParameterCount), Some(6));
    }

    #[test]
    fn rejects_what_would_be_silently_ignored() {
        assert!(
            parse("[rules]\nnesting = 2\n")
                .unwrap_err()
                .contains("nesting")
        );
        assert!(parse("[rule]\n").unwrap_err().contains("rule"));
        assert!(parse("[rules]\nnesting-depth = \"2\"\n").is_err());
        assert!(parse("[rules]\nnesting-depth = -1\n").is_err());
        assert!(
            parse("[rules]\nmutable-global = 3\n")
                .unwrap_err()
                .contains("no limit")
        );
    }
}
