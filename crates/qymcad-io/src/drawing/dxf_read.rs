//! DXF read: LINE, CIRCLE, ARC, polylines with bulge arcs, ELLIPSE, SPLINE, and INSERT as the entities of its block,
//! placed, turned and scaled, repeated over its rows and columns.
//!
//! Entities given in their object coordinate system (arcs, circles, polylines, inserts) are laid through it; one in
//! a plane not parallel to the drawing's is not read. Every other entity is counted by its kind. Every INSERT
//! placement spends one piece of the budget, so an array of 65,536 x 65,536 copies is refused, not walked.

use std::io::Cursor;

use dxf::Drawing;
use dxf::entities::{Entity, EntityType};
use dxf::enums::Units;
use qymcad_curve2::{Arc2, EllipseArc2, Segment2, Sweep};
use qymcad_math::{Affine3, Angle, Matrix3, Point2, Point3, Vec2, Vec3};
use qymcad_value::Limits;

use crate::drawing::lay::{Ends3, Rational, line, oval, round};
use crate::drawing::{EntityName, LeftOutWhy, Pen, ReadDrawing, Shown, named};
use crate::format::FormatId;
use crate::place::identity;
use crate::refusal::FileRefusal;
use crate::unit::{FileUnit, FileUnitSeen};

/// An extrusion direction whose part along the drawing plane is above this share of its length tilts the plane:
/// the entity is not read flat.
const TILTED: f64 = 1e-9;

/// A bulge below this is a straight edge.
const STRAIGHT: f64 = 1e-9;

/// An edge of a polyline shorter than this is no edge.
const NO_EDGE: f64 = 1e-9;

/// The curves of a DXF drawing.
pub(crate) fn read(bytes: &[u8], pen: &mut Pen) -> Result<ReadDrawing, FileRefusal> {
    // A section the import does not use is not a reason to refuse the drawing. The reader stops at the first
    // pair it does not expect, and a modern CAD writes objects it does not know: two drawings converted from
    // DWG were refused over a VISUALSTYLE in OBJECTS. The drawing is read again with only its header, tables,
    // blocks and entities.
    let drawing = if let Ok(d) = Drawing::load(&mut Cursor::new(bytes)) {
        d
    } else {
        let kept = only_needed_sections(bytes).ok_or(FileRefusal::NotThisFormat { format: FormatId::Dxf })?;
        Drawing::load(&mut Cursor::new(kept)).map_err(|_| FileRefusal::NotThisFormat { format: FormatId::Dxf })?
    };
    let entities: Vec<&Entity> = drawing.entities().collect();
    let reader = Reader { drawing: &drawing };
    let unit = unit_of(drawing.header.default_drawing_units);
    let place = Affine3::scale(unit.length().mm);
    reader.entities(&entities, Level { place, depth: 0 }, pen)?;
    Ok(ReadDrawing { unit, shown: Shown::Placed })
}

/// The unit a drawing names in `$INSUNITS`; a unit the program does not know is no unit stated. Reported behaviour: a
/// drawing in centimetres came in ten times smaller than drawn.
fn unit_of(units: Units) -> FileUnitSeen {
    let unit = match units {
        Units::Inches | Units::USSurveyInch => FileUnit::Inch,
        Units::Feet | Units::USSurveyFeet => FileUnit::Foot,
        Units::Yards | Units::USSurveyYard => FileUnit::Yard,
        Units::Miles | Units::USSurveyMile => FileUnit::Mile,
        Units::Millimeters => FileUnit::Millimetre,
        Units::Centimeters => FileUnit::Centimetre,
        Units::Decimeters => FileUnit::Decimetre,
        Units::Meters => FileUnit::Metre,
        Units::Kilometers => FileUnit::Kilometre,
        Units::Microinches => FileUnit::Microinch,
        Units::Mils => FileUnit::Mil,
        Units::Microns => FileUnit::Micron,
        Units::Unitless
        | Units::Angstroms
        | Units::Nanometers
        | Units::Decameters
        | Units::Hectometers
        | Units::Gigameters
        | Units::AstronomicalUnits
        | Units::LightYears
        | Units::Parsecs => return FileUnitSeen::NotStated,
    };
    FileUnitSeen::Stated(unit)
}

