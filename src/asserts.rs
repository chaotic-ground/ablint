//! Finding assertions whose failure a test ignores.

use tree_sitter::Node;

use crate::source::{Source, children};

const NAMES: [&str; 2] = ["assert", "assert_eq"];

/// The statements in `test` blocks that call an assertion of `std/test` and drop its failure,
/// each with what is wrong. Elsewhere, the compiler refuses such a call.
#[must_use]
pub fn unchecked(source: &Source) -> Vec<(Node<'_>, String)> {
    let items = children(source.root());
    let names = imported(source, &items);
    let mut found = Vec::new();
    for item in items {
        if item.kind() == "test_block" {
            visit(source, item, &names, &mut found);
        }
    }
    found
}

/// The assertions that `items` import from `std/test`.
fn imported(source: &Source, items: &[Node]) -> Vec<&'static str> {
    let is_std = |item: &Node| {
        item.kind() == "import_statement"
            && item
                .child_by_field_name("path")
                .is_some_and(|path| source.text(path) == "\"std/test\"")
    };
    let parts: Vec<_> = items
        .iter()
        .filter(|item| is_std(item))
        .flat_map(|item| children(*item))
        .map(|part| source.text(part))
        .collect();
    NAMES
        .into_iter()
        .filter(|name| parts.iter().any(|part| *part == "*" || part == name))
        .collect()
}

fn visit<'a>(source: &Source, node: Node<'a>, names: &[&str], found: &mut Vec<(Node<'a>, String)>) {
    if node.kind() == "command_modifier_block" && is_trusted(source, node) {
        return;
    }
    if let Some(name) = dropped_call(source, node).filter(|name| names.contains(name)) {
        let message = format!("`{name}` without `?` fails the test only when it runs last");
        found.push((node, message));
    }
    for child in children(node) {
        visit(source, child, names, found);
    }
}

/// The function `statement` calls, if it does nothing else and ignores failure without saying so.
fn dropped_call<'a>(source: &'a Source, statement: Node) -> Option<&'a str> {
    let is_handled = statement.child_by_field_name("handler").is_some();
    if statement.kind() != "expression_statement" || is_handled {
        return None;
    }
    let call = statement.child(0)?;
    let propagates = children(call)
        .iter()
        .any(|part| part.kind() == "handler_propagation");
    if call.kind() != "function_call" || propagates || is_trusted(source, call) {
        return None;
    }
    call.child_by_field_name("name")
        .map(|name| source.text(name))
}

/// Whether `trust`, or its old name `unsafe`, modifies `node`.
fn is_trusted(source: &Source, node: Node) -> bool {
    children(node)
        .into_iter()
        .filter(|child| child.kind() == "command_modifier")
        .flat_map(children)
        .any(|word| matches!(source.text(word), "trust" | "unsafe"))
}
