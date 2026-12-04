# Body boolean

Select body A, press **Body boolean**, click body B. The action - **Cut A-B**, **Union** or **Intersect** - is chosen
under **Operation** in the bar; the bar reads which body is A and which is B. After **Enter** the result stays
selected.

![Two pieces of a block, the upper one moved into the lower, then the cut: the lower piece lost what the upper one took up - the shape came from a body, not from a sketch.](img/part-boolean/)

## Why it exists separately

The ordinary commands (extrude, cut, hole) work from a sketch: an outline gives the shape. A boolean
works with **two finished bodies** — where the tool is already built as a body rather than drawn as an
outline.

That is how you clear a pocket to the shape of a neighbouring part, subtract imported geometry from a
blank, or keep the volume two bodies share.

## Three actions

- **Cut A-B** - the volume of body B is removed from body A. Order matters: A minus B and B minus A are
  different results.
- **Union** — the two bodies become one.
- **Intersect** — only the shared volume is left. Often the shortest way to a complicated shape: two
  simple bodies overlapped, and you keep the middle.

## What happens to body B

In the same part it is **consumed**: after the operation the timeline holds the result, and the original body B is no
longer a body of its own. B can also be a body of another part while **In context** is on in the path bar; that part
keeps its body. You can see it in the body list — where there were two, one is left. Delete
the boolean node and both bodies come back.

## When it is the right tool

- The cutting tool is itself a body: an import, a primitive, a separately built shape.
- The shape is easier to get by intersecting two simple bodies than from a single outline.

## When it is not

When the shape comes from a sketch. A sketch cut stays tied to its outline: edit the outline and the
cut follows. A boolean ties two BODIES instead, so an edit of the original sketch reaches the result by
a longer road — through rebuilding both bodies.

## If it did not work

- "Pick body A (the base) first" - select body A before pressing the button.
- "The same body is picked twice" - B must be another body.
- "This body belongs to another part" - turn on **In context** in the path bar to take it.
- "The part has no body" - build a body first.
