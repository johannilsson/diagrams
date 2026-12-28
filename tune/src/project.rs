//! A copy of the project with its own values, built and run apart from every other: copies
//! that share a build folder all come out as the same binary.

use std::path::{Path, PathBuf};
use std::process::Command;

/// One example as a build draws it: only its light colours, and only its dark ones.
#[derive(Debug, Clone, PartialEq)]
pub struct Drawing {
    pub light: String,
    pub dark: String,
}

/// What a build of the crate needs, less `src/style.rs`. Cargo wants every member there.
const PARTS: [&str; 5] = ["Cargo.toml", "Cargo.lock", "src", "web", "tune"];

fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
    if from.is_dir() {
        std::fs::create_dir_all(to)?;
        for entry in std::fs::read_dir(from)? {
            let entry = entry?;
            copy(&entry.path(), &to.join(entry.file_name()))?;
        }
        return Ok(());
    }
    std::fs::copy(from, to).map(|_| ())
}

/// Makes `to` a copy of the project at `root`, with `style` for its `src/style.rs`.
pub fn write(root: &Path, to: &Path, style: &str) -> std::io::Result<()> {
    let source = to.join("source");
    if source.exists() {
        std::fs::remove_dir_all(&source)?;
    }
    std::fs::create_dir_all(&source)?;
    for part in PARTS {
        copy(&root.join(part), &source.join(part))?;
    }
    std::fs::write(source.join("src/style.rs"), style)
}

/// Builds the copy at `at` and draws `examples` with it, or says what went wrong.
pub fn draw(at: &Path, examples: &[PathBuf]) -> Result<Vec<Drawing>, String> {
    let target = at.join("target");
    let built = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
        .args(["build", "--quiet", "--locked", "--package", "diagrams", "--jobs", "1", "--config", "profile.dev.debug=false"])
        .arg("--target-dir")
        .arg(&target)
        .current_dir(at.join("source"))
        // Would put the binary somewhere else.
        .env_remove("CARGO_BUILD_TARGET")
        .output()
        .map_err(|e| format!("cargo did not start: {e}"))?;
    if !built.status.success() {
        return Err(format!("does not build:\n{}", String::from_utf8_lossy(&built.stderr).trim()));
    }
    let binary = target.join("debug").join(format!("diagrams{}", std::env::consts::EXE_SUFFIX));
    examples.iter().map(|e| Ok(Drawing { light: render(&binary, e, "light")?, dark: render(&binary, e, "dark")? })).collect()
}

fn render(binary: &Path, example: &Path, scheme: &str) -> Result<String, String> {
    let drawn = Command::new(binary).arg("render").arg(example).args(["--scheme", scheme]).output();
    let drawn = drawn.map_err(|e| format!("{} did not start: {e}", binary.display()))?;
    if !drawn.status.success() {
        return Err(format!("does not draw {}:\n{}", example.display(), String::from_utf8_lossy(&drawn.stderr).trim()));
    }
    String::from_utf8(drawn.stdout).map_err(|e| format!("{}: {e}", example.display()))
}
