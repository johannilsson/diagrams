//! Writing SVG: escaped text, stable number formatting, the theme, and a rough
//! measure of text width (no font is loaded, so widths are estimates).

use crate::model::{LineStyle, Look, Marker, Marks, Paint, Palette, Rgb, Scheme, Theme, Tone, Word};
use crate::shaft::{Dashes, Shaft};
use std::collections::BTreeSet;
use std::fmt::Write;

pub const FONT: &str = "system-ui, -apple-system, 'Segoe UI', Roboto, Helvetica, Arial, sans-serif";
pub const LABEL: f64 = 13.0;
pub const NOTE: f64 = 12.0;
/// A node's tag, in small capitals.
pub const TAG: f64 = 10.0;
pub const TITLE: f64 = 15.0;
pub const LINE_GAP: f64 = 4.0;

/// How wide an edge's line is: the `.edge` style's stroke. The arrowhead is measured in it.
const EDGE: f64 = 2.0;
/// The arrowhead: how long it is, notch and all, and how wide.
const HEAD_LONG: f64 = 6.5 * EDGE;
const HEAD_WIDE: f64 = 5.0 * EDGE;
/// How deep its back is notched, where the line enters it.
const HEAD_NOTCH: f64 = EDGE;
/// How far its tip is past the end of its line, which would blunt a tip nearer.
pub const HEAD_PAST: f64 = 2.0 * EDGE;
/// How much of the line is under it, from the notch to the line's end.
pub const HEAD_UNDER: f64 = HEAD_LONG - HEAD_NOTCH - HEAD_PAST;

/// The width `text` takes at `size` px in a common sans-serif, per character class.
/// Errs a little wide, so boxes fit their text in the fonts people actually have.
pub fn text_width(text: &str, size: f64, bold: bool) -> f64 {
    let em: f64 = text
        .chars()
        .map(|c| match c {
            'i' | 'l' | 'j' | '.' | ',' | ':' | ';' | '\'' | '|' | '!' | '`' => 0.30,
            'f' | 't' | 'r' | 'I' | '(' | ')' | '[' | ']' | '{' | '}' | '/' | '\\' | '"' | '-' => 0.40,
            ' ' => 0.30,
            'm' | 'w' | 'M' | 'W' | '@' | '%' | '—' => 0.90,
            c if c.is_ascii_uppercase() => 0.68,
            c if c.is_ascii_digit() => 0.58,
            c if c.is_ascii() => 0.56,
            _ => 0.80,
        })
        .sum();
    em * size * if bold { 1.07 } else { 1.0 }
}

pub fn lines(text: &str) -> Vec<&str> {
    text.split('\n').collect()
}

/// The widest of the lines of `text`.
pub fn block_width(text: &str, size: f64, bold: bool) -> f64 {
    lines(text).iter().map(|l| text_width(l, size, bold)).fold(0.0, f64::max)
}

/// How far the patch of background behind a text reaches beyond it.
const PATCH_X: f64 = 4.0;
const PATCH_Y: f64 = 2.0;
/// Its corners' radius.
const PATCH_R: f64 = 3.0;
/// The class of a ground under text. A `ko` alone also hides a line, in every theme.
const GROUND: &str = "ko ground";

/// The box `Svg::knockout_text` draws behind `text`: (width, height).
pub fn knockout_size(text: &str) -> (f64, f64) {
    (block_width(text, NOTE, false) + 2.0 * PATCH_X, block_height(text, NOTE) + 2.0 * PATCH_Y)
}

/// The patch behind a text that takes the box `[x, y, w, h]`.
pub fn patch_of([x, y, w, h]: [f64; 4]) -> [f64; 4] {
    [x - PATCH_X, y - PATCH_Y, w + 2.0 * PATCH_X, h + 2.0 * PATCH_Y]
}

pub fn block_height(text: &str, size: f64) -> f64 {
    let n = lines(text).len() as f64;
    n * size + (n - 1.0) * LINE_GAP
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
fn repeated(v: f64) -> String {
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
        (Paint::Ink, Theme::Auto) => ("#16191d", Some("#e6e9ee")),
        (Paint::Bg, Theme::Auto) => ("#ffffff", Some("#0d1117")),
        (Paint::Ink, Theme::Inherit) => ("currentColor", None),
        (Paint::Bg, Theme::Inherit) => (CANVAS, None),
        (Paint::Accent, _) => ("#0a5cff", None),
        (Paint::Good, _) => ("#00a05a", None),
        (Paint::Bad, _) => ("#e6261f", None),
        (Paint::Warn, _) => ("#e09b00", None),
    }
}

