# Joint limits and drives

A movable joint — a hinge, a slider, a cylindrical, planar or ball joint, a pin in a slot — leaves the part some
freedom. You can set it to a number (a drive) or bound it (limits).

![The same mechanism driven to 0°, 40° and 80°: the arm moves by the rule, not by hand.](img/assembly-drive/)

## Where it is set

Click the joint's glyph in the view: its card in the properties shows each degree of freedom with a lock and its
value. A double click on the glyph, or on its row in the **Joints** list, reopens the joint tool: its box holds
the same values, the limits and the ends.

## Drive: put the part in a position

* The field of a degree — an angle or an offset — shows where the part is now. Type a number or drag the value: the
  degree becomes a drive, the part moves to that position and stays there. The lock beside the field closes.
* The field takes a formula over the document's parameters: `pa`, `pa/2`, `90-pa`. Tie several drives to one
  parameter, and the whole mechanism goes through its travel when you change one number in the **Parameters**
  window.
* To release the degree, press the lock: the part is free again.
* Leading the part with the mouse - **Shift** and the left drag, or a handle of its gizmo - changes a drive by number
  and writes the new one. **Animate the angle** / **Animate the travel** in the joint tool runs the degree over its
  range and back.

## Limits: bound the travel

* Reopen the joint and open **Limits**. For each free degree tick **min** and/or **max** and set the value.
* The part does not go past a limit, neither when you lead it nor on a recompute. At the limit the degree reads
  **at the stop** — that is the bound you set, not a fault.
* A lid that opens to 200° in the model will hit the housing in real life: a limit of 110° shows that at once.

## If it did not work

* The part does not move when you lead it - "The joint placing this part does not follow the drag": its motion is set
  by a formula. Change the formula, or release the degree. A grounded part does not move at all.
* The row of the joint reads **This mate is not satisfied** - two joints ask different things of the part. Remove one
  of them or release a drive.
* A joint with limits has a button on its row: **to the lower stop** / **to the upper stop** puts the degree exactly on
  its limit - a mechanism with limits is inspected there. At the limit the row reads **at the stop**.
