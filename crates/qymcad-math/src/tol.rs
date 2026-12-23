//! Every tolerance of the program, each with the reason for its value.
//!
//! A literal tolerance (`1e-9`) anywhere else is refused by review: the old tree had about 1500 of them in 14
//! different values, and two places that meant "the same point" disagreed by three orders of magnitude. A new
//! tolerance is added here, named for what it decides, with the measurement that chose its value.

use crate::{Angle, Length, Relative, Volume};

/// Shorter than this a displacement has no direction. Far below any modelling length (0.001 mm is the finest
/// geometry the kernel keeps) and far above rounding noise of unit-scale products (about 1e-16).
pub const DIRECTION: f64 = 1e-12;

/// The step of a central difference, as a share of the scale of what it is taken over (the range of a curve's
/// parameter, the size of a point): 1e-7 balances the truncation error (the step squared) against the rounding of
/// the difference (1e-16 over the step).
pub const DIFFERENCE_STEP: f64 = 1e-7;

/// Two points of a sketch closer than this are one point: the crossing of two curves, the end of a trimmed piece.
/// Crossings computed by Newton steps on laid pieces agree to about 1e-9 mm; 1e-7 mm leaves two decades of margin
/// and stays four decades under the kernel's own 1e-3 mm resolution.
pub const SAME_POINT: Length = Length::mm(1e-7);

/// A curve touches another (a line on a circle, an end stopping on a curve) when it passes within this share of the
/// larger radius involved, never less than this share of 1 mm. Sketch tangents are solved to about 1e-6 mm, but a
/// drawn tangent left free can sit up to 1e-4 of the radius off; the old arrangement used 1e-3 of max(r, 1 mm) and no
/// region was ever lost or invented by it on the example documents.
pub const TOUCH: Relative = Relative::of(1e-3);

/// The touch distance for curves whose larger radius is `radius` (a line counts as radius 0).
#[must_use]
pub fn touch_for_radius(radius: Length) -> Length {
    Length::mm(TOUCH.share * radius.mm.max(1.0))
}

/// Grid size for welding the ends of sketch curves into a planar arrangement. Ends that the solver meant to coincide
/// meet within 1e-6 mm after a solve; the weld absorbs them without merging distinct sketch points (the smallest
/// drawable gap is 0.01 mm).
pub const WELD: Length = Length::mm(1e-4);

/// THE WELD OF THE ENDS OF A SKETCH'S CURVES INTO ITS REGIONS: ends within 1e-3 mm close one loop, as the released
/// sketch welded the ends of a loop by their position - a corner on the origin, which the merge of coincident points
/// leaves alone as a point of the frame, kept a gap of 2e-4 mm, and a figure that looked closed refused to extrude.
/// The smallest gap a person draws is 0.01 mm, ten times wider. The width of [`PROFILE_WELD`]: a loop the sketch
/// closes is a wire the kernel heals.
pub const SKETCH_WELD: Length = Length::mm(1e-3);

/// Welding of profile edges handed to the kernel: the kernel heals gaps below 1e-3 mm, so the profile wire is joined
/// at the same distance and never hands it a gap it would refuse.
pub const PROFILE_WELD: Length = Length::mm(1e-3);

/// How far an approximated offset curve (ellipse, spline) may stray from the exact offset. 0.01 mm is below what a
/// person can place by hand at any useful zoom and keeps the fitted B-spline under a few dozen poles.
pub const OFFSET: Length = Length::mm(0.01);

/// The greatest coordinate a file reader accepts, and the bound every grid index is computed under. 1e7 mm is ten
/// kilometres; a coordinate past it is a broken file, and grid cells of 1e-4 mm over it still fit an `i64`.
pub const MAX_COORD: Length = Length::mm(1e7);

/// The residual under which an assembly joint is held. Placements are solved in millimetres and radians with turns
/// weighted by 1e3; 1e-7 is the residual the solver reached on every example document with room to spare.
pub const ASM_RESIDUAL: Length = Length::mm(1e-7);

/// The residual under which a sketch is solved. A residual above 1e-2 mm is visible as a gap at normal zoom.
pub const SKETCH_RESIDUAL: Length = Length::mm(1e-2);

