# Writing the documentation

How to write the text in `docs/`, on the website, in `llms.txt` and in the messages of the program,
for people and agents alike. Code comments and commit messages are not covered here.

## The principle

**A reader understands a sentence the first time they read it.** When two rules here pull apart,
or a rule makes a sentence worse, this decides it.

Many readers have English as a second language, and some are programs that take each word
literally. Plain text helps both, and costs the others nothing.

## Sentences

- **Say one thing in a sentence.** Look again at an instruction over 20 words, or a description
  over 25. Often it is two sentences, or a list. The numbers are a hint, not a limit.
- **Do not cut too far.** A short sentence with words left out is harder than a longer whole one.
  Keep "that", "the" and the verb where they help.
- **In an instruction, put the condition first**: "If the build fails, read the error."
- **Write an instruction as a command**: "Write the base class first", not "the base class should be
  written first".
- **Say who does it.** Use the active voice, unless who does it does not matter.
- **Make "it", "one", "that" and "so" point at one thing.** If a reader could pick another, repeat
  the noun.
- **Say what happens before what does not.** An exception comes after its rule. If it is
  longer than a few words, it gets a sentence of its own.
- **Keep a reason with what it explains.** Do not split a sentence at "because" or "so" if the
  link between the halves is the point.

## Paragraphs and lists

- A paragraph has one subject, and its first sentence says which.
- Say what the reader can do or see before how it works inside.
- In a list of rules, each item has one rule, with its exceptions. Use a list for rules or facts
  that stand alone. An explanation that builds up step by step stays a paragraph.
- Use a table to compare the same facts about several things.
- After a rule that is hard to picture, show a source, a picture or an example.

## Words

Use one word for one thing, and the same word each time. Another word makes the reader look for
a difference.

The last column has words not to use for that meaning. They are fine in their ordinary sense: a
source is in a file, and a picture can be shown as an image.

| Word | Means | Not, for this |
|---|---|---|
| source | the text a writer writes | input, code, file |
| picture | what is drawn from it, an SVG | output, image, drawing |
| diagram | the two together, or what they show | |
| kind | `flow`, `compare`, `sequence`, `line` or `stack` | type |
| node | a thing in the source, with an id | element, item |
| box | a node as it is drawn | |
| edge | what joins two nodes, written or drawn | connection, link |
| arrow | what is written between two ids, such as `->` | |
| arrowhead | the point at the end of an edge | |
| marker | what an edge ends in: an arrowhead, a triangle or a diamond | |
| label | the text that names a node, a group or an edge | caption |
| heading | the label of a container in a `stack`, as it is drawn | |
| title | the label of a panel, or of a group in a `flow` or a `compare`, as it is drawn; in code, `title:` is the line that says what the picture shows | |
| end text | the text in quotes at one end of an edge | end label |
| tone | what a node, an edge or another part of the picture means, such as `good` | colour, style |
| style | whether an edge is solid or dashed | |
| layer | in a `flow`, the nodes at one step along the edges; in a `stack`, a node | in a `flow`: level, rank |
| bend | where an edge turns | kink |
| container | a `row` or a `group` in a `stack` | |
| ink | the colour of text and lines, `ink` under `colors:` | |
| background | what is behind the text and the boxes, `bg` under `colors:` | ground, except in `STYLE.md`, whose tokens have that name |
| edge that leads back | an edge to a node in an earlier layer | return, back edge |
| answer | an edge that leaves a `diamond` | |
| direct edge, detour | where an edge and a longer route join the same two nodes, the edge and the longer route | |

- A kind can have a word of its own, such as "participant" in a `sequence` or "stop" in a `line`.
  Its page says what it is: "The nodes are the participants".
- Define a word where a page first uses it, if a reader of that page may not know it. Readers do
  not see this table.
- Where a text says what a person sees, before it explains anything, "arrow" can be an edge:
  "boxes and arrows". "Along the arrows" is a fixed phrase for the direction a `flow` runs in.
- A "line" can be of the source or of the picture. Say which, where it is not clear.
- "SVG" is for where the file matters, as in "Download SVG" or "one SVG that needs no script".
- Use the everyday word: "use", not "utilise"; "before", not "prior to".
- Spell as in British English: "colour", "centre". The format's own words are in code, as
  they are: `colors`.

## What goes where

