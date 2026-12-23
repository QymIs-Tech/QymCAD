# Boring and thread milling

**Bore** cuts round holes with an end mill that goes down a helix: a hole wider than any drill at hand, or a hole to
its size. **Mill a thread** cuts a thread in a drilled hole or outside on a round rod, with a thread mill that goes
round the wall on a helix of the pitch.

## Boring holes

![Bore in hand on the block with a hole of 20 mm on its setup: the rim of the hole clicked, the helix of the end mill drawn down the hole ring by ring, the cutter and the pitch in the box.](img/machining-bore.png)

1. Make a setup of the part (**Set up**).
2. Select a hole of the part on the table - its wall, or the circle of its rim - or a circle of a sketch lying on the
   part, and press **Bore** on the bar. A circle of a sketch is bored through the part under it. With nothing
   selected, press **Bore** and click the holes one by one. Holes of several parts selected together make a boring
   for each part, as one step to undo; a thread milling does the same. Press **Same diameter** on
   the bar to take every hole of the part, or every circle of the sketch, of the diameter selected.

The path is drawn at once: the cutter goes down a helix from the top of the material to the floor of the hole, or 1 mm
past the bottom of a hole that comes out, goes round once there and leaves along the axis. Choose what to **Take out**
on the bar:

- **Whole hole**, chosen at first, goes down a helix at the middle and then on rings further out, each no wider than
  the flat of the cutter, up to the wall.
- **Wall only** goes down one helix along the wall. The core falls out of a hole that comes out of the part; a blind
  hole is refused, as the core would stand on its floor.

Type the **Cutter diameter** (an end mill of 6 mm at first) and **Down a turn** - how far the helix goes down in one
turn (a tenth of the cutter, at most 1 mm, at first). Tick **Conventional** to go round against the climb. Tick
**Finishing pass** to leave a layer on the wall first (0.2 mm until you type another) and take it off with one more helix
at the exact size.

A ball end mill leaves ridges of at most 0.05 mm on the floor of a blind hole: its rings stand closer than those of a
flat one.

## Milling a thread

1. Drill the hole for the thread first (**Drill holes**).
2. Select the hole and press **Mill a thread** on the bar.

The **Thread size** starts at the metric coarse thread the hole is drilled for (a hole of 5 mm is M6), and the
**Pitch** at the coarse pitch of that size; type other numbers for another thread. Choose the **Hand** on the bar:
**Right** at first. Type the **Passes**: the teeth go into the wall in that many passes, the last at the full depth.
The thread mill (one tooth of 60 deg, 0.7 of the hole at first) goes down the axis, moves onto the wall along an arc,
goes round a turn for each pitch, leaves along an arc to the axis and goes up.

If your thread mill has a plain tip under its lowest tooth, type its length on the card of the tool: **Tip under the
teeth**. The tip then stays off the floor of a blind hole - the thread ends that much over it - and in a hole that comes
out the cutter goes lower, so the thread runs to the bottom. Check that there is room for it under the part.

### On a rod

1. Turn or mill the rod to the size of the thread: 10 mm for M10.
2. Select the wall of the rod or the circle of its rim, press **Mill a thread** and choose **Thread**: **On a rod**.

The **Thread size** starts at the diameter of the rod. The cutter goes down 1 mm off the rod, on its side towards X+ of
the setup, moves onto it along an arc, goes round outside and leaves along an arc. Keep clamps and other parts of the
stock out of that room: the path does not go round them, the simulation shows them met.

The feeds, the speed, the **Setup** and the **Tool** on the bar, Enter, Esc and a double click on the row in the
**Work plan** work as in **Drill holes**.

## When it did not work

- **"A cutter of ... does not go round in a hole of ...".** The end mill is as wide as the hole: choose a narrower one,
  or drill the hole.
- **"Boring the wall alone would leave a core standing...".** The hole is blind: choose **Whole hole**, or a wider end
  mill.
- **"A pitch of ... is steeper than the cutter goes down".** Type a smaller **Down a turn**.
- **"The hole is drilled for no metric coarse thread".** Type the **Thread size**.
- **"A thread of ... is no wider than the hole".** The hole is too wide for the thread: type a larger size, or drill a
  smaller hole.
- **"This is not a round rod standing along the tool".** Select the wall or the rim of the rod; for a thread in a hole
  choose **Thread**: **In a hole**.
- **"The rod ... is no wider than the bottom of the thread".** Type a smaller **Thread size**.
- **"The end of the thread mill stands ... under its teeth".** The hole is no deeper than the tip: choose a thread mill
  with teeth nearer its end.
- **"A thread mill of ... does not go round in a hole of ...".** Type a smaller **Cutter diameter**.
- The other messages about the holes and the setup are those of **Drill holes**.
