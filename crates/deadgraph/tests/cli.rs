//! CLI behaviour that is not about the agent format: init, github annotations,
//! help and version, and the exit codes for usage errors.

use std::path::{Path, PathBuf};
use std::process::Command;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_deadgraph")
}

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn copy_dir(from: &Path, to: &Path) {
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let p = e.path();
        let dest = to.join(e.file_name());
        if p.is_dir() {
            std::fs::create_dir_all(&dest).unwrap();
            copy_dir(&p, &dest);
        } else {
            std::fs::copy(&p, &dest).unwrap();
        }
    }
}

fn run(args: &[&str]) -> (String, String, i32) {
    let out = Command::new(bin())
        .args(args)
        .output()
        .expect("run deadgraph");
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
        out.status.code().unwrap_or(-1),
    )
}

#[test]
fn init_writes_a_config_that_loads_and_changes_nothing() {
    let dir = scratch("init-nothing-changes");
    copy_dir(&fixtures().join("nest-live"), &dir);
    let d = dir.to_str().unwrap();

    // Before init: the analysis as it is.
    let (before, _, code_before) = run(&["--format", "agent", "--max-tokens", "0", d]);

    let (out, err, code) = run(&["init", "--path", d]);
    assert_eq!(code, 0, "init failed: {err}");
    assert!(out.starts_with("wrote "));
    let text = std::fs::read_to_string(dir.join("deadgraph.json")).unwrap();
    assert!(text.contains("\"nestjs\": \"auto\""), "{text}");
    assert!(text.contains("\"src/main.ts\""), "{text}");

    // After init: the config is read, and the result is the same.
    let (after, err, code_after) = run(&["--format", "agent", "--max-tokens", "0", d]);
    assert!(!err.contains("config"), "config was not accepted: {err}");
    assert_eq!(before, after);
    assert_eq!(code_before, code_after);
}

#[test]
fn init_refuses_to_overwrite_without_force() {
    let dir = scratch("init-overwrite");
    copy_dir(&fixtures().join("nest-live"), &dir);
    let d = dir.to_str().unwrap();
    std::fs::write(dir.join("deadgraph.json"), "{}\n").unwrap();
    let (_, err, code) = run(&["init", "--path", d]);
    assert_eq!(code, 2);
    assert!(err.contains("already exists"), "{err}");
    assert_eq!(
        std::fs::read_to_string(dir.join("deadgraph.json")).unwrap(),
        "{}\n"
    );
    let (_, _, code) = run(&["init", "--path", d, "--force"]);
    assert_eq!(code, 0);
    assert_ne!(
        std::fs::read_to_string(dir.join("deadgraph.json")).unwrap(),
        "{}\n"
    );
}

#[test]
fn init_without_an_entry_writes_an_empty_list() {
    let dir = scratch("init-no-entry");
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(dir.join("src/lonely.ts"), "export const a = 1;\n").unwrap();
    let d = dir.to_str().unwrap();
    let (_, err, code) = run(&["init", "--path", d]);
    assert_eq!(code, 0, "{err}");
    let text = std::fs::read_to_string(dir.join("deadgraph.json")).unwrap();
    assert!(text.contains("\"entry\": []"), "{text}");
    assert!(text.contains("No entry was found"), "{text}");
}

#[test]
fn init_agent_prints_the_snippet_and_writes_nothing() {
    let dir = scratch("init-agent");
    let d = dir.to_str().unwrap();
    let (out, _, code) = run(&["init", "--agent", "--path", d]);
    assert_eq!(code, 0);
    assert!(out.contains("deadgraph --summary"));
    assert!(!dir.join("deadgraph.json").exists());
}

