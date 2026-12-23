# Waterline

Waterline finishes the steep walls of a part: the cutter goes round them level by level, each level at one height. Level
and gentle places come out better with **Parallel**.

## Finishing walls

![Waterline in hand on the part on its setup: the part taken, the loops of the levels round its walls, the step and the slopes in the box.](img/machining-waterline.png)

1. Rough the part first (**Rough 3D**).
2. Press **Waterline** on the bar and click the part.
3. Check the path and press Enter.

Choose under **Step by** how the levels are laid. **Distance**: the same **Step down** everywhere (0.1 of the diameter at
first). **Ridge height**: the levels stand as near as leaves a ridge that high, nearer on gentle walls and farther apart
on steep ones.

**Slope from** and **Slope to** say which walls are cut: 0 is level, 90 is upright. Type 30 in **Slope from** to leave the
gentle places to **Parallel**. **Between levels** says whether the cutter stays down on its way to the next level.

The **Stock to leave**, the **Tolerance**, the feeds, the bar, Enter and Esc work as in **Rough 3D**.

## When it did not work

- **"No wall between ... and ... stands within the heights".** Type a wider range in **Slope from** and **Slope to**, or check the
  **Depth**.
- **A slope is refused.** Type 0 to 90 degrees, **Slope from** smaller than **Slope to**.
