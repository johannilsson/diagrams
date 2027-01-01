//! Compares the examples as they are with other values of the design tokens, without a
//! change to the code: each variant is a copy of the project with its values written into
//! `src/style.rs`, so whatever is worked out from them at compile time follows.

mod cargo;
mod compare;
#[path = "../../tests/contrast/mod.rs"]
mod contrast;
mod pictures;
mod project;
mod report;
mod tokens;

use compare::Looks;
use pictures::Compared;
use project::{Built, Drawing};
use report::{Outcome, Pair};
use std::fs::TryLockError;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::{Mutex, OnceLock};
use tokens::Setting;

const USAGE: &str = "usage: cargo run -p tune -- <token>=<value>[,<value>...]...
  such as track-left=6,8 label=14, which makes two variants: 6 with 14, and 8 with 14

Compares every example as it is now with each variant, and writes to target/tune/:
  report.md         what changed, the sizes, and any text that is hard to read
  compare.html      all of it side by side, in light, dark and grey
  compare.png       the same, small
  examples/*.png    each example that looks different, in full size

The pictures need Node.js with Playwright and its Chromium. Without them there is still a
report, which cannot say what looks the same, and compare.html.
Exit status: 0 done, 1 something failed or a variant looks no different from now, 2 a usage error.

The tokens in src/style.rs, which STYLE.md explains:";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // Where `cargo run` was asked for, as checkouts that share a target folder share this program.
    let here = std::env::var_os("CARGO_MANIFEST_DIR").unwrap_or_else(|| env!("CARGO_MANIFEST_DIR").into());
    let root = Path::new(&here).parent().expect("a member is inside the workspace");
    let fail = |code: u8, why: String| {
        eprintln!("tune: {why}");
        ExitCode::from(code)
    };
    let style = match std::fs::read_to_string(root.join("src/style.rs")) {
        Ok(style) => style,
        Err(e) => return fail(1, format!("src/style.rs: {e}")),
    };
    let tokens = match tokens::read(&style) {
        Ok(tokens) => tokens,
        Err(e) => return fail(1, e),
    };
    let help = args.iter().any(|a| a == "-h" || a == "--help");
    if help || args.is_empty() {
        println!("{USAGE}");
        for token in tokens {
            println!("  {:<16} {}", token.key(), token.value);
        }
        return ExitCode::from(if help { 0 } else { 2 });
    }
    let variants = match tokens::variants(&args, &tokens) {
        Ok(variants) => variants.into_iter().map(Variant::new).collect::<Vec<_>>(),
        Err(e) => return fail(2, e),
    };
    match run(root, &style, &variants) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => fail(1, e),
    }
}

/// Compares, writes and prints. Whether every variant worked and shows a difference.
fn run(root: &Path, style: &str, variants: &[Variant]) -> Result<bool, String> {
    let io = |path: &Path| {
        let path = path.display().to_string();
        move |e: std::io::Error| format!("{path}: {e}")
    };
    let out = root.join("target/tune");
    std::fs::create_dir_all(&out).map_err(io(&out))?;
    // Two runs at once would build in each other's copies.
    let lock = std::fs::File::create(out.join("lock")).map_err(io(&out))?;
    lock.try_lock().map_err(|e| match e {
        TryLockError::WouldBlock => "another run is under way in target/tune".to_string(),
        TryLockError::Error(e) => format!("target/tune/lock: {e}"),
    })?;
    let [report_file, page, picture, each] = ["report.md", "compare.html", "compare.png", "examples"].map(|f| out.join(f));
    // Nothing of the last run may pass for this one's.
    for old in [&report_file, &page, &picture] {
        if old.exists() {
            std::fs::remove_file(old).map_err(io(old))?;
        }
    }
    if each.exists() {
        std::fs::remove_dir_all(&each).map_err(io(&each))?;
    }
    std::fs::create_dir_all(&each).map_err(io(&each))?;

    let examples = examples(&root.join("examples"))?;
    let file_name = |p: &PathBuf| p.file_stem().expect("a source has a name").to_string_lossy().into_owned();
    let example_names: Vec<String> = examples.iter().map(file_name).collect();

    let styles = variants.iter().map(|v| v.settings.iter().fold(style.to_string(), |s, set| set.applied(&s)));
    let mut copies = vec![];
    for (i, style) in std::iter::once(style.to_string()).chain(styles).enumerate() {
        let copy = out.join("builds").join(i.to_string());
        project::write(root, &copy, &style).map_err(io(&copy))?;
        copies.push(copy);
    }
    eprintln!("building now and {} variants", variants.len());
    let mut built = build_all(&copies, &examples).into_iter();
    let now = built.next().expect("the first copy is now").map_err(|e| format!("the project as it is {e}"))?;
    let tried: Vec<Tried> = variants.iter().zip(built).map(|(variant, built)| Tried { variant, built }).collect();
    let worked: Vec<Worked> = tried.iter().filter_map(Tried::worked).collect();

    eprintln!("comparing the pictures");
    let drawings: Vec<&[Drawing]> = worked.iter().map(|w| w.built.drawings.as_slice()).collect();
    let looked = pictures::looks(root, &compare::to_look_at(&now.drawings, &drawings));
    let none = Looks::default();
    let looks = looked.as_ref().unwrap_or(&none);

    let outcomes: Vec<Outcome> = tried.iter().map(|t| outcome(t, &worked, &now, &example_names, looks)).collect();
    let names: Vec<&str> = variants.iter().map(|v| v.name.as_str()).collect();
    let sections = variants.iter().zip(&outcomes).map(|(v, outcome)| format!("\n{}", report::section(&v.name, &v.todays(), outcome)));
    let report = format!("# {}\n{}", names.join(", "), sections.collect::<String>());
    std::fs::write(&report_file, &report).map_err(io(&report_file))?;
    println!("{report}");

    let mut compared: Vec<Compared> = example_names
        .iter()
        .enumerate()
        .map(|(i, example)| {
            let variants: Vec<&Drawing> = drawings.iter().map(|d| &d[i]).collect();
            let changed = variants.iter().any(|then| looks.same(&now.drawings[i], then) != Some(true));
            Compared { example, now: &now.drawings[i], variants, changed }
        })
        .collect();
    // What changed first, each half in the order of the names.
    compared.sort_by_key(|c| !c.changed);
    let names: Vec<String> = worked.iter().map(|w| w.variant.name.clone()).collect();
    let title = ["Now"].into_iter().chain(names.iter().map(String::as_str)).collect::<Vec<_>>().join(", ");
    std::fs::write(&page, pictures::page(&title, &names, &compared)).map_err(io(&page))?;
    looked?;
    pictures::shoot(root, &page, &picture, &each)?;
    println!("Look at target/tune/compare.png, or compare.html, and target/tune/examples/ in full size.");
    Ok(outcomes.iter().all(Outcome::shows))
}

/// Values to try together.
struct Variant {
    name: String,
    settings: Vec<Setting>,
}

impl Variant {
    fn new(settings: Vec<Setting>) -> Variant {
        Variant { name: settings.iter().map(ToString::to_string).collect::<Vec<_>>().join(" "), settings }
    }

    /// Those of its values that the code has now.
    fn todays(&self) -> Vec<String> {
        self.settings.iter().filter(|s| s.is_todays()).map(ToString::to_string).collect()
    }
}

/// A variant with what its copy came to.
struct Tried<'a> {
    variant: &'a Variant,
    built: Result<Built, String>,
}

/// A variant that builds and draws.
struct Worked<'a> {
    variant: &'a Variant,
    built: &'a Built,
}

impl Tried<'_> {
    fn worked(&self) -> Option<Worked<'_>> {
        self.built.as_ref().ok().map(|built| Worked { variant: self.variant, built })
    }
}

fn outcome<'a>(tried: &'a Tried, worked: &[Worked<'a>], now: &'a Built, examples: &'a [String], looks: &Looks) -> Outcome<'a> {
    let built = match &tried.built {
        Ok(built) => built,
        Err(why) => return Outcome::Failed(why),
    };
    let same = |other: &Worked| other.built.drawings.iter().zip(&built.drawings).all(|(a, b)| looks.same(a, b) == Some(true));
    let before = worked.iter().take_while(|w| !std::ptr::eq(w.variant, tried.variant));
    Outcome::Drawn {
        pairs: examples
            .iter()
            .zip(now.drawings.iter().zip(&built.drawings))
            .map(|(example, (now, variant))| Pair { example, now, variant, change: looks.change(now, variant) })
            .collect(),
        same_program: built.binary == now.binary,
        alike: before.filter(|w| same(w)).map(|w| w.variant.name.as_str()).collect(),
    }
}

/// The examples' sources, in the order of their names.
fn examples(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let failed = |e: std::io::Error| format!("{}: {e}", dir.display());
    let entries: Vec<_> = std::fs::read_dir(dir).and_then(Iterator::collect).map_err(failed)?;
    let paths = entries.iter().map(std::fs::DirEntry::path);
    let mut found: Vec<PathBuf> = paths.filter(|p| p.extension().is_some_and(|e| e == "diagram")).collect();
    found.sort();
    if found.is_empty() { Err(format!("{}: no examples", dir.display())) } else { Ok(found) }
}

/// What each copy came to, in their order, built as many at a time as the machine has cores.
fn build_all(copies: &[PathBuf], examples: &[PathBuf]) -> Vec<Result<Built, String>> {
    let results: Vec<OnceLock<Result<Built, String>>> = copies.iter().map(|_| OnceLock::new()).collect();
    let next = Mutex::new(copies.iter().zip(&results));
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    std::thread::scope(|scope| {
        for _ in 0..cores.min(copies.len()) {
            scope.spawn(|| {
                loop {
                    let Some((copy, result)) = next.lock().expect("no thread panics with it").next() else { break };
                    result.set(project::build(copy, examples)).expect("each copy is built once");
                }
            });
        }
    });
    results.into_iter().map(|r| r.into_inner().expect("every thread is done")).collect()
}
