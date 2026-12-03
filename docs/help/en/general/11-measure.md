# Measuring

The tool is there in a sketch, in 3D and in an assembly.

![The wall of the hole is clicked and the program answers with a diameter: it works out what you asked.](img/measure.png)

The button is **Measure** in every workbench (in a part, key **I**).

- **In a sketch** - two clicks: the distance between points.
- **In 3D** - click **vertices, edges and faces**, two elements at a time; one element clicked reads its own size.
  The answer also gives the run along X, Y and Z (Δ). **Esc** leaves.
- **In an assembly** - the same **Measure** button on the bar of the assembly: click elements of different parts,
  and the distance is worked out between the parts as they stand in the assembly.

## What the program works out

The answer depends on WHAT you clicked — there is no separate switch:

| clicked | answer |
|---|---|
| two vertices | distance |
| an edge | length |
| a circle or a cylinder | diameter |
| two faces or two edges | the distance if they are parallel, otherwise the angle |

If a pair has no number - a curved edge, for example, has no single distance - the program says so: "There is no
number for this pair". Pick vertices, straight edges or flat faces.

## Measuring changes nothing

It is **a question, not an action**: no node appears in the timeline, the document is not marked as
changed, there is nothing to undo. That is what separates it from a sketch dimension: a dimension HOLDS
the geometry, a measurement only reports where it stands right now.

## When you want a dimension instead

If the number should also hold the part, add a dimension in the sketch. To see a value without pinning
anything, make the dimension **driven**: it shows what is measured and holds nothing.

## A miss

A click that lands on nothing does not stay silent: the program says a vertex, an edge or a face is
what it wants. The tool is not dropped — click again straight away.
