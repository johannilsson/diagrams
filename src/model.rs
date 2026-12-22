//! The input: one TOML document per diagram, read into these types and checked
//! before any layout runs, so every error names the thing that is wrong.

use serde::Deserialize;
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// Boxes and labelled arrows, laid out in layers.
    Flow,
    /// Two or more flows side by side, each under its own title.
    Compare,
    /// Stops on one track, in order, with notes under each.
    Line,
    /// Layers from top to bottom.
    Stack,
}

/// What a mark means. Each has one fixed hue that reads on light and dark grounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tone {
    #[default]
    Plain,
    Muted,
    Accent,
    Good,
    Bad,
    Warn,
}

/// The outline of a node in `flow` and `compare`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Shape {
    /// A box with slightly rounded corners.
    #[default]
    Box,
    /// A pill: ends rounded right through, for a start, an end, or a person.
    Round,
    /// A decision.
    Diamond,
    /// A store: a database, a bucket, a queue that keeps what it holds.
    Cylinder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    #[default]
    Right,
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LineStyle {
    #[default]
    Solid,
    Dashed,
}

/// What an edge draws at one of its ends, in `flow` and `compare`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Marker {
    /// The line meets the box and stops.
    None,
    /// A filled arrowhead: where the edge goes.
    Arrow,
    /// A hollow triangle: in a class diagram, the class extended or the interface implemented.
    Triangle,
    /// A hollow diamond: the whole that holds the part (aggregation).
    Diamond,
    /// A filled diamond: the whole that owns the part (composition).
    FilledDiamond,
}

fn arrow() -> Marker {
    Marker::Arrow
}

fn no_marker() -> Marker {
    Marker::None
}

/// How `flow` draws its edges.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Routing {
    /// Smooth curves through the waypoints.
    Curved,
    /// Straight runs and right-angled turns, with rounded corners.
    Orthogonal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    /// Its own light and dark colours (prefers-color-scheme), for use as an image file.
    #[default]
    Auto,
    /// The surrounding text colour (currentColor), for SVG pasted into a page.
    Inherit,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Node {
    pub id: String,
    /// Defaults to the id. A `\n` starts a new line.
    pub label: Option<String>,
    /// What the node is, in small capitals between the label and the note:
    /// "service", "rust crate", "external". `flow` and `compare` only.
    pub tag: Option<String>,
    /// Smaller, muted text under the label.
    pub note: Option<String>,
    #[serde(default)]
    pub tone: Tone,
    /// `flow` and `compare` only.
    #[serde(default)]
    pub shape: Shape,
    /// The id of a `[[group]]` this node is drawn inside.
    pub group: Option<String>,
}

