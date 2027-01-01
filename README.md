# diagrams

**Beautiful diagrams from plain text.** Write a few lines of text, and get one self-contained
SVG that looks right in a README, in documentation and in a proposal, in light and in dark.

![A web request, through a cache](examples/web.svg)

```
flow
title: A web request, through a cache.

client [round]: Client
api [accent]: API
cache [good]: Cache
  note: 30 s TTL
db [cylinder]: Database

client -> api
api -> cache [good]: hit
api -> db [warn]: miss
```

[Try it in the editor](https://markupartist.com/diagrams/editor.html), or `cargo install diagrams`.

It is one small, fast program written in Rust. No browser, no JavaScript, and nothing to load
where the picture is shown: commit the SVG next to its source, and GitHub, a docs site or a page
shows it as an image.

> **Experimental.** The format and the pictures can still change between versions, so pin the
> version you install. [Why it exists](docs/why.md) says what is being tried.

## Five kinds

Each has a layout of its own, rather than one general engine for all:

| Kind | Draws |
|---|---|
| [`flow`](docs/flow.md) | boxes and labelled arrows, in layers along the arrows, with groups as boundaries |
| [`compare`](docs/compare.md) | two or more flows side by side, each under a title, a line under each |
| [`sequence`](docs/sequence.md) | participants side by side, and the messages between them in order, with loops and alternatives |
| [`line`](docs/line.md) | stops on one track in order, notes under them, arcs between them |
| [`stack`](docs/stack.md) | layers from top to bottom |

A `flow` can be a component diagram, a flowchart or a class diagram:

![An online shop's components](examples/components.svg)

A `compare` shows before and after:

![Before and after: who calls the payment SDK](examples/before-after.svg)

A `sequence` shows who says what to whom:

![A payment: the shop polls until it is settled or declined](examples/payment.svg)

Each kind's page has more, and all the sources are in [examples](examples).

## Use

```sh
cargo install diagrams
diagrams render flow.diagram -o flow.svg   # or without -o, the SVG on stdout
diagrams build docs/*.diagram              # each as docs/<name>.svg beside its source
diagrams check docs/*.diagram              # exit 1 if an SVG is missing or out of date (for CI)
```

A mistake in a source is an error with its line and column. [Install and use](docs/usage.md) has
the rest. [Use it in your program](docs/library.md) says how to draw from Rust, JavaScript or any
other language.

## Documentation

- [The format](docs/format.md): every line a source can have
- [Tones, themes and colours](docs/colours.md): meaning, light and dark, colours of your own
- [How it works, and its limits](docs/limits.md)
- [Development](docs/development.md): build, test and change it
- [All pages](docs/README.md), or [the guide on the website](https://markupartist.com/diagrams/docs.html)

**For AI agents:** [llms.txt](https://markupartist.com/diagrams/llms.txt) is all an agent
needs to write, render and correct a diagram, in one file.

## Why it exists

Mermaid, PlantUML and Graphviz do far more than this does. The experiment asks a narrower
question: how good can the picture and its source be, if the tool draws only a few kinds of
diagram and takes almost no styling? One principle decides the rest:

> A diagram should look like someone spent twenty minutes arranging it, even when they spent
> thirty seconds writing it.

[Why it exists](docs/why.md) says what it tries out, and what it gives up.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT),
at your option.
