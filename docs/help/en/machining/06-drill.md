# Drilling

Drilling makes the round holes of a part with one drill, in one cycle, by the shortest way between them.

## Drilling holes

1. Make a setup of the part (**Set up**).
2. Select a hole of the part on the table - its wall, or the circle of its rim - and press **Drill holes** on the bar.
   With nothing selected, press **Drill holes** and click the holes one by one. Press **Same diameter** on the bar to
   take every hole of the part of the diameter selected.

The path of the drill is drawn at once: the moves through the air in dashed yellow, the strokes down in red. Choose
the **Cycle** on the bar:

- **By depth**, chosen at first, drills a hole of up to three diameters deep in one stroke and a deeper one in pecks
  of one diameter.
- **Drill** goes down each hole in one stroke and out.
- **Drill and dwell** waits at the bottom - type the **Dwell** in seconds.
- **Peck** goes down in steps and out to clear the chips after each - type the **Peck**.
- **Chip break** goes down in steps backing off a little after each - type the **Peck**.

The **Drill diameter** starts at the diameter of the holes. A hole that comes out of the part is drilled 1 mm past its
bottom with the point of the drill below that. Type the **Feed** of the drill down, in mm/min, and the **Spindle
speed** in turns per minute in the same box. Between the holes the drill comes down fast to 2 mm over the stock and
feeds from there.

A number you have not typed is offered by the program, from the material of the setup and the machine and from the
cutter. Clear a number of your own, and the one offered comes back.

The drill, its feed and its speed stand in the box under **Tool**, the peck and the dwell under **Passes**: press a
title to fold its section away or open it.

The **Setup** on the bar is the one the drilling goes into: the active one at first; a drilling opened again stays in
its own. Choose the **Tool** on the bar: **By the diameter typed** makes a fresh one of the diameter in the box; a
tool of the table of the document (**T1**, **T2**) cuts with it as it is; a cutter of a library is copied into the
table under the next number. A tool of another kind than a drill is not listed; a drill wider than the holes is
refused at Enter.

Press Enter to add the drilling to the setup chosen, as one step: **Undo** takes it back. Esc leaves without
adding it. A double click on its row in the **Work plan** opens **Drill holes** on it again.

## Finding every hole

![Find holes in hand on the block with holes of two diameters on its setup: the holes drilled from the top counted by diameter, the hole into the front left out, said under the bar.](img/machining-drill.png)

Select a part on the table and press **Find holes** on the bar. The **Setup** on the bar is the one whose top the
holes are found from and whose drillings they become: the active one at first. Every hole of the part that is drilled
from the top of its setup is found, grouped by diameter - each group said with its diameter and how many holes it
holds - and its path drawn. The holes that cannot be drilled from the top (aside, opening below, with a round floor)
are counted. The rounded corners of pockets, the ends of slots, round notches in an edge and bores with flats are not
taken: a drill would cut away too much. Press Enter to add a drilling for each diameter, as one step.

## When it did not work

- **"The setup chosen does not hold this part".** The setup on the bar is of other parts: choose one of this part.
- **"The part has no setup".** Make a setup of the part first (**Set up**), then drill.
- **"Missed: click a hole of a part on the table".** The click was on empty space. Click a hole, or press Esc.
- **"What is selected is no hole drilled from the top of the setup".** The face or edge is no round hole, or the hole
  opens only below or runs aside. Select the wall or the rim of a hole that opens on the top.
- **"The holes are of two diameters".** One drill makes one diameter: select holes of one diameter.
- **"The drill ... is wider than the hole ...".** Type a smaller **Drill diameter**.
- **"A depth of ... runs past the flutes ...".** The flutes of the drill end before the bottom of the hole: choose a
  longer drill of a library.
- **"The part has no hole to drill from the top of this setup".** Its holes run aside or open only below: make a
  setup that stands them upright, the part turned on the table.
- **"... cuts this place out through the stock earlier and leaves no tabs".** An operation higher in the plan has cut
  this part out already, and nothing holds it. Drag the drilling in the **Work plan** above it; a contour can be given
  **Tabs** instead.
