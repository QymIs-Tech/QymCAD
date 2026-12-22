# Dimensions

![The same rectangle before and after dimensions: labels appear, and the fixing glyph in the corner.](img/sketch-dimensions/)

## How to place one

- **Dimension** (key **D**): a click on a line gives its length, or pick two points. Where you pull the label with the
  pointer decides the dimension - along the points, horizontal or vertical. What a click takes decides the rest: a
  circle gives its Ø, an arc its R, an ellipse its major semi-axis; a point and a line, two parallel lines, a line and
  an axis give their distance. An edge of a body is not dimensioned directly: project it first with **Projection**,
  then dimension the line it lays - its own size is laid as a reference, a distance from it to the sketch drives. The bar also offers **Arc length dimension** and **Tangent dimension (edge to edge)**.
- **Angular dimension**: **by 2 lines** (the angle between them, more than 0 and less than 180°) or **by 3 points** -
  A, the vertex, C (less than 360°).
- **Radius / diameter**: a click on a circle or an arc; the R/Ø list by the number picks one or the other. A curve already sized gets
  its value edited, not a second dimension.

A placed dimension opens its box: type a number or a formula - `50`, `w/2` - and press **Enter**; the **ref.** tick
makes it a reference. A double click on the label opens the box again in the Dimension tool.

## Where the label stands

Any label — of a length, a radius, an angle — can be taken with the mouse and led to where it reads well; the geometry
does not move. A length's text runs along its dimension line; led past an arrow it stands on a shelf, the dimension
line running on to it. A radius's or a diameter's text stands on a shelf past the bend of the leader; lower it inside
the circle and it lies along the dimension line itself, lead it out past the circle and it goes back onto the shelf.
An angle's label takes its arc along: farther from the vertex, a bigger arc. Lead the label past a side
of the angle and the arc runs on to it, and a short side reaches the arc with a thin extension line. **Ctrl+Z** undoes
a drag in one step.

## A dimension is a constraint, not a label

A dimension **holds** the geometry: change the number and the shape changes. That is why dimensions remove degrees of
freedom, and why they are not added "for looks".

## A formula and a name

The field takes an expression: `40/2`, `w*2`, `len+5`. Names come from the document's parameters
(**Parameters (names and formulas)** in the panel of the sketch). A dimension can get a name of its own in the
**Driver** field — it then becomes a parameter
itself, and other dimensions and parts can refer to it in a formula.

## What a label says

By default a label is the value alone. The **Dimensions** group of the **Sketch** page of the settings has two
switches: **Show the name of a dimension** — a
named dimension reads `w = 110`; **Show the formula of a dimension** — a dimension set by a formula reads
`2*w+10 = 110`; both together give `w = 2*w+10 = 110`. The Smaller and Larger buttons there change the size of the labels.

The text stands beside the dimension line and never crosses it — on the side away from the geometry: a dimension
above the part is written above its line, one below it below. The **Text of dimensions** choice there sets
**Along the dimension line** (a vertical dimension's text stands upright, read from the bottom up) or **Level**. When it does not fit between the arrows it is carried
past an arrow onto a shelf; a radius or a diameter has its text on a shelf after the bend of the leader.

## Reference dimensions

If a dimension would be redundant (the same is already set by other constraints), the program makes it a
**reference**: it shows the measured value but holds nothing. The panel then counts them: "(i) redundant dimensions: N
(the values agree - these are references, not an error)". If a dimension **conflicts** with the existing ones -
"Dimension conflict: the value contradicts the geometry" - the conflicting constraints turn red in the list
**Constraints and dimensions** of the panel; a conflicting dimension has a ruler button there whose hint begins
**Make it a reference** - or remove another constraint of the conflicting set. A dimension that defines the geometry
cannot become a reference, and says so. A value the constraints cannot take at all is rolled back: "The dimension
does not fit".

## See also

- [Parameters and formulas](general/05-parameters) — how to use names across the part.
