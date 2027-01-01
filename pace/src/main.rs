//! Times how long the sources take to draw now and at another revision, side by side on this
//! machine: a time means little by itself, and nothing beside one from another machine.

mod build;
#[path = "../../tune/src/cargo.rs"]
mod cargo;
mod report;
mod sources;

use build::{Drawn, Runner, succeeded};
use report::Timed;
use std::fs::TryLockError;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const USAGE: &str = "usage: cargo run -p pace [-- <revision>]

Times how long each golden picture, each example and a few larger flows take to draw, in the
working tree and at <revision>, which is origin/main if you name none. Run `git fetch` first, so
that origin/main is not an old one. Both draw the sources of the working tree. Prints what changed and the slowest, and writes every source to target/pace/report.md.

A time is the fastest of several rounds. Close other programs that are busy while it runs.
Exit status: 0 done, whatever the times are, 1 something failed, 2 a usage error.";

/// The two take turns, so that a busy moment of the machine does not count against only one.
const ROUNDS: usize = 5;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let revision = match args.as_slice() {
        [] => "origin/main",
        [help] if help == "-h" || help == "--help" => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        [revision] if !revision.starts_with('-') => revision,
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    // Where `cargo run` was asked for, as checkouts that share a target folder share this program.
    let here = std::env::var_os("CARGO_MANIFEST_DIR").unwrap_or_else(|| env!("CARGO_MANIFEST_DIR").into());
    let root = Path::new(&here).parent().expect("a member is inside the workspace");
    match run(root, revision) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("pace: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run(root: &Path, revision: &str) -> Result<(), String> {
    let io = |path: &Path| {
        let path = path.display().to_string();
        move |e: std::io::Error| format!("{path}: {e}")
    };
    let out = root.join("target/pace");
    std::fs::create_dir_all(&out).map_err(io(&out))?;
    // Two runs at once would slow each other down.
    let lock = std::fs::File::create(out.join("lock")).map_err(io(&out))?;
    lock.try_lock().map_err(|e| match e {
        TryLockError::WouldBlock => "another run is under way in target/pace".to_string(),
        TryLockError::Error(e) => format!("target/pace/lock: {e}"),
    })?;

    let source = out.join("before/source");
    let commit = check_out(root, revision, &source)?;
    let sources = sources::all(root, &out.join("made")).map_err(io(root))?;
    eprintln!("building {revision} ({commit}) and the working tree");
    let (before, now) = std::thread::scope(|scope| {
        let before = scope.spawn(|| Runner::build(root, &out.join("before/runner"), &source));
        let now = Runner::build(root, &out.join("now/runner"), root);
        (before.join().expect("a build does not panic"), now)
    });
    let before = before.map_err(|e| format!("{revision}: {e}"))?;
    let now = now.map_err(|e| format!("the working tree: {e}"))?;

    let (mut of_before, mut of_now) = (vec![], vec![]);
    for round in 1..=ROUNDS {
        eprintln!("timing {} sources, round {round} of {ROUNDS}", sources.len());
        of_before.push(before.round(&sources)?);
        of_now.push(now.round(&sources)?);
    }
    let timed: Vec<Timed> = sources
        .iter()
        .enumerate()
        .map(|(i, source)| Timed { name: name(source), before: rounds_of(&of_before, i), now: rounds_of(&of_now, i) })
        .collect();

    let file = out.join("report.md");
    std::fs::write(&file, report::report(revision, &timed, true)).map_err(io(&file))?;
    println!("{}", report::report(revision, &timed, false));
    println!("Every source is in target/pace/report.md.");
    Ok(())
}

fn name(source: &Path) -> String {
    source.file_stem().expect("a source has a name").to_string_lossy().into_owned()
}

/// What each round says of the source at `i`.
fn rounds_of(rounds: &[Vec<Option<Drawn>>], i: usize) -> Vec<Drawn> {
    rounds.iter().filter_map(|round| round[i]).collect()
}

/// Puts the project as it was at `revision` in `to`, and gives the commit's short name. The
/// repository and its working tree stay as they are.
fn check_out(root: &Path, revision: &str, to: &Path) -> Result<String, String> {
    let git = |args: &[&str]| Command::new("git").args(args).current_dir(root).output();
    let commit = succeeded("git", git(&["rev-parse", "--short", "--verify", "--end-of-options", &format!("{revision}^{{commit}}")]))
        .map_err(|e| format!("no revision {revision:?} here; fetch it, or name another. {e}"))?;
    let commit = commit.trim().to_string();
    if to.exists() {
        std::fs::remove_dir_all(to).map_err(|e| format!("{}: {e}", to.display()))?;
    }
    std::fs::create_dir_all(to).map_err(|e| format!("{}: {e}", to.display()))?;
    let archive: PathBuf = to.with_extension("tar");
    let packed = Command::new("git").args(["archive", "--format=tar", "--output"]).arg(&archive).arg(&commit).current_dir(root).output();
    succeeded("git archive", packed)?;
    // `-m` dates the files now. With the commit's date, an older commit than the one built last
    // looks unchanged to cargo, which would then time that one again.
    succeeded("tar", Command::new("tar").arg("-xmf").arg(&archive).arg("-C").arg(to).output())?;
    Ok(commit)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::SystemTime;

    /// Cargo builds again what is newer than its last build, and not what is only different.
    #[test]
    fn what_is_checked_out_is_newer_than_any_build() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("a member is inside the workspace");
        let stamp = root.join("target/pace-test/stamp");
        std::fs::create_dir_all(stamp.parent().unwrap()).unwrap();
        std::fs::write(&stamp, "").unwrap();
        let changed = |path: &Path| -> SystemTime { std::fs::metadata(path).unwrap().modified().unwrap() };
        let source = root.join("target/pace-test/source");
        check_out(root, "HEAD", &source).unwrap();
        assert!(changed(&source.join("src/lib.rs")) >= changed(&stamp));
    }
}
