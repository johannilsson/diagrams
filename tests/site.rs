//! The project page, the docs page and the editor in `site/`: their source blocks are the
//! example files as they are, their pictures are committed SVGs, every source in
//! `docs/` and in `llms.txt` renders, each names every word the format takes, and every link
//! within the site and between the Markdown pages goes somewhere. What the editor draws is
//! `web/check.mjs`'s to check.

use std::path::Path;

const PAGES: [&str; 3] = ["site/index.html", "site/docs.html", "site/editor.html"];

const SITE: &str = "https://markupartist.com/diagrams/";

fn read(path: &str) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn unescape(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#x27;", "'").replace("&amp;", "&")
}

/// Each `<tag ... attr="value"` in the page, with what follows its opening tag.
fn tagged<'a>(page: &'a str, tag: &str, attr: &str) -> Vec<(String, &'a str)> {
    let open = format!("<{tag} {attr}=\"");
    page.match_indices(&open)
        .map(|(i, _)| {
            let rest = &page[i + open.len()..];
            let end = rest.find('"').expect("a closed attribute");
            (rest[..end].to_string(), &rest[end..])
        })
        .collect()
}

/// The text of a `<pre ...>` whose opening tag starts `rest`.
fn body(rest: &str) -> String {
    unescape(&rest[rest.find('>').unwrap() + 1..rest.find("</pre>").unwrap()])
}

#[test]
fn every_source_block_is_its_example_file() {
    let mut seen = 0;
    for page in PAGES {
        let html = read(page);
        for (path, rest) in tagged(&html, "pre", "data-source") {
            assert_eq!(body(rest), read(&path).trim_end(), "{page}: {path} differs from the file");
            seen += 1;
        }
    }
    assert!(seen >= 2, "only {seen} source blocks: the page shows what a source looks like");
}

#[test]
fn every_picture_opens_in_the_editor() {
    for page in ["site/index.html", "site/docs.html"] {
        let html = read(page);
        let opened =
            tagged(&html, "a", "href").into_iter().map(|(href, _)| href).filter(|h| h.starts_with("editor.html#")).collect::<Vec<_>>();
        let shown = tagged(&html, "img", "src")
            .into_iter()
            .map(|(src, _)| {
                let list = if src.starts_with("pictures/") { "picture" } else { "example" };
                format!("editor.html#{list}={}", Path::new(&src).file_stem().unwrap().to_str().unwrap())
            })
            .collect::<Vec<_>>();
        assert_eq!(opened, shown, "{page}: each picture has a link after it that opens its own source");
    }
}

#[test]
fn every_picture_is_a_committed_example_with_its_title_as_alt() {
    for page in ["site/index.html", "site/docs.html"] {
        let html = read(page);
        let images = tagged(&html, "img", "src");
        assert!(!images.is_empty(), "{page} shows no pictures");
        for (src, rest) in images {
            let svg = Path::new("site").join(&src);
            assert!(svg.exists(), "{src} does not exist");
            let source =
                std::fs::read_to_string(svg.with_extension("diagram")).unwrap_or_else(|e| panic!("{src}: no source beside it: {e}"));
            let title = diagrams::parse(&source).unwrap().title().to_string();
            let tag = &rest[..rest.find('>').unwrap()];
            let alt = tag.split("alt=\"").nth(1).and_then(|a| a.split('"').next()).unwrap_or_else(|| panic!("{src} has no alt"));
            assert_eq!(unescape(alt), title, "{src}: the alt text should be the diagram's title");
            let drawn = std::fs::read_to_string(&svg).unwrap();
            assert_eq!(drawn, diagrams::render(&source).unwrap(), "{src} is out of date: diagrams build its source");
            // The room the page keeps for it while it loads is the size it has.
            for side in ["width", "height"] {
                let of = |s: &str| s.split_once(&format!(" {side}=\"")).and_then(|(_, v)| v.split_once('"')).map(|(v, _)| v.to_string());
                assert_eq!(of(tag), of(&drawn), "{page}: the {side} of {src}");
            }
        }
    }
}

/// The value of an attribute in the text of one tag.
fn attribute<'a>(tag: &'a str, name: &str) -> &'a str {
    tag.split_once(&format!(" {name}=\"")).and_then(|(_, v)| v.split_once('"')).unwrap_or_else(|| panic!("no {name} in {tag}")).0
}

fn number(tag: &str, name: &str) -> f64 {
    attribute(tag, name).parse().unwrap_or_else(|e| panic!("{name} in {tag}: {e}"))
}

/// Every number in a path's `d`, as the points it goes through: the paths here have only absolute points.
fn points(d: &str) -> Vec<(f64, f64)> {
    let numbers: Vec<f64> = d.split(|c: char| !c.is_ascii_digit() && c != '.').filter_map(|n| n.parse().ok()).collect();
    numbers.as_chunks().0.iter().map(|&[x, y]| (x, y)).collect()
}

