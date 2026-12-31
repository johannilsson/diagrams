# The format

A source is text: the kind on the first line, then lines of `what [tone]: text`. By
convention it is in a `.diagram` file.

```diagram
# A comment, on a line of its own.
flow
title: A request goes through the cache to the database; a miss fills the cache.

client: Client
group core: The service
  cache [accent]: Cache
    tag: service
    note: 30 s TTL
      per key
  db [cylinder]: Database

client -> cache: GET
cache ..> db [accent]: miss
note on cache [warn]: Misses are about 2 %
  of all requests
```

- **The kind** is `flow`, `compare`, `sequence`, `line` or `stack`.
- **The text** is everything after the first colon, as it is: no quotes, and no escapes. It
  can hold colons, brackets and `#`. The brackets and the text are optional where they say
  nothing: `web -> env` is an edge, and `web` alone is a node.
- **Indentation**, in spaces, means "belongs to": the details of a node, the nodes and groups in a
  group, the steps in a loop. Lines that belong together line up. A text goes on over
  several lines when the next one is indented under it. The exceptions are the lines that hold
  other lines, including `colors:`. For a multiline label on a node, a `row`, a `group`,
  a `panel` or a frame of a `sequence`, indent `label: ...` under it. Long labels and notes
  wrap between words in node boxes and inside Stack containers.
- **Blank lines** mean nothing. A `#` with a space after it starts a comment, on a line of
  its own, also in the middle of a text; `#1 slow` is text.
- **Order**: nodes are drawn in the order they are written, where the edges leave a choice.
  Settings come first, in the diagram and in a panel; then nodes and edges, in any order.

## Every line

| Line | For |
|---|---|
| `title: ...` | one sentence saying what the picture shows: the SVG's `<title>` and `aria-label`, so screen readers and search see it. The only line a source must have |
| `direction: right` | `flow` and `compare`: `right` (default) or `down` |
| `routing: curved` | `flow` and `compare`: `curved` (default) or `orthogonal` |
| `theme: auto` | `auto` (default) or `inherit`; see [Themes](colours.md#themes) |
| `colors:` | under it, the picture's own colours, such as `accent: #7a3cff`; see [Colours](colours.md#colours) |
| `background: false` | `false` (default), or `true` to fill the picture with the theme's background |
| `id [tone, shape]: Label` | a node. The label defaults to the id. See [Shapes](flow.md#shapes) and [Tones](colours.md#tones) |
| `tag: ...`, under a node | `flow`, `compare` and `sequence`: what it is, in small capitals under the label |
| `note: ...`, under a node | smaller, muted text under that |
| `group id [tone]: Label` | `flow` and `compare`: a boundary around the nodes indented under it, and around the groups, to any depth |
| `a -> b [tone]: text` | an edge; `a ..> b` is dashed. A `flow` and a `compare` also take a class diagram's arrows; see [Markers](flow.md#markers) |
| `note on id [tone]: ...` | `flow` and `compare`: a remark on a sheet beside a node. A node takes one |

## Ids

An id is one word of letters, digits, `-`, `_` and `.`, without `--` or `..`, which are the
lines of arrows. It cannot be a word that means
something of its own, in any kind: `title`, `theme`, `colors`, `background`, `direction`, `routing`,
`tone`, `panel`, `footer`, `group`, `label`, `tag`, `note`, `loop`, `opt`, `alt`, `else`; and
in a `line` or a `sequence` also `end`, and in a `line` also `start`.

## What is an error

Unknown words and values are errors, not ignored, so a typo shows up at once. So are an edge
to a node that does not exist, an edge from a node to itself (except in a `sequence`), two
nodes with one id, a group with no nodes, a line that lines up with nothing, a control
character, and what the kind does not draw: a `tag` or a `direction` in a `stack`, a `tone:`
at the top of a `flow`. The error says where, and which kinds take it.

Each kind adds lines of its own, on its page: [`flow`](flow.md), [`compare`](compare.md),
[`sequence`](sequence.md), [`line`](line.md) and [`stack`](stack.md).
