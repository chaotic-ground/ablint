//! Finding files that one program imports under two paths. Amber compiles such a file twice, since
//! it tells files apart by the path as written, joined to the directory of the importer.

use std::collections::{HashMap, HashSet};
use std::path::{Component, Path, PathBuf};

use tree_sitter::Node;

use crate::source::{Source, children, position};

/// An import of a file that the same program already imports under another path.
pub struct Duplicate<'a> {
    pub source: &'a Source,
    pub import: Node<'a>,
    pub message: String,
}

/// The duplicate imports in `sources`, taking each of them as the start of a program.
#[must_use]
pub fn duplicates(sources: &[Source]) -> Vec<Duplicate<'_>> {
    let linted: HashMap<_, _> = sources
        .iter()
        .map(|source| (normalize(&source.path), source))
        .collect();
    let mut reported = HashSet::new();
    let mut found = Vec::new();
    for source in sources {
        let mut program = Program {
            linted: &linted,
            seen: HashMap::new(),
            found: Vec::new(),
        };
        program.follow(source, &source.path);
        // Programs share files, so one import can turn up in several of them.
        found.extend(program.found.into_iter().filter(|duplicate| {
            reported.insert((&duplicate.source.path, duplicate.import.start_byte()))
        }));
    }
    found
}

struct Program<'a, 'b> {
    linted: &'b HashMap<PathBuf, &'a Source>,
    /// The path each file was first imported under, and where.
    seen: HashMap<PathBuf, (PathBuf, String)>,
    found: Vec<Duplicate<'a>>,
}

impl<'a> Program<'a, '_> {
    /// Follows the imports of `source`, which the program knows as `path`.
    fn follow(&mut self, source: &'a Source, path: &Path) {
        for import in children(source.root()) {
            let Some(written) = imported_path(source, import) else {
                continue;
            };
            let target = path.parent().unwrap_or(path).join(written);
            let file = normalize(&target);
            if let Some((first, place)) = self.seen.get(&file) {
                // Comparing paths themselves would treat `a/./b` and `a/b` as equal.
                if first.as_os_str() != target.as_os_str() {
                    let message = format!(
                        "`{written}` is compiled twice, because {place} imports it under another path"
                    );
                    self.found.push(Duplicate {
                        source,
                        import,
                        message,
                    });
                }
                continue;
            }
            let place = format!("{}:{}", source.path.display(), position(import).0);
            self.seen.insert(file.clone(), (target.clone(), place));
            if let Some(next) = self.linted.get(&file) {
                self.follow(next, &target);
            }
        }
    }
}

/// The path `item` imports, unless it is not an import or names a module of the standard library.
fn imported_path<'a>(source: &'a Source, item: Node) -> Option<&'a str> {
    if item.kind() != "import_statement" {
        return None;
    }
    let path = source.text(item.child_by_field_name("path")?);
    Some(path.trim_matches('"')).filter(|path| !path.starts_with("std/"))
}

/// `path` without `.` and `..`, as far as its text tells.
fn normalize(path: &Path) -> PathBuf {
    let mut normal = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir
                if matches!(normal.components().next_back(), Some(Component::Normal(_))) =>
            {
                normal.pop();
            }
            _ => normal.push(part),
        }
    }
    normal
}
