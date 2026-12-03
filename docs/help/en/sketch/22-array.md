# Pattern in a sketch

Select the entities, press **Linear pattern**, **Circular pattern** or **Pattern along a path**, and set the numbers
in the box by the picks: **Copies** (the source counts), **Pitch**, **Angle** (360 for a circular one), each with a
**ref.** tick. While you set them the copies are shown as a preview; **Enter** applies, **Esc** cancels, and the tool
is put down either way. The centre of a circular pattern is a click on a point, on empty sheet, or a point selected
beforehand.

![Two, four, six copies — one number changes, not the drawing.](img/sketch-array/)

- **Linear** — the count, the spacing and the direction of each row.
- **Circular** — the count, the angle and the centre of rotation.
- **Along a path** — the count, and the spacing or the whole path, along a chain of curves.

## The direction of a linear array

Each direction has an **Axis** to measure from — **X**, **Y** or **Along a line** — and an **Angle** from it,
counter-clockwise. With **Along a line** chosen, click a line of the sketch: the row runs from its start to its end,
and when the line turns later, the row turns with it. **Flip** runs the row the other way. The box holds the section
**Direction 1**; for a grid press the title **Direction 2**: it opens square to the X axis (90°).

If the row does not appear: with **Along a line**, the line is not picked yet - click a straight line of the sketch.
"The picked item gives no direction for the pattern row" - pick a straight line. "Select the entities for the pattern
first" - the button was pressed with nothing selected. "A pattern of ... instances is more than the program lays" -
lower the counts.

## An array along a path

Select what to copy, press **Pattern along a path**, then click a curve of the path: the path is that curve and every
curve joined to it end to end. The copies start where the path passes nearest to what is copied and run toward the far
end of an open path, counter-clockwise round a closed one. **Whole path** spreads the count over the rest of the path
(round a closed path, evenly round it); **Spacing** puts them one spacing apart, and copies that would stand past the
end of an open path are not laid. **Turn along the path** turns each copy as the path turns; without it the copies are
only carried. **Flip** runs them the other way. When the path changes, the copies follow it.

If the click on a curve adds it to what is copied instead of taking it as the path, hold no **Shift**: with **Shift** a
click adds to what is copied. If Enter refuses, the curves picked as the path are not joined end to end.

## An array, not copies

The copies of an array are **one thing, not a set of separate ones**. An edit of the source entity goes
through all of them: to change the step or the number of copies you redraw nothing. A double click on
any copy, or **Edit pattern** in its right-button menu, opens the pattern for editing.

Hence the rule for choosing: a one-off repetition is **Copy**; a repetition that is part of the intent
(“six fastener circles around a bolt circle”) is an array.

## A sketch array or a body array

The same grid of holes can be made two ways, and they are not equal:

- **an array in the sketch** multiplies outlines, and the body is then built from all of them at once —
  a single operation;
- **an array of the body** (Part workbench) multiplies a finished feature with all of its fillets and
  threads.

For plain through holes the first is shorter; where a machined feature is being repeated, take the
second.

## The centre of a circular array

The centre is given by a click and snaps to sketch points. It helps to put a construction point or
circle at the centre beforehand: then the centre of the array and the centre of the part coincide
exactly, rather than nearly.
