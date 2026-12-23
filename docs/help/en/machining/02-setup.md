# Setup

A setup says how the parts lie on the machine: the stock they are cut from and the work zero the machine counts from.

## Making a setup

![Setup in hand on the block brought in: the stock a veil around the copy, the arrows of the side and the top margins with their fields, the axes of the zero on the front left corner of its top.](img/machining-setup.png)

1. Bring the parts in (**Bring part in**) and work in the **Machining**.
2. Select the parts on the table and press **Set up** on the bar - or press **Set up** with nothing selected and click
   the parts.

The stock stands around the parts at once, see-through: the box of the parts grown by the **Side margin** on the four
sides and by the **Top margin** over the top, which is offered as none over a sheet from a sketch. Type a margin in its
field beside its arrow, or drag the arrow. Click the ball where the **Zero** stands (see below); its three axes are
drawn there, and once the setup is made the work offset that holds it, by the word of the controller: **G54**.

Press Enter to make the setup, as one step: **Undo** takes it back. Esc leaves without making it. The stock and the
zero stay in the view while you work in the Machining; a click on the stock reaches the part inside.

The side margin you typed comes back the next time you make a setup; the top margin is that of the last setup of this
project with a body in it, and none over a sheet.

## The stock

Choose what the parts are cut from in **Stock** on the bar:

- **Around the parts** - the box of the parts grown by the **Side margin**, the **Top margin** and the **Bottom
  margin**. It follows the parts when one is brought in again.
- **Box** - a block of its own sizes, as you bought it: type **Length X**, **Width Y** and **Height Z** at their arrows
  on the stock. The parts stand in its middle; **Under the parts** says how far the bottom of the stock is under them.
  Until you type a size, the box of the parts with the usual margins is offered.
- **Round bar** - choose its **Axis**: **Standing** (a disc, a bar cut on its end), **Along X** or **Along Y**. Its
  **Diameter** and **Length** are offered round the parts with some to spare, and the bar follows the parts when one is
  brought in again; type them to set the bar you have. A round boss of 14 mm is cut from a bar of 14.2; bring a part of
  an older project in again first. A standing bar has a **Top margin** - how far its end is over the parts; the rest of
  its length goes under them, into the chuck or the vise. A lying bar is longer than the parts by the same at both ends.
- **Body** - a blank of its own shape (a casting, a part cut before): bring its body in with **Bring part in**, then
  choose **Body** and click it on the table. It is not machined as a part. The stock is drawn as the body, where it
  stands round the parts in the CAD.
- **Rest of a setup** - what an earlier setup leaves: choose the setup in **Rest of**. The simulation starts from what
  that setup cut, seen from the side this setup works from, and the stock is drawn as that shape. A pocket cut before
  stays empty under the material when the part is turned over or onto a side: a cut that reaches it breaks into air.
  While the earlier setup is worked out, its box is shown.

If the parts do not fit in the box or the bar you typed, the tool says so and the setup is not made: make the stock
larger.

## The work zero

With **On the stock** chosen in **Zero** on the bar, the stock shows 27 points as small balls: its corners, the
middles of its edges and faces, and its middle. Click a ball - the zero goes to that point and its axes are drawn there.
If a ball cannot be clicked, turn or zoom the view so it stands clear, or drag the box of the tool aside.

Choose **On the part** to put the zero on a part, then click the part: on a corner the zero goes to that corner, on the
rim of a hole to its centre, on another edge to the end of it nearest the click, on a face to the point clicked. The
zero stays on that point when the part is moved or turned on the table. To pick another point, clear the choice and
click again.

The top of a raw stock may be crooked. To touch every new tool off on the faced top after a facing and set Z zero
there, choose **Z zero after facing: On the faced top**. The programs of the operations planned after the facing then
count Z from the faced top, each says before its change **Touch this tool off on the faced top and set Z zero
there**, and the setup sheet says it at each of those operations. **As set** keeps the zero of the setup for every
operation.

This list is the common one of the setup. One operation can have a Z zero of its own: open it and choose **Z zero**
among its heights, see [Contour](machining/03-contour).

## The work offset

Choose the offset that holds the zero on the machine in **Offset** on the bar: **G54** for the first setup, **G55**,
**G56** ... for the next ones when several setups stand on the table at once. The list shows the words of the
controller the setup is written for. The programs of the setup start with that word.

If you change the machine and its controller has fewer offsets, the program is not written and says which offset is
missing: choose another one.

## A part set on a face

To set the parts on the table on another face, choose **Part: On a face** and click the flat face that will lie on the
table. The parts turn so that face is down; the stock, the zero and the cutter are laid as on the machine. A face that
is not flat is refused: click a flat one.

