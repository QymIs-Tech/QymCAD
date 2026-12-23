//! The round holes of a body drawn, along one way: every cylindrical face whose axis runs that way and whose material
//! lies outside it, read with its neighbours at its two rims into a hole drilled from its top - its axis, its exact
//! diameter, its depth, how it opens and how it ends; and by the same rules the rods, whose material lies inside. The
//! one job owned here: a body drawn -> its holes and its rods along a way, and the round faces left out with why.

use core::f64::consts::PI;

use qymcad_kernel_port::{FaceKinds, SurfaceKind};
use qymcad_math::measure::Segment3;
use qymcad_math::{Angle, AxisLine, Frame3, Length, Plane, Point3, Unit3, Vec3, tol};
use qymcad_mesh::EdgeShape;
use qymcad_mesh::cylinders::{CylinderSide, side_of_face};

use crate::{BodyDrawn, lines_on};
use qymcad_doc::NameId;

/// How near half a turn a wall is half a turn, radians: the corners of a half stand on its ends to the rounding of a
/// mesh kept in single precision, 1e-5 of a radius of 4 mm.
const HALF_TURN_SLACK: f64 = 1e-3;
/// How far towards the axis a face beside a wall leaves it to come into its circle, as the cosine of the way it leaves
/// by to the way to the axis: a face tangent to the wall leaves at 0, held to 3 deg for the facets a round one is laid
/// in.
const COMES_IN: f64 = 0.05;

/// What the holes are found in.
#[derive(Clone, Copy, Debug)]
pub struct HolesAsk<'a> {
    /// The body as drawn.
    pub body: BodyDrawn<'a>,
    /// The kinds and axes of its faces, as the kernel read them.
    pub kinds: &'a FaceKinds,
    /// The way a drill goes down, in the frame of the body.
    pub down: Unit3,
}

/// How a hole ends at its bottom.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HoleEnd {
    /// It comes out of the body.
    Through,
    /// A flat floor.
    Flat,
    /// The cone a drill leaves, reaching `length` below the end of the full diameter.
    Tip {
        /// How far the cone reaches.
        length: Length,
    },
}

/// Whether a narrower hole opens in the floor of a hole: the step of a counterbore.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoleStep {
    /// No hole opens in its floor, or it has none.
    Alone,
    /// Its floor is flat and a narrower hole on its axis opens there ([`HoleMouth::UnderStep`]).
    OverNarrower,
}

/// How a hole opens at its mouth.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HoleMouth {
    /// Straight into the face.
    Plain,
    /// Through a cone looking up: a countersink, `across` wide at its top, its flanks `angle` apart, its top `rise`
    /// above the mouth of the hole.
    Countersink {
        /// Its diameter at its top.
        across: Length,
        /// The whole angle between its flanks.
        angle: Angle,
        /// How far its top stands above the mouth of the hole.
        rise: Length,
    },
    /// On the flat floor of a wider hole on its axis: a counterbore `across` wide.
    UnderStep {
        /// The diameter of the wider hole.
        across: Length,
    },
}

/// A round hole of a body, in the frame of the body, drilled along the way asked.
#[derive(Clone, Debug, PartialEq)]
pub struct RoundHole {
    /// Its cylindrical faces, the least name first (two where the kernel split the wall in halves).
    pub faces: Vec<NameId>,
    /// The centre of its mouth, on the axis.
    pub top: Point3,
    /// The diameter, off the circle of its rim as the kernel read it.
    pub diameter: Length,
    /// From the mouth down to where the full diameter ends.
    pub depth: Length,
    /// How it ends.
    pub end: HoleEnd,
    /// How it opens.
    pub mouth: HoleMouth,
    /// Whether a narrower hole opens in its floor.
    pub step: HoleStep,
}