/// The relative cut of rank decisions: in the sparse elimination of [`crate::linalg::rank`] (rows scaled to unit
/// length) a pivot below this share is zero, and in [`crate::linalg::least_squares`] a singular value below this share
/// of the largest is zero. Relative, so degrees of freedom and redundant constraints do not change when a sketch is
/// scaled by 1e-3 or 1e3.
pub const RANK: Relative = Relative::of(1e-9);

/// Two directions within this angle are parallel (plane against plane, axis against axis).
pub const PARALLEL: Angle = Angle::radians(1e-9);

/// Two normals within this angle are one way: two faces meet tangentially along an edge where their normals stand so
/// close at every station read, and a stop of a blend is cut across one angle where the angles of its cut keep so close
/// along its chain. The faces a fillet leaves meet to rounding (about 1e-12 rad) and its B-splines within 1e-7; an arc
/// drawn to meet its neighbours at an angle stands degrees off, a corner patch 2.5 to 3.3 deg; an imported part's faces
/// carry noise of 1e-5 rad.
pub const TANGENT: Angle = Angle::radians(1e-4);

/// A face lies on a plane when no point of it stands farther from the plane than this share of the face's own span.
/// The points of a flat face of a rebuild agree with its plane to rounding (about 1e-12 of the span); a curved face of
/// the smallest feature a person draws (a bulge of 0.001 mm over 10 m) stands a decade past it.
pub const FLAT_SHARE: Relative = Relative::of(1e-7);

/// The sag rule of a laid curve: the largest distance between a curve and the polyline drawn for it, as a share of
/// the radius, kept between [`SAG_MIN`] and [`SAG_MAX`]. 0.16 per cent of the radius gives about 50 segments on a
/// circle; the clamp keeps a 1 mm hole round and a 10 m ring cheap.
pub const SAG_SHARE: Relative = Relative::of(0.0016);

/// The finest sag of a curve laid to be measured, cut or written: by its radius ([`sag_for_radius`]), as the sides of a
/// boolean, as the chords of a path. A curve drawn is laid finer where it is seen near ([`SAG_DRAWN_MIN`]).
pub const SAG_MIN: Length = Length::mm(0.003);

/// The finest sag a curve is laid with, and that only to be drawn: [`SAG_MAX`] halved 14 times, a quarter of a point on
/// screen at 81 900 px/mm. A view zooms to 200 times the scale it was framed at, so a part 2 mm across is seen round to
/// the end of its zoom. [`SAG_MIN`] stands 1.2 px off at 400 px/mm, where a circle was drawn with corners. The points
/// this lays grow with the root of the scale: a circle is 2048 pieces at the end of any zoom.
pub const SAG_DRAWN_MIN: Length = Length::mm(SAG_MAX.mm / 16384.0);

/// The coarsest sag of a laid curve.
pub const SAG_MAX: Length = Length::mm(0.05);

/// How far a drawn curve may stand off the curve on screen, logical points: a quarter of a point, under what the eye
/// tells from the curve itself.
pub const SAG_ON_SCREEN_PX: f64 = 0.25;

/// THE SAG A CURVE IS DRAWN WITH AT A SCALE OF `px_per_mm`: [`SAG_ON_SCREEN_PX`] on screen, kept between
/// [`SAG_DRAWN_MIN`] and [`SAG_MAX`], and taken down to [`SAG_MAX`] halved a whole number of times, so a curve keeps
/// its points while the view is zoomed a little and every polyline of one view is laid by one sag. At 10 px/mm a circle
/// of radius 5 is drawn within 0.025 mm (64 pieces); [`SAG_MAX`] lays it with 32, and a circle of radius 1 with 16, at
/// every zoom.
#[must_use]
pub fn sag_on_screen(px_per_mm: f64) -> Length {
    if !px_per_mm.is_finite() || px_per_mm <= 0.0 {
        return SAG_MAX;
    }
    let wanted = (SAG_ON_SCREEN_PX / px_per_mm).clamp(SAG_DRAWN_MIN.mm, SAG_MAX.mm);
    let mut sag = SAG_MAX.mm;
    while sag > wanted && sag / 2.0 >= SAG_DRAWN_MIN.mm {
        sag /= 2.0;
    }
    Length::mm(sag)
}

