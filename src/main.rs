use std::path::PathBuf;
use std::process::ExitCode;

use ablint::files;
use ablint::source::Source;
use clap::Parser;

/// A linter for Amber.
#[derive(Parser)]
#[command(version, about)]
struct Cli {
    /// The files and directories to lint.
    #[arg(default_value = ".")]
    paths: Vec<PathBuf>,
}

fn main() -> ExitCode {
    match run(&Cli::parse()) {
        Ok(code) => code,
        Err(report) => {
            eprintln!("{report:?}");
            ExitCode::from(2)
        }
    }
}

fn run(cli: &Cli) -> miette::Result<ExitCode> {
    for path in files::find(&cli.paths)? {
        Source::read(&path)?;
    }
    Ok(ExitCode::SUCCESS)
}
