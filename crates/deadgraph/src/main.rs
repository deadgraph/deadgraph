//! Thin CLI. All analysis and formatting lives in `deadgraph-core`. This file
//! parses arguments, calls the library, prints, and maps the result to an exit code.
//! It never prompts, never opens a pager, and never prints a stack trace (SPEC section 11).

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand, ValueEnum};
use deadgraph_core::baseline;
use deadgraph_core::report::{self, AgentOptions};
use deadgraph_core::{Code, Confidence, Options, analyze, explain};

#[derive(Debug, Clone, Copy, ValueEnum, PartialEq, Eq)]
enum Format {
    Text,
    Json,
    Github,
    Agent,
}

#[derive(Debug, Parser)]
#[command(
    name = "deadgraph",
    version,
    about = "Find dead code in JS and TS projects",
    args_conflicts_with_subcommands = true,
    disable_help_subcommand = true
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
    #[command(flatten)]
    run: RunArgs,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Import chain to a file or export.
    Why {
        /// Project-relative file, or file:export.
        #[arg(required = true)]
        targets: Vec<String>,
        /// Project directory.
        #[arg(long, default_value = ".")]
        path: PathBuf,
        /// Config file, as for the default command.
        #[arg(long)]
        config: Option<PathBuf>,
        /// Token limit; 0 = none.
        #[arg(long, value_name = "N", default_value_t = 2000)]
        max_tokens: usize,
    },
    /// Explain an issue code.
    Explain {
        /// An issue code such as unused-export.
        code: String,
    },
    /// Record current issues.
    Baseline {
        /// Project directory.
        #[arg(long, default_value = ".")]
        path: PathBuf,
        /// Config file, as for the default command.
        #[arg(long)]
        config: Option<PathBuf>,
        /// Where to write the baseline. Default: deadgraph-baseline.json in the project.
        #[arg(long)]
        output: Option<PathBuf>,
    },
    /// Suggest a deadgraph.json.
    Init {
        /// Print the agent snippet to stdout instead. Writes nothing.
        #[arg(long)]
        agent: bool,
        /// Project directory.
        #[arg(long, default_value = ".")]
        path: PathBuf,
        /// Overwrite an existing deadgraph.json.
        #[arg(long)]
        force: bool,
    },
}

#[derive(Debug, Args)]
struct RunArgs {
    /// Project directory.
    #[arg(default_value = ".")]
    path: PathBuf,
    /// text, json, github, agent.
    #[arg(long, value_enum, value_name = "FMT", hide_possible_values = true)]
    format: Option<Format>,
    /// Config (default deadgraph.json).
    #[arg(long, value_name = "FILE")]
    config: Option<PathBuf>,
    /// Ignore test files.
    #[arg(long, conflicts_with = "no_production")]
    production: bool,
    /// Include test files.
    #[arg(long = "no-production")]
    no_production: bool,
    /// high, medium or low.
    #[arg(long, value_name = "LVL")]
    min_confidence: Option<String>,
    /// Only these codes.
    #[arg(long, value_name = "CODE")]
    code: Option<String>,
    /// Only files matching glob.
    #[arg(long, value_name = "GLOB")]
    file: Option<String>,
    /// Workspace name or folder.
    #[arg(long, value_name = "NAME")]
    workspace: Option<String>,
    /// Hide baseline issues.
    #[arg(long, value_name = "FILE")]
    baseline: Option<PathBuf>,
    /// Token limit, 0 = none (default 2000).
    #[arg(long, value_name = "N")]
    max_tokens: Option<usize>,
    /// Resume after a more= key.
    #[arg(long, value_name = "KEY")]
    after: Option<String>,
    /// Counts per code and folder.
    #[arg(long)]
    summary: bool,
    /// Parse threads.
    #[arg(long, value_name = "N")]
    threads: Option<usize>,
    /// Step times to stderr.
    #[arg(long)]
    timings: bool,
    /// Always exit 0.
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
            max_tokens,
        }) => run_why(&path, config, &targets, max_tokens),
        Some(Command::Explain { code }) => run_explain(&code),
        Some(Command::Baseline {
            path,
            config,
            output,
        }) => run_baseline(&path, config, output),
        Some(Command::Init { agent, path, force }) => run_init(agent, &path, force),
        None => run_analyze(cli.run),
    }
}

fn fail(code: u8, message: &str) -> ExitCode {
    eprintln!("deadgraph: {message}");
    ExitCode::from(code)
}

