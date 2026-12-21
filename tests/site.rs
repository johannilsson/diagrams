//! `site/index.html` shows the examples: its source blocks are the example
//! files as they are, and its pictures are their committed SVGs, so the page
//! cannot show a source and a picture that disagree.

use std::path::Path;

fn page() -> String {
    std::fs::read_to_string("site/index.html").expect("site/index.html")
}

fn unescape(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#x27;", "'").replace("&amp;", "&")
}

/// Each `<tag ... attr="value"` in the page, with what follows its opening tag.
fn tagged<'a>(page: &'a str, tag: &str, attr: &str) -> Vec<(String, &'a str)> {
    let open = format!("<{tag} {attr}=\"");
    page.match_indices(&open).map(|(i, _)| {
        let rest = &page[i + open.len()..];
        let end = rest.find('"').expect("a closed attribute");
        (rest[..end].to_string(), &rest[end..])
    }).collect()
}

#[test]
fn every_source_block_is_its_example_file() {
    let page = page();
    let blocks = tagged(&page, "pre", "data-source");
    assert!(!blocks.is_empty(), "the page shows no sources");
    for (path, rest) in blocks {
        let body = &rest[rest.find('>').unwrap() + 1..rest.find("</pre>").unwrap()];
        let file = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
        assert_eq!(unescape(body), file.trim_end(), "{path} on the page differs from the file");
    }
}

#[test]
fn every_picture_is_a_committed_example_with_its_title_as_alt() {
    let page = page();
    let images = tagged(&page, "img", "src");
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
