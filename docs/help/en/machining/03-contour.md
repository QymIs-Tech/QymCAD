# Contour

A contour cuts round the outline of a part, or round a hole in it, pass by pass down to its depth.

## Cutting a contour

![Cut contour in hand on the block on its setup: the path round the top of the block, its cuts in blue and its moves through the air dashed yellow, the arrow of the depth down at the contour with its field, the cutter and the step in the box.](img/machining-contour.png)

1. Make a setup of the part (**Set up**).
2. Select the top face of the part on the table - its outer edge is the contour - any edge of that outline or a wall
   under it, or a line or a region of a sketch drawn on the part, and press **Cut contour** on the bar. With nothing
   selected, press **Cut contour** and click what to cut along.

One edge or one wall is enough: the whole outline it stands on is taken - the outer one, or the rim of a window - and
the depth goes at once to the shelf under it, or to the bottom of the part. A click in the empty middle of a window that
goes through takes its rim as well. To cut a window out, set **Side** to **Inside** too.

On a part with no level face - a cylinder laid on its side - click its round side or its end: the contour runs round the
outline of the whole part seen from above, and the depth goes at once to the bottom of the part. The contour passes a
hollow of the outline in a straight line, and the material in it stays.

One contour can run round several parts of a setup: select the top of each part, holding Shift for every one after
the first. The parts are cut in the order you clicked them, all at one height, and must stand in one setup. A part that
stands in the window of another is cut before it: nothing holds a window once it is cut out.

Where another contour stands inside the one taken - a hole inside the outer edge - both are edges of one part: the hole
is cut first and on the other side, so the part stays whole.

## A contour along a sketch

From the CAD: right-click the sketch in the tree, open **Machining** and choose **Cut contour**, **Clear pocket**,
**Cut slot**, **Engrave**, **V-carve** or **Drill holes** - the tool comes to hand on that sketch. Bring its part in
first (**Bring part in**).

![Cut contour in hand on a sketch drawn on the top of a block: the path round the outer edge of the rectangle, the row of the sketch under its part in the work plan.](img/machining-contour-sketch.png)

The sketches of the parts brought in are seen on the parts on the table. A click on a line takes the whole closed run it
lies in, a click inside a region its outer edge, a click on a text all its letters. To take a whole sketch, open the
part in the **Work plan** and click the row of the sketch. The tick of that row hides the sketch and shows it again, a
double click opens it.

A line of a sketch that does not close is cut beside. The path drawn and the arrow on the line show the side: click the
arrow to bring the cutter over to the other one. To cut along the line itself, take **Cut slot**.

The contour keeps the lines as they were taken. When the sketch changes, the row of the contour is marked: open its menu
and press **Take the contour again**.

## Depth, cutter and setup

The path of the cutter is drawn at once: the cuts in blue, the moves through the air in dashed yellow, the leads into
and out of a pass in green, the plunges and the slopes down in red. The **Depth** stands at the arrow down at the
contour: it counts from the top of the stock and starts down to the face selected, from an edge or a wall down to the
shelf under it, on a sheet from a sketch down to its far side. Type another depth, or drag the arrow. Change the margins
of the setup later, and the bottom of the cut stays at its place in the part: the depth is counted anew. Type the
**Cutter diameter** and the **Step down** of a pass in the box beside it; the step starts at half the cutter, at most the length
of its flutes.

The arrow on the contour shows the side the cutter runs on. Click it to cut inside the contour - a hole, the wall of a
pocket - and again to cut outside. **Side** in the box chooses the same: **Outside** or **Inside**.

Type the **Feed** along the cut, the **Plunge feed** down into the material, both in mm/min, and the **Spindle speed**
in turns per minute in the same box.

A number you have not typed is offered by the program, from the material of the setup and the machine and from the
cutter. Clear a number of your own, and the one offered comes back.

