//! Output is byte-identical across thread counts and across runs, in every format (SPEC 14).

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_deadgraph")
}

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

fn stdout_of(args: &[&str]) -> String {
    let out = Command::new(bin())
        .args(args)
        .stdin(Stdio::null())
        .output()
        .expect("run deadgraph");
    String::from_utf8(out.stdout).expect("utf-8 stdout")
}

/// Every format on projects with several files and cross-file edges: one thread, eight
/// threads, and a second run with eight threads must print the same bytes.
#[test]
fn stdout_is_byte_identical_across_threads_and_runs() {
    let projects = ["nest-live", "orm-typeorm", "symbols", "ws-pnpm"];
    let formats = ["text", "json", "github", "agent"];
    for project in projects {
        let dir = fixtures().join(project);
        let dir = dir.to_str().unwrap();
        for format in formats {
            let one = stdout_of(&["--format", format, "--threads", "1", dir]);
            let many = stdout_of(&["--format", format, "--threads", "8", dir]);
            let again = stdout_of(&["--format", format, "--threads", "8", dir]);
            assert!(!one.is_empty(), "{project} {format}: no output");
            assert_eq!(
                one, many,
                "{project} {format}: 1 thread and 8 threads differ"
            );
            assert_eq!(many, again, "{project} {format}: two runs differ");
        }
    }
}