/// The marker pen goes over what its card says, wherever a change to the layout has put that:
/// a line over the arrows along it, a patch over all labels of arrows, a dot over each arrowhead.
#[test]
fn every_pen_mark_is_on_what_it_marks() {
    let html = read("site/index.html");
    let (mut lines, mut patches, mut dots) = (0, 0, 0);
    for (src, rest) in tagged(&html, "img", "src") {
        let Some((_, pen)) = rest.split_once('>').filter(|(_, after)| after.starts_with("<svg class=\"pen\"")) else { continue };
        let pen = pen.split_once("</svg>").expect("a closed picture").0;
        let drawn = std::fs::read_to_string(Path::new("site").join(&src)).unwrap();
        assert_eq!(attribute(pen, "viewBox"), format!("0 0 {} {}", attribute(&drawn, "width"), attribute(&drawn, "height")), "{src}");
        let arrows: Vec<&str> = drawn.lines().filter(|l| l.starts_with("<path class=\"edge")).collect();
        for mark in pen.split('<').filter(|m| m.starts_with("path")) {
            // Written as `M` and a point, then `H` and where the line ends.
            let (start, end) = attribute(mark, "d").split_once('H').expect("a level line");
            let ((x, y), end) = (points(start)[0], end.parse::<f64>().unwrap());
            let level = arrows.iter().map(|a| points(attribute(a, "d"))).filter(|ps| ps.iter().all(|p| (p.1 - y).abs() < 0.1));
            let along: Vec<_> = level.map(|ps| (ps[0].0, ps[ps.len() - 1].0)).collect();
            let first = along.iter().map(|a| a.0).fold(f64::INFINITY, f64::min);
            let last = along.iter().map(|a| a.1).fold(0.0, f64::max);
            // An arrow is drawn to just short of its box, or to where it meets one it shares an arrowhead with.
            assert!((x - first).abs() < 0.1 && (0.0..=12.5).contains(&(end - last)), "{src}: the line is not over {along:?}");
            lines += 1;
        }
        for mark in pen.split('<').filter(|m| m.starts_with("rect")) {
            let (x, y) = (number(mark, "x"), number(mark, "y"));
            let (right, bottom) = (x + number(mark, "width"), y + number(mark, "height"));
            let behind: Vec<&str> = drawn.lines().filter(|l| l.starts_with("<rect class=\"ko\"")).collect();
            assert!(behind.len() > 1, "{src}: no labels to line up");
            for label in behind {
                let (left, top) = (number(label, "x"), number(label, "y"));
                let (wide, high) = (number(label, "width"), number(label, "height"));
                assert!(left > x && top > y && left + wide < right && top + high < bottom, "{src}: a label is outside the patch");
                assert!((left + wide / 2.0 - f64::midpoint(x, right)).abs() < 0.2, "{src}: a label is off the middle");
            }
            patches += 1;
        }
        let round: Vec<&str> = pen.split('<').filter(|m| m.starts_with("circle")).collect();
        let heads: Vec<_> =
            arrows.iter().filter(|a| a.contains("marker-end")).map(|a| *points(attribute(a, "d")).last().unwrap()).collect();
        assert!(round.is_empty() || round.len() == heads.len(), "{src}: {} dots for {} arrowheads", round.len(), heads.len());
        for (mark, head) in round.iter().zip(heads) {
            let off = (number(mark, "cx") - head.0).hypot(number(mark, "cy") - head.1);
            assert!(off < 4.0, "{src}: a dot is {off:.1} px off its arrowhead");
            dots += 1;
        }
    }
    assert_eq!((lines, patches, dots), (3, 1, 2));
}

