# qymcad-pick

Layer: 5 view

## Owns
What is under the pointer: the one door that answers it for the hover, the click, the drag and the box alike, on the
sheet of a sketch and in the 3D view. It owns the hit as data (`Hit`: a record of the document, a quadrant, a middle, a
crossing, a node of the grid, an axis of the sheet, a plane, a glyph, a handle, a row of the tree, empty ground), which
a tool turns into a point inside its own edit, since picking has no way to write the document; the only pick radii of
the program (`ReachTable`, by the role of the thing and the person's pick precision); the wish of the tool in hand
(`Wants`: what kinds it takes and where it looks), which also answers whether a selection made before the tool fits it;
the snap of the cursor while drawing (points, middles, quadrants, crossings, places on curves,
the touch of a line drawn from a point, the axes, the grid) and the tie a drawing tool makes to it; what a box drawn on
the sheet or in space takes, as a window or a crossing box; the centre lines of whole circles; and the layouts drawn
over the view that the pointer takes (linear, radial, angle and arc-length dimensions with their arrows and captions,
the tangent handles of a spline, the badges of the constraints, plain lists of elements), each one value the drawing
paints and the pick hits, so a thing is taken where it is seen and a thing not shown is not taken.

## Doors
The hit under the pointer:
- `pick_sheet`, `Hover::on_sheet` - the hit on the sheet of a sketch for the tool's wish; the hover is the same call,
  so what lights is what a click takes
- `pick_over_sheet` - of the same hit only what stands over the sheet: a handle, a text, a glyph - asked
  before the cursor snaps to what is drawn on it
- `space::pick_space`, `Hover::in_space`, `SpaceScene`, `space::FacesSeen` - the hit in the 3D view over the one scene
  and the camera; a face taken the nearest seen from its front, or through the near faces (the back wall from inside);
  the inside of a window through a body, where no face lies, gives the nearest edge of the tightest rim round the pointer for
  a wish with `WantKind::Opening`
- `space::pick_clicked_handle` - the handle that is only clicked under a click, taken before what lies under it
- `space::faces_under` - every face under the pointer along the ray, nearest first: what "Select other" steps through
- `space::surface_under` - the point of the nearest solid surface of any item under the pointer, one never picked
  (the table of a machine) included: where a click on empty-looking ground lands
- `space::beyond_context` - what a refused click stood on: the thing of a component beside the one worked in
- `Hover`, `PointerAt` - what the pointer stands over this frame; where the pointer is and which modifier keys are held

What a hit names:
- `Hit`, `Hit::kind`, `Hit::picked`, `Hit::picked_on`, `Hit::picked_at` - what a pick found, its kind as a tool
  wishes for it, the selection's `Picked` of it (in an open sketch, an axis of the sheet as the guide of its frame),
  and where on the thing the hit stood
- `SketchHit`, `SketchHit::kind`, `SketchHit::record`, `QuadrantSide`, `SheetAxis` - what a pick found on the sheet,
  the record it names if any, the quadrant of a round curve, an axis of the sheet
- `PlaneRef`, `AxisRef` - a plane or an axis picked in the 3D view
- `EmptyPlace`, `EmptyPlace::kind` - a click on empty ground, and the kind of place a tool takes it as

What the sheet shows to a pick:
- `SheetScene`, `SheetSketch` - the sheet as it stands in one frame: the sketch shown, how it lies on the screen, the
  layouts drawn over it
- `SheetPoint`, `PointRole`, `SheetCurve`, `SheetText`, `SheetContour` - the points, curves, texts and closed contours
  a sketch shows, only what is drawn
- `SheetReference`, `ReferencePoint` - an edge of a body the sketch refers to, laid on the sheet as the run of its
  points

Snapping while drawing:
- `snap_sheet`, `SnapAsk`, `SnapSettings`, `Ties`, `Inference` - where the cursor snaps on the sheet, by the person's
  snapping choices and whether the tool ties its points
- `Snapped`, `Snapped::hit`, `SnapKind`, `CrossedWith` - where the cursor snapped and to what; the one door from a
  snap to the hit a drawing tool lays its point at

Boxes:
- `in_box_sheet`, `space::in_box` - what a box drawn on the sheet or over the 3D view takes, for the tool's wish
- `ScreenBox`, `ScreenBox::rule`, `ScreenBox::rect`, `BoxRule` - a box from the button down to the pointer: leftwards
  a crossing box, any other way a window

How far the pointer reaches:
- `Reach`, `Reach::ALL`, `ReachTable`, `ReachTable::px`, `Px` - the radius of a pick by the role of what is aimed at
  and the person's precision, in logical points

What the tool in hand takes:
- `Wants`, `Wants::takes`, `Wants::takes_item`, `Wants::takes_sketch`, `Wants::sharp_edges_only`, `accepts` - the
  declared wish of a tool, read by the pick and by the hand-over of what was selected before the tool was taken;
  `Wants::takes_item` is the one rule of which item of the scene a pick may take: one taken at all (the table of a
  machine never, `qymcad_scene::Pickable`), one its scope takes, and what a workbench lays (a copy, its faces, edges
  and vertices) only for a wish with `WantKind::Laid`
- `WantKind`, `SketchKind`, `SketchKind::ALL`, `PlaceKind`, `PickScope`, `PickScope::takes` (whether a scope takes a thing standing as it does) - the kinds of things, of sketch items and of
  empty places a tool takes, and where it looks (anything shown, or only the component worked in)

Layouts drawn and hit from one value:
- `HitLayout`, `id`, `elements` - a set of drawn elements the drawing paints and the pick hits
- `LayoutElement`, `LayoutId`, `ElementId`, `ElementRole`, `HandleKind`, `HitShape`, `HitShape::distance`, `LabelBox`,
  `Showing`, `ElementList`, `DimensionOf` - one element, its shape and role, whether it is drawn; whether a handle is
  an arrow, a ring or a ball (`HandleKind::Dot`, only clicked), a handle only clicked carrying its kind
  (`ElementRole::ClickedHandle`) - a ball taken before every other handle, an arrow only clicked after those dragged; how far a point is from a shape; a plain list of elements (notes, badges, the handles of a
  tool); whether a dimension is a record or a draft never hit
- `ScreenSegment`, `ScreenSegment::distance_to`, `ArrowHead` - a straight piece on the screen and how far a point is from it, and the head of a dimension's arrow

Dimensions laid out on the screen:
- `LinearDimension`, `LinearDimension::lay`, `PointLineDimension`, `PointLineDimension::lay` - a distance between two
  points (aligned, level or upright) and from a point to the straight of a line
- `EdgeDistanceDimension`, `EdgeDistanceDimension::lay`, `EdgeDistanceDimension::places`, `EdgeEndAt` - a distance
  between two circles, each end at the centre or at the near or far edge
- `CurveDistanceDimension`, `CurveDistanceDimension::lay` - a distance from a point or a curve to a curve of any kind
- `DimensionLayout`, `DimensionLayout::first_extension`, `DimensionLayout::second_extension`, `DimensionLayout::line`,
  `DimensionLayout::caption`, `DimensionLayout::shelf`, `DimensionLayout::heads`, `CaptionSize`, `TextTurn` - a linear
  dimension laid out: its extension lines, line, arrows, caption box and shelf
- `RadialDimension`, `RadialDimension::lay`, `RadialLayout`, `RadialLayout::line`, `RadialLayout::leader`,
  `RadialLayout::caption`, `RadialLayout::shelf` - a radius or a diameter laid out
- `AngleDimension`, `AngleDimension::lay`, `AngleSides`, `AngleSides::at_vertex`, `AngleSides::of_lines`,
  `AngleRays`, `AngleLines`, `AngleSide` - an angle at a vertex between two rays, or between two lines that share no
  vertex
- `AngleLayout`, `AngleLayout::arc`, `AngleLayout::heads`, `AngleLayout::extensions`, `AngleLayout::caption` - an
  angle laid out: its arc, arrows, extension lines and caption
- `ArcLengthDimension`, `ArcLengthDimension::lay`, `ArcLengthLayout`, `ArcLengthLayout::arc`,
  `ArcLengthLayout::extensions`, `ArcLengthLayout::heads`, `ArcLengthLayout::caption`, `ArcLengthLayout::mark` - the
  length of an arc laid out, with the arc-length mark over its caption

Handles, badges and guides:
- `SplineHandles`, `SplineHandles::lay`, `HandleLayout`, `HandleLayout::handles`, `SplineHandle` - the tangent
  handles of a spline laid out on the screen
- `ConstraintBadges`, `ConstraintBadges::lay`, `BadgeLayout`, `BadgeLayout::badges`, `PlacedBadge` - the badges of
  the constraints of a sketch, spread so they do not stand on one another
- `BadgeRow`, `BadgeGlyph`, `BadgeGlyph::as_seen`, `BadgeAnchor`, `BadgeStanding`, `ShowConstraints` (of the badges and of the dimensions alike) - one badge to lay out, what it shows (as a turned view shows it),
  where it stands, whether it is in conflict, and the switch that shows the constraints (only the conflicts and the
  constraints of the geometry worked on, `ConstraintBadges::near`, while it is off)
- `centre_lines`, `centre_lines_of`, `CentreLine`, `CentreWay` - the centre lines of the whole circles of a sketch, or of the curves given, drawn and snapped to from the one formula
  from one list

## Must not
- depend on egui, eframe, wgpu or `qymcad-words`
- write the document: a quadrant or a midpoint is a description the tool turns into a point inside its own edit
- name a radius of its own: hit code names a role and asks `ReachTable`
- pick a thing the scene does not show
- hold a second rule of what is shown: it reads the one scene
