# Setup

A setup says how the parts lie on the machine: the stock they are cut from and the work zero the machine counts from.

## Making a setup

![Setup in hand on the block brought in: the stock a veil around the copy, the arrows of the side and the top margins with their fields, the axes of the zero on the front left corner of its top.](img/machining-setup.png)

1. Bring the parts in (**Bring part in**) and work in the **Machining**.
2. Select the parts on the table and press **Set up** on the bar - or press **Set up** with nothing selected and click
   the parts.

The stock stands around the parts at once, see-through: the box of the parts grown by the **Side margin** on the four
sides and by the **Top margin** over the top. Type a margin in its field beside its arrow, or drag the arrow. Choose
where the **Zero** stands on the bar: a corner of the top of the stock or the middle of it; its three axes are drawn
there, and once the setup is made the number of the work offset that holds it (**Offset 1**; a controller calls the
first offset **G54**). Choose the **Controller** the programs of the setup are written for: the built-in ones (**GRBL 1.1**,
**LinuxCNC**, **Fanuc 0i**, **Mach3**, **Mach4 Mill**, **Haas NGC**, **Sinumerik (ISO)**, **Sinumerik**), and your
own controller files put in the folder of the controllers of your program folder, by the names they give themselves -
a file put there is read at the next start of the program, and one that does not read is said then.
A new setup takes the controller of the setup made before it.

Press Enter to make the setup, as one step: **Undo** takes it back. Esc leaves without making it. The stock and the
zero stay in the view while you work in the Machining; a click on the stock reaches the part inside.

The margins you typed come back the next time you make a setup.

## Changing or removing a setup

Every setup stands in the **Work plan**, named by its place (**Setup 1**). Double-click its row: **Set up** opens on
it, with its parts, margins and zero; change them and press Enter - the setup changes as one step. The cross of its
row removes the setup and its operations; its parts stay brought in. **Undo** takes either back.

## When it did not work

- **"Missed: click a part on the table".** The click was on empty space. Click a part brought in, or press Esc.
- **"Select a part on the table".** What was picked is not a part brought into the machining: the table, for one.
- **"A margin of the stock must be from 0 to 1000 mm".** Type a smaller margin.
- **"The part was brought in by an older version".** Bring the part in again from its row in the **Work plan**, then
  make the setup.
