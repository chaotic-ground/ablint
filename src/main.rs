use std::path::PathBuf;
use std::process::ExitCode;

use ablint::config::Config;
use ablint::source::Source;
use ablint::{files, metrics, report, rules};
use clap::Parser;

const EXIT_CODES: &str =
    "Exits with 1 when something breaks a rule, and with 2 when a file cannot be checked.";

/// A linter for Amber.
#[derive(Parser)]
#[command(version, about, after_help = EXIT_CODES)]
struct Cli {
    /// The files and directories to lint.
    #[arg(default_value = ".")]
    paths: Vec<PathBuf>,
    /// Print the measurements of every function, the most complex first, and check nothing.
    #[arg(long)]
    report: bool,
    /// The configuration file; without it, `ablint.toml` here if there is one.
    #[arg(long)]
    config: Option<PathBuf>,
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
    let sources = files::find(&cli.paths)?
        .iter()
        .map(|path| Source::read(path))
        .collect::<Result<Vec<_>, _>>()?;

    if cli.report {
        let rows = sources.iter().flat_map(|source| {
            let measured = metrics::measure_all(source);
            measured.into_iter().map(|row| (source.path.as_path(), row))
        });
        print!("{}", report::table(rows.collect()));
        return Ok(ExitCode::SUCCESS);
    }

    let config = Config::load(cli.config.as_deref())?;
    let mut clean = true;
    for source in &sources {
        for finding in rules::check(source, &config)? {
            println!("{finding}");
            clean = false;
        }
    }
    Ok(ExitCode::from(u8::from(!clean)))
}
