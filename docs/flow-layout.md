# Flow layout decisions

Why `flow` arranges a picture as it does, where more than one way would have
been reasonable. [`flow`](flow.md#how-it-is-laid-out) says what the layout does, and
[Reviewing layout changes](../CLAUDE.md#reviewing-layout-changes) how to change it.

Each decision has its rule, the reason, its limits and the tests that hold it.
The code is in [flow.rs](../src/flow.rs), in the functions named with each.

## Principles

### The main route keeps the line

A reader should be able to follow the main route along one straight line. A detour
leaves that line, goes around and comes back.

- **The graph says which route is the main one.** Where a direct edge and a longer
  route meet again, the layout takes the direct edge to be the main route. This is a
  convention. A tone does not decide it, because a colour can stand for a warning as
  well as for the usual way.
- **The direct answer of a diamond gets room to run straight.** The picture may grow
  by the height of a one-line box each way. The room is not a share of the picture's
  size, because a small picture would then get almost none.
- **Only an edge out of a diamond is an answer.** A label does not make an edge one,
  because an edge that stands for data has a label too.
- **The rest of the picture does not pay for it.** A straight edge that leads
  forward may bend for the answer only if it is on the detour. A straight edge that
  leads back never bends for it. The picture may have two more bends
  for each answer, where the detour leaves the line and comes back.
- **Any other direct edge has to fit.** The picture keeps its size. With curved routing
  it may grow by up to 2%, if at least two more boxes line up.
- **A chain comes before a shortcut.** An edge that only skips a step gets no extra
  room to run straight, so it keeps the line only where it fits. Otherwise the layout tries
  to have the chain leave and enter its boxes in the middle, with the edge that skips
  around it. It tries the same beside an edge that leads back.
- **A chain in line may cost some room.** The picture may grow by the height of a
  one-line box each way.
- **A bend is worth it only for a whole chain.** If the whole chain is then in line, the
  picture may have two more bends for the edge around it. An edge that skips a step, or is
  part of a shorter route, may bend for that even if it was straight. No other straight edge bends for the chain.
- **A chain also comes before a shorter route through other boxes.** That route is a shortcut with
  boxes on it. Nothing else may join those boxes. A route that leaves a diamond is not one of these,
  because neither of two long answers is the direct one.
- **The main route keeps the middle where other edges share its side of a box.** An edge that leads back or a
  detour often meets it there. If all of them were spread about the middle, the route would step
  sideways at that box. This holds only where the others meet the side in one place beside the route.
  Edges that share an arrowhead meet it in one place.
- **The order of the edges in the source should not decide whether the main route is in line.** It may
  decide on which side of the route a detour goes. [Still open](#still-open) says where the order still matters.
  For this rule, a limit may not depend on what the first picture
  happened to look like, and boxes that have to move together are tried together.
- **What is beside the main route gives way.** The boxes where a detour starts and ends are not balanced
  over their branches, and the edges beside the route can be pushed aside. Routed orthogonally, this is only
  for an edge that is on the middle of both its boxes. That edge must be a direct answer, or a step that has
  another edge that leads forward on the same side.

**Limits.**

- The layout draws up to five pictures: the ordinary one, two with the direct edge in the
  middle, and two with the chain in the middle. It keeps the picture it has unless the next one is
  better.
- The first picture for a route is a careful try. The route gets the middle only where a single
  other edge is beside it, and nothing gives way. In the second picture, several edges may be beside it
  in one place, and they give way.
- The second picture for a route is left out where it cannot win, to save time. Routed curved, this is where
  each edge that would get the middle already runs from the middle of one box to the middle of the next. Routed orthogonally, this is where nothing would give
  way, so that the picture would be the same as the first.
- The extra room is shared. A direct answer and a chain in one picture may together add the height of a
  one-line box each way. The 2% for a curved direct edge is apart from that, and is measured from
  the picture before it.
- The next picture may not have more crossings, or more labels on lines. Nor may it
  have more curves that swing back or, routed orthogonally, more small steps. There are two
  exceptions: each curve around a chain that is all in line may add one that swings back. So may each curve
  that leads back from one end to the other of a direct route that is all in line. That curve may also have one more bend.
- The two more bends for a direct answer are counted from the ordinary picture, as the room is. If the first try does not
  use them, the second still can.
- A direct answer that is already straight gets extra room only to reach the middle of its boxes.
  Nothing may leave the line for it, and the picture may not get more bends.
- The other pictures are tried only below 40 nodes, to limit the time it takes. So the
  same choice can look different in a larger picture.

**Code.** `continuations` finds the edges that get the middle, `Hold` says what gives way, and
`is_better` picks the picture. `smoothed` and `hanging`, in [balance.rs](../src/flow/balance.rs), let boxes move
into line that would otherwise come to rest beside it.

**Tests.** `checkout_continues_straight`, `the_direct_answer`, `a_direct_answer`,
`each_direct_answer`, `random_choices`, `a_chain_keeps_the_line`, `random_chains`,
`a_straight_shortcut`, `golden_pictures`, `a_detour_keeps_the_ordinary_placement`,
`a_route_through_two_review_boxes`, `random_routes`, `an_orthogonal_answer`, `random_orders`,
`the_main_route`, `a_picture_that_is_left_out`, `a_route_out_of_a_diamond`

### A bend goes when removing it costs nothing nearby

Two edges that arrive side by side, or leave as a pair, should look like a pair.

- **A box where two routes join may grow to span both**, so that each edge arrives
  straight. The box grows by up to a quarter. If it grew more, a short label would get
  a box that looks more important than it is. This is only for orthogonal routing, in
  a picture with no groups or notes, where nothing but a chain follows the join.
- **A branch may arrive up to 12 px off the middle of its box** to mirror its
  neighbour. It stays clear of the corners. This is only for a box that no edge leaves.
- **Otherwise, matching bends stay.** Two even bends look arranged, but one straight
  edge beside a bent one does not. [Network](../examples/network.svg), routed
  orthogonally, has such a pair. To run straight, the two edges from the load balancer
  would have to leave it 26 px apart, and its side has room for 21.

**Limits.** Each of these adjusts one join or one pair of branches. They do not change
box sizes or spacing elsewhere.

**Code.** `straighten_join`, `mirror_branch`

**Tests.** `a_join_with_room`, `checkout_mirrors_the_two_queue_branches`

### A label sits where its edge is easiest to follow

- **On an edge that leads back, the label is halfway along the straight stretch.** There
  it is away from the bends, and from other edges that cross near them.
- **On an answer, the label is beside the diamond**, so that the answers are read
  together.
- **Boxes come first.** The label of an edge that leads back moves after the boxes are
  placed, and only to where it fits. When we made room for it earlier, the main route
  got a bend.

**Limits.** A picture may get slightly larger for a clearer label. If another edge
crosses under the label's edge, that crossing stays where it is.

**Code.** `level_returns`, `return_middle`

**Tests.** `checkout_return_labels`, `an_answer_that_leads_back`

### The same meaning gives the same picture

`a -> b` and `b <-- a` say the same thing, so they draw the same picture. How an
arrow is written must not move a box.

**Limits.** This holds for an edge with one arrowhead and no other marker. Any other
edge keeps the order it is written in, so that a base class or an owner can come
first. That goes for class markers, for arrowheads at both ends and for none.

**Code.** `Edge::into_flow_edge` in [model.rs](../src/model.rs) turns the edge
around before the layout sees it. `untangle` has to count the last turn of a branch
that shares an arrowhead. Without that, two opposing lines once ran on top of each
other (seed 17 of the random graphs).

**Tests.** `writing_checkout_returns`, `reversing_an_arrow`, both in
[output.rs](../tests/output.rs)

## Tried and dropped

| Idea | Why not |
| --- | --- |
| Always run the direct route straight | With a longer detour, this can add more bends elsewhere than it removes, or make the picture much wider. With one more step in Checkout's review, routed orthogonally, it saved four bends and added ten. |
| Add a word to the format for the main route | The graph is enough in the examples we have. A writer can use `[accent]` for emphasis. |
| Give the extra room to any direct edge | A shortcut past one step then pushed the chain itself off the line. |
| Give the extra room to a box with a label on every edge out of it | The chain was pushed off the line here too, by data that is sent past a step, such as a write that goes around the cache. |
| Bend a straight edge that skips steps wherever more boxes line up | In Export, routed orthogonally, the archive came into line and the client did not, and the edge between them got a bend. |
| Give the extra room without looking at the rest of the picture | One answer got straight, and the chain after it moved up a row. |
| Give the extra room to an answer that is already straight, whatever it costs | It moved other boxes out of line, or gave the detour more bends. |
| Let what is beside the main route give way at once, without first trying the picture where it does not | Some pictures that had the route in line lost it. |
| Routed orthogonally, let edges give way for a step that only has an edge that leads back beside it | Steps elsewhere in the chain got a bend. Routed curved, they do give way. |
| Take the dents out of every line that a push leaves one in, also where no route is held | Some chains with `direction: down` that were in line no longer were. |
| Take them out with orthogonal routing too | A few more main routes were off the line. |
| Go over the lines again until no dent is left, or keep the dents where that costs less | No more main routes were in line in random pictures. |
| Leave out every picture for a route that is already in the middle of its boxes | It saved no more time, and a few random pictures got fewer boxes in line. |
| Move the label of an edge that leads back while the boxes are placed | The main route got a bend. |

## Still open

- Routed curved, an edge that skips a step holds the box where it ends about 10 px off the
  line, if it has an arrowhead of its own. It has one when it is dashed or in another tone.
- Routed curved, an edge that leads back can hold a box of the chain off the line. With
  `direction: down`, the box is often about 28 px off. With `direction: right` this is rare, and it
  was about 15 px where we saw it.
- Neither a chain nor a direct edge is held in line where edges meet the same side of a box in three places or
  more, or where an edge there has a text at its end or another marker. For a direct answer, this is
  so where an edge leads back to the diamond.
- With `direction: down`, the order of the edges in the source can still decide whether a direct answer gets
  the line, where an edge leads back from the box where the detour ends. Two reasons are common. The
  picture would grow by more than the height of a one-line box, or the answer is already straight and its detour may not
  get more bends.
- The order can also decide it where an edge leads back to the diamond itself, with both directions.
- Routed curved, a direct answer with a group around its detour, and an edge that leads back, is in line in only about
  half of the random pictures with `direction: right`.
- Routed curved with `direction: down`, a chain beside a shorter route is usually not in line. It was in
  about 3 of 10 random pictures, against 9 of 10 with `direction: right`. `random_routes` counts the two
  directions together, so it does not show this. The order of
  the edges in the source can decide it here too.
- Where a direct answer gets the line, a detour with several boxes can get a small step between them.
- Routed orthogonally, the label of an edge that leads back can be far from halfway. Where
  the edge goes back over two steps, the label is near its end.
- Routed orthogonally, two mirrored routes into one arrowhead have last corners of
  different sizes.
- Routed curved, a direct answer can still bend where a third edge leaves the diamond.
  It can also bend beside an edge that leads back and is already straight.
- With `direction: down`, a detour can need more room across than the height of a box,
  even around a box of ordinary width such as "Manual review". Labels on the edges
  change the gaps, so the same choice may fit with labels and not without them.
- The direct answer is not always the usual one. Take a diamond "Valid?", where *no*
  goes straight to the end and *yes* goes through all the work. Then *no* gets the line.
- A new branch or a longer label can move boxes that have nothing to do with it.
- The [larger golden pictures](../golden/README.md#larger-pictures) show two more:
  - From 40 nodes up, the layout does not try to hold the main route or a chain in the
    middle. So one more node at the end of a picture can move a box at its start.
  - Routed orthogonally, edges out of one box can cross each other.
- We check geometry and compare pictures by eye. We have not measured how well
  readers follow them.

## Checking a decision again

Run its tests by name, such as `cargo test --lib the_direct_answer`, or
`cargo test --test output reversing_an_arrow` for those in output.rs. Then compare
pictures with both routings: [Checkout](../examples/checkout.svg) has a choice, a
detour, edges that lead back and paired branches. [Decision](../examples/decision.svg)
has a join. Try a chain with a single choice too, because a small picture has the
least room to spare.

Measurements belong in the pull request that made them. Those for Checkout,
Decision and Network are in
[the first version of this page](https://github.com/johannilsson/diagrams/blob/3299ca15274e190a5ad5b9c24c809c3d99a866c0/docs/flow-layout.md).

## Adding a decision

Put the decision under the principle it serves. Write a new principle only when none
fits. Say what the rule is and why, without the one diagram that led to it, and name
a test that holds the rule. If an idea did not work, put it in the table under
[Tried and dropped](#tried-and-dropped), with what went wrong.