/// Why a round hole of a body is no hole drilled along the way asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LeftOut {
    /// Its axis runs another way.
    Tilted,
    /// It opens only the other way: the drill would come from below.
    FromBelow,
    /// No edge of its wall is a circle: a hole into a curved or a slanted face, whose mouth a drill does not meet
    /// square.
    NoRoundRim,
    /// Its bottom ends in a face a drill does not leave - a ball, a rounding, a slant - so neither a floor, nor the
    /// point of a drill, nor a way out.
    UnreadEnd,
    /// Its wall gives too little to read: too few triangles off its axis, or no corner along it.
    Unreadable,
}

/// A hole left out - its faces, the least name first - and why.
#[derive(Clone, Debug, PartialEq)]
pub struct LeftHole {
    /// Its faces.
    pub faces: Vec<NameId>,
    /// Why.
    pub why: LeftOut,
}

/// The holes found along a way, and the round faces left out.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HolesFound {
    /// The holes, by their least face name: the same order whatever the order of the faces.
    pub holes: Vec<RoundHole>,
    /// The round faces left out, each with why.
    pub left: Vec<LeftHole>,
}

/// A group of holes of one diameter.
#[derive(Clone, Debug, PartialEq)]
pub struct HoleGroup {
    /// The diameter.
    pub diameter: Length,
    /// The places of its holes in [`HolesFound::holes`].
    pub holes: Vec<usize>,
}

impl HolesFound {
    /// THE HOLES BY DIAMETER: the groups of holes whose diameters stand within [`tol::HELD`], the narrowest first.
    #[must_use]
    pub fn by_diameter(&self) -> Vec<HoleGroup> {
        let mut places: Vec<HoleAcross> =
            self.holes.iter().enumerate().map(|(place, hole)| HoleAcross { place, across: hole.diameter.mm }).collect();
        places.sort_by(|a, b| a.across.total_cmp(&b.across));
        let mut groups: Vec<HoleGroup> = Vec::new();
        for HoleAcross { place, across } in places {
            match groups.last_mut() {
                Some(group) if (group.diameter.mm - across).abs() <= tol::HELD.mm => group.holes.push(place),
                Some(_) | None => groups.push(HoleGroup { diameter: Length::mm(across), holes: vec![place] }),
            }
        }
        groups
    }
}

/// A hole by its place among the holes found, and its diameter.
#[derive(Clone, Copy, Debug)]
struct HoleAcross {
    place: usize,
    across: f64,
}

/// A wall of a hole: a cylindrical face with its axis, its radius and how far it reaches along the way.
#[derive(Clone, Debug)]
struct Wall {
    faces: Vec<NameId>,
    axis: AxisLine,
    radius: Length,
    span: Span,
}

/// How far a face reaches along the way, measured from the origin of the axis of its wall: `high` the least (its top),
/// `low` the most (its bottom).
#[derive(Clone, Copy, Debug)]
struct Span {
    high: f64,
    low: f64,
}

/// THE HOLES OF A BODY along `ask.down`: every cylindrical face of the body ([`FaceKinds::surface`]) whose axis runs
/// along the way (within [`tol::SAME_WAY`]) and whose material lies outside it ([`side_of_face`]), the halves of one
/// wall (one axis within [`tol::HELD`], one radius, touching spans) one hole, where the wall goes round by more than
/// half a turn and no face beside it comes into its circle: less is a rounded corner, a notch, the end of a slot, and a
/// drill of the circle would cut the flats of a bore away. Its diameter is twice the radius of a
/// circular edge of it, read exactly by the kernel; its mouth the end of its corners highest against the way, its depth
/// to the other end. At the mouth a flat face beyond the rim looking along the way closes it: it opens only below
/// ([`LeftOut::FromBelow`]). At the bottom: a face beyond the rim looking along the way is where it comes out
/// ([`HoleEnd::Through`]), one looking against it a floor ([`HoleEnd::Flat`]), a cone looking up the point a drill
/// left ([`HoleEnd::Tip`]); any other face there - a ball, a rounding, a slant - is no end a drill leaves
/// ([`LeftOut::UnreadEnd`]). A counterbore is read as two holes, the narrow one's mouth on the floor of the wide
/// ([`HoleMouth::UnderStep`]); a countersink at the mouth as the hole below it, its cone kept
/// ([`HoleMouth::Countersink`]).
#[must_use]
pub fn holes_along(ask: HolesAsk<'_>) -> HolesFound {
    let mut found = round_along(ask, CylinderSide::Hole, read_hole);
    under_steps(&mut found.holes, ask.down);
    found
}