| Text | What it is for | How strictly |
|---|---|---|
| `docs/format.md`, `docs/usage.md`, `docs/library.md`, `docs/colours.md`, the page of each kind | all the facts | all of this page; `docs/writing.md` and `docs/README.md` too |
| `site/docs.html` | the short guide, with pictures | all of it |
| `site/llms.txt` | all an agent needs, in one file | all of it |
| `site/editor.html`, the commands' help, error messages | text that someone acts on at once | all of it; see [Text that is not a paragraph](#text-that-is-not-a-paragraph) |
| `docs/flow-layout.md`, `docs/limits.md`, `docs/development.md`, `STYLE.md` | reasons, and work on the project | words and clear sentences; an argument can run longer |
| `README.md`, `docs/why.md`, `site/index.html` | to make someone want to try it | the words only; keep the voice |
| `CHANGELOG.md` | what is new, and what a reader has to change | the words; say what to do about a change that breaks a source |

- In `docs/`, a fact stands on one page, and the others link to it.
- `site/docs.html` and `site/llms.txt` repeat facts from `docs/`, as each is read by itself. When
  a fact changes, change all three. They use the same words, but need not have the same sentences.
- When you reword a fact, keep what it says: its limits, its numbers and its exceptions. If you
  are not sure what the old text means, read the code or run the program.

## Text that is not a paragraph

One page can have several of these, so go by what the text does, not by its file.

| Text | How to write it |
|---|---|
| A slogan, or a heading on the project page | Fragments and wordplay are fine. What it claims must be true of the program as it is now. |
| An explanation on the project page | One idea. Say what the reader gets before how it works. |
| A button | A verb and what it acts on, as in "Copy source". The same action has the same words on every page. |
| A name for a part of a page, or a choice | The thing's name, from the table above, such as "Picture". |
| A message when something is wrong | What is wrong, and where. Then what to do, unless that is plain from the first part. |
| A message when something is done | What is now true, as in "Source copied". |
| A diagram's `title:` | What the picture shows, for someone who cannot see it. The format calls for one sentence; if it gets long, leave out detail. The SVG has it for screen readers, and the website uses it as the picture's alt text. |
| A label for a screen reader | What the thing is or does, not how it looks. Where there is visible text, the label has the same words. |

## Before and after

One sentence with a rule, its conditions and an example in it becomes three:

> **Before:** Edges that show the same marker at the same end, on one side of a node, share it
> when their tone and style are the same too: a base class has one triangle for all that extend it.
>
> **After:** Edges share a marker when they all leave one side of a node, or all arrive at it. The
> marker, the tone and the style must be the same too. A base class then has one triangle for all the classes that extend it.

A sentence that was cut too far gets its words back:

> **Before:** How many there are at an end goes in single quotes between the arrow and that id,
> and is drawn beside its box.
>
> **After:** An edge can have a text at each end. Write it in quotes, between the node's id and
> the arrow. It is drawn beside that node's box. In a class diagram, it says how many of the node
> there are.

A "one" that could be several things gets its noun:

> **Before:** An edge that leads back counts for less, so it bends rather than the way there.
>
> **After:** An edge that leads back counts for less than one that leads forward. If one of the two
> has to bend, it is the edge that leads back.

A message gets a next step:

> **Before:** The renderer did not load. diagrams.wasm: 404
>
> **After:** The renderer did not load (diagrams.wasm: 404). Reload the page to try again.

## Check it

1. Read the text once, at normal speed. Rewrite each sentence you had to read twice.
2. Look for two words used for one thing, and for a word from the last column of the table that is
   used with that meaning.
3. Compare with the old text, one rule at a time. Look for the words that limit a rule: "only",
   "each", "such", "same", "unless", "at least", "by default". Each of them, or its meaning, must
   still be there. No fact, limit or exception is lost, and none is new.
4. If you changed a word for a simpler one, check that it means the same. A precise word can stay:
   a "hue" is not a "colour".
5. Run what can be run, because the old text can be wrong too. If a text says that something is an
   error, is allowed or is the default, try it with a small source. Try the case just outside the
   rule as well: `row` alone draws, and `row clients` without children is an error.
6. Run `cargo test --test site`. It checks the links, the sources and the format's words.
7. If you changed a diagram's source, its `title:` included, build its SVG again. If you changed
   that or a message in `src/`, run `cargo test --workspace`.
8. If you reworded more than a few rules, have someone else compare the old text and the new with
   the code. An agent can ask another agent, one that has not seen the work. The writer reads what
   they meant, not what the text says.

## Where the rules come from

Several are in the spirit of [ASD-STE100](https://www.asd-ste100.org), Simplified Technical
English: short sentences, one meaning for a word, the condition first. The 20 and 25 words are
from there too. This is not that standard, and our texts do not claim to follow it. Its dictionary
and its grammar were first made for aircraft maintenance, and are stricter than we need.
