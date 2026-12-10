# Circular pattern

![Eight copies round a circle: the distance from the axis is set by the part itself.](img/part-array-circular.png)

## How to do it

1. Select a body and press **Circular pattern** - or press the button and click the body. Features picked in the tree
   are repeated instead of the whole body.
2. Pick the axis in the view: a datum axis, a straight or round edge, a cylindrical face (its axis is taken) or two
   points one after the other. Until one is picked the bar reads **Z (world)** - the pattern turns about the world
   Z axis.
3. The box holds **Copies** (6 at first) and **Angle** (360 at first): the copies are spread evenly over the angle. A
   sector of 90° puts, say, four holes on a quarter of a flange.
4. **Enter** applies, **Esc** cancels.

**As new bodies** (ticked at first) makes every copy a body of its own; unticked, the copies merge with the body.

An axis taken from the part follows it: the pattern stays coaxial after any edit.

## If it did not work

- "The points coincide — an axis cannot be built" - click two different points.
- "This edge belongs to another part" - turn on **In context** in the path bar to take it as the axis.
- "A pattern of one instance is the body alone" - set two or more copies.
- "A pattern of ... instances is past the limit of ..." (10 000 in all) - lower the count.
- The copies went to the wrong place - the wrong axis is taken: look at what the bar says, and pick again.
- A count takes at most 150 copies along one direction; past that the field refuses it.
