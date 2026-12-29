//! Writing SVG: escaped text, stable number formatting, the theme, and a rough
//! measure of text width (no font is loaded, so widths are estimates).

use crate::geom::{Anchor, Role};
use crate::model::{LineStyle, Look, Marker, Marks, Paint, Palette, Rgb, Scheme, Theme, Tone, Word};
use crate::shaft::{Dashes, Shaft};
use crate::style::{
    ACCENT, BAD, BOLD, BORDER, BORDER_INK, EDGE, EDGE_INK, GOOD, GROUND, GROUND_DARK, HEAD_LONG, HEAD_NOTCH, HEAD_PAST, HEAD_WIDE, HEAVY,
    INK, INK_DARK, LABEL_INK, LINE_GAP, MUTED_INK, MUTED_LABEL_INK, NOTE_INK, OUTLINE, OUTLINE_DASH, OUTLINE_INK, PATCH_CORNER, PATCH_X,
    PATCH_Y, Part, RING, RULE, RULE_INK, TAG_INK, TAG_SPACING, TINT, TONE_IN_TEXT, TRACK, TRACK_LEFT, WARN,
};
use std::collections::BTreeSet;
use std::fmt::Write;
use std::ops::RangeInclusive;

pub const FONT: &str = "system-ui, -apple-system, 'Segoe UI', Roboto, Helvetica, Arial, sans-serif";

/// Characters that take no room of their own: marks set over or under the letter before
/// them, what only says how others are drawn, and the later parts of a Hangul syllable.
const NO_WIDTH: [RangeInclusive<char>; 36] = [
    '\u{ad}'..='\u{ad}',
    '\u{300}'..='\u{36f}',
    '\u{483}'..='\u{489}',
    // Hebrew and Arabic.
    '\u{591}'..='\u{5bd}',
    '\u{5bf}'..='\u{5bf}',
    '\u{5c1}'..='\u{5c2}',
    '\u{5c4}'..='\u{5c5}',
    '\u{5c7}'..='\u{5c7}',
    '\u{610}'..='\u{61a}',
    '\u{64b}'..='\u{65f}',
    '\u{670}'..='\u{670}',
    '\u{6d6}'..='\u{6dc}',
    '\u{6df}'..='\u{6e4}',
    '\u{6e7}'..='\u{6e8}',
    '\u{6ea}'..='\u{6ed}',
    // Devanagari.
    '\u{900}'..='\u{902}',
    '\u{93c}'..='\u{93c}',
    '\u{941}'..='\u{948}',
    '\u{94d}'..='\u{94d}',
    // Thai.
    '\u{e31}'..='\u{e31}',
    '\u{e34}'..='\u{e3a}',
    '\u{e47}'..='\u{e4e}',
    '\u{1160}'..='\u{11ff}',
    '\u{1ab0}'..='\u{1aff}',
    '\u{1dc0}'..='\u{1dff}',
    '\u{200b}'..='\u{200f}',
    '\u{202a}'..='\u{202e}',
    '\u{2060}'..='\u{206f}',
    '\u{20d0}'..='\u{20ff}',
    '\u{3099}'..='\u{309a}',
    '\u{fe00}'..='\u{fe0e}',
    '\u{fe20}'..='\u{fe2f}',
    '\u{feff}'..='\u{feff}',
    // The tone of an emoji's skin, tags and variants.
    '\u{1f3fb}'..='\u{1f3ff}',
    '\u{e0001}'..='\u{e007f}',
    '\u{e0100}'..='\u{e01ef}',
];

/// Characters as wide as they are high: Chinese, Japanese and Korean with their
/// punctuation, and symbols such as arrows and stars.
const FULL_WIDTH: [RangeInclusive<char>; 13] = [
    '\u{1100}'..='\u{115f}',
    '\u{2190}'..='\u{21ff}',
    '\u{25a0}'..='\u{27bf}',
    '\u{2b00}'..='\u{2bff}',
    '\u{2e80}'..='\u{303e}',
    '\u{3041}'..='\u{a4cf}',
    '\u{a960}'..='\u{a97f}',
    '\u{ac00}'..='\u{d7a3}',
    '\u{f900}'..='\u{faff}',
    '\u{fe30}'..='\u{fe6f}',
    '\u{ff01}'..='\u{ff60}',
    '\u{ffe0}'..='\u{ffe6}',
    '\u{20000}'..='\u{3fffd}',
];

/// The emoji that are older than the block of their own, and stand among the symbols.
const OLD_EMOJI: &str =
    "⌚⌛⏩⏪⏫⏬⏰⏳◽◾☔☕♈♉♊♋♌♍♎♏♐♑♒♓♿⚓⚡⚪⚫⚽⚾⛄⛅⛎⛔⛪⛲⛳⛵⛺⛽✅✊✋✨❌❎❓❔❕❗➕➖➗➰➿⬛⬜⭐⭕";

/// The width of an emoji, in em.
const EMOJI: f64 = 1.35;
/// Makes an emoji of the character before it.
const AS_EMOJI: char = '\u{fe0f}';

