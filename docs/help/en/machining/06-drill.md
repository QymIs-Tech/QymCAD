# Drilling

Drilling makes the round holes of a part with one cutter fed down them - a drill, a spot drill, a countersink, a tap, a
reamer or a counterbore - in one cycle, by the shortest way between them.

## Drilling holes

1. Make a setup of the part (**Set up**).
2. Select a hole of the part on the table - its wall, or the circle of its rim - and press **Drill holes** on the bar.
   With nothing selected, press **Drill holes** and click the holes one by one. Press **Same diameter** on the bar to
   take every hole of the part of the diameter selected; with a circle of a sketch selected, every circle of that
   sketch of its diameter.
3. Holes of several parts may be selected together: Enter makes a drilling for each part, each in the setup of its
   part, as one step to undo. The paths of all of them are drawn before Enter.

The path of the drill is drawn at once: the moves through the air in dashed yellow, the strokes down in red. Choose
the **Cycle** on the bar:

- **By tool and depth**, chosen at first, drills a hole of up to three diameters deep in one stroke and a deeper one in
  pecks of one diameter; a tap taps, a reamer reams, a spot drill, a countersink and a counterbore go down in one
  stroke.
- **Drill** goes down each hole in one stroke and out.
- **Drill and dwell** waits at the bottom - type the **Dwell** in seconds.
- **Peck** goes down in steps and out to clear the chips after each - type the **Peck**.
- **Chip break** goes down in steps backing off a little after each - type the **Peck**.
- **Tap** feeds a tap down at its pitch a turn, turns the spindle back at the bottom and feeds out. A controller with no
  tapping cycle of its own refuses it when the program is written. The spindle turns as the cutting speed of the tap
  asks, fewer when the machine cannot feed down that fast.
- **Ream** feeds a reamer down and out again at the feed; **Ream and dwell** waits at the bottom first.

Choose **Down to** on the bar: **The bottom of the hole**, chosen at first; **A width at the top** - a spot drill or
a countersink goes down until it is as wide at the top as typed in **Width at the top** (the hole and a chamfer of
0.2 mm about it, or the top of the countersink drawn, at first); or **To a depth** - the tip stops as deep under the
top of each hole as typed in **Depth from the top** (the deepest hole at first).

The **Drill diameter** starts at the diameter of the holes. A hole that comes out of the part is drilled 1 mm past its
bottom with the point of the drill below that. Type the **Feed** of the drill down, in mm/min, and the **Spindle
speed** in turns per minute in the same box.

Under **Heights** stands the **Plane R**: the drill comes down to it over the top of the stock at a rapid and feeds from
there, 2 mm at first. **Between holes** the drill goes up to the **Clearance height (G98)**, chosen at first, or to the
**Plane R (G99)**: faster, but nothing may stand higher than it between the holes, neither a clamp nor the part. Every new
drilling starts with the clearance height again.

A number you have not typed is offered by the program, from the material of the setup and the machine and from the
cutter. Clear a number of your own, and the one offered comes back.

The drill, its feed and its speed stand in the box under **Tool**, the peck and the dwell under **Passes**: press a
title to fold its section away or open it.

The **Setup** on the bar is the one the drilling goes into: the active one at first; a drilling opened again stays in
its own. Choose the **Tool** on the bar: **By the diameter typed** makes a fresh one of the diameter in the box; a
tool of the table of the document (**T1**, **T2**) cuts with it as it is; a cutter of a library is copied into the
table under the next number. A tool of another kind than one fed down a hole is not listed; a drill wider than the
holes, and a tap whose hole is not drilled for it, are refused at Enter. To make a tap, a reamer or a counterbore,
choose it from a library.

Press Enter to add the drilling to the setup chosen, as one step: **Undo** takes it back. Esc leaves without
adding it. A double click on its row in the **Work plan** opens **Drill holes** on it again.

## Drilling at points of a sketch

Draw a sketch on the part in the CAD - on its top, over it or under it - with points and circles where the holes go.
In the Machining, select a point or a circle of the sketch on the part, or the row of the sketch to take every lone
point and every circle of it, and press **Drill holes**. A circle is drilled at its diameter, a point at the diameter
of the drill. Each hole goes through the whole part under it, 1 mm past its bottom; choose **To a depth** and type
the **Depth from the top** to stop sooner.

When the sketch changes in the CAD, or the part grows under a point, the row of the drilling warns: press **Take the
holes again** in its menu. **Bore** and **Mill a thread** take circles of a sketch the same way.

## Finding every hole

![Find holes in hand on the block with holes of two diameters on its setup: the holes drilled from the top counted by diameter, the hole into the front left out, said under the bar.](img/machining-drill.png)

Select a part on the table and press **Find holes** on the bar. The **Setup** on the bar is the one whose top the
holes are found from and whose drillings they become: the active one at first. Every hole of the part that is drilled
from the top of its setup is found, grouped by diameter - each group said with its diameter and how many holes it
holds - and its path drawn. The holes that cannot be drilled from the top (aside, opening below, with a round floor)
are counted. The rounded corners of pockets, the ends of slots, round notches in an edge and bores with flats are not
taken: a drill would cut away too much. A hole whose top sits on the flat floor of a wider one is drilled, and the wider
one is made with a counterbore; the countersunk holes are countersunk after them, to the top of the countersink. Press
Enter to add a drilling for each diameter, as one step.

## When it did not work

- **"The setup chosen does not hold this part".** The setup on the bar is of other parts: choose one of this part.
- **"The part has no setup".** Make a setup of the part first (**Set up**), then drill.
- **"Missed: click a hole of a part on the table".** The click was on empty space. Click a hole, or press Esc.
- **"What is selected is no hole drilled from the top of the setup".** The face or edge is no round hole, or the hole
  opens only below or runs aside. Select the wall or the rim of a hole that opens on the top.
- **"The sketch does not lie parallel to the table in this setup".** Draw the points on a sketch parallel to the
  table, or choose a setup that stands it level.
- **"Nothing of the part stands under a point of the sketch".** The point lies beside the part: move it over the part.
- **"A hole stands at a point or at a whole circle".** An arc, a line, a text or a contour is selected: select points,
  circles or the sketch.
- **"Take either a sketch or the part itself for one operation".** Holes of the part and points of a sketch are
  selected together: drill them in two drillings.
- **"The holes are of two diameters".** One drill makes one diameter: select holes of one diameter.
- **"The drill ... is wider than the hole ...".** Type a smaller **Drill diameter**.
- **"A tap of ... does not go into a hole of ...".** The hole is not drilled for the thread of the tap: choose the tap of
  the hole, or drill the hole for it first.
- **"A tap of ... pitch goes down that much a turn".** Even at the slowest turns of the spindle the tap would be fed
  faster than the machine feeds down. Mill the thread with a thread mill, or choose a machine with slower turns.
- **"This cycle does not suit the tool".** A drill does not tap, a tap does not peck: choose the cycle of the cutter,
  or **By tool and depth**.
- **"... cut with a cone".** **A width at the top** is cut by a spot drill or a countersink: choose one, or **The
  bottom of the hole**.
- **"A depth of ... runs past the flutes ...".** The flutes of the drill end before the bottom of the hole: choose a
  longer drill of a library.
- **"The part has no hole to drill from the top of this setup".** Its holes run aside or open only below: make a
  setup that stands them upright, the part turned on the table.
- **"... cuts this place out through the stock earlier and leaves no tabs".** An operation higher in the plan has cut
  this part out already, and nothing holds it. Drag the drilling in the **Work plan** above it; a contour can be given
  **Tabs** instead.
