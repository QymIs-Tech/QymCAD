# Parallel

Parallel finishes a surface by rows that lie side by side, seen from above, and rise and fall with the part. Cut it with a
ball end mill; it suits level and gentle surfaces, reliefs above all.

## Finishing a surface

![Parallel in hand on the part on its setup: the part taken, the rows over its top, the ridge height, the angle of the rows and the slopes in the box.](img/machining-parallel.png)

1. Rough the part first (**Rough 3D**).
2. Press **Parallel** on the bar and click the part.
3. Check the path and press Enter.

Choose under **Step by** how near the rows lie. **Ridge height**: type how high a ridge may stay between two rows (0.01 mm
at first); the stepover is worked out from it and from the ball of the cutter. **Distance**: type the **Stepover** itself.
A lower ridge makes a smoother surface and a longer program.

**Angle of the rows** turns them from the X of the setup. **Rows** says whether they run there and back or one way.
**Slope from** and **Slope to** leave the places outside them uncut: type 60 in **Slope to** and finish the steep walls
with **Waterline**.

The **Stock to leave**, the **Tolerance**, the feeds, the bar, Enter and Esc work as in **Rough 3D**.

## When it did not work

- **"The surface takes more than ... rows".** Type a higher ridge or a larger stepover, or choose a larger ball.
- **"Nothing of the surface lies within the chosen slopes".** Type a wider range in **Slope from** and **Slope to**.
- **Ridges stay on steep walls.** Rows seen from above lie far apart on a wall: finish it with **Waterline**.
