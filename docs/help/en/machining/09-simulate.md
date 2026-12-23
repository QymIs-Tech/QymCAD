# Simulation

Simulation plays the operations of a setup without a machine: you see the cutter take the material off, how long the
work takes and where something goes wrong. Nothing changes in the document.

## How to play a setup

![The tool "Simulate": the stock half cut, the cutter on it, the time, the buttons and the track on the bar.](img/machining-simulate.png)

1. Set up the part (**Set up**) and add operations.
2. Press **Simulate** on the bar. The stock and the cutter stand in the view, and light blue lines inside the stock show
   the edges of the part: what the cutter takes outside these lines is the margin, inside them it is the part itself. If
   a part was selected before, its setup opens, otherwise the active one. Choose another in the box, at **Setup**.
3. Press **Play** on the bar: a button says its name under the pointer. The speed is chosen in the box: x10 is ten
   seconds of work in one.
4. Drag the knob along the track to any moment of the work, or type the **Time** in seconds.
5. Press Esc to put the tool down.

**Previous move** and **Next move** go one movement at a time, **Previous operation** and **Next operation** one
operation at a time.

## What is marked on the track

A coloured mark stands where something goes wrong. Click it: the cutter stands at that place, and words in the corner of
the view say what happened and what to do. While **Stop at problems** is on, playing stops at every mark by itself.

- **A rapid move through the material**: the cutter flies through what is not cut yet.
- **A cut into the part**: the cutter takes off what should stay. The place turns red on the stock. Most often a pocket
  was made on the whole top face of the part and deeper than it: it clears everything inside the edge of the face, which
  is the part itself. To cut the part out of the stock, take **Cut contour** outside; to make a window in it, pick the
  edges of the window for **Clear pocket**.
- **A plunge straight down**: a cutter that does not cut at its centre goes down into the material.
- **The shank or the holder in the material**: the cut is deeper than the flutes are long, or the cutter stands out of
  its holder too little. See [Clamps and the holder](machining/18-fixtures).
- **The cutter, a rapid or the holder in a clamp**: a clamp of the setup stands in the way. Move it, or change the
  operation.

## What is left on the part

1. In the box, at **Colours**, choose **What is left on the part**.
2. Type the **Tolerance**: how far the surface may be from the part (0.1 mm at first).
3. Go to the end of the work with **To end**.

Blue is what is not cut yet, green is within the tolerance, red is a cut into the part; the words in the corner of the
view say what each colour means. They also say the most that stays on the part at the end of the work and the deepest cut
into it. Material on the walls of the part and in the corners of its through windows is counted in that number;
the scrap round the part and the pieces cut out of its windows are not, though they are blue too.

A slot, an engraving and a contour along a sketch are compared with what the cutter itself cut: they are shown green. A
pocket along a sketch is compared with its drawing: the corners the cutter did not reach stay blue.

The numbers are good to a cell of the stock: about 0.1 mm on a part of 100 mm. Material under overhanging walls is not
shown.

## What the simulation does not know

- The machine itself: collisions with its spindle, its table and its doors are not checked. The clamps are checked
  where they are put in the setup ([Clamps and the holder](machining/18-fixtures)).
- Very thin walls and very narrow cuts into the part: the stock and the part are counted in cells. On a part of 100 mm
  with round faces a cut narrower than about half a millimetre and a wall thinner than a millimetre are not checked, on
  a part of 500 mm a cut of two millimetres and a wall of four. An engraving is always taken as meant.
- What the machine does between two programs. The simulation takes the shortest safe way: up, the cutter changed over the
  last place, across and down to the first place of the next operation. A clamp in that way is marked. The change takes
  the time written on the card of the machine, or none if it is not. The way to the very first operation is not known.
- The speed of rapid moves, if no machine is chosen or its description does not say it. 5000 mm/min is taken then, and
  the words in the corner of the view say so.

## When it did not work

- **"Set up a part first: a setup with its operations is simulated."** Make a setup with **Set up**.
- **"The setup has no operations yet."** Add an operation, or choose another setup in the box.
- **An operation says why it is not played.** Its path cannot be built: open it by a double click in the **Work plan**
  and mend it. The other operations are played.
- **"The shape of a part does not read..."** Bring the part in again: cuts into it are marked then.
- **The walls of the stock are stepped.** The stock is counted in cells, up to a thousand along its longer side. This
  does not change the program for the machine.
