# Linear pattern

![A 3×2 pattern: copies placed along two directions.](img/part-array-linear.png)

## How to do it

1. Select a body (a click on its face) and press **Linear pattern** - or press the button and click the body. Instead
   of the whole body, pick features in the tree (a boss, a pocket): they are repeated on the body.
2. The box by the picks holds the section **Direction 1**: **Axis** - **X**, **Y**, **Z** or **Edge** (then click
   the edge to step along); **Copies** - how many in all, the original included; **Pitch** - the distance between
   neighbouring copies. The preview shows the copies.
3. For a grid, press the title **Direction 2**: its section opens with its own axis, copies and pitch. On top of it
   **Direction 3**, offered once Direction 2 is on.
4. **Enter** applies, **Esc** cancels.

**As new bodies** (ticked at first) makes every copy a body of its own; unticked, the copies merge with the body.

A pattern is **one row** of the timeline: the count and the pitch are edited in one place, a delete removes all the
copies at once. The pitch and the count take a formula - tie the pitch to a parameter `pitch`, and moving the holes
on a board becomes an edit of one number. A negative pitch steps the other way.

## If it did not work

- "The step is zero, so all copies would stand in one place" - set a pitch.
- "A pattern of one instance is the body alone" - the copies of all directions together must make two or more.
- "A pattern of ... instances is past the limit of ..." (10 000 in all) - lower the counts.
- "This belongs to another part" - a linear pattern steps along an edge of the part being edited only: pick one.
- "The part has no body" - build a body first.
- A count takes at most 150 copies along one direction; past that the field refuses it.
