# Development

```sh
cargo test --workspace         # unit tests, the examples, the CLI
cargo clippy --workspace --all-targets   # keep it at zero warnings
cargo run -- build examples/*.diagram site/pictures/*.diagram   # after a change to how anything is drawn
```

`site/index.html` is the project page: plain HTML that shows the committed example SVGs, opened
as a file or served as it is. `tests/site.rs` fails if a source on it differs from its example.

`site/docs.html` is the guide. Each source it shows is a file in `site/pictures/`, with its SVG beside
it. After a change to one, build it and copy it into the page; `tests/site.rs` holds the two together.

`docs/` is the documentation in Markdown. `tests/site.rs` renders each `diagram` block in it, and
checks that every link goes somewhere, that it names every word, and that
[its index](README.md) lists every page. `site/llms.txt` lists those about drawing.

`site/llms.txt` is the format and the commands for an AI agent, in one file of Markdown as
[llmstxt.org](https://llmstxt.org) describes it. `tests/site.rs` renders its sources and checks
that it names every word, and links an example of each kind and only what exists.

`site/editor.html` is the editor: it draws a source as it is typed, with this same renderer
compiled to WebAssembly (`web/`), and keeps the source in the address, so a copied link opens
the diagram; `editor.html#example=payment` opens that example. It can show, copy and download
the light or the dark colours alone. It has to be built and served over HTTP. `site/build.sh` puts the whole site in
`_site/`, which any static host can serve:

```sh
rustup target add wasm32-unknown-unknown   # once
site/build.sh
node web/check.mjs _site                   # the examples are drawn as committed, and library.md runs
python3 -m http.server -d _site            # then open http://localhost:8000/editor.html
```

`tests/output.rs` fails if a committed example SVG is not what its source renders now, so a
layout change shows up as a diff in `examples/*.svg`. Look at it before committing.

[CLAUDE.md](../CLAUDE.md) has the conventions, the map of the code and how to review a layout
change, for people and agents alike. [STYLE.md](../STYLE.md) is the look all kinds share.
