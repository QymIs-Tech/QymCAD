# Projection

The mode on the bar: **Edge** - click the edges of a body one after another; they gather in a set (a second click
drops an edge), the bar counts them, and **Enter** lays them into the sketch and puts the tool down; **Esc** lets them
go. **Face outline** takes the whole outline of a face at once, its holes too, with one click: the face clicked, or,
with a click beside every face, the face the sketch stands on. The body may be this part's own or another part of the assembly.

- **As construction, linked** (ticked at first): the curves come in as construction and follow the body. Untick it for
  plain geometry, laid once where the edge stands and tied to nothing.
- **Pick in 3D**: the view turns into the space while the tool is in hand - turn it and click the edges and faces of
  any body shown, of another part too ("In context" shows the parts around). The sheet comes back when the tool is put
  down. The ticks stay as you leave them.

Each edge comes in as its own curve: a straight one as a line, a circle seen square as a circle, an ellipse and a
circle seen at an angle (a hole in an inclined face) as an ellipse, any other edge as a spline. Dimensions, a tangency
and a point on a curve go on them as on curves drawn by hand.

![The outline and the hole circle are taken from the body: real sketch entities, not a backdrop.](img/sketch-project.png)

## What it is for

So that a new sketch stands on geometry that already exists: a hole coaxial with a boss, a cut-out
along the edge of a flange, a groove along a rib. Tracing that by hand means typing the same numbers
a second time and losing the link to the original.

## A projection is driven

A projection is not redrawn: it **follows** the body. Change the part higher up the history and the
outline in the sketch moves with it, and so does everything built on it.

That is why a projection cannot be dragged by hand: it has no degrees of freedom of its own, the
source sets them.

Draw from it as from any line: the pointer snaps to its corners, its middles and along it, and the line drawn is tied
there - when the body changes, what is tied to the projection follows it. Dimensions and constraints put on it hold the
same way. A fillet or a chamfer put on the body higher up the history comes into the projection as its arc or its line,
and what was tied to the sides stays on them.

An edge may become a curve of another kind: the plane of the sketch is tilted and a circle is seen as an ellipse, a
straight edge is bent and becomes a spline. The curve in the sketch is laid again as the new kind, and what is tied to
it goes over to it: a point stays on the curve, a tangency stays a tangency, a common centre stays common. What does
not fit the new curve (a parallel to an arc, the radius of an ellipse) is removed, and the status line names what was
removed: put a new one on the curve if it is needed, or undo the change.

A line, a rectangle or a circle drawn on a thin grey edge of a body under the sketch stands there and takes nothing in:
an edge comes into the sketch by the projection alone. No other tool takes an edge in, the dimension included: to
measure from an edge, project it first.

## Making it ordinary or construction

- **Construction**: pick a projected line and press **X**, or right-click it and press **Construction / normal (X)**. It is
  drawn pink, dashed and thin, and still follows the body.
- **Ordinary geometry**: pick it, right-click and press **Make ordinary geometry**. The curves stay where they are, are
  dragged and dimensioned as any line, and the body no longer moves them.
- **Cut**: delete a projected line, trim it or break it - only that line lets go of the body: what is left of it is
  ordinary geometry, held level, upright and square where it stands so. The other lines of the outline still follow
  the body.

## If it did not work

- A line of the projection does not follow the body any more - it was made ordinary geometry, cut, or the edge it came
  from is gone from the part. It is ordinary geometry now: project the edge again if it should follow.
- A projected line does not drag - that is right while it is projected; make it ordinary geometry first.
- An edge of another part cannot be clicked - tick **Pick in 3D** and turn the view to it, with that part shown.

## Another part's geometry

When one part's sketch stands on another part's geometry, an explicit **external reference** appears
between them. It shows in the properties of the part and can be broken — [more](assembly/06-external-refs).

This is top-down design: the bracket's dimensions come from the housing instead of being retyped
into it. Move the source part in the assembly and the outline follows.
