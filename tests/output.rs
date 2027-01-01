//! What comes out: the committed examples are what their sources render now, every
//! picture is well-formed SVG that says what it shows, and no text in a source can
//! become markup.

mod contrast;

use contrast::{LEAST, Reading, TONES, declared, number, plain_fill};
use std::path::PathBuf;

fn examples() -> Vec<PathBuf> {
    sources("examples")
}

/// The sources in a folder of the project, in order.
fn sources(folder: &str) -> Vec<PathBuf> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(folder);
    let mut v: Vec<PathBuf> =
        std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "diagram")).collect();
    v.sort();
    v
}

#[test]
fn every_kind_has_an_example() {
    let kinds: Vec<String> = examples()
        .iter()
        .map(|p| diagrams::parse(&std::fs::read_to_string(p).unwrap()).unwrap())
        .map(|d| format!("{:?}", d.kind()))
        .collect();
    for k in ["Flow", "Compare", "Line", "Stack", "Sequence"] {
        assert!(kinds.iter().any(|x| x == k), "no example of {k}: {kinds:?}");
    }
}

#[test]
fn each_committed_svg_is_what_its_source_renders() {
    for src in examples().into_iter().chain(sources("golden")) {
        let want = diagrams::render(&std::fs::read_to_string(&src).unwrap()).unwrap();
        let svg = src.with_extension("svg");
        let have =
            std::fs::read_to_string(&svg).unwrap_or_else(|_| panic!("{} is missing: cargo run -- build {}", svg.display(), src.display()));
        assert!(have == want, "{} is out of date: cargo run -- build {}", svg.display(), src.display());
    }
}

#[test]
fn each_golden_picture_is_shown_and_a_flow_has_both_routings() {
    let shown = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/golden/README.md")).unwrap();
    let (sequences, flows): (Vec<_>, Vec<_>) =
        sources("golden").into_iter().partition(|p| p.file_stem().unwrap().to_str().unwrap().starts_with("sequence-"));
    for src in sequences {
        let name = src.file_stem().unwrap().to_str().unwrap();
        assert!(shown.contains(&format!("({name}.svg)")), "{name} is not shown");
    }
    let (orthogonal, curved): (Vec<_>, Vec<_>) =
        flows.into_iter().partition(|p| p.file_stem().unwrap().to_str().unwrap().ends_with("-orthogonal"));
    assert_eq!(orthogonal.len(), curved.len());
    for src in curved {
        let name = src.file_stem().unwrap().to_str().unwrap();
        let other = std::fs::read_to_string(src.with_file_name(format!("{name}-orthogonal.diagram"))).unwrap();
        let routed = std::fs::read_to_string(&src).unwrap().replacen("\nflow\n", "\nflow\nrouting: orthogonal\n", 1);
        assert_eq!(other, routed, "{name}: the two sources differ in more than their routing");
        assert!(shown.contains(&format!("({name}.svg)")) && shown.contains(&format!("({name}-orthogonal.svg)")), "{name} is not shown");
    }
}

#[test]
fn rendering_is_deterministic() {
    for src in examples() {
        let t = std::fs::read_to_string(&src).unwrap();
        assert_eq!(diagrams::render(&t).unwrap(), diagrams::render(&t).unwrap(), "{}", src.display());
    }
}

#[test]
fn every_example_is_well_formed_svg_with_a_title_and_a_size() {
    for src in examples() {
        let d = diagrams::parse(&std::fs::read_to_string(&src).unwrap()).unwrap();
        let svg = d.render();
        let doc = roxmltree::Document::parse(&svg).unwrap_or_else(|e| panic!("{}: {e}", src.display()));
        let root = doc.root_element();
        assert_eq!(root.tag_name().name(), "svg");
        assert_eq!(root.tag_name().namespace(), Some("http://www.w3.org/2000/svg"));
        assert_eq!(root.attribute("aria-label"), Some(d.title()));
        assert_eq!(root.attribute("role"), Some("img"));
        let title = root.children().find(|n| n.has_tag_name("title")).expect("a <title>");
        assert_eq!(title.text(), Some(d.title()));
        let vb: Vec<f64> = root.attribute("viewBox").unwrap().split(' ').map(|n| n.parse().unwrap()).collect();
        assert!(vb[2] > 100.0 && vb[3] > 50.0, "{}: {vb:?}", src.display());
        // Every marker an edge uses is defined.
        for n in doc.descendants().filter_map(|n| n.attribute("marker-end")) {
            let id = n.trim_start_matches("url(#").trim_end_matches(')');
            assert!(doc.descendants().any(|m| m.attribute("id") == Some(id)), "{}: marker {id} is used but not defined", src.display());
        }
    }
}

#[test]
fn everything_drawn_is_inside_the_picture() {
    // Every rect, circle and text anchor lies within the viewBox (a layout that
    // forgets a label or a bowed edge would draw past it and be cut off).
    for src in examples() {
        let svg = diagrams::render(&std::fs::read_to_string(&src).unwrap()).unwrap();
        let doc = roxmltree::Document::parse(&svg).unwrap();
        let vb: Vec<f64> = doc.root_element().attribute("viewBox").unwrap().split(' ').map(|n| n.parse().unwrap()).collect();
        let f = |n: &roxmltree::Node, a: &str| n.attribute(a).map(|v| v.parse::<f64>().unwrap());
        for n in doc.descendants() {
            let (x0, y0, x1, y1) = match n.tag_name().name() {
                "rect" if n.attribute("class") != Some("bg") => {
                    let (x, y) = (f(&n, "x").unwrap_or(0.0), f(&n, "y").unwrap_or(0.0));
                    (x, y, x + f(&n, "width").unwrap(), y + f(&n, "height").unwrap())
                }
                "circle" => {
                    let (cx, cy, r) = (f(&n, "cx").unwrap(), f(&n, "cy").unwrap(), f(&n, "r").unwrap());
                    (cx - r, cy - r, cx + r, cy + r)
                }
                "text" => (f(&n, "x").unwrap(), f(&n, "y").unwrap() - 12.0, f(&n, "x").unwrap(), f(&n, "y").unwrap()),
                _ => continue,
            };
            assert!(
                x0 >= 0.0 && y0 >= 0.0 && x1 <= vb[2] && y1 <= vb[3],
                "{}: {} at {x0},{y0}-{x1},{y1} is outside {vb:?}",
                src.display(),
                n.tag_name().name()
            );
        }
    }
}

