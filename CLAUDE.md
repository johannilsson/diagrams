# diagrams — notes for Claude (and humans)

Text in, one self-contained SVG out. `README.md` is a short front page; the documentation is in
`docs/`, and [its index](docs/README.md) says what each page is for. `docs/format.md` and the page
of each kind are the format reference; keep them in step with `src/read_text.rs`. Before you write
or change any of this text, a text on the site or an error message, read
[Writing the documentation](docs/writing.md).

## Principle
**A diagram should look like someone spent twenty minutes arranging it, even when they spent
thirty seconds writing it.** When a choice is not clear, this decides it:
- The layout does the arranging. When a picture looks careless, fix the layout for every
  source like it: do not add a key for the writer to set, or reorder an example to hide it.
- The plain source gets the good picture. A new word is for something the writer means, and
  a source without it must look just as arranged.
- Passing tests show that nothing is wrong, not that it looks arranged. Look at the picture
  and ask what a person would still move: a box out of line, uneven gaps, a needless bend or
  crossing. When that can be put as a rule, it becomes a promise the random tests check.

## Layout
`src/source.rs` `parse`, from a source to a checked diagram · `src/read_text.rs` the format: lines, what belongs to what, and what each line is · `src/edge.rs` an edge's ids, the arrow between them and the texts at its ends · `src/check.rs` the parts the reader gives, with where each id is, and every check that is not about how it is written · `src/model.rs` the checked diagram the layouts read, plain data; only `source::parse` makes one · `src/render.rs` `Diagram::render`, which hands each kind to its layout · `src/error.rs` `Error`, with the line and column, and `in_file` for the CLI's `file:line:col` · `src/shaft.rs` an edge's line as drawn: where it stops inside its arrowheads, and its dashes · `src/style.rs` the look every kind shares, as named values, which `STYLE.md` lists and says how to use · `src/svg.rs` escaping, number
formatting, text width, the style sheet, the theme and tones · `src/geom.rs` `Rect`, placed `Text` with the
`Role` that sets its size, weight and class, and the `Picture` trait every layout implements · `src/flow.rs` the layered layout (`flow`, and each `compare` panel), `src/flow/balance.rs`, the end of its placement, which moves boxes and lines until as much as can be is straight, even and over the middle (`layout` draws the closed-up placement, or another order, instead where that has fewer crossings), and `src/flow/tighten.rs`, its last step, which moves each group's rows back along the arrows by themselves, and is kept only where all stays in line across the groups or the picture gets much shorter (`Parts::or_tighter`) ·
`src/compare.rs` · `src/line.rs` · `src/stack.rs` · `src/sequence.rs` · `src/node.rs` a node's box, sized and drawn, and `src/sheet.rs` a note's sheet, for `flow` and `sequence` · `src/lib.rs` the public API · `src/main.rs` the CLI · `examples/` the sources, each with its committed SVG · `docs/` one page per kind and per subject, for people and agents: each fact stands on one page and the others link to it, a whole source is in a `diagram` block, and the programs in `docs/library.md` are run (the Rust as a doctest, the JavaScript by `web/check.mjs`); a new page goes into the index and, if it helps to draw a diagram, `site/llms.txt` · `site/` the project page (`index.html`) and the docs (`docs.html`), sharing `style.css` and `highlight.js`, no build step; `site/pictures/` has the sources the docs show, each with its committed SVG; `tests/site.rs` holds their sources to those files, has a picture beside each source in the docs, holds the docs' pictures of arrows and the project page's pen marks and cats to what is drawn, and checks the docs name every word. `home.css` + `home.mjs` are the project page's own look and its playground. `measure.mjs` reads from a drawn SVG what it lines up, and draws those lines, the gaps and the cat over the pictures of that page; the SVGs never have them. `site/fonts/` has the site's typeface, B612, and its licence. `editor.html` + `editor.mjs` is the live editor, which runs `web/` (the unpublished crate that exports `render` as WebAssembly) through `renderer.mjs`, as the playground does; `links.mjs` packs a source into the editor's address; `site/icon.svg` is the mark, also beside the name on every page; `site/preview/` is what `preview.png`, a shared link's picture, is taken from. `site/llms.txt` tells an AI agent how to write, render and correct a diagram, on its own: keep it in step with the format, the commands and `renderer.mjs`. `site/build.sh` puts the whole site in `_site/`. `tune/` is the unpublished tool that tries out values of the tokens: each variant is a copy of the project with its own `src/style.rs`, built in a folder of its own, and `tune/pictures.cjs` is the browser's part. `pace/` is the unpublished tool that times the sources beside another revision: it builds `pace/examples/runner.rs` with each, and has the two take turns. `tests/contrast/` is how contrast is worked out, for the tests and for `tune`. A new example goes into the editor's list; `site/llms.txt` links only one or two of each kind. A new word goes into `src/read_text.rs`, `Scope::reserves`, `highlight.js`, `docs/format.md` or its kind's page, `site/docs.html` and `site/llms.txt` too.

## Commands
- `cargo test --workspace` — everything. `cargo clippy --workspace --all-targets` — zero
  warnings. `cargo fmt --all` before committing; CI runs it with `--check`.
- `site/build.sh && node web/check.mjs _site` — after a change to `web/` or the editor; then
  `python3 -m http.server -d _site` and try it in a browser: no test drives the page.
