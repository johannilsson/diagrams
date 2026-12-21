# diagrams — notes for Claude (and humans)

TOML in, one self-contained SVG out. `README.md` is the format reference; keep it in step
with `src/source.rs`.

## Layout
`src/source.rs` the TOML of each kind, its own type taking only the keys that kind draws, and every check, with where each id is · `src/model.rs` the checked diagram the layouts read, plain data; only `source::parse` makes one · `src/render.rs` `Diagram::render`, which hands each kind to its layout · `src/error.rs` `Error`, with the line and column, and `in_file` for the CLI's `file:line:col` · `src/svg.rs` escaping, number
formatting, text width, the theme and tones · `src/geom.rs` `Rect`, placed `Text` with the
`Role` that sets its size, weight and class, and the `Picture` trait every layout implements · `src/flow.rs` the layered layout (`flow`, and each `compare` panel) ·
`src/compare.rs` · `src/line.rs` · `src/stack.rs` · `src/lib.rs` the public API · `src/main.rs` the CLI · `examples/` one source per kind, with its committed SVG. · `site/` the project page (`index.html`) and the docs (`docs.html`), sharing `style.css` and `highlight.js`, no build step; `tests/site.rs` holds their sources to the examples, renders every docs snippet and checks the docs name every key. A new key goes into `site/docs.html` too.

## Commands
- `cargo test` — everything. `cargo clippy --all-targets` — zero warnings. `cargo fmt` before
  committing; CI runs `cargo fmt --check`.
- `cargo run -- build examples/*.toml` — after any change to how something is drawn, then
  look at the diff in `examples/*.svg` (and at the pictures) before committing.

## Rules
- All text from a source goes through `svg::esc`. A test feeds markup through every kind.
- Output must stay deterministic (`diagrams check` depends on it): no hash-map iteration
  order, no floats formatted without `svg::n`.
- An input the layout cannot draw well is an error with the ids in it, not a wrong picture.
  An error about one place in the source is `Error::at` its span, never a bare message.
- Nothing public panics: what `parse` returns always draws.
- Every kind is `layout` from (0, 0), then `draw` moved by an offset: geometry is decided
  in `layout`, and `draw` only writes it.
- Each kind's geometry promises are checked on random input: `flow` in
  `random_graphs_keep_every_invariant` (no edge through a node, labels clear, groups hold
  only their own nodes, square arrowheads, no overshoot), and `random_lines_…`,
  `random_stacks_…`, `random_compares_keep_every_invariant`. A layout change keeps them
  passing; a new promise goes into them.
- A passing new test proves nothing until the code it guards has been broken and the test
  failed. Break it in place, run `cargo test`, restore.
- Never write "verified" for something that was not run.
