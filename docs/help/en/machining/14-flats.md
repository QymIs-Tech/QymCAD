# Flat areas

The operation clears every level area of a part in one go, each at its own height: the top, the steps, the floors of
recesses. There is no depth to type: each area gives its own.

![Clear flat areas in hand over a part with a step and a recess: rings of the path over its top, the step and the floor of the recess, the cutter, the step down and the stepover in the box.](img/machining-flats.png)

## How to clear flat areas

1. Set the part up (**Set up**).
2. Click any face of the part on the table and press **Clear flat areas** on the bar. With nothing selected, press
   **Clear flat areas** and click the part.

Every level area open to the spindle is taken, from the highest to the lowest. The box says how many were found and how
many were left out because the part hangs over them, and the view shows the path over each. At an open edge the cutter
goes past it, so no lip is left; it keeps clear of the walls and bosses that stand over the area.

- **Only the selected** on the bar keeps the selected faces alone: click each one you need.
- **Last pass only** runs over an area once, at its height. Switch it on when another operation has already taken away
  the material over it. Off, the cutter comes down from the top of the stock by the **Step down**.
- **Stock to leave** is how much material stays on the walls around an area.
- **Cutter diameter**, **Step down**, **Stepover**, the feeds and the speed are typed in the box. The stepover goes up
  to half of the flat part of the tip.
- **Conventional** on the bar changes the way the cutter meets the material.
- **Entry and exit** holds how the cutter goes down into the material: along a slope, down a helix or straight.
- The **Lead-in** and the **Lead-out** in the same section say how the cutter comes onto the outermost ring of an area
  and leaves it: **None**, **Straight** or **Arc**. On an area with no room for them it goes straight across.
- **Between levels** in the same section: **Lift** rises to the retract height after every level of an area; **Stay
  down** goes back over the floor it has cleared and down to the next level without rising.

An area at the very top of the stock is passed over: there is nothing to take off. Round walls are read with a small
error, and the cutter keeps that much farther off them: finish a wall with a contour.

Press Enter to add the flat areas to the setup as one step: **Undo** takes them back. Esc leaves with nothing added. A
double click on the row in the **Plan** opens the operation again. Once the part is brought in again,
**Take the contour again** in the menu of the row looks for the areas on its new shape.

## If it did not work

- **"Areas too narrow for this cutter or its helix..."** The cutter does not fit into them and they stay uncut, whole or
  in part; the others are cleared. Add another operation with a narrower cutter for them, or choose another way down in
  **Entry and exit**.
- **"The part hangs beside a flat area..."** At the edge of the area the cutter would go into a ledge that begins higher
  up. Switch on **Only the selected** and take other areas, or turn the part over in another setup.
- **"Another part of the setup stands beside a flat area..."** Past the open edge of the area the cutter would go into a
  part standing next to it. Take a narrower cutter, move the parts apart, or set them up one after the other.
- **"The part hangs over the selected face."** It cannot be reached from above. Turn the part over in another setup.
- **"Select level faces open to the spindle."** With **Only the selected** on, only flat faces parallel to the table and
  looking up are taken.
- **"The part has no level areas open from above..."** This operation does not take tilted or round faces.
- **"The part has no setup..."** Set the part up first (**Set up**).
