# Extrude

Key **E**; straight as a cut — **Q**.

![A contour rises to a given height — that is an extrusion.](img/part-extrude/)

## How to do it

1. Select a sketch, or press **Extrude** with nothing selected and click a sketch in the view or in the tree. A sketch
   with one closed contour is taken whole at once. A sketch with several lies flat in front of you: click inside the
   contours to extrude, then press **Enter** to go on to the size. A flat face of a body is a contour too: it is
   extruded with no sketch drawn on it.
2. Type the **Length** into the field at the geometry or drag the arrow. The preview shows the body before it is
   applied.
3. **Enter** applies, **Esc** cancels.

The bar above counts what is taken: **Profiles: N**. The cross beside it lets them all go, and you pick the contours
again from nothing.

A region is picked by a click anywhere inside it, not only on its line: a click between a rectangle and a circle in it
takes the ring, a click in the circle takes the disk. The region under the pointer is lit before the click, and a
picked one is filled - its holes stay open, so you see exactly what will be extruded. A second click on a region lets it
go.

## Operation and extent

In the bar above, two groups.

**Operation**:

- **Add** - material appears; **Cut** - it is removed; **Intersect** - only what is common with the body stays.

**Extent**:

- **To a length** - one way; **Symmetric** - equally both ways from the sketch; **Two sides** - a length of its own
  each way, the second in the **Second side** field.
- **Through all** (the way the arrow points) and **Through all, both sides** (through the whole part on both sides of
  the sketch) - for a cut or an intersection; while the operation is **Add** they are dimmed. They have no length:
  the field is grey.
- **Up to a face** - click a face (of this part or of another part seen in context, flat or curved, a face of a
  surface too) or a base or datum plane: the extrusion ends on it. The tick **To the last crossing** stops it where it
  leaves for the last time a face it runs through (a cylinder lying across the way). Hold **Shift** to add more
  faces of the same body: each contour ends on the face its own run meets first. A plain click on another face
  takes the place of those picked.
- **Along a face** - click a face: the contour is cut into a layer that follows the face, as deep under it as the
  **Length** says. A rectangle cut 2 deep on a ball takes a curved plate off its round; a negative length lays the
  layer on the face instead. The list **Walls** at the figure says how the side walls run: **Straight** - along the
  normal of the sketch, the contour as wide all the way down; **Normal to the face** - the contour is laid on the face
  and the walls leave it at a right angle: on a cylinder toward its axis, on a ball toward its centre. When a layer
  normal to the face is not built, make the depth smaller: it cannot pass the radius the face bends by.

The side is the sign of the length: a positive length goes along the normal of the sketch, a negative one the other
way (type `-5`, or drag the arrow back past the sketch). A cut on a face of the body opens negative, into the body.
**Through all** and **Up to a face** have no length to carry a sign: for them the tick **Flip** turns the side.

A cut that splits the body in two leaves both pieces bodies of the same part. To make a piece a part of its own -
the right button on it -> **Make a part**.

## Several contours — one operation

Pick three contours, and the timeline gets **one** row with three profiles. An edit opens all three at once, a delete
removes the whole operation. A contour inside a contour becomes a hole; pick the inner one too, and it is extruded as an
island inside the hole.

Contours of several sketches go into one extrusion too, with a face of the body, when they all lie in one plane. A
contour of a sketch off that plane is refused at the click, in words.

## If it did not work

- Enter or **Apply (Enter)** does not apply - something is missing or a value is not allowed (zero, not a number).
  The press says why, in words; rest the pointer on the button to read them before pressing.
- "The sketch has no closed contour" - the contour is open. Open the sketch and join the ends.
- "Click inside the contours to extrude — the sketch has several, and none is taken" - Enter was pressed before a
  contour was picked. Click inside one.
- "Missed — click a contour" - the click fell outside every contour of the sketch held.
- "The region does not lie on the plane of the other regions of the profile" - contours of one extrusion lie in one
  plane. Pick a region on that plane, or make a second extrusion.
- **Cut** or **Intersect** on an empty part is refused: "A cut or an intersection needs a body, and the part is empty".
  Extrude a body first.

## See also

- [Revolve](part/02-revolve) — when the shape goes round an axis.
- [Hole](part/08-hole) — instead of a round cut.
- [Fillet](part/05-fillet) — what to do once the shape is ready.
