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
