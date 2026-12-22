//! The rules and what breaks them.

use std::fmt;
use std::path::PathBuf;

use serde::Deserialize;
use strum::{Display, EnumIter, EnumString, IntoEnumIterator};
use tree_sitter::Node;

use crate::allow;
use crate::config::Config;
use crate::metrics::{Metrics, measure};
use crate::source::{Source, children, position};

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Display, EnumIter, EnumString, Deserialize,
)]
#[serde(rename_all = "kebab-case")]
#[strum(serialize_all = "kebab-case")]
pub enum Rule {
    CognitiveComplexity,
    NestingDepth,
    FunctionLines,
    ParameterCount,
    MutableGlobal,
}

impl Rule {
    /// The largest value the rule accepts unless `ablint.toml` sets another; `None` when the
    /// rule does not measure anything.
    #[must_use]
    pub fn default_limit(self) -> Option<usize> {
        match self {
            Self::CognitiveComplexity => Some(15),
            Self::NestingDepth => Some(4),
            Self::FunctionLines => Some(50),
            Self::ParameterCount => Some(6),
            Self::MutableGlobal => None,
        }
    }
}

/// A place in a file that breaks a rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub path: PathBuf,
    pub line: usize,
    pub column: usize,
    pub rule: Rule,
    pub message: String,
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let path = self.path.display();
        let (line, column) = (self.line, self.column);
        write!(
            f,
            "{path}:{line}:{column}: {} [{}]",
            self.message, self.rule
        )
    }
}

/// What in `source` breaks a rule that `config` leaves on, in the order it appears.
///
/// # Errors
///
/// When an `ablint:` comment is malformed.
pub fn check(source: &Source, config: &Config) -> Result<Vec<Finding>, allow::Error> {
    allow::validate(source)?;
    let mut findings = Vec::new();
    for item in children(source.root()) {
        let broken = match measure(source, item) {
            Some(metrics) => over_limits(&metrics, config),
            None => mutable_global(source, item, config).into_iter().collect(),
        };
        let (line, column) = position(item);
        findings.extend(
            broken
                .into_iter()
                .filter(|(rule, _)| !allow::is_allowed(source, item, *rule))
                .map(|(rule, message)| Finding {
                    path: source.path.clone(),
                    line,
                    column,
                    rule,
                    message,
                }),
        );
    }
    Ok(findings)
}

fn over_limits(metrics: &Metrics, config: &Config) -> Vec<(Rule, String)> {
    let name = &metrics.name;
    Rule::iter()
        .filter_map(|rule| {
            let limit = config.limit(rule)?;
            let (value, message) = match rule {
                Rule::CognitiveComplexity => {
                    let value = metrics.complexity;
                    (value, format!("has a cognitive complexity of {value}"))
                }
                Rule::NestingDepth => {
                    let value = metrics.nesting;
                    (value, format!("nests {value} levels deep"))
                }
                Rule::FunctionLines => (metrics.lines, format!("is {} lines long", metrics.lines)),
                Rule::ParameterCount => {
                    let value = metrics.parameters;
                    (value, format!("takes {value} parameters"))
                }
                Rule::MutableGlobal => return None,
            };
            (value > limit).then(|| (rule, format!("`{name}` {message}, over {limit}")))
        })
        .collect()
}

/// A `let` outside every function, which any function in the file can change.
fn mutable_global(source: &Source, item: Node, config: &Config) -> Option<(Rule, String)> {
    let rule = Rule::MutableGlobal;
    let is_let = matches!(item.kind(), "variable_init" | "variable_init_destruct")
        && children(item).iter().any(|child| child.kind() == "let");
    if !is_let || !config.is_enabled(rule) {
        return None;
    }
    let names: Vec<_> = children(item)
        .into_iter()
        .take_while(|child| child.kind() != "=")
        .filter(|child| child.kind() == "variable")
        .map(|child| format!("`{}`", source.text(child)))
        .collect();
    let message = format!("{} can be changed from any function", names.join(", "));
    Some((rule, message))
}