/// The width of `c` in a common sans-serif, in em.
fn em(c: char) -> f64 {
    let within = |ranges: &[RangeInclusive<char>]| ranges.iter().any(|r| r.contains(&c));
    match c {
        'i' | 'l' | 'j' | '.' | ',' | ':' | ';' | '\'' | '|' | '!' | '`' => 0.30,
        'f' | 't' | 'r' | 'I' | '(' | ')' | '[' | ']' | '{' | '}' | '/' | '\\' | '"' | '-' | '·' | '‘' | '’' => 0.40,
        ' ' | '\u{a0}' | '\u{202f}' => 0.30,
        'm' | 'w' | 'M' | 'W' | '@' | '%' | '—' => 0.90,
        c if c.is_ascii_uppercase() => 0.68,
        c if c.is_ascii_digit() => 0.58,
        c if c.is_ascii() => 0.56,
        '“' | '”' | '«' | '»' | '•' => 0.56,
        '…' => 1.0,
        _ if within(&NO_WIDTH) => 0.0,
        '\u{1f1e6}'..='\u{1f1ff}' => 0.68, // Half a flag.
        '\u{1f000}'..='\u{1faff}' => EMOJI,
        _ if OLD_EMOJI.contains(c) => EMOJI,
        // Numbers and letters in circles, where no font for the text has them.
        '\u{2460}'..='\u{24ff}' => 1.4,
        _ if within(&FULL_WIDTH) => 1.0,
        // The wide letters of Latin, Greek and Cyrillic, then the others.
        'Æ' | 'æ' | 'Œ' | 'œ' | 'Ŵ' | 'ŵ' | 'Μ' | 'Φ' | 'Ψ' | 'Ω' | 'ψ' | 'ω' | 'ώ' => 0.90,
        'Ж' | 'М' | 'Ф' | 'Ш' | 'Щ' | 'Ы' | 'Ю' | 'Ђ' | 'Љ' | 'Њ' | 'Ћ' => 0.95,
        'ж' | 'м' | 'ф' | 'ш' | 'щ' | 'ы' | 'ю' | 'љ' | 'њ' => 0.82,
        'À'..='\u{24f}' | '\u{370}'..='\u{52f}' | '\u{1e00}'..='\u{1fff}' => {
            if c.is_uppercase() {
                0.74
            } else {
                0.60
            }
        }
        _ => 0.80,
    }
}

/// The width `text` takes at `size` px in a common sans-serif, per character class.
/// Errs a little wide, so boxes fit their text in the fonts people actually have. Bold is
/// taken to be as wide as those fonts are at the weights `BOLD` and `HEAVY`.
pub fn text_width(text: &str, size: f64, bold: bool) -> f64 {
    let next = text.chars().skip(1).map(Some).chain([None]);
    let ems = text.chars().zip(next).map(|(c, next)| match (c, next) {
        (AS_EMOJI, _) => 0.0,
        (_, Some(AS_EMOJI)) => EMOJI,
        _ => em(c),
    });
    ems.sum::<f64>() * size * if bold { 1.07 } else { 1.0 }
}

pub fn lines(text: &str) -> Vec<&str> {
    text.split('\n').collect()
}

/// The widest of the lines of `text`, drawn as `role` is.
pub fn block_width(text: &str, role: Role) -> f64 {
    // The letters of a tag stand `TAG_SPACING` apart, and a bold capital is some .75 em wide.
    let apart = if role == Role::Tag { 1.0 + TAG_SPACING.0 / 0.75 } else { 1.0 };
    lines(text).iter().map(|l| text_width(l, role.size(), role.bold())).fold(0.0, f64::max) * apart
}

/// `text` with each line wider than `longest` broken between words, into as few lines as that
/// takes and those as even as they can be. A word is never broken.
pub fn broken(text: &str, role: Role, longest: f64) -> String {
    lines(text).into_iter().map(|line| broken_line(line, role, longest, Wrap::Node)).collect::<Vec<_>>().join("\n")
}

/// Keep no-break spaces with their word, also when sizing a column.
pub fn breaks(c: char) -> bool {
    c.is_whitespace() && !matches!(c, '\u{a0}' | '\u{2007}' | '\u{202f}')
}

/// A Stack column already has room for its widest word. Unlike a node's
/// preferred line length, that width is a lower bound when balancing lines.
pub fn in_column(text: &str, role: Role, width: f64) -> String {
    lines(text).into_iter().map(|line| broken_line(line, role, width, Wrap::Column)).collect::<Vec<_>>().join("\n")
}

#[derive(Clone, Copy)]
enum Wrap {
    Node,
    Column,
}

fn broken_line(line: &str, role: Role, longest: f64, wrap: Wrap) -> String {
    if block_width(line, role) <= longest {
        return line.to_string();
    }
    let words: Vec<&str> = line.split(breaks).filter(|word| !word.is_empty()).collect();
    // Measure each word once. A Stack column can be as wide as an arbitrary
    // identifier, so neither the number of pixels nor each growing prefix
    // should determine how often we measure the text.
    let widths: Vec<_> = words.iter().map(|word| block_width(word, role)).collect();
    let space = block_width(" ", role);
    let least = match wrap {
        Wrap::Node => 1.0,
        Wrap::Column => widths.iter().copied().fold(0.0, f64::max),
    };
    let starts = |limit: f64| {
        let mut used = 0.0;
        widths.iter().enumerate().filter_map(move |(i, &width)| {
            if i == 0 || used + space + width > limit {
                used = width;
                Some(i)
            } else {
                used += space + width;
                None
            }
        })
    };
    // Find the greatest whole-pixel reduction that keeps the line count.
    // Fixed-width boxes can already have an overlong word.
    let few = starts(longest).count();
    let mut lo = 0;
    let mut hi = (longest - least).floor() as usize;
    while lo < hi {
        let mid = lo + (hi - lo).div_ceil(2);
        if starts(longest - mid as f64).count() == few {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    let mut out = String::new();
    let mut start = 0;
    for end in starts(longest - lo as f64).skip(1).chain([words.len()]) {
        if start > 0 {
            out.push('\n');
        }
        out.push_str(&words[start..end].join(" "));
        start = end;
    }
    out
}

/// The class of a ground under text. A `ko` alone also hides a line, in every theme.
const UNDER_TEXT: &str = "ko ground";

/// The box `Svg::knockout_text` draws behind `text`: (width, height).
pub fn knockout_size(text: &str, tone: Tone) -> (f64, f64) {
    let (w, h) = block_size(text, Role::Label(tone));
    (w + 2.0 * PATCH_X, h + 2.0 * PATCH_Y)
}

/// What `text` takes as `role` is drawn: (width, height).
pub fn block_size(text: &str, role: Role) -> (f64, f64) {
    (block_width(text, role), block_height(text, role))
}

/// The patch behind a text that takes the box `[x, y, w, h]`.
pub fn patch_of([x, y, w, h]: [f64; 4]) -> [f64; 4] {
    [x - PATCH_X, y - PATCH_Y, w + 2.0 * PATCH_X, h + 2.0 * PATCH_Y]
}

pub fn block_height(text: &str, role: Role) -> f64 {
    let n = lines(text).len() as f64;
    n * role.size() + (n - 1.0) * LINE_GAP
}

/// Whether a picture cannot hold `c`: a control character other than tab and newline,
/// which XML forbids or a terminal obeys, or one of the two that are no characters.
pub fn is_unwritable(c: char) -> bool {
    (c.is_control() && !matches!(c, '\t' | '\n')) || matches!(c, '\u{fffe}' | '\u{ffff}')
}

/// Text for an element's content or an attribute value: everything that could end
/// either, or start markup, is escaped. `source::parse` refuses what a
/// picture cannot hold; none gets past here either.
pub fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c if is_unwritable(c) => {}
            c => out.push(c),
        }
    }
    out
}

