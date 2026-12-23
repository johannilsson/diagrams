//! Writing SVG: escaped text, stable number formatting, the theme, and a rough
//! measure of text width (no font is loaded, so widths are estimates).

use crate::model::{LineStyle, Theme, Tone};
use std::fmt::Write;

pub const FONT: &str = "system-ui, -apple-system, 'Segoe UI', Roboto, Helvetica, Arial, sans-serif";
pub const LABEL: f64 = 13.0;
pub const NOTE: f64 = 12.0;
/// A node's tag, in small capitals.
pub const TAG: f64 = 10.0;
pub const TITLE: f64 = 15.0;
pub const LINE_GAP: f64 = 4.0;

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
fn patch_of([x, y, w, h]: [f64; 4]) -> [f64; 4] {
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

// `TONES` is in declaration order, so a tone's index in it is `tone as usize`.
const _: () = {
    let mut i = 0;
    while i < TONES.len() {
        assert!(TONES[i] as usize == i, "TONES must list the tones in the order `Tone` declares them");
        i += 1;
    }
};

/// The fixed hue of a tone, or None for the ink colour.
pub fn hue(t: Tone) -> Option<&'static str> {
    match t {
        Tone::Plain | Tone::Muted => None,
        Tone::Accent => Some("#0a5cff"),
        Tone::Good => Some("#00a05a"),
        Tone::Bad => Some("#e6261f"),
        Tone::Warn => Some("#e09b00"),
    }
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
/// It names the theme, since that is all the styles of two of them can differ in.
fn scope(theme: Theme) -> &'static str {
    match theme {
        Theme::Auto => "diagrams-auto",
        Theme::Inherit => "diagrams-inherit",
    }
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

pub struct Svg {
    theme: Theme,
    body: String,
    used: [bool; 6],
}

impl Svg {
    pub fn new(theme: Theme) -> Svg {
        Svg { theme, body: String::new(), used: [false; 6] }
    }

    /// The name of the arrowhead of a tone.
    fn marker(&self, t: Tone) -> String {
        format!("{}-{}", scope(self.theme), tone_class(t))
    }

    fn mark(&mut self, t: Tone) {
        self.used[t as usize] = true;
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

    /// A path with an arrowhead at its end, in the tone's colour.
    pub fn arrow(&mut self, d: &str, tone: Tone, style: LineStyle, head: bool) {
        self.mark(tone);
        let dash = if style == LineStyle::Dashed { r#" stroke-dasharray="6 5""# } else { "" };
        let end = if head { format!(r#" marker-end="url(#{})""#, self.marker(tone)) } else { String::new() };
        let _ = writeln!(self.body, r#"<path class="edge t-{}" d="{d}"{dash}{end}/>"#, tone_class(tone));
    }

    pub fn finish(self, w: f64, h: f64, title: &str, background: bool) -> String {
        let mut s = String::new();
        let (w, h) = (w.ceil(), h.ceil());
        let scope = scope(self.theme);
        let _ = writeln!(
            s,
            r#"<svg xmlns="http://www.w3.org/2000/svg" class="{scope}" viewBox="0 0 {w} {h}" width="{w}" height="{h}" role="img" aria-label="{}" font-family="{FONT}">"#,
            esc(title)
        );
        let _ = writeln!(s, "<title>{}</title>", esc(title));
        s.push_str("<style>\n");
        let _ = match self.theme {
            Theme::Auto => writeln!(
                s,
                ".{scope}{{--ink:#16191d;--bg:#ffffff}}\n@media (prefers-color-scheme:dark){{.{scope}{{--ink:#e6e9ee;--bg:#0d1117}}}}"
            ),
            Theme::Inherit => writeln!(s, ".{scope}{{--ink:currentColor;--bg:Canvas}}\n{}", scoped(".ko.ground{fill:none}", scope)),
        };
        for rules in STYLES {
            let _ = writeln!(s, "{}", scoped(rules, scope));
        }
        for t in TONES {
            if let Some(c) = hue(t) {
                let k = tone_class(t);
                let rules = format!(
                    ".box.t-{k},.grp.t-{k}{{stroke:{c};stroke-opacity:1;fill:{c};fill-opacity:.13}}.edge.t-{k},.stop.t-{k},.track.t-{k}{{stroke:{c};stroke-opacity:1}}.head.t-{k}{{fill:{c}}}.tint.t-{k}{{fill:{c};fill-opacity:.13}}.lbl.t-{k},.foot.t-{k}{{fill:{c};fill-opacity:1;font-weight:600}}"
                );
                let _ = writeln!(s, "{}", scoped(&rules, scope));
            }
        }
        s.push_str("</style>\n");
        if self.used.iter().any(|u| *u) {
            s.push_str("<defs>\n");
            for (i, t) in TONES.iter().enumerate() {
                if self.used[i] {
                    let _ = writeln!(
                        s,
                        r#"<marker id="{id}" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto-start-reverse"><path class="head t-{k}" d="M0 0L10 5L0 10z"/></marker>"#,
                        id = self.marker(*t),
                        k = tone_class(*t)
                    );
                }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_cannot_break_out_of_its_element_or_attribute() {
        assert_eq!(esc(r#"<a href="x">&'"#), "&lt;a href=&quot;x&quot;&gt;&amp;&apos;");
        assert_eq!(esc("a\u{0}b\u{1b}c\u{7f}\u{9b}\u{ffff}\t\n"), "abc\t\n", "characters XML cannot hold are dropped");
    }

    #[test]
    fn numbers_are_short_and_stable() {
        assert_eq!([n(3.0), n(2.25), n(-0.04), n(10.96), n(-3.5)], ["3", "2.3", "0", "11", "-3.5"]);
    }

    #[test]
    fn wider_text_measures_wider() {
        assert!(text_width("MMMM", 13.0, false) > text_width("iiii", 13.0, false));
        assert!(text_width("abc", 13.0, true) > text_width("abc", 13.0, false));
        assert!(text_width("abc", 26.0, false) > text_width("abc", 13.0, false) * 1.9);
        assert_eq!(block_width("short\na much longer line", 13.0, false), text_width("a much longer line", 13.0, false));
    }
}
