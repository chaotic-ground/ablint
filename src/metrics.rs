//! Measuring how hard a function is to follow.

use tree_sitter::Node;

use crate::source::{Source, children, position};

/// The measurements of one function or `main` block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Metrics {
    pub name: String,
    pub line: usize,
    pub column: usize,
    /// The cognitive complexity; the README lists what counts.
    pub complexity: usize,
    /// How many branches, loops and handler blocks the most nested code is inside.
    pub nesting: usize,
    pub lines: usize,
    pub parameters: usize,
}

/// Measures every function and `main` block in `source`, in order. `test` blocks are left out:
/// a long list of assertions is easy to follow.
#[must_use]
pub fn measure(source: &Source) -> Vec<Metrics> {
    children(source.root())
        .into_iter()
        .filter_map(|node| {
            let name = match node.kind() {
                "function_definition" => source.text(node.child_by_field_name("name")?),
                "main_block" => "main",
                _ => return None,
            };
            let (line, column) = position(node);
            let mut counter = Counter {
                source,
                complexity: 0,
                nesting: 0,
            };
            counter.visit(node, 0);
            Some(Metrics {
                name: name.to_owned(),
                line,
                column,
                complexity: counter.complexity,
                nesting: counter.nesting,
                lines: node.end_position().row - node.start_position().row + 1,
                parameters: node
                    .child_by_field_name("parameters")
                    .map_or(0, |list| count(list, "function_parameter_list_item")),
            })
        })
        .collect()
}

fn count(node: Node, kind: &str) -> usize {
    children(node)
        .iter()
        .filter(|child| child.kind() == kind)
        .count()
}

struct Counter<'a> {
    source: &'a Source,
    complexity: usize,
    nesting: usize,
}

impl Counter<'_> {
    fn visit(&mut self, node: Node, depth: usize) {
        self.nesting = self.nesting.max(depth);
        match node.kind() {
            "if_cond" => {
                self.complexity += 1 + depth;
                self.visit_if(node, depth);
            }
            // Its branches read like `if … else if … else`, so nesting counts once for all of them.
            "if_chain" => {
                self.complexity += depth + count(node, "block");
                self.visit_blocks(node, depth);
            }
            "loop_infinite" | "for_loop" | "while_loop" => {
                self.complexity += 1 + depth;
                self.visit_blocks(node, depth);
            }
            "if_ternary" | "handler" => {
                self.complexity += 1 + depth;
                self.visit_children(node, depth + 1);
            }
            "keyword_binop" => {
                if !self.continues_run(node) {
                    self.complexity += 1;
                }
                self.visit_children(node, depth);
            }
            _ => self.visit_children(node, depth),
        }
    }

    fn visit_children(&mut self, node: Node, depth: usize) {
        for child in children(node) {
            self.visit(child, depth);
        }
    }

    /// Visits the children of `node`, with its blocks one level deeper than its conditions.
    fn visit_blocks(&mut self, node: Node, depth: usize) {
        for child in children(node) {
            self.visit(child, depth + usize::from(child.kind() == "block"));
        }
    }

    /// Visits the parts of an `if`, whose own increment the caller has added.
    fn visit_if(&mut self, node: Node, depth: usize) {
        let alternative = node.child_by_field_name("alternative");
        for child in children(node) {
            if Some(child) != alternative {
                self.visit(child, depth + usize::from(child.kind() == "block"));
                continue;
            }
            self.complexity += 1;
            // Amber has no `else if`; an `if` alone in an `else` stands for one.
            match only_if(child) {
                Some(nested) => self.visit_if(nested, depth),
                None => self.visit(child, depth + 1),
            }
        }
    }

    /// Whether `node` is part of a run of one operator, such as the first `and` of `a and b and c`.
    fn continues_run(&self, node: Node) -> bool {
        let operator = |node: Node| {
            node.child_by_field_name("operator")
                .map(|operator| self.source.text(operator))
        };
        node.parent().is_some_and(|parent| {
            parent.kind() == "keyword_binop" && operator(parent) == operator(node)
        })
    }
}