The X axis of the setup runs as near the X axis of the model as it can (**X axis: As in the model**). To lay it along
an edge, choose **X axis: Along an edge** and click a straight or round edge of a part: X runs along it (along the
axis of a round one). **Against an edge** turns X the other way. A round edge lays X along its axis, so the rim of a
hole in the face itself is refused: click a straight edge of the face, or a round edge of a side wall.

## The place on the table

A new setup lies in the middle of the table. To move it, drag the two arrows in the middle of the stock or type the
numbers in their fields; they are counted from the middle of the table. To turn it, drag the ring or type the angle. The
table and the axes of the machine stay where they are: the stock, the zero and the paths go with the parts.

Every setup has a place of its own: the same part may lie on the left in the first one and turned in the second.

When the stock reaches past the table or past where the axes travel, or is taller than the axis Z travels, the tool says
by how much. The setup is made all the same.

## The material of the stock

Choose the **Material** on the bar: pine, plywood, acrylic, aluminium, steel. The operations of this setup at once offer
the feeds and the speed for it, for their cutter and for the machine. Change the material or the machine,
and the numbers offered are worked out again, while those you typed stay. While no material is chosen, an operation
offers the numbers of the last operation of its kind, unless its cutter has a preset for **Any** stock (see the
libraries: **Own feeds and speeds**).

A number offered is a place to start from, not a limit: make the first cut with care and listen to the cutter. The
materials are edited in the window **Libraries**. A setup keeps its own copy of the material: to take a changed one,
open the setup and press Enter.

## A part turned over on the table

A part cut from both sides takes two setups. Make the second setup of the same parts and choose **Part** on the bar:
**Turned over**. The part turns over about X in the view and lies on the table as it will lie on the machine: its bottom
up, the zero on it, the cutter over it. Pick and cut the contours, pockets and holes of that side as usual.
**As in the CAD** leaves the part as it is drawn.

The view shows the part as it lies in the active setup: make the first one active, and the part turns back. The stock,
the zero and the paths of the other side are not drawn meanwhile. The simulation shows the setup it plays.

## The active setup

New operations, manual steps and the button **Write programs** work with the active setup: its row in the **Work plan**
bears a circle with a dot. The setup made last is the active one; to make another active, press the empty circle in its
row or choose **Make active** in the menu of the right button. **Undo** takes it back.

Setups are clamped one after another, each in the middle of the table. The view shows the active setup alone: its
parts, its stock and its paths; the parts, stocks and paths of the other setups are not shown, whatever their ticks,
and nothing on the table moves when another setup is made active. The rows of the other setups, of their parts and of
their operations show their tick off; tick one, and its setup is made active. Parts in no setup yet are shown by their
ticks, and a part brought in is laid beside those shown only.

To cut a part of another setup, tick its row first: the first setup that holds it becomes active, and the operation
goes into it.

## Changing or removing a setup

Every setup stands in the **Work plan**, named by its place (**Setup 1**). Double-click its row: **Set up** opens on it,
with its parts, margins, zero and place; change them and press Enter - the setup changes as one step. To remove a setup
with its operations and manual steps, select its row and press Delete, or choose **Delete** in the menu of the right
button; its parts stay brought in. **Undo** takes either back.

## When it did not work

- **"Missed: click a part on the table".** The click was on empty space. Click a part brought in, or press Esc.
- **"Select a part on the table".** What was picked is not a part brought into the machining: the stock or a clamp,
  for one.
- **"A margin of the stock must be from 0 to 1000 mm".** Type a smaller margin.
- **"The box of the stock is smaller than the parts"**, **"The bar is thinner than the parts, or shorter than
  them..."**. Type larger sizes, or clear them to take the sizes offered.
- **"The body of the stock is one of the parts to machine".** Select a body that is not in the setup's parts.
- **"The body taken as stock does not hold the parts".** The body stands smaller than the parts where it is in the
  CAD. Make it round the parts in the CAD and bring it in again, or choose another kind of stock.
- **"No setup stands before this one, so there is no rest to take".** Make the earlier setup first, or choose another
  stock.
- **"The face is not flat".** Click a flat face of a part.
- **"Select the zero on a part of this setup".** Click a hole, an edge or a face of a part the setup machines.
- **"The path runs ... past the ... the axis travels".** Split the work into setups, or choose a larger machine.
- **"The stock reaches ... past the table".** Move or turn it on the table, or choose a larger machine.
- **"The part was brought in by an older version".** Bring the part in again from its row in the **Work plan**, then
  make the setup.
