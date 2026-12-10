# Component patterns and mirrors

A row of identical parts is placed by a pattern, not by copying.

![Four posts at a pitch of 22 mm — one timeline row, not four insertions by hand.](img/assembly-array.png)

## Linear pattern of components

1. Select a part and press **Linear pattern of components** - or press the button and click the part.
2. The box by the picks holds the section **Direction 1**: **Axis** - X, Y or Z, **Copies** and **Pitch**. For a grid
   press the title **Direction 2** (and on top of it **Direction 3**) - each with its own axis, copies and
   pitch. Every number has a **ref.** tick.
   **Edge** in the list of an axis runs the copies along a line you click instead: a straight body edge, two
   vertices, a datum axis or a line of a sketch. The copies follow the line when it moves; a negative pitch runs them
   the other way along it.
3. **Enter** applies, **Esc** cancels.

## Circular pattern of components

1. Select a part and press **Circular pattern of components**.
2. The axis is the Z of the assembly at first, with **X**, **Y** and **Z** on the bar while no axis is picked; click a
   straight body edge, a cylindrical face or a datum axis to take it instead. An axis taken from a part follows it on
   an edit.
3. The box holds **Copies** and **Angle** (360 at first): the copies are spread evenly over the angle. **Enter**
   applies.

**Create clones** (ticked at first) on both patterns: every copy follows each change of the source part. Unticked,
every copy is a part of its own.

## One row instead of a handful of copies

A pattern is **one row** of the assembly timeline: the count and the pitch are edited in one place (a double-click on
the row), and a delete removes all the copies at once. Deleting one copy removes the whole pattern: the pattern leads
its place, it does not live on its own. Editing the source part changes all the copies.

## Mirrored copy

Press **Mirrored copy of a part**, pick a part or a subassembly and point at a plane — XY, XZ, YZ, a datum plane or a face. A
mirrored copy appears: a left hand out of a right one. It can be moved by its gizmo; its shape follows the source —
editing the original carries over to the reflection.

The **Create clones** tick on the bar of a new mirror: untick it and the reflection becomes a part of its own — its own sketches and
features copied from the original, and at the end of its timeline a datum plane and a mirror of the body through it.
Such a part is edited apart: an edit of the original does not reach it. A subassembly is always reflected linked.
