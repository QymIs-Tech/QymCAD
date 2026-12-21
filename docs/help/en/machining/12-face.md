# Facing

A facing takes the whole top of the stock off down to the face selected: a flat plane everything else is measured from.

## Facing the stock

![Face in hand on the block on its setup: the rows over the whole stock and past its edges, the cuts in blue and the moves through the air dashed yellow, the arrow of the depth down at the top with its field, the cutter, the step down and the stepover in the box.](img/machining-face.png)

1. Make a setup of the part (**Set up**) and give the stock a margin over the top: that is what is taken off.
2. Select the flat top of the part on the table and press **Face** on the bar. With nothing selected, press **Face** and
   click the face to go down to.
3. A part with no flat top - a cylinder laid on its side - has no face to go down to: click any face of it, the round
   side or an end standing up, and the stock is taken off down to the top of the part.

The whole stock of the setup is taken off, not the face alone: the face says how high to stop; a part with no flat top
stops it at its own top, and the **Depth** is at first the stock left over the top. A depth past that margin cuts a
flat into the part itself: the box says how deep the cutter goes into the part, and **Simulate** shows the flat with no
fault. With several parts in the setup the
top goes over all of them at once; a part standing higher than the face selected is cut too, and a message
says how deep.

The rows run along the longer side of the stock. The cutter comes down and turns round past its edge, so leave room
round the stock: the diameter of the cutter and the **Run past the edge**. Keep the clamps out of there.

- The **Depth** stands at the arrow down and counts from the top of the stock; it starts down to the face selected.
- Type the **Cutter diameter**, the **Step down** and the **Stepover** between the rows in the box beside it. The
  stepover starts at 0.7 of the flat of the tip of the cutter and goes up to its whole width: the diameter of a flat end
  mill, less of a bull nose.
- The **Feed**, the **Plunge feed** and the **Spindle speed** stand there too. A number you have not typed is offered by
  the program, from the material of the setup and the machine and from the cutter.
- **Run past the edge**, in the section **Entry and exit** of the box, is how far the cutter runs past the edge of the
  stock at the end of a row; it starts at 2 mm.
- **Between levels**, in the same section: **Lift** rises to the retract height after a level and comes down again
  past the edge of the stock; **Stay down** goes back over the level just cut to the start of the first row, past the
  edge of the stock, and down there to the next level.
- **One way** on the bar runs every row the same way, lifting the cutter between them: a cleaner surface, a longer path.
  Off, the cutter goes there and back without rising.

Press Enter to add the facing to the setup as one step: **Undo** takes it back. Esc leaves without adding it. A double
click on the row of the facing in the **Work plan** opens **Face** on it again. A facing usually goes first: drag its
row above the others.

## When it did not work

- **"The bottom ... does not stand below the top ...".** The top of the part is the top of the stock: there is nothing
  to take off. Give the stock a margin over the top in the setup, or type a depth.
- **"The cutter goes ... into the part".** The face selected lies lower than the top of this part or of one beside it,
  and a facing takes off all that stands over it. Type the depth the message names; to clear a step or a recess take
  **Clear pocket**.
- **"A stepover ... leaves strips between the rows".** Type a stepover of at most what the message names: the
  width of the flat of the tip of the cutter.
- **"The part has no setup".** Make a setup of the part first (**Set up**).
- **"The contour does not lie level in the setup".** Select a flat face parallel to the table. An edge or a wall stands
  for its upper edge.
- **"... cuts this place out through the stock earlier and leaves no tabs".** An operation higher in the plan has cut
  this part out already, and nothing holds it. Drag the facing in the **Work plan** above it; a contour can be given
  **Tabs** instead.
