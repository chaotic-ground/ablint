//! Reading and parsing an Amber file.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use tree_sitter::{Node, Parser, Tree};

#[derive(Debug, thiserror::Error, miette::Diagnostic)]
pub enum Error {
    #[error("cannot read {}", path.display())]
    Read {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("{}:{line}:{column}: syntax error", path.display())]
    #[diagnostic(help("`amber check` explains what is wrong"))]
    Syntax {
        path: PathBuf,
        line: usize,
        column: usize,
    },
}

/// A parsed Amber file.
pub struct Source {
    pub path: PathBuf,
    text: String,
    tree: Tree,
}

impl Source {
    /// # Errors
    ///
    /// When the file cannot be read or is not valid Amber.
    pub fn read(path: &Path) -> Result<Self, Error> {
        let text = fs::read_to_string(path).map_err(|source| Error::Read {
            path: path.to_owned(),
            source,
        })?;
        Self::parse(path, text)
    }

    /// # Errors
    ///
    /// When `text` is not valid Amber.
    ///
    /// # Panics
    ///
    /// Never: the grammar is built in and parsing is not cancelled.
    pub fn parse(path: &Path, text: String) -> Result<Self, Error> {
        let mut parser = Parser::new();
        parser
            .set_language(&tree_sitter_amber::language())
            .expect("the bundled Amber grammar is compatible with tree-sitter");
        let tree = parser.parse(&text, None).expect("parsing is not cancelled");
        if let Some(error) = first_error(tree.root_node()) {
            let (line, column) = position(error);
            return Err(Error::Syntax {
                path: path.to_owned(),
                line,
                column,
            });
        }
        Ok(Self {
            path: path.to_owned(),
            text,
            tree,
        })
    }

    #[must_use]
    pub fn root(&self) -> Node<'_> {
        self.tree.root_node()
    }

    #[must_use]
    pub fn text(&self, node: Node) -> &str {
        &self.text[node.byte_range()]
    }
}

/// The 1-based line and column, in bytes, where `node` starts.
#[must_use]
pub fn position(node: Node) -> (usize, usize) {
    let start = node.start_position();
    (start.row + 1, start.column + 1)
}

/// The direct children of `node`.
#[must_use]
pub fn children(node: Node<'_>) -> Vec<Node<'_>> {
    node.children(&mut node.walk()).collect()
}

fn first_error(node: Node<'_>) -> Option<Node<'_>> {
    if !node.has_error() {
        return None;
    }
    if node.is_error() || node.is_missing() {
        return Some(node);
    }
    children(node).into_iter().find_map(first_error)
}