/// THE ROUND RODS OF A BODY along `ask.down`: the cylindrical faces whose material lies inside them, read by the rules
/// of [`holes_along`] and told in its words - `top` the centre of the end of the rod a tool comes down to, `depth` the
/// length of its full diameter, `end` a shoulder it stands on ([`HoleEnd::Flat`], a rounding or a cone at its foot
/// counted as one) or the bottom of the part ([`HoleEnd::Through`]). One hanging under a wider face is left out
/// ([`LeftOut::FromBelow`]).
#[must_use]
pub fn rods_along(ask: HolesAsk<'_>) -> HolesFound {
    round_along(ask, CylinderSide::Shaft, read_rod)
}

/// The round walls of a body along `ask.down` whose material lies on `side`, each read by `read`, and the round faces
/// left out.
fn round_along(
    ask: HolesAsk<'_>,
    side: CylinderSide,
    read: fn(HolesAsk<'_>, &Wall) -> Result<RoundHole, LeftOut>,
) -> HolesFound {
    let mut found = HolesFound::default();
    let mut walls: Vec<Wall> = Vec::new();
    let mut tilted: Vec<Wall> = Vec::new();
    for face in ask.body.built.faces() {
        if ask.kinds.surface(face.name) != Some(SurfaceKind::Cylinder) {
            continue;
        }
        let Some(axis) = ask.kinds.axis(face.name) else { continue };
        let left = |why| LeftHole { faces: vec![face.name], why };
        if axis.direction.get().dot(ask.down.get()).abs() < 1.0 - tol::SAME_WAY {
            tilted.extend(tilted_wall(ask.body, face.name, axis));
            continue;
        }
        match side_of_face(ask.body.built, &face.name, axis) {
            Some(its) if its == side => {}
            // a boss among the holes, a hole among the rods: nothing left out
            Some(CylinderSide::Hole | CylinderSide::Shaft) => continue,
            None => {
                found.left.push(left(LeftOut::Unreadable));
                continue;
            }
        }
        let Some(radius) = rim_radius(ask.body, face.name) else {
            found.left.push(left(LeftOut::NoRoundRim));
            continue;
        };
        let axis = AxisLine { origin: axis.origin, direction: ask.down };
        let Some(span) = span_along(ask.body, face.name, axis) else {
            found.left.push(left(LeftOut::Unreadable));
            continue;
        };
        walls.push(Wall { faces: vec![face.name], axis, radius, span });
    }
    // a notch in a side, the end of a slot, the rounded corner of a pocket, a bore with a flat: a wall no drill makes,
    // and nothing left out
    let round = |wall: &Wall| turned(ask.body, wall) > PI + HALF_TURN_SLACK && !flats_come_in(ask.body, wall);
    for wall in merged(walls).into_iter().filter(round) {
        match read(ask, &wall) {
            Ok(hole) => found.holes.push(hole),
            Err(why) => found.left.push(LeftHole { faces: wall.faces.clone(), why }),
        }
    }
    let aside = merged(tilted).into_iter().filter(round);
    found.left.extend(aside.map(|wall| LeftHole { faces: wall.faces, why: LeftOut::Tilted }));
    found.holes.sort_by_key(|hole| hole.faces.first().map(|face| face.bits()));
    found.left.sort_by_key(|left| left.faces.first().map(|face| face.bits()));
    found
}

/// The wall the round face `face` about `axis`, running aside of the way down, is: its axis turned the one way for
/// every face of one line, its radius read off its corners. `None` for a face of no corners.
fn tilted_wall(body: BodyDrawn<'_>, face: NameId, axis: AxisLine) -> Option<Wall> {
    let way = axis.direction.get();
    let most = [way.x, way.y, way.z].into_iter().max_by(|a, b| a.abs().total_cmp(&b.abs()))?;
    let axis = if most < 0.0 { AxisLine { direction: axis.direction.reversed(), ..axis } } else { axis };
    let corner = body.built.face_corners(&face).next()?;
    let radius = Length::mm(off_axis(corner, axis));
    Some(Wall { faces: vec![face], axis, radius, span: span_along(body, face, axis)? })
}

/// How far `at` stands off the line of `axis`.
fn off_axis(at: Point3, axis: AxisLine) -> f64 {
    (at - axis.origin).cross(axis.direction.get()).length()
}

/// The directions a wall covers round its axis, radians: `from` to `to`, in order.
#[derive(Clone, Copy, Debug)]
struct Covered {
    from: f64,
    to: f64,
}

/// How far round its axis the faces of `wall` go together, radians, the gaps between them left out.
fn turned(body: BodyDrawn<'_>, wall: &Wall) -> f64 {
    let whole = 2.0 * PI;
    let mut covered: Vec<Covered> = Vec::new();
    for arc in wall.faces.iter().filter_map(|face| covered_by(body, *face, wall.axis)) {
        // one that runs over the seam is two
        covered.push(Covered { to: arc.to.min(whole), ..arc });
        if arc.to > whole {
            covered.push(Covered { from: 0.0, to: arc.to - whole });
        }
    }
    covered.sort_by(|a, b| a.from.total_cmp(&b.from));
    let mut reached = 0.0_f64;
    let mut round = 0.0;
    for Covered { from, to } in covered {
        round += (to - from.max(reached)).max(0.0);
        reached = reached.max(to);
    }
    round
}

/// The directions round `axis` the face `face` covers, from within the first turn: all but the widest gap between two
/// of its corners, so a wall laid in facets goes round as far as the last of them.
fn covered_by(body: BodyDrawn<'_>, face: NameId, axis: AxisLine) -> Option<Covered> {
    let frame = Frame3::from_normal(Plane { origin: axis.origin, normal: axis.direction }, Angle::ZERO);
    let heading = |corner| frame.project(corner).to_vec().heading().to_radians().rem_euclid(2.0 * PI);
    let mut at: Vec<f64> = body.built.face_corners(&face).map(heading).collect();
    at.sort_by(f64::total_cmp);
    let (first, last) = (*at.first()?, *at.last()?);
    let mut widest = Covered { from: last, to: first + 2.0 * PI };
    for pair in at.windows(2) {
        if pair[1] - pair[0] > widest.to - widest.from {
            widest = Covered { from: pair[0], to: pair[1] };
        }
    }
    let from = widest.to.rem_euclid(2.0 * PI);
    Some(Covered { from, to: from + 2.0 * PI - (widest.to - widest.from) })
}

/// Whether a face beside `wall` along its length leaves it into its circle: a flat of a bore. The side of a keyway, the
/// side of the part a hole breaks out through and the straight of a slot leave it outwards or along it.
fn flats_come_in(body: BodyDrawn<'_>, wall: &Wall) -> bool {
    let axis = wall.axis;
    let upright = |pair: &[Point3]| {
        let run = pair[1] - pair[0];
        run.cross(axis.direction.get()).length() < COMES_IN * run.length()
    };
    let mut lines = wall.faces.iter().flat_map(|face| lines_on(body.lines, *face));
    lines.any(|line| {
        let runs = line.points.windows(2).filter(|pair| upright(pair));
        let mut runs = runs.filter_map(|pair| Segment3::new(pair[0], pair[1] - pair[0]));
        let beside: Vec<NameId> = line.faces.iter().copied().filter(|face| !wall.faces.contains(face)).collect();
        runs.any(|run| beside.iter().any(|face| comes_in(body, *face, AtWall { run, axis })))
    })
}

/// An upright edge of a wall and the axis of the wall.
#[derive(Clone, Copy)]
struct AtWall {
    run: Segment3,
    axis: AxisLine,
}

/// Whether the face `face` leaves the edge `at.run` towards `at.axis`, by its triangles standing on that edge.
fn comes_in(body: BodyDrawn<'_>, face: NameId, at: AtWall) -> bool {
    let along = at.axis.direction.get();
    let across = |v: Vec3| (v - along * v.dot(along)).unit().map(Unit3::get);
    let on_edge = |corner: &Point3| at.run.nearest(*corner).distance(*corner) <= tol::HELD.mm;
    let triangles = body.built.faces().iter().filter(|one| one.name == face).flat_map(|one| one.face.triangles());
    triangles.filter_map(|place| body.built.mesh().placed(*place)).any(|triangle| {
        let off: Vec<Point3> = triangle.corners.into_iter().filter(|corner| !on_edge(corner)).collect();
        let [third] = off.as_slice() else { return false };
        let foot = at.run.nearest(*third);
        let (Some(leaves), Some(inwards)) = (across(*third - foot), across(at.axis.origin - foot)) else {
            return false;
        };
        leaves.dot(inwards) > COMES_IN
    })
}

/// The radius of a circular edge bounding the face `face`: the kernel's circle, exact.
fn rim_radius(body: BodyDrawn<'_>, face: NameId) -> Option<Length> {
    rims(body, face).first().map(|rim| rim.radius)
}

/// The circular edges bounding the face `face` ([`lines_on`]): their circles, and the faces beside each.
fn rims(body: BodyDrawn<'_>, face: NameId) -> Vec<Rim> {
    lines_on(body.lines, face)
        .filter_map(|line| {
            let edge = body.built.edge_named(&line.name)?;
            let EdgeShape::Circular(circle) = edge.shape else { return None };
            Some(Rim { centre: circle.centre, radius: circle.radius, faces: line.faces.clone() })
        })
        .collect()
}

/// A circular edge of a wall: where its centre stands, its radius, the faces beside it.
#[derive(Clone, Debug)]
struct Rim {
    centre: Point3,
    radius: Length,
    faces: Vec<NameId>,
}

/// How far the corners of the face `face` reach along `axis`.
fn span_along(body: BodyDrawn<'_>, face: NameId, axis: AxisLine) -> Option<Span> {
    let along = |p: Point3| (p - axis.origin).dot(axis.direction.get());
    let mut corners = body.built.face_corners(&face).map(along);
    let first = corners.next()?;
    Some(
        corners.fold(Span { high: first, low: first }, |span, t| Span { high: span.high.min(t), low: span.low.max(t) }),
    )
}

/// The walls of one hole joined: one axis line within [`tol::HELD`], one radius, spans that touch.
fn merged(walls: Vec<Wall>) -> Vec<Wall> {
    let mut joined: Vec<Wall> = Vec::new();
    for wall in walls {
        let same = |other: &Wall| {
            let way = other.axis.direction.get();
            let along = (wall.axis.origin - other.axis.origin).dot(way);
            let shifted = Span { high: wall.span.high + along, low: wall.span.low + along };
            off_axis(wall.axis.origin, other.axis) <= tol::HELD.mm
                && wall.axis.direction.get().dot(way) >= 1.0 - tol::SAME_WAY
                && (other.radius.mm - wall.radius.mm).abs() <= tol::HELD.mm
                && shifted.high <= other.span.low + tol::HELD.mm
                && shifted.low >= other.span.high - tol::HELD.mm
        };
        match joined.iter_mut().find(|other| same(other)) {
            Some(other) => {
                let along = (wall.axis.origin - other.axis.origin).dot(other.axis.direction.get());
                other.span = Span {
                    high: other.span.high.min(wall.span.high + along),
                    low: other.span.low.max(wall.span.low + along),
                };
                other.faces.extend(wall.faces);
                other.faces.sort_by_key(|face| face.bits());
            }
            None => joined.push(wall),
        }
    }
    joined
}

/// Which way a face beside a rim looks against the way down, by the mean of its normals.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Looks {
    /// A plane looking up, against the way: the top of the part, a floor.
    Up,
    /// A plane looking down, along the way: the bottom of the part, the roof of a hole drilled from below.
    Down,
    /// A cone looking up: a countersink at the mouth, the point a drill left at the bottom.
    ConeUp,
    /// A cone looking down: the point a drill left in a hole drilled from below, a countersink where a hole comes out.
    ConeDown,
    /// Any other way, or a face of another kind: a chamfer, a counterbore's wall.
    Aside,
}

