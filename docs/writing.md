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
- **Put the condition first**: "If the build fails, read the error."
- **Give an instruction as one**: "Write the base class first", not "the base class should be
  written first".
- **Say who does it.** Use the active voice, unless who does it does not matter.
- **Make "it", "one", "that" and "so" point at one thing.** If a reader could pick another, repeat
  the noun.
- **Say what happens before what does not.** An exception comes after its rule, in a sentence of
  its own.

## Paragraphs and lists

- A paragraph has one subject, and its first sentence says which.
- Say what the reader can do or see before how it works inside.
- In a list of rules, each item has one rule, with its exceptions.
- Use a table to compare the same facts about several things.
- After a rule that is hard to picture, show a source, a picture or an example.

## Words

Use one word for one thing, and the same word each time. Another word makes the reader look for
a difference.

| Word | Means | Not |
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
| end text | the quoted text at one end of an edge | |
| tone | what a mark means, such as `good` | colour, style |
| layer | nodes at one step along the edges of a `flow` | level, rank |
| bend | where an edge turns | kink |

- A kind can have a word of its own, such as "participant" in a `sequence` or "stop" in a `line`.
  Its page says what it is: "The nodes are the participants".
- Where a text says what a person sees, before it explains anything, "arrow" can be an edge:
  "boxes and arrows".
- A "line" can be of the source or of the picture. Say which, where it is not clear.
- "SVG" is for where the file matters, as in "Download SVG" or "one SVG that needs no script".
- Use the everyday word: "use", not "utilise"; "before", not "prior to".
- Spell as in British English: "colour", "centre". The format's own words are in code, as
  they are: `colors`.

## What goes where

| Text | What it is for | How strictly |
|---|---|---|
| `docs/format.md`, `docs/usage.md`, `docs/library.md`, `docs/colours.md`, the page of each kind | all the facts | all of this page |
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
| A diagram's `title:` | What the picture shows, for someone who cannot see it. The format calls for one sentence; if it gets long, leave out detail. It is also the picture's alt text. |
| A label for a screen reader | What the thing is or does, not how it looks. Where there is visible text, the label has the same words. |

## Before and after

One sentence with three rules in it becomes three:

> **Before:** Edges that show the same marker at the same end, on one side of a node, share it
> when their tone and style are the same too: a base class has one triangle for all that extend it.
>
> **After:** Edges can share a marker. They do when they meet the same side of a node, with the
> same marker, tone and style. A base class then has one triangle for all the classes that extend it.

A sentence that was cut too far gets its words back:

> **Before:** How many there are at an end goes in single quotes between the arrow and that id,
> and is drawn beside its box.
>
> **After:** To say how many of a node there are, write the number in quotes between its id and
> the arrow. It is drawn beside that node's box.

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
2. Look for words in the "Not" column above, and for two words used for one thing.
3. Compare with the old text: no fact, limit or exception is lost, and none is new.
4. Run `cargo test --test site`. It checks the links, the sources and the format's words.

## Where the rules come from

Several are in the spirit of [ASD-STE100](https://www.asd-ste100.org), Simplified Technical
English: short sentences, one meaning for a word, the condition first. This is not that standard,
and our texts do not claim to follow it. Its dictionary and its stricter grammar are made for
aircraft maintenance.