/// A number as SVG wants it: at most one decimal, no "-0", no trailing ".0".
pub fn n(v: f64) -> String {
    let r = (v * 10.0).round() / 10.0;
    let r = if r == 0.0 { 0.0 } else { r };
    if r.fract() == 0.0 { format!("{}", r as i64) } else { format!("{r:.1}") }
}

/// As `n`, for a number that is repeated along a line, where tenths would add up: at most
/// three decimals.
pub fn repeated(v: f64) -> String {
    let s = format!("{v:.3}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

pub fn tone_class(t: Tone) -> &'static str {
    match t {
        Tone::Plain => "plain",
        Tone::Muted => "muted",
        Tone::Accent => "accent",
        Tone::Good => "good",
        Tone::Bad => "bad",
        Tone::Warn => "warn",
    }
}

const TONES: [Tone; 6] = [Tone::Plain, Tone::Muted, Tone::Accent, Tone::Good, Tone::Bad, Tone::Warn];

/// The paint of a tone with a hue of its own, or None for the ink.
pub fn paint(t: Tone) -> Option<Paint> {
    match t {
        Tone::Plain | Tone::Muted => None,
        Tone::Accent => Some(Paint::Accent),
        Tone::Good => Some(Paint::Good),
        Tone::Bad => Some(Paint::Bad),
        Tone::Warn => Some(Paint::Warn),
    }
}

/// The colour a browser gives the page itself, where its styles set none.
const CANVAS: &str = "Canvas";

/// What `paint` is where neither the page nor the source sets it: in light, and in dark
/// where it is another there.
fn default(paint: Paint, theme: Theme) -> (&'static str, Option<&'static str>) {
    match (paint, theme) {
        (Paint::Ink, Theme::Auto) => (INK, Some(INK_DARK)),
        (Paint::Bg, Theme::Auto) => (GROUND, Some(GROUND_DARK)),
        (Paint::Ink, Theme::Inherit) => ("currentColor", None),
        (Paint::Bg, Theme::Inherit) => (CANVAS, None),
        (Paint::Accent, _) => (ACCENT, None),
        (Paint::Good, _) => (GOOD, None),
        (Paint::Bad, _) => (BAD, None),
        (Paint::Warn, _) => (WARN, None),
    }
}

/// The colour `value` is mixed with `ink` for text, or `value` where the ink is the page's
/// and so not known here.
fn text_shade(value: &str, ink: &str) -> String {
    match (Rgb::from_hex(value), Rgb::from_hex(ink)) {
        (Some(tone), Some(ink)) => tone.mixed(TONE_IN_TEXT, ink).to_string(),
        _ => value.to_string(),
    }
}

/// A colour every style reads as `var(--name)`.
struct Colour {
    name: &'static str,
    value: String,
    /// In dark mode, where it is another there.
    dark: Option<String>,
    /// A tone's shade for text, which reads it as `var(--name-text)`, for what knows no
    /// variables. The ink and the ground have none.
    text: Option<String>,
}

impl Colour {
    /// Declares it as `value`, or as the page's own `--diagrams-name` where the SVG is
    /// inside a page that sets that.
    fn declared(&self, value: &str) -> String {
        format!("--{0}:var(--diagrams-{0},{value});", self.name)
    }

    /// Its value for what knows no variables, and so none of CSS's system colours either:
    /// it would paint `Canvas` black.
    fn plain(&self) -> &str {
        if self.value == CANVAS { GROUND } else { &self.value }
    }

    /// Declares a tone's shade for text as `value`.
    fn text_declared(&self, value: &str) -> Option<String> {
        self.text.as_ref().map(|_| format!("--{}-text:{value};", self.name))
    }
}

/// The colours of an SVG in `look`: those `palette` sets, and the defaults.
fn colours(look: Look, palette: &Palette) -> Vec<Colour> {
    let theme = match look {
        Look::Theme(theme) => theme,
        Look::Only(_) => Theme::Auto,
    };
    let tones = TONES.into_iter().filter_map(paint);
    let colour = |paint: Paint| {
        let (light, dark) = match palette.get(&paint) {
            Some(shade) => (shade.light.to_string(), shade.dark.map(|d| d.to_string())),
            None => (default(paint, theme).0.to_string(), default(paint, theme).1.map(str::to_string)),
        };
        let (value, dark) = match look {
            Look::Theme(_) => (light, dark),
            Look::Only(Scheme::Light) => (light, None),
            Look::Only(Scheme::Dark) => (dark.unwrap_or(light), None),
        };
        Colour { name: paint.word(), value, dark, text: None }
    };
    let ink = colour(Paint::Ink);
    let toned = |paint: Paint| {
        let tone = colour(paint);
        Colour { text: Some(text_shade(&tone.value, &ink.value)), ..tone }
    };
    let tones: Vec<Colour> = tones.map(toned).collect();
    [ink, colour(Paint::Bg)].into_iter().chain(tones).collect()
}

/// The style sheet of `rules`, which name their colours as `var(--name)`. Browsers read
/// variables. What turns an SVG into an image for a terminal or a document often does not,
/// and would paint every box black: for that each rule is first written with the colour
/// itself, the light one if there are two, and the variables come after, where only what
/// knows them looks. The shade of a toned text is mixed there from the tone and the ink as
/// they are in the page, or is the tone itself in a browser that cannot mix.
fn sheet(rules: &str, colours: &[Colour], scope: &str) -> String {
    let values: String = colours.iter().map(|c| c.declared(&c.value)).collect();
    let unmixed: String = colours.iter().filter_map(|c| c.text_declared(&format!("var(--{})", c.name))).collect();
    let mixed: String = colours
        .iter()
        .filter_map(|c| c.text_declared(&format!("color-mix(in srgb,var(--{}) {TONE_IN_TEXT}%,var(--ink))", c.name)))
        .collect();
    let dark: String = colours.iter().filter_map(|c| Some(c.declared(c.dark.as_ref()?))).collect();
    let mut out = format!(".{scope}{{{values}{unmixed}}}\n");
    if !dark.is_empty() {
        let _ = writeln!(out, "@media (prefers-color-scheme:dark){{.{scope}{{{dark}}}}}");
    }
    out += &colours.iter().fold(rules.to_string(), |rules, c| {
        let rules = rules.replace(&format!("var(--{})", c.name), c.plain());
        c.text.iter().fold(rules, |rules, text| rules.replace(&format!("var(--{}-text)", c.name), text))
    });
    let _ = writeln!(out, "@supports (fill:var(--ink)){{\n{}}}", only_variables(rules));
    let _ = writeln!(out, "@supports (fill:color-mix(in srgb,red,red)){{.{scope}{{{mixed}}}}}");
    out
}

/// Of `rules`, what is set to a variable.
fn only_variables(rules: &str) -> String {
    rules.lines().fold(String::new(), |mut out, line| {
        for rule in line.split_inclusive('}') {
            let (selectors, body) = rule.split_once('{').expect("a rule is selectors, then a block");
            let set: Vec<&str> = body.trim_end_matches('}').split(';').filter(|d| d.contains("var(")).collect();
            if !set.is_empty() {
                let _ = writeln!(out, "{selectors}{{{}}}", set.join(";"));
            }
        }
        out
    })
}

/// The styles that are the same in every theme and no tone's own.
fn styles() -> [String; 11] {
    // Muted, an edge fades whole, so its line shows no more under its arrowhead.
    let muted_edge = Part(MUTED_INK.0 / EDGE_INK.0);
    let [outline, border, edge, rule, ring, track, track_left] = [OUTLINE, BORDER, EDGE, RULE, RING, TRACK, TRACK_LEFT].map(n);
    [
        ".bg{fill:var(--bg)}".to_string(),
        format!(
            "text{{fill:var(--ink)}}.note,.foot,.grp-title{{fill-opacity:{NOTE_INK}}}.tag{{fill-opacity:{TAG_INK};font-weight:{BOLD};letter-spacing:{TAG_SPACING}em}}.title{{font-weight:{HEAVY}}}.label,.grp-title{{font-weight:{BOLD}}}"
        ),
        format!(".box{{fill:none;stroke:var(--ink);stroke-opacity:{OUTLINE_INK};stroke-width:{outline}}}"),
        format!(".grp{{fill:none;stroke:var(--ink);stroke-opacity:{BORDER_INK};stroke-width:{border}}}"),
        format!(".edge{{fill:none;stroke:var(--ink);stroke-opacity:{EDGE_INK};stroke-width:{edge}}}.edge.t-muted{{opacity:{muted_edge}}}"),
        format!(".ko{{fill:var(--bg)}}.lbl{{fill-opacity:{LABEL_INK}}}.lbl.t-muted{{fill-opacity:{MUTED_LABEL_INK}}}"),
        format!(".rule{{stroke:var(--ink);stroke-opacity:{RULE_INK};stroke-width:{rule}}}"),
        // What is done is filled and the way to what is left is thin, so that a line reads without its colours.
        format!(
            ".stop{{fill:var(--bg);stroke-width:{ring}}}.stop.t-good{{fill:var(--good)}}.track{{fill:none;stroke-width:{track};stroke-linecap:round}}.track.t-muted{{stroke-width:{track_left}}}"
        ),
        format!(
            ".stop.t-plain,.track.t-plain{{stroke:var(--ink)}}.stop.t-muted,.track.t-muted{{stroke:var(--ink);stroke-opacity:{MUTED_INK}}}"
        ),
        ".head.t-plain,.head.t-muted{fill:var(--ink)}".to_string(),
        format!(".box.t-muted,.grp.t-muted{{stroke-dasharray:{OUTLINE_DASH}}}.tint{{fill:none}}"),
    ]
}

/// The class on the root of an SVG, which every style and marker name in it starts
/// with: SVGs pasted into one page share their styles and ids with it and each other.
/// It names what the styles of two of them can differ in: the theme, or the one
/// scheme, and, by a hash, the colours the source sets.
fn scope(look: Look, palette: &Palette) -> String {
    let look = match look {
        Look::Theme(theme) => theme.word(),
        Look::Only(scheme) => scheme.word(),
    };
    let look = format!("diagrams-{look}");
    if palette.is_empty() {
        return look;
    }
    let mut set = String::new();
    for (paint, shade) in palette {
        let _ = write!(set, "{} {}", paint.word(), shade.light);
        if let Some(dark) = shade.dark {
            let _ = write!(set, " {dark}");
        }
        set.push(';');
    }
    // FNV-1a. The standard library's hash may change from one version to the next.
    let hash = set.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    format!("{look}-{hash:016x}")
}

/// Style rules, one after another with nothing nested, each held to what is inside
/// an element of the class `scope`.
fn scoped(rules: &str, scope: &str) -> String {
    rules.split_inclusive('}').fold(String::new(), |mut out, rule| {
        let (selectors, body) = rule.split_once('{').expect("a rule is selectors, then a block");
        let selectors: Vec<String> = selectors.split(',').map(|one| format!(".{scope} {one}")).collect();
        let _ = write!(out, "{}{{{body}", selectors.join(","));
        out
    })
}

/// Which end of a path a marker is at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum PathEnd {
    End,
    Start,
}

