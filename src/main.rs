//! The command line: render one file, build many next to their sources, or check
//! that the SVGs next to their sources are what the sources give now.

use diagrams::{Diagram, Scheme};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "usage:
  diagrams render <file.diagram> [-o <file.svg>]   the SVG on stdout, or in a file
      --scheme <light|dark>                        only its light or its dark colours, for a
                                                   viewer without dark mode, as in a terminal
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

fn parse_file(src: &Path) -> Result<Diagram, Failure> {
    let text = std::fs::read_to_string(src).map_err(|e| io(src, &e))?;
    diagrams::parse(&text).map_err(|e| Failure::Run(e.in_file(src).to_string()))
}

/// What `render` is told.
struct Render<'a> {
    src: &'a Path,
    out: Option<&'a str>,
    scheme: Option<Scheme>,
}

impl<'a> Render<'a> {
    /// The file and the options, in any order, each once.
    fn from_args(args: &'a [String]) -> Result<Render<'a>, Failure> {
        let usage = |why: String| Err(Failure::Usage(why));
        let (mut src, mut out, mut scheme) = (None, None, None);
        let mut args = args.iter().map(String::as_str);
        while let Some(arg) = args.next() {
            let twice = match arg {
                "-o" => match args.next() {
                    Some(file) => out.replace(file).is_some(),
                    None => return usage("-o needs a file".into()),
                },
                "--scheme" => match args.next() {
                    Some("light") => scheme.replace(Scheme::Light).is_some(),
                    Some("dark") => scheme.replace(Scheme::Dark).is_some(),
                    Some(other) => return usage(format!("--scheme is light or dark, not {other:?}")),
                    None => return usage("--scheme needs light or dark".into()),
                },
                option if option.starts_with('-') => return usage(format!("render has no option {option:?}")),
                file if src.replace(Path::new(file)).is_some() => return usage("render takes one file".into()),
                _ => false,
            };
            if twice {
                return usage(format!("a second {arg}"));
            }
        }
        match src {
            Some(src) => Ok(Render { src, out, scheme }),
            None => usage("render needs a file".into()),
        }
    }
}

fn run(args: &[String]) -> Result<(), Failure> {
    let Some((cmd, rest)) = args.split_first() else { return Err(Failure::Usage("no command".into())) };
    match cmd.as_str() {
        "-h" | "--help" | "help" => {
            println!("{USAGE}");
            Ok(())
        }
        "render" => {
            let Render { src, out, scheme } = Render::from_args(rest)?;
            let diagram = parse_file(src)?;
            let svg = scheme.map_or_else(|| diagram.render(), |scheme| diagram.render_in(scheme));
            match out {
                None | Some("-") => print!("{svg}"),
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
                match parse_file(src).map(|d| d.render()) {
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