/// A cat on a picture stands on something drawn: a level arrow, or the top of a group.
#[test]
fn every_cat_stands_on_what_is_drawn() {
    let html = read("site/index.html");
    let mut cats = 0;
    for (src, rest) in tagged(&html, "img", "src") {
        let figure = rest.split_once("</figure>").map_or("", |(figure, _)| figure);
        // The playground's picture is in no figure, and what follows it belongs to the next.
        let Some((_, cat)) = figure.split_once("<svg class=\"cat\"").filter(|(before, _)| !before.contains("<img")) else { continue };
        let drawn = std::fs::read_to_string(Path::new("site").join(&src)).unwrap();
        assert_eq!(attribute(cat, "viewBox"), format!("0 0 {} {}", attribute(&drawn, "width"), attribute(&drawn, "height")), "{src}");
        let place = &cat[cat.find("<use").expect("a cat")..];
        let (middle, feet) = (number(place, "x") + number(place, "width") / 2.0, number(place, "y") + number(place, "height"));
        let arrows = drawn.lines().filter(|l| l.starts_with("<path class=\"edge")).map(|l| points(attribute(l, "d")));
        let level = arrows.filter(|ps| ps.iter().all(|p| (p.1 - ps[0].1).abs() < 0.1)).map(|ps| (ps[0].0, ps[ps.len() - 1].0, ps[0].1));
        let groups = drawn.lines().filter(|l| l.starts_with("<rect class=\"grp"));
        let tops = groups.map(|l| (number(l, "x"), number(l, "x") + number(l, "width"), number(l, "y")));
        let held = level.chain(tops).any(|(left, right, top)| left < middle && middle < right && (0.0..=1.5).contains(&(top - feet)));
        assert!(held, "{src}: the cat's feet are at {feet}, with nothing under them at {middle}");
        cats += 1;
    }
    assert_eq!(cats, 2);
}

/// A source is read with its picture beside it, and none in `site/pictures/` is left over.
#[test]
fn every_source_in_the_docs_has_its_picture_beside_it() {
    let docs = read("site/docs.html");
    let mut shown = vec![];
    for (path, rest) in tagged(&docs, "pre", "data-source") {
        let after = &rest[rest.find("</pre>").unwrap()..];
        let (src, _) = tagged(after, "img", "src").into_iter().next().unwrap_or_else(|| panic!("no picture after {path}"));
        let picture = if let Some(name) = src.strip_prefix("../") { name.to_string() } else { format!("site/{src}") };
        assert_eq!(picture, path.replace(".diagram", ".svg"), "the picture after {path} is of another source");
        shown.push(path);
    }
    for entry in std::fs::read_dir("site/pictures").unwrap() {
        let name = entry.unwrap().file_name().into_string().unwrap().replace(".svg", ".diagram");
        assert!(shown.contains(&format!("site/pictures/{name}")), "the docs do not show site/pictures/{name}");
    }
}

/// The code for a program is that of `docs/library.md`, which is run: the Rust with the
/// tests, the JavaScript by `web/check.mjs`.
#[test]
fn every_program_in_the_docs_is_one_that_is_run() {
    let (docs, library) = (read("site/docs.html"), read("docs/library.md"));
    let programs = docs.match_indices("<pre data-code>").map(|(i, _)| body(&docs[i..])).collect::<Vec<_>>();
    assert_eq!(programs.len(), 2, "one for Rust, one for JavaScript");
    for (language, program) in ["rust", "js"].iter().zip(programs) {
        assert!(library.contains(&format!("```{language}\n{program}\n```")), "docs/library.md does not have:\n{program}");
    }
}

/// The contents name every heading, in order, and nothing else.
#[test]
fn the_docs_contents_list_every_section() {
    let docs = read("site/docs.html");
    let (contents, article) = docs.split_once("<article>").expect("the text, after its contents");
    let listed = contents.split("href=\"#").skip(1).map(|rest| rest.split('"').next().unwrap()).collect::<Vec<_>>();
    let headings = article.split("<h").skip(1).filter_map(|h| h.strip_prefix("2 id=\"").or(h.strip_prefix("3 id=\"")));
    assert_eq!(listed, headings.map(|rest| rest.split('"').next().unwrap()).collect::<Vec<_>>());
    // Links to these are out in the world.
    for id in ["basics", "nodes", "edges", "notes", "groups", "tones", "colours", "pages", "terminal", "ids", "commands"] {
        assert!(listed.contains(&id), "links to docs.html#{id} no longer go anywhere");
    }
}

/// Each picture of an arrow in the docs is what the edge written beside it draws. A marker
/// two of them use is defined in the first alone, as an id is in a page once.
#[test]
fn every_arrow_in_the_docs_looks_as_it_is_drawn() {
    let docs = read("site/docs.html");
    let mut shown = vec![];
    for (i, _) in docs.match_indices("<svg class=\"arrow\"") {
        let edge = docs[..i].rsplit_once("<code>").and_then(|(_, code)| code.split_once("</code>")).expect("an edge before its picture").0;
        let edge = unescape(edge);
        let picture = docs[i..].split_once('\n').and_then(|(_, rest)| rest.split_once("</svg>")).expect("a closed picture").0;
        let svg = diagrams::render(&format!("flow\ntitle: t\ntheme: inherit\na\nb\n{edge}\n")).unwrap();
        let drawn = svg.split_once("</style>\n").and_then(|(_, rest)| rest.split_once("</svg>")).expect("what is drawn").0;
        let shapes =
            |s: &str| s.lines().filter(|l| !l.contains("defs>") && !l.starts_with("<marker")).map(str::to_string).collect::<Vec<_>>();
        assert_eq!(shapes(picture), shapes(drawn), "`{edge}`");
        for marker in drawn.lines().filter(|l| l.starts_with("<marker")) {
            assert_eq!(docs.matches(marker).count(), 1, "`{edge}`: {marker}");
        }
        shown.push(edge);
    }
    assert_eq!(shown, ["a -> b", "a ..> b", "a <|-- b", "a ..|> b", "a *-- b", "a o-- b", "a -- b", "a .. b"]);
}

