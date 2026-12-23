//! The command line: render one file, build many next to their sources, or check
//! that the SVGs next to their sources are what the sources give now.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "usage:
  diagrams render <file.diagram> [-o <file.svg>]   the SVG on stdout, or in a file
  diagrams build <file.diagram>...                 each as <file>.svg beside its source
  diagrams check <file.diagram>...                 fail if a <file>.svg beside its source is missing or out of date

Exit status: 0 done, 1 a diagram is wrong or out of date, 2 a usage error.";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(f) => {
            eprintln!("{f}");
            ExitCode::from(f.code())
        }
    }
}

/// Why a run did not finish: each kind of failure has its exit status.
enum Failure {
    /// The arguments were wrong; the usage follows the message.
    Usage(String),
    /// A diagram is wrong or out of date, or a file could not be read or written.
    Run(String),
}

impl Failure {
    fn code(&self) -> u8 {
        match self {
            Failure::Run(_) => 1,
            Failure::Usage(_) => 2,
        }
    }
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Failure::Usage(msg) => write!(f, "diagrams: {msg}\n{USAGE}"),
            Failure::Run(msg) => f.write_str(msg),
        }
    }
}

/// A path as a message has it: a name can hold control characters, which a terminal obeys.
fn shown(path: &Path) -> String {
    let show = |c: char| if c.is_control() { c.escape_default().to_string() } else { c.to_string() };
    path.display().to_string().chars().map(show).collect()
}

fn io(path: &Path, e: &std::io::Error) -> Failure {
    Failure::Run(format!("{}: {e}", shown(path)))
}

fn svg_path(src: &Path) -> PathBuf {
    src.with_extension("svg")
}

/// Whether `build` and `check` take the file.
fn is_source(path: &Path) -> bool {
    path.extension().is_some_and(|e| e == "diagram")
}

fn render_file(src: &Path) -> Result<String, Failure> {
    let text = std::fs::read_to_string(src).map_err(|e| io(src, &e))?;
    diagrams::render(&text).map_err(|e| Failure::Run(e.in_file(src).to_string()))
}

fn run(args: &[String]) -> Result<(), Failure> {
    let Some((cmd, rest)) = args.split_first() else { return Err(Failure::Usage("no command".into())) };
    match cmd.as_str() {
        "-h" | "--help" | "help" => {
            println!("{USAGE}");
            Ok(())
        }
        "render" => {
            let (src, out) = match rest {
                [src] => (src, None),
                [src, o, out] if o == "-o" => (src, Some(out)),
                _ => return Err(Failure::Usage("render takes one file, and optionally -o <file.svg>".into())),
            };
            let svg = render_file(Path::new(src))?;
            match out {
                None => print!("{svg}"),
                Some(out) if out == "-" => print!("{svg}"),
                Some(out) => std::fs::write(out, svg).map_err(|e| io(Path::new(out), &e))?,
            }
            Ok(())
        }
        "build" | "check" => {
            if rest.is_empty() {
                return Err(Failure::Usage(format!("{cmd} needs at least one file")));
            }
            // Every argument is checked before any file is written.
            let srcs: Vec<&Path> = rest.iter().map(Path::new).collect();
            if let Some(src) = srcs.iter().find(|s| !is_source(s)) {
                return Err(Failure::Usage(format!("{}: expected a .diagram file", shown(src))));
            }
            let mut failed = vec![];
            for src in srcs {
                let out = svg_path(src);
                match render_file(src) {
                    Err(e) => failed.push(e.to_string()),
                    Ok(svg) if cmd == "build" => std::fs::write(&out, svg).map_err(|e| io(&out, &e))?,
                    Ok(svg) => match std::fs::read_to_string(&out) {
                        Ok(have) if have == svg => {}
                        Ok(_) => failed.push(format!("{}: out of date; run `diagrams build {}`", shown(&out), shown(src))),
                        Err(_) => failed.push(format!("{}: missing; run `diagrams build {}`", shown(&out), shown(src))),
                    },
                }
            }
            if failed.is_empty() { Ok(()) } else { Err(Failure::Run(failed.join("\n"))) }
        }
        other => Err(Failure::Usage(format!("unknown command {other:?}"))),
    }
}