#[test]
fn github_annotations_name_each_issue() {
    let dir = fixtures().join("agent-format");
    let (out, _, code) = run(&["--format", "github", dir.to_str().unwrap()]);
    assert_eq!(code, 1);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 5, "{out}");
    for l in &lines {
        assert!(
            l.starts_with("::error ") || l.starts_with("::warning "),
            "{l}"
        );
        assert!(l.contains("title=deadgraph::"), "{l}");
    }
    assert!(out.contains("file=src/utils/date.ts,line=2"), "{out}");
}

#[test]
fn help_and_version_exit_zero() {
    let (help, _, code) = run(&["--help"]);
    assert_eq!(code, 0);
    assert!(help.contains("Usage:"));
    let (version, _, code) = run(&["--version"]);
    assert_eq!(code, 0);
    assert!(version.starts_with("deadgraph "));
}

#[test]
fn unknown_option_is_a_usage_error() {
    let (_, err, code) = run(&["--no-such-flag"]);
    assert_eq!(code, 2);
    assert!(!err.is_empty());
}

#[test]
fn exit_zero_overrides_error_issues() {
    let dir = fixtures().join("agent-format");
    let (_, _, code) = run(&["--exit-zero", dir.to_str().unwrap()]);
    assert_eq!(code, 0);
}

#[test]
fn workspace_keeps_only_issues_inside_that_package() {
    let dir = fixtures().join("ws-npm");
    let d = dir.to_str().unwrap();

    let (out, err, code) = run(&[
        "--format",
        "agent",
        "--max-tokens",
        "0",
        "--workspace",
        "@ws/app",
        d,
    ]);
    assert_eq!(code, 1, "{err}");
    assert!(out.contains("packages/app/src/dead.ts"), "{out}");
    assert!(out.contains("packages/app/package.json"), "{out}");
    assert!(!out.contains("packages/core/"), "{out}");
    assert!(
        !out.contains("typescript"),
        "root package.json issue leaked: {out}"
    );

    // A folder selects the same package.
    let (out, _, _) = run(&[
        "--format",
        "agent",
        "--max-tokens",
        "0",
        "--workspace",
        "packages/core/",
        d,
    ]);
    assert!(out.contains("packages/core/src/legacy.ts"), "{out}");
    assert!(!out.contains("packages/app/"), "{out}");
}

#[test]
fn unknown_workspace_is_a_usage_error_that_lists_the_workspaces() {
    let dir = fixtures().join("ws-npm");
    let d = dir.to_str().unwrap();
    let (out, err, code) = run(&["--workspace", "nope", d]);
    assert_eq!(code, 2);
    assert!(out.is_empty());
    assert!(err.contains("@ws/app, @ws/core"), "{err}");

    // The root package is not a workspace, so it cannot be selected.
    let (_, err, code) = run(&["--workspace", "ws-npm-root", d]);
    assert_eq!(code, 2, "{err}");
}

#[test]
fn timings_go_to_stderr_and_leave_stdout_alone() {
    let dir = fixtures().join("agent-format");
    let d = dir.to_str().unwrap();
    let (plain, _, code_plain) = run(&["--format", "agent", "--max-tokens", "0", d]);
    let (timed, err, code_timed) = run(&["--format", "agent", "--max-tokens", "0", "--timings", d]);
    assert_eq!(plain, timed);
    assert_eq!(code_plain, code_timed);
    for step in ["config", "discovery", "parse", "resolve", "graph and sweep"] {
        assert!(
            err.contains(&format!("timing {step}: ")),
            "missing {step}: {err}"
        );
    }
    assert!(!plain.contains("timing "));
}

#[test]
fn unknown_rule_code_is_a_config_error() {
    let dir = scratch("config-unknown-rule");
    copy_dir(&fixtures().join("nest-live"), &dir);
    std::fs::write(
        dir.join("deadgraph.json"),
        "{ \"rules\": { \"unused-fiel\": \"warn\" } }\n",
    )
    .unwrap();
    let (_, err, code) = run(&["--format", "agent", dir.to_str().unwrap()]);
    assert_eq!(code, 2);
    assert!(err.contains("unknown issue code"), "{err}");
}
