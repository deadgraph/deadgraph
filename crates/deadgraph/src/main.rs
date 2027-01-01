//! Thin CLI. All analysis and formatting lives in `deadgraph-core`.

use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand, ValueEnum};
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
    about = "Find dead code in JavaScript and TypeScript projects",
    args_conflicts_with_subcommands = true
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
    #[command(flatten)]
    run: RunArgs,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Print the shortest chain of imports from an entry to each file, or say none exists.
    Why {
        /// Project-relative file paths.
        #[arg(required = true)]
        targets: Vec<String>,
        /// Project directory.
        #[arg(long, default_value = ".")]
        path: PathBuf,
        /// Config file, as for the default command.
        #[arg(long)]
        config: Option<PathBuf>,
    },
}

#[derive(Debug, clap::Args)]
struct RunArgs {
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
    match cli.command {
        Some(Command::Why {
            targets,
            path,
            config,
        }) => run_why(&path, config, &targets),
        None => run_analyze(cli.run),
    }
}

/// `deadgraph why <file>...`: exit 0 when every target is reachable, 1 when one is not.
fn run_why(path: &std::path::Path, config: Option<PathBuf>, targets: &[String]) -> ExitCode {
    let opts = Options {
        root: path.to_path_buf(),
        config,
        ..Default::default()
    };
    let analysis = match analyze(&opts) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("deadgraph: {e}");
            return ExitCode::from(e.exit_code() as u8);
        }
    };
    let mut out = String::new();
    let mut failed = false;
    for t in targets {
        // `file:export` asks about one export; a plain path asks about the file.
        let export = t.rsplit_once(':').filter(|(file, name)| {
            !name.is_empty() && !name.contains('/') && analysis.index_of(file).is_some()
        });
        match export {
            Some((file, name)) => {
                let (chain, status) = deadgraph_core::why_export(&analysis, file, name);
                out.push_str(&format!("{file}:{name}  {}\n", status.as_str()));
                if let Some(chain) = chain {
                    push_chain(&mut out, &chain);
                }
                if status != deadgraph_core::ExportStatus::Used {
                    failed = true;
                }
            }
            None => match deadgraph_core::why(&analysis, t) {
                Some(chain) => {
                    out.push_str(&format!("{t}\n"));
                    push_chain(&mut out, &chain);
                }
                None => {
                    failed = true;
                    out.push_str(&format!("{t}\n  not reachable from any entry\n"));
                }
            },
        }
    }
    let _ = std::io::stdout().lock().write_all(out.as_bytes());
    ExitCode::from(if failed { 1 } else { 0 })
}

fn push_chain(out: &mut String, chain: &[String]) {
    for (depth, f) in chain.iter().enumerate() {
        let arrow = if depth == 0 { "  entry " } else { "  -> " };
        out.push_str(&format!("{arrow}{f}\n"));
    }
}

fn run_analyze(cli: RunArgs) -> ExitCode {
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
