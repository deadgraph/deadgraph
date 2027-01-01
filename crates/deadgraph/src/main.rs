//! Thin CLI. All analysis and formatting lives in `deadgraph-core`.

use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, ValueEnum};
use deadgraph_core::{Confidence, Options, analyze, report};

#[derive(Debug, Clone, Copy, ValueEnum)]
enum Format {
    Text,
    Json,
    Github,
}

#[derive(Debug, Parser)]
#[command(
    name = "deadgraph",
    version,
    about = "Find dead code in JavaScript and TypeScript projects"
)]
struct Cli {
    /// Project directory to analyse.
    #[arg(default_value = ".")]
    path: PathBuf,
    /// Output format.
    #[arg(long, value_enum, default_value = "text")]
    format: Format,
    /// Config file. Default: deadgraph.json in the project root, if present.
    #[arg(long)]
    config: Option<PathBuf>,
    /// Ignore test files and test-only code.
    #[arg(long, conflicts_with = "no_production")]
    production: bool,
    /// Include test files, overriding the config.
    #[arg(long = "no-production")]
    no_production: bool,
    /// Lowest confidence to show: high, medium or low.
    #[arg(long, value_name = "LEVEL")]
    min_confidence: Option<String>,
    /// Worker threads for parsing.
    #[arg(long, value_name = "N")]
    threads: Option<usize>,
    /// Always exit 0, even when there are error-level issues.
    #[arg(long)]
    exit_zero: bool,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let opts = Options {
        root: cli.path.clone(),
        config: cli.config.clone(),
        production: if cli.production {
            Some(true)
        } else if cli.no_production {
            Some(false)
        } else {
            None
        },
        threads: cli.threads,
    };
    let mut analysis = match analyze(&opts) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("deadgraph: {e}");
            return ExitCode::from(e.exit_code() as u8);
        }
    };
    if let Some(level) = &cli.min_confidence {
        match Confidence::parse(level) {
            Some(c) => analysis.min_confidence = c,
            None => {
                eprintln!("deadgraph: --min-confidence must be high, medium or low");
                return ExitCode::from(2);
            }
        }
    }
    for w in &analysis.warnings {
        match &w.file {
            Some(f) => eprintln!("warning: {f}: {}", w.message),
            None => eprintln!("warning: {}", w.message),
        }
    }
    let visible = report::visible(&analysis);
    let out = match cli.format {
        Format::Text => report::text(&analysis, &visible),
        Format::Json => report::json(&analysis, &visible),
        Format::Github => report::github(&analysis, &visible),
    };
    let stdout = std::io::stdout();
    let mut lock = stdout.lock();
    if lock.write_all(out.as_bytes()).is_err() {
        return ExitCode::from(3);
    }
    if cli.exit_zero {
        return ExitCode::SUCCESS;
    }
    ExitCode::from(report::exit_code(&visible) as u8)
}
