# Tones, themes and colours

## Tones

A tone says what a node, an edge or another part of the picture means. By default, `accent`,
`good`, `bad` and `warn` each have one colour, which reads on a light and on a dark background.
`plain` and `muted` are drawn in the ink, the colour of text and lines.

A box in a tone has an outline in the tone's colour, and a fill with a tint of it. An edge in a tone
has the colour itself. A text in a tone, such as an edge's label or a panel's footer, has some of the
ink mixed in, so that it can be read.

| Tone | For |
|---|---|
| `plain` | the default: the ink colour |
| `muted` | context, not the point: faded, edges and their labels too, with a dashed outline on boxes |
| `accent` | the thing under discussion |
| `good` | what is kept, passes or is chosen |
| `bad` | what is removed, fails or is refused |
| `warn` | what needs care |

Use one or two tones in a picture. If every box has a colour, none of them stands out.

## Themes

- `auto` (default): the SVG has its own light and dark colours, and follows the viewer's
  `prefers-color-scheme`. Use it for an SVG shown as an image, as on GitHub.
- `inherit`: text and lines take the colour of the text around the SVG (`currentColor`), and the
  boxes are see-through. Use it for an SVG pasted into an HTML page.

With `inherit`, the patch behind a label on a line is in the browser's `Canvas` colour. Give a dark
page `color-scheme: dark`, because that is what makes `Canvas` dark.

An SVG's styles apply to that SVG alone, so several can be pasted into one page.

With `auto`, some texts have the theme's background behind them, and can be read on a page of any
colour: those in nodes, notes and a sequence's frames, and the labels on edges. Lines, the titles of
a `compare` and the names along a `line` stand on the page itself. If the page may not match the
viewer's setting, set `background: true`.

## Colours

`colors:` sets the picture's own colours, one on each line under it: `ink`, `bg` and the tones
`accent`, `good`, `bad` and `warn`. The ink is the colour of text and lines, and `bg` is the
background. A colour that is left out keeps its default. `plain` and `muted` are drawn in the ink.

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

This picture has colours of its own too:

![Photos are resized and published, drawn in colours of the picture's own](../examples/colors.svg)

- A colour is `#rrggbb` or `#rgb`. After a comma, `dark` gives another colour for dark mode.
- `ink` and `bg` need two colours, one for light and one for dark, because no single text colour or
  background suits both. A tone can have just one, if it reads on light and on dark.
- With `theme: inherit`, the ink and the background are the page's, and the source cannot set
  them. It can set a tone, but only to one colour, because the SVG cannot tell whether the page is dark.
- These words are colours only under `colors:`, so a node can have `accent` as its id. But
  `good: #123` outside `colors:` is an error, because it is most often a line of `colors:` that lost
  its indentation. If a node with such an id has a colour as its label, put the label in a `label:`
  under the node.

### In a page

If an SVG is pasted into a page, the page can set the SVG's colours too. It can do so with either
theme, for all its diagrams or for those inside one element. The page's colours win over the
source's:

```css
:root { --diagrams-accent: #7a3cff; --diagrams-good: #2f8f6b; }
@media (prefers-color-scheme: dark) {
  :root { --diagrams-accent: #a98bff; }
}
```

The variables are `--diagrams-ink`, `--diagrams-bg`, `--diagrams-accent`, `--diagrams-good`,
`--diagrams-bad` and `--diagrams-warn`. A colour that the page does not set stays as it was. A text in
a tone is mixed from that tone and the ink, also when the page sets them.

A colour that is set once is for both light and dark, so set `ink` and `bg` for each. An SVG in an
`<img>`, as on GitHub, does not see the page's colours.

### In a terminal

[katt](https://github.com/johannilsson/katt) shows Markdown in a terminal, with its images. It draws
the diagrams in a file in the terminal's own colours, if the terminal reports them and katt's
`--background` is left at `auto`. The terminal's colours replace any that the picture sets with
`colors:`, and `theme` makes no difference. You need a katt newer than 0.1.0:

```sh
cargo install katt
katt README.md
```

Other tools turn an SVG into an image, for a terminal or a document. Many of them, such as `librsvg`
and `resvg`, know neither CSS variables nor dark mode, and draw the light colours. `--scheme dark`
makes an SVG with the dark colours alone, whatever the `theme`. `--scheme light` makes one with the
light colours alone.

With `theme: inherit`, use `--scheme` for these tools. The ink otherwise comes from the page around
the SVG, and here there is none. Texts in a tone then have no ink mixed in, and are paler.

```sh
diagrams render flow.diagram --scheme dark | rsvg-convert -o flow.png
```

The background around the boxes stays see-through. `background: true` fills it, and `bg` under
`colors:` can be the terminal's own background. `build` and `check` take no `--scheme`, because the
SVG beside a source has both light and dark colours.
