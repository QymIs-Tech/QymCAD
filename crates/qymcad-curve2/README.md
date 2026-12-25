# qymcad-curve2

Layer: 1 geometry

## Owns
Plane geometry of sketches, profiles and drawings: one exact curve type and one function per job on it. `Curve` is THE 2D curve of the program (a segment, a circle or an arc, an ellipse or an arc of one, a clamped cubic B-spline): sketch entities, profile edges handed to the kernel, offsets, trimmed pieces and imported drawings are all `Curve`s. On a curve the crate evaluates points, tangents and derivatives, lays a polyline within a sag, measures the length, finds the nearest place, the quadrants and the half-way point, cuts a piece, reverses, maps, scales and stretches it to another curve, and finds where curves meet (crossing or touching, one pair, a whole list, or a curve with itself). It builds and edits B-splines (through nodes as a sketch draws them, fitted or approximated by least squares, Bezier pieces, knot insertion, joining, pieces). It rounds and chamfers the corner of two curves and finds the circles touching both, offsets a curve or a chain, and keeps rigid maps of the plane (`Map2`: shift, turn, mirror). A `Contour` is a chain of exact curves with a tag per edge (its points derived, never stored), with its area, centroid, box, winding and containment, and its form as a bulge polyline. The crate finds the regions a set of curves encloses, combines regions by booleans, decides which point loop holds which, welds points and joins loose edges into contours, encodes a profile for the kernel (`wire`), lays out the corners of a regular polygon, builds the plane profiles of thread standards and augers with their standard pitch tables, and turns text in a font into outline loops (reading the faces and names a font file holds).

