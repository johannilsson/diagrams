//! The project page, the docs page and the editor in `site/`: their source blocks are the
//! example files as they are, their pictures are committed SVGs, every snippet
//! in the docs renders, the docs name every key the format takes, and every
//! link within the site goes somewhere. What the editor draws is `web/check.mjs`'s to check.

use std::path::Path;

const PAGES: [&str; 3] = ["site/index.html", "site/docs.html", "site/editor.html"];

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
    assert!(seen >= 6, "only {seen} source blocks: the page shows each kind's source");
}

#[test]
fn every_picture_is_a_committed_example_with_its_title_as_alt() {
    let html = read("site/index.html");
    let images = tagged(&html, "img", "src");
    assert!(!images.is_empty(), "the page shows no pictures");
    for (src, rest) in images {
        let svg = Path::new("site").join(&src);
        assert!(svg.exists(), "{src} does not exist");
        let toml = std::fs::read_to_string(svg.with_extension("toml")).unwrap_or_else(|e| panic!("{src}: no source beside it: {e}"));
        let title = diagrams::parse(&toml).unwrap().title().to_string();
        let tag = &rest[..rest.find('>').unwrap()];
        let alt = tag.split("alt=\"").nth(1).and_then(|a| a.split('"').next()).unwrap_or_else(|| panic!("{src} has no alt"));
        assert_eq!(unescape(alt), title, "{src}: the alt text should be the diagram's title");
    }
}

#[test]
fn every_snippet_in_the_docs_renders() {
    let html = read("site/docs.html");
    let snippets = html.match_indices("<pre data-parse>").map(|(i, _)| body(&html[i..])).collect::<Vec<_>>();
    assert!(snippets.len() >= 7, "only {} snippets", snippets.len());
    for s in snippets {
        diagrams::render(&s).unwrap_or_else(|e| panic!("a snippet in the docs does not render: {e}\n{s}"));
    }
}

/// The keys one part of the format takes, as its own error lists them.
fn keys_of(src: &str) -> Vec<String> {
    let err = diagrams::parse(src).unwrap_err();
    let list = err.message().split("expected one of ").nth(1).unwrap_or_else(|| panic!("no key list in: {err}"));
    list.split(", ").map(|k| k.trim_matches(|c: char| c == '`' || c.is_whitespace()).to_string()).collect()
}

#[test]
fn the_docs_name_every_key_the_format_takes() {
    let docs = read("site/docs.html");
    // Every part of every kind: its error for an unknown key lists the keys it takes.
    let base = "kind = \"flow\"\ntitle = \"t\"\n";
    let mut keys = keys_of(&format!("{base}zzz = 1\n"));
    keys.extend(keys_of(&format!("{base}[[node]]\nid = \"a\"\nzzz = 1\n")));
    keys.extend(keys_of(&format!("{base}[[node]]\nid = \"a\"\n[[node]]\nid = \"b\"\n[[edge]]\nfrom = \"a\"\nto = \"b\"\nzzz = 1\n")));
    keys.extend(keys_of(&format!("{base}[[group]]\nid = \"g\"\nzzz = 1\n[[node]]\nid = \"a\"\ngroup = \"g\"\n")));
    keys.extend(keys_of("kind = \"compare\"\ntitle = \"t\"\nzzz = 1\n"));
    keys.extend(keys_of("kind = \"compare\"\ntitle = \"t\"\n[[panel]]\ntitle = \"p\"\nzzz = 1\n"));
    for kind in ["line", "stack", "sequence"] {
        keys.extend(keys_of(&format!("kind = \"{kind}\"\ntitle = \"t\"\nzzz = 1\n")));
        keys.extend(keys_of(&format!("kind = \"{kind}\"\ntitle = \"t\"\n[[node]]\nid = \"a\"\nzzz = 1\n")));
    }
    for step in ["{ zzz = 1 }", "{ alt = [{ zzz = 1 }] }"] {
        keys.extend(keys_of(&format!("kind = \"sequence\"\ntitle = \"t\"\nedges = [{step}]\n")));
    }
    keys.extend(keys_of(&format!("{base}edges = [{{ zzz = 1 }}]\n")));
    keys.sort();
    keys.dedup();
    // `id` is the key before `=` in the short form; the docs say so in words.
    for k in keys.iter().filter(|k| *k != "id") {
        // A table's key is written as TOML writes it: [nodes], [[panel]].
        let named = [format!("<code>{k}</code>"), format!("<code>[{k}]</code>"), format!("<code>[[{k}]]</code>")];
        assert!(named.iter().any(|n| docs.contains(n)), "the docs do not mention `{k}`");
    }
}

#[test]
fn every_link_within_the_site_goes_somewhere() {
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
            }
        }
        for asset in ["style.css", "highlight.js"] {
            assert!(html.contains(&format!("\"{asset}\"")) && Path::new("site").join(asset).exists(), "{page} and {asset}");
        }
    }
}

#[test]
fn the_editor_offers_every_example() {
    let html = read("site/editor.html");
    // The first option is the prompt, with no value.
    let mut offered = tagged(&html, "option", "value").into_iter().map(|(path, _)| path).filter(|p| !p.is_empty()).collect::<Vec<_>>();
    offered.sort();
    let mut examples = std::fs::read_dir("examples")
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|name| Path::new(name).extension().is_some_and(|e| e == "toml"))
        .map(|name| format!("../examples/{name}"))
        .collect::<Vec<_>>();
    examples.sort();
    assert_eq!(offered, examples);
}

#[test]
fn the_editor_script_finds_every_element_it_asks_for() {
    let html = read("site/editor.html");
    let script = read("site/editor.mjs");
    let asked =
        ["$(\"", "onCopy(\"", "onSave(\""].iter().flat_map(|call| script.split(call).skip(1)).map(|rest| rest.split('"').next().unwrap());
    let mut seen = 0;
    for id in asked {
        assert!(html.contains(&format!("id=\"{id}\"")), "editor.mjs asks for #{id}, which editor.html does not have");
        seen += 1;
    }
    assert!(seen >= 9, "only {seen} elements found in the script");
}
