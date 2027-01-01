//! Robustness (SPEC section 14): truncated and garbage inputs must not crash,
//! hang, or print a panic. The generator is a fixed-seed xorshift, so a failure
//! can be reproduced.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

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

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn bytes(&mut self, n: usize) -> Vec<u8> {
        (0..n).map(|_| self.next() as u8).collect()
    }
}

/// Runs deadgraph with a time limit. Returns (exit code, stderr).
fn run_limited(dir: &Path, extra: &[&str]) -> (i32, String) {
    let mut child = Command::new(bin())
        .args(["--format", "json", "--threads", "2"])
        .args(extra)
        .arg(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn deadgraph");
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            let mut err = String::new();
            use std::io::Read;
            child
                .stderr
                .take()
                .unwrap()
                .read_to_string(&mut err)
                .unwrap();
            return (status.code().unwrap_or(-1), err);
        }
        if start.elapsed() > Duration::from_secs(60) {
            let _ = child.kill();
            panic!("deadgraph hung on {}", dir.display());
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn assert_clean(code: i32, err: &str, what: &str) {
    assert!(!err.contains("panicked"), "{what}: panic: {err}");
    // 0 and 1 are normal results; 2 is a config or usage error. 3 is an internal error.
    assert!(matches!(code, 0..=2), "{what}: exit {code}: {err}");
}

#[test]
fn truncated_sources_do_not_crash_or_hang() {
    let src = fixtures().join("nest-live");
    let dir = scratch("fuzz-truncated");
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let mut files = Vec::new();
    let mut stack = vec![src.clone()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "ts") {
                files.push(p);
            }
        }
    }
    files.sort();
    for (i, f) in files.iter().enumerate() {
        copy_dir(&src, &dir);
        let text = std::fs::read(f).unwrap();
        let rel = f.strip_prefix(&src).unwrap();
        // Cut at a few points, including inside a token and at the very start.
        for cut in [
            0,
            text.len() / 3,
            text.len() / 2,
            text.len().saturating_sub(1),
        ] {
            std::fs::write(dir.join(rel), &text[..cut]).unwrap();
            let (code, err) = run_limited(&dir, &[]);
            assert_clean(code, &err, &format!("{} cut at {cut}", rel.display()));
        }
        // Random bytes in place of the file, then restore it.
        let junk = rng.bytes(2048 + i * 7);
        std::fs::write(dir.join(rel), &junk).unwrap();
        let (code, err) = run_limited(&dir, &[]);
        assert_clean(
            code,
            &err,
            &format!("{} replaced by random bytes", rel.display()),
        );
        std::fs::write(dir.join(rel), &text).unwrap();
    }
}

#[test]
fn garbage_config_and_manifests_are_a_clean_error() {
    let src = fixtures().join("nest-live");
    for (name, bytes) in [
        ("deadgraph.json", b"{ \"entry\": [ ".to_vec()),
        ("package.json", b"\xff\xfe\x00garbage".to_vec()),
        ("tsconfig.json", b"{{{{".to_vec()),
        ("nest-cli.json", b"[1,".to_vec()),
    ] {
        let dir = scratch(&format!("fuzz-garbage-{name}"));
        copy_dir(&src, &dir);
        std::fs::write(dir.join(name), &bytes).unwrap();
        let (code, err) = run_limited(&dir, &[]);
        assert_clean(code, &err, name);
    }
}

#[test]
fn random_source_files_are_read_or_warned_not_fatal() {
    let dir = scratch("fuzz-random-sources");
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(
        dir.join("package.json"),
        "{\"name\":\"x\",\"main\":\"src/index.ts\"}",
    )
    .unwrap();
    std::fs::write(dir.join("src/index.ts"), "export const a = 1;\n").unwrap();
    let mut rng = Rng(0xDEAD_BEEF_1234_5678);
    for i in 0..40 {
        let n = (rng.next() % 4096) as usize;
        std::fs::write(dir.join(format!("src/junk{i}.ts")), rng.bytes(n)).unwrap();
    }
    let (code, err) = run_limited(&dir, &[]);
    assert_clean(code, &err, "random sources");
}
