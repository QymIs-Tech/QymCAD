# Mirror a body

Key **M**. Select the body - or press **Mirror** and click it - click the mirror **plane, datum plane or flat face**
in the view, press **Enter**. The bar reads **Plane:** and what was taken; a second click on it lets it go.

- **With the original** (ticked at first) keeps the source; unticked, only the reflection stays.
- **As a new body** (ticked at first, shown while **With the original** is) makes the reflection a body of its own
  beside the source; unticked, the reflection merges with the source into one body.

Instead of the whole body, pick features in the tree (a boss, a pocket): they are repeated on the body in reflection.

![A plate with a hole and its reflection — one feature, not two parts.](img/part-mirror.png)

## Half the work instead of the whole

A symmetric part is drawn as one half and mirrored. The gain is not only time: a change to one half
carries over by itself, because the other half is not a copy but a consequence.

## What serves as the mirror

A base plane, a datum plane or a planar face of the part itself. A datum is handier: its position is
parametric, and the mirror can be moved without touching the body.

## A hint

If the part is symmetric about the origin, draw it so that the plane of symmetry coincides with a
base plane: then the mirror needs neither a datum nor dimensions.

## If it did not work

- "The face is not flat" - a curved face is no mirror: pick a flat face, a base or a datum plane.
- "The part has no body" - there is nothing to reflect yet: build a body first.
