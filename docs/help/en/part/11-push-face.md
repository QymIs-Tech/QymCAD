# Push face

Click a face and set the **Offset** at the geometry, or drag its arrow: plus is outwards, minus is inwards. Enter.
A flat face moves; a curved face moves too while its neighbours are flat (the side of a cylinder of 10 pushed 2 is a
cylinder of 12).

![Offsets of 0, 6 and 12 mm: the face moves and the neighbouring ones stretch after it.](img/part-push-face/)

## Direct editing without a sketch

This is the shortest way to change a finished body: instead of finding the sketch and editing a
dimension, take the face and move it. The neighbouring faces extend after it by themselves.

## The price

Such an edit is not tied to a sketch, and so not to the intent: the offset lives as its own number.
If the size of the part must be parametric, edit the sketch, not the face.

A good use is editing imported geometry, which has no sketches at all.

## When this is the right tool

- Editing **imported** geometry: a STEP file has no sketches at all, and there is simply no other way
  to move a wall.
- A quick try-out: push, look, undo. The offset lives as its own feature and is removed by deleting it.

## When it is the wrong one

When a dimension of the part is supposed to be **parametric**. A face offset lives as its own number
and is not tied to a sketch: editing the sketch will not undo it, and a formula will not reach it. A
part whose thickness is set by a “pushed face” resists editing a month later — the dimension is not
where anyone looks for it.

## What happens to the neighbours

The faces adjoining the moved one stretch or trim after it. Where they cannot - a neighbour that would run off, a face
beside a fillet or a chamfer - the face is not refused: a slab is raised from it to the new place, or cut into the
body, and the face stands there.

## If it did not work

- "The value must be above zero" - an offset of 0 moves nothing.
- "A curved face moves only between flat neighbours" - select a flat face, or a curved face between flat ones.
- "The face could not be moved" names the step that failed: use a smaller distance. A push inwards through the whole
  body is refused too.
