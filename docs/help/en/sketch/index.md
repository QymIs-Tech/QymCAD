# Sketch: an overview

A sketch is the flat drawing the geometry of a part stands on. You draw an outline, give it constraints and
dimensions, then turn it into a body: extrude, revolve, sweep. The sheet of a sketch is always flat: you move and
zoom it, but do not turn it in space.

![A rectangle and a circle with constraint glyphs: the green squares are horizontals and verticals added automatically.](img/sketch-constraints.png)

## How to start and finish

**New sketch** (key **K**), then a click on a plane, a datum plane or a face of the part. On a face the sketch
stands as the face is seen from outside: X to the right, Y up. **Turn view** on the bar above (and in the **View** menu)
turns the sheet a quarter counter-clockwise each press; only the view turns, the coordinates stay. **Finish** in the bar
above leaves the sketch; a sketch you have just finished stays selected — the next part tool (**Extrude**, **Revolve**)
takes it at once. The lines and points picked inside the sketch are let go. A new sketch left with nothing drawn in it
is not kept: it does not stay in the tree as an empty sketch. **Esc** leaves such a sketch too.

## The main rule: a sketch must be defined

The properties of the sketch on the right show how many **degrees of freedom** are left: "N constraint(s)/
dimension(s) short — the yellow points can still move". While there are more than zero, the sketch "floats": it looks right, but may
move at the first edit. A defined sketch behaves predictably: change a dimension — exactly what it sets changes.

## What it is made of

- **Entities** — lines, circles, arcs, ellipses, splines, text.
- **Constraints** — rules between them: horizontal, vertical, coincident, parallel, perpendicular, equal, tangent,
  symmetric, point on a line, point on a circle.
- **Dimensions** — constraints with a number: a length, an angle, a radius, a diameter. The number can be a
  **formula**.

## How you draw

A tool is turned on with a button on the bar of tools or a key and stays in hand: you can draw several lines in a
row. Every drawing tool has two ticks on its bar: **Constr.** draws construction geometry, **No ties** puts points down
without tying them to what they land on. **Esc**
puts the tool down. **Text** puts itself down as soon as the label is placed. If an icon is unclear, rest the pointer on it — the hint names it and its key.

**Auto constraints** (a switch on the path bar above) add the obvious by themselves: draw a nearly horizontal line —
get a horizontal. If one is wrong, delete it in the list of constraints on the right: hover a row — the constraint
lights up, **Del** deletes it.

## Construction geometry

Key **X** with nothing selected toggles construction mode (the **Constr.** tick of the drawing tools); with curves
selected it turns them into construction or back. Construction lines are dashed, stay out of the body's profile and serve as supports —
centrelines, diagonals, circles for patterns.

## What stands around the sketch

The path bar above holds **Snap** (with the grid step), **Auto constraints** and three switches that say what stands
around an open sketch; **Constr.** stands on the command bar while no tool is in hand:

- **Show bodies** (on at first) — the bodies of this part behind the sheet. Turn it off when they are in the way of
  the drawing; the parts around stay as **In context** says.
- **In context** — the other parts of the assembly around this part, drawn see-through, so their edges and faces can be
  seen and projected.
- **Show sketches** (off at first) — every other sketch, of this part and of the parts around, as their own ticks in
  the tree say. Off, only the open sketch stands.

**Show constraints** in the panel of the sketch shows or hides the glyphs of the constraints; **Show dimensions** shows
or hides the dimensions. Hidden, a glyph or a dimension still shows at the geometry under the pointer or selected, and
in a conflict.

If a face or another part is not seen: turn on **In context** for another part, **Show bodies** for this one; the tick
of a part in the tree hides it whatever the switches say.

## The buttons of the bar

Which buttons stand on the bar of this workbench and in what order is set in **Windows -> Settings -> Panels**, under
**Buttons of the bar**: open the fold of the Sketch, drag a row up or down to move its button, press **In "More"** to take it off the bar.
**Restore the standard buttons** brings the usual set back. More in [The layout of the panels](general/15-layout).

![The buttons of the bar of the sketch in its section of the settings.](img/bar-buttons-sketch.png)