/// The page styles those pictures itself, as it leaves their style sheets out.
#[test]
fn the_docs_style_their_arrows_as_they_are_drawn() {
    let page = read("site/style.css");
    let drawn = diagrams::render("flow\ntitle: t\ntheme: inherit\na\nb\na <|-- b\n").unwrap();
    let live = drawn.split_once("@supports (fill:var(--ink)){").expect("the variables, apart").0;
    for class in [".box", ".edge", ".head.t-plain", ".hollow"] {
        let of = |css: &str, rule: &str| {
            let body = css.split_once(rule).unwrap_or_else(|| panic!("no {rule}")).1.split_once('}').expect("a closed rule").0;
            body.replace(' ', "").trim_end_matches(';').to_string()
        };
        // The page has its own ink and ground, by the same names.
        let named = of(&page, &format!(".arrow {} {{", class.trim_end_matches(".t-plain")))
            .replace("var(--ink)", "currentColor")
            .replace("var(--bg)", "#ffffff");
        let sheet = live.replace(",.diagrams-inherit .head.t-muted", "");
        assert_eq!(
            named,
            of(&sheet, &format!(".diagrams-inherit {class}{{")),
            "site/style.css: `.arrow {class}` is not as src/style.rs has it"
        );
    }
}

/// Every word an error lists as one a setting or a mark takes.
fn values() -> Vec<String> {
    let mut words = vec![];
    for line in ["direction: zzz", "routing: zzz", "theme: zzz", "background: zzz", "colors:\n  zzz: #fff", "a [zzz]"] {
        let err = diagrams::parse(&format!("flow\ntitle: t\n{line}\n")).unwrap_err();
        // A setting's are in backticks, a mark's in parentheses.
        let listed = err.message().split(['`', '(', ')', ',', ' ']).filter(|w| w.len() > 2 && w.chars().all(|c| c.is_ascii_lowercase()));
        words.extend(listed.filter(|w| !["not", "tone", "shape", "colour", "set"].contains(w)).map(str::to_string));
    }
    assert!(words.len() >= 22, "too few words in the errors: {words:?}");
    words
}

#[test]
fn the_docs_name_every_value() {
    let docs = read("site/docs.html");
    for w in values() {
        assert!(docs.contains(&format!("<code>{w}</code>")), "the docs do not mention `{w}`");
    }
}

/// The words that are no node's id in any kind.
const RESERVED: [&str; 17] = [
    "title",
    "theme",
    "colors",
    "background",
    "direction",
    "routing",
    "tone",
    "panel",
    "footer",
    "group",
    "label",
    "tag",
    "note",
    "loop",
    "opt",
    "alt",
    "else",
];

/// The editor and the pages mark each of them, and know which hold lines of their own.
#[test]
fn the_highlighter_knows_every_word() {
    let js = read("site/highlight.js");
    // The words between `start` and the end of its regular expression.
    let listed = |start: &str| -> Vec<&str> {
        let list = js.split_once(start).and_then(|(_, rest)| rest.split_once('/')).expect(start).0;
        list.split(['|', '(', ')']).collect()
    };
    let (words, holders) = (listed("const words = /^(?:"), listed("const holds = (what, word) => /^(?:"));
    for word in RESERVED.iter().chain(&["start", "end"]) {
        assert!(words.contains(word), "it does not mark `{word}`");
    }
    for word in ["colors", "group", "panel", "loop", "opt", "alt", "else"] {
        assert!(holders.contains(&word), "it takes the lines under `{word}` for its text");
    }
}

