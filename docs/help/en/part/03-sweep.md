# Sweep

![A round section run along a path with a bend.](img/part-sweep.png)

The profile travels along the path and sweeps a body: a pipe, a handrail, a cable duct, a seal along an outline.

## How to do it

1. Select the **profile** sketch - a closed contour of the section - and press **Sweep**. A flat face of a body is a
   profile too. Two sketches selected beforehand are taken as the profile and then the path, in the order selected.
2. Pick the **path**: click its sketch in the tree, a curve of a sketch in the view (the run of curves it lies in is
   taken), or edges of a body one after another, so that each edge starts where the one before it ends. The bar reads
   the sketch's name, or **edges: N**; the cross beside it lets the path go.
3. **Enter** applies, **Esc** cancels.

A path sketch with several contours gets a press on the bar - **contour 1/3 - pick**: it lays the sketch flat, and
a click takes the contour to run along.

The profile and the path are separate sketches. Start the path on the profile's plane, at its contour: the body runs
from the profile where it is drawn, from the end of the path that touches it. A profile drawn away from the path is
carried to its start, across it, by the origin of its sketch.

**Add / Cut / Intersect** - as for an extrusion. A path along edges of a body follows those edges when the body
changes.

## If it did not work

- "The profile could not be carried along the path" - most often the path bends more sharply than the profile
  allows: with a bend radius smaller than the profile the body would cross itself. Make the bend radius larger or the
  profile smaller, and check that the profile stands at the start of the path, across it.
- "Carried to the start of the path, the profile no longer forms a face" - move the profile to the start of the path.
- "The path lies in the sketch of the profile" - draw the path in another sketch, across the profile.
- "The profile and the path must be different sketches" - pick the path in a second sketch.
- "The profile sketch has no closed contour" - open the sketch and join the ends of the section.
- "The edges of the path do not join end to end into one chain" - pick edges that follow one another.
- "... edges of the path are no longer on the body" - the body was rebuilt without them after an edit above: open the
  sweep and pick the edges again.
- A closed path gives a ring, an open one a body with two ends; both are allowed.

## See also

- [Loft](part/04-loft) - when the section changes along the way.
- [Extrude](part/01-extrude) - picking contours and the operations are the same.
