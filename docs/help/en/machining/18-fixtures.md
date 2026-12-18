# Clamps and the holder

Clamps, vise jaws, blocks and bolts hold the stock on the table. Put them in the setup and every operation is checked
against them: the cutter, its shank and its holder must not touch a clamp, and the shank and the holder must not touch
the part. A move that touches is drawn in a bright colour over the path, the row of the operation in the **Work plan**
is marked, and the simulation stops there.

![The tool Clamp in hand: a strap clamp and its bolt drawn beside the stock on the table, its box with the length, width and height, the bolt, the move and the turn.](img/machining-fixture.png)

## How to put a clamp

1. Make a setup of the part (**Set up**).
2. Press **Clamp** on the bar. A block stands beside the stock at once.
3. Choose its kind on the bar: **Strap**, **Vise jaw**, **Block**, **Bolt** or **Body**. A strap lies on the stock,
   the others stand on the table.
4. Click the top of the stock or the table where the clamp stands, or move it with the two arrows and turn it with the
   ring in its middle.
5. Type the length, the width and the height in the fields at the clamp; a strap and a bolt also have the diameter and
   the height of the bolt.
6. Press Enter. Esc puts the tool down and changes nothing.

A clamp drawn in the CAD (a vise, a fixture plate): bring its body in with **Bring part in**, choose **Body** on the bar
of **Clamp** and click the copy of that body.

To change a clamp, double-click its row under its setup in the Work plan. To remove it, select the row and press
Delete.

## The holder and how far the cutter stands out

The shank and the holder are checked when the card of the cutter in the **Tools** panel has:

- **Out of the collet**: how far the cutter stands out of the holder;
- **Holder diameter** and **Holder height**: the nut or the body of the chuck under the spindle.

Without **Out of the collet** only the cutter itself is checked; without the holder the cutter and its shank are.

## What the marks mean

- **The holder strikes the part** (or the material): the cutter stands out too little for this depth. Set a larger
  **Out of the collet** on the card of the cutter, or take a smaller holder.
- **The shank rubs the part** (or the material): the cut is deeper than the flutes are long. Take a cutter with longer
  flutes, or make the operation less deep.
- **The cutter cuts into a clamp**: move the clamp, or change the contour or the area of the operation.
- **A rapid move goes through a clamp**: raise the clearance height of the operation, or move the clamp.
- **The holder strikes a clamp**: move the clamp, or let the cutter stand farther out.

## When it did not work

- **"The clamp stands inside the stock"**: a jaw, a block or a bolt stands on the table beside the stock. Move it out
  of the stock, or choose **Strap** to lay it on the stock.
- **"This part is machined in a setup"**: a part that is cut cannot be a clamp. Bring the clamp body in on its own.
- **"This part holds the stock as a clamp"**: remove the clamp of that body before the part.
- **Nothing is marked, but the holder hits on the machine**: check **Out of the collet** and the holder on the card of
  the cutter: they must be those in the spindle.