/// Both ways: each word the docs list as no id is refused as one, and none is left out.
#[test]
fn the_docs_list_the_words_that_are_no_ids() {
    let docs = read("site/docs.html");
    let section = docs.split("<h3 id=\"ids\">").nth(1).and_then(|s| s.split("<h").next()).expect("a section on ids");
    let listed = section.split("as its id:").nth(1).and_then(|s| s.split(", and in a").next()).expect("the list");
    let listed: Vec<&str> = listed.split("<code>").skip(1).map(|w| w.split('<').next().unwrap()).collect();
    let is_id = |kind: &str, word: &str| {
        diagrams::parse(&format!("{kind}\ntitle: t\n{word}\n{word} -> {word}\n")).map_err(|e| e.message().to_string())
    };
    for word in RESERVED {
        assert!(listed.contains(&word), "the docs do not list `{word}`");
    }
    for word in listed {
        let said = is_id("sequence", word).expect_err(word);
        assert!(
            said.starts_with(&format!("`{word}`")) || said.starts_with("a group is") || said.starts_with("a second"),
            "`{word}`: {said}"
        );
    }
    is_id("sequence", "end").expect_err("`end` closes nothing in a sequence");
    is_id("sequence", "ends").expect("a word that only starts as one of them is an id");
    is_id("line", "start").expect_err("`start` is a line's label");
    is_id("sequence", "start").expect("`start` is an id in a sequence");
    diagrams::parse("flow\ntitle: t\nend\n").expect("`end` is an id in a flow");
}

#[test]
fn every_link_within_the_site_goes_somewhere() {
    let editor = read("site/editor.html");
    for page in PAGES {
        let html = read(page);
        for (href, _) in tagged(&html, "a", "href") {
            if href.starts_with("http") {
                continue;
            }
            if let Some(("", id)) = href.split_once('#') {
                assert!(html.contains(&format!("id=\"{id}\"")), "{page}: #{id} goes nowhere");
            } else {
                let target = Path::new("site").join(href.split('#').next().unwrap());
                assert!(target.exists() || href == "./", "{page}: {href} goes nowhere");
                if let Some(name) = href.strip_prefix("editor.html#picture=") {
                    assert!(Path::new(&format!("site/pictures/{name}.diagram")).exists(), "{page}: {href} goes nowhere");
                }
                if let Some(name) = href.strip_prefix("editor.html#example=") {
                    assert!(editor.contains(&format!("\"../examples/{name}.diagram\"")), "{page}: the editor has no example {name}");
                }
            }
        }
        for asset in ["style.css", "highlight.js"] {
            assert!(html.contains(&format!("\"{asset}\"")) && Path::new("site").join(asset).exists(), "{page} and {asset}");
        }
    }
}

/// What a shared link shows: the page's own title and description, and a picture of the size it says.
#[test]
fn every_page_can_be_shared() {
    let between = |html: &str, start: &str, end: &str| {
        html.split_once(start).and_then(|(_, rest)| rest.split_once(end)).unwrap_or_else(|| panic!("no {start}")).0.to_string()
    };
    for page in PAGES {
        let html = read(page);
        let property = |name: &str| between(&html, &format!("<meta property=\"og:{name}\" content=\""), "\"");
        assert_eq!(property("title"), between(&html, "<title>", "</title>"), "{page}");
        assert_eq!(property("description"), between(&html, "<meta name=\"description\" content=\"", "\""), "{page}");
        let own = page.strip_prefix("site/").expect("a page of the site");
        assert_eq!(property("url"), format!("{SITE}{}", if own == "index.html" { "" } else { own }), "{page}");
        let image = property("image");
        let png = std::fs::read(Path::new("site").join(image.strip_prefix(SITE).expect("a picture of the site"))).unwrap();
        // A PNG's width and height are the two numbers after its signature and its first chunk's head.
        let number = |at: usize| u32::from_be_bytes(png[at..at + 4].try_into().expect("four bytes")).to_string();
        assert_eq!((number(16), number(20)), (property("image:width"), property("image:height")), "{page}");
        for (href, _) in tagged(&html, "link rel=\"icon\"", "href") {
            assert!(Path::new("site").join(&href).exists(), "{page}: no {href}");
        }
    }
}

/// The names of the example sources, sorted.
fn examples() -> Vec<String> {
    let mut names = std::fs::read_dir("examples")
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|name| Path::new(name).extension().is_some_and(|e| e == "diagram"))
        .collect::<Vec<_>>();
    names.sort();
    names
}

#[test]
fn the_editor_offers_every_example() {
    let html = read("site/editor.html");
    let list = html.split("<select id=\"examples\"").nth(1).and_then(|s| s.split("</select>").next()).expect("the list of examples");
    // The first option is the prompt, with no value.
    let mut offered = tagged(list, "option", "value").into_iter().map(|(path, _)| path).filter(|p| !p.is_empty()).collect::<Vec<_>>();
    offered.sort();
    let examples = examples().iter().map(|name| format!("../examples/{name}")).collect::<Vec<_>>();
    assert_eq!(offered, examples);
}