- `cargo run -- build examples/*.diagram site/pictures/*.diagram golden/*.diagram` — after any change to how
  something is drawn, then look at the diff in the SVGs (and at the pictures) before committing. `golden/` has
  the pictures that say what a good `flow` is, in both routings. Its `README.md` says which are not good yet.

- `cargo run -p tune -- track-left=6,8 label=14` — the examples with other values of the
  tokens beside what they are now, with no change to the code: a picture and a report in
  `target/tune/`. Without arguments it lists the tokens.
- `cargo run -p pace` — how long the golden pictures, the examples and a few larger flows take
  to draw, beside `origin/main` (fetch it first), and which pictures changed. `-- <revision>`
  compares with another.

## Reviewing layout changes

For earlier trade-offs, see [Flow layout decisions](docs/flow-layout.md).
When a trial changes a rule or rules out a likely alternative, record it there
under the principle it serves: the rule, why we kept or dropped it, and the test
that holds it. The example and its measurements go in the pull request.

1. Pick an example and state what should improve and what should stay fixed.
   Keep the starting SVG for comparison. For a PR, use `main` as the baseline.
2. Change one thing at a time. Read the relevant functions and run focused tests
   with `cargo test --lib <filter>` while iterating.
3. Run `cargo run -- check examples/*.diagram golden/*.diagram` before rebuilding to list stale
   SVGs. Compare the same sources and settings across revisions. For flow
   changes, try both curved and orthogonal routing on the affected cases.
4. Inspect changed drawings side by side at the same scale. Check the reading
   order, bends, crossings, label clearance and dimensions. Reuse comparison
   scripts where available. Keep full logs in files and report only differences,
   failures and the reasons for accepting or rejecting a trade-off.
5. Run `cargo run -p pace` and put its table in the pull request, also for an idea that was
   dropped for its time. Times from two machines, or from two runs, do not compare.
6. Add a regression test for the behaviour. Rebuild affected examples and run
   the full checks in [Commands](#commands) on the final revision before review.

## Rules
- A colour, an opacity, a text's size, a line's width, a dash or a corner's radius is a token
  in `src/style.rs`. Read `STYLE.md` before changing the look or adding a kind.
- All text from a source goes through `svg::esc`. A test feeds markup through every kind.
- A picture must also read where CSS variables and dark mode are not known (`librsvg`,
  `resvg`, and so a terminal): a style names its colour before `@supports` names the variable.
- Output must stay deterministic (`diagrams check` depends on it): no hash-map iteration
  order, no floats formatted without `svg::n` (or `svg::repeated`, for a dash gap and a `style::Part`).
- An input the layout cannot draw well is an error with the ids in it, not a wrong picture.
  An error about one place in the source is `Error::at` its span, never a bare message.
- A word of the format in the wrong place is an error, not a node with that id.
- Nothing public panics: what `parse` returns always draws.
- Every kind is `layout` from (0, 0), then `draw` moved by an offset: geometry is decided
  in `layout`, and `draw` only writes it.
- Each kind's geometry promises are checked on random input: `flow` in
  `random_graphs_keep_every_invariant` (no edge through a node, or, with up to two groups, through one that holds neither of its ends, a group in another inside its box, labels clear, no marker on another, each end's text by its own node, groups hold
  only their own nodes, square arrowheads, no overshoot, orthogonal ends evenly about the middle of their side, no box off the middle of its branches with nothing in the way), and `random_choices_…` (no straight arrow bends for a direct answer but on the ways around it), `random_lines_…`,
  `random_stacks_…`, `random_sequences_…`, `random_compares_keep_every_invariant`. A layout
  change keeps them passing; a new promise goes into them.
- A passing new test proves nothing until the code it guards has been broken and the test
  failed. Break it in place, run `cargo test`, restore.
- Never write "verified" for something that was not run.

## Rust style
`[lints]` in `Cargo.toml` checks the mechanical rules. These are the ones it cannot check:
- Types hold only what can be true. When some fields apply to only some kinds, use an enum
  with a variant per kind, not fields that other kinds leave empty or fill with a default.
- A flag with two meanings is a two-variant enum (`End::Leaving`), not a `bool` argument.
  A state is an enum, not `0`/`1`/`2`.
- Name what a struct field or type alias holds: use a small struct, not a positional tuple
  such as `(f64, f64, String)` or `((usize, bool), usize)`. A plain point `(x, y)` or
  size `(w, h)` is fine.
- Write each measurement or rule once. Arithmetic that appears twice, such as a box's
  padding or how text is sized, becomes a function both places call, tests included. Text
  takes its size, weight and class from one place, so what is measured is what is drawn.
- Unwrap something `parse` or the layout guarantees with `expect("why it holds")`. Never
  use `unwrap_or_default()` or another fallback, which would draw a wrong picture in silence.
- No pointer arithmetic to find offsets: keep track of them while splitting.
- A closure passed to `map` computes a value and does not change outer variables; use a loop
  or a fold for that.
- Identical impls that differ only in their type come from a `macro_rules!` or default
  methods, not copies.
- To silence a lint on one item, use `#[expect(clippy::…, reason = "…")]`, not `#[allow]`.
  A lint allowed for the whole crate goes in `[lints]`, with a comment saying why.
