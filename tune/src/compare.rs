//! How the examples of one build come out beside another's.

use crate::project::Drawing;
use std::collections::BTreeMap;

/// How an example comes out of a variant, beside how it is now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Change {
    /// The same SVG.
    None,
    /// Another SVG that looks the same: only its style sheet, or less than a pixel shows.
    Unseen,
    Seen,
    /// Another SVG, and no browser to say whether it looks another.
    NotLookedAt,
}

/// What a browser said each SVG looks like: two that look the same have the same.
#[derive(Debug, Default)]
pub struct Looks(BTreeMap<String, String>);

impl Looks {
    pub fn new(svgs: &[&str], looks: Vec<String>) -> Looks {
        Looks(svgs.iter().map(ToString::to_string).zip(looks).collect())
    }

    /// Whether two drawings look the same, or None where a browser would have to say.
    pub fn same(&self, a: &Drawing, b: &Drawing) -> Option<bool> {
        let same = |a: &String, b: &String| if a == b { Some(true) } else { Some(self.0.get(a)? == self.0.get(b)?) };
        Some(same(&a.light, &b.light)? && same(&a.dark, &b.dark)?)
    }

    pub fn change(&self, now: &Drawing, then: &Drawing) -> Change {
        match self.same(now, then) {
            _ if now == then => Change::None,
            Some(true) => Change::Unseen,
            Some(false) => Change::Seen,
            None => Change::NotLookedAt,
        }
    }
}

/// The SVGs a browser has to look at: each that differs from the one there is now, and that.
pub fn to_look_at<'a>(now: &'a [Drawing], variants: &[&'a [Drawing]]) -> Vec<&'a str> {
    let changed = variants.iter().flat_map(|drawings| now.iter().zip(*drawings)).filter(|(now, then)| now != then);
    let mut svgs: Vec<&str> =
        changed.flat_map(|(now, then)| [&now.light, &now.dark, &then.light, &then.dark]).map(String::as_str).collect();
    svgs.sort_unstable();
    svgs.dedup();
    svgs
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drawing(light: &str, dark: &str) -> Drawing {
        Drawing { light: light.into(), dark: dark.into() }
    }

    #[test]
    fn a_change_is_what_one_sees_in_light_or_in_dark() {
        let now = [drawing("a", "A"), drawing("b", "B")];
        let then = [drawing("a", "A2"), drawing("b", "B")];
        let svgs = to_look_at(&now, &[&then]);
        assert_eq!(svgs, ["A", "A2", "a"], "what is the same needs no look");
        let looks = |a2: &str| Looks::new(&svgs, vec!["dark".into(), a2.into(), "light".into()]);
        assert_eq!(looks("dark").change(&now[0], &then[0]), Change::Unseen);
        assert_eq!(looks("other").change(&now[0], &then[0]), Change::Seen);
        assert_eq!(looks("other").change(&now[1], &then[1]), Change::None);
        assert_eq!(Looks::default().change(&now[0], &then[0]), Change::NotLookedAt);
        assert_eq!(Looks::default().change(&now[1], &then[1]), Change::None);
    }
}