/// How many texts in a picture say `what`, over the lines it was broken into.
fn texts_that_say(doc: &roxmltree::Document, what: &str) -> usize {
    let texts: Vec<&str> = doc.descendants().filter(|n| n.has_tag_name("text")).filter_map(|n| n.text()).collect();
    texts.join(" ").matches(what).count()
}

#[test]
fn text_from_the_source_is_never_markup() {
    let evil = r#"</text><script>alert(1)</script><text x="0" y="0"> & "quotes" 'too'"#;
    for kind in ["flow", "line", "stack", "sequence"] {
        let edge = if kind == "stack" { String::new() } else { format!("a -> b: {evil}\n") };
        let src = format!("{kind}\ntitle: {evil}\na: {evil}\n  note: {evil}\nb\n{edge}");
        let svg = diagrams::render(&src).unwrap();
        let doc = roxmltree::Document::parse(&svg).unwrap_or_else(|e| panic!("{kind}: {e}\n{svg}"));
        assert!(!doc.descendants().any(|n| n.has_tag_name("script")), "{kind}: a <script> element appeared");
        assert_eq!(doc.root_element().attribute("aria-label"), Some(evil), "{kind}: the title survives as text");
        assert!(texts_that_say(&doc, evil) > 0, "{kind}: the label survives as text");
    }
    // A node's tag, a group's title and a note, as flow and compare draw them.
    let src = format!("flow\ntitle: t\ngroup g: {evil}\n  a\n    tag: {evil}\nnote on a: {evil}\n");
    let svg = diagrams::render(&src).unwrap();
    let doc = roxmltree::Document::parse(&svg).unwrap_or_else(|e| panic!("{e}\n{svg}"));
    assert!(!doc.descendants().any(|n| n.has_tag_name("script")), "a <script> element appeared");
    let texts: Vec<&str> = doc.descendants().filter(|n| n.has_tag_name("text")).filter_map(|n| n.text()).collect();
    assert_eq!(texts.iter().filter(|t| **t == evil).count(), 2, "the group's title and the note survive as text");
    assert!(texts.contains(&evil) && texts.contains(&evil.to_uppercase().as_str()), "{texts:?}");
    // Every text of a flow at once.
    let src = format!("flow\ntitle: {evil}\ngroup g: {evil}\n  a: {evil}\n    note: {evil}\nb\na -> b: {evil}\nnote on a: {evil}\n");
    let svg = diagrams::render(&src).unwrap();
    let doc = roxmltree::Document::parse(&svg).unwrap_or_else(|e| panic!("{e}\n{svg}"));
    assert!(!doc.descendants().any(|n| n.has_tag_name("script")), "a <script> element appeared");
    assert_eq!(texts_that_say(&doc, evil), 5, "the group, the label, both notes and the edge's label survive as text");
    // The texts at an edge's ends are in quotes, so without any of their own.
    let quoted = "</text><script>1</script>&";
    let svg = diagrams::render(&format!("flow\ntitle: t\na\nb\na '{quoted}' -- '{quoted}' b\n")).unwrap();
    let doc = roxmltree::Document::parse(&svg).unwrap_or_else(|e| panic!("{e}\n{svg}"));
    assert!(!doc.descendants().any(|n| n.has_tag_name("script")), "a <script> element appeared");
    assert_eq!(doc.descendants().filter(|n| n.has_tag_name("text") && n.text() == Some(quoted)).count(), 2, "both ends");
    // When a sequence's frame's steps happen, and a note.
    let src = format!("sequence\ntitle: t\na: A\nloop: {evil}\n  a -> a\nnote over a: {evil}\n");
    let svg = diagrams::render(&src).unwrap();
    let doc = roxmltree::Document::parse(&svg).unwrap_or_else(|e| panic!("{e}\n{svg}"));
    assert!(!doc.descendants().any(|n| n.has_tag_name("script")), "a <script> element appeared");
    let survive = doc.descendants().filter(|n| n.has_tag_name("text") && n.text() == Some(evil)).count();
    assert_eq!(survive, 2, "the condition and the note survive as text");
}

#[test]
fn a_group_title_is_drawn_over_the_edges_that_pass_it() {
    // In the components example, edges pass the checkout box's title: the
    // title must come after every edge.
    let src = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/examples/components.diagram")).unwrap();
    for dir in ["right", "down"] {
        let svg = diagrams::render(&src.replacen("\nflow\n", &format!("\nflow\ndirection: {dir}\n"), 1)).unwrap();
        let last_edge = svg.rfind("class=\"edge").expect("edges");
        let title = svg.find(">Checkout<").expect("the title");
        assert!(title > last_edge, "{dir}: the group title is drawn under an edge");
        assert!(svg[..title].rfind("class=\"ko\"").is_some_and(|k| k > last_edge), "{dir}: the title has no background patch");
    }
}

