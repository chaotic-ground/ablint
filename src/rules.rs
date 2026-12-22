//! The rules and what breaks them.

use std::fmt;
use std::path::{Path, PathBuf};

use strum::{Display, EnumIter, IntoEnumIterator};

use crate::metrics::{Metrics, measure};
use crate::source::Source;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Display, EnumIter)]
#[strum(serialize_all = "kebab-case")]
pub enum Rule {
    CognitiveComplexity,
    NestingDepth,
    FunctionLines,
    ParameterCount,
}

impl Rule {
    /// The largest value the rule accepts.
    #[must_use]
    pub fn limit(self) -> usize {
        match self {
            Self::CognitiveComplexity => 15,
            Self::NestingDepth => 4,
            Self::FunctionLines => 50,
            Self::ParameterCount => 6,
        }
    }

    fn value(self, metrics: &Metrics) -> usize {
        match self {
            Self::CognitiveComplexity => metrics.complexity,
            Self::NestingDepth => metrics.nesting,
            Self::FunctionLines => metrics.lines,
            Self::ParameterCount => metrics.parameters,
        }
    }

    fn message(self, name: &str, value: usize, limit: usize) -> String {
        match self {
            Self::CognitiveComplexity => {
                format!("`{name}` has a cognitive complexity of {value}, over {limit}")
            }
            Self::NestingDepth => format!("`{name}` nests {value} levels deep, over {limit}"),
            Self::FunctionLines => format!("`{name}` is {value} lines long, over {limit}"),
            Self::ParameterCount => format!("`{name}` takes {value} parameters, over {limit}"),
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

/// What in `source` breaks a rule, in the order it appears.
#[must_use]
pub fn check(source: &Source) -> Vec<Finding> {
    measure(source)
        .iter()
        .flat_map(|metrics| Rule::iter().filter_map(|rule| over(&source.path, metrics, rule)))
        .collect()
}

fn over(path: &Path, metrics: &Metrics, rule: Rule) -> Option<Finding> {
    let (value, limit) = (rule.value(metrics), rule.limit());
    (value > limit).then(|| Finding {
        path: path.to_owned(),
        line: metrics.line,
        column: metrics.column,
        rule,
        message: rule.message(&metrics.name, value, limit),
    })
}