/// An ASCII drawing with only the sections the import reads kept, pair by pair as the file has them; `None` for a
/// binary drawing.
fn only_needed_sections(bytes: &[u8]) -> Option<Vec<u8>> {
    if bytes.starts_with(b"AutoCAD Binary DXF") {
        return None;
    }
    let lines: Vec<&[u8]> = bytes.split(|&b| b == b'\n').collect();
    let trim =
        |l: &[u8]| -> Vec<u8> { l.iter().copied().filter(|&b| b != b'\r').collect::<Vec<u8>>().trim_ascii().to_vec() };
    let mut out = Vec::with_capacity(bytes.len());
    let mut keep = true;
    for (k, [code_line, value_line]) in lines.as_chunks::<2>().0.iter().enumerate() {
        let (code, value) = (trim(code_line), trim(value_line));
        if code == b"0" && value == b"SECTION" {
            let name = lines.get(2 * k + 3).map(|l| trim(l)).unwrap_or_default();
            keep = matches!(name.as_slice(), b"HEADER" | b"TABLES" | b"BLOCKS" | b"ENTITIES");
        }
        if keep || (code == b"0" && value == b"EOF") {
            out.extend_from_slice(code_line);
            out.push(b'\n');
            out.extend_from_slice(value_line);
            out.push(b'\n');
        }
        if code == b"0" && value == b"ENDSEC" {
            // between sections, as the file has it
            keep = true;
        }
    }
    Some(out)
}

/// The place entities stand in and how many INSERTs deep.
#[derive(Clone, Copy)]
struct Level {
    place: Affine3,
    depth: usize,
}

/// The drawing being read.
struct Reader<'d> {
    drawing: &'d Drawing,
}

/// The kind of an entity as the file names it: `LINE`, `LWPOLYLINE`.
fn kind(specific: &EntityType) -> EntityName {
    let name = format!("{specific:?}");
    named(&name.split(|c: char| !c.is_alphanumeric()).next().unwrap_or("?").to_uppercase())
}

/// The plane an entity is drawn in, from its extrusion direction and its elevation, as the place of its object
/// coordinates in the drawing's. Its X axis comes by the arbitrary axis algorithm and its Y is the extrusion
/// crossed with X; for (0,0,-1), which mirrored arcs are written with, X is the drawing's -X, and a turn
/// counter-clockwise in the plane runs clockwise on the drawing. Reported behaviour: such an arc came in mirrored
/// about Y, and its slot open. `None` for a plane not parallel to the drawing's.
fn ocs(normal: &dxf::Vector, elevation: f64) -> Option<Affine3> {
    let len = (normal.x * normal.x + normal.y * normal.y + normal.z * normal.z).sqrt();
    if normal.x.hypot(normal.y) > TILTED * len {
        return None;
    }
    let n = Vec3 { x: normal.x / len, y: normal.y / len, z: normal.z / len };
    let k = n.z.hypot(n.x);
    let x = Vec3 { x: n.z / k, y: 0.0, z: -n.x / k };
    let y = n.cross(x);
    Some(Affine3 {
        linear: Matrix3 { x: Vec3 { z: 0.0, ..x }, y: Vec3 { z: 0.0, ..y }, z: Vec3 { x: 0.0, y: 0.0, z: 1.0 } },
        shift: Vec3 { x: n.x * elevation, y: n.y * elevation, z: 0.0 },
    })
}

/// A point of the file in its plane, its height left out: the height is the plane's.
fn flat(p: &dxf::Point) -> Point3 {
    Point3 { x: p.x, y: p.y, z: 0.0 }
}

