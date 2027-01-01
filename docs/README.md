# Documentation

New here? Read [The format](format.md), then the page of the kind you are drawing. The website has
a shorter guide [with pictures](https://markupartist.com/diagrams/docs.html), and
[an editor](https://markupartist.com/diagrams/editor.html) to try them in.

An AI agent that is to draw a diagram needs one file,
[llms.txt](https://markupartist.com/diagrams/llms.txt). It links to these pages for the details.

## Write a diagram

- [Install and use](usage.md): the commands, exit status and errors
- [Use it in your program](library.md): from Rust, JavaScript or any other language
- [The format](format.md): every line a source can have, ids, and what is an error
- [Tones, themes and colours](colours.md): what a tone means, light and dark, colours of your own

## The kinds

- [`flow`](flow.md): boxes and arrows in layers, with shapes, groups and class diagram arrows
- [`compare`](compare.md): two or more flows side by side
- [`sequence`](sequence.md): who says what to whom, in order
- [`line`](line.md): stops on one track
- [`stack`](stack.md): layers from top to bottom

## Background

- [Why it exists](why.md): what is being tried, and what it gives up
- [How it works, and its limits](limits.md): what the pictures do not promise

## Work on the project

- [Development](development.md): build, test, and run the site
- [Writing the documentation](writing.md): the rules and the words for these pages and the site
- [Flow layout decisions](flow-layout.md): why `flow` arranges a picture as it does
- [Sequence layout decisions](sequence-layout.md): the same for `sequence`, and what we tried
- [The look of a diagram](../STYLE.md): the tokens every kind shares