The cutter, its feeds and its speed stand in the box under **Tool**, the step under **Passes**: press a title to fold
its section away or open it. Under **Heights** stand the **Clearance height**, where the cutter travels between the
chains, and the **Retract height**, where it comes down to at a rapid before it feeds, both over the top of the stock;
every operation has them. A retract above the clearance is refused in words.

The **Feed height** stands there too: the cutter comes down to it at a rapid and feeds from it. It is the retract height
at first; type less to spend no feed on air. It counts over the top of the stock and stands between the retract and the
top of the cut.

**Top from** says where the first pass starts: **Stock top**, **Contour** or **Setup zero**, with an offset beside it, up
or, with a minus, down. Choose another top when the material above is gone already: a contour from the top of the stock
would cut air first. The **Depth** does not follow this choice: it counts from the top of the stock. Every new contour
starts from the top of the stock again.

**Z zero** there is where you touch the tool off to set the Z zero of this operation. Every operation has it:

- **As in the setup** - as chosen for the setup; every new operation starts with it.
- **As set** - at the zero of the setup, after a facing too.
- **On the faced top** - on the surface a facing left; while there is no facing above in the plan, as set.
- **On a picked face** - on a face of the part, the floor of a pocket cut before for one: click it in the view. The face
  has to be flat and look at the spindle.

The place of the cut does not change, only what the program counts Z from. The program and the setup sheet say before
the operation what to touch, and before the next one to set the zero back as in the setup. **Top from: Setup zero** still
counts from the zero of the setup.

The **Setup** on the bar is the one the contour goes into: the active one at first; a contour opened again stays in its
own. Choose the **Tool** on the bar: **By the diameter typed** makes a fresh one of the diameter in the box; a tool of
the table of the document (**T1**, **T2**) cuts with it as it is; a cutter of a library is copied into the table under
the next number. A tool that does not cut what the operation asks is not listed.

A flat, a ball and a bull nose end mill cut a wall. The last two have a rounded tip and leave the same rounding along
the bottom of the wall. To cut a part through, take the cutter under it: the message at the tool names the height of the
foot and the **Cut below the bottom** that takes it away.

Press Enter to add the contour to the setup chosen, as one step: **Undo** takes it back. Esc leaves without
adding it. The cutter you typed comes back the next time.

## Entry and exit

![The box of a contour with its section "Entry and exit" open: the way into the material, its angle, the lead-in, the lead-out, the relief of the corners and the entry point.](img/machining-entry.png)

Press the title **Entry and exit** in the box to open the section. The box grows taller; if it covers the part, drag it
aside.

- **Into the material** is how the cutter goes down to each level. **On a ramp** takes it down a gentle slope at the
  **Entry angle**, along the lead-in, or along the contour itself where there is none. **On a helix** takes it down in
  circles beside the contour; type the **Helix radius** below. **Straight down** is for a cutter that cuts with its end,
  or over a hole already there.
- The **Entry angle** starts at 3°. Take more for a soft material, less for a hard one. On a short contour the cutter
  makes at most 30 laps to a level, and goes down steeper than typed where it must.
- The **Lead-in** and the **Lead-out** are chosen apart: **None**, **Straight** with a length, or **Arc** with a radius.
  An arc leaves no mark on the wall where the cutter comes on and goes off. The finishing pass is led in and out the
  same way.
- **Relieve inner corners** runs the cutter into every inner corner up to its point, so a part with square corners fits
  in. The wall beside the corner is cut away a little. Corners sharper than 30° are not relieved.
- **Choose the entry point**: tick it and click the edge of the part where the cutter should begin. The contour begins
  at the place nearest the click, marked by a dot in a ring; the other loops of the operation begin where the program
  puts them. Click another place to move it. The point belongs to the part and goes with it. Until you click, and with
  the tick off, the program chooses the place.

## Cutter compensation

**Compensation**, under the leads, says who moves the cutter off the line of the part by its radius.

- **In computer** - the program computes the path of the centre of the cutter and writes it. Nothing is entered in the
  controller. This fits any controller.
