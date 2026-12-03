# Trim

Key **K**. Removes the extra piece of any curve — a line, an arc, a circle, an ellipse, an arc of an ellipse, a spline — up to
the nearest intersections.

![Before and after: a click on the tail right of the crossing removes exactly that tail.](img/sketch-trim/)

Click a segment and exactly the part between the intersections with its neighbours disappears.
**Drag the cursor** and everything it passes through is trimmed: that is the fastest way to clean up
a mesh of lines.

## What it is for

This is how outlines are built “from layout”: first draw crossing lines and circles without caring
about the boundaries, then trim away the extra. It is faster than aiming each segment exactly from
corner to corner.

## About constraints

The piece that stays keeps its constraints. A new end at a crossing is held on the curve that cut it, the constraints
of the cut-away end move to the new end, and the two pieces of a line cut in the middle stay on one straight line. A
curve with no crossing is deleted whole; trimming a side of a rectangle or another figure breaks the figure into
separate curves. The status line counts what went: "Segments trimmed: N".