fn write_stdout(text: &str) -> ExitCode {
    let stdout = std::io::stdout();
    let mut lock = stdout.lock();
    if lock.write_all(text.as_bytes()).is_err() {
        return ExitCode::from(3);
    }
    ExitCode::SUCCESS
}

fn load(path: &Path, config: Option<PathBuf>) -> Result<deadgraph_core::Analysis, ExitCode> {
    let opts = Options {
        root: path.to_path_buf(),
        config,
        ..Default::default()
    };
    analyze(&opts).map_err(|e| fail(e.exit_code() as u8, &e.to_string()))
}

/// `deadgraph why`: exit 0 when every target is used or reachable, 1 otherwise.
/// Each target is one unit; output is cut between targets when the token limit is reached.
fn run_why(
    path: &Path,
    config: Option<PathBuf>,
    targets: &[String],
    max_tokens: usize,
) -> ExitCode {
    let analysis = match load(path, config) {
        Ok(a) => a,
        Err(code) => return code,
    };
    // The exit code covers every target, including those cut from the output.
    let failed = targets.iter().any(|t| !why_block(&analysis, t).ok);
    let mut out = String::new();
    let mut used = 0usize;
    let mut shown = 0usize;
    for t in targets {
        let block = why_block(&analysis, t);
        let cost = report::estimate_tokens(&block.text);
        // Always show the first target, so that a small limit still makes progress.
        if max_tokens != 0 && shown > 0 && used + cost > max_tokens {
            break;
        }
        used += cost;
        shown += 1;
        out.push_str(&block.text);
    }
    if shown < targets.len() {
        out.push_str(&format!(
            "more={} next: {}\n",
            targets.len() - shown,
            targets[shown..].join(" ")
        ));
    }
    let code = write_stdout(&out);
    if code != ExitCode::SUCCESS {
        return code;
    }
    ExitCode::from(if failed { 1 } else { 0 })
}

struct WhyBlock {
    text: String,
    ok: bool,
}

fn why_block(analysis: &deadgraph_core::Analysis, t: &str) -> WhyBlock {
    let mut out = String::new();
    // `file:export` asks about one export; a plain path asks about the file.
    let export = t.rsplit_once(':').filter(|(file, name)| {
        !name.is_empty() && !name.contains('/') && analysis.index_of(file).is_some()
    });
    let ok = match export {
        Some((file, name)) => {
            let (chain, status) = deadgraph_core::why_export(analysis, file, name);
            out.push_str(&format!("{file}:{name}  {}\n", status.as_str()));
            if let Some(chain) = chain {
                push_chain(&mut out, &chain);
            }
            status == deadgraph_core::ExportStatus::Used
        }
        None => match deadgraph_core::why(analysis, t) {
            Some(chain) => {
                out.push_str(&format!("{t}\n"));
                push_chain(&mut out, &chain);
                true
            }
            None => {
                out.push_str(&format!("{t}\n  not reachable from any entry\n"));
                false
            }
        },
    };
    WhyBlock { text: out, ok }
}

fn push_chain(out: &mut String, chain: &[String]) {
    for (depth, f) in chain.iter().enumerate() {
        let arrow = if depth == 0 { "  entry " } else { "  -> " };
        out.push_str(&format!("{arrow}{f}\n"));
    }
}

