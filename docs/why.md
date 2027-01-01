# Why it exists

I used to draw my diagrams by hand. Then I moved to Mermaid, and later to PlantUML, because I
liked how PlantUML spreads things out, and its more compact style. Today I use both, and sometimes
have an agent write the SVG directly. This explores what could come next: pictures that follow
the reader's light or dark theme, and many other small things that make drawing a diagram
easy, fast and fun.

Mermaid, PlantUML and Graphviz still do far more than this does. The experiment asks a
narrower question: how good can the picture and its source be, if the tool draws only a few kinds of
diagram and takes almost no styling?

One principle decides the rest:

> A diagram should look like someone spent twenty minutes arranging it, even when they spent
> thirty seconds writing it.

What it tries out:

- **A layout per kind.** A comparison, a timeline and a sequence are different pictures, so each
  is laid out for what it shows, with promises that a test checks on random input.
- **Meaning instead of styling.** You write that something is `good`, `bad` or `muted`, not which
  colour it has. The diagrams then look alike, in light and dark. What `good` looks like can be set
  [once for the picture](colours.md#colours), never for one box.
- **A source worth reading.** It is short plain text without quotes or closing brackets, so a
  change to a diagram can be reviewed like a change to code.
- **Mistakes that show.** A misspelt name is an error with its line and column, not an extra box
  in the picture. That helps a person, and it helps an AI that writes the source and has to
  correct itself.
- **A file that lasts.** The result is one SVG that needs no script, font or service to be shown,
  and the same source gives the same bytes, so CI can tell when a picture is out of date.

What it gives up: the other tools' many kinds of diagram, their fine control, and GitHub drawing
the source for you, as it does with Mermaid. For something settled, or a kind of diagram that
is not here, use [Mermaid](https://mermaid.js.org) or [PlantUML](https://plantuml.com).
