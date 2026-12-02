# Extrude

Key **E**; straight as a cut — **Q**.

![A contour rises to a given height — that is an extrusion.](img/part-extrude/)

## How to do it

1. Select a sketch or its contours — or press **Extrude** with nothing selected and click contours: they add up, and
   the bar above shows **Profiles: N**. A sketch you have just finished is already selected — the tool takes it at
   once.
2. Type the **Length** into the field at the geometry or drag the arrow. The preview shows the body before it is
   applied.
3. **Enter** applies, **Esc** cancels.

**Pick contours (U)** takes you back to picking contours after you have gone on to the size.

A region is picked by a click anywhere inside it, not only on its line: a click between a rectangle and a circle in it
takes the ring, a click in the circle takes the disk. The region under the pointer is lit before the click, and a
picked one is filled - its holes stay open, so you see exactly what will be extruded. A second click on a region lets it
go.

## Operation and direction

In the bar above:

- **Add** — material appears; **Cut** — it is removed; **Intersect** — only what is common with the body stays.
- **To a length** — one way; **Symmetric** — equally both ways from the sketch; **Two sides** — a length of its own
  each way, the second in the **Second side** field; for a cut through a body also **Through all** (the way the arrow
  points) and **Through all, both sides** (through the whole part on both sides of the sketch).
- **Up to a face** — click a face (of this part, or of another part seen in context, flat or curved) or a plane: the
  extrusion ends on it. **To the last crossing** stops where it leaves a curved face it runs through.
- **Along a face** — click a face: the contour is cut into a layer that follows the face, as deep under it as the
  **Length** says. A rectangle cut 2 deep on a ball takes a curved plate off its round; a negative length lays the
  layer on the face instead.
- The side is the sign of the length: a positive length goes along the normal of the sketch, a negative one the other
  way (type `-5`, or drag the arrow back past the sketch). A cut on a face of the body opens negative, into the body.
  **Flip** stands only for **Through all**, which has no length to carry a sign.

A cut that splits the body in two leaves both pieces bodies of the same part. To make a piece a part of its own —
the right button on it -> **Make a part**.

## Several contours — one operation

Pick three contours, and the timeline gets **one** row with three profiles. An edit opens all three at once, a delete
removes the whole operation. A contour inside a contour becomes a hole; pick the inner one too, and it is extruded as an
island inside the hole.

Contours of several sketches go into one extrusion too, with a face of the body, when they all lie in one plane. A
contour of a sketch off that plane is refused at the click, in words.

## If it did not work

- The field is red and **Apply** is grey — the value is not allowed (zero, too long, not a number); the reason is
  written at the field.
- **Cut** or **Intersect** on the first sketch of a part refuses in words — there is nothing to cut yet: a body comes
  first.
- A contour cannot be picked — it is not closed. Open the sketch and join the ends.

## See also

- [Revolve](part/02-revolve) — when the shape goes round an axis.
- [Hole](part/08-hole) — instead of a round cut.
- [Fillet](part/05-fillet) — what to do once the shape is ready.
