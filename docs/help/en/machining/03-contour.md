# Contour

A contour cuts round the outline of a part, or round a hole in it, pass by pass down to its depth.

## Cutting a contour

![Cut contour in hand on the block on its setup: the path round the top of the block, its cuts in blue and its moves through the air dashed yellow, the arrow of the depth down at the contour with its field, the cutter and the step in the box.](img/machining-contour.png)

1. Make a setup of the part (**Set up**).
2. Select the top face of the part on the table - its outer edge is the contour - any edge of that outline or a wall
   under it, or a line or a region of a sketch drawn on the part, and press **Cut contour** on the bar. With nothing selected, press
   **Cut contour** and click what to cut along.

One edge or one wall is enough: the whole outline it stands on is taken - the outer one, or the rim of a window - and
the depth goes at once to the shelf under it, or to the bottom of the part. To cut a window out, tick **Inside** too.

One contour can run round several parts of a setup: select the top of each part, holding Shift for every one after
the first. The parts are cut in the order you clicked them, all at one height, and must stand in one setup.

Where another contour stands inside the one taken - a hole inside the outer edge - both are edges of one part: the hole
is cut first and on the other side, so the part stays whole.

## A contour along a sketch

The sketches of the parts brought in are seen on the parts on the table. A click on a line takes the whole closed run it
lies in, a click inside a region its outer edge, a click on a text all its letters. To take a whole sketch, open the
part in the **Work plan** and click the row of the sketch. The tick of that row hides the sketch and shows it again, a
double click opens it.

A line of a sketch that does not close is cut beside. The path drawn shows the side: tick or untick **Inside** to bring
the cutter over to the other one. To cut along the line itself, take **Cut slot**.

The contour keeps the lines as they were taken. When the sketch changes, the row of the contour is marked: open its menu
and press **Take the contour again**.

## Depth, cutter and setup

The path of the cutter is drawn at once: the cuts in blue, the moves through the air in dashed yellow, the leads out of
a pass in green, the plunges and the slopes down in red. The **Depth** stands at the arrow down at the contour: it
counts from the top of the stock and starts down to the face selected, from an edge or a wall
down to the shelf under it, on a sheet from a sketch down to its far side.
Type another depth, or drag the arrow. Change the margins of the setup later, and the bottom of the cut stays at its
place in the part: the depth is counted anew. Type the **Cutter diameter** and the **Step down** of a pass in the box
beside it; the step starts at half the cutter. Tick **Inside** on the bar to cut inside the contour - a hole, the wall
of a pocket.

Type the **Feed** along the cut, the **Plunge feed** down into the material, both in mm/min, and the **Spindle speed**
in turns per minute in the same box. The cutter does not sink straight down: it goes down a gentle slope along the
path, lap after lap, to each level.

A number you have not typed is offered by the program, from the material and the machine of the setup and from the
cutter. Clear a number of your own, and the one offered comes back.

The cutter, its feeds and its speed stand in the box under **Tool**, the step under **Passes**: press a title to fold
its section away or open it.

The **Setup** on the bar is the one the contour goes into: the active one at first; a contour opened again stays in its
own. Choose the **Tool** on the bar: **By the diameter typed** makes a fresh one of the diameter in the box; a tool of
the table of the document (**T1**, **T2**) cuts with it as it is; a cutter of a library is copied into the table under
the next number. A tool that does not cut what the operation asks is not listed.

Press Enter to add the contour to the setup chosen, as one step: **Undo** takes it back. Esc leaves without
adding it. The cutter you typed comes back the next time.

## Stock, finishing pass and leads

- **Stock to leave** is what stays on the walls for another operation, or for sanding. A number below 0 cuts past the
  contour: a part a little smaller, a hole a little larger.
- **Finishing pass** on the bar: the passes of the step down leave the thickness typed beside it, and one last pass at
  the full depth takes it, so the steps leave no marks on the walls. Where the passes before could not get in, it goes
  down by the steps too.
- **Cut below the bottom** takes the cutter that far under the depth. Use it to cut a part through with no skin left
  under it - with a spoil board under the part: the cutter goes into what lies there.
- **Lead-out radius** is the arc the cutter leaves a pass by; 0 takes it straight up.
- **Conventional** on the bar turns the cut round, the teeth entering at the thin side of the chip. Off, the cutter
  climbs: a cleaner wall on a machine with no play in its drives.

## Tabs

A part cut through comes loose from its stock and gets under the cutter. Tick **Tabs** on the bar to leave a few places
along the contour where the cutter does not reach the bottom. Type **Tabs along each loop**, the **Tab width** and the
**Tab height** in the box: four of 6 mm, 1.5 mm high, at first. They stand evenly along the contour, and the width is
the width of the material left: the diameter of the cutter is counted in, and a tab at a corner is never narrower. A
hole that does not hold so many has fewer, or none. Cut the tabs away with a knife or a saw after.

Tabs that take more than half of the longest contour, or stand as high as the cut is deep, leave the path not drawn, and
a message says what to change.

## When it did not work

- **"The cutter goes ... into the part".** The part stands higher than the bottom where the cutter runs: the shelf round
  a boss, a rail or a rounding beside the outline, or, with **Inside** on, the face selected. Type the depth the message
  names, or select a contour farther from what stands in the way.
- **"The setup chosen does not hold this part".** The setup on the bar is of other parts: choose one of this part.
- **"The part has no setup".** Make a setup of the part first (**Set up**), then cut the contour.
- **"Missed: click a face, an edge or a contour of a sketch".** The click was on empty space. Click the part or a line
  of a sketch, or press Esc.
- **"The contour does not close".** No whole outline was found by the edges selected: select the face, or every edge round
  the outline.
- **"The contours cross each other".** Select them one at a time and make a contour for each.
- **"The chains lie at two heights of the setup".** The tops selected stand at different heights: make a contour for
  each height.
- **"The contour does not lie level in the setup".** The face or the edges stand up on the table: a contour is cut at
  one level. Select a face parallel to the table.
- **The path is not drawn and a message at the tool says why.** The cutter is too big for the contour, or a lead
  out of a pass runs into the part: type a smaller cutter. Enter adds nothing while the path is refused.