/// How much of a toned text's colour is the tone's, in percent; the rest is ink. The tone
/// alone is too pale to read at the size of a label, on light or on dark.
const TONE_IN_TEXT: u8 = 60;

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
        if self.value == CANVAS { "#ffffff" } else { &self.value }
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
const STYLES: [&str; 11] = [
    ".bg{fill:var(--bg)}",
    "text{fill:var(--ink)}.note,.foot{fill-opacity:.72}.tag{fill-opacity:.6;font-weight:600;letter-spacing:.06em}.title{font-weight:700}.label{font-weight:600}",
    ".box{fill:none;stroke:var(--ink);stroke-opacity:.38;stroke-width:1.5}",
    ".grp{fill:none;stroke:var(--ink);stroke-opacity:.3;stroke-width:2}",
    ".edge{fill:none;stroke:var(--ink);stroke-opacity:.6;stroke-width:2}",
    ".ko{fill:var(--bg)}.lbl{fill-opacity:.85}",
    ".rule{stroke:var(--ink);stroke-opacity:.2;stroke-width:2}",
    ".stop{fill:var(--bg);stroke-width:7}.track{fill:none;stroke-width:10;stroke-linecap:round}",
    ".stop.t-plain,.track.t-plain{stroke:var(--ink)}.stop.t-muted,.track.t-muted{stroke:var(--ink);stroke-opacity:.45}",
    ".head.t-plain,.head.t-muted{fill:var(--ink)}",
    ".box.t-muted,.grp.t-muted{stroke-dasharray:5 4}.tint{fill:none}",
];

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
        self.rect(GROUND, at, rx);
    }

    /// The ground behind a text that takes the box `[x, y, w, h]`.
    pub fn patch(&mut self, at: [f64; 4]) {
        self.ground(patch_of(at), PATCH_R);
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
    pub fn band(&mut self, [x, y, w, h]: [f64; 4], [top, bottom]: [f64; 2], tone: Tone) {
        let corner = |r: f64, x: f64, y: f64| format!("A{r} {r} 0 0 1 {} {}", n(x), n(y));
        let _ = writeln!(
            self.body,
            r#"<path class="tint t-{}" d="M{} {}H{}{}V{}{}H{}{}V{}{}Z"/>"#,
            tone_class(tone),
            n(x + top),
            n(y),
            n(x + w - top),
            corner(top, x + w, y + top),
            n(y + h - bottom),
            corner(bottom, x + w - bottom, y + h),
            n(x + bottom),
            corner(bottom, x, y + h - bottom),
            n(y + top),
            corner(top, x + top, y)
        );
    }

    /// A box of another shape, its outline the closed path `d`, on its own ground like `filled_box`.
    pub fn filled_shape(&mut self, d: &str, tone: Tone) {
        let _ = writeln!(self.body, r#"<path class="{GROUND}" d="{d}"/>"#);
        let _ = writeln!(self.body, r#"<path class="box t-{}" d="{d}"/>"#, tone_class(tone));
    }

    /// A line drawn over a box in the style of its outline, such as a cylinder's rim.
    pub fn crease(&mut self, d: &str, tone: Tone) {
        let _ = writeln!(self.body, r#"<path class="box t-{}" d="{d}" style="fill:none"/>"#, tone_class(tone));
    }

    /// Text, one <text> per line, top of the first line at `y`.
    pub fn text(&mut self, x: f64, y: f64, s: &str, size: f64, anchor: &str, class: &str) {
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
        let (w, h) = knockout_size(s);
        self.rect("ko", [cx - w / 2.0, cy - h / 2.0, w, h], PATCH_R);
        self.text(cx, cy - h / 2.0 + PATCH_Y, s, NOTE, "middle", &format!("lbl t-{}", tone_class(tone)));
    }

    /// A group's title, over the edges that pass under it: a patch of the
    /// background with the group's own tint on it, then the text.
    pub fn group_title(&mut self, x: f64, y: f64, s: &str, tone: Tone) {
        let at = [x, y, block_width(s, LABEL, true), block_height(s, LABEL)];
        self.rect("ko", patch_of(at), PATCH_R);
        self.rect(&format!("tint t-{}", tone_class(tone)), patch_of(at), PATCH_R);
        self.text(x, y, s, LABEL, "start", "title");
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
        for style in STYLES {
            let _ = writeln!(rules, "{}", scoped(style, scope));
        }
        for t in TONES {
            if paint(t).is_some() {
                let k = tone_class(t);
                let toned = format!(
                    ".box.t-{k},.grp.t-{k}{{stroke:var(--{k});stroke-opacity:1;fill:var(--{k});fill-opacity:.13}}.edge.t-{k},.stop.t-{k},.track.t-{k}{{stroke:var(--{k});stroke-opacity:1}}.head.t-{k}{{fill:var(--{k})}}.tint.t-{k}{{fill:var(--{k});fill-opacity:.13}}.lbl.t-{k},.foot.t-{k}{{fill:var(--{k}-text);fill-opacity:1;font-weight:600}}"
                );
                let _ = writeln!(rules, "{}", scoped(&toned, scope));
            }
        }
        if self.used.iter().any(|u| hollow(u.marker)) {
            let mut hollows = String::from(".hollow{fill:var(--bg);stroke:var(--ink);stroke-width:1.5}");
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
        let (class, inset) = if hollow(self.marker) { ("hollow", 0.75) } else { ("head", 0.0) };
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
        assert_eq!(HEAD_UNDER, 7.0, "from the notch to the end of the line");
        // A marker's size is in widths of its line, and so is what the layouts take it to be.
        assert!(
            STYLES.iter().any(|s| s.starts_with(".edge{") && s.contains(&format!("stroke-width:{EDGE}}}"))),
            "an edge is not {EDGE} wide"
        );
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
        assert_eq!(block_width("short\na much longer line", 13.0, false), text_width("a much longer line", 13.0, false));
    }
}