#[test]
fn each_script_finds_every_element_it_asks_for() {
    for (page, script, least) in [("site/editor.html", "site/editor.mjs", 9), ("site/index.html", "site/home.mjs", 9)] {
        let (html, js) = (read(page), read(script));
        let asked =
            ["$(\"", "onCopy(\"", "onSave(\""].iter().flat_map(|call| js.split(call).skip(1)).map(|rest| rest.split('"').next().unwrap());
        let mut seen = 0;
        for id in asked {
            assert!(html.contains(&format!("id=\"{id}\"")), "{script} asks for #{id}, which {page} does not have");
            seen += 1;
        }
        assert!(seen >= least, "only {seen} elements found in {script}");
    }
}

/// Each example the playground offers is there, and has the text its hint says to change.
#[test]
fn the_playground_hints_at_what_its_examples_say() {
    let html = read("site/index.html");
    let mut kinds = vec![];
    for (name, rest) in tagged(&html, "button type=\"button\"", "data-name") {
        let source = read(&format!("examples/{name}.diagram"));
        let hint = rest.split_once("data-hint=\"").and_then(|(_, h)| h.split_once('"')).expect("a hint").0;
        let (from, to) = hint
            .split_once('“')
            .and_then(|(_, h)| h.split_once("” to “"))
            .and_then(|(from, h)| h.split_once('”').map(|(to, _)| (from, to)))
            .expect("what to change, and to what");
        assert!(source.contains(from), "{name}: the source has no “{from}”");
        diagrams::render(&source.replace(from, to)).unwrap_or_else(|e| panic!("{name}: what the hint says gives {e}"));
        kinds.push(source.lines().find(|l| !l.starts_with('#')).expect("a kind").to_string());
    }
    assert_eq!(kinds, ["flow", "compare", "line", "stack", "sequence"]);
}

#[test]
fn the_page_pins_the_version_it_describes() {
    let pinned = format!("cargo install diagrams --version {}\n", env!("CARGO_PKG_VERSION"));
    assert!(read("site/index.html").contains(&pinned), "site/index.html does not say `{}`", pinned.trim());
}

#[test]
fn the_readme_opens_with_a_picture_and_its_source() {
    let readme = read("README.md");
    let (picture, rest) = readme.split_once("](").and_then(|(_, r)| r.split_once(".svg)")).expect("a picture");
    let source = rest.split("```\n").nth(1).expect("a source after the picture");
    assert_eq!(source, read(&format!("{picture}.diagram")), "the README's first source is not that of its first picture");
}

/// The pages of the documentation, sorted.
fn doc_pages() -> Vec<String> {
    let mut pages = std::fs::read_dir("docs")
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|name| Path::new(name).extension().is_some_and(|e| e == "md"))
        .collect::<Vec<_>>();
    pages.sort();
    pages
}

/// The sources in a Markdown text: each block marked `diagram`.
fn sources(text: &str) -> Vec<&str> {
    text.split("```diagram\n").skip(1).map(|rest| rest.split("```").next().unwrap()).collect()
}

/// Each kind's page shows it, and what any page shows renders.
#[test]
fn every_source_in_the_markdown_docs_renders() {
    for page in doc_pages() {
        for s in sources(&read(&format!("docs/{page}"))) {
            diagrams::render(s).unwrap_or_else(|e| panic!("a source in docs/{page} does not render: {e}\n{s}"));
        }
    }
    for kind in ["flow", "compare", "sequence", "line", "stack"] {
        let page = read(&format!("docs/{kind}.md"));
        assert!(sources(&page).iter().any(|s| s.lines().next() == Some(kind)), "docs/{kind}.md shows no `{kind}`");
    }
}

#[test]
fn the_markdown_docs_name_every_word() {
    let format = read("docs/format.md");
    let ids =
        format.split("something of its own, in any kind:").nth(1).and_then(|s| s.split("\n\n").next()).expect("the words that are no ids");
    for word in RESERVED.iter().chain(&["start", "end"]) {
        assert!(ids.contains(&format!("`{word}`")), "docs/format.md does not say that `{word}` is no id");
    }
    let all = doc_pages().iter().map(|page| read(&format!("docs/{page}"))).collect::<String>();
    for w in values() {
        assert!(all.contains(&format!("`{w}`")), "no page in docs/ mentions `{w}`");
    }
}

#[test]
fn the_docs_index_lists_every_page() {
    let index = read("docs/README.md");
    for page in doc_pages().iter().filter(|page| *page != "README.md") {
        assert!(index.contains(&format!("]({page})")), "docs/README.md does not list {page}");
    }
}

/// The ids GitHub gives a Markdown page's headings.
fn anchors(markdown: &str) -> Vec<String> {
    let mut in_code = false;
    let mut ids = vec![];
    for line in markdown.lines() {
        if line.starts_with("```") {
            in_code = !in_code;
        } else if line.starts_with('#') && !in_code {
            let title = line.trim_start_matches('#').trim().to_lowercase();
            ids.push(title.chars().filter(|c| c.is_alphanumeric() || "-_ ".contains(*c)).collect::<String>().replace(' ', "-"));
        }
    }
    ids
}

