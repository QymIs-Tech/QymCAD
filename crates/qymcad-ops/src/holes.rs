//! The round holes of a body drawn, along one way: every cylindrical face whose axis runs that way and whose material
//! lies outside it, read with its neighbours at its two rims into a hole drilled from its top - its axis, its exact
//! diameter, its depth and how it ends. The one job owned here: a body drawn -> its holes along a way, and the round
//! faces left out with why.

use qymcad_kernel_port::{FaceKinds, SurfaceKind};
use qymcad_math::{AxisLine, Length, Point3, Unit3, tol};
use qymcad_mesh::EdgeShape;
use qymcad_mesh::cylinders::{CylinderSide, side_of_face};

use crate::{BodyDrawn, lines_on};
use qymcad_doc::NameId;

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
/// wall (one axis within [`tol::HELD`], one radius, touching spans) one hole. Its diameter is twice the radius of a
/// circular edge of it, read exactly by the kernel; its mouth the end of its corners highest against the way, its depth
/// to the other end. At the mouth a flat face beyond the rim looking along the way closes it: it opens only below
/// ([`LeftOut::FromBelow`]). At the bottom: a face beyond the rim looking along the way is where it comes out
/// ([`HoleEnd::Through`]), one looking against it a floor ([`HoleEnd::Flat`]), a cone looking up the point a drill
/// left ([`HoleEnd::Tip`]); any other face there - a ball, a rounding, a slant - is no end a drill leaves
/// ([`LeftOut::UnreadEnd`]). A counterbore is read as two holes, the narrow one's mouth on the floor of the wide; a
/// countersink at the mouth as the hole below it.
#[must_use]
pub fn holes_along(ask: HolesAsk<'_>) -> HolesFound {
    let mut found = HolesFound::default();
    let mut walls: Vec<Wall> = Vec::new();
    for face in ask.body.built.faces() {
        if ask.kinds.surface(face.name) != Some(SurfaceKind::Cylinder) {
            continue;
        }
        let Some(axis) = ask.kinds.axis(face.name) else { continue };
        let left = |why| LeftHole { faces: vec![face.name], why };
        if axis.direction.get().dot(ask.down.get()).abs() < 1.0 - tol::SAME_WAY {
            found.left.push(left(LeftOut::Tilted));
            continue;
        }
        match side_of_face(ask.body.built, &face.name, axis) {
            Some(CylinderSide::Hole) => {}
            // a boss, a pin: no hole, and nothing left out
            Some(CylinderSide::Shaft) => continue,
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
    for wall in merged(walls) {
        match read_hole(ask, &wall) {
            Ok(hole) => found.holes.push(hole),
            Err(why) => found.left.push(LeftHole { faces: wall.faces.clone(), why }),
        }
    }
    found.holes.sort_by_key(|hole| hole.faces.first().map(|face| face.bits()));
    found.left.sort_by_key(|left| left.faces.first().map(|face| face.bits()));
    found
}

/// The radius of a circular edge bounding the face `face`: the kernel's circle, exact.
fn rim_radius(body: BodyDrawn<'_>, face: NameId) -> Option<Length> {
    rims(body, face).first().map(|rim| rim.radius)
}

/// The circular edges bounding the face `face` ([`lines_on`]): their circles, and the faces beside each.
fn rims(body: BodyDrawn<'_>, face: NameId) -> Vec<Rim> {
    lines_on(body.lines, face)
        .filter_map(|line| {
            let edge = body.built.edges().iter().find(|edge| edge.name == line.name)?;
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
            let off = wall.axis.origin - other.axis.origin;
            let along = off.dot(other.axis.direction.get());
            let aside = (off - other.axis.direction.get() * along).length();
            let shifted = Span { high: wall.span.high + along, low: wall.span.low + along };
            aside <= tol::HELD.mm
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
    for face in &wall.faces {
        for rim in rims(ask.body, *face) {
            let at = along(rim.centre);
            for other in rim.faces.iter().copied().filter(|other| !wall.faces.contains(other)) {
                let looks = looks_of(ask, other);
                if (at - wall.span.high).abs() <= tol::HELD.mm {
                    if matches!(looks, Looks::Down | Looks::ConeDown) {
                        return Err(LeftOut::FromBelow);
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
    })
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
