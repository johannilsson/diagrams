# Use it in your program

A program can draw a diagram itself, because the command is a thin layer over a library. The program
can be a docs generator that turns a code block into a picture, a server or an editor.

The library takes text and gives text. It reads and writes nothing else, starts no browser, and needs
no setup.

## Rust

```sh
cargo add diagrams
```

`render` takes a source and gives the SVG, or what is wrong with it:

```rust
/// The picture for a source, or its error, as HTML.
fn picture(source: &str) -> String {
    match diagrams::render(source) {
        Ok(svg) => svg,
        Err(e) => {
            let text = e.to_string().replace('&', "&amp;").replace('<', "&lt;");
            format!("<pre>{text}</pre>")
        }
    }
}

let html = picture("flow\ntitle: A calls B.\n\na: A\nb: B\na -> b\n");
assert!(html.starts_with("<svg"));
```

`parse` only checks the source. The `Diagram` it gives always draws, as often as you like:

```rust
use diagrams::{Scheme, parse};
use std::path::Path;

let source = "flow\ntitle: A calls B.\n\na: A\nb: B\na -> b\n";
let diagram = parse(source)?;
assert_eq!(diagram.title(), "A calls B.");
let svg = diagram.render();                    // follows the reader's light or dark setting
let dark = diagram.render_in(Scheme::Dark);    // its dark colours alone

// An error says where it is, to mark the place in an editor or to print it as a compiler does.
let e = parse("flow\ntitle: A calls B.\na: A\na -> b\n").unwrap_err();
let at = e.location().expect("this one is about one place");
assert_eq!((at.line, at.column), (4, 6));
assert_eq!(e.in_file(Path::new("a.diagram")).to_string().lines().next(), Some("a.diagram:4:6: edge \"a\" -> \"b\": no node has the id \"b\""));
# Ok::<(), diagrams::Error>(())
```

The [API reference](https://docs.rs/diagrams) has the rest.

## JavaScript

The same renderer runs as WebAssembly, in Node 18 or later and in a browser. It is two
files, which belong together:

```sh
curl -fO https://markupartist.com/diagrams/renderer.mjs
curl -fO https://markupartist.com/diagrams/diagrams.wasm
```

```js
import { readFile } from "node:fs/promises";
import { load } from "./renderer.mjs";

const render = await load(await readFile("diagrams.wasm"));
const { svg, error } = render("flow\ntitle: A calls B.\n\na: A\nb: B\na -> b\n");
console.log(error ?? svg);
```

- In a browser, get the bytes with `await (await fetch("diagrams.wasm")).arrayBuffer()`.
- Call `load` once. It gives `render`, an ordinary function that returns its result directly.
- A wrong source gives `error` and `line`. Lines count from 1. `line` is `null` if the error is not
  about one place.
- `render(source, "dark")` gives the dark colours alone, and `"light"` the light.
- Keep the two files with your own. Those on the site change with each version.

## Any other language

Run the command. The SVG is on stdout, and an error on stderr with exit status 1. On Linux and
macOS the source can come from a pipe:

```sh
my-program | diagrams render /dev/stdin > flow.svg
```

## Show the picture

- **In a page:** all text in the SVG is escaped, so you can put the SVG in the HTML as it is. Several
  can be on one page. With `theme: inherit` or the page's own CSS variables, an SVG takes
  [the page's colours](colours.md#in-a-page).
- **An error is plain text** that quotes the source, so escape it before you put it in HTML.
- **Pin the version.** The same source and version give the same bytes, so a picture can be cached
  by its source. Another version can draw it differently.
