# diagrams — notes for Claude (and humans)

TOML in, one self-contained SVG out. `README.md` is the format reference; keep it in step
with `src/source.rs`.

## Layout
`src/source.rs` the TOML of each kind, its own type taking only the keys that kind draws, and every check, with where each id is · `src/model.rs` the checked diagram the layouts read; only `source::parse` makes one · `src/error.rs` `Error`, with the line and column · `src/svg.rs` escaping, number
formatting, text width, the theme and tones · `src/flow.rs` the layered layout (`flow`, and
each `compare` panel) · `src/line.rs` · `src/stack.rs` · `src/lib.rs` `render` and
`compare` · `src/main.rs` the CLI · `examples/` one source per kind, with its committed SVG. · `site/` the project page (`index.html`) and the docs (`docs.html`), sharing `style.css` and `highlight.js`, no build step; `tests/site.rs` holds their sources to the examples, renders every docs snippet and checks the docs name every key. A new key goes into `site/docs.html` too.

## Commands
- `cargo test` — everything. `cargo clippy --all-targets` — zero warnings.
- `cargo run -- build examples/*.toml` — after any change to how something is drawn, then
  look at the diff in `examples/*.svg` (and at the pictures) before committing.

## Rules
- All text from a source goes through `svg::esc`. A test feeds markup through every kind.
- Output must stay deterministic (`diagrams check` depends on it): no hash-map iteration
  order, no floats formatted without `svg::n`.
- An input the layout cannot draw well is an error with the ids in it, not a wrong picture.
  An error about one place in the source is `Error::at` its span, never a bare message.
- Nothing public panics: what `parse` returns always draws.
- `flow`'s geometry promises (no edge through a node, labels clear, groups hold only their
  own nodes, square arrowheads, no overshoot) are checked on random graphs in
  `random_graphs_keep_every_invariant`. A layout change keeps that test passing; a new
  promise goes into it.
- A passing new test proves nothing until the code it guards has been broken and the test
  failed. Break it in place, run `cargo test`, restore.
- Never write "verified" for something that was not run.