/// The largest distance between a curve and its laid polyline for a curve of radius `radius`.
#[must_use]
pub fn sag_for_radius(radius: Length) -> Length {
    Length::mm((radius.mm * SAG_SHARE.share).clamp(SAG_MIN.mm, SAG_MAX.mm))
}

/// Two typed values closer than this are the same when judged against a limit: zero, whole, a range end. A formula
/// such as `0.1*30` lands 4e-15 off 3; 1e-9 absorbs any rounding of a formula of reasonable length and stays six
/// decades below the finest value a field shows (0.001).
pub const VALUE: f64 = 1e-9;

/// The z component of a unit normal above which its plane counts as lying flat (normal along world Z), and its frame
/// takes world X as its first axis. 0.999 is about 2.6 deg: the value stored sketches were laid out with; changing it
/// would turn the 2D coordinates of planes between 2.6 deg and the new value.
pub const FRAME_NEAR_Z: f64 = 0.999;

/// A placement whose rotation part differs from identity by less than this is identity.
pub const SAME_ROTATION: f64 = 1e-9;

/// A stored rotation part whose columns square to each other within this is kept as written: a rotation saved and
/// read is off orthonormal by rounding only, a few units of the last place (about 1e-16); a drift of 1e-12 left by a
/// chain of products is past it and is repaired.
pub const STORED_ROTATION: f64 = 1e-14;

/// A stored direction whose length stands within this of one is kept as written: brought to length one again, 39 % of
/// unit vectors moved in their last bit, the document read back had another key than the one saved and its cache was
/// refused (a file saved opened by a rebuild of every node).
pub const STORED_UNIT: f64 = 4.0 * f64::EPSILON;

/// Below this a change of volume is no change: the exact volume of a sound body is computed to about 1e-9 mm^3, and
/// a boolean whose tool missed the base was measured to leave the volume within 1e-7 mm^3 of where it was. 1e-6 mm^3
/// keeps a decade of margin over that and stays far below the smallest feature a person draws (a 0.01 mm cube is
/// 1e-6 mm^3).
pub const VOLUME_FLOOR: Volume = Volume::mm3(1e-6);

/// A change of volume smaller than this share of the tool is a touch, not a cut or a join. Measured: a square drawn
/// on the top of a block and cut 5 mm up, away from it, took 0.1 mm^3 of a tool of 500 mm^3 along the face it stood
/// on; a real cut takes most of its tool. A thousandth of the tool tells the two apart with two decades of margin
/// each way.
pub const CUT_TOUCH: Relative = Relative::of(1e-3);

/// How far a volume read to a percent may stand off the exact one: what a cut is first judged by, and what the kernel
/// integrates such a reading to. A reading whose own estimate of its error comes out larger is taken exactly instead,
/// so no reading to a percent stands further off. Measured in the release: the exact volumes of a cut of a propeller of
/// 80 faces, 51 of them splines, took 2.35 s of the 3.0 s the cut took; read to a percent they took 50 ms.
pub const ROUGH_VOLUME: Relative = Relative::of(1e-2);

/// How far the volume of a body rebuilt may stand off the volume of the mesh a file kept of it and still be the same
/// body: the two are tessellations of one shape at the same quality, and the step of a document holds its volumes to
/// 0.5 % (the largest seen on the examples 0.278 %).
pub const REBUILT_WITHIN: Relative = Relative::of(0.005);

/// The largest tolerance a repair of a result may leave, unless the body handed held a wider one: the gaps a solid is
/// sound within. Measured on the kernel: roundings and bevels leave 1e-7 on planes and cylinders, 2e-5 at the edges
/// and 1e-4 at the vertices of a rounding of a slanted hole or a slanted boss, 1e-4 at every vertex of a bevel; a
/// repair asked a largest tolerance of 1e-6 left an edge at 5.5e-6, so what it leaves is measured. A thousandth of a
/// millimetre leaves those a decade, and is the gap the ends of profile edges are joined across ([`PROFILE_WELD`]),
/// which the vertices of a body made of a profile hold.
pub const HELD: Length = Length::mm(1e-3);

/// Two ends of edges of a body closer than this are one vertex. Measured on the example documents: ends the kernel
/// shares come out equal to the last bit or within 1e-9 mm; 1e-6 mm leaves three decades of margin and still keeps
/// apart the ends of two edges of the smallest feature the program builds (0.002 mm, the finest deflection).
pub const SHARED_VERTEX: Length = Length::mm(1e-6);

