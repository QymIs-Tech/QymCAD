# Engraving

Engraving cuts along the curves of a sketch or the edges of a part at a depth below them - lines, outlines and text -
the centre of the cutter on the curve.

## Engraving a sketch

![Engrave in hand on the block with a line of a sketch on its top, on its setup: the line taken, its path drawn under it, the depth, the cutter and the step down in the box.](img/machining-engrave.png)

1. Draw the sketch on the part in the CAD: on a face, or on a plane of the part.
2. Make a setup of the part (**Set up**).
3. Press **Engrave** on the bar. The sketches of the parts brought in are seen on the parts on the table. Click a curve:
   its whole run of curves end to end is taken - a text, a region of the sketch, a face or an edge of the part. To
   take a whole sketch, all its curves and texts, open the part in the **Work plan** and click the row of the sketch.

The path is drawn at once: the cuts in blue, the moves through the air in dashed yellow. Type the **Depth** below the
curves (it starts at 0.5 mm), the **Cutter diameter** (1 mm at first) and the **Step down** (the whole depth at
first) in the box beside the curves.

**Between levels**, in the section **Entry and exit** of the box, says what the cutter does when the depth takes more than one step: **Lift** rises to
the retract height after every level; **Stay down** goes on round a closed curve and down to the next level without
rising. Along a curve that does not close the cutter rises all the same.

Type the **Feed** along the cut, the **Plunge feed** down into the material, both in mm/min, and the **Spindle speed**
in turns per minute in the same box.

A number you have not typed is offered by the program, from the material of the setup and the machine and from the
cutter. Clear a number of your own, and the one offered comes back.

The cutter, its feeds and its speed stand in the box under **Tool**, the depth under **Heights**, the step under
**Passes**: press a title to fold its section away or open it.

The **Setup** on the bar is the one the engraving goes into: the active one at first; an engraving opened again stays
in its own. Choose the **Tool** on the bar: **By the diameter typed** makes a fresh one of the diameter in the box; a
tool of the table of the document (**T1**, **T2**) cuts with it as it is; a cutter of a library is copied into the
table under the next number. A tool that does not cut what the operation asks is not listed.

Press Enter to add the engraving to the setup chosen, as one step: **Undo** takes it back. Esc leaves without
adding it. The engraving keeps the curves as they were taken: a double click on its row in the **Work plan** opens
**Engrave** on it again, and Enter takes the sketch as it stands now. When the sketch changes in the CAD, the row of
the engraving is marked: open its menu and press **Take the contour again**.

## When it did not work

- **"The setup chosen does not hold this part".** The setup on the bar is of other parts: choose one of this part.
- **"The sketch is not on a part brought in".** Bring the part the sketch is drawn on into the machining first.
- **"The part has no setup".** Make a setup of the part first (**Set up**).
- **"A construction curve is not cut".** Select a curve of the geometry.
- **"The curves do not run end to end".** The curve lies in no run: select a curve whose ends meet its neighbours.
- **"The curves lie in two sketches".** Select curves of one sketch.
- **The path is not drawn and a message at the tool says why.** The depth runs past the flutes of the cutter, or the
  sketch does not lie level in the setup: type a smaller depth, or draw the sketch on a face parallel to the table.
- **"... cuts this place out through the stock earlier and leaves no tabs".** An operation higher in the plan has cut
  this part out already, and nothing holds it. Drag the engraving in the **Work plan** above it; a contour can be given
  **Tabs** instead.
