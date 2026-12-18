# Setup

A setup says how the parts lie on the machine: the stock they are cut from and the work zero the machine counts from.

## Making a setup

![Setup in hand on the block brought in: the stock a veil around the copy, the arrows of the side and the top margins with their fields, the axes of the zero on the front left corner of its top.](img/machining-setup.png)

1. Bring the parts in (**Bring part in**) and work in the **Machining**.
2. Select the parts on the table and press **Set up** on the bar - or press **Set up** with nothing selected and click
   the parts.

The stock stands around the parts at once, see-through: the box of the parts grown by the **Side margin** on the four
sides and by the **Top margin** over the top, which is offered as none over a sheet from a sketch. Type a margin in its
field beside its arrow, or drag the arrow. Choose where the **Zero** stands on the bar: a corner of the top of the stock
or the middle of it; its three axes are drawn there, and once the setup is made the work offset that holds it, by the
word of the controller: **G54**.

Press Enter to make the setup, as one step: **Undo** takes it back. Esc leaves without making it. The stock and the
zero stay in the view while you work in the Machining; a click on the stock reaches the part inside.

The side margin you typed comes back the next time you make a setup; the top margin is that of the last setup of this
project with a body in it, and none over a sheet.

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
offers the numbers of the last operation of its kind.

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

When the active setup does not hold the part you cut, the operation goes into the only setup of that part, and the bar
says which; when there are several, choose the **Setup** on the bar.

## Changing or removing a setup

Every setup stands in the **Work plan**, named by its place (**Setup 1**). Double-click its row: **Set up** opens on it,
with its parts, margins, zero and place; change them and press Enter - the setup changes as one step. To remove a setup
with its operations and manual steps, select its row and press Delete, or choose **Delete** in the menu of the right
button; its parts stay brought in. **Undo** takes either back.

## When it did not work

- **"Missed: click a part on the table".** The click was on empty space. Click a part brought in, or press Esc.
- **"Select a part on the table".** What was picked is not a part brought into the machining: the table, for one.
- **"A margin of the stock must be from 0 to 1000 mm".** Type a smaller margin.
- **"The path runs ... past the ... the axis travels".** Split the work into setups, or choose a larger machine.
- **"The stock reaches ... past the table".** Move or turn it on the table, or choose a larger machine.
- **"The part was brought in by an older version".** Bring the part in again from its row in the **Work plan**, then
  make the setup.