/// Faces whose centres lie this close along an axis share the extreme of that axis: a stepped box has several top
/// faces at one height, and all of them are the top. The centres of coplanar faces of one build agree to rounding
/// (about 1e-12 mm on the example documents); 1e-6 mm is the vertex tolerance above, the finest distance the
/// topology of a body tells apart.
pub const EXTREME_SAME: Length = Length::mm(1e-6);

/// Faces whose areas differ by less than this share of the largest (and of 1 mm^2, whichever is larger) are all the
/// largest face of a body: two equal sides of a block come out within rounding of each other (about 1e-13 of their
/// area), and a real difference of size a person draws is above 1e-6.
pub const LARGEST_SHARE: Relative = Relative::of(1e-9);

/// "Exactly where it was picked": the centre of a face or the middle of an edge rebuilt with the same recipe lands on
/// the same point within rounding, so only a difference below half the smallest step a person types (0.001 mm) counts
/// as the same place when a name is found again by its place: a face moved by that step stands twice the cut away,
/// clear of the rounding of the step itself (10.001 - 10 is 0.000999999999999446). A file of the released program kept
/// the places of its picks from meshes in single precision, 1e-4 mm off at 1000 mm; past 4.8 m from the origin that
/// rounding is the coarser, and the search by place takes it instead. Past 9.7 m it passes the step itself: there a
/// face moved by 0.001 mm counts as where it was, a step a place kept in single precision cannot tell apart.
pub const PLACE_EXACT: Length = Length::mm(5e-4);

/// How far from 1 the cosine between two directions may be for them to count as the same way when a name is found
/// again by its place: 1e-6 is about 0.08 deg, far below any angle a person draws and far above the rounding of a
/// rebuilt normal (about 1e-12).
pub const SAME_WAY: f64 = 1e-6;

/// How far from 1 the cosine between a direction and a world axis may be for the direction to be named by the axis:
/// a millionth, as the released bar named the axes of a sketch (`sketch_axis_name`); a direction further off is one of
/// its own and keeps its own letter.
pub const ALONG_WORLD_AXIS: f64 = 1e-6;

/// The least cosine of the angle between the normals of two walls, either side, for them to count as facing one way:
/// a part held midway between two walls means something only along a normal they share, and walls facing different
/// ways have no midpoint. 0.999 is about 2.6 deg: the threshold the second wall of a width mate was refused by.
pub const WALLS_ONE_WAY: f64 = 0.999;

/// The most two clicks of a drawing may be apart, however far the view is zoomed out, to land on one place (the two
/// clicks of a double click on one node, a click on the first node of a spline closing it): the reach is 8 points of
/// the screen at the zoom of the click, never more than 0.4 mm, so a sketch drawn zoomed out never joins two points a
/// person placed apart on purpose, and never less than [`WELD`].
pub const ONE_PLACE_MOST: Length = Length::mm(0.4);

/// How far a line drawn by hand may lean and still take a tie by itself: level or upright (its rise against its run),
/// square to the line before it (the cosine between them), parallel to a slanted line of its shape (the sine
/// between them). 0.06 is about 3.4 deg, the released line tool's lean: one rule for every tie a drawing lays.
pub const DRAWN_LEAN: f64 = 0.06;

/// Below this sine of the angle between two lines a dimension takes them as running the same way: about 2.9 deg, the
/// tolerance the released dimension tool took a second line as parallel by, so the gap between two edges drawn by
/// hand is offered and a square edge next to the leader is not. Finer than [`DRAWN_LEAN`]: a dimension between two
/// lines that only nearly run one way would measure a slant.
pub const DIMENSION_PARALLEL: f64 = 0.05;

/// How far a normal or a tangent may turn and still be "the same way" for a description of a selection ("every face
/// parallel to this one", "the tangent chain of this edge"): 5 deg. A tessellated or snapped model carries that much
/// noise; a strict comparison would not find even the face picked among the strips of a cylinder, and would break a
/// tangent chain at every joint snapped by hand.
pub const DESCRIBED_TURN: Angle = Angle::radians(5.0 * std::f64::consts::PI / 180.0);
