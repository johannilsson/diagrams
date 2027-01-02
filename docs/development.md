# Development

```sh
cargo test --workspace         # unit tests, the examples, the CLI
cargo clippy --workspace --all-targets   # keep it at zero warnings
cargo run -- build examples/*.diagram site/pictures/*.diagram golden/*.diagram   # after a change to how anything is drawn
```

## The documentation

`docs/` is the documentation in Markdown. [Writing the documentation](writing.md) says how to write
it. `tests/site.rs` renders each `diagram` block in it, and checks these things:

- every link goes somewhere
- the pages name every word of the format
- [the index](README.md) lists every page

## The site

- **`site/index.html`** is the project page. It is plain HTML that shows the committed example SVGs,
  so you can open it as a file or serve it as it is. `tests/site.rs` fails if a source on the page
  differs from its example.
  The playground, the measurements and the cat in it need the site to be built and served, as below.
- **`site/docs.html`** is the guide. Each source it shows is a file in `site/pictures/`, with its SVG
  beside it. If you change a source there, build it and copy it into the page. `tests/site.rs` checks
  that the two are the same.
- **`site/llms.txt`** has the format and the commands for an AI agent, in one file of Markdown, as
  [llmstxt.org](https://llmstxt.org) describes it. It lists the pages in `docs/` about drawing.
  `tests/site.rs` renders its sources, and checks that it names every word. It also checks that the
  file links an example of each kind, and only what exists.
- **`site/editor.html`** is the editor. It draws a source as you type, with this same renderer
  compiled to WebAssembly (`web/`). It can show, copy and download the light or the dark colours
  alone.

The editor keeps the source in the address, so a copied link opens the diagram.
`editor.html#example=payment` opens that example.

The editor has to be built, and served over HTTP. `site/build.sh` puts the whole site in `_site/`,
which any static host can serve:

```sh
rustup target add wasm32-unknown-unknown   # once
site/build.sh
node web/check.mjs _site                   # the examples are drawn as committed, and library.md runs
python3 -m http.server -d _site            # then open http://localhost:8000/editor.html
```

## Before you commit

`tests/output.rs` fails if a committed example SVG is not what its source renders now. So a change to
the layout shows up as a diff in `examples/*.svg`. Look at it before you commit.

[CLAUDE.md](../CLAUDE.md) has the conventions, the map of the code and how to review a layout change,
for people and agents alike. [STYLE.md](../STYLE.md) is about the look that all kinds share.
