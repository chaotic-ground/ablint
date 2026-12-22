//! Finding the Amber files to lint.

use std::path::{Path, PathBuf};

use ignore::WalkBuilder;

#[derive(Debug, thiserror::Error, miette::Diagnostic)]
#[error("cannot list the Amber files under {}", path.display())]
pub struct Error {
    path: PathBuf,
    #[source]
    source: ignore::Error,
}

/// The Amber files that `paths` name, sorted. A directory stands for every `.ab` file in it that
/// git does not ignore; hidden directories, such as Jura's `.jurassic_park`, are skipped.
///
/// # Errors
///
/// When a path does not exist or a directory cannot be read.
pub fn find(paths: &[PathBuf]) -> Result<Vec<PathBuf>, Error> {
    let mut found = Vec::new();
    for path in paths {
        for entry in WalkBuilder::new(path).build() {
            let entry = entry.map_err(|source| Error {
                path: path.clone(),
                source,
            })?;
            let is_file = entry.file_type().is_some_and(|kind| kind.is_file());
            // A file named on the command line is linted whatever its extension.
            if is_file && (entry.depth() == 0 || is_amber(entry.path())) {
                let file = entry.path();
                found.push(file.strip_prefix(".").unwrap_or(file).to_owned());
            }
        }
    }
    found.sort();
    found.dedup();
    Ok(found)
}

fn is_amber(path: &Path) -> bool {
    path.extension().is_some_and(|extension| extension == "ab")
}
