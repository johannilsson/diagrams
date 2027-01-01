# Sequence layout decisions

Why `sequence` arranges a picture as it does, and what we tried that is not in it now.
[`sequence`](sequence.md#how-it-is-laid-out) says what the layout does, and
[Reviewing layout changes](../CLAUDE.md#reviewing-layout-changes) how to change it.
[Flow layout decisions](flow-layout.md) is the same page for `flow`.

The code is in [sequence.rs](../src/sequence.rs), in the functions named below.

We compared pictures by eye and measured them. We have not tested any of this with readers;
[Still open](#still-open) has what to ask them.

## Principles

### The space between rows does not say what belongs together

The gap between two steps is the same, whatever the steps are. The layout knows the order of the
messages, and which are calls and which are replies. It does not know which call a reply answers,
because the source does not say. Uneven gaps would show a guess as if it were a fact.

**Limits.** The gap is between the steps, with their labels. So two edges are further apart where a
label has more lines.

**Code.** `Rows::steps`, `ROW_GAP`

**Tests.** `random_sequences_keep_every_invariant`, `golden_sequences_keep_their_rules`

### One long text does not set the width of the picture

A long text that widens a gap makes every shorter message across that gap long and empty. So a text
wraps before it pushes two participants apart.

- **The longest line is as long as in a box**, 160 px. A single word can be longer.
- **A text that has the room stays on one line.** The participants are placed for the broken texts
  first. Then each label between two participants, each note over several and each text of a frame is
  broken again, to the room it has.
- **The writer's line breaks stay.** The layout only adds to them.

**Limits.** A message from a participant to itself, and a note over one participant, wrap at 160 px even
where there is more room. The borders of the frames around them are placed for that width.

**Code.** `broken`, `label_of`, `note_text`, `when_of`

**Tests.** `a_long_text_wraps_only_where_it_has_no_room`, `random_sequences_keep_every_invariant`,
`golden_sequences_keep_their_rules`

### What starts at the same place is in line

Frames among the same steps that start at the same participant have their left borders in line. Each
starts as far out as the one that needs the most room there, for a note or for frames inside it.

**Limits.** This is for the left borders. The right border of a frame is where its texts end.

**Code.** `line_up`

**Tests.** `a_frame_lines_up_only_with_those_that_start_where_it_does`,
`random_sequences_keep_every_invariant`, `golden_sequences_keep_their_rules`

### A lifeline is a line, or it is not there

A lifeline stops for a text or a note, and goes on below it. Where two of these are close, only a
short piece would be left between them, and that looks like a speck. So a piece shorter than the gap
between two rows, 12 px, is not drawn. No arrow ends at such a piece.

**Code.** `lifeline`

**Tests.** `random_sequences_keep_every_invariant`

## Tried and dropped

| Idea | Why not |
| --- | --- |
| Move a reply 6 px nearer to the call just above it, where another call follows and all three have a label of one line | It helped in Order, where each such reply answers the call above it. Where two jobs overlap, the reply to the first job moved to the call of the second. Most replies in our other pictures have a frame, a note or another reply next to them, and did not move. A close pair then stood beside a loose one, and the difference meant nothing. |
| Move it by 3 px | The difference was easy to miss. |
| Make every gap smaller, 7 px and not 12 | A picture of 28 messages got only 10% shorter, and its calls and replies were harder to tell apart. |

[The prototype](https://github.com/johannilsson/diagrams/commit/607e4255cca67520c008b68feac156dab2c0fea7)
has the code for moving replies, and its tests. Look at it again if readers follow Order better with it,
and do no worse where jobs overlap.

## Not now

We made a picture of each of these, except where it says otherwise. None is ruled out.

| Idea | Why not now |
| --- | --- |
| A word in the format for a phase | A note over the first and the last participant [already shows where one begins](sequence.md#frames-and-notes). |
| Show who is busy, and until when | The bars would have to guess which call a reply answers, as a reply that moves does. The source has to say it first. |
| Number the messages | A writer can type numbers into the labels. Automatic numbers would change when a message is added, and a text that says "step 3" would then be wrong. |
| Repeat the participants where a phase begins | It helps only near that place, and the boxes can look like new participants. |
| An open arrowhead for a reply | The dashes already tell a reply from a call. The open arrowhead was also fainter than the filled one. |
| Fold parts of a long sequence in the editor | We have not tried it. Participants that stay in view while the reader scrolls are a smaller first step. |

### Participants at the foot

The participants would be drawn again at the foot of the
picture, as the same boxes, and each lifeline would end at its lower box. A reader near the end
then sees which lifeline is whose.

It made a picture of 28 messages 4% taller. Order, which is short, would be about 16% taller, and
there the participants are in view anyway. We have only made a picture of it by hand.

What decides when they are drawn is open:

- **The layout decides**, from the height of the picture. A source then needs nothing new. But one more
  message can take a picture past the limit, and a whole row of boxes appears. A limit of 800 px is a
  guess, to be compared with others.
- **The writer turns it on or off.** The picture then changes only when the writer says so. But the format
  needs a new word, and [the principle](../CLAUDE.md#principle) is that the layout does the arranging.
  A long sequence without the word should still look just as good.
- **Both**: the layout decides, and the writer can say otherwise.

Halfway down a very long picture, the participants are still out of view.

## Still open

- In a long sequence, the participants are out of view near the end.
  [Participants at the foot](#participants-at-the-foot) is a candidate for this.
- The right borders of two frames that end at the same participant can be out of line, where one of
  them has a longer text there.
- The format cannot say that steps happen at the same time. A `par` frame beside `loop`, `opt` and
  `alt` is the best candidate for a new word, because the writer means something by it.
- A wide picture that is made smaller to fit a page gets small text. A picture 645 px wide has
  labels of about 7 px on a phone 390 px wide.
- We have not asked readers. To compare two versions of Order, and of a picture where two jobs
  overlap, show both versions, and change which one comes first from reader to reader. In Order, ask
  who returned "row", who receives the cache write, and which request "200 OK" answers. In the other
  picture, ask which job finished first. Write down the wrong answers, and where a reader has to go back.

## Adding a decision

Do as for [`flow`](flow-layout.md#adding-a-decision). If an idea could still be right later, put it
under [Not now](#not-now), with what would have to change.
