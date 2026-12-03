# Loft

![A transition from a square at the bottom to a circle at the top — one operation.](img/part-loft.png)

The body passes through sections in order: an adapter from a circle to a square, a blade, a streamlined housing.

## How to do it

1. Select the first section and press **Loft**. A section is a sketch, a contour of it, or a flat face of a body (of
   another part too, seen in context).
2. Click the next sections in order - at least two. Each stands on the bar as a row, "1:Sketch 2", with a cross that
   takes it out; a sketch of several contours shows its contour, "c2/3", and a click on it lays the sketch flat to pick
   another. The bar counts them: **sections: N -> Enter**.
3. In the bar choose **Faces** - **Smooth** or **Ruled** (straight transitions between sections) - and the
   **Result**: **Add**, **Cut**, **Intersect** with the active body, or **Surface**.
4. **Enter** applies, **Esc** cancels.

## The order of sections is the shape

Sections are joined in the order they are picked. Mix the order up and you get a twisted body.

Usually each section lies on a datum plane of its own: move the plane and the adapter stretches.

## Sections with holes

A section with a closed outline inside another one - a ring, a plate with holes - is lofted with its holes: each hole
runs through to the nearest hole of the next section, as an extrusion carries its holes. Two rings make a tube.
Sections may hold different counts of holes: a hole with no hole in the next section narrows to a point on it - a
ring lofted onto a disc leaves a cone-shaped pocket.

## Along a path

To run the sections along a curve, click the path after the sections: an open curve of a sketch or edges of a body in
the view (or the row of a sketch of no closed contour in the tree). The loft tells the path by itself: a closed contour
or a flat face is a section, an open curve or an edge is the path; a closed curve clicked once two sections are held is
the path too (a loft along a ring). The sections follow the path, each where it stands on it - two circles at the ends
of an arc make a bent tube. Along a path the walls follow the path: **Smooth** and **Ruled** make no difference there.

## Surface

**Surface** is the same outline without caps on the end sections: a shell with no volume. That is how a side, a hood,
a transition between two outlines are made. It becomes a body later — by [thickening](part/15-thicken) or
[stitching](part/23-stitch) with neighbouring sheets.

## If it did not work

- "A loft needs at least 2 sections" - you picked one. Click another section.
- "Two sections lie in one sketch" - each section comes from a sketch of its own. Draw the second outline in another
  sketch, on its own plane.
- "Click the contour of ... on its sheet: it holds several" - that sketch has several contours: pick the one that is
  the section.
- The bar says "no active body!" - **Add**, **Cut** and **Intersect** work with the active body of the part, and there
  is none yet: choose **Surface**, or build a body first.
- The body is twisted - the sections were picked out of order. Open the loft with a double click and pick again.
- A hole closes where you did not want it - give the next section a hole of its own for it to run to.
- The closer the sections are in their number of corners, the smoother the transition: a circle and a square join
  well, a circle and a star - as it happens.

## See also

- [Sweep](part/03-sweep) - one section along a path.
- [Thicken](part/15-thicken) - a surface into a body.