/// The `if` that is the only statement of `block`.
fn only_if(block: Node<'_>) -> Option<Node<'_>> {
    let mut statements = children(block)
        .into_iter()
        .filter(|child| child.is_named() && !child.is_extra());
    let first = statements.next()?;
    (first.kind() == "if_cond" && statements.next().is_none()).then_some(first)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    fn measure_text(text: &str) -> Vec<Metrics> {
        measure(&Source::parse(Path::new("test.ab"), text.to_owned()).unwrap())
    }

    /// The complexity and nesting of a function with `body`.
    fn of(body: &str) -> (usize, usize) {
        let metrics = measure_text(&format!("fun f(a, b, c) {{\n{body}\n}}\n"));
        (metrics[0].complexity, metrics[0].nesting)
    }

    #[test]
    fn straight_code_is_free() {
        assert_eq!(of("let x = trust g(a)\n$ ls | sort $?\nreturn x"), (0, 0));
    }

    #[test]
    fn branches_and_loops_cost_more_when_nested() {
        assert_eq!(of("if a { g() }"), (1, 1));
        assert_eq!(of("if a: g()"), (1, 1));
        assert_eq!(of("for x in a { while b { loop { break } } }"), (6, 3));
    }

    #[test]
    fn an_else_costs_one() {
        assert_eq!(of("if a { g() } else { h() }"), (2, 1));
        assert_eq!(of("if a { g() } else { h() if b { g() } }"), (4, 2));
    }

    #[test]
    fn an_if_alone_in_an_else_does_not_nest() {
        let chained = "if a { g() } else { if b { g() } else { if c { g() } else { h() } } }";
        assert_eq!(of(chained), (4, 1));
        assert_eq!(of("if a { g() } else { // why\n if b { g() } }"), (2, 1));
    }

    #[test]
    fn an_if_chain_costs_as_much_as_the_same_else_ifs() {
        let chain = "if {\n a { g() }\n b { g() }\n c { g() }\n else { h() }\n}";
        assert_eq!(of(chain), (4, 1));
        assert_eq!(of(&format!("loop {{ {chain} }}")), (6, 2));
    }

    #[test]
    fn a_ternary_costs_as_much_as_an_if() {
        assert_eq!(of("return a then 1 else 2"), (1, 1));
        assert_eq!(of("if a { return b then 1 else 2 }"), (3, 2));
    }

    #[test]
    fn handler_blocks_cost_as_much_as_a_catch() {
        assert_eq!(of("$ ls $ failed { g() }"), (1, 1));
        assert_eq!(of("$ ls $ exited(code) { if a { g() } }"), (3, 2));
        assert_eq!(of("if a { $ ls $ succeeded { g() } }"), (3, 2));
    }

    #[test]
    fn a_run_of_one_operator_costs_one() {
        assert_eq!(of("return a and b and c"), (1, 0));
        assert_eq!(of("return a and b or c"), (2, 0));
        assert_eq!(of("return a or b and c or a"), (2, 0));
    }

    #[test]
    fn code_in_commands_and_texts_counts() {
        assert_eq!(of("$ echo {a then 1 else 2} $?"), (1, 1));
        assert_eq!(of("return \"{a and b}\""), (1, 0));
    }

    #[test]
    fn measures_functions_and_main_but_not_tests() {
        let metrics = measure_text(
            "pub fun first(a: Int, ref b: [Text], c = 1): Null {\n}\n\ntest \"t\" { if true { } }\nmain(args) { }\n",
        );
        let summary: Vec<_> = metrics
            .iter()
            .map(|m| (m.name.as_str(), m.line, m.lines, m.parameters))
            .collect();
        assert_eq!(summary, [("first", 1, 2, 3), ("main", 5, 1, 0)]);
    }
}
