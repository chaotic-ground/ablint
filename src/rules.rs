//! The rules and what breaks them.

use std::fmt;
use std::path::PathBuf;

use serde::Deserialize;
use strum::{Display, EnumIter, EnumString, IntoEnumIterator};
use tree_sitter::Node;

use crate::allow;
use crate::asserts;
use crate::config::Config;
use crate::imports;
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
    UncheckedAssert,
    DuplicateImport,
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
            Self::MutableGlobal | Self::UncheckedAssert | Self::DuplicateImport => None,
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

impl Finding {
    fn new(source: &Source, node: Node, rule: Rule, message: String) -> Self {
        let (line, column) = position(node);
        Self {
            path: source.path.clone(),
            line,
            column,
            rule,
            message,
        }
    }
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

/// What in `sources` breaks a rule that `config` leaves on, file by file, in the order it appears.
///
/// # Errors
///
/// When an `ablint:` comment is malformed.
pub fn check(sources: &[Source], config: &Config) -> Result<Vec<Finding>, allow::Error> {
    let mut findings = Vec::new();
    for source in sources {
        allow::validate(source)?;
        findings.extend(check_alone(source, config));
    }
    let rule = Rule::DuplicateImport;
    if config.is_enabled(rule) {
        let duplicates = imports::duplicates(sources).into_iter();
        findings.extend(
            duplicates
                .filter(|found| !allow::is_allowed(found.source, found.import, rule))
                .map(|found| Finding::new(found.source, found.import, rule, found.message)),
        );
    }
    findings.sort_by(|a, b| (&a.path, a.line, a.column).cmp(&(&b.path, b.line, b.column)));
    Ok(findings)
}

/// What breaks the rules that need no other file.
fn check_alone(source: &Source, config: &Config) -> Vec<Finding> {
    let mut broken = Vec::new();
    for item in children(source.root()) {
        match measure(source, item) {
            Some(metrics) => {
                let over = over_limits(&metrics, config).into_iter();
                broken.extend(over.map(|(rule, message)| (item, rule, message)));
            }
            None => broken.extend(mutable_global(source, item, config)),
        }
    }
    if config.is_enabled(Rule::UncheckedAssert) {
        let asserts = asserts::unchecked(source).into_iter();
        broken.extend(asserts.map(|(node, message)| (node, Rule::UncheckedAssert, message)));
    }
    broken
        .into_iter()
        .filter(|(node, rule, _)| !allow::is_allowed(source, *node, *rule))
        .map(|(node, rule, message)| Finding::new(source, node, rule, message))
        .collect()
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
                Rule::MutableGlobal | Rule::UncheckedAssert | Rule::DuplicateImport => return None,
            };
            (value > limit).then(|| (rule, format!("`{name}` {message}, over {limit}")))
        })
        .collect()
}

/// A `let` outside every function, which any function in the file can change.
fn mutable_global<'a>(
    source: &'a Source,
    item: Node<'a>,
    config: &Config,
) -> Option<(Node<'a>, Rule, String)> {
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
    Some((item, rule, message))
}
