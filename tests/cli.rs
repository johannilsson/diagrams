//! The real binary: render, build, check, and its exit statuses.

use std::path::{Path, PathBuf};
use std::process::Command;

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_diagrams"))
}

fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("diagrams-cli-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

const SRC: &str = "kind = \"stack\"\ntitle = \"two layers\"\n[[node]]\nid = \"top\"\n[[node]]\nid = \"bottom\"\n";

/// The same diagram as `SRC`, as text.
const TEXT: &str = "stack\ntitle: two layers\ntop\nbottom\n";

fn write(dir: &Path, name: &str, text: &str) -> PathBuf {
    let p = dir.join(name);
    std::fs::write(&p, text).unwrap();
    p
}

#[test]
fn render_prints_the_svg_or_writes_it() {
    let d = scratch("render");
    let src = write(&d, "a.toml", SRC);
    let out = bin().args(["render", src.to_str().unwrap()]).output().unwrap();
    assert!(out.status.success());
    assert_eq!(String::from_utf8(out.stdout).unwrap(), diagrams::render(SRC).unwrap());
    let file = d.join("x.svg");
    assert!(bin().args(["render", src.to_str().unwrap(), "-o", file.to_str().unwrap()]).status().unwrap().success());
    assert_eq!(std::fs::read_to_string(file).unwrap(), diagrams::render(SRC).unwrap());
}

#[test]
fn check_fails_on_a_missing_or_stale_svg_and_passes_after_build() {
    let d = scratch("check");
    let src = write(&d, "a.toml", SRC);
    let s = src.to_str().unwrap();
    let out = bin().args(["check", s]).output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("missing"));

    assert!(bin().args(["build", s]).status().unwrap().success());
    assert!(bin().args(["check", s]).status().unwrap().success());

    write(&d, "a.toml", &SRC.replace("two layers", "two layers, renamed"));
    let out = bin().args(["check", s]).output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("out of date"));
}

#[test]
fn a_wrong_source_names_the_file_and_the_problem() {
    let d = scratch("wrong");
    let src = write(&d, "bad.toml", "kind = \"flow\"\ntitle = \"t\"\n[[node]]\nid = \"a\"\n[[edge]]\nfrom = \"a\"\nto = \"zz\"\n");
    let out = bin().args(["build", src.to_str().unwrap()]).output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("bad.toml:7:6: edge \"a\" -> \"zz\": no node has the id \"zz\""), "file:line:column, as editors read it: {err}");
    assert!(err.contains("7 | to = \"zz\"\n  |      ^^^^"), "the line, with the id marked: {err}");
    assert!(!d.join("bad.svg").exists(), "nothing is written for a wrong source");
}

#[test]
fn build_writes_nothing_when_an_argument_is_wrong() {
    let d = scratch("args");
    let src = write(&d, "a.toml", SRC);
    let out = bin().arg("build").arg(&src).arg(d.join("notes.txt")).output().unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(!d.join("a.svg").exists(), "a.svg was written before the usage error");
}

#[test]
fn a_source_with_no_one_wrong_place_names_the_file() {
    let d = scratch("noplace");
    let src = write(&d, "empty.toml", "kind = \"flow\"\ntitle = \"t\"\n");
    let out = bin().arg("render").arg(&src).output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    let err = String::from_utf8(out.stderr).unwrap();
    assert!(err.starts_with(&format!("{}: no nodes", src.display())), "{err}");
}

#[test]
fn text_sources_build_as_toml_ones_do() {
    let d = scratch("text");
    let src = write(&d, "a.diagram", TEXT);
    assert!(bin().arg("build").arg(&src).status().unwrap().success());
    assert_eq!(std::fs::read_to_string(d.join("a.svg")).unwrap(), diagrams::render(SRC).unwrap());
    let wrong = write(&d, "b.diagram", "flow\ntitle: t\na\na -> zz\n");
    let out = bin().arg("build").arg(&wrong).output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("b.diagram:4:6: edge \"a\" -> \"zz\": no node has the id \"zz\""), "{err}");
    assert!(err.contains("4 | a -> zz\n  |      ^^"), "{err}");
}

#[test]
fn two_sources_of_one_svg_are_refused() {
    let d = scratch("both");
    let (text, toml) = (write(&d, "a.diagram", TEXT), write(&d, "a.toml", SRC));
    let out = bin().arg("build").args([&text, &toml]).output().unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("would both be"));
    assert!(!d.join("a.svg").exists());
    assert!(bin().arg("build").args([&text, &text]).status().unwrap().success(), "one file named twice is only one source");
}

#[test]
fn usage_errors_exit_2() {
    for args in [vec![], vec!["frobnicate"], vec!["build"], vec!["render", "a", "b"], vec!["build", "notes.txt"]] {
        assert_eq!(bin().args(&args).output().unwrap().status.code(), Some(2), "{args:?}");
    }
    assert!(bin().arg("--help").status().unwrap().success());
}