impl Reader<'_> {
    /// Every entity of a list under `level`.
    #[expect(
        clippy::wildcard_enum_match_arm,
        reason = "the DXF library's entity kind has some fifty variants; every kind not given in its own plane is \
                  given in the drawing's, which is the wildcard arm"
    )]
    fn entities(&self, entities: &[&Entity], level: Level, pen: &mut Pen) -> Result<(), FileRefusal> {
        for entity in entities {
            let mark = pen.mark();
            // the plane the entity is given in: its own for those written in their object coordinate system, the
            // drawing's for a LINE, a SPLINE, a 3D polyline and an ELLIPSE
            let given_plane = match &entity.specific {
                EntityType::Circle(c) => ocs(&c.normal, c.center.z),
                EntityType::Arc(a) => ocs(&a.normal, a.center.z),
                EntityType::LwPolyline(p) => ocs(&p.extrusion_direction, entity.common.elevation),
                EntityType::Polyline(p) if !p.is_3d_polyline() => ocs(&p.normal, p.location.z),
                EntityType::Insert(i) => ocs(&i.extrusion_direction, i.location.z),
                EntityType::Ellipse(e) => ocs(&e.normal, 0.0).map(|_| identity()),
                _ => Some(identity()),
            };
            let Some(own_plane) = given_plane else {
                pen.count(kind(&entity.specific), LeftOutWhy::NotRead);
                continue;
            };
            let place = own_plane.then(level.place);
            let curve_kind = !matches!(entity.specific, EntityType::Insert(_) | EntityType::Spline(_));
            self.entity(entity, Level { place, depth: level.depth }, pen)?;
            if curve_kind {
                pen.keep_finite(mark, &kind(&entity.specific));
            }
        }
        Ok(())
    }

    /// One entity under `level` (its plane already in the place).
    #[expect(
        clippy::wildcard_enum_match_arm,
        reason = "the DXF library's entity kind has some fifty variants; every kind not drawn is counted by its \
                  name, which is the wildcard arm"
    )]
    fn entity(&self, entity: &Entity, level: Level, pen: &mut Pen) -> Result<(), FileRefusal> {
        let place = level.place;
        match &entity.specific {
            EntityType::Line(l) => {
                line(place, Ends3 { from: flat(&l.p1), to: flat(&l.p2) }, pen)?;
            }
            EntityType::Circle(c) => {
                let arc = Arc2 {
                    centre: Point2 { x: c.center.x, y: c.center.y },
                    radius: c.radius,
                    start: Angle::ZERO,
                    sweep: Sweep::Whole,
                };
                round(place, arc, pen)?;
            }
            EntityType::Arc(given) => {
                let start = Angle::degrees(given.start_angle);
                // an ARC whose two angles are one, 30 to 30 or 0 to 360, is a whole circle, as other programs read
                // it; the released reader laid an arc of no sweep - a point
                let run = (given.end_angle - given.start_angle).rem_euclid(360.0);
                let sweep = if run > 0.0 { Sweep::Part(Angle::degrees(run)) } else { Sweep::Whole };
                let centre = Point2 { x: given.center.x, y: given.center.y };
                round(place, Arc2 { centre, radius: given.radius, start, sweep }, pen)?;
            }
            EntityType::LwPolyline(p) => {
                let corners: Vec<Corner> =
                    p.vertices.iter().map(|v| Corner { at: Point2 { x: v.x, y: v.y }, bulge: v.bulge }).collect();
                polyline(place, &Polyline { corners, closed: p.flags & 1 != 0 }, pen)?;
            }
            EntityType::Polyline(p) => {
                let corners: Vec<Corner> = p
                    .vertices()
                    .map(|v| Corner { at: Point2 { x: v.location.x, y: v.location.y }, bulge: v.bulge })
                    .collect();
                polyline(place, &Polyline { corners, closed: p.is_closed() }, pen)?;
            }
            EntityType::Ellipse(e) => ellipse(place, e, pen)?,
            EntityType::Spline(s) => spline(place, s, pen)?,
            EntityType::Insert(i) if level.depth < Limits::MAX_DEPTH_DXF_INSERTS => self.insert(i, level, pen)?,
            other => pen.count(kind(other), LeftOutWhy::NotRead),
        }
        Ok(())
    }

    /// An INSERT: the entities of its block, placed at every position of its rows and columns.
    fn insert(&self, ins: &dxf::entities::Insert, level: Level, pen: &mut Pen) -> Result<(), FileRefusal> {
        let Some(block) = self.drawing.blocks().find(|b| b.name == ins.name) else {
            pen.count(named("INSERT"), LeftOutWhy::NotRead);
            return Ok(());
        };
        let n = &ins.extrusion_direction;
        let own = [
            ins.location.x,
            ins.location.y,
            ins.location.z,
            ins.x_scale_factor,
            ins.y_scale_factor,
            ins.rotation,
            ins.column_spacing,
            ins.row_spacing,
            n.x,
            n.y,
            n.z,
        ];
        if !own.iter().all(|v| v.is_finite()) {
            pen.count(named("INSERT"), LeftOutWhy::Invalid);
            return Ok(());
        }
        let inner: Vec<&Entity> = block.entities.iter().collect();
        let (sin, cos) = ins.rotation.to_radians().sin_cos();
        let rows = usize::try_from(ins.row_count.max(1)).unwrap_or(1);
        let columns = usize::try_from(ins.column_count.max(1)).unwrap_or(1);
        for row in 0..rows {
            for column in 0..columns {
                pen.budget().piece()?;
                // the block's base to its origin, scaled, shifted along its rows and columns, turned, put down
                let offset = Vec2 {
                    x: qymcad_value::real(column) * ins.column_spacing,
                    y: qymcad_value::real(row) * ins.row_spacing,
                };
                let local = Affine3 {
                    linear: Matrix3 {
                        x: Vec3 { x: ins.x_scale_factor, y: 0.0, z: 0.0 },
                        y: Vec3 { x: 0.0, y: ins.y_scale_factor, z: 0.0 },
                        z: Vec3 { x: 0.0, y: 0.0, z: 1.0 },
                    },
                    shift: Vec3 {
                        x: -block.base_point.x * ins.x_scale_factor + offset.x,
                        y: -block.base_point.y * ins.y_scale_factor + offset.y,
                        z: 0.0,
                    },
                };
                let turned = Affine3 {
                    linear: Matrix3 {
                        x: Vec3 { x: cos, y: sin, z: 0.0 },
                        y: Vec3 { x: -sin, y: cos, z: 0.0 },
                        z: Vec3 { x: 0.0, y: 0.0, z: 1.0 },
                    },
                    shift: Vec3 { x: ins.location.x, y: ins.location.y, z: 0.0 },
                };
                let place = local.then(turned).then(level.place);
                self.entities(&inner, Level { place, depth: level.depth + 1 }, pen)?;
            }
        }
        Ok(())
    }
}

