# Install and use

## Commands

```sh
cargo install diagrams                  # or, from a checkout: cargo install --path .
diagrams render flow.diagram            # the SVG on stdout
diagrams render flow.diagram -o out.svg
diagrams render flow.diagram --scheme dark   # its dark colours alone, for a dark terminal
diagrams build docs/*.diagram           # each as docs/<name>.svg beside its source
diagrams check docs/*.diagram           # exit 1 if an SVG is missing or out of date (for CI)
```

Exit status: 0 done, 1 a diagram is wrong or out of date, 2 a usage error. A wrong
source is reported as compilers report code, so an editor can jump to it:

```text
docs/flow.diagram:7:6: edge "a" -> "zz": no node has the id "zz"
  |
7 | a -> zz: GET
  |      ^^
```

Commit each SVG next to its source, and run `diagrams check` in CI. For a picture in a terminal
or as a PNG, see [In a terminal](colours.md#in-a-terminal).

## As a library

`diagrams::render(&source)` gives the SVG, or a `diagrams::Error` with the
message and, where the error is about one place, its `location()`; `e.in_file(path)`
displays it as `file:line:column: message`, the way the CLI prints it. `diagrams::parse`
gives a checked `Diagram` to `render()` later, or to `render_in(Scheme::Dark)` for one
scheme's colours alone; it is the only way to make one.

## With an AI agent

An AI agent can be pointed to [llms.txt](https://markupartist.com/diagrams/llms.txt): how to
write, render and correct a diagram, in one file.
