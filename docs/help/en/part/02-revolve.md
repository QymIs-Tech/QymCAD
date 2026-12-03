# Revolve

Key **R**.

![A profile away from the axis gives a ring; here it is turned by 270°.](img/part-revolve.png)

A contour turns about an axis and sweeps a body: a full turn gives a body of revolution, a partial one a sector.

## How to do it

1. Select a sketch or contours - or press **Revolve** and click a sketch. A sketch with several contours lies flat in
   front of you: click inside the ones to turn, then **Enter**, as for an extrusion.
2. Choose the axis (below).
3. Type the **Angle** at the geometry and press **Enter**. **Esc** cancels.

## The axis

While no axis is picked, the bar offers **Axis** with the two axes of the sketch plane, named by the world axes they
lie along (on the XY plane **X** and **Y**, on XZ **X** and **Z**).

For any other axis press **pick an axis (3D)** and click it: a line of the sketch itself (draw it as construction - it
stays out of the profile), a straight or round body edge, a cylindrical face, a datum axis, or two vertices in turn.
The bar then reads **Axis:** and what was taken; the cross beside it lets it go, and the two sketch axes come back.

## Angle and operation

- **Angle** - from -360 to 360°, 360 at first; a negative angle turns the other way, zero is refused.
- **One side** or **Symmetric** - all the angle one way, or half each way from the sketch.
- **Add / Cut / Intersect** - as for an extrusion: a groove on a shaft is easiest as its profile revolved as a cut.

Several contours go into **one** timeline row, as with an extrusion.

## If it did not work

- "The profile crosses the axis of revolution" - the body would turn itself inside out. Move the profile off the axis,
  or draw the half of the section that lies against it.
- "The axis is square to the plane of the sketch" - the profile would turn in its own plane. Pick an axis that lies in
  the plane of the sketch.
- "The axis of revolution does not lie in the plane of the profile" - the axis is beside the plane, not in it. Pick
  an axis in the plane of the sketch.
- Enter does not apply - rest the pointer on **Apply (Enter)**: it says what is missing.

## See also

- [Extrude](part/01-extrude) - picking contours and the operations are the same.
- [Thread](part/10-thread) - a helix about a round face.