- **In control** - the program writes the line of the part itself (with the stock left on it), `G41` or `G42` with `D`
  and the tool number where the cutter comes onto the wall, and `G40` where it leaves it. Enter the radius of the cutter
  in the tool table of the controller, in register `D` of the tool number. A cutter reground a little smaller cuts the
  same part once its new radius is entered.
- **Wear** - the program writes the path of the centre, as **In computer** does, with `G41` or `G42`. Enter 0 in the
  register; when the cutter wears and the walls come out thick, enter how much as a number below zero (-0.02): the
  controller brings the cutter that much nearer the wall.
- **Inverse wear** - as **Wear**, with `G42` where **Wear** writes `G41`: the same wear is then entered above zero.

With any choice but **In computer**, the contour needs a lead-in and a lead-out: the controller turns compensation on
along a straight move onto the wall and off along a straight move away from it. A straight lead is that move; in front of
an arc lead the program puts a straight move as long as the radius of the cutter. The passes before a finishing pass are
always computed in the program: only the passes along the walls are compensated.

Tabs are left under every choice. With compensation the cutter goes over them forward only: up onto a tab at the cutting
feed and straight down past it at the plunge feed, not down a slope, so it has to be a cutter that cuts at its end.

The drawn path and the simulation always show where the centre of the cutter goes, whatever the file carries.

## Between levels

**Between levels**, under **Compensation**, says what the cutter does after one level of a loop before the next:

- **Lift** - it leaves the wall by the lead-out, rises to the retract height, comes down over the start again and goes
  in by the lead-in. This is the usual choice.
- **Stay down** - it goes on round the loop and down to the next level as it goes, by the slope of the way down (a
  cutter that cuts at its point goes straight down where the loop begins). It goes in by the lead-in at the first level
  and out by the lead-out at the last only, and rises once for the whole loop.

The cutter still rises where it cannot go on: along a line that does not close, at a level that runs over tabs, and
along the walls with any **Compensation** but **In computer**. The passes before a finishing pass are computed in the
program, so they stay down whatever **Compensation** says.

GRBL and grblHAL do not read `G41` and `G42`: for a machine with them, keep **In computer**.

## Stock and finishing pass

- **Stock to leave** is what stays on the walls for another operation, or for sanding. A number below 0 cuts past the
  contour: a part a little smaller, a hole a little larger.
- **Finishing pass** on the bar: the passes of the step down leave the thickness typed beside it, and one last pass at
  the full depth takes it, so the steps leave no marks on the walls. Where the passes before could not get in, it goes
  down by the steps too.
- **Cut below the bottom** takes the cutter that far under the depth. Use it to cut a part through with no skin left
  under it - with a spoil board under the part: the cutter goes into what lies there.
- **Side passes** under **Passes** say how much of the stock round the part is taken off. **One** cuts one groove as wide
  as the cutter; where the stock stands farther out than the groove, a strip of it stays. **To the edge of the stock**
  cuts from the edge of the stock in to the part, each pass a **Stepover** nearer; take it for a part cut from a round
  bar. The tabs stay: the side passes then go down to their tops only. What stands beside the part goes too: do not
  choose it while another part stands in the same stock and is not selected.
- **Conventional** on the bar turns the cut round, the teeth entering at the thin side of the chip. Off, the cutter
  climbs: a cleaner wall on a machine with no play in its drives.

## Tabs

A part cut through comes loose from its stock and gets under the cutter. Tick **Tabs** on the bar to leave a few places
along the contour where the cutter does not reach the bottom. Type **Tabs along each loop**, the **Tab width** and the
**Tab height** in the box: four of 6 mm, 1.5 mm high, at first. They share the straight stretches of the contour
evenly, away from the corners and the roundings, and stand alike on alike contours. Where the straight stretches are
none or too short (a circle, an oval) they stand evenly along the whole contour. The width is the width of the material
left: the diameter of the cutter is counted in, and a tab at a corner is never narrower. A hole that does not hold so
many has fewer, or none. Cut the tabs away with a knife or a saw after.

