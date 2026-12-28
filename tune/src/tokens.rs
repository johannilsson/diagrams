//! The tokens as `src/style.rs` has them in its `tokens!`, one to a line, and a new value
//! written in the place of an old one.

/// What a token's value can be.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    /// An `f64`: a size, a width or a radius.
    Size,
    /// A `Part` of one.
    Part,
    /// A `u8`, in percent.
    Percent,
    /// A `u16`, the weight of a font.
    Weight,
    /// A `&str` with a colour.
    Colour,
    /// A `&str` with the lengths of dashes and gaps.
    Dashes,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    /// As in the code: `TRACK_LEFT`.
    name: String,
    kind: Kind,
    /// The line that gives its value, and the expression in it.
    line: String,
    pub value: String,
}

/// A token with the value to try.
#[derive(Debug, Clone, PartialEq)]
pub struct Setting {
    pub token: Token,
    /// As it was asked for, and as the code has it.
    pub asked: String,
    literal: String,
}

impl Token {
    fn from_line(line: &str) -> Result<Token, String> {
        let unread = || format!("src/style.rs has a token this cannot read: {line}");
        let (name, rest) = line.split_once(": ").ok_or_else(unread)?;
        let (ty, value) = rest.strip_suffix(';').and_then(|r| r.split_once(" = ")).ok_or_else(unread)?;
        let kind = match ty {
            "f64" => Kind::Size,
            "Part" => Kind::Part,
            "u8" => Kind::Percent,
            "u16" => Kind::Weight,
            "&str" if value.starts_with("\"#") => Kind::Colour,
            "&str" => Kind::Dashes,
            _ => return Err(unread()),
        };
        Ok(Token { name: name.to_string(), kind, line: line.to_string(), value: value.to_string() })
    }

    /// Its name on the command line: `track-left`.
    pub fn key(&self) -> String {
        self.name.to_lowercase().replace('_', "-")
    }

    /// This token with the value `asked` for, or what it takes instead.
    pub fn set(&self, asked: &str) -> Result<Setting, String> {
        let number = |most: f64| asked.parse::<f64>().ok().filter(|v| (0.0..=most).contains(v));
        let whole = |least: u16, most: u16| asked.parse::<u16>().ok().filter(|v| (least..=most).contains(v));
        let (literal, takes) = match self.kind {
            Kind::Size => (number(MOST_ROOM).map(|v| format!("{v:?}")), "a number from 0 to 100"),
            Kind::Part => (number(1.0).map(|v| format!("Part({v:?})")), "a number from 0 to 1"),
            Kind::Percent => (whole(0, 100).map(|v| v.to_string()), "a whole number from 0 to 100"),
            Kind::Weight => (whole(1, 1000).map(|v| v.to_string()), "a whole number from 1 to 1000"),
            Kind::Colour => (is_colour(asked).then(|| format!("{asked:?}")), "a colour as #rrggbb"),
            Kind::Dashes => (are_dashes(asked).then(|| format!("{asked:?}")), "lengths with a space between, as '5 4'"),
        };
        let literal = literal.ok_or_else(|| format!("{} is {takes}, not {asked:?}", self.key()))?;
        Ok(Setting { token: self.clone(), asked: asked.to_string(), literal })
    }
}

fn is_colour(s: &str) -> bool {
    s.strip_prefix('#').is_some_and(|hex| hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()))
}

fn are_dashes(s: &str) -> bool {
    !s.is_empty() && s.split(' ').all(|d| d.parse::<f64>().is_ok_and(|v| (0.0..=MOST_ROOM).contains(&v)))
}

impl Setting {
    /// Whether this is how the code writes the token's value now.
    pub fn is_todays(&self) -> bool {
        self.literal == self.token.value
    }

    /// `style`, the source of the tokens, with this value in it.
    pub fn applied(&self, style: &str) -> String {
        let Token { line, value, name, .. } = &self.token;
        let new = format!("{}{};", line.strip_suffix(&format!("{value};")).expect("it ends in the value read from it"), self.literal);
        // By whole lines: one token's line can be the end of another's.
        let is_it = |l: &&str| l.trim() == line;
        assert_eq!(style.lines().filter(is_it).count(), 1, "one line gives {name} its value");
        style.split_inclusive('\n').map(|l| if is_it(&l) { l.replace(line.as_str(), &new) } else { l.to_string() }).collect()
    }
}

impl std::fmt::Display for Setting {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}={}", self.token.key(), self.asked)
    }
}

/// The tokens in `style`, the text of `src/style.rs`.
pub fn read(style: &str) -> Result<Vec<Token>, String> {
    let (_, from) = style.split_once("\ntokens! {\n").ok_or("src/style.rs has no `tokens! {`")?;
    let (tokens, _) = from.split_once("\n}\n").ok_or("the `tokens!` of src/style.rs has no end")?;
    let is_token = |line: &&str| !line.starts_with("///") && !line.ends_with('{') && *line != "}" && !line.is_empty();
    tokens.lines().map(str::trim).filter(is_token).map(Token::from_line).collect()
}

