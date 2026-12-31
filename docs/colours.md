# Tones, themes and colours

## Tones

A tone says what a mark means. Each has one hue that reads on light and dark grounds;
boxes get a tinted fill and a stroke in it, edges the colour itself. A text in a tone, such as
an edge's label or a panel's footer, has some of the ink mixed in, so that it can be read.

| Tone | For |
|---|---|
| `plain` | the default: the ink colour |
| `muted` | context, not the point: faded, edges and their labels too, with a dashed outline on boxes |
| `accent` | the thing under discussion |
| `good` | what is kept, passes or is chosen |
| `bad` | what is removed, fails or is refused |
| `warn` | what needs care |

Use one or two per picture. With every box in a colour, none of them stands out.

## Themes

- `auto` (default): the SVG has its own light and dark colours and switches with the
  viewer's `prefers-color-scheme`. Use it for SVG files shown as images, as GitHub does.
- `inherit`: text and lines take the surrounding text colour (`currentColor`), and the
  patches where a label crosses a line are the browser's `Canvas`. Nodes are see-through. Use
  it for SVG pasted into an HTML page, and give a dark page `color-scheme: dark`, which is
  what makes `Canvas` dark.

An SVG's styles apply to that SVG alone, so several can be pasted into one page.

In `auto`, nodes, notes, a sequence's frames and the labels on edges are filled with the
theme's background, so their text reads on a page of any colour. Lines, a `compare`'s titles
and the names along a `line` stand on the page itself: where it may not match the viewer's
scheme, set `background: true`.

## Colours

`colors:` sets the picture's own colours, one on each line under it: `ink`, `bg` and the
tones `accent`, `good`, `bad` and `warn`. Those left out keep their default. `plain` and
`muted` are drawn in the ink.

```diagram
flow
title: The shop charges a payment.
colors:
  ink: #2b1d0e, dark #f3e9dc
  bg: #fffaf0, dark #1a1410
  accent: #7a3cff
  warn: #b36b00, dark #ffb84d

shop: Shop
payments [accent]: Payments
shop -> payments: charge
```

Another picture in colours of its own:

![Photos are resized and published, drawn in colours of the picture's own](../examples/colors.svg)

- A colour is `#rrggbb` or `#rgb`. After a comma, `dark` gives another for dark mode.
- `ink` and `bg` need both, since no one text or ground suits both. A tone can have one that
  reads on light and dark.
- `theme: inherit` takes its ink and background from the page and cannot tell whether that is
  dark, so there only a tone can be set, to one colour.
- Only under `colors:` are these words colours: a node can have `accent` as its id. A text
  that is itself a colour, such as `good: #123`, goes in a `label:` under such a node, since
  it is most often a line of `colors:` that lost its indent.

### In a page

A page that has the SVG pasted into it can set the colours too, in either theme, for all its
diagrams or for those inside one element. The page's win over the source's:

```css
:root { --diagrams-accent: #7a3cff; --diagrams-good: #2f8f6b; }
@media (prefers-color-scheme: dark) {
  :root { --diagrams-accent: #a98bff; }
}
```

They are `--diagrams-ink`, `--diagrams-bg`, `--diagrams-accent`, `--diagrams-good`,
`--diagrams-bad` and `--diagrams-warn`; one that is not set stays as it was. A text in a
tone is mixed from that tone and the ink, also when the page sets them. A colour set once
is for light and dark both, so set `ink` and `bg` for each. An SVG in an `<img>`, as on
GitHub, does not see the page's colours.

### In a terminal

[katt](https://github.com/johannilsson/katt) shows Markdown in a terminal, images included. It
draws the diagrams in a file in the terminal's own colours, when the terminal reports them and
katt's `--background` is left at `auto`. They take the place of any the picture sets with
`colors:`, and `theme` makes no difference. It needs a katt newer than 0.1.0, so for now install
it from GitHub:

```sh
cargo install --git https://github.com/johannilsson/katt
katt README.md
```

Other tools that turn an SVG into an image, for a terminal or a document, often know neither CSS
variables nor dark mode, as `librsvg` and `resvg` do not. They draw the light colours.
`--scheme dark` gives them the dark ones alone, whatever the `theme`, and `--scheme light` the
light. Without a scheme, `theme: inherit` takes its ink from a page that is not there, so texts
in a tone have none mixed in and are paler:

```sh
diagrams render flow.diagram --scheme dark | rsvg-convert -o flow.png
```

The ground around the boxes stays see-through. `background: true` fills it, and `bg` under
`colors:` can be the terminal's own background. `build` and `check` take no scheme: the SVG
beside a source has both.