/// The hole the wall `wall` is, or why it is left out: a mouth any face beyond it closes (looking down) opens only
/// below; an end any face beyond it does not read leaves the hole out.
fn read_hole(ask: HolesAsk<'_>, wall: &Wall) -> Result<RoundHole, LeftOut> {
    let along = |p: Point3| (p - wall.axis.origin).dot(wall.axis.direction.get());
    let mut ends: Vec<HoleEnd> = Vec::new();
    let mut mouth = HoleMouth::Plain;
    for face in &wall.faces {
        for rim in rims(ask.body, *face) {
            let at = along(rim.centre);
            for other in rim.faces.iter().copied().filter(|other| !wall.faces.contains(other)) {
                let looks = looks_of(ask, other);
                if (at - wall.span.high).abs() <= tol::HELD.mm {
                    match looks {
                        Looks::Down | Looks::ConeDown => return Err(LeftOut::FromBelow),
                        Looks::ConeUp => mouth = countersink(ask.body, other, wall).unwrap_or(mouth),
                        Looks::Up | Looks::Aside => {}
                    }
                } else if (at - wall.span.low).abs() <= tol::HELD.mm {
                    ends.push(end_of(EndAsk { ask, other, looks, at, wall })?);
                }
            }
        }
    }
    // nothing beyond the bottom rim: the wall runs out of the body
    let end = ends.first().copied().unwrap_or(HoleEnd::Through);
    if ends.iter().any(|other| *other != end) {
        return Err(LeftOut::UnreadEnd);
    }
    let top = wall.axis.origin + wall.axis.direction.get() * wall.span.high;
    Ok(RoundHole {
        faces: wall.faces.clone(),
        top,
        diameter: Length::mm(2.0 * wall.radius.mm),
        depth: Length::mm(wall.span.low - wall.span.high),
        end,
        mouth,
        step: HoleStep::Alone,
    })
}

