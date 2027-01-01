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

The exit status is 0 if all went well, 1 if a diagram is wrong or out of date, and 2 if the command
itself is wrong.

An error in a source looks like a compiler's, so an editor can jump to it:

```text
docs/flow.diagram:7:6: edge "a" -> "zz": no node has the id "zz"
  |
7 | a -> zz: GET
  |      ^^
```

Commit each SVG next to its source, and run `diagrams check` in CI. For a picture in a terminal
or as a PNG, see [In a terminal](colours.md#in-a-terminal).

## In your program

[Use it in your program](library.md): as a Rust library, as WebAssembly in JavaScript, or by
running the command.

## With an AI agent

Point the agent to [llms.txt](https://markupartist.com/diagrams/llms.txt). It says how to write,
render and correct a diagram, in one file.
