# Move, copy, rotate, scale

Four buttons of one kind: select the entities, then say where.

![Copying: the original rectangle stays where it was, the copy lands where you pointed.](img/sketch-copy/)

- **Move** — click the base point, click the target. The selection travels there.
- **Copy** — the same, but the original stays.
- **Rotate** — click the centre, then type the angle in the field at the geometry.
- **Scale** — click the centre, then type the factor in the field at the geometry: 2 makes the selection twice as
  large, 0.5 half as large.

**Rotate** has one field, the **Angle** at the centre; it takes a formula. **Scale** has one field, the
**Factor** at the centre, from 0.001 to 1000; it takes a formula too - 25.4 turns a drawing read in inches into
millimetres. A factor of 1 changes nothing and is refused. The view shows the result while you type; Enter applies it.
All four put the tool down after they apply. If the shape stays where it was, "The shape is held by its constraints" -
remove or change them.

## Through the clipboard

- **Copy to the clipboard** (Ctrl+C) and **Cut** (Ctrl+X): pick the curves, then click the base point.
- **Insert** (Ctrl+V): the geometry follows the pointer by its base point; a click places it - "Pasted (Ctrl+V pastes
  again)". A cut removes the originals only when the insert lands. With an empty clipboard the program says "There is
  nothing to paste: copy sketch geometry first".

## This edits the sketch, it does not build

None of the four creates constraints or leaves a node in the timeline: they move what is already
drawn. The result therefore behaves like ordinary geometry — you can pin it down with dimensions and
constraints, or leave it free.

## Base and target snap to existing points

A click snaps to ends and centres, so “move it by the corner of the rectangle onto the centre of the
circle” takes two clicks and lands exactly, with no numbers.

## A copy is not an array

A copy lives its own life: an edit of the original never reaches it. If you need several copies that
change together with the original, use an **Array** (linear or circular), not copying.

## Mind the constraints

**Move**, **Rotate** and **Scale** remove the constraints that tie the selection to what stays behind — the origin,
the axes, the other entities; the constraints within the selection stay. Dimensions stay too: an entity a
dimension holds to what stayed is put back by the solver. Remove that dimension first, then move; or set the
position with the dimension rather than with the mouse. Dragging with the mouse keeps every constraint.

**Scale** takes the lengths typed inside the selection along: a dimension of 20 scaled by 2 reads 40, and so do the
sizes of an ellipse and the height of a text. The point it is about stays, and so do the ties to it: a rectangle with a
corner at the origin, scaled about the origin, stays on it, its dimensions from the origin and the axes taken along.
The spacing of an array and the distance of an offset are taken along when the original and its copies are all
selected. A length given by a formula stays the formula's: the solver keeps it, so change the formula or remove the
dimension first. Angles and counts stay as they are.
