//! The table `--report` prints.

use std::cmp::Reverse;
use std::fmt::Write;
use std::path::Path;

use crate::metrics::Metrics;

/// Lays out `rows` as a table, the most complex function first.
#[must_use]
pub fn table(mut rows: Vec<(&Path, Metrics)>) -> String {
    rows.sort_by_key(|(_, metrics)| Reverse(metrics.complexity));
    let mut table = String::from("complexity  nesting  lines  parameters  function\n");
    for (path, metrics) in rows {
        let Metrics {
            name,
            line,
            complexity,
            nesting,
            lines,
            parameters,
            ..
        } = metrics;
        let path = path.display();
        writeln!(
            table,
            "{complexity:>10}  {nesting:>7}  {lines:>5}  {parameters:>10}  {path}:{line} {name}"
        )
        .expect("writing to a String does not fail");
    }
    table
}
