//! The comparison as a page, and what a browser says of the pictures in it, by
//! `pictures.cjs`. Only a browser knows whether two of them look the same: every SVG holds
//! the whole style sheet, so a value can change its text and nothing one sees.

use crate::compare::Looks;
use crate::contrast::plain_fill;
use crate::project::Drawing;
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Stdio};

/// One example, as every build that worked draws it.
pub struct Compared<'a> {
    pub example: &'a str,
    pub now: &'a Drawing,
    pub variants: Vec<&'a Drawing>,
    pub changed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Size {
    pub w: f64,
    pub h: f64,
}

impl Size {
    /// What the root of `svg`, which comes first, says it is.
    pub fn of(svg: &str) -> Size {
        let side = |name: &str| {
            let (_, from) = svg.split_once(&format!(" {name}=\"")).expect("an SVG has its size on its root");
            from.split('"').next().and_then(|v| v.parse().ok()).expect("a size is a number")
        };
        Size { w: side("width"), h: side("height") }
    }
}

impl std::fmt::Display for Size {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} × {}", self.w, self.h)
    }
}

/// `svg` as an address, so that a page needs no other file and no SVG styles another.
fn data_uri(svg: &str) -> String {
    svg.bytes().fold("data:image/svg+xml,".to_string(), |mut out, b| {
        if b.is_ascii_alphanumeric() {
            out.push(char::from(b));
        } else {
            let _ = write!(out, "%{b:02X}");
        }
        out
    })
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('"', "&quot;")
}

fn browser(root: &Path, args: &[&Path], input: &str) -> Result<String, String> {
    let script = root.join("tune/pictures.cjs");
    let mut child = Command::new("node")
        .arg(script)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| format!("the pictures need Node.js: node did not start: {e}"))?;
    let written = child.stdin.take().expect("piped above").write_all(input.as_bytes());
    let done = child.wait_with_output().map_err(|e| e.to_string())?;
    // A script that stopped early says why itself, and that is why the pipe broke.
    if !done.status.success() {
        return Err("the pictures could not be taken: see above".into());
    }
    written.map_err(|e| e.to_string())?;
    String::from_utf8(done.stdout).map_err(|e| e.to_string())
}

/// How each of `svgs` looks, on its own ground, by the script in the project at `root`.
pub fn looks(root: &Path, svgs: &[&str]) -> Result<Looks, String> {
    if svgs.is_empty() {
        return Ok(Looks::default());
    }
    let input: String = svgs.iter().fold(String::new(), |mut out, svg| {
        let size = Size::of(svg);
        let _ = writeln!(out, "{}\t{}\t{}\t{}", size.w, size.h, plain_fill(svg, ".bg"), data_uri(svg));
        out
    });
    let looks: Vec<String> = browser(root, &[Path::new("looks")], &input)?.lines().map(str::to_string).collect();
    if looks.len() == svgs.len() {
        Ok(Looks::new(svgs, looks))
    } else {
        Err(format!("{} pictures looked at, not {}", looks.len(), svgs.len()))
    }
}

/// Takes `page`, whole and small, as `picture`, and each example that changed, in full
/// size, into the folder `each`.
pub fn shoot(root: &Path, page: &Path, picture: &Path, each: &Path) -> Result<(), String> {
    browser(root, &[Path::new("shoot"), page, picture, each], "").map(|_| ())
}

/// Between two columns, and around a picture in its cell.
const GAP: f64 = 16.0;

/// The page: each example with a column for now and for each of `names`, all at one scale,
/// in light, dark and grey.
pub fn page(title: &str, names: &[String], examples: &[Compared]) -> String {
    let width = |c: &Compared| {
        let one = |d: &Drawing| Size::of(&d.light).w + 3.0 * GAP;
        one(c.now) + c.variants.iter().map(|d| one(d)).sum::<f64>()
    };
    // Room for the widest example, so that smaller ones stand beside each other.
    let widest = examples.iter().map(width).fold(600.0, f64::max).ceil() + 4.0 * GAP;
    let sections: String = examples.iter().map(|c| section(names, c)).collect();
    format!(
        r#"<!DOCTYPE html>
<html lang="en"><head><meta charset="utf-8"><title>{0}</title><style>
body{{margin:0;padding:{GAP}px;background:#f1f3f5;color:#16191d;font:16px system-ui,sans-serif;width:{widest}px}}
h1{{font-size:28px;margin:0 0 {GAP}px}}
main{{display:flex;flex-wrap:wrap;align-items:flex-start;gap:32px}}
section{{padding:{GAP}px}}
h2{{font-size:22px;margin:0 0 8px}}h2 small{{font-weight:400;opacity:.7}}
.grid{{display:grid;gap:8px {GAP}px;width:max-content}}
.name{{font-weight:600}}
.cell{{padding:{GAP}px}}.cell img{{display:block}}
.grey{{filter:grayscale(1)}}
</style></head><body><h1>{0}</h1><main>
{sections}</main></body></html>
"#,
        esc(title)
    )
}

fn section(names: &[String], c: &Compared) -> String {
    let drawings: Vec<&Drawing> = std::iter::once(c.now).chain(c.variants.iter().copied()).collect();
    let (class, note) = if c.changed { ("changed", "") } else { ("same", " <small>looks the same</small>") };
    let mut out = format!(
        "<section class=\"{class}\" data-example=\"{0}\"><h2>{0}{note}</h2><div class=\"grid\" style=\"grid-template-columns:repeat({1},auto)\">\n",
        esc(c.example),
        drawings.len()
    );
    for name in std::iter::once("now").chain(names.iter().map(String::as_str)) {
        let _ = writeln!(out, "<div class=\"name\">{}</div>", esc(name));
    }
    for scheme in ["light", "dark", "grey"] {
        for drawing in &drawings {
            let svg = if scheme == "dark" { &drawing.dark } else { &drawing.light };
            let _ = writeln!(
                out,
                "<div class=\"cell {scheme}\" style=\"background:{}\"><img alt=\"{scheme}\" src=\"{}\"></div>",
                plain_fill(svg, ".bg"),
                data_uri(svg)
            );
        }
    }
    out + "</div></section>\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_holds_every_picture_and_no_markup_of_theirs() {
        let svg = include_str!("../../examples/progress.svg");
        let drawing = Drawing { light: svg.into(), dark: svg.into() };
        let compared = Compared { example: "a<b", now: &drawing, variants: vec![&drawing, &drawing], changed: true };
        let page = page("t", &["edge=1".into(), "edge=3".into()], &[compared]);
        assert_eq!(page.matches("<img ").count(), 9, "now and two variants, in light, dark and grey");
        assert!(!page.contains("<svg") && page.contains("a&lt;b"));
        assert_eq!(Size::of(svg).to_string(), "617 × 125");
    }
}
