//! How well a text reads on what is behind it, from the style sheet of an SVG. The tests hold
//! the look to it, and `tune/`, which takes this file as its own, reports it for other values.

/// The least contrast a text may have.
pub const LEAST: f64 = 4.5;

/// The colour the rule for `class` fills with, where there are no variables.
pub fn plain_fill<'a>(svg: &'a str, class: &str) -> &'a str {
    declared(svg, class, "fill")
}

/// What the first rule for `class` that sets `property` gives it, where there are no variables.
pub fn declared<'a>(svg: &'a str, class: &str, property: &str) -> &'a str {
    let css = svg.split_once("@supports").expect("the variables, apart").0;
    let mut rules = css.split('}').filter_map(|rule| rule.split_once('{')).filter(|(s, _)| s.split(',').any(|one| one.ends_with(class)));
    rules
        .find_map(|(_, body)| body.split(';').filter_map(|d| d.split_once(':')).find(|(name, _)| *name == property))
        .unwrap_or_else(|| panic!("no {property} for {class}"))
        .1
}

pub fn number(svg: &str, class: &str, property: &str) -> f64 {
    declared(svg, class, property).parse().unwrap()
}

/// `over` as it looks on `under`, that opaque.
fn laid_over(over: [f64; 3], under: [f64; 3], opacity: f64) -> [f64; 3] {
    std::array::from_fn(|i| over[i] * opacity + under[i] * (1.0 - opacity))
}

/// Red, green and blue of `#rrggbb`, each from 0 to 1.
fn channels(hex: &str) -> [f64; 3] {
    [1, 3, 5].map(|i| f64::from(u8::from_str_radix(&hex[i..i + 2], 16).unwrap()) / 255.0)
}

/// WCAG's contrast ratio.
fn contrast(a: [f64; 3], b: [f64; 3]) -> f64 {
    let luminance = |c: [f64; 3]| {
        let [r, g, b] = c.map(|v| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) });
        0.2126 * r + 0.7152 * g + 0.0722 * b
    };
    let (a, b) = (luminance(a) + 0.05, luminance(b) + 0.05);
    a.max(b) / a.min(b)
}

pub const TONES: [&str; 4] = ["accent", "good", "bad", "warn"];

/// What a tint of each tone comes to on the ground, with the ground itself.
fn behind_texts(svg: &str) -> Vec<(&'static str, [f64; 3])> {
    let ground = channels(plain_fill(svg, ".bg"));
    let tint = |t| {
        let class = format!(".tint.t-{t}");
        assert_eq!(plain_fill(svg, &class), plain_fill(svg, &format!(".head.t-{t}")));
        (t, laid_over(channels(plain_fill(svg, &class)), ground, number(svg, &class, "fill-opacity")))
    };
    TONES.map(tint).into_iter().chain([("no tone", ground)]).collect()
}

/// How well one text reads on what is behind it.
pub struct Reading {
    pub text: String,
    /// The tone whose tint is behind it, or `no tone` for the ground.
    pub on: &'static str,
    pub ratio: f64,
}

/// Every text a picture can hold, in the colours of `svg`, on its ground and on the tint of
/// each tone. `svg` is drawn in one scheme, and need not hold them itself.
pub fn readings(svg: &str) -> Vec<Reading> {
    let ink = channels(plain_fill(svg, "text"));
    let faint = [
        ("a note", ".note"),
        ("a footer", ".foot"),
        ("a tag", ".tag"),
        ("a label", ".lbl"),
        ("a `muted` label", ".lbl.t-muted"),
        ("a group's title", ".grp-title"),
    ];
    let faint = faint.map(|(text, class)| (text.to_string(), ink, number(svg, class, "fill-opacity")));
    let toned = TONES.into_iter().flat_map(|t| {
        [("label", ".lbl"), ("footer", ".foot")]
            .map(|(text, class)| (format!("a {text} in `{t}`"), channels(plain_fill(svg, &format!("{class}.t-{t}"))), 1.0))
    });
    let texts: Vec<_> = [("a name".to_string(), ink, 1.0)].into_iter().chain(faint).chain(toned).collect();
    let on_each = |(on, behind)| {
        texts.iter().map(move |(text, colour, opacity)| Reading {
            text: text.clone(),
            on,
            ratio: contrast(laid_over(*colour, behind, *opacity), behind),
        })
    };
    behind_texts(svg).into_iter().flat_map(on_each).collect()
}
