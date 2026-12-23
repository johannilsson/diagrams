//! What comes out: the committed examples are what their sources render now, every
//! picture is well-formed SVG that says what it shows, and no text in a source can
//! become markup.

use std::path::PathBuf;

fn examples() -> Vec<PathBuf> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples");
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
fn each_committed_example_svg_is_what_its_source_renders() {
    for src in examples() {
        let want = diagrams::render(&std::fs::read_to_string(&src).unwrap()).unwrap();
        let svg = src.with_extension("svg");
        let have =
            std::fs::read_to_string(&svg).unwrap_or_else(|_| panic!("{} is missing: cargo run -- build examples/*.diagram", svg.display()));
        assert!(have == want, "{} is out of date: cargo run -- build examples/*.diagram", svg.display());
    }
}

/// `tests/toml` holds each example written in TOML.
#[test]
fn each_example_draws_the_same_from_toml() {
    for src in examples() {
        let name = src.file_stem().unwrap().to_str().unwrap();
        let toml = std::fs::read_to_string(format!("{}/tests/toml/{name}.toml", env!("CARGO_MANIFEST_DIR"))).unwrap();
        let text = std::fs::read_to_string(&src).unwrap();
        assert!(diagrams::render(&toml).unwrap() == diagrams::render(&text).unwrap(), "{name} differs from its TOML");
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

#[test]
fn text_from_the_source_is_never_markup() {
    let evil = r#"</text><script>alert(1)</script><text x="0" y="0"> & "quotes" 'too'"#;
    let toml_str = evil.replace('\\', "\\\\").replace('"', "\\\"");
    for kind in ["flow", "line", "stack", "sequence"] {
        let edge = if kind == "stack" { String::new() } else { format!("[[edge]]\nfrom = \"a\"\nto = \"b\"\nlabel = \"{toml_str}\"\n") };
        let src = format!(
            "kind = \"{kind}\"\ntitle = \"{toml_str}\"\n[[node]]\nid = \"a\"\nlabel = \"{toml_str}\"\nnote = \"{toml_str}\"\n[[node]]\nid = \"b\"\n{edge}"
        );
        let svg = diagrams::render(&src).unwrap();
        let doc = roxmltree::Document::parse(&svg).unwrap_or_else(|e| panic!("{kind}: {e}\n{svg}"));
        assert!(!doc.descendants().any(|n| n.has_tag_name("script")), "{kind}: a <script> element appeared");
        assert_eq!(doc.root_element().attribute("aria-label"), Some(evil), "{kind}: the title survives as text");
        assert!(doc.descendants().filter(|n| n.has_tag_name("text")).any(|n| n.text() == Some(evil)), "{kind}: the label survives as text");
    }
    // A node's tag, a group's title, a note and the texts at an edge's ends, as
    // flow and compare draw them.
    let src = format!(
        "kind = \"flow\"\ntitle = \"t\"\nedges = [{{ note = \"{toml_str}\", on = \"a\" }}]\n[[group]]\nid = \"g\"\nlabel = \"{toml_str}\"\n[[node]]\nid = \"a\"\ngroup = \"g\"\ntag = \"{toml_str}\"\n\
         [[node]]\nid = \"b\"\n[[edge]]\nfrom = \"a\"\nto = \"b\"\nhead_label = \"{toml_str}\"\ntail_label = \"{toml_str}\"\n"
    );
    let svg = diagrams::render(&src).unwrap();
    let doc = roxmltree::Document::parse(&svg).unwrap_or_else(|e| panic!("{e}\n{svg}"));
    assert!(!doc.descendants().any(|n| n.has_tag_name("script")), "a <script> element appeared");
    let texts: Vec<&str> = doc.descendants().filter(|n| n.has_tag_name("text")).filter_map(|n| n.text()).collect();
    let times = |s: &str| texts.iter().filter(|t| **t == s).count();
    assert_eq!((times(evil), times(&evil.to_uppercase())), (4, 1), "the title, the note, both ends and the tag: {texts:?}");
    // Text has no escapes, so this is every text of a flow, as it is.
    let src = format!("flow\ntitle: {evil}\ngroup g: {evil}\n  a: {evil}\n    note: {evil}\nb\na -> b: {evil}\nnote on a: {evil}\n");
    let svg = diagrams::render(&src).unwrap();
    let doc = roxmltree::Document::parse(&svg).unwrap_or_else(|e| panic!("{e}\n{svg}"));
    assert!(!doc.descendants().any(|n| n.has_tag_name("script")), "a <script> element appeared");
    let survive = doc.descendants().filter(|n| n.has_tag_name("text") && n.text() == Some(evil)).count();
    assert_eq!(survive, 5, "the group, the label, both notes and the edge's label survive as text");
    // The texts at an edge's ends are in quotes, so without any of their own.
    let quoted = "</text><script>1</script>&";
    let svg = diagrams::render(&format!("flow\ntitle: t\na\nb\na '{quoted}' -- '{quoted}' b\n")).unwrap();
    let doc = roxmltree::Document::parse(&svg).unwrap_or_else(|e| panic!("{e}\n{svg}"));
    assert!(!doc.descendants().any(|n| n.has_tag_name("script")), "a <script> element appeared");
    assert_eq!(doc.descendants().filter(|n| n.has_tag_name("text") && n.text() == Some(quoted)).count(), 2, "both ends");
    // When a sequence's frame's steps happen, and a note.
    let src = format!(
        "kind = \"sequence\"\ntitle = \"t\"\nedges = [{{ loop = \"{toml_str}\", edges = [\"a -> a\"] }}, {{ note = \"{toml_str}\", over = \"a\" }}]\n[nodes]\na = \"A\"\n"
    );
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
    let base = "kind = \"stack\"\ntitle = \"t\"\n[[node]]\nid = \"a\"\n";
    let auto = diagrams::render(base).unwrap();
    assert!(auto.contains("prefers-color-scheme:dark") && !auto.contains("currentColor"));
    let inherit = diagrams::render(&base.replace("title", "theme = \"inherit\"\ntitle")).unwrap();
    assert!(inherit.contains("--ink:currentColor") && !inherit.contains("prefers-color-scheme"));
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
    let bg = diagrams::render(&base.replace("title", "background = true\ntitle")).unwrap();
    assert!(bg.contains(r#"<rect class="bg""#) && !auto.contains(r#"<rect class="bg""#));
}

/// Pasted into one page, SVGs share their styles and ids with it and with each other.
#[test]
fn nothing_an_svg_brings_reaches_the_page_around_it() {
    for (theme, other) in [("auto", "inherit"), ("inherit", "auto")] {
        let source = format!(
            "kind = \"flow\"\ntitle = \"t\"\ntheme = \"{theme}\"\nbackground = true\nedges = [\"a -> b [good]\", \"a -> c\"]\n[nodes]\na = \"A\"\nb = \"B\"\nc = \"C\"\n"
        );
        let svg = diagrams::render(&source).unwrap();
        let doc = roxmltree::Document::parse(&svg).unwrap();
        let scope = doc.root_element().attribute("class").expect("the root has a class to hold the styles to");
        assert!(scope.starts_with("diagrams-") && !diagrams::render(&source.replace(theme, other)).unwrap().contains(scope));
        let css = doc.descendants().find(|n| n.has_tag_name("style")).and_then(|n| n.text()).unwrap();
        let css = css.replace("@media (prefers-color-scheme:dark){", "");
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
    let faces = "nodes = { a = { label = \"Aa\", tag = \"tg\", note = \"nn\" }, b = { label = \"Bb\", tone = \"good\" }";
    let shapes = "c = { label = \"Cc\", shape = \"round\" }, d = { label = \"Dd\", shape = \"diamond\" }, e = { label = \"Ee\", shape = \"cylinder\" } }";
    for (kind, edges) in [
        ("flow", r#""a -> b: ab", "b -> c", "c -> d", "d -> e", { note = "sheet", on = "a", tone = "warn" }"#),
        (
            "sequence",
            r#""a -> b: ab", { note = "sheet", over = "a", tone = "warn" }, { opt = "when", tone = "bad", edges = [
                "a -> c: ac", { loop = "deep", edges = ["c -> c: cc"] }, { note = "inner", over = "c" }] }"#,
        ),
    ] {
        let svg = diagrams::render(&format!("kind = \"{kind}\"\ntitle = \"t\"\nedges = [{edges}]\n{faces}, {shapes}\n")).unwrap();
        let doc = roxmltree::Document::parse(&svg).unwrap();
        for text in doc.descendants().filter(|n| n.has_tag_name("text")) {
            assert!(stands_on_ground(&doc, text), "{kind}: {:?} stands on the page: {svg}", text.text());
        }
    }
    let svg = diagrams::render("kind = \"stack\"\ntitle = \"t\"\nnodes = { a = { label = \"Aa\", note = \"nn\" }, b = \"Bb\" }").unwrap();
    let doc = roxmltree::Document::parse(&svg).unwrap();
    for text in doc.descendants().filter(|n| n.has_tag_name("text")) {
        assert!(stands_on_ground(&doc, text), "stack: {:?} stands on the page: {svg}", text.text());
    }
}
