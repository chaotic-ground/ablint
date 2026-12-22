//! Runs the built command on files in a temporary directory.

use std::fs;
use std::path::Path;
use std::process::Command;

use tempfile::TempDir;

struct Output {
    code: i32,
    stdout: String,
    stderr: String,
}

fn project(files: &[(&str, &str)]) -> TempDir {
    let dir = TempDir::new().unwrap();
    for (name, text) in files {
        let path = dir.path().join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    dir
}

fn ablint(dir: &Path, args: &[&str]) -> Output {
    let output = Command::new(env!("CARGO_BIN_EXE_ablint"))
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    Output {
        code: output.status.code().unwrap(),
        stdout: String::from_utf8(output.stdout).unwrap(),
        stderr: String::from_utf8(output.stderr).unwrap(),
    }
}

const BROKEN: &str = "fun f( {\n";

#[test]
fn accepts_valid_files() {
    let dir = project(&[("main.ab", "main {\n    echo(\"hi\")\n}\n")]);
    let output = ablint(dir.path(), &[]);
    assert_eq!((output.code, output.stdout.as_str()), (0, ""));
}

#[test]
fn reports_syntax_errors_with_their_place() {
    let dir = project(&[("src/broken.ab", BROKEN)]);
    let output = ablint(dir.path(), &[]);
    assert_eq!(output.code, 2);
    assert!(output.stderr.contains("broken.ab:1:"), "{}", output.stderr);
}

#[test]
fn skips_hidden_directories_and_other_files() {
    let dir = project(&[(".jurassic_park/dep.ab", BROKEN), ("notes.txt", BROKEN)]);
    assert_eq!(ablint(dir.path(), &["."]).code, 0);
}

#[test]
fn lints_a_named_file_whatever_its_extension() {
    let dir = project(&[("script", BROKEN)]);
    assert_eq!(ablint(dir.path(), &["script"]).code, 2);
}

#[test]
fn fails_on_a_missing_path() {
    let dir = project(&[]);
    assert_eq!(ablint(dir.path(), &["missing.ab"]).code, 2);
}

const DEEP: &str = "\
fun deep(a, b, c, d, e, f, g) {
    if a { if b { if c { if d { if e { echo(f) } } } } }
}

main { deep(1, 2, 3, 4, 5, 6, 7) }
";

#[test]
fn reports_what_is_over_a_limit() {
    let dir = project(&[("src/deep.ab", DEEP)]);
    let output = ablint(dir.path(), &[]);
    assert_eq!(output.code, 1);
    assert_eq!(
        output.stdout,
        "src/deep.ab:1:1: `deep` nests 5 levels deep, over 4 [nesting-depth]\n\
         src/deep.ab:1:1: `deep` takes 7 parameters, over 6 [parameter-count]\n"
    );
}

#[test]
fn report_lists_every_function_and_checks_nothing() {
    let dir = project(&[("deep.ab", DEEP)]);
    let output = ablint(dir.path(), &["--report"]);
    assert_eq!(output.code, 0);
    assert_eq!(
        output.stdout,
        "complexity  nesting  lines  parameters  function\n        15        5      3           7  deep.ab:1 deep\n         0        0      1           0  deep.ab:5 main\n"
    );
}

#[test]
fn reports_mutable_globals_but_not_constants_or_locals() {
    let dir = project(&[(
        "state.ab",
        "const LIMIT = 1\nlet count = 0\nlet [a, b] = [1, 2]\nmain {\n    let local = 1\n}\n",
    )]);
    let output = ablint(dir.path(), &[]);
    assert_eq!(output.code, 1);
    assert_eq!(
        output.stdout,
        "state.ab:2:1: `count` can be changed from any function [mutable-global]\n\
         state.ab:3:1: `a`, `b` can be changed from any function [mutable-global]\n"
    );
}

#[test]
fn the_configuration_turns_rules_off_and_moves_limits() {
    let dir = project(&[
        ("deep.ab", DEEP),
        (
            "ablint.toml",
            "[rules]\nnesting-depth = false\nparameter-count = 7\n",
        ),
        ("strict.toml", "[rules]\ncognitive-complexity = 14\n"),
    ]);
    assert_eq!(ablint(dir.path(), &[]).code, 0);

    let output = ablint(dir.path(), &["--config", "strict.toml"]);
    assert!(output.stdout.contains("[cognitive-complexity]"));
    assert!(output.stdout.contains("[nesting-depth]"));
}

#[test]
fn a_bad_configuration_is_an_error() {
    let dir = project(&[("ablint.toml", "[rules]\nnestingdepth = false\n")]);
    let output = ablint(dir.path(), &[]);
    assert_eq!(output.code, 2);
    assert!(output.stderr.contains("nestingdepth"), "{}", output.stderr);
    assert_eq!(ablint(dir.path(), &["--config", "missing.toml"]).code, 2);
}