/// The variants `args` ask for, such as `track-left=6,8`: one for each way to take a value
/// of every token named.
pub fn variants(args: &[String], tokens: &[Token]) -> Result<Vec<Vec<Setting>>, String> {
    let mut variants: Vec<Vec<Setting>> = vec![vec![]];
    for arg in args {
        let (key, values) = arg.split_once('=').ok_or_else(|| format!("{arg:?} is not a token and its values, as label=14"))?;
        let token = tokens.iter().find(|t| t.key() == key).ok_or_else(|| {
            let known: Vec<String> = tokens.iter().map(Token::key).collect();
            format!("no token is called {key:?}. There are: {}", known.join(", "))
        })?;
        if variants[0].iter().any(|s| s.token == *token) {
            return Err(format!("{key} is there twice; give it all its values at once, as {key}=1,2"));
        }
        let settings = values.split(',').map(|v| token.set(v.trim())).collect::<Result<Vec<_>, _>>()?;
        if let Some(twice) = settings.iter().enumerate().find(|(i, s)| settings[..*i].iter().any(|t| t.literal == s.literal)) {
            return Err(format!("{} is there twice", twice.1));
        }
        variants = variants.iter().flat_map(|v| settings.iter().map(move |s| [v.as_slice(), std::slice::from_ref(s)].concat())).collect();
        if variants.len() > MOST {
            return Err(format!("these values make more than {MOST} variants, which is more than can be compared at a glance"));
        }
    }
    Ok(variants)
}

/// The largest size to try. Far above it, the pictures are too large for a browser to take.
const MOST_ROOM: f64 = 100.0;
/// The most variants in one run.
const MOST: usize = 8;

#[cfg(test)]
mod tests {
    use super::*;

    const STYLE: &str = include_str!("../../src/style.rs");

    fn asked(args: &[&str]) -> Result<Vec<String>, String> {
        let args: Vec<String> = args.iter().map(ToString::to_string).collect();
        let names = |v: &Vec<Setting>| v.iter().map(ToString::to_string).collect::<Vec<_>>().join(" ");
        Ok(variants(&args, &read(STYLE)?)?.iter().map(names).collect())
    }

    /// The guide's tables hold every token, by a test of the crate's own.
    #[test]
    fn every_token_in_the_guide_is_read() {
        let (_, guide) = include_str!("../../STYLE.md").split_once("## Tokens\n").expect("the tokens, last in the guide");
        let listed: Vec<&str> = guide.lines().filter_map(|l| l.strip_prefix("| `")?.split('`').next()).collect();
        let tokens = read(STYLE).unwrap();
        assert_eq!(tokens.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), listed);
    }

    #[test]
    fn a_new_value_takes_the_place_of_the_old_one_and_of_no_other() {
        let tokens = read(STYLE).unwrap();
        for token in &tokens {
            let value = match token.kind {
                Kind::Part => ".77",
                Kind::Size | Kind::Percent | Kind::Weight => "77",
                Kind::Colour => "#777777",
                Kind::Dashes => "7 7",
            };
            let setting = token.set(value).unwrap();
            let now = read(&setting.applied(STYLE)).unwrap();
            for (old, new) in tokens.iter().zip(&now) {
                let want = if old == token { &setting.literal } else { &old.value };
                assert_eq!((&new.name, &new.value), (&old.name, want));
            }
        }
    }

    /// The line of `LABEL_INK` is also the end of that of `MUTED_LABEL_INK`, if they are equal.
    #[test]
    fn two_tokens_can_have_the_same_value() {
        let set = |style: &str, name: &str, value: &str| {
            let token = read(style).unwrap().into_iter().find(|t| t.name == name).unwrap();
            token.set(value).unwrap().applied(style)
        };
        let style = set(&set(STYLE, "MUTED_LABEL_INK", ".85"), "LABEL_INK", ".7");
        let value = |name: &str| read(&style).unwrap().into_iter().find(|t| t.name == name).unwrap().value;
        assert_eq!([value("MUTED_LABEL_INK"), value("LABEL_INK")], ["Part(0.85)", "Part(0.7)"]);
    }

    #[test]
    fn values_combine() {
        assert_eq!(asked(&["edge=1,3", "label=14"]).unwrap(), ["edge=1 label=14", "edge=3 label=14"]);
        assert_eq!(asked(&["edge=1,3", "label=14,15"]).unwrap().len(), 4);
        assert_eq!(asked(&["outline-dash=5 4,3 3"]).unwrap(), ["outline-dash=5 4", "outline-dash=3 3"]);
    }

    #[test]
    fn what_cannot_be_tried_is_refused() {
        for (args, why) in [
            (&["edge"][..], "not a token and its values"),
            (&["heading=12"], "no token is called \"heading\". There are: ink, "),
            (&["edge=wide"], "edge is a number from 0 to 100, not \"wide\""),
            (&["edge=NaN"], "edge is a number"),
            (&["label=101"], "label is a number"),
            (&["edge=1,"], "edge is a number"),
            (&["edge=1,1.0"], "edge=1.0 is there twice"),
            (&["edge=1", "edge=2"], "edge is there twice"),
            (&["tint=13"], "tint is a number from 0 to 1"),
            (&["bold=600.5"], "bold is a whole number"),
            (&["accent=blue"], "accent is a colour as #rrggbb"),
            (&["tie-dash=2,3x"], "tie-dash is lengths"),
            (&["edge=1,2,3", "label=1,2,3"], "more than 8 variants"),
        ] {
            let e = asked(args).unwrap_err();
            assert!(e.contains(why), "{args:?}: {e}");
        }
    }

    #[test]
    fn todays_value_is_known_however_it_is_written() {
        let tokens = read(STYLE).unwrap();
        for token in tokens.iter().filter(|t| t.kind == Kind::Part) {
            let value = token.value.trim_start_matches("Part(").trim_end_matches(')').trim_start_matches('0');
            assert!(token.set(value).unwrap().is_todays(), "{value}");
        }
    }
}