fn run_explain(code: &str) -> ExitCode {
    match Code::parse(code) {
        Some(c) => write_stdout(&format!("{}\n", explain::text(c))),
        None => fail(
            2,
            &format!(
                "unknown code `{code}`. Codes: {}",
                Code::ALL
                    .iter()
                    .map(|c| c.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        ),
    }
}

fn run_baseline(path: &Path, config: Option<PathBuf>, output: Option<PathBuf>) -> ExitCode {
    let analysis = match load(path, config) {
        Ok(a) => a,
        Err(code) => return code,
    };
    let visible = report::visible(&analysis);
    let target = output.unwrap_or_else(|| path.join("deadgraph-baseline.json"));
    let doc = baseline::document(&visible);
    if let Err(e) = std::fs::write(&target, doc) {
        return fail(3, &format!("cannot write {}: {e}", target.display()));
    }
    write_stdout(&format!(
        "wrote {} issue(s) to {}\n",
        visible.issues.len(),
        target.display()
    ))
}

fn run_init(agent: bool, path: &Path, force: bool) -> ExitCode {
    if agent {
        return write_stdout(AGENT_SNIPPET);
    }
    let target = path.join("deadgraph.json");
    if target.exists() && !force {
        return fail(
            2,
            &format!(
                "{} already exists. Use --force to overwrite it.",
                target.display()
            ),
        );
    }
    let text = match deadgraph_core::init::suggest(path) {
        Ok(t) => t,
        Err(e) => return fail(e.exit_code() as u8, &e.to_string()),
    };
    if let Err(e) = std::fs::write(&target, text) {
        return fail(3, &format!("cannot write {}: {e}", target.display()));
    }
    write_stdout(&format!("wrote {}\n", target.display()))
}

/// Under 150 tokens. The user pastes it into AGENTS.md or CLAUDE.md. It is never written by the tool.
const AGENT_SNIPPET: &str = "## Dead code checks\n\
Run `deadgraph --summary` first, then `deadgraph --format agent`.\n\
For the next page, pass `--after <key>` from the `more=` line.\n\
Before you delete a file, run `deadgraph why <file>`. Run the tests after each removal.\n";

fn run_analyze(cli: RunArgs) -> ExitCode {
    let format = match cli.format {
        Some(f) => f,
        None => match std::env::var("DEADGRAPH_FORMAT").ok().as_deref() {
            Some("agent") => Format::Agent,
            Some("json") => Format::Json,
            Some("github") => Format::Github,
            _ => Format::Text,
        },
    };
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
        Err(e) => return fail(e.exit_code() as u8, &e.to_string()),
    };
    if cli.timings {
        for step in &analysis.timings {
            eprintln!(
                "timing {}: {:.1} ms",
                step.name,
                step.elapsed.as_secs_f64() * 1000.0
            );
        }
    }
    if let Some(level) = &cli.min_confidence {
        match Confidence::parse(level) {
            Some(c) => analysis.min_confidence = c,
            None => return fail(2, "--min-confidence must be high, medium or low"),
        }
    }
    let codes: Option<Vec<Code>> = match &cli.code {
        None => None,
        Some(list) => {
            let mut v = Vec::new();
            for part in list.split(',').map(str::trim).filter(|p| !p.is_empty()) {
                match Code::parse(part) {
                    Some(c) => v.push(c),
                    None => return fail(2, &format!("unknown code `{part}`")),
                }
            }
            Some(v)
        }
    };
    let file_glob = match &cli.file {
        None => None,
        Some(g) => match globset::Glob::new(g) {
            Ok(g) => Some(g.compile_matcher()),
            Err(e) => return fail(2, &format!("--file: {e}")),
        },
    };
    let baseline_set = match &cli.baseline {
        None => None,
        Some(p) => match std::fs::read_to_string(p) {
            Ok(text) => match baseline::parse(&text) {
                Ok(set) => Some(set),
                Err(e) => return fail(2, &e.to_string()),
            },
            Err(e) => return fail(2, &format!("--baseline {}: {e}", p.display())),
        },
    };

    // Every filter applies before any output. The exit code uses what survives them.
    let mut visible = report::visible(&analysis);
    if let Some(set) = &baseline_set {
        report::apply_baseline(&mut visible, set);
    }
    report::filter(&mut visible, codes.as_deref(), file_glob.as_ref());
    if let Some(selector) = &cli.workspace {
        match analysis.workspace_dir(selector) {
            Ok(dir) => report::in_dir(&mut visible, &dir),
            Err(e) => return fail(2, &e.to_string()),
        }
    }

    for w in &analysis.warnings {
        // Warnings go to stderr. Agent output keeps them short and counts them on stdout.
        if format != Format::Agent {
            match &w.file {
                Some(f) => eprintln!("warning: {f}: {}", w.message),
                None => eprintln!("warning: {}", w.message),
            }
        }
    }

    let out = if cli.summary {
        let budget = cli.max_tokens.unwrap_or(report::SUMMARY_TOKENS);
        report::summary(&visible, budget)
    } else {
        match format {
            Format::Text => report::text(&analysis, &visible),
            Format::Json => report::json(&analysis, &visible),
            Format::Github => report::github(&analysis, &visible),
            Format::Agent => {
                let max_tokens = cli.max_tokens.unwrap_or(report::DEFAULT_AGENT_TOKENS);
                report::agent(
                    &analysis,
                    &visible,
                    &AgentOptions {
                        max_tokens,
                        after: cli.after.clone(),
                    },
                )
            }
        }
    };
    let code = write_stdout(&out);
    if code != ExitCode::SUCCESS {
        return code;
    }
    if cli.exit_zero {
        return ExitCode::SUCCESS;
    }
    ExitCode::from(report::exit_code(&visible) as u8)
}