/// Between the Markdown pages, and from the site and `llms.txt` to them on GitHub.
#[test]
fn every_link_to_a_page_in_the_repository_goes_somewhere() {
    let goes_somewhere = |from: &str, target: &Path, id: Option<&str>| {
        assert!(target.exists(), "{from}: {} is not there", target.display());
        if let Some(id) = id {
            let page = read(target.to_str().unwrap());
            assert!(anchors(&page).iter().any(|a| a == id), "{from}: {} has no heading #{id}", target.display());
        }
    };
    let split = |link: &str| -> (String, Option<String>) {
        link.split_once('#').map_or((link.to_string(), None), |(path, id)| (path.to_string(), Some(id.to_string())))
    };
    let docs = doc_pages().into_iter().map(|page| format!("docs/{page}"));
    for page in docs.chain(["README.md", "CLAUDE.md", "STYLE.md", "CHANGELOG.md"].map(str::to_string)) {
        let text = read(&page);
        for link in text.split("](").skip(1).map(|rest| rest.split(')').next().unwrap()).filter(|link| !link.starts_with("http")) {
            let (path, id) = split(link);
            let target = if path.is_empty() { Path::new(&page).to_path_buf() } else { Path::new(&page).with_file_name(path) };
            goes_somewhere(&page, &target, id.as_deref());
        }
    }
    for from in PAGES.into_iter().chain(["site/llms.txt", "src/lib.rs"]) {
        let text = read(from);
        for prefix in
            ["https://github.com/johannilsson/diagrams/blob/main/", "https://raw.githubusercontent.com/johannilsson/diagrams/main/"]
        {
            for rest in text.split(prefix).skip(1) {
                let (path, id) = split(rest.split(['"', ')', ' ']).next().unwrap());
                goes_somewhere(from, Path::new(&path), id.as_deref());
            }
        }
    }
}

/// An agent has only this file to go by: each kind is shown, and what is shown renders.
#[test]
fn every_source_in_llms_txt_renders() {
    let text = read("site/llms.txt");
    let sources = sources(&text);
    for s in &sources {
        diagrams::render(s).unwrap_or_else(|e| panic!("a source in llms.txt does not render: {e}\n{s}"));
    }
    for kind in ["flow", "compare", "sequence", "line", "stack"] {
        assert!(sources.iter().any(|s| s.lines().next() == Some(kind)), "llms.txt shows no `{kind}`");
    }
}

#[test]
fn llms_txt_names_every_word() {
    let text = read("site/llms.txt");
    let ids = text.lines().find(|l| l.starts_with("- No node can have one of these words")).expect("the words that are no ids");
    for word in RESERVED.iter().chain(&["start", "end"]) {
        assert!(ids.contains(&format!("`{word}`")), "llms.txt does not say that `{word}` is no id");
    }
    for w in values() {
        assert!(text.contains(&format!("`{w}`")), "llms.txt does not mention `{w}`");
    }
}

/// It is read away from the site, so its links are whole; those to the site go somewhere.
#[test]
fn llms_txt_links_an_example_of_each_kind_and_nothing_missing() {
    let text = read("site/llms.txt");
    let links = text.split("](").skip(1).map(|rest| rest.split(')').next().unwrap()).filter(|link| link.starts_with("https://"));
    let mut kinds = vec![];
    for link in links {
        let Some(path) = link.strip_prefix(SITE) else { continue };
        if path.starts_with("examples/") {
            let source = read(path);
            kinds.push(source.lines().find(|l| !l.is_empty() && !l.starts_with("# ")).expect("a kind").to_string());
        } else {
            assert!(Path::new("site").join(path).exists(), "llms.txt: {link} goes nowhere");
        }
    }
    for kind in ["flow", "compare", "sequence", "line", "stack"] {
        assert!(kinds.iter().any(|k| k == kind), "llms.txt links no example of a `{kind}`");
    }
}

/// It gives the pages' address once, and then their names.
#[test]
fn llms_txt_names_only_pages_that_exist() {
    let text = read("site/llms.txt");
    let section = text.split("\n## Docs\n").nth(1).and_then(|s| s.split("\n## ").next()).expect("a section on the docs");
    let pages = section.lines().filter_map(|l| l.strip_prefix("- ")).map(|l| l.split(": ").next().unwrap());
    let names = pages.flat_map(|p| p.split(", ")).map(|name| name.trim_matches('`')).collect::<Vec<_>>();
    assert!(names.len() >= 9, "only {names:?}");
    for name in names {
        assert!(Path::new("docs").join(format!("{name}.md")).exists(), "llms.txt: there is no docs/{name}.md");
    }
}

