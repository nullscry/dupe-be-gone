//! End-to-end tests: run the real binary on a temporary directory, answer
//! its prompts through stdin, and check which files are left.

use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

fn run(dir: &Path, extra_args: &[&str], stdin: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_dupe-be-gone"))
        .args(extra_args)
        .arg(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

/// a/one.txt and a/two.txt are duplicates; a/unique.txt and b/three.txt
/// (a duplicate of the a/ files, but in another directory) are not, unless
/// --combined is given.
fn fixture() -> tempfile::TempDir {
    let tmp = tempfile::TempDir::new().unwrap();
    fs::create_dir_all(tmp.path().join("a")).unwrap();
    fs::create_dir_all(tmp.path().join("b")).unwrap();
    fs::write(tmp.path().join("a/one.txt"), "same").unwrap();
    fs::write(tmp.path().join("a/two.txt"), "same").unwrap();
    fs::write(tmp.path().join("a/unique.txt"), "different").unwrap();
    fs::write(tmp.path().join("b/three.txt"), "same").unwrap();
    tmp
}

fn remaining(dir: &Path) -> Vec<String> {
    let mut names = Vec::new();
    for sub in ["a", "b"] {
        for entry in fs::read_dir(dir.join(sub)).unwrap() {
            names.push(format!(
                "{sub}/{}",
                entry.unwrap().file_name().to_string_lossy()
            ));
        }
    }
    names.sort();
    names
}

#[test]
fn keeps_the_chosen_file_and_deletes_the_other_duplicates() {
    let tmp = fixture();
    let out = run(tmp.path(), &[], "2\n");
    assert!(out.status.success(), "{out:?}");
    assert_eq!(
        remaining(tmp.path()),
        ["a/two.txt", "a/unique.txt", "b/three.txt"]
    );
}

#[test]
fn combined_mode_finds_duplicates_across_directories() {
    let tmp = fixture();
    let out = run(tmp.path(), &["--combined"], "3\n");
    assert!(out.status.success(), "{out:?}");
    assert_eq!(remaining(tmp.path()), ["a/unique.txt", "b/three.txt"]);
}

#[test]
fn choosing_zero_keeps_everything() {
    let tmp = fixture();
    let out = run(tmp.path(), &[], "0\n");
    assert!(out.status.success(), "{out:?}");
    assert_eq!(remaining(tmp.path()).len(), 4);
}

#[test]
fn closed_input_deletes_nothing() {
    let tmp = fixture();
    let out = run(tmp.path(), &[], "");
    assert!(out.status.success(), "{out:?}");
    assert_eq!(remaining(tmp.path()).len(), 4);
}

#[test]
fn invalid_answers_are_asked_again() {
    let tmp = fixture();
    let out = run(tmp.path(), &[], "nope\n9\n1\n");
    assert!(out.status.success(), "{out:?}");
    assert_eq!(
        remaining(tmp.path()),
        ["a/one.txt", "a/unique.txt", "b/three.txt"]
    );
}

#[test]
fn rejects_a_path_that_is_not_a_directory() {
    let tmp = fixture();
    let out = run(&tmp.path().join("a/one.txt"), &[], "");
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("is not a directory"));
}
