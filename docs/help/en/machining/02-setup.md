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
word of its controller: **G54**. Choose the **Controller** the programs of the setup are written for: the built-in ones
(**GRBL 1.1**, **LinuxCNC**, **Fanuc 0i**, **Mach3**, **Mach4 Mill**, **Haas NGC**, **Sinumerik (ISO)**, **Sinumerik**),
and your own controller files put in the folder of the controllers of your program folder, by the names they give
themselves - a file put there is read at the next start of the program, and one that does not read is said then. A new
setup takes the machine and the controller of the active setup.

## The material of the stock

Choose the **Material** on the bar: pine, plywood, acrylic, aluminium, steel. The operations of this setup at once offer
the feeds and the speed for it, for their cutter and for the machine of the setup. Change the material or the machine,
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

## The machine

Choose the **Machine** first on the bar: **No machine** writes for the **Controller** you choose and checks nothing of
a machine; a machine - a model of a known maker, **Router (any size)**, **Mill (any size)** or your own machine file
put in the folder of the machines of your program folder - names its own controller, and the bar shows no controller
then. When the setup is made, a copy of the machine and of its controller is kept in the project: its programs are
written the same on another computer, or when your files are gone. Reopen the setup and press Enter to take your
changed machine file into the project; while the file is gone or does not read, the setup keeps the copy it has.

Before a program is written, it is held against the machine as far as the machine file says: the path along each axis
against how far the axis travels, the speed of the spindle against its range, the feeds against the fastest the
machine feeds, the tool number against the pockets of its changer. When the machine file gives the size of its table,
the table under the parts is drawn at that size, its middle under the parts - the table of the machine of the active
setup, once Enter has made it.

Press Enter to make the setup, as one step: **Undo** takes it back. Esc leaves without making it. The stock and the
zero stay in the view while you work in the Machining; a click on the stock reaches the part inside.

The side margin you typed comes back the next time you make a setup; the top margin is that of the last setup of this
project with a body in it, and none over a sheet.

## Changing or removing a setup

Every setup stands in the **Work plan**, named by its place (**Setup 1**). Double-click its row: **Set up** opens on it,
with its parts, margins and zero; change them and press Enter - the setup changes as one step. To remove a setup with
its operations and manual steps, select its row and press Delete, or choose **Delete** in the menu of the right button;
its parts stay brought in. **Undo** takes either back.

## When it did not work

- **"Missed: click a part on the table".** The click was on empty space. Click a part brought in, or press Esc.
- **"Select a part on the table".** What was picked is not a part brought into the machining: the table, for one.
- **"A margin of the stock must be from 0 to 1000 mm".** Type a smaller margin.
- **"The path runs ... past the ... the axis travels".** Split the work into setups, or choose a larger machine.
- **"The machine chosen is neither built in nor among your machine files".** Put the machine file back in the folder
  of the machines, or choose another machine.
- **"The controller the machine names is neither built in nor among your controller files".** Put its controller file
  back in the folder of the controllers, or correct the machine file.
- **"The copy of the machine kept with the setup cannot be read".** Open the setup from its row and choose its machine
  again.
- **"The part was brought in by an older version".** Bring the part in again from its row in the **Work plan**, then
  make the setup.