/// A rule in `docs/` about what is an error: a source just outside it, and one just inside.
struct Claim {
    page: &'static str,
    rule: &'static str,
    wrong: &'static str,
    /// What its error says, so that it fails for this rule and no other.
    says: &'static str,
    right: &'static str,
}

const CLAIMS: [Claim; 12] = [
    Claim {
        page: "format.md",
        rule: "an edge joins nodes that exist",
        wrong: "flow\ntitle: t\na\na -> b",
        says: "no node has the id \"b\"",
        right: "flow\ntitle: t\na\nb\na -> b",
    },
    Claim {
        page: "format.md",
        rule: "only in a `sequence` does an edge go from a node to itself",
        wrong: "flow\ntitle: t\na\na -> a",
        says: "goes from a node to itself",
        right: "sequence\ntitle: t\na\na -> a: x",
    },
    Claim {
        page: "format.md",
        rule: "a group has a node",
        wrong: "flow\ntitle: t\na\ngroup g",
        says: "group \"g\" has no nodes",
        right: "flow\ntitle: t\ngroup g\n  a",
    },
    Claim {
        page: "format.md",
        rule: "a `tone:` at the top is not for a `flow`",
        wrong: "flow\ntitle: t\ntone: good\na",
        says: "only for `line` and `stack`",
        right: "line\ntitle: t\ntone: good\na\nb",
    },
    Claim {
        page: "limits.md",
        rule: "a control character is an error",
        wrong: "flow\ntitle: t\na: x\u{1}y",
        says: "U+0001 is a character no picture can show",
        right: "flow\ntitle: t\na: xy",
    },
    Claim {
        page: "colours.md",
        rule: "`ink` needs a colour for dark mode, and a tone does not",
        wrong: "flow\ntitle: t\ncolors:\n  ink: #123\na",
        says: "needs a colour for dark mode too",
        right: "flow\ntitle: t\ncolors:\n  ink: #123, dark #eee\n  good: #0a5\na",
    },
    Claim {
        page: "colours.md",
        rule: "with `theme: inherit`, a tone can be set, and the ink cannot",
        wrong: "flow\ntitle: t\ntheme: inherit\ncolors:\n  ink: #123, dark #eee\na",
        says: "is the page's own",
        right: "flow\ntitle: t\ntheme: inherit\ncolors:\n  good: #0a5\na",
    },
    Claim {
        page: "colours.md",
        rule: "a colour as the label of a node with a tone's name goes in a `label:`",
        wrong: "flow\ntitle: t\ngood: #123",
        says: "a colour is set under `colors:`",
        right: "flow\ntitle: t\nother: #123\ngood\n  label: #123",
    },
    Claim {
        page: "sequence.md",
        rule: "a frame has something in it, and a note is enough",
        wrong: "sequence\ntitle: t\na\nb\na -> b: x\nloop: y",
        says: "nothing happens in \"y\"",
        right: "sequence\ntitle: t\na\nb\na -> b: x\nloop: y\n  note over a: z",
    },
    Claim {
        page: "stack.md",
        rule: "a container has a child, and the word `row` alone is a node",
        wrong: "stack\ntitle: t\nrow clients",
        says: "empty `row`",
        right: "stack\ntitle: t\nrow",
    },
    Claim {
        page: "stack.md",
        rule: "two containers cannot have one id",
        wrong: "stack\ntitle: t\nrow a\n  b\nrow a\n  c",
        says: "two nodes have the id \"a\"",
        right: "stack\ntitle: t\nrow a\n  b\nrow d\n  c",
    },
    Claim {
        page: "stack.md",
        rule: "at most eight levels of rows and groups",
        wrong: "stack\ntitle: t\ngroup\n group\n  group\n   group\n    group\n     group\n      group\n       group\n        group\n         a",
        says: "at most 8 levels",
        right: "stack\ntitle: t\ngroup\n group\n  group\n   group\n    group\n     group\n      group\n       group\n        a",
    },
];

/// It does not read the pages: a claim that fails here is one to correct there too, in
/// `site/docs.html` and `site/llms.txt` as well.
#[test]
fn what_the_docs_call_an_error_is_one_and_its_neighbour_is_not() {
    for Claim { page, rule, wrong, says, right } in CLAIMS {
        assert!(Path::new("docs").join(page).exists(), "there is no docs/{page}");
        let Err(e) = diagrams::render(wrong) else { panic!("docs/{page}, {rule}: this draws:\n{wrong}") };
        assert!(e.message().contains(says), "docs/{page}, {rule}: the error is about something else: {}", e.message());
        diagrams::render(right).unwrap_or_else(|e| panic!("docs/{page}, {rule}: this does not draw: {e}\n{right}"));
    }
}
