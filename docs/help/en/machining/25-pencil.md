# Pencil

Pencil runs a small ball end mill along the inner corners of a part, where a larger cutter could not reach, and clears
what it left there.

## Clearing inner corners

![Pencil in hand on the part on its setup: the part taken, the path along the joint of its walls and floor, the widest corner and the passes beside it in the box.](img/machining-pencil.png)

1. Finish the part first (**Parallel**, **Waterline**).
2. Press **Pencil** on the bar and click the part.
3. Choose a smaller ball than the finishing had: type the **Cutter diameter** or choose a tool on the bar.
4. Check the path and press Enter.

**Widest corner** is the angle between two faces up to which their joint counts as a corner (160 degrees at first).
**Passes beside the corner** adds passes on each side, the **Stepover** apart; the pass along the corner is cut last.

The **Stock to leave**, the **Tolerance**, the feeds, the bar, Enter and Esc work as in **Rough 3D**.

## When it did not work

- **"The cutter reaches into every inner corner".** Choose a larger ball or type a larger
  **Widest corner**. A part with no inner corners needs no pencil.
