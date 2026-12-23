# Pocket

A pocket clears the material inside a face of a part down to its depth, level by level, the cutter running round the
islands that stand up in it.

## Clearing a pocket

![Clear pocket in hand on the block with a hole on its setup: the rings of the pocket over the whole face, its cuts in blue and its moves through the air dashed yellow, the arrow of the depth down at the top with its field, the cutter, the step down and the stepover in the box.](img/machining-pocket.png)

1. Make a setup of the part (**Set up**).
2. Select the flat floor of the pocket on the part on the table - its outer edge is the wall of the pocket, what stands
   up on it are the islands the cutter runs round, and it passes over the holes - the edges that close round the pocket
   and round the islands in it, or a region of a sketch, and press **Clear pocket** on the bar. With nothing selected,
   press **Clear pocket** and click what to clear.

One click takes a window or a recess: click any edge of its rim, any of its walls, or the empty middle of a window that
goes through, and the whole rim is taken, the depth going down to the highest place of the floor, or through the part
where the window goes through. The cutter runs round a boss that stands in the recess. Hold Shift and click the next
window: one pocket clears them all, no deeper than the shallowest. The windows can be of several parts of one setup when
their rims lie at one height; the parts are cleared in the order you clicked them.

Where the floor of a recess lies at several heights, or a boss stands against its very wall, a pocket taken by the rim
stops at the highest of them. To clear a lower place, click its own floor; to clear every height at once, take **Clear
flat areas**.

On a part with no level face - a cylinder laid on its side - click its round side or its end: the pocket takes the
outline of the whole part seen from above, and the depth goes at first to the top of the part. Type a greater depth to
cut a flat on the part: a message says how deep the cutter goes into it.

The sketches of the parts brought in are seen on the parts on the table. A click inside a region of a sketch takes it
with all that is drawn in it: the contours inside are islands the cutter runs round. A click on a text takes all its
letters. When the sketch changes, the row of the pocket is marked: open its menu and press **Take the contour again**.

![Clear pocket in hand on a sketch drawn on the top of a block: the rings of the pocket between the rectangle and the circle standing in it as an island.](img/machining-pocket-sketch.png)

The path of the cutter is drawn at once: rings inside the walls and round the islands, from the middle out, at every
level; the cuts in blue, the moves through the air in dashed yellow, the plunges in red. The **Depth** stands at the
arrow down at the floor: it counts from the top of the stock and starts down to the floor itself, from an edge or a wall
to the floor under it, on a sheet from a sketch halfway through it. Type another depth, or drag the arrow. Change the
margins of the setup later, and the floor stays at its place in the part: the depth is counted anew. Type the **Cutter
diameter**, the **Step down** of a level and the **Stepover** between the rings in the box beside it; the step starts at
half the cutter, at most the length of its flutes, the stepover at 0.4 of the flat of its tip.

**Clearing** in the section **Passes** chooses how the cutter takes the material. **Rings** runs the rings from the
middle out, as above. **Adaptive** walks the cutter through the material so that its arc in the material is nowhere
more than the load asked: it goes down by the **Into the material** chosen round a circle at the place of most room,
takes the material pass after pass, goes from one pass to the next over the floor it has cleared or over the stock,
and runs round the walls and the islands last. The field **Stepover** is then called **Optimal load**: the widest the
cutter takes from the side. The load on the cutter stays even, so the **Step down** can be the whole of its flutes.

**What is cut** in the same section: **All of it** clears the whole pocket; **Only what is left** takes the cutter only
where the operations above it in the **Work plan** of the same setup left material. So a small cutter takes only the
corners and the narrow places after a large one:

1. Clear the pocket with the large cutter and press Enter.
2. Select the same floor, press **Clear pocket** and choose a smaller cutter on the bar.
3. Under **What is cut** choose **Only what is left**: the path stays in the corners and where the large cutter did not
   get in.

Change the operation above, move it or leave it out of the work, and the path of the rest is computed again. A finishing
pass, leads, compensation other than **In computer** and relieved corners do not work with the rest.

**Stock to leave** is what stays on the walls and round the islands; a number below 0 cuts past them.
**Finishing pass** on the bar: the rings by the step down leave the thickness typed in the box, and one last ring at
the full depth takes it along the walls and round the islands, so the steps leave no marks. Where the cutter could not
get in before, it goes down by the steps. **Round windows** on
the bar takes the cutter round the holes going down from the floor of the pocket, as round islands; off, it passes over
them. **Conventional** on the bar turns the cut round: for a machine with play in its drives.

Type the **Feed** along the cut, the **Plunge feed** down into the material, both in mm/min, and the **Spindle speed**
in turns per minute in the same box. The cutter passes from ring to ring over the floor it has cleared without rising.

**Entry and exit** is a folded section of the box: press its title to open it. **Into the material** chooses how the
cutter goes down to each level: **On a ramp** along the innermost ring at the **Entry angle**, **On a helix** of the
radius typed, or **Straight down** - for a cutter that cuts with its end, or over a hole already there. **Relieve inner
corners** runs the cutter into every inner corner, so a part with square corners fits into the pocket; corners sharper
than 30° are not relieved.

The **Lead-in** and the **Lead-out** in the same section say how the cutter comes onto the last ring, the one along the
walls and round the islands, and how it leaves it: **None** - straight across from the ring beside it (an adaptive
clearing with a finishing pass comes onto that pass by a short arc even so, to leave no mark), **Straight** with a length, or **Arc** with a radius. An arc leaves no mark on the wall where the ring begins and ends. The leads run over
the cleared floor on the side away from the wall, and the program chooses the place of the ring itself - one where they
touch no wall and no island.

