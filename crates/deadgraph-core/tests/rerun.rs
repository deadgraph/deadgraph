//! SPEC section 11: after deleting everything a run reported as an unused file,
//! a second run must not report a new unused file. All dead code comes out in one run.

use std::path::{Path, PathBuf};

use deadgraph_core::{Code, Options, analyze};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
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

fn unused_files(root: &Path) -> Vec<(String, String)> {
    let a = analyze(&Options {
        root: root.to_path_buf(),
        ..Default::default()
    })
    .expect("analyze");
    a.issues
        .iter()
        .filter(|i| i.code == Code::UnusedFile)
        .map(|i| (i.file.clone(), i.confidence.as_str().to_string()))
        .collect()
}

#[test]
fn deleting_reported_dead_files_reveals_no_new_dead_files() {
    let base = Path::new(env!("CARGO_TARGET_TMPDIR")).join("rerun");
    let _ = std::fs::remove_dir_all(&base);
    let mut checked = 0;
    for entry in std::fs::read_dir(fixtures()).unwrap().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !entry.path().join("expected.json").is_file() {
            continue;
        }
        let dir = base.join(&name);
        std::fs::create_dir_all(&dir).unwrap();
        copy_dir(&entry.path(), &dir);
        let first = unused_files(&dir);
        for (file, _) in &first {
            let _ = std::fs::remove_file(dir.join(file));
        }
        let second = unused_files(&dir);
        assert!(
            second.is_empty(),
            "{name}: deleting {first:?} revealed new unused files {second:?}"
        );
        checked += 1;
    }
    assert!(
        checked >= 5,
        "expected to check several fixtures, checked {checked}"
    );
}