/// A corner of a polyline and the bulge of the edge leaving it.
struct Corner {
    at: Point2,
    bulge: f64,
}

/// A polyline: its corners, and whether it closes.
struct Polyline {
    corners: Vec<Corner>,
    closed: bool,
}

/// A polyline as lines and arcs between its corners, a non-zero bulge giving an arc.
fn polyline(place: Affine3, p: &Polyline, pen: &mut Pen) -> Result<(), FileRefusal> {
    let n = p.corners.len();
    if n < 2 {
        return Ok(());
    }
    let last = if p.closed { n } else { n - 1 };
    for i in 0..last {
        let (Some(a), Some(b)) = (p.corners.get(i), p.corners.get((i + 1) % n)) else { continue };
        if a.at.distance(b.at) < NO_EDGE {
            continue;
        }
        // a bulge that is not a number makes an arc of no number, which is left out, not a straight edge
        if a.bulge.abs() > STRAIGHT || a.bulge.is_nan() {
            round(place, bulge_arc(Segment2 { from: a.at, to: b.at }, a.bulge), pen)?;
        } else {
            line(place, Ends3 { from: Point3::at(a.at, 0.0), to: Point3::at(b.at, 0.0) }, pen)?;
        }
    }
    Ok(())
}

/// The arc of a bulge: `bulge = tan(theta / 4)` with theta the angle it sweeps, positive counter-clockwise.
fn bulge_arc(chord: Segment2, bulge: f64) -> Arc2 {
    let Segment2 { from: p1, to: p2 } = chord;
    let cot = (1.0 / bulge - bulge) / 2.0;
    let centre = Point2 {
        x: f64::midpoint(p1.x, p2.x) - cot * (p2.y - p1.y) / 2.0,
        y: f64::midpoint(p1.y, p2.y) + cot * (p2.x - p1.x) / 2.0,
    };
    let from = p1 - centre;
    Arc2 {
        centre,
        radius: from.length(),
        start: from.heading(),
        sweep: Sweep::Part(Angle::radians(4.0 * bulge.atan())),
    }
}

/// An ELLIPSE: its minor axis is the extrusion crossed with the major one, shortened by the ratio.
fn ellipse(place: Affine3, e: &dxf::entities::Ellipse, pen: &mut Pen) -> Result<(), FileRefusal> {
    let n = Vec3 { x: e.normal.x, y: e.normal.y, z: e.normal.z };
    let major = Vec3 { x: e.major_axis.x, y: e.major_axis.y, z: e.major_axis.z };
    let minor = n.cross(major) * (e.minor_axis_ratio / n.length());
    let from = e.start_parameter;
    let to = if e.end_parameter <= from { e.end_parameter + Angle::TURN.to_radians() } else { e.end_parameter };
    let sweep = to - from;
    let sweep =
        if sweep >= Angle::TURN.to_radians() - STRAIGHT { Sweep::Whole } else { Sweep::Part(Angle::radians(sweep)) };
    let oval_arc = EllipseArc2 {
        centre: Point2 { x: e.center.x, y: e.center.y },
        major: Vec2 { x: major.x, y: major.y },
        minor: Vec2 { x: minor.x, y: minor.y },
        start: Angle::radians(from),
        sweep,
    };
    oval(place, oval_arc, pen)
}

