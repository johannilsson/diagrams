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
const PARTS: [&str; 6] = ["Cargo.toml", "Cargo.lock", "src", "web", "tune", "pace"];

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

/// What a copy came to.
#[derive(Debug)]
pub struct Built {
    /// The program itself: the same one for the same values, wherever the copy is.
    pub binary: Vec<u8>,
    /// As many as there are examples, in their order.
    pub drawings: Vec<Drawing>,
}

/// Builds the copy at `at` and draws `examples` with it, or says what went wrong.
pub fn build(at: &Path, examples: &[PathBuf]) -> Result<Built, String> {
    let target = at.join("target");
    let built = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
        .args(["build", "--quiet", "--locked", "--package", "diagrams", "--jobs", "1", "--config", "profile.dev.debug=false"])
        .args(["--message-format", "json-render-diagnostics"])
        .arg("--target-dir")
        .arg(&target)
        // A folder for what is in between, if one is set, would be shared by every copy.
        .env("CARGO_BUILD_BUILD_DIR", &target)
        .current_dir(at.join("source"))
        .output()
        .map_err(|e| format!("cargo did not start: {e}"))?;
    if !built.status.success() {
        return Err(format!("does not build:\n{}", String::from_utf8_lossy(&built.stderr).trim()));
    }
    // Where the binary is depends on cargo's settings, and one of an earlier run may be elsewhere.
    let binary = executable(&String::from_utf8_lossy(&built.stdout)).ok_or("builds, but cargo names no binary")?;
    let drawings = examples.iter().map(|e| Ok(Drawing { light: render(&binary, e, "light")?, dark: render(&binary, e, "dark")? }));
    let drawings = drawings.collect::<Result<_, String>>()?;
    Ok(Built { binary: std::fs::read(&binary).map_err(|e| format!("{}: {e}", binary.display()))?, drawings })
}

/// The binary that cargo's messages, in JSON, say it made.
fn executable(messages: &str) -> Option<PathBuf> {
    let (_, from) = messages.split_once(r#""executable":""#)?;
    let mut path = String::new();
    let mut chars = from.chars();
    loop {
        match chars.next()? {
            '"' => return Some(path.into()),
            // A path has a quote or a backslash to escape, and nothing else worth the trouble.
            '\\' => path.push(chars.next()?),
            c => path.push(c),
        }
    }
}

fn render(binary: &Path, example: &Path, scheme: &str) -> Result<String, String> {
    let drawn = Command::new(binary).arg("render").arg(example).args(["--scheme", scheme]).output();
    let drawn = drawn.map_err(|e| format!("{} did not start: {e}", binary.display()))?;
    if !drawn.status.success() {
        return Err(format!("does not draw {}:\n{}", example.display(), String::from_utf8_lossy(&drawn.stderr).trim()));
    }
    let svg = String::from_utf8(drawn.stdout).map_err(|e| format!("{}: {e}", example.display()))?;
    if has_no_number(&svg) {
        return Err(format!("draws {} with something that is no number, as when a value of 0 is divided by", example.display()));
    }
    Ok(svg)
}

/// Whether a calculation in `svg` came to nothing that can be drawn.
fn has_no_number(svg: &str) -> bool {
    svg.split(|c: char| !c.is_alphanumeric()).any(|word| matches!(word, "NaN" | "inf"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two copies are two programs, also where cargo is set to put what it builds in one
    /// folder for all, or in one named for the machine.
    #[test]
    fn each_copy_has_its_own_values_whatever_cargo_is_set_to() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("a member is inside the workspace");
        let at = root.join("target/tune-test");
        std::fs::create_dir_all(at.join(".cargo")).unwrap();
        let rustc = Command::new("rustc").arg("-vV").output().unwrap();
        let rustc = String::from_utf8(rustc.stdout).unwrap();
        let machine = rustc.lines().find_map(|l| l.strip_prefix("host: ")).unwrap();
        std::fs::write(at.join(".cargo/config.toml"), format!("[build]\nbuild-dir = \"shared\"\ntarget = \"{machine}\"\n")).unwrap();

        let style = std::fs::read_to_string(root.join("src/style.rs")).unwrap();
        let token = crate::tokens::read(&style).unwrap().into_iter().find(|t| t.key() == "track-left").unwrap();
        let thick = token.set("9.3").unwrap().applied(&style);
        let example = [root.join("examples/progress.diagram")];
        let copy = &|name: &str, style: &str| {
            write(root, &at.join(name), style).unwrap();
            build(&at.join(name), &example).unwrap()
        };
        let [now, again, then] = std::thread::scope(|scope| {
            [("now", &style), ("again", &style), ("then", &thick)]
                .map(|(name, style)| scope.spawn(move || copy(name, style)))
                .map(|copied| copied.join().unwrap())
        });
        let reached = |built: &Built| built.drawings[0].light.contains(".track.t-muted{stroke-width:9.3}");
        assert!(reached(&then) && !reached(&now), "the value reaches its own picture");
        assert!(now.binary == again.binary && now.binary != then.binary, "a program is told by its values");
    }

    #[test]
    fn a_picture_with_no_number_in_it_is_told() {
        assert!(has_no_number(r#"<path d="M0 NaN"/>"#) && has_no_number(r#"<path d="M-inf 0"/>"#));
        assert!(!has_no_number("<text>info</text>"));
    }

    #[test]
    fn the_binary_is_where_cargo_says() {
        let messages = r#"{"executable":null}
{"reason":"compiler-artifact","executable":"C:\\a \"b\"\\d.exe","fresh":true}"#;
        assert_eq!(executable(messages), Some(PathBuf::from(r#"C:\a "b"\d.exe"#)));
        assert_eq!(executable("{}"), None);
    }
}
