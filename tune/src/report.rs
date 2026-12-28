//! What a comparison comes to, in Markdown.

use crate::compare::Change;
use crate::contrast::{LEAST, readings};
use crate::pictures::Size;
use crate::project::Drawing;
use std::fmt::Write;

/// An example now and in a variant.
pub struct Pair<'a> {
    pub example: &'a str,
    pub now: &'a Drawing,
    pub variant: &'a Drawing,
    pub change: Change,
}

/// What a variant came to.
pub enum Outcome<'a> {
    Failed(&'a str),
    Drawn {
        pairs: Vec<Pair<'a>>,
        /// Whether its program is byte for byte the one there is now.
        same_program: bool,
        /// The variants before it that look the same as it does.
        alike: Vec<&'a str>,
    },
}

/// Whether there is, or may be, something to look at.
fn shows(change: Change) -> bool {
    matches!(change, Change::Seen | Change::NotLookedAt)
}

impl Outcome<'_> {
    pub fn shows(&self) -> bool {
        matches!(self, Outcome::Drawn { pairs, .. } if pairs.iter().any(|p| shows(p.change)))
    }
}

/// The part of the report about the variant `name`, of which `todays` are values the code has now.
pub fn section(name: &str, todays: &[String], outcome: &Outcome) -> String {
    let mut out = format!("## {name}\n\n");
    let (pairs, same_program, alike) = match outcome {
        Outcome::Failed(why) => {
            let _ = writeln!(out, "**Failed.** It {why}");
            return out;
        }
        Outcome::Drawn { pairs, same_program, alike } => (pairs, *same_program, alike),
    };
    let count = |change| pairs.iter().filter(|p| p.change == change).count();
    let unseen = count(Change::Unseen);
    if outcome.shows() {
        let not_looked_at = count(Change::NotLookedAt);
        if not_looked_at > 0 {
            let _ = writeln!(
                out,
                "{not_looked_at} of {} examples have another SVG. No browser looked at them, so some may look the same.",
                pairs.len()
            );
        } else {
            let _ = writeln!(out, "{} of {} examples look different.", count(Change::Seen), pairs.len());
        }
        if unseen > 0 {
            let _ = writeln!(out, "In {unseen} more the SVG differs but looks the same.");
        }
        if !alike.is_empty() {
            let _ = writeln!(out, "\n**WARNING: it looks the same as {}.**", alike.join(" and as "));
        }
        if !todays.is_empty() {
            let _ = writeln!(out, "\nAs it is now already: {}.", todays.join(", "));
        }
        out += "\n| Example | Now | Then |\n|---|---|---|\n";
        for p in pairs.iter().filter(|p| shows(p.change)) {
            let (now, then) = (Size::of(&p.now.light), Size::of(&p.variant.light));
            let then = if now == then { "the same size".to_string() } else { then.to_string() };
            let _ = writeln!(out, "| {} | {now} | {then} |", p.example);
        }
    } else {
        let why = if same_program {
            "It builds to the very program there is now, so these are the values there are now."
        } else if unseen > 0 {
            "The SVGs differ, but no example shows what the value is for, or the difference is too small to see."
        } else {
            "The SVGs are byte for byte the same: no example uses the value, or it is rounded to what it was."
        };
        let _ = writeln!(out, "**WARNING: no example looks any different from now.** {why}");
    }
    out + "\n" + &contrasts(pairs)
}

/// Texts that are hard to read in the same places, in the examples that share their colours.
struct Low<'a> {
    texts: Vec<String>,
    scheme: &'static str,
    /// What they stand on there, with the contrast and what that is now.
    on: Vec<String>,
    /// Whether the variant has nothing to do with it.
    as_now: bool,
    examples: Vec<&'a str>,
}

/// The texts of one example that are hard to read in a variant, in one scheme.
fn lows<'a>(example: &'a str, scheme: &'static str, now: &str, then: &str) -> Vec<Low<'a>> {
    let mut lows: Vec<Low> = vec![];
    for (now, then) in readings(now).into_iter().zip(readings(then)).filter(|(_, then)| then.ratio < LEAST) {
        let ground = if then.on == "no tone" { "the ground".to_string() } else { format!("`{}`", then.on) };
        let on = format!("{ground} {}:1 ({})", ratio(then.ratio), beside(now.ratio, then.ratio));
        let as_now = ratio(now.ratio) == ratio(then.ratio);
        match lows.iter_mut().find(|l| l.texts[0] == then.text) {
            Some(low) => {
                low.on.push(on);
                low.as_now &= as_now;
            }
            None => lows.push(Low { texts: vec![then.text], scheme, on: vec![on], as_now, examples: vec![example] }),
        }
    }
    lows
}

