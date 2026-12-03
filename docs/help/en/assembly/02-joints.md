# Joints

A joint is a rule between two parts: not “put it here” but “hold like this”.

![A revolute joint: the plate is grounded, the post is driven by the joint. The circle is the joint glyph: a click selects the joint, a double click reopens it.](img/assembly-joint.png)

**Joint** on the bar takes the tool (a rigid joint at first); key **J** takes it as a **Rigid joint**. Point at a
place on one part, then on the other: the joint is made at the second click and stays in hand, so its kind and values
can still change. **Enter** keeps it, **Esc** takes it back.

## The anchor is inferred under the cursor

You do not declare in advance what you are about to pick - the anchor follows from the geometry under
the cursor:

| What you hover | The anchor you get |
|---|---|
| Middle of a face | the face centre, primary axis along its normal |
| A cylindrical or conical face | a point on its axis, axis along it |
| An edge | the edge midpoint, primary axis along the edge |
| A circular edge (a hole) | the **hole centre**, axis along the circle axis |
| An edge end | a vertex (a point anchor) |

A base plane and a connector made beforehand are anchors too. So "a bolt into a hole" is simply a click on the rim of
the hole. The tick **Origin** in the bar, shown until both ends are picked, is kept for rough assembly: the anchor is
the part's own origin, and a click on any of its faces only points at the part.

## Kinds and what they leave free

| Kind | What stays free |
|---|---|
| Rigid | nothing |
| Revolute | rotation about an axis |
| Slider | motion along an axis |
| Cylindrical | rotation and motion along the same axis |
| Planar | two translations in a plane and a rotation in it |
| Ball | three rotations about a point |
| Pin-slot | rotation about one axis and motion along another |
| Parallel | the direction is held; three motions and the rotation about the axis are free |

A slider moves along Z of its anchor by default - away from the face and back. To make the part run **along the
face**, choose **Slide** on the bar: **X** or **Y**. The choice is shown while the kind is **Slider**.

## The tool in hand

While the joint is in hand - just made, or reopened by a double click on its glyph or on its row - the bar and
the box at the second anchor offer:

- **Swap roles** - the part of the second anchor is the one that moves; swapping changes which part stays.
- **Flip the axis** - turns the primary axis of the first anchor half a turn.
- **flip the side** - for a rigid joint of two faces: coplanar (least movement) or face to face (turned 180°).
- **Hold as it stands** - the parts stay where they are and that arrangement is what the joint holds; **Line the
  mate connectors up** goes back to bringing the anchors together, **Recapture «as it stands»** takes the arrangement
  again.
- Per end: **Pick axis** (an edge or face the secondary axis follows), **Automatic axis**, a quarter turn, **Turn**,
  **Offset X/Y/Z** and **Point**.
- **Limits** - a folded section with **min** and **max** ticks for each freedom.
- **Animate the angle** / **Animate the travel** - runs the freedom over its range and back; **Stop the animation**.
- **drive from the root** - for a joint inside a subassembly.

## The Joints panel

The panel **Joints** under the cards holds, from the top: a warning when the joints conflict, **Create a joint**,
**Interferences: N** while that check is on, the list **Grounding (the assembly anchor)**, **Connector** with the
connectors made on their own, and **one list** of joints, constraints (group, width, tangent) and relations. A click
on a row selects the item, a double click reopens it (the row of a connector reopens on a click), a cross
deletes it. Under the list each holding joint has a line **Joint N: Dof of the
driven part: d - defined** or **under-defined**.

A row that cannot enter the solve says why in red: **connector lost**, **anchor not found**, **anchor on a moving
part**, or its own refusal - re-pick the anchor rather than delete the row. A row that is sound but argues with
another says **This mate is not satisfied**.

## Freedom and conflicts

The parts are placed so that all joints hold **at once**, not one after another. If the joints ask something
incompatible of a part, the panel says **The joints conflict** and leaves the parts where they were instead of
scattering them: remove the extra or incompatible joint.

A part with freedom left can be led with the mouse - **Shift** and the left button, begun on the part: it goes the
way the joints allow.

## When there is nothing to hold on to

**"anchor on a moving part".** The anchor is declared on the assembly but takes its geometry from a part that
travels inside it. Such an anchor moves away every time that part moves, and the assembly cannot settle. Re-pick the
anchor on the still part - or attach the joint straight to the moving part. A new anchor like this is refused right as
you pick it.

**"grounded inside a moving assembly".** The part is grounded but sits inside a subassembly driven by a joint: it
stays put relative to its neighbours and travels along with the unit. The panel lists such parts on a line of their
own. If you need it still in the world, ground the unit itself; if the unit is meant to travel, remove the grounding
from the part.

## Ground

One part in an assembly must be **grounded** - otherwise the whole structure has nothing to measure its position from.
The first joint of an assembly grounds the part of its first end by itself. To change it, click a part in the list
**Grounding (the assembly anchor)** of the panel, or press **Ground a part** on the bar and click the part; clicking
again releases it.

## Group, Width, Tangent, Connector

- **Group** - click the parts, then **Enter**: they are held together where they stand.
- **Width** - click two parallel walls, then the part between them: it sits halfway.
- **Tangent** - a cylinder rests on a plane: click the cylinder and the plane.
- **Connector** in the panel - an anchor made on its own, ahead of time: any number of mates can be put on it later.

## If it did not work

- "Both anchors would land on the same part" - pick an anchor on another part.
- "Both parts are in the same sub-assembly" - step into its context to join them.
- "This part is outside the active assembly" - step into its context to make a joint.
- "This part has no live geometry" - its body did not build: fix the part, or use **Origin**.
- "A group needs at least two parts", "Width needs two walls and the part between them", "The walls face different
  ways" - pick what the words name.
- "Tangent holds a distance equal to the radius, so it needs a cylinder and a plane".
- "This motion has no range to play" - the joint does not move there, or its limits leave no room.

## See also

- [The second lesson: an assembly](start/02-assembly) - the same joints, step by step.
- [Joint limits and drives](assembly/03-limits-drives) - so a mechanism moves within bounds.