## Doors
- `Curve`, `Segment2`, `Segment2::nearest_share`, `Segment2::distance`, `Segment2::line_distance`, `Arc2`, `EllipseArc2`, `BSpline`, `Sweep`, `Span`, `Ends2` - THE plane curve and its kinds; the nearest place of a segment to a point and how far the point stands from it and from its whole straight
- `Curve::at`, `Curve::tangent`, `Curve::velocity`, `Curve::acceleration`, `Curve::range`, `Curve::ends`, `Curve::held`, `Curve::is_closed`, `Curve::is_finite` - points, tangents and derivatives along a curve
- `Curve::length`, `Curve::bounds`, `Curve::polyline`, `Curve::polyline_along`, `PointAlong` - the length, the box, and the points laid within a sag (`tol::sag_for_radius`), alone or each with its share of the way along
- `Curve::held_in` - a box the curve cannot leave, read off its numbers without laying it
- `circle_through`, `ThreePoints`, `Circle2` - the circle through three points of the plane (an arc or a circle drawn by three points, an arc whose middle is dragged with its ends kept); `None` for points on one line
- `circle_round` - the least circle that holds any number of points (the thinnest round bar a shape is cut from)
- `Curve::piece`, `Curve::reversed`, `Curve::mapped`, `Curve::scaled` - a piece between two parameters, the curve run the other way, taken through a `Map2`, scaled about a point
- `Curve::nearest`, `Curve::nearest_within` (or none past a distance), `At`, `Curve::quadrants`, `Curve::half_way`, `Curve::at_length`, `Curve::lies_along`, `Curve::touching_share` - the nearest place to a point, the quadrant points, the middle by length and the place at any length along, whether one curve lies along another
- `Curve::meet`, `Curve::meet_itself`, `crossings_near`, `Nearby` (the crossings of a list of curves about a place, each curve laid once), `MeetReach`, `Meeting`, `ListedMeeting` - the one intersection engine; regions, trim, corners, offsets and snapping all use it
- `Curve::way_on`, `Curve::stretched`, `End` - the way a curve goes on past an end, and the curve stretched to meet another
- `Curve::halves_at`, `Curve::halves_leaving`, `Half` - the pieces of a curve leaving a crossing, as a cut there leaves them
- `rounding`, `rounding_within`, `radius_measuring`, `Rounding`, `Rounding::measured`, `RoundingMeasure`, `ArmPair` - the fillet of a radius in the corner two curves make, its chord and the length of its arc, and the radius that gives either
- `chamfer`, `ChamferLegs`, `ChamferCut` - where a chamfer cuts the two arms of a corner
- `Curve::centres_touching` - the centres of the circles of a radius touching two curves
- `Curve::offset`, `Contour::offset`, `Contour::offset_joined`, `Offset`, `OffsetSide`, `LineJoints` - the one offset of a curve or a chain; an inward offset past the radius is a refusal
- `Region::shrunk` - a region with holes shrunk by a distance, as the regions it leaves (its outer loop laid in, its holes grown, joined and taken out, a place they close round kept): the rings a pocket is cleared along
- `Region::grown` - the same grown: every place no farther than a distance from it, a hole the growth fills gone: where a cutter may go past the open edges of a flat area
- `OffsetSide::other` - the other side of a curve
- `Region::transformed`, `Region::untagged`, `Contour::untagged` - a region or a contour carried by a map, or with no tags on its edges
- `Region::common` - what two regions both cover, as regions
- `Contour::as_lines` - a contour laid as straight lines within a sag, each line keeping the tag of its edge: what a strategy reads many times runs on exact, cheap distances
- `Contour::widened` - a contour as wide as a stroke: everything within half the width of it, as regions, round at the ends of an open one: a slot wider than its cutter
- `Arc2::from_ends`, `Arc2::share_of`, `EllipseArc2::between_ends`, `EllipseArc2::eccentric_of`, `EllipseArc2::of_conjugate`, `Conjugate`, `Sweep::between`, `Sweep::of_radians` - an arc from its centre and ends, the eccentric angle of a point on an ellipse, the ellipse of two conjugate semi-diameters by its square axes, the sweep between two angles, the share of an arc at the direction of a point
- `regions_by_depth`, `LoopsRefusal` - the regions loops bound by how deep each stands in the others, whatever their order and way round; loops that cross are a refusal
- `BSpline::new`, `BSpline::through`, `BSpline::tangents_through`, `BSpline::hermite`, `SplineThrough`, `NodeTangents` - a spline of knots and poles, the spline through nodes as a sketch draws it, and back to nodes
- `BSpline::fit`, `BSpline::approximate`, `FitSample`, `Approximation` - a spline fitted to samples by least squares, or approximating any curve within a tolerance
- `BSpline::bezier`, `BSpline::beziers`, `BSpline::of_spans`, `CubicBezier`, `CubicSpan` - Bezier pieces and Hermite spans to a spline and back
- `QuadraticBezier`, `CubicBezier::raised` - a quadratic Bezier (a TrueType glyph, an SVG path) raised to the cubic it is
- `BSpline::inserted`, `BSpline::without_knot`, `BSpline::piece`, `BSpline::clamped_over`, `BSpline::over`, `BSpline::joined`, `BSpline::closed`, `BSpline::reversed`, `BSpline::mapped` - knot insertion and removal, a piece, a reparameterisation, two splines joined
- `BSpline::knots`, `BSpline::poles`, `BSpline::inner_knots`, `BSpline::spans`, `BSpline::derivatives`, `Derivatives` - what a spline holds and its first two derivatives
- `Map2::shift`, `Map2::turn`, `Map2::mirror`, `Map2::between`, `Frames`, `Map2::then`, `Map2::inverse`, `Map2::point`, `Map2::point_over` (a point over the plane, its height kept), `Map2::vector`, `Map2::handedness`, `Map2::same_as` - a rigid map of the plane; the map that lays the 2D coordinates of one plane frame on those of a coplanar one
- `Contour::new`, `TaggedEdge`, `Closure`, `Winding`, `Winding::of_signed`, `Winding::turned_over`, `Contour::edges`,
`Contour::closure`, `Contour::canonical`, `Contour::transformed`, `Contour::renamed` - a chain of exact curves with a
tag per edge, turned to a winding, carried by a map or told by other tags without being laid again
- `Contour::signed_area`, `Contour::centroid`, `Contour::bounds`, `Contour::length`, `Contour::contains`, `Contour::runs_at` (the runs of a level line inside: a grid asks once a row), `Contour::holds_whole`, `Contour::smallest_holder`, `Contour::points`, `Contour::as_circle`, `Contour::at_length`, `Contour::nearest_station`, `Station`, `Contour::distance_to` - what is read off a contour, the place at a length along it, the place nearest a point and how far a point stands from it; `holds_whole` - whether the whole of another loop lies inside (a stroke laid over a letter is no hole of it); `smallest_holder` - the smallest of other loops that holds it whole
- `Contour::of_bulges`, `Contour::bulges`, `Bulge` - a contour from a bulge polyline and back
- `arrange::regions`, `arrange::regions_laid`, `arrange::walked`, `arrange::tied`, `arrange::TaggedCurve`, `arrange::Region`, `Region::contains`, `Region::runs_at`, `Region::distance_to` - THE regions a set of curves encloses, the walks round the faces, the curves tied to a group, the curves drawn again on top of others (`Regions::covered`), and the region each lies directly inside (`Regions::inside`)
- `arrange::KeptArrangement`, `KeptArrangement::regions_laid`, `KeptArrangement::regions_followed`,
`KeptArrangement::carried` (a drawing moved as a whole carries its regions), `KeptArrangement::follow_from`,
`KeptArrangement::follows` (the regions a drag begins from), `KeptArrangement::spread_on`,
`KeptArrangement::changed_groups`, `KeptArrangement::begin_from` (what another memory knows, for one that begins) - the
regions of a drawing found again and again, bit for bit what `regions_laid` answers: each group of curves cut and walked
again only in the part of it whose curves meet one that changed, and a group shifted or turned as one, no curve of it
cut, made of its curves as they stand; `KeptArrangement::tagged`, `Regions::tagged` - the same told by other tags;
`KeptArrangement::changed_groups` - the curves tied to what changed since the drawing before, from the groups kept, what
`tied` gives, the pairs of boxes tried only round what changed
- `arrange::meeting_boxes`, `arrange::BoxGrid`, `BoxGrid::of_boxes`, `arrange::reach_boxes` - which boxes may meet, without a look at every pair, and the boxes of reach of curves as the arrangement reads them (two curves that meet have boxes that meet)
- `boolean2::apply`, `boolean2::apply_as_laid`, `boolean2::Op`, `boolean2::Operands` - union, subtraction and intersection of closed contours
- `polygon::holds_all`, `polygon::touches`, `polygon::Loops` - whether one loop of points lies inside another, or touches its boundary
- `polygon::RegularRing::corner`, `polygon::RegularRing::step`, `polygon::RegularRing::half_step`, `polygon::RegularRing::apothem_share` - the corners of a regular polygon, the turn between two of them, its half and the apothem over the corner radius
- `weld::Grid::new`, `weld::Grid::square`, `weld::Grid::weld`, `weld::PointSlot` - THE weld of points of the plane within a distance
- `weld::chains` - loose edges joined into contours by their welded ends
- `weld::stitched` - the lines and arcs of a sketch walked into runs as the sketch stitches them
- `wire::encode`, `wire::encode_curves`, `wire::ProfileWire`, `wire::WireEdge::curve` - a profile encoded for the kernel, and an edge record read back as a curve
- `thread::ThreadSpec`, `thread::ThreadSpec::geometry`, `thread::ThreadSpec::geometry_in`, `thread::ThreadSpec::blank_diameters`, `thread::ThreadSpec::fits_face`, `thread::ThreadSpec::cut_too_deep`, `thread::DEEPEST_OF_RADIUS`, `thread::runs_past`, `thread::ThreadOnFace`, `thread::ThreadGeom` - a thread as a person specifies it, its computed geometry and the blank and tap drill diameters, and the rules a thread is refused by against its face (not of its size, cut nearly through, longer than it)
- `thread::ThreadSpec::fit_overflow`, `thread::ThreadSpec::profile_overflow`, `thread::ThreadSpec::radial_relief`, `thread::ThreadSpec::mating` - whether the clearance and the groove fit the pitch, and the counterpart thread
- `thread::ThreadStandard`, `thread::metric_coarse_pitch`, `thread::tr_coarse_pitch`, `thread::metric_for_hole`, `thread::StandardSize::drilled_by`, `thread::StandardSize::tap_drill`, `thread::iso_261_rows`, `thread::iso_2904_rows` - the thread standards and their tables of standard pitches
- `thread::AugerSpec::flight_profile` - the axial section of an auger's flight
- `text::label`, `text::TextSpec`, `text::LabelLoop` - the outline loops of a text in a font, as a sketch writes a label: lines and spans of cubic B-splines, exact, each glyph filled by the non-zero rule so no two loops cross
- `text::nonzero_filled` - the loops of one glyph filled as a font fills them: strokes laid over strokes joined, a counter cut where no other stroke covers it
- `text::placed_loop`, `text::TextPlace`, `text::loop_lines` - a loop traced at 1 mm written at its place and height, and a closed loop of lines through points (the corners a file of schema 2 kept of a letter)
- `text::face_name`, `text::family_name`, `text::faces_in`, `text::writes` - what a font file holds: the names of a face, how many faces, whether a face can write a text
- `ContourRefusal`, `OffsetRefusal`, `SplineRefusal`, `arrange::LeftReason`, `weld::WeldRefusal`, `text::TextRefusal` - why a contour, an offset, a spline, a curve of an arrangement, a weld or a text was not made; each says itself through `Said`

## Must not
- keep a second 2D curve representation to convert to and from
- store points that the curves already give
- depend on egui, eframe, wgpu, `qymcad-words`, the kernel or a crate of a higher layer
- write words for the person: refusals (`OffsetRefusal`, `ContourRefusal`) say themselves through `Said`