fn contrasts(pairs: &[Pair]) -> String {
    // What is the same in several examples is said once, and then of several texts at once.
    let mut by_text: Vec<Low> = vec![];
    for p in pairs {
        let light = lows(p.example, "light", &p.now.light, &p.variant.light);
        for low in light.into_iter().chain(lows(p.example, "dark", &p.now.dark, &p.variant.dark)) {
            match by_text.iter_mut().find(|l| (&l.texts, l.scheme, &l.on) == (&low.texts, low.scheme, &low.on)) {
                Some(known) => known.examples.push(p.example),
                None => by_text.push(low),
            }
        }
    }
    let mut lows: Vec<Low> = vec![];
    for low in by_text {
        match lows.iter_mut().find(|l| (&l.examples, l.scheme, &l.on) == (&low.examples, low.scheme, &low.on)) {
            Some(known) => known.texts.extend(low.texts),
            None => lows.push(low),
        }
    }
    let examples = |low: &Low| {
        let others: Vec<&str> = pairs.iter().map(|p| p.example).filter(|e| !low.examples.contains(e)).collect();
        match others.len() {
            0 => "all".to_string(),
            n if n < low.examples.len() => format!("all but {}", others.join(", ")),
            _ => low.examples.join(", "),
        }
    };
    let (as_now, new): (Vec<&Low>, Vec<&Low>) = lows.iter().partition(|l| l.as_now);
    let mut out = if new.is_empty() {
        format!("Contrast: no text gets below {LEAST}:1 that is not there now.\n")
    } else {
        let mut out = format!("Contrast: texts below {LEAST}:1, wherever an example's colours could put them.\n\n");
        out += "| Text | In | On | Examples |\n|---|---|---|---|\n";
        for low in new {
            let _ = writeln!(out, "| {} | {} | {} | {} |", low.texts.join(", "), low.scheme, low.on.join(", "), examples(low));
        }
        out
    };
    if !as_now.is_empty() {
        let each: Vec<String> = as_now
            .iter()
            .map(|l| format!("{} in {}, on {}: {}", l.texts.join(", "), l.scheme, l.on.join(", ").replace(" (as now)", ""), examples(l)))
            .collect();
        let _ = writeln!(out, "\nBelow it already, and no different, wherever an example's colours could put them: {}.", each.join("; "));
    }
    out
}

/// What is said of a contrast below the least: whether the variant is to blame for it.
fn beside(now: f64, then: f64) -> String {
    match ratio(now) {
        same if same == ratio(then) => "as now".to_string(),
        low if now < LEAST => format!("now {low}:1, too low already"),
        fine => format!("now {fine}:1"),
    }
}

/// Rounded down, so that no text below the least reads as if it reached it.
fn ratio(v: f64) -> String {
    format!("{:.2}", (v * 100.0).floor() / 100.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drawing(svg: &str) -> Drawing {
        Drawing { light: svg.into(), dark: svg.into() }
    }

    fn told(now: &str, then: &str, change: Change, same_program: bool) -> String {
        let (now, then) = (drawing(now), drawing(then));
        let pairs = vec![Pair { example: "web", now: &now, variant: &then, change }];
        section("x=1", &["y=2".into()], &Outcome::Drawn { pairs, same_program, alike: vec!["x=3"] })
    }

    const WEB: &str = include_str!("../../examples/web.svg");

    #[test]
    fn a_variant_that_shows_nothing_is_a_warning_that_says_why() {
        assert!(
            told(WEB, WEB, Change::None, true)
                .contains("WARNING: no example looks any different from now.** It builds to the very program")
        );
        assert!(told(WEB, WEB, Change::None, false).contains("byte for byte the same"));
        assert!(told(WEB, WEB, Change::Unseen, false).contains("The SVGs differ, but"));
        let seen = told(WEB, WEB, Change::Seen, false);
        assert!(
            !seen.contains("no example looks") && seen.contains("WARNING: it looks the same as x=3.") && seen.contains("already: y=2.")
        );
        assert!(told(WEB, WEB, Change::NotLookedAt, false).contains("1 of 1 examples have another SVG. No browser"));
    }

    #[test]
    fn a_text_that_gets_too_faint_is_listed_with_what_it_was() {
        assert!(told(WEB, WEB, Change::Seen, false).contains("no text gets below 4.5:1 that is not there now.\n"));
        let faint = WEB.replace(".tag{fill-opacity:.63", ".tag{fill-opacity:.4");
        assert_ne!(faint, WEB);
        let report = told(WEB, &faint, Change::Seen, false);
        assert!(report.contains("| a tag | light | `accent` "), "{report}");
        assert!(!report.contains("| a note |") && !report.contains("as now"), "{report}");
        assert!(
            told(&faint, &faint, Change::Seen, false)
                .contains("Below it already, and no different, wherever an example's colours could put them: a tag in light, on `accent` ")
        );
        let fainter = WEB.replace(".tag{fill-opacity:.63", ".tag{fill-opacity:.3");
        assert!(told(&faint, &fainter, Change::Seen, false).contains(":1, too low already)"));
    }

    #[test]
    fn sizes_are_told_before_and_after() {
        let wide = WEB.replace(" width=\"424\"", " width=\"430\"");
        assert!(told(WEB, &wide, Change::Seen, false).contains("| web | 424 × 152 | 430 × 152 |"));
    }
}
