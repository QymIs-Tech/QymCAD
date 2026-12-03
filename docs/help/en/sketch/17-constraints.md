# Sketch constraints

![A rectangle and a circle with constraint glyphs: the green squares are horizontals and verticals added automatically.](img/sketch-constraints.png)

The constraint buttons stand on the bar of tools, in the "Constr" group; the bar of the tool also lists all twelve
constraints to switch between. A constraint is a rule between elements of the
sketch: a line is horizontal, two circles are equal, an arc touches a spline. A dimension sets a number, a constraint a
position; together they define the sketch.

## How to add a constraint

Two ways, one result:

- **Selection first.** Select what you tie with the arrow (Shift adds to the selection), press the constraint's
  button. The constraint is added at once.
- **Button first.** Press the button with nothing selected - the status line asks for the elements. Click them on the
  canvas; the constraint is added as soon as it has what it needs. Esc cancels.

A click on something the constraint does not take is refused - "What is picked does not take this constraint" - and
the picks already made stay. A selection made beforehand that does not fit is let go, and the tool waits. The tool is
put down after the constraint is added; **Keep the constraint tool in hand** in **Windows -> Settings -> Sketch**, group **Tools**,
keeps it.

## What there is

| Constraint | What to point at | What comes of it |
|---|---|---|
| Horizontal | a line, an ellipse or two points | the line (the major axis of the ellipse, the segment between the points) becomes horizontal |
| Vertical | a line, an ellipse or two points | it becomes vertical |
| Parallel | lines, or a line and an ellipse | the lines (the major axis of an ellipse) become parallel |
| Perpendicular | two lines, or a line and an ellipse | they meet at a right angle |
| Equal | lines, or circles and arcs | lines take one length; circles and arcs one radius |
| Collinear | lines | they lie on one straight line |
| Concentric | circles, arcs and ellipses, or a point and one of them | the centres coincide |
| Tangent | two curves: a line, a circle, an arc, an ellipse or a spline, but not two lines | they touch; a line short of a curve has its nearer end run on to the touch point; picked at its middle, it touches by the middle |
| Midpoint | a point and a line or an arc | the point moves to the middle of the line or the arc |
| Coincident | two points, or a point and a curve | the points meet; the point lies on the line, circle, arc, ellipse or spline |
| Fix | points and curves | the points stay where they are through any edit; a curve stays by its points, a circle by its centre and its radius |
| Symmetric | two points, two lines or two circles or arcs, and a line as the axis | they mirror each other about the axis; circles and arcs take one radius |

## Where they show

Every constraint is drawn as a mark beside its geometry and as a row in the list of constraints on the right. A click
on the mark selects the constraint, Delete removes it. The degrees of freedom at the bottom of the window say how much
is left to define.

## If a constraint is not added

- **It argues with others.** The program lights the conflict red: remove the extra constraint or dimension.
- **It is redundant.** If the same is already set by other constraints, the program says "The constraint already
  holds — nothing is added".
- **The wrong things are selected.** Read the status line: it names what this constraint takes.