/// The rod the wall `wall` is, or why it is left out ([`rods_along`]).
fn read_rod(ask: HolesAsk<'_>, wall: &Wall) -> Result<RoundHole, LeftOut> {
    let along = |p: Point3| (p - wall.axis.origin).dot(wall.axis.direction.get());
    let mut end = HoleEnd::Through;
    for rim in wall.faces.iter().flat_map(|face| rims(ask.body, *face)) {
        let at = along(rim.centre);
        for other in rim.faces.iter().copied().filter(|other| !wall.faces.contains(other)) {
            let looks = looks_of(ask, other);
            if (at - wall.span.high).abs() <= tol::HELD.mm && matches!(looks, Looks::Down | Looks::ConeDown) {
                return Err(LeftOut::FromBelow);
            }
            let foot = (at - wall.span.low).abs() <= tol::HELD.mm;
            if foot && matches!(looks, Looks::Up | Looks::ConeUp | Looks::Aside) {
                end = HoleEnd::Flat;
            }
        }
    }
    Ok(RoundHole {
        faces: wall.faces.clone(),
        top: wall.axis.origin + wall.axis.direction.get() * wall.span.high,
        diameter: Length::mm(2.0 * wall.radius.mm),
        depth: Length::mm(wall.span.low - wall.span.high),
        end,
        mouth: HoleMouth::Plain,
        step: HoleStep::Alone,
    })
}