/// A marker as a path uses it, which gets one definition however often it does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct MarkerUse {
    marker: Marker,
    at: PathEnd,
    tone: Tone,
}

pub struct Svg {
    look: Look,
    colours: Vec<Colour>,
    scope: String,
    body: String,
    used: BTreeSet<MarkerUse>,
}

/// A rectangle with radii clockwise from the top left.
pub fn rounded([x, y, w, h]: [f64; 4], [tl, tr, br, bl]: [f64; 4]) -> String {
    let corner = |r: f64, x: f64, y: f64| format!("A{r} {r} 0 0 1 {} {}", n(x), n(y));
    format!(
        "M{} {}H{}{}V{}{}H{}{}V{}{}Z",
        n(x + tl),
        n(y),
        n(x + w - tr),
        corner(tr, x + w, y + tr),
        n(y + h - br),
        corner(br, x + w - br, y + h),
        n(x + bl),
        corner(bl, x, y + h - bl),
        n(y + tl),
        corner(tl, x + tl, y)
    )
}

impl Svg {
    pub fn new(look: Look, palette: &Palette) -> Svg {
        Svg { look, colours: colours(look, palette), scope: scope(look, palette), body: String::new(), used: BTreeSet::new() }
    }

    pub fn raw(&mut self, s: &str) {
        self.body.push_str(s);
        self.body.push('\n');
    }

