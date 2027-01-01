//! Both revisions' rounds to a table that can go in a pull request.

use crate::build::Drawn;

/// The times move by themselves by less than this, as a share, so it is not called a change.
const NOISE: f64 = 0.10;
/// How many of the slowest sources are shown when nothing about them changed.
const SLOWEST: usize = 5;

/// One source as both revisions drew it. Each has a `Drawn` for every round, or none
/// at all where that revision does not parse the source.
#[derive(Debug)]
pub struct Timed {
    pub name: String,
    pub before: Vec<Drawn>,
    pub now: Vec<Drawn>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Pace {
    Faster,
    Slower,
    Same,
    /// One of the two does not draw it.
    Unknown,
}

/// The fastest round: whatever else the machine did only ever added to it.
fn fastest(rounds: &[Drawn]) -> Option<f64> {
    rounds.iter().map(|d| d.millis).min_by(f64::total_cmp)
}

impl Timed {
    fn times(&self) -> Option<(f64, f64)> {
        Some((fastest(&self.before)?, fastest(&self.now)?))
    }

    /// A change is more than noise, and nearly every round has to agree.
    fn pace(&self) -> Pace {
        let Some((before, now)) = self.times() else { return Pace::Unknown };
        let rounds = self.before.iter().zip(&self.now);
        let agree = |slower: bool| rounds.clone().filter(|(b, n)| (n.millis > b.millis) == slower).count() + 1 >= self.now.len();
        if now > before * (1.0 + NOISE) && agree(true) {
            Pace::Slower
        } else if before > now * (1.0 + NOISE) && agree(false) {
            Pace::Faster
        } else {
            Pace::Same
        }
    }

    fn same_picture(&self) -> bool {
        self.before.first().map(|d| d.hash) == self.now.first().map(|d| d.hash)
    }

    fn row(&self) -> String {
        let time = |rounds: &[Drawn]| fastest(rounds).map_or("does not parse".into(), |t| format!("{t:.2} ms"));
        let change = match (self.pace(), self.times()) {
            (Pace::Slower | Pace::Faster, Some((before, now))) => format!("**{:+.0}%**", (now / before - 1.0) * 100.0),
            (Pace::Same, _) => "about the same".into(),
            _ => "–".into(),
        };
        let picture = if self.same_picture() { "same" } else { "**changed**" };
        format!("| {} | {} | {} | {change} | {picture} |\n", self.name, time(&self.before), time(&self.now))
    }
}

/// The report: what changed and the slowest, or with `all` every source.
pub fn report(revision: &str, timed: &[Timed], all: bool) -> String {
    let count = |pace: Pace| timed.iter().filter(|t| t.pace() == pace).count();
    let pictures = timed.iter().filter(|t| !t.same_picture()).count();
    let (before, now) = timed.iter().filter_map(Timed::times).fold((0.0, 0.0), |sum, t| (sum.0 + t.0, sum.1 + t.1));

    let mut order: Vec<&Timed> = timed.iter().collect();
    let slowest = |t: &Timed| fastest(&t.now).or(fastest(&t.before)).unwrap_or(0.0);
    order.sort_by(|a, b| slowest(b).total_cmp(&slowest(a)));
    let shown = order.iter().enumerate().filter(|(i, t)| all || *i < SLOWEST || t.pace() != Pace::Same || !t.same_picture());
    let rows: String = shown.map(|(_, t)| t.row()).collect();

    format!(
        "{} sources: {} faster, {} slower, {pictures} with another picture.\n\
         One of each takes {before:.0} ms at {revision} and {now:.0} ms now.\n\n\
         | Source | {revision} | Now | Time | Picture |\n| --- | ---: | ---: | ---: | --- |\n{rows}",
        timed.len(),
        count(Pace::Faster),
        count(Pace::Slower),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn timed(before: &[f64], now: &[f64]) -> Timed {
        let drawn = |times: &[f64]| times.iter().map(|&millis| Drawn { millis, hash: 1 }).collect();
        Timed { name: "a".into(), before: drawn(before), now: drawn(now) }
    }

    #[test]
    fn a_change_is_more_than_noise_and_most_rounds_agree() {
        assert_eq!(timed(&[10.0, 11.0, 10.0], &[13.0, 12.0, 13.0]).pace(), Pace::Slower);
        assert_eq!(timed(&[13.0, 12.0, 13.0], &[10.0, 11.0, 10.0]).pace(), Pace::Faster);
        assert_eq!(timed(&[10.0, 10.0, 10.0], &[10.9, 10.9, 10.9]).pace(), Pace::Same, "within the noise");
        assert_eq!(timed(&[10.0, 20.0, 20.0], &[12.0, 12.0, 12.0]).pace(), Pace::Same, "one lucky round");
        assert_eq!(timed(&[10.0, 30.0, 10.0], &[13.0, 13.0, 13.0]).pace(), Pace::Slower, "one round disturbed");
        assert_eq!(timed(&[], &[10.0]).pace(), Pace::Unknown);
    }

    #[test]
    fn what_changed_is_shown_however_fast_it_is() {
        let mut many: Vec<Timed> = (0..9).map(|i| Timed { name: format!("slow-{i}"), ..timed(&[50.0], &[50.0]) }).collect();
        many.push(Timed { name: "slower".into(), ..timed(&[1.0], &[2.0]) });
        let mut redrawn = Timed { name: "redrawn".into(), ..timed(&[1.0], &[1.0]) };
        redrawn.now[0].hash = 2;
        many.push(redrawn);
        many.push(Timed { name: "new".into(), ..timed(&[], &[1.0]) });
        let short = report("main", &many, false);
        assert!(short.contains("| slower | 1.00 ms | 2.00 ms | **+100%** | same |"), "{short}");
        assert!(short.contains("| redrawn | 1.00 ms | 1.00 ms | about the same | **changed** |"), "{short}");
        assert!(short.contains("| new | does not parse | 1.00 ms | – | **changed** |"), "{short}");
        assert_eq!(short.matches("| slow-").count(), SLOWEST);
        assert_eq!(report("main", &many, true).matches("| slow-").count(), 9);
    }
}