/// The countersink the cone `cone` over the top rim of `wall` is: its widest corner off the axis its top, its highest
/// along the way how far it rises. `None` for a cone that gives no corner or rises by nothing.
fn countersink(body: BodyDrawn<'_>, cone: NameId, wall: &Wall) -> Option<HoleMouth> {
    let span = span_along(body, cone, wall.axis)?;
    let rise = wall.span.high - span.high;
    let widest = body.built.face_corners(&cone).map(|corner| off_axis(corner, wall.axis)).fold(0.0_f64, f64::max);
    let flank = widest - wall.radius.mm;
    (rise > tol::HELD.mm && flank > tol::HELD.mm).then(|| HoleMouth::Countersink {
        across: Length::mm(2.0 * widest),
        angle: Angle::radians(2.0 * (flank / rise).atan()),
        rise: Length::mm(rise),
    })
}

/// Every hole of `holes` whose mouth stands on the flat floor of a wider one on its axis, along `down`: opened under
/// that step ([`HoleMouth::UnderStep`]), the wider one marked as the step over it ([`HoleStep::OverNarrower`]).
fn under_steps(holes: &mut [RoundHole], down: Unit3) {
    let floors: Vec<HoleFloor> = (0..holes.len())
        .filter_map(|index| {
            let hole = holes.get(index).filter(|hole| hole.end == HoleEnd::Flat)?;
            Some(HoleFloor { hole: index, at: hole.top + down.get() * hole.depth.mm, across: hole.diameter })
        })
        .collect();
    let mut stepped = Vec::new();
    for hole in holes.iter_mut() {
        let wider = floors.iter().find(|floor| {
            floor.across.mm > hole.diameter.mm + tol::HELD.mm && (floor.at - hole.top).length() <= tol::HELD.mm
        });
        if let Some(floor) = wider {
            hole.mouth = HoleMouth::UnderStep { across: floor.across };
            stepped.push(floor.hole);
        }
    }
    for index in stepped {
        if let Some(hole) = holes.get_mut(index) {
            hole.step = HoleStep::OverNarrower;
        }
    }
}