Tabs that take more than half of the longest contour, or stand as high as the cut is deep, leave the path not drawn, and
a message says what to change.

## When it did not work

- **"Thin walls of the stock up to ... thick stay round the contour".** The groove of the cutter breaks through the edge
  of the stock, and thin strips of it stay between those places. On the machine they come loose and may break the
  cutter. Set **Side passes** to **To the edge of the stock**, or choose a thicker cutter.
- **"Another part of the setup stands in the stock ..."** The passes to the edge of the stock would cut that part. Set
  **Side passes** to **One**.
- **"The tip of the cutter is rounded: it leaves a foot ...".** Set the **Cut below the bottom** the message names, or
  take a flat end mill. The spoil board under the part has to be thicker than that.
- **"The cutter goes ... into the part".** The part stands higher than the bottom where the cutter runs: the shelf round
  a boss, a rail or a rounding beside the outline, or, with **Side** on **Inside**, the face selected. Type the depth the message
  names, or select a contour farther from what stands in the way. If a lead or the helix goes into it, make it smaller
  or choose another entry point.
- **"The setup chosen does not hold this part".** The setup on the bar is of other parts: choose one of this part.
- **"The part has no setup".** Make a setup of the part first (**Set up**), then cut the contour.
- **"Missed: click a face, an edge or a contour of a sketch".** The click was on empty space. Click the part or a line
  of a sketch, or press Esc.
- **"The contour does not close".** No whole outline was found by the edges selected: select the face, or every edge
  round the outline.
- **"The contours cross each other".** Select them one at a time and make a contour for each.
- **"... cuts this place out through the stock earlier and leaves no tabs".** An operation higher in the plan has cut
  this part out already, and nothing holds it. Drag the new operation in the **Work plan** above the one named, or give
  that one **Tabs**.
- **"The chains lie at two heights of the setup".** The tops selected stand at different heights: make a contour for
  each height.
- **"The contour does not lie level in the setup".** The edges selected stand up on the table: a contour is cut at one
  level. Select edges or a face parallel to the table, or the round side of the part - the contour then runs round the
  outline of the whole part.
- **"A lead of contour ... cuts into the part".** Type a shorter lead, or choose an entry point with free room beside
  it.
- **"The helix of radius ... cuts into the part".** Type a smaller radius, choose **On a ramp**, or choose another entry
  point.
- **"The face for the Z zero is still under material".** No operation above goes down to the face of the **Z zero**. Drag
  the operation in the **Work plan** below the one that uncovers the face, or choose another zero. If the face is bare
  already, leave the operation as it is.
- **"The face for the Z zero is cut away by a facing".** A facing higher in the plan went below that face: choose another
  zero.
- **"A tool cannot be touched off on this face".** The face is slanted, upright or looks down: click a flat one that
  looks up.
- **A click on the edge of the part sets no entry point.** The box of the tool covers that place: drag it aside.
- **The path is not drawn and a message at the tool says why.** The cutter is too big for the contour, or a lead
  out of a pass runs into the part: type a smaller cutter. Enter adds nothing while the path is refused.
- **"The controller does not read cutter compensation".** The machine's controller has no `G41`/`G42` (GRBL). Choose
  **In computer** for the contour, or a machine whose controller reads it.
- **"Cutter compensation goes on along the lead-in and off along the lead-out".** Choose a straight or arc lead-in and
  lead-out.
- **"The control cannot offset contour ... by the radius".** An inner corner or arc of the part is tighter than the
  cutter, and the controller would stop with an alarm there. Take a smaller cutter, or choose **In computer**: the
  program then leaves that corner round as the cutter leaves it.
- **"Cutter compensation cannot cut relieved inner corners".** Untick the relief of inner corners, or choose
  **In computer**.
- **"Compensation in control cannot rise over a tab at the corner where the contour begins".** Point at a straight
  stretch for the entry point, make the **Tab width** smaller, or choose **In computer** or **Wear**.
