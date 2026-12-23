# Rough 3D

Rough 3D takes the stock off down to the shape of the part, layer by layer, and leaves a skin on it for the finishing.
Every layer is cut at one height; the cutter goes round the section of the part there and never goes into it.

## Roughing a part

![Rough 3D in hand on the part on its setup: the part taken, the rings of the layers over it, the depth, the steps, the stock to leave and the tolerance in the box.](img/machining-rough-3d.png)

1. Make a setup of the part (**Set up**).
2. Press **Rough 3D** on the bar and click the part. A part selected before the command is taken at once.
3. Check the path and press Enter.

The box beside the part holds the sizes. The **Depth** runs to the foot of the part at first. The **Step down** is how
thick each layer is, the **Stepover** how far a ring stands from the one before (0.4 of the diameter at first). The
**Stock to leave** stays on the part for the finishing (0.5 mm at first), and the **Tolerance** is how far the path may
stray from the shape (0.05 mm). Choose under **Clearing** whether a layer is cut in rings or adaptive, with an even load
on the cutter.

### Flat floors and slopes

The lists **Flat floors** and **Order** stand in the folded section **Floors and order**: press its title to open it.

- **Flat floors**: **A layer of their own** cuts every level floor of the part at its own height, so exactly the stock to
  leave stays on it; **By the step down alone** keeps the layers a step apart, and a part of a step may stay on a floor.
- **Stock to leave on floors** is what stays on the level floors where it is to differ from the walls. Until you type in
  it, it shows the stock left on the walls.
- **Fine step down** adds layers between two of the large ones, so the stairs on the slopes are lower. They are cut from
  below upwards, and only where stock still stands. 0 is none of them.

### The order and the ways

- **Order**: **Each hollow to its bottom** makes the shorter ways through the air; **Layer after layer** takes thin walls
  down evenly on both sides, so they bend less.
- **Into the material** is how the cutter goes down into a closed hollow: on a ramp, on a helix or straight down. Where a
  side is open it comes in from beside the stock instead.
- **Between levels**: **Stay down** goes on over the floor already cut; **Lift** rises every time.

### A second roughing with a smaller cutter

**What is cut**: **All of it** starts from the untouched stock of the setup; **Only what is left** goes where the
operations above it in the **Work plan** left material. For a second roughing with a smaller cutter choose **Only what is
left**.

The feeds, the speed, the **Setup** and the **Tool** on the bar, Enter, Esc and a double click on the row in the **Work
plan** work as in **Cut contour**.

## When it did not work

- **"No stock stands over the part between the heights".** Check the heights and the stock of the setup, or leave less
  on the part.
- **"A cutter of ... gets into none of the stock left".** Choose a smaller cutter.
- **"Places the cutter does not get into, left uncut: ...".** The path is ready, but narrow places stay as they are.
  Take a narrower cutter, or cut them by another operation.
- **The path is still being computed.** A detailed part takes a while: wait for the path, then press Enter.