**Compensation**, under the leads, says who moves the cutter off the walls by its radius: **In computer**, **In
control**, **Wear** or **Inverse wear**, the same as in a contour. It goes on along the lead-in and off along the
lead-out, so both are needed; the rings inside the pocket are always computed in the program.

**Between levels**, in the same section, says what the cutter does when a level is cleared: **Lift** rises to the
retract height and comes down again at the start of the next level; **Stay down** goes back over the floor it has
cleared to where the level began and goes down to the next one from there, by **Into the material**. The cutter still
rises where it cannot go back over a cleared floor: between pockets apart, where the rings of a level part round an
island, and in **Adaptive** clearing where no way leads back to the circle it went down round, neither straight nor along
an island. In a pocket one ring wide with a lead the cutter rises at every level too.

A number you have not typed is offered by the program, from the material of the setup and the machine and from the
cutter. Clear a number of your own, and the one offered comes back.

The cutter, its feeds and its speed stand in the box under **Tool**, the steps under **Passes**: press a title to fold
its section away or open it.

The **Setup** on the bar is the one the pocket goes into: the active one at first; a pocket opened again stays in its
own. Choose the **Tool** on the bar: **By the diameter typed** makes a fresh one of the diameter in the box; a tool of
the table of the document (**T1**, **T2**) cuts with it as it is; a cutter of a library is copied into the table under
the next number. A tool that does not cut what the operation asks is not listed. A flat end mill and a bull nose cut the
floor of a pocket; a ball would leave it in ridges and is not listed.

Press Enter to add the pocket to the setup chosen, as one step: **Undo** takes it back. Esc leaves without adding
it. A double click on the row of the pocket in the **Work plan** opens **Clear pocket** on it again.

## When it did not work

- **"The cutter goes ... into the part".** The part stands higher than the bottom under the cutter: the face selected,
  or the floor of a pocket whose edge is selected. Type the depth the message names. To cut the part out of the stock,
  take **Cut contour** outside; to make a pocket in the part, select its edges or its floor.
- **"... there is no stock over it to take away".** The top of the part is the top of the stock, so there is nothing to
  clear over it. Select the edges or the floor of a pocket of the part, or give the stock a margin over the top in the
  setup.
- **"The setup chosen does not hold this part".** The setup on the bar is of other parts: choose one of this part.
- **"The part has no setup".** Make a setup of the part first (**Set up**), then clear the pocket.
- **"The contour is open".** The ends of the line of the sketch do not meet: close it in the sketch, or take **Cut
  slot**.
- **"Missed: click a face, an edge or a contour of a sketch".** The click was on empty space. Click the part or a region
  of a sketch, or press Esc.
- **"The contours cross each other".** Select them one at a time and make a pocket for each.
- **"Take either a sketch or the part itself for one operation".** Take the faces and edges, or the sketch, out of what
  is selected.
- **"The curves lie in two sketches".** Make a pocket for each sketch of the part.
- **"Each part is cleared to its own depth..."** The parts selected are of different thickness or height. Leave the
  depth as it is, or type one: then all of them are cleared to one level.
- **"... cuts this place out through the stock earlier and leaves no tabs".** An operation higher in the plan has cut
  this part out already, and nothing holds it. Drag the pocket in the **Work plan** above that one, or give that one
  **Tabs**.
- **"The contour does not close".** The edges selected leave a gap: select every edge round the pocket, or the floor.
- **"The helix of radius ... does not fit in the pocket".** Type a smaller radius, or choose **On a ramp**.
- **"The lead does not fit beside the walls of the pocket".** The walls stand too close: type a shorter length or a
  smaller radius, or choose **None**.
- **"Cutter compensation goes on along the lead-in and off along the lead-out".** Choose a straight or arc lead-in and
  lead-out, or **In computer** for **Compensation**.
- **"Cutter compensation cannot cut relieved inner corners".** Switch **Relieve inner corners** off, or choose **In
  computer**.
- **"The control cannot offset the walls of the pocket ...".** An inner corner or arc of the pocket is tighter than the
  cutter. Take a smaller cutter, or choose **In computer**.
- **"The contour does not lie level in the setup".** The edges selected stand up on the table: a pocket is cleared at
  levels. Select edges or a face parallel to the table, or the round side of the part - the pocket then takes the outline
  of the whole part.
- **"A stepover ... leaves ridges between the rings".** Type a stepover of at most what the message names: half the flat
  of the tip of the cutter.
- **"The pocket has no room for the cutter to go down round a circle ...".** The pocket is too narrow for an adaptive
  clearing to go down in: choose **Rings**.
- **"An adaptive clearing would take more than ... steps".** Type a larger optimal load.
- **"The tip of the cutter is rounded: it leaves a foot ...".** The pocket goes through the part with a bull nose. Set
  the **Depth** the message names, or take a cutter with a flat tip.
- **"The operations before left nothing here to cut".** The operations above it in the **Work plan** have taken all
  that this cutter gets to. Take a smaller cutter, type a greater **Depth**, or delete the pocket from the plan.
- **"An operation before this one in the setup has no path...".** Open it by a double click and mend it, or leave it out
  of the work.
- **"The stock is counted in cells of ...".** The stock is too large for so thin a cutter: take one of at least the size
  named, or choose **All of it**.
- **The path is not drawn and a message at the tool says why.** The cutter is too big for the pocket, or the depth runs
  past its flutes: type a smaller cutter or a smaller depth. Enter adds nothing while the path is refused.