#[test]
fn a_comment_above_an_item_allows_it() {
    let allowed = format!(
        "// Restored on exit.\n// ablint: allow mutable-global\nlet moved = \"\"\n\n\
         // ablint: allow nesting-depth, parameter-count\n/// Goes deep.\n{DEEP}"
    );
    let dir = project(&[("allowed.ab", &allowed)]);
    let output = ablint(dir.path(), &[]);
    assert_eq!((output.code, output.stdout.as_str()), (0, ""));
}

#[test]
fn a_comment_allows_only_its_rule_and_the_next_item() {
    let dir = project(&[(
        "state.ab",
        "// ablint: allow function-lines\nlet a = 1\n// ablint: allow mutable-global\n\nlet b = 1\n\
         // ablint: allow mutable-global\nlet c = 1\nlet d = 1 // ablint: allow mutable-global\n\
         let e = 1\n",
    )]);
    let stdout = ablint(dir.path(), &[]).stdout;
    let lines: Vec<_> = stdout.lines().map(|line| &line[..10]).collect();
    assert_eq!(
        lines,
        ["state.ab:2", "state.ab:5", "state.ab:8", "state.ab:9"]
    );
}

#[test]
fn a_comment_with_a_typo_is_an_error() {
    for comment in ["allow mutable-globals", "deny mutable-global", "allow"] {
        let text = format!("main {{\n    // ablint: {comment}\n}}\n");
        let dir = project(&[("typo.ab", &text)]);
        let output = ablint(dir.path(), &[]);
        assert_eq!(output.code, 2, "{comment}");
        assert!(output.stderr.contains("typo.ab:2:5"), "{}", output.stderr);
    }
}

#[test]
fn reports_assertions_whose_failure_is_dropped() {
    let dir = project(&[(
        "sum_test.ab",
        "import { assert, assert_eq } from \"std/test\"
test \"dropped\" {
    assert_eq(1, 2)
    if true { assert(false) }
    echo(\"passes\")
}
test \"handled\" {
    assert_eq(1, 2)?
    assert(false) failed { echo(\"no\") }
    trust assert(false)
    trust { assert(false) }
    // ablint: allow unchecked-assert
    assert(false)
}
",
    )]);
    let output = ablint(dir.path(), &[]);
    assert_eq!(output.code, 1);
    assert_eq!(
        output.stdout,
        "sum_test.ab:3:5: `assert_eq` without `?` fails the test only when it runs last [unchecked-assert]\n\
         sum_test.ab:4:15: `assert` without `?` fails the test only when it runs last [unchecked-assert]\n"
    );
}

#[test]
fn an_assertion_of_another_module_is_not_checked() {
    let dir = project(&[(
        "own_test.ab",
        "fun assert(ok) { echo(ok) }\ntest { assert(false) echo(1) }\n",
    )]);
    assert_eq!(ablint(dir.path(), &[]).code, 0);
}

#[test]
fn unchecked_assertions_can_be_turned_off() {
    let dir = project(&[
        (
            "a.ab",
            "import * from \"std/test\"\ntest { assert(false) echo(1) }\n",
        ),
        ("off.toml", "[rules]\nunchecked-assert = false\n"),
    ]);
    assert_eq!(ablint(dir.path(), &[]).code, 1);
    assert_eq!(ablint(dir.path(), &["--config", "off.toml"]).code, 0);
}

#[test]
fn reports_a_file_imported_under_two_paths() {
    let dir = project(&[
        ("src/x.ab", "pub fun x() { echo(1) }\n"),
        ("src/a.ab", "import { x } from \"x.ab\"\n"),
        ("src/b.ab", "import { x } from \"./x.ab\"\n"),
        (
            "src/main.ab",
            "import { a } from \"a.ab\"\nimport { b } from \"b.ab\"\nimport { x } from \"x.ab\"\n",
        ),
        ("src/lib/c.ab", "import { x } from \"../x.ab\"\n"),
        (
            "tests/t.ab",
            "import { a } from \"../src/a.ab\"\nimport { x } from \"../src/x.ab\"\n",
        ),
        ("off.toml", "[rules]\nduplicate-import = false\n"),
    ]);
    let output = ablint(dir.path(), &[]);
    assert_eq!(output.code, 1);
    assert_eq!(
        output.stdout,
        "src/b.ab:1:1: `./x.ab` is compiled twice, because src/a.ab:1 imports it under another path [duplicate-import]\n"
    );
    assert_eq!(ablint(dir.path(), &["--config", "off.toml"]).code, 0);
}

#[test]
fn an_import_cycle_does_not_hang() {
    let dir = project(&[
        ("a.ab", "import * from \"sub/b.ab\"\n"),
        ("sub/b.ab", "import * from \"../a.ab\"\n"),
    ]);
    assert_eq!(ablint(dir.path(), &[]).code, 1);
}