#[test]
fn the_inherit_theme_follows_the_page_and_auto_has_its_own_dark_colours() {
    let base = "stack\ntitle: t\na\n";
    let auto = diagrams::render(base).unwrap();
    assert!(auto.contains("prefers-color-scheme:dark") && !auto.contains("currentColor"));
    let inherit = diagrams::render(&base.replace("title", "theme: inherit\ntitle")).unwrap();
    assert!(inherit.contains("--ink:var(--diagrams-ink,currentColor)") && !inherit.contains("prefers-color-scheme"));
    // `Canvas` may be white on a page its own CSS makes dark, with light text: only
    // a patch that hides a line is filled with it.
    let unfilled = ".ko.ground{fill:none}";
    assert!(inherit.contains(unfilled) && !auto.contains(unfilled));
    for svg in [&inherit, &auto] {
        let doc = roxmltree::Document::parse(svg).unwrap();
        for node in doc.descendants().filter(|n| n.attribute("class").is_some_and(|c| c.starts_with("box"))) {
            let under = node.prev_sibling_element().and_then(|n| n.attribute("class"));
            assert_eq!(under, Some("ko ground"), "a node stands on a ground that `inherit` leaves out");
        }
    }
    let bg = diagrams::render(&base.replace("title", "background: true\ntitle")).unwrap();
    assert!(bg.contains(r#"<rect class="bg""#) && !auto.contains(r#"<rect class="bg""#));
}

/// The declarations in `css`, each a property and its value.
fn declarations(css: &str) -> Vec<(&str, &str)> {
    css.split(['{', '}', ';', '\n']).filter_map(|d| d.split_once(':')).filter(|(k, _)| !k.starts_with('@')).collect()
}

/// Every fill and stroke `css` sets, but those of a toned text.
fn painted(css: &str) -> Vec<(&str, &str)> {
    let rules = css.split('}').filter(|rule| !rule.contains(".lbl.t-"));
    rules.flat_map(declarations).filter(|(k, v)| ["fill", "stroke"].contains(k) && *v != "none").collect()
}

/// A page sets `--diagrams-accent` and its like, and the SVGs in it follow. What knows no
/// variables, as what makes images for a terminal, finds each colour itself.
#[test]
fn a_page_can_set_every_colour_and_no_colour_needs_a_variable() {
    for theme in ["auto", "inherit"] {
        // Every tone, and a hollow marker in each.
        let nodes = TONES.map(|t| format!("{t}1 [{t}]: {t}")).join("\n");
        let edges = TONES.map(|t| format!("a <|-- {t}1 [{t}]")).join("\n");
        let svg = diagrams::render(&format!("flow\ntitle: t\ntheme: {theme}\na: A\n{nodes}\n{edges}\n")).unwrap();
        let doc = roxmltree::Document::parse(&svg).unwrap();
        let css = doc.descendants().find(|n| n.has_tag_name("style")).and_then(|n| n.text()).unwrap();
        let (plain, live) = css.split_once("@supports (fill:var(--ink)){").expect("the variables, apart");
        // The light colours come first, then `auto`'s two for dark. A tone's shade for text is
        // made of two of them, which has a test of its own.
        let mut colours: Vec<(&str, &str)> = vec![];
        for (property, value) in declarations(plain) {
            let Some(name) = property.strip_prefix("--") else { continue };
            if name.ends_with("-text") {
                continue;
            }
            let default = value.strip_prefix(&format!("var(--diagrams-{name},")).and_then(|v| v.strip_suffix(')'));
            colours.push((name, default.unwrap_or_else(|| panic!("{theme}: a page cannot set {property}: {value}"))));
        }
        for name in ["ink", "bg"].iter().chain(&TONES) {
            assert!(colours.iter().any(|(n, _)| n == name), "{theme}: no colour {name}");
        }
        let themselves: Vec<(&str, &str)> = painted(live)
            .into_iter()
            .map(|(property, value)| {
                let name = value.strip_prefix("var(--").and_then(|v| v.strip_suffix(')'));
                let colour = colours.iter().find(|(n, _)| Some(*n) == name);
                let value = colour.unwrap_or_else(|| panic!("{theme}: {property} is {value}")).1;
                // Only browsers know the system colours, too.
                (property, if value == "Canvas" { "#ffffff" } else { value })
            })
            .collect();
        assert!(themselves.len() > 30, "{themselves:?}");
        assert!(themselves.iter().all(|(_, v)| v.starts_with('#') || *v == "currentColor"), "{themselves:?}");
        assert_eq!(painted(plain), themselves, "{theme}: each colour, in light, where there are no variables");
    }
}

/// Every text reads on the ground and on every tone's tint, in light and in dark: in ink, in
/// ink made fainter, and in a tone.
#[test]
fn a_text_reads_on_the_ground_and_on_every_tint() {
    let d = diagrams::parse("flow\ntitle: t\nbackground: true\na: A\n").unwrap();
    for scheme in [diagrams::Scheme::Light, diagrams::Scheme::Dark] {
        let readings = contrast::readings(&d.render_in(scheme));
        assert_eq!(readings.len(), (7 + 2 * TONES.len()) * (TONES.len() + 1), "each text on each tint and on the ground");
        for Reading { text, on, ratio } in readings {
            assert!(ratio >= LEAST, "{scheme:?}: {text} on {on} is {ratio:.2}:1");
        }
    }
}

/// A muted label and a group's title are fainter than what they stand by.
#[test]
fn a_faint_text_is_fainter() {
    let d = diagrams::parse("flow\ntitle: t\nbackground: true\na: A\n").unwrap();
    for scheme in [diagrams::Scheme::Light, diagrams::Scheme::Dark] {
        let svg = d.render_in(scheme);
        for (class, beside) in [(".lbl.t-muted", number(&svg, ".lbl", "fill-opacity")), (".grp-title", 1.0)] {
            let opacity = number(&svg, class, "fill-opacity");
            assert!(opacity < beside - 0.15, "{class} is as strong as what is beside it: {opacity}");
        }
        // The line fades to what a muted stop is.
        let line = number(&svg, ".edge", "stroke-opacity") * number(&svg, ".edge.t-muted", "opacity");
        assert!((line - number(&svg, ".stop.t-muted", "stroke-opacity")).abs() < 0.001, "{line}");
    }
}

/// A frame inside another does not add its tint to that one's: it has the ground under it,
/// in its own shape. So the texts in it stand on one tint, as the contrasts here take it.
#[test]
fn a_tint_is_never_laid_over_another() {
    let source = "sequence\ntitle: t\na: A\nb: B\nopt [bad]: x\n  a -> b: 1\n  opt [warn]: y\n    a -> b: 2\n  alt [good]: z\n    a -> b: 3\n  else: w\n    a -> b: 4\n  else [bad]: v\n    a -> b: 5\n";
    let svg = diagrams::render(source).unwrap();
    let doc = roxmltree::Document::parse(&svg).unwrap();
    let shape = |n: roxmltree::Node| ["d", "x", "y", "width", "height", "rx"].map(|a| n.attribute(a).map(str::to_string));
    let (mut grounds, mut tinted) = (vec![], 0);
    for n in doc.descendants().filter(roxmltree::Node::is_element) {
        let class = n.attribute("class").unwrap_or("");
        if class == "ko ground" {
            grounds.push(shape(n));
        } else if TONES.iter().any(|t| class == format!("grp t-{t}") || class == format!("tint t-{t}")) {
            assert!(grounds.contains(&shape(n)), "no ground under {class}: {:?}", shape(n));
            tinted += 1;
        }
    }
    assert_eq!(tinted, 4, "two frames and two branches");
}

/// The same for a group in another, and a title's patch has the one tint its group stands on.
#[test]
fn a_groups_tint_is_never_laid_over_another() {
    let source = "flow\ntitle: t\ngroup a [bad]: A\n  x\n  group b: B\n    y\n    group c [warn]: C\n      z\n";
    let svg = diagrams::render(source).unwrap();
    let doc = roxmltree::Document::parse(&svg).unwrap();
    let drawn: Vec<_> = doc
        .descendants()
        .filter_map(|n| n.attribute("class"))
        .filter(|c| c.starts_with("grp t-") || c.starts_with("tint t-") || c.starts_with("ko"))
        .collect();
    let borders = ["grp t-bad", "grp t-plain", "ko ground", "grp t-warn"];
    let boxes = ["ko ground"; 3];
    let titles = ["ko", "tint t-bad", "ko", "tint t-bad", "ko", "tint t-warn"];
    assert_eq!(drawn, [&borders[..], &boxes[..], &titles[..]].concat());
}

/// The line from a note to its node has the same dashes in every tone. As an attribute they
/// would give way to those of a muted outline.
#[test]
fn a_notes_line_has_its_own_dashes_in_every_tone() {
    let svg = diagrams::render("flow\ntitle: t\na: A\nb: B\nnote on a: x\nnote on b [muted]: y\n").unwrap();
    let doc = roxmltree::Document::parse(&svg).unwrap();
    let ties: Vec<_> = doc.descendants().filter_map(|n| n.attribute("style").filter(|s| s.starts_with("stroke-dasharray:"))).collect();
    assert_eq!(ties.len(), 2);
    assert_eq!(ties[0], ties[1]);
}

/// How far things have come is in the shapes too: a stop that is done is filled, and the
/// track up to one that is left is thin.
#[test]
fn a_lines_progress_reads_without_its_colours() {
    let svg = diagrams::render("line\ntitle: t\na [good]: A\nb [accent]: B\nc [muted]: C\n").unwrap();
    assert_eq!(plain_fill(&svg, ".stop.t-good"), declared(&svg, ".stop.t-good", "stroke"), "filled");
    let ground = plain_fill(&svg, ".stop");
    assert!(TONES.iter().all(|t| declared(&svg, &format!(".stop.t-{t}"), "stroke") != ground), "a ring is seen on the ground");
    assert!(!svg.contains(".stop.t-accent{fill") && !svg.contains(".stop.t-muted{fill"), "only what is done is filled");
    assert!(number(&svg, ".track.t-muted", "stroke-width") <= number(&svg, ".track", "stroke-width") / 2.0, "thin");
}

/// A group's title is smaller than the labels of what it holds.
#[test]
fn a_groups_title_is_smaller_than_the_labels_in_it() {
    let svg = diagrams::render("flow\ntitle: t\ngroup g: Around\n  a: Inside\n").unwrap();
    let doc = roxmltree::Document::parse(&svg).unwrap();
    let size = |s: &str| -> f64 {
        let text = doc.descendants().find(|n| n.has_tag_name("text") && n.text() == Some(s)).expect("the text");
        text.attribute("font-size").unwrap().parse().unwrap()
    };
    assert!(size("Around") < size("Inside"));
}

/// A toned text is mixed from the tone and the ink that the page or the source gives it, so
/// that it reads where a page sets its ground and ink and no tone.
#[test]
fn a_toned_text_is_mixed_from_the_tone_and_the_ink_in_use() {
    let source = |top: &str| diagrams::render(&format!("flow\ntitle: t\n{top}a: A\nb: B\na -> b [good]: yes\n")).unwrap();
    let auto = source("");
    for tone in TONES {
        let mix = format!("--{tone}-text:color-mix(in srgb,var(--{tone}) 55%,var(--ink));");
        let (before, mixing) = auto.split_once("@supports (fill:color-mix(in srgb,red,red)){").expect("where a browser can mix");
        assert!(mixing.contains(&mix) && !before.contains("color-mix"), "{tone}");
        assert!(before.contains(&format!("--{tone}-text:var(--{tone});")), "{tone}: a browser that cannot mix has no colour");
    }
    let own = "colors:\n  ink: #000000, dark #ffffff\n  good: #64c832\n";
    assert_eq!(plain_fill(&source(own), ".foot.t-good"), "#376e1c");
    // The ink is the page's, and not known where there are no variables.
    assert_eq!(plain_fill(&source("theme: inherit\n"), ".foot.t-good"), "#00a05a");
}

/// A source's own colours take the place of the defaults, under a class of their own:
/// SVGs with other colours can be in the same page.
#[test]
fn a_source_sets_its_colours() {
    let source = |theme: &str, colors: &str| {
        diagrams::render(&format!("flow\ntitle: t\ntheme: {theme}\n{colors}a [accent]: A\nb: B\na -> b [good]\n")).unwrap()
    };
    let class = |svg: &str| roxmltree::Document::parse(svg).unwrap().root_element().attribute("class").unwrap().to_string();
    let auto = source("auto", "colors:\n  ink: #2b1d0e, dark #f3e9dc\n  accent: #7a3cff\n  good: #2f8f6b, dark #6fd3ad\n");
    for want in [
        "--ink:var(--diagrams-ink,#2b1d0e);--bg:var(--diagrams-bg,#ffffff);--accent:var(--diagrams-accent,#7a3cff);--good:var(--diagrams-good,#2f8f6b);",
        "{--ink:var(--diagrams-ink,#f3e9dc);--bg:var(--diagrams-bg,#0d1117);--good:var(--diagrams-good,#6fd3ad);}",
        ".head.t-good{fill:#2f8f6b}",
        " text{fill:#2b1d0e}",
    ] {
        assert!(auto.contains(want), "no {want} in {auto}");
    }
    assert!(!auto.contains("#0a5cff") && !auto.contains("#16191d") && !auto.contains("#e6e9ee"), "a default is left");
    let inherit = source("inherit", "colors:\n  accent: #7a3cff\n");
    assert!(inherit.contains("--accent:var(--diagrams-accent,#7a3cff);") && !inherit.contains("prefers-color-scheme"));

    let accent = |hex: &str| class(&source("auto", &format!("colors:\n  accent: {hex}\n")));
    let classes = [
        class(&source("auto", "")),
        class(&auto),
        class(&inherit),
        accent("#7a3cff"),
        accent("#7a3cfe"),
        accent("#7a3cff, dark #7a3cff"),
        class(&source("auto", "colors:\n  good: #7a3cff\n")),
    ];
    for (i, one) in classes.iter().enumerate() {
        assert!(!classes[..i].contains(one), "{one} is the class of two palettes");
    }
    // `.diagrams-auto` styles what has that class, and not one that only starts so.
    assert_eq!(classes[0], "diagrams-auto");
    assert_eq!(accent("#73f"), accent("#7733FF"), "the same colour, written in two ways");
}

/// For what does not know dark mode: one scheme's colours, and no trace of the other's.
#[test]
fn a_scheme_draws_its_own_colours_alone() {
    let source = |top: &str| diagrams::parse(&format!("flow\ntitle: t\n{top}a [accent]: A\nb [good]: B\na -> b\n")).unwrap();
    let css = |svg: &str| {
        let style = svg.split_once("<style>").and_then(|(_, rest)| rest.split_once("</style>")).expect("a style").0;
        style.to_string()
    };
    let has = |svg: &str, colour: &str| css(svg).contains(colour);
    let own = "colors:\n  ink: #111111, dark #eeeeee\n  accent: #7a3cff, dark #a98bff\n";
    for (top, light, dark, both) in [
        ("", ["#16191d", "#ffffff"], ["#e6e9ee", "#0d1117"], "#0a5cff"),
        ("theme: inherit\n", ["#16191d", "#ffffff"], ["#e6e9ee", "#0d1117"], "#0a5cff"),
        (own, ["#111111", "#7a3cff"], ["#eeeeee", "#a98bff"], "#00a05a"),
    ] {
        let d = source(top);
        for (scheme, its, others) in [(diagrams::Scheme::Light, light, dark), (diagrams::Scheme::Dark, dark, light)] {
            let svg = d.render_in(scheme);
            assert!(its.iter().chain([&both]).all(|c| has(&svg, c)), "{scheme:?} lacks a colour: {svg}");
            assert!(!others.iter().any(|c| has(&svg, c)), "{scheme:?} has one of the other's: {svg}");
            for word in ["prefers-color-scheme", "currentColor", "Canvas", ".ko.ground{fill:none}"] {
                assert!(!svg.contains(word), "{scheme:?} depends on the page: {word}");
            }
        }
        // In one page, two of one class would share their styles.
        let class = |s: &str| roxmltree::Document::parse(s).unwrap().root_element().attribute("class").unwrap().to_string();
        let [themed, light, dark] =
            [d.render(), d.render_in(diagrams::Scheme::Light), d.render_in(diagrams::Scheme::Dark)].map(|svg| class(&svg));
        assert!(themed != light && themed != dark && light != dark, "{themed}, {light}, {dark}");
    }
}

/// Pasted into one page, SVGs share their styles and ids with it and with each other.
#[test]
fn nothing_an_svg_brings_reaches_the_page_around_it() {
    for (theme, other) in [("auto", "inherit"), ("inherit", "auto")] {
        let source = format!("flow\ntitle: t\ntheme: {theme}\nbackground: true\na: A\nb: B\nc: C\na -> b [good]\na -> c\n");
        let svg = diagrams::render(&source).unwrap();
        let doc = roxmltree::Document::parse(&svg).unwrap();
        let scope = doc.root_element().attribute("class").expect("the root has a class to hold the styles to");
        assert!(scope.starts_with("diagrams-") && !diagrams::render(&source.replace(theme, other)).unwrap().contains(scope));
        let css = doc.descendants().find(|n| n.has_tag_name("style")).and_then(|n| n.text()).unwrap();
        let css = css.replace("@media (prefers-color-scheme:dark){", "").replace("@supports (fill:var(--ink)){", "");
        let css = css.replace("@supports (fill:color-mix(in srgb,red,red)){", "");
        let selectors: Vec<&str> = css
            .split('}')
            .filter_map(|rule| rule.split('{').next())
            .flat_map(|s| s.split(','))
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect();
        assert!(selectors.len() > 40, "{selectors:?}");
        for s in selectors {
            assert_eq!(s.split(' ').next(), Some(&*format!(".{scope}")), "{s:?} styles the page around the SVG");
        }
        let ids: Vec<&str> = doc.descendants().filter_map(|n| n.attribute("id")).collect();
        assert_eq!(ids, [format!("{scope}-plain"), format!("{scope}-good")]);
    }
}

/// Whether something opaque in the background colour, drawn before the text, takes
/// the point its anchor and baseline name.
fn stands_on_ground(doc: &roxmltree::Document, text: roxmltree::Node) -> bool {
    let num = |n: roxmltree::Node, k: &str| n.attribute(k).unwrap().parse::<f64>().unwrap();
    let (x, y) = (num(text, "x"), num(text, "y"));
    doc.descendants().filter(|n| n.attribute("class").is_some_and(|c| c.starts_with("ko")) && n.range().start < text.range().start).any(
        |n| {
            if n.has_tag_name("rect") {
                let (left, top) = (num(n, "x"), num(n, "y"));
                return left <= x && x <= left + num(n, "width") && top <= y && y <= top + num(n, "height");
            }
            // A shape: the box around its corners, each the end of an M, an L, an A or a V.
            let (mut xs, mut ys) = (vec![], vec![]);
            for step in n.attribute("d").unwrap().split(['M', 'L', 'A', 'V', 'Z']) {
                let v: Vec<f64> = step.split_whitespace().map(|t| t.parse().unwrap()).collect();
                if let [.., px, _] = v[..] {
                    xs.push(px);
                }
                ys.extend(v.last());
            }
            let within = |v: f64, of: &[f64]| of.iter().any(|a| *a <= v) && of.iter().any(|a| *a >= v);
            within(x, &xs) && within(y, &ys)
        },
    )
}

/// The page behind a picture may be any colour, and a tint is see-through: what is
/// written in a box, on a note or beside a message brings its own ground.
#[test]
fn text_stands_on_an_opaque_ground() {
    let nodes = "a: Aa\n  tag: tg\n  note: nn\nb [good]: Bb\nc [round]: Cc\nd [diamond]: Dd\ne [cylinder]: Ee\n";
    for (kind, edges) in [
        ("flow", "a -> b: ab\nb -> c\nc -> d\nd -> e\nnote on a [warn]: sheet\n"),
        (
            "sequence",
            "a -> b: ab\nnote over a [warn]: sheet\nopt [bad]: when\n  a -> c: ac\n  loop: deep\n    c -> c: cc\n  note over c: inner\n",
        ),
    ] {
        let svg = diagrams::render(&format!("{kind}\ntitle: t\n{nodes}{edges}")).unwrap();
        let doc = roxmltree::Document::parse(&svg).unwrap();
        for text in doc.descendants().filter(|n| n.has_tag_name("text")) {
            assert!(stands_on_ground(&doc, text), "{kind}: {:?} stands on the page: {svg}", text.text());
        }
    }
    let svg = diagrams::render("stack\ntitle: t\na: Aa\n  note: nn\nb: Bb\n").unwrap();
    let doc = roxmltree::Document::parse(&svg).unwrap();
    for text in doc.descendants().filter(|n| n.has_tag_name("text")) {
        assert!(stands_on_ground(&doc, text), "stack: {:?} stands on the page: {svg}", text.text());
    }
}

type Point = (f64, f64);

/// An edge's path as it is written: where it runs, how long it is, and how it is dashed.
struct Line {
    /// Every point its data names, control points included, in order.
    points: Vec<Point>,
    length: f64,
    /// Dash, gap and offset.
    dashes: Option<[f64; 3]>,
    arrow_at_start: bool,
    arrow_at_end: bool,
}

fn apart(a: Point, b: Point) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

impl Line {
    fn read(path: &roxmltree::Node) -> Line {
        let (mut points, mut length): (Vec<Point>, f64) = (vec![], 0.0);
        let d = path.attribute("d").unwrap();
        for (i, command) in d.match_indices(|c: char| c.is_ascii_alphabetic()) {
            let rest = &d[i + 1..];
            let args = &rest[..rest.find(|c: char| c.is_ascii_alphabetic()).unwrap_or(rest.len())];
            let v: Vec<f64> = args.split_whitespace().map(|n| n.parse().unwrap()).collect();
            let at = points.last().copied().unwrap_or_default();
            let new: Vec<Point> = match command {
                "M" | "L" | "Q" | "C" => v.chunks(2).map(|p| (p[0], p[1])).collect(),
                "H" => vec![(v[0], at.1)],
                "V" => vec![(at.0, v[0])],
                "A" => vec![(v[5], v[6])],
                _ => panic!("{command} in {d}"),
            };
            // Of a curve with these control points, by de Casteljau's.
            let curve: Vec<Point> = std::iter::once(at).chain(new.iter().copied()).collect();
            let on = |t: f64| {
                let mut p = curve.clone();
                while p.len() > 1 {
                    p = p.windows(2).map(|w| (w[0].0 + (w[1].0 - w[0].0) * t, w[0].1 + (w[1].1 - w[0].1) * t)).collect();
                }
                p[0]
            };
            length += match command {
                "M" => 0.0,
                // A quarter of a circle.
                "A" => v[0] * std::f64::consts::FRAC_PI_2,
                _ => (0..200).map(|k| apart(on(f64::from(k) / 200.0), on(f64::from(k + 1) / 200.0))).sum(),
            };
            points.extend(new);
        }
        let dashes = path.attribute("stroke-dasharray").map(|a| {
            let (dash, gap) = a.split_once(' ').unwrap();
            [dash, gap, path.attribute("stroke-dashoffset").unwrap_or("0")].map(|n| n.parse().unwrap())
        });
        // An arrowhead's name is the scope, `-s` at the start, and the tone; the others name their shape.
        let arrow = |a: &str| path.attribute(a).is_some_and(|m| !["-tri", "-dia", "-fdia"].iter().any(|k| m.contains(k)));
        Line { points, length, dashes, arrow_at_start: arrow("marker-start"), arrow_at_end: arrow("marker-end") }
    }

    /// Where an arrowhead's tip is: 4 past the line's end, in the direction it ends in.
    fn tip(points: impl Iterator<Item = Point>) -> Point {
        let points: Vec<Point> = points.collect();
        let end = points[0];
        let from = *points.iter().find(|p| **p != end).expect("a direction");
        let part = 4.0 / apart(end, from);
        (end.0 + (end.0 - from.0) * part, end.1 + (end.1 - from.1) * part)
    }

    fn end_tip(&self) -> Point {
        Line::tip(self.points.iter().rev().copied())
    }

    fn start_tip(&self) -> Point {
        Line::tip(self.points.iter().copied())
    }

    /// Whether it is drawn, not in a gap, at `at` along it.
    fn drawn(&self, at: f64) -> bool {
        self.dashes.is_none_or(|[dash, gap, offset]| (at + offset).rem_euclid(dash + gap) < dash)
    }
}

fn edges(svg: &str) -> Vec<Line> {
    let doc = roxmltree::Document::parse(svg).unwrap();
    doc.descendants().filter(|n| n.attribute("class").is_some_and(|c| c.starts_with("edge "))).map(|n| Line::read(&n)).collect()
}

#[test]
fn an_arrowheads_tip_is_where_the_edge_ends() {
    let near = |got: Point, want: Point, what: &str| assert!(apart(got, want) < 0.15, "{what}: the tip is at {got:?}, not {want:?}");
    let example = |name: &str| diagrams::render(&std::fs::read_to_string(format!("examples/{name}.diagram")).unwrap()).unwrap();
    // On the lifelines, to the right and to the left, and back from a call to itself.
    let order = edges(&example("order"));
    let (app, api, cache, db) = (48.0, 164.1, 283.0, 390.7);
    let ends = [api, api, cache, api, db, api, cache, app];
    assert_eq!(order.len(), ends.len());
    for (e, x) in order.iter().zip(ends) {
        near(e.end_tip(), (x, e.points[e.points.len() - 1].1), "order");
    }
    // Along the slope an arc comes down at.
    near(edges(&example("deploy"))[0].end_tip(), (135.4, 72.0), "deploy");
    // 2 from the box at either end, whichever way the edges run.
    for direction in ["right", "down"] {
        for routing in ["curved", "orthogonal"] {
            let src = format!("flow\ntitle: t\ndirection: {direction}\nrouting: {routing}\na\nb\na <-> b\n");
            let svg = diagrams::render(&src).unwrap();
            let doc = roxmltree::Document::parse(&svg).unwrap();
            let f = |n: &roxmltree::Node, a: &str| n.attribute(a).unwrap().parse::<f64>().unwrap();
            let sides = |n: roxmltree::Node| {
                if direction == "right" { (f(&n, "x"), f(&n, "x") + f(&n, "width")) } else { (f(&n, "y"), f(&n, "y") + f(&n, "height")) }
            };
            let boxes: Vec<_> = doc.descendants().filter(|n| n.attribute("class") == Some("box t-plain")).map(sides).collect();
            let e = &edges(&svg)[0];
            let along = |p: Point| if direction == "right" { p.0 } else { p.1 };
            let gaps = [along(e.start_tip()) - boxes[0].1, boxes[1].0 - along(e.end_tip())];
            assert!(gaps.iter().all(|g| (g - 2.0).abs() < 0.15), "{direction}, {routing}: {gaps:?} between the tips and the boxes");
        }
    }
}

#[test]
fn a_dashed_arrow_has_a_dash_at_both_ends() {
    let mut pictures: Vec<String> =
        examples().iter().map(|src| diagrams::render(&std::fs::read_to_string(src).unwrap()).unwrap()).collect();
    // Lines of many lengths, of every shape a layout draws.
    for n in 0..40 {
        let label = "x".repeat(n);
        for src in [
            format!("sequence\ntitle: t\na\nb\na ..> b: {label}\nb ..> a\na ..> a\n"),
            format!("line\ntitle: t\na\nb: {label}{label}\nc\na ..> b\nc ..> a: {label}\nc ..> b\n"),
            format!("flow\ntitle: t\na\nb\nc\nd\na <..> b: {label}\na ..> c\nc <.. d\nd ..> b\n"),
            format!("flow\ntitle: t\nrouting: orthogonal\na\nb\nc\nd\na <..> b: {label}\na ..> c\nc <.. d\nd ..> b\n"),
        ] {
            pictures.push(diagrams::render(&src).unwrap());
        }
    }
    // Edges that share an arrowhead: those that join it draw none of their own, and every line is an arrow.
    let mut shared = vec![];
    for arrow in ["..>", "<..>"] {
        for (direction, routing) in [("right", "curved"), ("right", "orthogonal"), ("down", "curved"), ("down", "orthogonal")] {
            for n in 1..12 {
                let names = [n, 13 - n, n / 2 + 1, 3 * n % 7 + 1, 8].map(|w| "x".repeat(w));
                let mut src = format!("flow\ntitle: t\ndirection: {direction}\nrouting: {routing}\n");
                for (i, name) in names.iter().enumerate() {
                    src += &format!("a{i}: {name}\n");
                }
                src += "t\nu\n";
                for i in 0..names.len() {
                    src += &format!("a{i} {arrow} t\n");
                }
                src += &format!("a1 {arrow} u\na3 {arrow} u\n");
                shared.push(diagrams::render(&src).unwrap());
            }
        }
    }
    let (mut heads, mut tails, mut joined) = (0, 0, 0);
    let arrows = pictures.iter().flat_map(|svg| edges(svg)).filter(|e| e.arrow_at_start || e.arrow_at_end);
    for e in arrows.chain(shared.iter().flat_map(|svg| edges(svg))) {
        let Some([_, gap, _]) = e.dashes else { continue };
        let what = || format!("a line {} long, dashed {:?}", e.length, e.dashes);
        assert!((3.0..=7.8).contains(&gap), "uneven: {}", what());
        // The notch is 7 from the line's end. From just inside it to 2 out, the line is there;
        // and with no arrowhead, from the end itself.
        let from = |arrow: bool| if arrow { 6.5 } else { 0.3 };
        for on in [0.0, 0.5, 1.5, 2.5] {
            assert!(e.drawn(e.length - from(e.arrow_at_end) - on), "a gap at the end of {}", what());
            assert!(e.drawn(from(e.arrow_at_start) + on), "a gap at the start of {}", what());
        }
        (heads, tails) = (heads + usize::from(e.arrow_at_end), tails + usize::from(e.arrow_at_start));
        joined += usize::from(!e.arrow_at_start && !e.arrow_at_end);
    }
    assert!(heads > 400 && tails > 100 && joined > 100, "only {heads} heads, {tails} tails and {joined} joined");
}

/// A character of Chinese or Japanese is as wide as its text is high, and every kind gives
/// it that room.
#[test]
fn wide_characters_fit_where_they_are_put() {
    let text = "注".repeat(24);
    let room = |source: &str, class: &str, name: &str| -> Vec<f64> {
        let svg = diagrams::render(source).unwrap();
        let doc = roxmltree::Document::parse(&svg).unwrap();
        let of = |n: roxmltree::Node| n.attribute(name).unwrap().parse::<f64>().unwrap();
        doc.descendants().filter(|n| n.attribute("class") == Some(class)).map(of).collect()
    };
    let label = 24.0 * 13.0;
    let node = room(&format!("flow\ntitle: t\na: {text}\n"), "box t-plain", "width");
    assert!(node[0] > label, "a node: {node:?}");
    let layer = room(&format!("stack\ntitle: t\na: {text}\n"), "box t-plain", "width");
    assert!(layer[0] > label, "a layer: {layer:?}");
    let stops = room(&format!("line\ntitle: t\na: {text}\nb: {text}\n"), "stop t-plain", "cx");
    assert!(stops[1] - stops[0] > label, "stops: {stops:?}");
    let message = 24.0 * 12.0;
    let boxes = room(&format!("sequence\ntitle: t\na: A\nb: A\na -> b: {text}\n"), "box t-plain", "x");
    assert!(boxes[1] - boxes[0] > message, "lifelines: {boxes:?}");
}

/// The patch behind a label is as much wider than its text in every tone: a toned one is
/// drawn heavier, and so wider.
#[test]
fn a_labels_patch_is_as_wide_as_its_text_is_drawn() {
    let patch = |source: &str| -> f64 {
        let svg = diagrams::render(source).unwrap();
        let doc = roxmltree::Document::parse(&svg).unwrap();
        let ko = doc.descendants().find(|n| n.attribute("class") == Some("ko")).expect("a patch");
        ko.attribute("width").unwrap().parse().unwrap()
    };
    // Ten letters of 0.56 em, at 12 px, and 4 px on each side.
    let (text, plain) = ("aaaaaaaaaa", 10.0 * 0.56 * 12.0 + 8.0);
    for kind in ["flow\ntitle: t\na: A\nb: B\n", "line\ntitle: t\na: A\nb: B\n"] {
        for tone in ["plain", "muted", "accent", "good", "bad", "warn"] {
            let bold = if ["plain", "muted"].contains(&tone) { 1.0 } else { 1.07 };
            let (is, want) = (patch(&format!("{kind}a -> b [{tone}]: {text}\n")), (plain - 8.0) * bold + 8.0);
            assert!((is - want).abs() < 0.06, "{tone}: {is}, not {want}, in {kind}");
        }
    }
}

#[test]
fn stack_surfaces_have_one_contour_and_only_neutral_dividers() {
    let source = "stack\ntitle: Not a heading\ntheme: inherit\ngroup g [accent]: A & B\n  row\n    a: First\n    b [warn]: Second\n  c [plain]: Last";
    let svg = diagrams::render(source).unwrap();
    let doc = roxmltree::Document::parse(&svg).unwrap();
    let classes: Vec<_> = doc.descendants().filter_map(|n| n.attribute("class")).collect();
    let shapes: Vec<_> = classes.into_iter().filter(|s| s.starts_with("box ") || s.starts_with("tint ") || *s == "rule").collect();
    assert_eq!(shapes, ["tint t-accent", "tint t-accent", "tint t-warn", "rule", "rule", "rule", "box t-accent"]);
    let texts: Vec<_> = doc.descendants().filter(|n| n.has_tag_name("text")).filter_map(|n| n.text()).collect();
    assert_eq!(texts, ["A & B", "First", "Second", "Last"]);
    let outline = doc.descendants().find(|n| n.attribute("class") == Some("box t-accent")).unwrap();
    assert_eq!(outline.attribute("style"), Some("fill:none"));
}

#[test]
fn writing_checkout_returns_destination_first_preserves_the_svg() {
    for routing in ["curved", "orthogonal"] {
        let src = include_str!("../examples/checkout.diagram").replace("flow\n", &format!("flow\nrouting: {routing}\n"));
        let reversed =
            src.replace("review ..> web", "web <.. review").replace("bank ..> pay", "pay <.. bank").replace("ship ..> db", "db <.. ship");
        assert_ne!(src, reversed);
        assert_eq!(diagrams::render(&src).unwrap(), diagrams::render(&reversed).unwrap());
    }
}

#[test]
fn reversing_an_arrow_keeps_each_end_label_with_its_node() {
    let src = "compare\ntitle: Calls\npanel: One\n  a\n  b\n  a 'one' -> 'many' b [accent]: calls\npanel: Two\n  a\n  b\n  a 'one' ..> 'many' b: replies\n";
    let reversed = src.replace("a 'one' -> 'many' b", "b 'many' <-- 'one' a").replace("a 'one' ..> 'many' b", "b 'many' <.. 'one' a");
    assert_eq!(diagrams::render(src).unwrap(), diagrams::render(&reversed).unwrap());
}
