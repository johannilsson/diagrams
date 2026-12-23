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

const SRC: &str = "stack\ntitle: two layers\ntop\nbottom\n";

fn write(dir: &Path, name: &str, text: &str) -> PathBuf {
    let p = dir.join(name);
    std::fs::write(&p, text).unwrap();
    p
}

#[test]
fn render_prints_the_svg_or_writes_it() {
    let d = scratch("render");
    let src = write(&d, "a.diagram", SRC);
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
    let src = write(&d, "a.diagram", SRC);
    let s = src.to_str().unwrap();
    let out = bin().args(["check", s]).output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("missing"));

    assert!(bin().args(["build", s]).status().unwrap().success());
    assert!(bin().args(["check", s]).status().unwrap().success());

    write(&d, "a.diagram", &SRC.replace("two layers", "two layers, renamed"));
    let out = bin().args(["check", s]).output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("out of date"));
}

#[test]
fn a_wrong_source_names_the_file_and_the_problem() {
    let d = scratch("wrong");
    let src = write(&d, "bad.diagram", "flow\ntitle: t\na\na -> zz\n");
    let out = bin().args(["build", src.to_str().unwrap()]).output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("bad.diagram:4:6: edge \"a\" -> \"zz\": no node has the id \"zz\""),
        "file:line:column, as editors read it: {err}"
    );
    assert!(err.contains("4 | a -> zz\n  |      ^^"), "the line, with the id marked: {err}");
    assert!(!d.join("bad.svg").exists(), "nothing is written for a wrong source");
}

#[test]
fn build_writes_nothing_when_an_argument_is_wrong() {
    let d = scratch("args");
    let src = write(&d, "a.diagram", SRC);
    let out = bin().arg("build").arg(&src).arg(d.join("notes.txt")).output().unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(!d.join("a.svg").exists(), "a.svg was written before the usage error");
}

#[test]
fn a_source_with_no_one_wrong_place_names_the_file() {
    let d = scratch("noplace");
    let src = write(&d, "empty.diagram", "flow\ntitle: t\n");
    let out = bin().arg("render").arg(&src).output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    let err = String::from_utf8(out.stderr).unwrap();
    assert!(err.starts_with(&format!("{}: no nodes", src.display())), "{err}");
}

/// Someone else's file, or its name, must not steer the terminal that shows what is wrong.
#[test]
fn no_error_sends_a_control_character() {
    let d = scratch("control");
    let named = write(&d, "a\u{1b}[2J.diagram", "flow\ntitle: t\na\u{1b}[31m\n");
    let other = d.join("b\u{1b}.txt");
    let missing = d.join("c\u{1b}\n.diagram");
    for args in [["check", named.to_str().unwrap()], ["build", other.to_str().unwrap()], ["render", missing.to_str().unwrap()]] {
        let out = bin().args(args).output().unwrap();
        assert!(!out.status.success());
        let err = String::from_utf8(out.stderr).unwrap();
        assert!(!err.contains(|c: char| c.is_control() && c != '\n'), "{err:?}");
        assert!(err.contains("\\u{1b}"), "{err}");
    }
}

#[test]
fn render_takes_a_scheme_and_its_options_in_any_order() {
    let d = scratch("scheme");
    let src = write(&d, "a.diagram", SRC);
    let (src, file) = (src.to_str().unwrap(), d.join("x.svg"));
    let out = file.to_str().unwrap();
    for (word, scheme) in [("light", diagrams::Scheme::Light), ("dark", diagrams::Scheme::Dark)] {
        let want = diagrams::parse(SRC).unwrap().render_in(scheme);
        for args in [["render", src, "--scheme", word, "-o", out], ["render", "-o", out, "--scheme", word, src]] {
            assert!(bin().args(args).status().unwrap().success(), "{args:?}");
            assert_eq!(std::fs::read_to_string(&file).unwrap(), want, "{args:?}");
        }
    }
}

#[test]
fn usage_errors_exit_2() {
    for args in ["", "a -o", "a --scheme", "a --scheme red", "a --scheme dark --scheme dark", "a -o x -o y", "a --dark", "-o x"] {
        let out = bin().arg("render").args(args.split_whitespace()).output().unwrap();
        assert_eq!(out.status.code(), Some(2), "render {args}");
    }
    for args in [vec![], vec!["frobnicate"], vec!["build"], vec!["render", "a", "b"], vec!["build", "notes.txt"], vec!["build", "a.toml"]] {
        assert_eq!(bin().args(&args).output().unwrap().status.code(), Some(2), "{args:?}");
    }
    assert!(bin().arg("--help").status().unwrap().success());
}