/// The flat floor of a hole: the hole by its place in the list, the centre of the floor on the axis, and the diameter
/// of the hole.
#[derive(Clone, Copy, Debug)]
struct HoleFloor {
    hole: usize,
    at: Point3,
    across: Length,
}

/// A face beyond the bottom rim of a wall, read as the end of its hole.
#[derive(Clone, Copy)]
struct EndAsk<'a> {
    ask: HolesAsk<'a>,
    other: NameId,
    looks: Looks,
    at: f64,
    wall: &'a Wall,
}

/// The end of a hole the face `ask.other` beyond its bottom rim makes: a floor, a way out, the point of a drill to its
/// lowest corner; any other face no end a drill leaves.
fn end_of(ask: EndAsk<'_>) -> Result<HoleEnd, LeftOut> {
    match ask.looks {
        Looks::Up => Ok(HoleEnd::Flat),
        Looks::Down | Looks::ConeDown => Ok(HoleEnd::Through),
        Looks::ConeUp => {
            let span = span_along(ask.ask.body, ask.other, ask.wall.axis).ok_or(LeftOut::Unreadable)?;
            Ok(HoleEnd::Tip { length: Length::mm((span.low - ask.at).max(0.0)) })
        }
        Looks::Aside => Err(LeftOut::UnreadEnd),
    }
}

/// Which way the face `face` looks against the way down of `ask`: a plane or a cone by the mean of its normals.
fn looks_of(ask: HolesAsk<'_>, face: NameId) -> Looks {
    let normal = ask.body.built.faces().iter().find(|named| named.name == face).and_then(|named| named.face.normal());
    let dot = normal.map(|normal| normal.get().dot(ask.down.get()));
    match ask.kinds.surface(face) {
        Some(SurfaceKind::Plane) => match dot {
            Some(dot) if dot <= -(1.0 - tol::SAME_WAY) => Looks::Up,
            Some(dot) if dot >= 1.0 - tol::SAME_WAY => Looks::Down,
            Some(_) | None => Looks::Aside,
        },
        Some(SurfaceKind::Cone) => match dot {
            Some(dot) if dot < 0.0 => Looks::ConeUp,
            Some(dot) if dot > 0.0 => Looks::ConeDown,
            Some(_) | None => Looks::Aside,
        },
        Some(SurfaceKind::Cylinder | SurfaceKind::Sphere | SurfaceKind::Torus | SurfaceKind::Free) | None => {
            Looks::Aside
        }
    }
}
