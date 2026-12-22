//! `// ablint: allow <rule>` comments, which exempt the item right below them.

use std::path::PathBuf;

use tree_sitter::Node;

use crate::rules::Rule;
use crate::source::{Source, children, position};

#[derive(Debug, thiserror::Error, miette::Diagnostic)]
#[error("{}:{line}:{column}: {problem}", path.display())]
#[diagnostic(help("write `// ablint: allow <rule>`, with commas between several rules"))]
pub struct Error {
    path: PathBuf,
    line: usize,
    column: usize,
    problem: String,
}

/// Reads every `ablint:` comment in `source`, wherever it is, so that a typo never goes unnoticed.
///
/// # Errors
///
/// When a comment is not of the form above or names an unknown rule.
pub fn validate(source: &Source) -> Result<(), Error> {
    validate_under(source, source.root())
}

fn validate_under(source: &Source, node: Node) -> Result<(), Error> {
    if let Err(problem) = rules_in(source, node) {
        let (line, column) = position(node);
        return Err(Error {
            path: source.path.clone(),
            line,
            column,
            problem,
        });
    }
    children(node)
        .into_iter()
        .try_for_each(|child| validate_under(source, child))
}

/// Whether a comment in the block of comments directly above `item` allows it to break `rule`.
#[must_use]
pub fn is_allowed(source: &Source, item: Node, rule: Rule) -> bool {
    let mut below = item;
    while let Some(comment) = below.prev_sibling() {
        let adjacent = comment.start_position().row + 1 == below.start_position().row;
        // A comment after code, on the same line, is about that code.
        let trails = comment
            .prev_sibling()
            .is_some_and(|before| before.end_position().row == comment.start_position().row);
        if !adjacent || !comment.is_extra() || trails {
            return false;
        }
        if rules_in(source, comment).is_ok_and(|rules| rules.contains(&rule)) {
            return true;
        }
        below = comment;
    }
    false
}

/// The rules that `node` allows breaking: none, unless it is an `ablint:` comment.
fn rules_in(source: &Source, node: Node) -> Result<Vec<Rule>, String> {
    if node.kind() != "comment" {
        return Ok(Vec::new());
    }
    let text = source.text(node).trim_start_matches('/').trim();
    let Some(directive) = text.strip_prefix("ablint:") else {
        return Ok(Vec::new());
    };
    let rules = directive
        .trim_start()
        .strip_prefix("allow ")
        .ok_or("not an `allow` comment")?;
    rules
        .split(',')
        .map(|name| {
            let name = name.trim();
            name.parse().map_err(|_| format!("unknown rule `{name}`"))
        })
        .collect()
}