impl Node {
    pub fn label(&self) -> &str {
        self.label.as_deref().unwrap_or(&self.id)
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Edge {
    pub from: String,
    pub to: String,
    pub label: Option<String>,
    #[serde(default)]
    pub tone: Tone,
    #[serde(default)]
    pub style: LineStyle,
    /// What is drawn where the edge meets `to`. `flow` and `compare` only.
    #[serde(default = "arrow")]
    pub head: Marker,
    /// What is drawn where the edge leaves `from`. `flow` and `compare` only.
    #[serde(default = "no_marker")]
    pub tail: Marker,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Group {
    pub id: String,
    pub label: Option<String>,
    #[serde(default)]
    pub tone: Tone,
}

/// One flow: what `flow` draws, and what each panel of `compare` holds.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Graph {
    #[serde(default, rename = "node")]
    pub nodes: Vec<Node>,
    #[serde(default, rename = "edge")]
    pub edges: Vec<Edge>,
    #[serde(default, rename = "group")]
    pub groups: Vec<Group>,
    #[serde(default)]
    pub direction: Direction,
    /// `curved` when not given. At the top of a `compare`, the default for its panels.
    pub routing: Option<Routing>,
    /// The short forms, folded into the lists above before any check runs:
    /// `[nodes]` and `[groups]` take `id = "Label"` or `id = { ... }`, in the
    /// order written; `edges` takes `"from -> to: label"` strings.
    #[serde(default, rename = "nodes")]
    short_nodes: toml::Table,
    #[serde(default, rename = "edges")]
    short_edges: Vec<String>,
    #[serde(default, rename = "groups")]
    short_groups: toml::Table,
}

/// One `id = "Label"` or `id = { label = ..., ... }` entry, as the full form.
fn short_entry<T: serde::de::DeserializeOwned>(what: &str, id: &str, v: &toml::Value) -> Result<T, String> {
    let mut t = match v {
        toml::Value::String(label) => toml::Table::from_iter([("label".to_string(), toml::Value::String(label.clone()))]),
        toml::Value::Table(t) => t.clone(),
        toml::Value::Array(_) => return Err(format!("{what} {id:?} is a list, and a {what} is a label or a table. In TOML every key after a [table] line belongs to that table: put `{id} = [...]` above the first [table] line")),
        _ => return Err(format!("{what} {id:?}: give a label in quotes, or a table such as {{ label = \"...\" }}")),
    };
    if t.contains_key("id") {
        return Err(format!("{what} {id:?}: the key before `=` is the id; leave `id` out of the table"));
    }
    t.insert("id".into(), toml::Value::String(id.into()));
    toml::Value::Table(t).try_into().map_err(|e: toml::de::Error| format!("{what} {id:?}: {}", e.message()))
}

/// An arrow in an edge string: an optional marker for the tail, the line, an
/// optional marker for the head. `--` (or `-`) is solid, `..` dashed; `>` is an
/// arrowhead, `|>` a triangle, `o` a diamond and `*` a filled one, on the right,
/// and their mirror images on the left: `->`, `..>`, `<|--`, `*--`, `..|>`, `--`.
fn arrow_of(a: &str) -> Option<(Marker, LineStyle, Marker)> {
    let ends = [("|>", "<|", Marker::Triangle), (">", "<", Marker::Arrow), ("*", "*", Marker::FilledDiamond), ("o", "o", Marker::Diamond)];
    let (mut tail, mut rest) = (Marker::None, a);
    if let Some((r, m)) = ends.iter().find_map(|(_, l, m)| rest.strip_prefix(l).map(|r| (r, *m))) {
        (tail, rest) = (m, r);
    }
    let (mut head, mut line) = (Marker::None, rest);
    if let Some((r, m)) = ends.iter().find_map(|(r, _, m)| rest.strip_suffix(r).map(|l| (l, *m))) {
        (head, line) = (m, r);
    }
    let style = match line {
        "-" | "--" => LineStyle::Solid,
        ".." => LineStyle::Dashed,
        _ => return None,
    };
    Some((tail, style, head))
}

/// `"from -> to"`, `"from ..> to"` (dashed) or any other arrow `arrow_of`
/// reads, then an optional `[tone]`, then an optional `: label`.
fn short_edge(s: &str) -> Result<Edge, String> {
    let bad = || format!("edge {s:?}: write it as \"from -> to\" or \"from ..> to\" (dashed), or with a class diagram's arrow such as \"base <|-- sub\", with an optional [tone] after it and \": label\" at the end");
    let (head, label) = match s.split_once(':') {
        Some((h, l)) => (h, Some(l.trim()).filter(|l| !l.is_empty()).map(str::to_string)),
        None => (s, None),
    };
    let (ends, tone) = match head.split_once('[') {
        Some((ends, t)) => {
            let t = t.trim().strip_suffix(']').ok_or_else(bad)?.trim();
            let tone: Tone = toml::Value::String(t.into()).try_into().map_err(|_| format!("edge {s:?}: {t:?} is not a tone (plain, muted, accent, good, bad, warn)"))?;
            (ends, tone)
        }
        None => (head, Tone::Plain),
    };
    // The arrow is a word of its own; `->` and `..>` may also go without spaces.
    let words: Vec<&str> = ends.split_whitespace().collect();
    let (from, (tail, style, marker), to) = match words[..] {
        [from, a, to] => (from, arrow_of(a).ok_or_else(bad)?, to),
        _ => {
            let (f, t, a) = if let Some((f, t)) = ends.split_once("..>") { (f, t, "..>") } else { let (f, t) = ends.split_once("->").ok_or_else(bad)?; (f, t, "->") };
            (f.trim(), arrow_of(a).expect("a known arrow"), t.trim())
        }
    };
    let id = |x: &str| !x.is_empty() && !x.contains(char::is_whitespace);
    if !id(from) || !id(to) {
        return Err(bad());
    }
    Ok(Edge { from: from.into(), to: to.into(), label, tone, style, head: marker, tail })
}

impl Graph {
    /// Folds the short forms into the full lists, short ones first.
    fn expand(&mut self) -> Result<(), String> {
        let mut nodes = vec![];
        for (id, v) in std::mem::take(&mut self.short_nodes) {
            nodes.push(short_entry("node", &id, &v)?);
        }
        nodes.append(&mut self.nodes);
        self.nodes = nodes;
        let mut groups = vec![];
        for (id, v) in std::mem::take(&mut self.short_groups) {
            groups.push(short_entry("group", &id, &v)?);
        }
        groups.append(&mut self.groups);
        self.groups = groups;
        let mut edges = std::mem::take(&mut self.short_edges).iter().map(|s| short_edge(s)).collect::<Result<Vec<_>, _>>()?;
        edges.append(&mut self.edges);
        self.edges = edges;
        Ok(())
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Panel {
    pub title: String,
    /// A line under the panel, such as its conclusion.
    pub footer: Option<String>,
    #[serde(default)]
    pub footer_tone: Tone,
    #[serde(flatten)]
    pub graph: Graph,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Diagram {
    pub kind: Kind,
    /// What the picture shows, in a sentence: the SVG's <title> and aria-label.
    pub title: String,
    #[serde(default)]
    pub theme: Theme,
    /// Fill the whole picture with the theme's background.
    #[serde(default)]
    pub background: bool,
    /// `line`: a label after the last stop, at the end of the track.
    pub end: Option<String>,
    #[serde(default)]
    pub tone: Tone,
    #[serde(default, rename = "panel")]
    pub panels: Vec<Panel>,
    #[serde(flatten)]
    pub graph: Graph,
}

pub fn parse(src: &str) -> Result<Diagram, String> {
    let mut d: Diagram = toml::from_str(src).map_err(|e| e.to_string().trim_end().to_string())?;
    d.graph.expand()?;
    for p in d.panels.iter_mut() {
        p.graph.expand().map_err(|e| format!("panel {:?}: {e}", p.title))?;
        if d.kind == Kind::Compare {
            p.graph.routing = p.graph.routing.or(d.graph.routing);
        }
    }
    check(&d)?;
    Ok(d)
}

fn check(d: &Diagram) -> Result<(), String> {
    if d.title.trim().is_empty() {
        return Err("`title` is empty: say in a sentence what the picture shows".into());
    }
    match d.kind {
        Kind::Compare => {
            if d.panels.len() < 2 {
                return Err(format!("`compare` needs at least two [[panel]]s, found {}", d.panels.len()));
            }
            if !d.graph.nodes.is_empty() || !d.graph.edges.is_empty() || !d.graph.groups.is_empty() {
                return Err("`compare` takes its nodes, edges and groups inside each [[panel]]".into());
            }
            for p in &d.panels {
                check_graph(&p.graph).map_err(|e| format!("panel {:?}: {e}", p.title))?;
            }
        }
        Kind::Flow | Kind::Line | Kind::Stack => {
            if !d.panels.is_empty() {
                return Err(format!("[[panel]] is only for `compare`, not `{:?}`", d.kind).to_lowercase());
            }
            check_graph(&d.graph)?;
            if d.kind != Kind::Flow && !d.graph.groups.is_empty() {
                return Err("[[group]] is only for `flow` and `compare`".into());
            }
            if d.kind != Kind::Flow && d.graph.routing.is_some() {
                return Err("`routing` is only for `flow` and `compare`".into());
            }
            if let (false, Some(n)) = (d.kind == Kind::Flow, d.graph.nodes.iter().find(|n| n.tag.is_some())) {
                return Err(format!("node {:?}: `tag` is only for `flow` and `compare`", n.id));
            }
            if let (false, Some(n)) = (d.kind == Kind::Flow, d.graph.nodes.iter().find(|n| n.shape != Shape::Box)) {
                return Err(format!("node {:?}: `shape` is only for `flow` and `compare`", n.id));
            }
            if let (false, Some(e)) = (d.kind == Kind::Flow, d.graph.edges.iter().find(|e| e.head != Marker::Arrow || e.tail != Marker::None)) {
                return Err(format!("edge {:?} -> {:?}: `head` and `tail` are only for `flow` and `compare`", e.from, e.to));
            }
            if d.kind == Kind::Stack && !d.graph.edges.is_empty() {
                return Err("`stack` draws no edges: its layers are in order".into());
            }
        }
    }
    if d.end.is_some() && d.kind != Kind::Line {
        return Err("`end` is only for `line`".into());
    }
    Ok(())
}

fn check_graph(g: &Graph) -> Result<(), String> {
    if g.nodes.is_empty() {
        return Err("no [[node]]s".into());
    }
    let mut ids = BTreeSet::new();
    for n in &g.nodes {
        if n.id.is_empty() {
            return Err("a [[node]] has an empty id".into());
        }
        if !ids.insert(n.id.as_str()) {
            return Err(format!("two nodes have the id {:?}", n.id));
        }
    }
    let mut groups = BTreeSet::new();
    for gr in &g.groups {
        if !groups.insert(gr.id.as_str()) {
            return Err(format!("two groups have the id {:?}", gr.id));
        }
    }
    for n in &g.nodes {
        if let Some(gr) = &n.group
            && !groups.contains(gr.as_str())
        {
            return Err(format!("node {:?} is in group {gr:?}, which no [[group]] declares", n.id));
        }
    }
    for gr in &g.groups {
        if !g.nodes.iter().any(|n| n.group.as_deref() == Some(&gr.id)) {
            return Err(format!("group {:?} has no nodes", gr.id));
        }
    }
    for e in &g.edges {
        for end in [&e.from, &e.to] {
            if !ids.contains(end.as_str()) {
                return Err(format!("edge {:?} -> {:?}: no node has the id {end:?}", e.from, e.to));
            }
        }
        if e.from == e.to {
            return Err(format!("edge {:?} -> {:?} goes from a node to itself", e.from, e.to));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn err(src: &str) -> String {
        parse(src).unwrap_err()
    }

    const OK: &str = "kind = \"flow\"\ntitle = \"t\"\n[[node]]\nid = \"a\"\n[[node]]\nid = \"b\"\n[[edge]]\nfrom = \"a\"\nto = \"b\"\n";

    #[test]
    fn a_small_flow_parses() {
        let d = parse(OK).unwrap();
        assert_eq!((d.kind, d.graph.nodes.len(), d.graph.edges.len()), (Kind::Flow, 2, 1));
        assert_eq!(d.graph.nodes[0].label(), "a", "the label defaults to the id");
    }

    #[test]
    fn every_reference_must_resolve() {
        assert!(err(&OK.replace("to = \"b\"", "to = \"c\"")).contains("no node has the id \"c\""));
        assert!(err(&format!("{OK}[[node]]\nid = \"a\"\n")).contains("two nodes have the id \"a\""));
        assert!(err(&OK.replace("id = \"b\"", "id = \"b\"\ngroup = \"g\"")).contains("no [[group]] declares"));
        assert!(err(&format!("{OK}[[group]]\nid = \"g\"\n")).contains("group \"g\" has no nodes"));
        assert!(err(&OK.replace("to = \"b\"", "to = \"a\"")).contains("from a node to itself"));
    }

    #[test]
    fn misspelt_keys_and_values_are_errors_not_ignored() {
        assert!(err(&OK.replace("to = \"b\"", "to = \"b\"\ncolour = \"red\"")).contains("colour"));
        assert!(err(&OK.replace("kind = \"flow\"", "kind = \"flows\"")).contains("flows"));
        assert!(err(&OK.replace("to = \"b\"", "to = \"b\"\ntone = \"red\"")).contains("red"));
    }

    #[test]
    fn each_kind_takes_only_what_it_draws() {
        assert!(err(&OK.replace("flow", "compare")).contains("at least two [[panel]]s"));
        assert!(err(&OK.replace("flow", "stack")).contains("draws no edges"));
        assert!(err(&format!("end = \"x\"\n{OK}")).contains("only for `line`"));
        assert!(err(&OK.replace("flow", "line").replace("id = \"b\"", "id = \"b\"\ntag = \"t\"")).contains("node \"b\": `tag` is only for"));
        assert!(parse(&OK.replace("id = \"b\"", "id = \"b\"\ntag = \"t\"")).is_ok());
        assert!(err(&OK.replace("flow", "stack").replace("[[edge]]\nfrom = \"a\"\nto = \"b\"\n", "").replace("id = \"b\"", "id = \"b\"\nshape = \"round\"")).contains("node \"b\": `shape` is only for"));
        assert!(err(&OK.replace("id = \"b\"", "id = \"b\"\nshape = \"circle\"")).contains("circle"));
        assert_eq!(parse(&OK.replace("id = \"b\"", "id = \"b\"\nshape = \"diamond\"")).unwrap().graph.nodes[1].shape, Shape::Diamond);
        assert!(err(&OK.replace("title = \"t\"", "title = \" \"")).contains("`title` is empty"));
        assert!(err(&OK.replace("flow", "line").replace("to = \"b\"", "to = \"b\"\ntail = \"diamond\"")).contains("`head` and `tail` are only for"));
        assert!(err(&OK.replace("to = \"b\"", "to = \"b\"\nhead = \"circle\"")).contains("circle"));
    }

    #[test]
    fn edge_strings_take_a_class_diagrams_arrows() {
        use Marker::*;
        let ends = |a: &str| {
            let e = short_edge(&format!("a {a} b")).unwrap_or_else(|e| panic!("{e}"));
            (e.tail, e.style, e.head)
        };
        let (solid, dashed) = (LineStyle::Solid, LineStyle::Dashed);
        assert_eq!(ends("->"), (None, solid, Arrow));
        assert_eq!(ends("-->"), (None, solid, Arrow));
        assert_eq!(ends("..>"), (None, dashed, Arrow));
        assert_eq!(ends("--"), (None, solid, None));
        assert_eq!(ends(".."), (None, dashed, None));
        assert_eq!(ends("<|--"), (Triangle, solid, None));
        assert_eq!(ends("..|>"), (None, dashed, Triangle));
        assert_eq!(ends("*--"), (FilledDiamond, solid, None));
        assert_eq!(ends("o--"), (Diamond, solid, None));
        assert_eq!(ends("--*"), (None, solid, FilledDiamond));
        assert_eq!(ends("<-->"), (Arrow, solid, Arrow));
        // The arrow decides only what is drawn: `from` is still the first id.
        let e = short_edge("base <|-- sub [accent]: one file").unwrap();
        assert_eq!((e.from.as_str(), e.to.as_str(), e.tone, e.label.as_deref()), ("base", "sub", Tone::Accent, Some("one file")));
        let e = short_edge("a->b").unwrap();
        assert_eq!((e.from.as_str(), e.to.as_str(), e.head), ("a", "b", Arrow));
        for bad in ["a <| b", "a |> b", "a ==> b", "a --- b", "a <|--| b", "a o b"] {
            assert!(short_edge(bad).unwrap_err().contains("write it as"), "{bad}");
        }
    }

    const SHORT: &str = "kind = \"flow\"\ntitle = \"t\"\nedges = [\"a -> b: GET: /x\", \"b ..> c [warn]\", \"c -> a [bad]: retry\"]\n[groups]\ng = \"G\"\nh = { label = \"H\", tone = \"accent\" }\n[nodes]\na = \"A\"\nb = { label = \"B\", tag = \"service\", group = \"g\" }\nc = { group = \"h\" }\n";
    const FULL: &str = "kind = \"flow\"\ntitle = \"t\"\n[[group]]\nid = \"g\"\nlabel = \"G\"\n[[group]]\nid = \"h\"\nlabel = \"H\"\ntone = \"accent\"\n[[node]]\nid = \"a\"\nlabel = \"A\"\n[[node]]\nid = \"b\"\nlabel = \"B\"\ntag = \"service\"\ngroup = \"g\"\n[[node]]\nid = \"c\"\ngroup = \"h\"\n[[edge]]\nfrom = \"a\"\nto = \"b\"\nlabel = \"GET: /x\"\n[[edge]]\nfrom = \"b\"\nto = \"c\"\ntone = \"warn\"\nstyle = \"dashed\"\n[[edge]]\nfrom = \"c\"\nto = \"a\"\nlabel = \"retry\"\ntone = \"bad\"\n";

    fn lists(d: &Diagram) -> String {
        format!("{:?}\n{:?}\n{:?}", d.graph.nodes, d.graph.edges, d.graph.groups)
    }

    #[test]
    fn the_short_form_is_the_full_form_written_shorter() {
        assert_eq!(lists(&parse(SHORT).unwrap()), lists(&parse(FULL).unwrap()));
    }

    #[test]
    fn short_nodes_keep_the_order_they_are_written_in() {
        // A line's stops and a stack's layers come in this order, so it must not be sorted.
        let d = parse("kind = \"line\"\ntitle = \"t\"\n[nodes]\nzeta = \"Z\"\nalpha = \"A\"\nmid = \"M\"\n[[node]]\nid = \"last\"\n").unwrap();
        assert_eq!(d.graph.nodes.iter().map(|n| n.id.as_str()).collect::<Vec<_>>(), ["zeta", "alpha", "mid", "last"]);
    }

    #[test]
    fn a_wrong_short_form_says_what_is_wrong() {
        let with = |from: &str, to: &str| err(&SHORT.replace(from, to));
        assert!(with("a -> b: GET: /x", "a => b").contains("write it as \"from -> to\""));
        assert!(with("a -> b: GET: /x", "a -> b c").contains("write it as"));
        assert!(with("a -> b: GET: /x", "a -> b [red]").contains("\"red\" is not a tone"));
        assert!(with("a -> b: GET: /x", "a -> b [good").contains("write it as"));
        assert!(with("a -> b: GET: /x", "a -> nowhere").contains("nowhere"), "a short edge is checked like a full one");
        assert!(with("a = \"A\"", "a = { id = \"x\" }").contains("leave `id` out"));
        assert!(with("a = \"A\"", "a = { colour = \"red\" }").contains("colour"));
        assert!(with("a = \"A\"", "a = 3").contains("give a label in quotes"));
        assert!(err(&format!("{SHORT}edges = [\"a -> b\"]\n")).contains("put `edges = [...]` above the first [table] line"));
        assert!(with("g = \"G\"", "g = { tag = \"x\" }").contains("group \"g\""), "groups take only what groups have");
    }

    #[test]
    fn short_and_full_forms_mix_short_first() {
        let d = parse(&format!("{SHORT}[[node]]\nid = \"d\"\n[[edge]]\nfrom = \"d\"\nto = \"a\"\n")).unwrap();
        assert_eq!(d.graph.nodes.last().unwrap().id, "d");
        assert_eq!(d.graph.edges.iter().map(|e| e.from.as_str()).collect::<Vec<_>>(), ["a", "b", "c", "d"]);
    }

    #[test]
    fn panels_take_the_short_form_too() {
        let src = "kind = \"compare\"\ntitle = \"t\"\n[[panel]]\ntitle = \"One\"\nedges = [\"a -> b\"]\n[panel.nodes]\na = \"A\"\nb = \"B\"\n[[panel]]\ntitle = \"Two\"\nedges = [\"a -> zz\"]\n[panel.nodes]\na = \"A\"\n";
        let e = err(src);
        assert!(e.contains("panel \"Two\"") && e.contains("zz"), "{e}");
        let d = parse(&src.replace("a -> zz", "a -> a2").replace("[panel.nodes]\na = \"A\"\n", "[panel.nodes]\na = \"A\"\na2 = \"A2\"\n")).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(d.panels[1].graph.nodes.len(), 2);
    }

    #[test]
    fn routing_is_for_flows_and_panels_take_it_from_the_top() {
        let err = parse("kind = \"stack\"\ntitle = \"t\"\nrouting = \"orthogonal\"\n[[node]]\nid = \"a\"\n").unwrap_err();
        assert!(err.contains("`routing` is only for `flow` and `compare`"), "{err}");
        let err = parse("kind = \"flow\"\ntitle = \"t\"\nrouting = \"square\"\n[[node]]\nid = \"a\"\n").unwrap_err();
        assert!(err.contains("square"), "{err}");
        let panel = |r: &str| format!("[[panel]]\ntitle = \"p\"\n{r}[[panel.node]]\nid = \"a\"\n");
        let d = parse(&format!("kind = \"compare\"\ntitle = \"t\"\nrouting = \"orthogonal\"\n{}{}", panel(""), panel("routing = \"curved\"\n"))).unwrap();
        assert_eq!(d.panels[0].graph.routing, Some(Routing::Orthogonal));
        assert_eq!(d.panels[1].graph.routing, Some(Routing::Curved), "a panel's own routing wins");
    }
}
