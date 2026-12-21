//! The command line: render one file, build many next to their sources, or check
//! that the SVGs next to their sources are what the sources give now.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "usage:
  diagrams render <file.toml> [-o <file.svg>]   the SVG on stdout, or in a file
  diagrams build <file.toml>...                 each as <file>.svg beside its source
  diagrams check <file.toml>...                 fail if a <file>.svg beside its source is missing or out of date

Exit status: 0 done, 1 a diagram is wrong or out of date, 2 a usage error.";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err((code, msg)) => {
            eprintln!("{msg}");
            ExitCode::from(code)
        }
    }
}

fn usage(msg: &str) -> (u8, String) {
    (2, format!("diagrams: {msg}\n{USAGE}"))
}

fn svg_path(src: &Path) -> PathBuf {
    src.with_extension("svg")
}

fn render_file(src: &Path) -> Result<String, (u8, String)> {
    let text = std::fs::read_to_string(src).map_err(|e| (1, format!("{}: {e}", src.display())))?;
    // `file:line:column: message`, as compilers write it, so editors can jump there.
    diagrams::render(&text).map_err(|e| (1, format!("{}{}{e}", src.display(), if e.location().is_some() { ":" } else { ": " })))
}

fn run(args: &[String]) -> Result<(), (u8, String)> {
    let Some((cmd, rest)) = args.split_first() else { return Err(usage("no command")) };
    match cmd.as_str() {
        "-h" | "--help" | "help" => {
            println!("{USAGE}");
            Ok(())
        }
        "render" => {
            let (src, out) = match rest {
                [src] => (src, None),
                [src, o, out] if o == "-o" => (src, Some(out)),
                _ => return Err(usage("render takes one file, and optionally -o <file.svg>")),
            };
            let svg = render_file(Path::new(src))?;
            match out {
                None => print!("{svg}"),
                Some(out) if out == "-" => print!("{svg}"),
                Some(out) => std::fs::write(out, svg).map_err(|e| (1, format!("{out}: {e}")))?,
            }
            Ok(())
        }
        "build" | "check" => {
            if rest.is_empty() {
                return Err(usage(&format!("{cmd} needs at least one file")));
            }
            let mut failed = vec![];
            for src in rest {
                let src = Path::new(src);
                if src.extension().and_then(|e| e.to_str()) != Some("toml") {
                    return Err(usage(&format!("{}: expected a .toml file", src.display())));
                }
                let out = svg_path(src);
                match render_file(src) {
                    Err((_, e)) => failed.push(e),
                    Ok(svg) if cmd == "build" => std::fs::write(&out, svg).map_err(|e| (1, format!("{}: {e}", out.display())))?,
                    Ok(svg) => match std::fs::read_to_string(&out) {
                        Ok(have) if have == svg => {}
                        Ok(_) => failed.push(format!("{}: out of date; run `diagrams build {}`", out.display(), src.display())),
                        Err(_) => failed.push(format!("{}: missing; run `diagrams build {}`", out.display(), src.display())),
                    },
                }
            }
            if failed.is_empty() { Ok(()) } else { Err((1, failed.join("\n"))) }
        }
        other => Err(usage(&format!("unknown command {other:?}"))),
    }
}