    fn rect(&mut self, class: &str, [x, y, w, h]: [f64; 4], rx: f64) {
        let _ =
            writeln!(self.body, r#"<rect class="{class}" x="{}" y="{}" width="{}" height="{}" rx="{}"/>"#, n(x), n(y), n(w), n(h), n(rx));
    }

    /// A ground in the background colour, under what must read on a page of any colour.
    /// The `inherit` theme leaves it out: its text has the page's own colour, and
    /// `Canvas` need not be the colour of the page behind.
    pub fn ground(&mut self, at: [f64; 4], rx: f64) {
        self.rect(UNDER_TEXT, at, rx);
    }

    /// The ground behind a text that takes the box `[x, y, w, h]`.
    pub fn patch(&mut self, at: [f64; 4]) {
        self.ground(patch_of(at), PATCH_CORNER);
    }

    /// A box on its own ground: tinted fill and coloured stroke for a tone, a quiet outline
    /// for plain.
    pub fn filled_box(&mut self, at: [f64; 4], rx: f64, tone: Tone) {
        self.ground(at, rx);
        self.rect(&format!("box t-{}", tone_class(tone)), at, rx);
    }

    /// The border around a group or a frame, with its tone's tint, over what is behind.
    pub fn border(&mut self, at: [f64; 4], rx: f64, tone: Tone) {
        self.rect(&format!("grp t-{}", tone_class(tone)), at, rx);
    }

    /// A tone's tint with no outline, its top and its bottom corners of their own radius.
    pub fn band(&mut self, at: [f64; 4], corners: [f64; 2], tone: Tone) {
        self.band_of(&format!("tint t-{}", tone_class(tone)), at, corners);
    }

    /// The ground under a `band`, where that would be laid over another tint.
    pub fn band_ground(&mut self, at: [f64; 4], corners: [f64; 2]) {
        self.band_of(UNDER_TEXT, at, corners);
    }

    fn band_of(&mut self, class: &str, at: [f64; 4], [top, bottom]: [f64; 2]) {
        let d = rounded(at, [top, top, bottom, bottom]);
        let _ = writeln!(self.body, r#"<path class="{class}" d="{d}"/>"#);
    }

    /// The tint alone. A Stack cell rounds only corners on the outer contour.
    pub fn cell(&mut self, at: [f64; 4], corners: [f64; 4], tone: Tone) {
        let d = rounded(at, corners);
        let _ = writeln!(self.body, r#"<path class="tint t-{}" d="{d}"/>"#, tone_class(tone));
    }

    /// A box of another shape, its outline the closed path `d`, on its own ground like `filled_box`.
    pub fn filled_shape(&mut self, d: &str, tone: Tone) {
        let _ = writeln!(self.body, r#"<path class="{UNDER_TEXT}" d="{d}"/>"#);
        let _ = writeln!(self.body, r#"<path class="box t-{}" d="{d}"/>"#, tone_class(tone));
    }

    /// A line drawn over a box in the style of its outline, such as a cylinder's rim.
    pub fn crease(&mut self, d: &str, tone: Tone) {
        let _ = writeln!(self.body, r#"<path class="box t-{}" d="{d}" style="fill:none"/>"#, tone_class(tone));
    }

    /// Text, one <text> per line, top of the first line at `y`.
    pub fn text(&mut self, x: f64, y: f64, s: &str, role: Role, anchor: Anchor) {
        let (size, class, anchor) = (role.size(), role.class(), anchor.svg());
        for (i, line) in lines(s).iter().enumerate() {
            let base = y + size * 0.8 + i as f64 * (size + LINE_GAP);
            let _ = writeln!(
                self.body,
                r#"<text class="{class}" x="{}" y="{}" font-size="{}" text-anchor="{anchor}">{}</text>"#,
                n(x),
                n(base),
                n(size),
                esc(line)
            );
        }
    }

    /// A label on a line: an opaque box in the background colour behind it.
    pub fn knockout_text(&mut self, cx: f64, cy: f64, s: &str, tone: Tone) {
        let (w, h) = knockout_size(s, tone);
        self.rect("ko", [cx - w / 2.0, cy - h / 2.0, w, h], PATCH_CORNER);
        self.text(cx, cy - h / 2.0 + PATCH_Y, s, Role::Label(tone), Anchor::Middle);
    }

    /// A group's title, over the edges that pass under it: a patch of the
    /// background with the group's own tint on it, then the text.
    pub fn group_title(&mut self, x: f64, y: f64, s: &str, tone: Tone) {
        let (w, h) = block_size(s, Role::Group);
        let at = [x, y, w, h];
        self.rect("ko", patch_of(at), PATCH_CORNER);
        self.rect(&format!("tint t-{}", tone_class(tone)), patch_of(at), PATCH_CORNER);
        self.text(x, y, s, Role::Group, Anchor::Start);
    }

    /// A line with its markers, in the tone's colour: the head where it ends,
    /// the tail where it starts.
    pub fn arrow(&mut self, line: &Shaft, tone: Tone, style: LineStyle, marks: Marks) {
        let mut dash = String::new();
        if style == LineStyle::Dashed {
            let d = Dashes::new(line.length, marks, line.joins);
            let _ = write!(dash, r#" stroke-dasharray="{} {}""#, n(d.dash), repeated(d.gap));
            if d.offset != 0.0 {
                let _ = write!(dash, r#" stroke-dashoffset="{}""#, n(d.offset));
            }
        }
        let mut ends = String::new();
        for (marker, at, attribute) in [(marks.tail, PathEnd::Start, "marker-start"), (marks.head, PathEnd::End, "marker-end")] {
            if let Some(marker) = marker {
                let used = MarkerUse { marker, at, tone };
                let _ = write!(ends, r#" {attribute}="url(#{})""#, used.id(&self.scope));
                self.used.insert(used);
            }
        }
        let _ = writeln!(self.body, r#"<path class="edge t-{}" d="{}"{dash}{ends}/>"#, tone_class(tone), line.d);
    }

    pub fn finish(self, w: f64, h: f64, title: &str, background: bool) -> String {
        let mut s = String::new();
        let (w, h) = (w.ceil(), h.ceil());
        let scope = self.scope.as_str();
        let _ = writeln!(
            s,
            r#"<svg xmlns="http://www.w3.org/2000/svg" class="{scope}" viewBox="0 0 {w} {h}" width="{w}" height="{h}" role="img" aria-label="{}" font-family="{FONT}">"#,
            esc(title)
        );
        let _ = writeln!(s, "<title>{}</title>", esc(title));
        s.push_str("<style>\n");
        let mut rules = String::new();
        if self.look == Look::Theme(Theme::Inherit) {
            let _ = writeln!(rules, "{}", scoped(".ko.ground{fill:none}", scope));
        }
        for style in styles() {
            let _ = writeln!(rules, "{}", scoped(&style, scope));
        }
        for t in TONES {
            if paint(t).is_some() {
                let k = tone_class(t);
                let toned = format!(
                    ".box.t-{k},.grp.t-{k}{{stroke:var(--{k});stroke-opacity:1;fill:var(--{k});fill-opacity:{TINT}}}.edge.t-{k},.stop.t-{k},.track.t-{k}{{stroke:var(--{k});stroke-opacity:1}}.head.t-{k}{{fill:var(--{k})}}.tint.t-{k}{{fill:var(--{k});fill-opacity:{TINT}}}.lbl.t-{k},.foot.t-{k}{{fill:var(--{k}-text);fill-opacity:1;font-weight:{BOLD}}}"
                );
                let _ = writeln!(rules, "{}", scoped(&toned, scope));
            }
        }
        if self.used.iter().any(|u| hollow(u.marker)) {
            let mut hollows = format!(".hollow{{fill:var(--bg);stroke:var(--ink);stroke-width:{}}}", n(OUTLINE));
            for t in TONES {
                if paint(t).is_some() {
                    let k = tone_class(t);
                    let _ = write!(hollows, ".hollow.t-{k}{{stroke:var(--{k})}}");
                }
            }
            let _ = writeln!(rules, "{}", scoped(&hollows, scope));
        }
        s.push_str(&sheet(&rules, &self.colours, scope));
        s.push_str("</style>\n");
        if !self.used.is_empty() {
            s.push_str("<defs>\n");
            for u in &self.used {
                let _ = writeln!(s, "{}", u.def(scope));
            }
            s.push_str("</defs>\n");
        }
        if background {
            let _ = writeln!(s, r#"<rect class="bg" width="{w}" height="{h}"/>"#);
        }
        s.push_str(&self.body);
        s.push_str("</svg>\n");
        s
    }
}

/// The room the layouts keep for a marker, in px: along its line, and across it. A class
/// diagram's markers fill theirs; the arrowhead is drawn smaller, inside it. Ends on a
/// full side are some 10 apart and a tail's straight run is 14: diamonds of 18
/// by 11 ran together into one bar and covered the corner after them.
pub fn marker_size(m: Marker) -> (f64, f64) {
    match m {
        Marker::Arrow => (14.0, 14.0),
        Marker::Triangle => (13.0, 13.0),
        Marker::Diamond | Marker::FilledDiamond => (15.0, 9.0),
    }
}

/// Whether a marker is an outline, filled with the background.
fn hollow(m: Marker) -> bool {
    matches!(m, Marker::Triangle | Marker::Diamond)
}

impl MarkerUse {
    /// Its name, in an SVG of the class `scope`.
    fn id(self, scope: &str) -> String {
        let k = match self.marker {
            Marker::Arrow => "",
            Marker::Triangle => "-tri",
            Marker::Diamond => "-dia",
            Marker::FilledDiamond => "-fdia",
        };
        let at = match self.at {
            PathEnd::End => "",
            PathEnd::Start => "-s",
        };
        format!("{scope}{k}{at}-{}", tone_class(self.tone))
    }

    /// Its definition. A class diagram's marker meets the box's outline: a path's end
    /// stops 2 short of it, its start is on it. An arrowhead's tip is `HEAD_PAST` past
    /// the path's end, which stops that much earlier. At the start a marker's shape is
    /// turned round, so it points into the box there too: `orient="auto-start-reverse"`
    /// would do that, but resvg does not know it, and leaves every arrow pointing right.
    fn def(self, scope: &str) -> String {
        let (id, k) = (self.id(scope), tone_class(self.tone));
        if self.marker == Marker::Arrow {
            // Drawn as it is on a line `EDGE` wide; its size grows with the line's width.
            let (long, wide, middle) = (n(HEAD_LONG), n(HEAD_WIDE), n(HEAD_WIDE / 2.0));
            let (ref_x, turn) = match self.at {
                PathEnd::Start => (HEAD_PAST, format!(r#" transform="rotate(180 {} {middle})""#, n(HEAD_LONG / 2.0))),
                PathEnd::End => (HEAD_LONG - HEAD_PAST, String::new()),
            };
            return format!(
                r#"<marker id="{id}" viewBox="0 0 {long} {wide}" refX="{}" refY="{middle}" markerWidth="{}" markerHeight="{}" orient="auto"><path class="head t-{k}" d="M0 0L{long} {middle}L0 {wide}L{} {middle}z"{turn}/></marker>"#,
                n(ref_x),
                n(HEAD_LONG / EDGE),
                n(HEAD_WIDE / EDGE),
                n(HEAD_NOTCH)
            );
        }
        // The tip at (len, wide / 2).
        let (len, wide) = marker_size(self.marker);
        let h = n(wide / 2.0);
        let d = if self.marker == Marker::Triangle {
            format!("M0 0L{len} {h}L0 {wide}z")
        } else {
            let m = n(len / 2.0);
            format!("M0 {h}L{m} 0L{len} {h}L{m} {wide}z")
        };
        // A stroked outline keeps its stroke inside the box's.
        let (class, inset) = if hollow(self.marker) { ("hollow", OUTLINE / 2.0) } else { ("head", 0.0) };
        let (ref_x, turn) = match self.at {
            PathEnd::Start => (inset, format!(r#" transform="rotate(180 {} {h})""#, n(len / 2.0))),
            PathEnd::End => (len - inset - 2.0, String::new()),
        };
        let (w, t) = (n(len + 2.0), n(wide + 2.0));
        format!(
            r#"<marker id="{id}" viewBox="-1 -1 {w} {t}" refX="{}" refY="{h}" markerWidth="{w}" markerHeight="{t}" markerUnits="userSpaceOnUse" orient="auto"><path class="{class} t-{k}" d="{d}"{turn}/></marker>"#,
            n(ref_x)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_line_is_broken_evenly_between_words() {
        let short = "a short line";
        assert_eq!(broken(short, Role::Note, 160.0), short);
        let long = "one two three four five six seven eight";
        let lines = broken(&format!("{long}\n{short}"), Role::Note, 160.0);
        let lines: Vec<&str> = lines.split('\n').collect();
        let width = |line: &str| block_width(line, Role::Note);
        assert_eq!(lines.last(), Some(&short), "a line of its own stays one");
        let of_long = &lines[..lines.len() - 1];
        assert_eq!(of_long.join(" "), long);
        assert_eq!(of_long.len(), (width(long) / 160.0).ceil() as usize);
        let (least, most) = of_long.iter().fold((f64::MAX, 0.0f64), |(a, b), l| (a.min(width(l)), b.max(width(l))));
        assert!(most <= 160.0 && least > 0.7 * most, "{of_long:?}");
        let word = "a".repeat(60);
        assert_eq!(broken(&word, Role::Note, 160.0), word);
        let price = "1\u{a0}000\u{a0}000\u{a0}kr";
        let kept = broken(&format!("the price for a whole year is {price} with the tax included"), Role::Note, 160.0);
        assert!(kept.contains(price), "{kept:?}: a no-break space is no place to break");
    }

    #[test]
    fn a_long_word_in_a_node_does_not_prevent_balancing_the_other_lines() {
        let word = "W".repeat(20);
        let half = ["i"; 14].join(" ");
        assert_eq!(broken(&format!("{word} {half} {half}"), Role::Name, 160.0), format!("{word}\n{half}\n{half}"));
    }

    #[test]
    fn a_wide_column_wraps_without_scanning_each_pixel() {
        let word = "W".repeat(4096);
        let tail = vec!["i"; 4096].join(" ");
        let width = block_width(&word, Role::Name);
        assert_eq!(in_column(&format!("{word} {tail}"), Role::Name, width), format!("{word}\n{tail}"));
    }

    #[test]
    fn every_marker_is_a_closed_path_of_points_turned_at_the_start() {
        for marker in [Marker::Arrow, Marker::Triangle, Marker::Diamond, Marker::FilledDiamond] {
            for at in [PathEnd::Start, PathEnd::End] {
                let def = MarkerUse { marker, at, tone: Tone::Plain }.def("s");
                let d = def.split(" d=\"").nth(1).and_then(|r| r.split('"').next()).expect("a path");
                // Each command is one point: two numbers, a space between them.
                let points: Vec<&str> = d.trim_end_matches('z').split(['M', 'L']).filter(|p| !p.is_empty()).collect();
                assert!(points.iter().all(|p| p.split(' ').filter(|v| v.parse::<f64>().is_ok()).count() == 2), "{marker:?}: {d}");
                assert!(d.ends_with('z'), "{marker:?}: {d}");
                // resvg knows no `auto-start-reverse`: at the start the shape itself is turned.
                assert!(def.contains(r#"orient="auto">"#), "{def}");
                let number = |after: &str| -> Option<f64> { def.split(after).nth(1)?.split([' ', '"']).next()?.parse().ok() };
                let turned_about = number("rotate(180 ");
                assert_eq!(turned_about.is_some(), at == PathEnd::Start, "{def}");
                // Its tip is at the point the line has there, or as far past it as the line stops short:
                // an arrowhead's at both ends, another's where the path ends.
                let tip = points.iter().filter_map(|p| p.split(' ').next()?.parse().ok()).fold(0.0, f64::max);
                let ref_x = number(" refX=\"").expect("where the line meets it");
                let past = turned_about.map_or(tip - ref_x, |middle| ref_x - (2.0 * middle - tip));
                match (marker, at) {
                    (Marker::Arrow, _) => assert_eq!(past, HEAD_PAST, "off its line: {def}"),
                    (_, PathEnd::Start) => assert!(past.abs() < 1.0, "off the box: {def}"),
                    (_, PathEnd::End) => assert!((0.9..3.0).contains(&past), "off the box: {def}"),
                }
            }
        }
    }

    #[test]
    fn the_arrowhead_is_compact_and_notched() {
        let def = |at| MarkerUse { marker: Marker::Arrow, at, tone: Tone::Plain }.def("s");
        assert_eq!(
            def(PathEnd::End),
            r#"<marker id="s-plain" viewBox="0 0 13 10" refX="9" refY="5" markerWidth="6.5" markerHeight="5" orient="auto"><path class="head t-plain" d="M0 0L13 5L0 10L2 5z"/></marker>"#
        );
        // The same, turned round about its middle.
        assert_eq!(
            def(PathEnd::Start),
            r#"<marker id="s-s-plain" viewBox="0 0 13 10" refX="4" refY="5" markerWidth="6.5" markerHeight="5" orient="auto"><path class="head t-plain" d="M0 0L13 5L0 10L2 5z" transform="rotate(180 6.5 5)"/></marker>"#
        );
        assert_eq!(crate::style::HEAD_UNDER, 7.0, "from the notch to the end of the line");
        // It is drawn within the room the layouts keep for it.
        let (long, wide) = marker_size(Marker::Arrow);
        assert!(HEAD_LONG <= long && HEAD_WIDE <= wide);
    }

    #[test]
    fn text_cannot_break_out_of_its_element_or_attribute() {
        assert_eq!(esc(r#"<a href="x">&'"#), "&lt;a href=&quot;x&quot;&gt;&amp;&apos;");
        assert_eq!(esc("a\u{0}b\u{1b}c\u{7f}\u{9b}\u{ffff}\t\n"), "abc\t\n", "characters XML cannot hold are dropped");
    }

    #[test]
    fn numbers_are_short_and_stable() {
        assert_eq!([n(3.0), n(2.25), n(-0.04), n(10.96), n(-3.5)], ["3", "2.3", "0", "11", "-3.5"]);
        assert_eq!([repeated(5.0), repeated(4.5), repeated(5.0461), repeated(10.0)], ["5", "4.5", "5.046", "10"]);
    }

    #[test]
    fn wider_text_measures_wider() {
        assert!(text_width("MMMM", 13.0, false) > text_width("iiii", 13.0, false));
        assert!(text_width("abc", 13.0, true) > text_width("abc", 13.0, false));
        assert!(text_width("abc", 26.0, false) > text_width("abc", 13.0, false) * 1.9);
        assert_eq!(block_width("short\na much longer line", Role::Note), text_width("a much longer line", Role::Note.size(), false));
    }

    #[test]
    fn a_tag_has_room_for_the_space_between_its_letters() {
        for tag in ["SERVICE", "GATEWAY", "EXTERNAL PAYMENT PROVIDER SERVICE"] {
            let letters = text_width(tag, Role::Tag.size(), true);
            let spaces = tag.len() as f64 * TAG_SPACING.0 * Role::Tag.size();
            let room = block_width(tag, Role::Tag) - letters;
            assert!((0.9..1.2).contains(&(room / spaces)), "{tag}: {room:.1} for {spaces:.1} of space");
        }
    }

    /// Each text with the widest, in em, that Chromium drew it on Linux in Inter, in
    /// Liberation Sans, as wide as Arial, and in Roboto, with that system's fonts for the
    /// scripts they lack.
    #[test]
    fn text_in_any_script_is_measured_as_it_is_drawn() {
        // How wide each is drawn, in em, in the widest of three fonts.
        let closely = [
            ("Größe über Straße, façade, naïveté", 16.55),
            ("Gro\u{308}ße u\u{308}ber Straße, fac\u{327}ade, nai\u{308}vete\u{301}", 16.55),
            ("Zażółć gęślą jaźń", 8.18),
            ("Служба заказов и платежей", 13.77),
            ("Широкий выбор Южных фильмов", 16.48),
            ("Υπηρεσία παραγγελιών", 11.37),
            ("注文サービスは支払いを確認してから倉庫に送ります", 24.33),
            ("订单服务在付款确认后通知仓库发货", 16.0),
            ("주문 서비스는 결제를 확인합니다", 14.84),
            ("\u{110c}\u{116e}\u{1106}\u{116e}\u{11ab}", 2.0),
            ("「支払い」、完了！", 9.02),
            ("🚀 Deploy ✅ done", 9.03),
            ("⚠\u{fe0f} a → b", 4.22),
            ("1\u{fe0f}\u{20e3}2\u{fe0f}\u{20e3}⏱\u{fe0f}™\u{fe0f}", 5.0),
            ("①②③④", 5.56),
            ("“quoted” · ‘it’…", 6.9),
        ];
        let with_room = [
            ("خدمة الطلبات والمدفوعات", 11.06),
            ("บริการสั่งซื้อและชำระเงิน", 10.88),
            ("ऑर्डर और भुगतान सेवा", 7.99),
            ("שירות הזמנות ותשלומים", 10.15),
        ];
        for (texts, most) in [(&closely[..], 1.15), (&with_room[..], 1.6)] {
            for &(text, drawn) in texts {
                let ratio = text_width(text, 1.0, false) / drawn;
                // An ideograph is an em, and a kana in some fonts a hair more.
                assert!(ratio > 0.98, "{text} is drawn wider than its room: {ratio:.2}");
                assert!(ratio < most, "{text} leaves its room empty: {ratio:.2}");
            }
        }
        assert!(NO_WIDTH.iter().chain(&FULL_WIDTH).all(|r| r.start() <= r.end()));
    }
}
