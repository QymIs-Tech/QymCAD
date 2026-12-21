# Slot

A slot is cut along a line, as wide as the cutter or wider, pass by pass down to its depth: a groove, a cut across a
sheet, a channel along an edge.

## Cutting a slot

![Cut slot in hand on the block with a line of a sketch on its top, on its setup: the path along the line in blue, the arrow of the depth with its field, the cutter and the step in the box.](img/machining-slot.png)

1. Make a setup of the part (**Set up**).
2. Press **Cut slot** on the bar and click a line of a sketch drawn on the part, an edge of the part or a region of a
   sketch. A line is taken with its whole run of lines end to end; it need not close. To take a whole sketch, open the
   part in the **Work plan** and click the row of the sketch.

The middle of the slot runs along the line. The **Slot width** is the **Cutter diameter** at first; type more, and the
cutter clears the slot on both sides of the line, ring by ring, its ends round. A slot narrower than the cutter cannot
be made: take a narrower cutter. The **Depth** stands at the arrow and counts from the top of the stock; at first the
slot goes half the cutter under the line, and to the middle of a sheet. Type the **Step down** in the box. The cutter
goes down a gentle slope there and back along the line, in a wide slot round its innermost ring; choose the **Entry
angle**, or **Straight down**, in the section **Entry and exit** of the box.
**Between levels** in the same section: **Lift** rises to the retract height after every level; **Stay down** goes on
round a closed line, and in a wide slot back over the cleared floor, and down to the next level without rising. Along
a line that does not close the cutter rises all the same.

**Cut below the bottom** takes the cutter that far under the depth: to cut a sheet through with no skin left, with a
spoil board under it. A ball and a bull nose leave the floor of the slot rounded along its sides; in a slot cut through,
the message names how far under the sheet to take them.

The feeds, the **Setup** and the **Tool** on the bar work as in **Cut contour**. Press Enter to add the slot, as one
step; a double click on its row in the **Work plan** opens it again.

## When it did not work

- **"This cutter is a ball...".** A slot wider than its cutter takes a flat tip: take such an end mill, or type the
  diameter of the cutter as the **Slot width**.
- **"A slot ... wide is narrower than its cutter ...".** Take a narrower cutter, or type a larger **Slot width**.
- **The path is not drawn and a message at the tool says why.** The depth runs past the flutes of the cutter, or the
  line does not lie level in the setup: type a smaller depth, or select a line parallel to the table.
- **"Missed: click a face, an edge or a contour of a sketch".** The click was on empty space. Click a line, or press
  Esc.
- **"The setup chosen does not hold this part".** The setup on the bar is of other parts: choose one of this part.
- **"... cuts this place out through the stock earlier and leaves no tabs".** An operation higher in the plan has cut
  this part out already, and nothing holds it. Drag the slot in the **Work plan** above it; a contour can be given
  **Tabs** instead.
