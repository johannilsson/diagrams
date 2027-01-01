//! The runner built with one revision of `diagrams`, in a folder of its own, and run.

use crate::cargo::executable;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const RUNNER: &str = include_str!("../examples/runner.rs");

/// What the runner says of one source.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Drawn {
    pub millis: f64,
    /// The same for the same SVG.
    pub hash: u64,
}

/// A built runner.
#[derive(Debug)]
pub struct Runner {
    program: PathBuf,
}

impl Runner {
    /// Builds the runner at `at` with the `diagrams` at `source`. Cargo starts in `root`, as its
    /// toolchain file counts for both builds.
    pub fn build(root: &Path, at: &Path, source: &Path) -> Result<Runner, String> {
        let io = |e: std::io::Error| format!("{}: {e}", at.display());
        std::fs::create_dir_all(at.join("src")).map_err(io)?;
        let manifest = format!(
            "[package]\nname = \"runner\"\nversion = \"0.0.0\"\nedition = \"2024\"\n\n\
             [dependencies]\ndiagrams = {{ path = {:?} }}\n\n[workspace]\n",
            source.display().to_string()
        );
        std::fs::write(at.join("Cargo.toml"), manifest).map_err(io)?;
        std::fs::write(at.join("src/main.rs"), RUNNER).map_err(io)?;
        let target = at.join("target");
        let mut cargo = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
        cargo.args(["build", "--quiet", "--release", "--message-format", "json-render-diagnostics", "--manifest-path"]);
        // A folder for what is in between, if one is set, would be shared by both builds.
        cargo.arg(at.join("Cargo.toml")).arg("--target-dir").arg(&target).env("CARGO_BUILD_BUILD_DIR", &target);
        let messages = succeeded("cargo build", cargo.current_dir(root).output())?;
        Ok(Runner { program: executable(&messages).ok_or("builds, but cargo names no program")? })
    }

    /// One round: each source in order, `None` where this revision does not parse it. Cargo has no
    /// part in it: it would build again if the working tree changed after the first round.
    pub fn round(&self, sources: &[PathBuf]) -> Result<Vec<Option<Drawn>>, String> {
        let out = succeeded("the runner", Command::new(&self.program).args(sources).output())?;
        let drawn = out.lines().map(read).collect::<Result<Vec<_>, _>>()?;
        if drawn.len() == sources.len() { Ok(drawn) } else { Err(format!("the runner drew {} of {}", drawn.len(), sources.len())) }
    }
}

fn read(line: &str) -> Result<Option<Drawn>, String> {
    if line == "-" {
        return Ok(None);
    }
    let drawn = line
        .split_once(' ')
        .and_then(|(nanos, hash)| Some(Drawn { millis: nanos.parse::<f64>().ok()? / 1e6, hash: u64::from_str_radix(hash, 16).ok()? }));
    drawn.map(Some).ok_or_else(|| format!("the runner printed {line:?}"))
}

/// What a command that did its work printed, or what it said went wrong.
pub fn succeeded(name: &str, ran: std::io::Result<Output>) -> Result<String, String> {
    let out = ran.map_err(|e| format!("{name} did not start: {e}"))?;
    if !out.status.success() {
        return Err(format!("{name} failed:\n{}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_of_the_runner_is_read() {
        assert_eq!(read("1500000 ff"), Ok(Some(Drawn { millis: 1.5, hash: 255 })));
        assert_eq!(read("-"), Ok(None));
        assert!(read("warning: 3").is_err());
    }
}