/// What became of a spline.
#[derive(Clone, Copy)]
enum SplineRead {
    /// Drawn by its control data, or by its fit points when it is given by them alone.
    Drawn,
    /// Its control data makes no curve, so it is drawn through its fit points instead.
    Redrawn,
    /// Its numbers make no curve and it has nothing else to be drawn by: left out.
    Invalid,
    /// Nothing to draw it by, and nothing invalid in it: not read.
    Skipped,
}

/// A SPLINE: the rational B-spline of its control points, knots and weights; one given only by the points it runs
/// through goes through them as the sketch draws a spline through its nodes. The control data is used only when it
/// makes a curve ([`Rational::makes_a_curve`]); otherwise the fit points, when the spline has them, and the person
/// is told its numbers were invalid.
fn spline(place: Affine3, s: &dxf::entities::Spline, pen: &mut Pen) -> Result<(), FileRefusal> {
    let mark = pen.mark();
    let rational = rational_of(s);
    let plan = spline_plan(s, &rational);
    match plan.by {
        DrawBy::Control => rational.lay(place, pen)?,
        DrawBy::FitPoints => through_fit_points(place, s, pen)?,
        DrawBy::Nothing => {}
    }
    let read = if pen.keep_finite(mark, &named("SPLINE")) { plan.read } else { SplineRead::Drawn };
    read.tell(pen);
    Ok(())
}

/// The rational B-spline of a SPLINE's control points, knots and weights (a weight of 1 each where they do not match
/// the points).
fn rational_of(s: &dxf::entities::Spline) -> Rational {
    let poles: Vec<Point3> = s.control_points.iter().map(flat).collect();
    let weights = if s.weight_values.len() == poles.len() { s.weight_values.clone() } else { vec![1.0; poles.len()] };
    let degree = usize::try_from(s.degree_of_curve.max(1)).unwrap_or(1);
    Rational { degree, knots: s.knot_values.clone(), weights, poles, span: None }
}

/// What a spline is drawn by.
#[derive(Clone, Copy)]
enum DrawBy {
    /// Its control data, which makes a curve.
    Control,
    /// The points it runs through.
    FitPoints,
    /// Nothing.
    Nothing,
}

/// How a spline is drawn, and what is said of it when it lays a finite curve.
struct SplinePlan {
    by: DrawBy,
    read: SplineRead,
}

/// The plan of a spline from what its data makes: the control data where it makes a curve, else the fit points
/// where there are two finite ones at least; invalid where control data or a fit point is there and makes nothing.
fn spline_plan(s: &dxf::entities::Spline, rational: &Rational) -> SplinePlan {
    let made = rational.makes_a_curve();
    let fit_finite = s.fit_points.iter().all(|q| q.x.is_finite() && q.y.is_finite());
    let invalid = !made && (!rational.poles.is_empty() || !rational.knots.is_empty() || !fit_finite);
    let drawn = made || (s.fit_points.len() >= 2 && fit_finite);
    let by = if made {
        DrawBy::Control
    } else if drawn {
        DrawBy::FitPoints
    } else {
        DrawBy::Nothing
    };
    let read = match (drawn, invalid) {
        (true, false) => SplineRead::Drawn,
        (true, true) => SplineRead::Redrawn,
        (false, true) => SplineRead::Invalid,
        (false, false) => SplineRead::Skipped,
    };
    SplinePlan { by, read }
}

/// A spline through the fit points of `s`, laid through `place` as the sketch draws a spline through its nodes.
fn through_fit_points(place: Affine3, s: &dxf::entities::Spline, pen: &mut Pen) -> Result<(), FileRefusal> {
    let nodes: Vec<Point2> = s.fit_points.iter().map(|q| crate::drawing::lay::at(place, flat(q))).collect();
    let through = qymcad_curve2::SplineThrough { nodes, handles: Vec::new(), closure: qymcad_curve2::Closure::Open };
    if let Ok(b) = qymcad_curve2::BSpline::through(&through) {
        pen.push(qymcad_curve2::Curve::Spline(b))?;
    }
    Ok(())
}

impl SplineRead {
    /// What became of the spline said on the pen; nothing for a spline drawn.
    fn tell(self, pen: &mut Pen) {
        match self {
            SplineRead::Drawn => {}
            SplineRead::Redrawn => pen.count(named("SPLINE"), LeftOutWhy::Redrawn),
            SplineRead::Invalid => pen.count(named("SPLINE"), LeftOutWhy::Invalid),
            SplineRead::Skipped => pen.count(named("SPLINE"), LeftOutWhy::NotRead),
        }
    }
}
