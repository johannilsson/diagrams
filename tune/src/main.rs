//! Compares the examples as they are with other values of the design tokens, without a
//! change to the code: each variant is a copy of the project with its values written into
//! `src/style.rs`, so whatever is worked out from them at compile time follows.

#[path = "../../tests/contrast/mod.rs"]
mod contrast;
mod pictures;
mod project;
mod report;
mod tokens;

use pictures::Compared;
use project::Drawing;
use report::{Change, Outcome, Pair};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Mutex;
use tokens::Setting;

const USAGE: &str = "usage: cargo run -p tune -- <token>=<value>[,<value>...]...
  such as track-left=6,8 label=14, which makes two variants: 6 with 14, and 8 with 14

Compares every example as it is now with each variant, and writes to target/tune/:
  report.md         what changed, the sizes, and any text that is hard to read
  compare.html      all of it side by side, in light, dark and grey
  compare.png       the same, small
  examples/*.png    each example that looks different, in full size

The pictures need Node.js with Playwright and its Chromium.
Exit status: 0 done, 1 a variant failed or looks no different from now, 2 a usage error.

The tokens in src/style.rs, which STYLE.md explains:";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("a member is inside the workspace");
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
        Ok(variants) => variants,
        Err(e) => return fail(2, e),
    };
    match run(root, &style, &variants) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => fail(1, e),
    }
}

fn name(variant: &[Setting]) -> String {
    variant.iter().map(ToString::to_string).collect::<Vec<_>>().join(" ")
}

/// Compares, writes and prints. Whether every variant worked and shows a difference.
fn run(root: &Path, style: &str, variants: &[Vec<Setting>]) -> Result<bool, String> {
    let io = |path: &Path| {
        let path = path.display().to_string();
        move |e: std::io::Error| format!("{path}: {e}")
    };
    let out = root.join("target/tune");
    std::fs::create_dir_all(&out).map_err(io(&out))?;
    // Two runs at once would build in each other's copies.
    let lock = std::fs::File::create(out.join("lock")).map_err(io(&out))?;
    lock.try_lock().map_err(|_| "another run is under way in target/tune")?;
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

    let styles =
        std::iter::once(style.to_string()).chain(variants.iter().map(|v| v.iter().fold(style.to_string(), |s, set| set.applied(&s))));
    let mut copies = vec![];
    for (i, style) in styles.enumerate() {
        let copy = out.join("builds").join(i.to_string());
        project::write(root, &copy, &style).map_err(io(&copy))?;
        copies.push(copy);
    }
    eprintln!("building now and {} variants", variants.len());
    let mut built = draw_all(&copies, &examples).into_iter();
    let now = built.next().expect("the first copy is now").map_err(|e| format!("the project as it is {e}"))?;
    let built: Vec<_> = built.collect();

    eprintln!("comparing the pictures");
    let changes = changes(&now, &built)?;
    let mut report = format!("# {}\n", variants.iter().map(|v| name(v)).collect::<Vec<_>>().join(", "));
    let mut all_show = true;
    for ((variant, drawn), changes) in variants.iter().zip(&built).zip(&changes) {
        let outcome = match drawn {
            Err(why) => Outcome::Failed(why),
            Ok(drawn) => {
                let each = example_names.iter().zip(&now).zip(drawn).zip(changes);
                Outcome::Drawn(each.map(|(((example, now), variant), change)| Pair { example, now, variant, change: *change }).collect())
            }
        };
        all_show &= outcome.shows();
        report += "\n";
        report += &report::section(&name(variant), variant.iter().all(Setting::is_todays), &outcome);
    }
    std::fs::write(&report_file, &report).map_err(io(&report_file))?;
    println!("{report}");

    let worked: Vec<(String, &Vec<Drawing>)> =
        variants.iter().zip(&built).filter_map(|(v, drawn)| Some((name(v), drawn.as_ref().ok()?))).collect();
    let mut compared: Vec<Compared> = example_names
        .iter()
        .enumerate()
        .map(|(i, example)| Compared {
            example,
            now: &now[i],
            variants: worked.iter().map(|(_, drawn)| &drawn[i]).collect(),
            changed: changes.iter().any(|c| c.get(i) == Some(&Change::Seen)),
        })
        .collect();
    // What changed first, each half in the order of the names.
    compared.sort_by_key(|c| !c.changed);
    let names: Vec<String> = worked.into_iter().map(|(name, _)| name).collect();
    std::fs::write(&page, pictures::page(&format!("Now and {}", names.join(", ")), &names, &compared)).map_err(io(&page))?;
    pictures::shoot(&page, &picture, &each)?;
    println!("Look at target/tune/compare.png, or compare.html, and target/tune/examples/ in full size.");
    Ok(all_show)
}

/// The examples' sources, in the order of their names.
fn examples(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let entries = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut found: Vec<PathBuf> = entries.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "diagram")).collect();
    found.sort();
    if found.is_empty() { Err(format!("{}: no examples", dir.display())) } else { Ok(found) }
}

type Drawn = Result<Vec<Drawing>, String>;

/// What each copy draws, built as many at a time as the machine has cores.
fn draw_all(copies: &[PathBuf], examples: &[PathBuf]) -> Vec<Drawn> {
    let next = Mutex::new(copies.iter().enumerate());
    let drawn: Mutex<Vec<(usize, Drawn)>> = Mutex::new(vec![]);
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    std::thread::scope(|scope| {
        for _ in 0..cores.min(copies.len()) {
            scope.spawn(|| {
                loop {
                    let Some((i, copy)) = next.lock().expect("no thread panics with it").next() else { break };
                    let result = project::draw(copy, examples);
                    drawn.lock().expect("no thread panics with it").push((i, result));
                }
            });
        }
    });
    let mut drawn = drawn.into_inner().expect("every thread is done");
    drawn.sort_by_key(|(i, _)| *i);
    drawn.into_iter().map(|(_, result)| result).collect()
}

/// How each example comes out of each variant, or nothing for a variant that failed.
fn changes(now: &[Drawing], built: &[Drawn]) -> Result<Vec<Vec<Change>>, String> {
    let differ = |drawn: &[Drawing], i: usize| drawn[i] != now[i];
    // Only what differs has to be looked at, with what it differs from.
    let mut svgs: Vec<&str> = vec![];
    for drawn in built.iter().flatten() {
        for i in (0..now.len()).filter(|i| differ(drawn, *i)) {
            svgs.extend([&now[i].light, &now[i].dark, &drawn[i].light, &drawn[i].dark].map(String::as_str));
        }
    }
    svgs.sort_unstable();
    svgs.dedup();
    let looks = if svgs.is_empty() { vec![] } else { pictures::looks(&svgs)? };
    let look = |svg: &String| &looks[svgs.binary_search(&svg.as_str()).expect("it was looked at")];
    let change = |drawn: &[Drawing], i: usize| {
        if !differ(drawn, i) {
            Change::None
        } else if look(&now[i].light) == look(&drawn[i].light) && look(&now[i].dark) == look(&drawn[i].dark) {
            Change::Unseen
        } else {
            Change::Seen
        }
    };
    Ok(built.iter().map(|drawn| drawn.iter().flat_map(|drawn| (0..now.len()).map(|i| change(drawn, i))).collect()).collect())
}
