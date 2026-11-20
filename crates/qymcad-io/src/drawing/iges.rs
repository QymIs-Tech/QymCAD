//! IGES as a drawing: the curves of a flat drawing - lines, arcs, polylines, splines - often wrapped in subfigures
//! defined once and placed many times, read into sketch curves.
//!
//! Exact geometry - surfaces and solids - is the kernel's to read. A drawing is not: the kernel's reader passes over
//! the network subfigures and arrays such files are built from. Measured on a reported file (a chip library cell):
//! the kernel gave one 10 x 5 rectangle out of a cell of fourteen polylines and eight contacts. Every subfigure,
//! instance and array position spends one piece of the budget: an array of 2^32 positions is refused, not walked.

use std::collections::HashSet;

use qymcad_curve2::{Arc2, Span, Sweep};
use qymcad_math::{Affine3, AffineRows, Angle, Matrix3, Point2, Point3, Vec3};
use qymcad_value::Limits;

use crate::drawing::iges_parse::{Blank, Entity, IgesFile, Subordinate, Use, int, num, pointer};
use crate::drawing::lay::{Ends3, Rational, line, round};
use crate::drawing::{EntityName, LeftOutWhy, Pen, ReadDrawing, Shown};
use crate::format::FormatId;
use crate::place::identity;
use crate::refusal::FileRefusal;
use crate::unit::FileUnitSeen;

/// Entity types of IGES the drawing knows.
mod types {
    pub(super) const ARC: u32 = 100;
    pub(super) const COMPOSITE: u32 = 102;
    pub(super) const COPIOUS: u32 = 106;
    pub(super) const LINE: u32 = 110;
    pub(super) const TRANSFORM: u32 = 124;
    pub(super) const SPLINE: u32 = 126;
    pub(super) const VIEW: u32 = 132;
    pub(super) const SUBFIGURE: u32 = 308;
    pub(super) const NETWORK_SUBFIGURE: u32 = 320;
    pub(super) const GROUP: u32 = 402;
    pub(super) const PROPERTY: u32 = 406;
    pub(super) const INSTANCE: u32 = 408;
    pub(super) const ARRAY: u32 = 412;
    pub(super) const NETWORK_INSTANCE: u32 = 420;
}

/// Two ends of an arc closer than this share of its radius plus one make a whole circle.
const SAME_END: f64 = 1e-9;

/// The curves of an IGES drawing, in millimetres.
pub(crate) fn read(bytes: &[u8], pen: &mut Pen) -> Result<ReadDrawing, FileRefusal> {
    let text = String::from_utf8_lossy(bytes);
    let file = IgesFile::parse(&text).ok_or(FileRefusal::NotThisFormat { format: FormatId::Iges })?;
    let to_mm = match file.unit {
        FileUnitSeen::Stated(unit) => unit.length().mm,
        FileUnitSeen::NotStated => 1.0,
    };
    let drawing = Drawing { file: &file, to_mm: Affine3::scale(to_mm) };
    let shown = drawing.draw(pen)?;
    Ok(ReadDrawing { unit: file.unit, shown })
}

/// The type number of an entity as the name of its kind.
fn type_name(typ: u32) -> EntityName {
    EntityName::IgesType { number: typ }
}

/// Where an instance puts what it places: its X, Y, Z and its scales.
struct Instance {
    at: Vec3,
    scale: Vec3,
}

/// An entity to draw: its directory entry, the place it stands in, how deep it sits.
#[derive(Clone, Copy)]
struct Placed {
    de: usize,
    place: Affine3,
    depth: usize,
}

/// The file being drawn.
struct Drawing<'f> {
    file: &'f IgesFile,
    to_mm: Affine3,
}

impl Drawing<'_> {
    fn entity(&self, de: usize) -> Option<&Entity> {
        self.file.entities.get(&de)
    }

    /// The transform an entity's own directory entry carries, chained through transforms of transforms as far as
    /// [`Limits::MAX_DEPTH_IGES_TRANSFORMS`].
    fn own_matrix(&self, de: usize) -> Affine3 {
        let mut result = identity();
        let mut at = de;
        for _ in 0..Limits::MAX_DEPTH_IGES_TRANSFORMS {
            let Some(e) = self.entity(at).filter(|e| e.matrix != 0) else { break };
            let Some(t) = self.entity(e.matrix).filter(|t| t.typ == types::TRANSFORM) else { break };
            let v: Vec<f64> = t.params.iter().skip(1).take(12).map(|s| num(s).unwrap_or(0.0)).collect();
            let Ok(rows) = <[f64; 12]>::try_from(v) else { break };
            result = result.then(Affine3::from_rows(AffineRows { values: rows }));
            at = e.matrix;
        }
        result
    }

    /// The place of instance `de` under `parent`: its scales first, then its own matrix, then its X, Y, Z, which its
    /// own matrix does not move (IGES 5.3, 3.6.2). Applied after the X, Y, Z the matrix swung the position about the
    /// origin as well - a quarter turn took (100,0) to (0,100).
    fn instance(&self, de: usize, parent: Affine3, inst: &Instance) -> Affine3 {
        let shift = Affine3 { linear: Matrix3::IDENTITY, shift: inst.at };
        let scaled = Affine3 {
            linear: Matrix3 {
                x: Vec3 { x: inst.scale.x, y: 0.0, z: 0.0 },
                y: Vec3 { x: 0.0, y: inst.scale.y, z: 0.0 },
                z: Vec3 { x: 0.0, y: 0.0, z: inst.scale.z },
            },
            shift: Vec3::ZERO,
        };
        scaled.then(self.own_matrix(de)).then(shift).then(parent)
    }

    /// The entities a subfigure, a composite curve or an instance refers to.
    fn references(&self, de: usize) -> Vec<usize> {
        let Some(e) = self.entity(de) else { return Vec::new() };
        let at = |k: usize| e.params.get(k).and_then(|s| pointer(s));
        let count = |k: usize| e.params.get(k).and_then(|s| int(s)).and_then(|v| usize::try_from(v).ok()).unwrap_or(0);
        match e.typ {
            types::SUBFIGURE | types::NETWORK_SUBFIGURE => {
                (0..count(3).min(e.params.len())).filter_map(|k| at(4 + k)).collect()
            }
            types::COMPOSITE => (0..count(1).min(e.params.len())).filter_map(|k| at(2 + k)).collect(),
            types::INSTANCE | types::NETWORK_INSTANCE | types::ARRAY => at(1).into_iter().collect(),
            _ => Vec::new(),
        }
    }

    /// What is drawn at the top: visible, not an annotation, and independent - or a member of a group that nothing
    /// places, since a group only gathers what exists on its own. Reported behaviour: two lines of a 402 did not
    /// come in, and a drawing of grouped lines only was refused as empty. A library places nothing and only defines
    /// subfigures: then every definition nobody else uses is shown.
    fn draw(&self, pen: &mut Pen) -> Result<Shown, FileRefusal> {
        let placed: HashSet<usize> = self.file.order.iter().flat_map(|de| self.references(*de)).collect();
        let on_its_own = |de: usize, e: &Entity| match e.subordinate {
            Subordinate::Independent => true,
            Subordinate::Logically => !placed.contains(&de),
            Subordinate::Physically | Subordinate::Both => false,
        };
        let mut drawn = false;
        for &de in &self.file.order {
            let Some(e) = self.entity(de) else { continue };
            if !on_its_own(de, e) || e.blanked == Blank::Blanked {
                continue;
            }
            if e.use_flag == Use::Annotation {
                pen.count(type_name(e.typ), LeftOutWhy::NotRead);
                continue;
            }
            let structural =
                [types::SUBFIGURE, types::NETWORK_SUBFIGURE, types::TRANSFORM, types::GROUP, types::PROPERTY];
            if !structural.contains(&e.typ) {
                drawn |= self.draw_one(Placed { de, place: self.to_mm, depth: 0 }, pen)?;
            }
        }
        if drawn {
            return Ok(Shown::Placed);
        }
        let mut definitions = false;
        for &de in &self.file.order {
            let Some(e) = self.entity(de) else { continue };
            if matches!(e.typ, types::SUBFIGURE | types::NETWORK_SUBFIGURE) && !placed.contains(&de) {
                definitions |= self.draw_one(Placed { de, place: self.to_mm, depth: 0 }, pen)?;
            }
        }
        Ok(if definitions { Shown::DefinitionsOnly } else { Shown::Placed })
    }

    /// Draw one entity under its place. Returns whether it drew anything.
    fn draw_one(&self, at: Placed, pen: &mut Pen) -> Result<bool, FileRefusal> {
        let Some(e) = self.entity(at.de) else { return Ok(false) };
        if at.depth > Limits::MAX_DEPTH_IGES_SUBFIGURES {
            // a subfigure that contains itself
            return Ok(false);
        }
        let place = self.own_matrix(at.de).then(at.place);
        let mark = pen.mark();
        if matches!(e.typ, types::ARC | types::COPIOUS | types::LINE | types::SPLINE) {
            // a number that is not a number leaves its curve out, named
            if !e.params.iter().skip(1).all(|s| num(s).is_none_or(f64::is_finite)) {
                pen.count(type_name(e.typ), LeftOutWhy::Invalid);
                return Ok(false);
            }
            draw_curve(place, e, pen)?;
            pen.keep_finite(mark, &type_name(e.typ));
        } else {
            self.draw_structure(at, place, e, pen)?;
        }
        Ok(pen.mark() > mark)
    }

    /// A structural entity at `at`: the members of a composite or a subfigure under `place` (its place with its own
    /// matrix), the base of an instance or an array under the place it stands in (an instance turns by itself), or an
    /// entity not read.
    fn draw_structure(&self, at: Placed, place: Affine3, e: &Entity, pen: &mut Pen) -> Result<(), FileRefusal> {
        match e.typ {
            types::COMPOSITE | types::SUBFIGURE | types::NETWORK_SUBFIGURE => {
                for c in self.references(at.de) {
                    pen.budget().piece()?;
                    self.draw_one(Placed { de: c, place, depth: at.depth + 1 }, pen)?;
                }
            }
            types::INSTANCE | types::NETWORK_INSTANCE => self.draw_instance(at, e, pen)?,
            types::ARRAY => self.array(at, e, pen)?,
            types::TRANSFORM | types::GROUP | types::PROPERTY | types::VIEW => {}
            other => pen.count(type_name(other), LeftOutWhy::NotRead),
        }
        Ok(())
    }

    /// An instance (408) or a network instance (420): its base drawn under the instance's place.
    fn draw_instance(&self, at: Placed, e: &Entity, pen: &mut Pen) -> Result<(), FileRefusal> {
        let v = |k: usize| number(e, k);
        let given = |k: usize| e.params.get(k).is_some_and(|x| !x.trim().is_empty());
        let or = |k: usize, default: f64| if given(k) { v(k) } else { default };
        // DE, X, Y, Z, then the scale (408) or the scales XS, YS, ZS (420), 1 and XS when not given
        let xs = or(5, 1.0);
        let scales = if e.typ == types::INSTANCE {
            Vec3 { x: xs, y: xs, z: xs }
        } else {
            Vec3 { x: xs, y: or(6, xs), z: or(7, xs) }
        };
        let inst = Instance { at: Vec3 { x: v(2), y: v(3), z: v(4) }, scale: scales };
        if let Some(base) = self.references(at.de).first() {
            pen.budget().piece()?;
            let placed = self.instance(at.de, at.place, &inst);
            self.draw_one(Placed { de: *base, place: placed, depth: at.depth + 1 }, pen)?;
        }
        Ok(())
    }

    /// A rectangular array (412): base, scale, lower-left corner, columns, rows, column and row spacing, rotation;
    /// then the count of the DO/DON'T list (0: every position), DO (0) or DON'T (1), and the positions, numbered
    /// from 1 at the lower left up each column, then up the next (IGES 5.3, 4.136).
    fn array(&self, at: Placed, e: &Entity, pen: &mut Pen) -> Result<(), FileRefusal> {
        let v = |k: usize| number(e, k);
        let integer = |k: usize| e.params.get(k).and_then(|s| int(s)).unwrap_or(0);
        let given = |k: usize| e.params.get(k).is_some_and(|x| !x.trim().is_empty());
        let s = if given(2) { v(2) } else { 1.0 };
        let count = |k: usize| usize::try_from(integer(k).max(1)).unwrap_or(1);
        let (columns, rows) = (count(6), count(7));
        let (dc, dr, a) = (v(8), v(9), v(10));
        let Some(base) = self.references(at.de).first().copied() else { return Ok(()) };
        let listed_count = usize::try_from(integer(11).max(0)).unwrap_or(0).min(e.params.len());
        let listed: HashSet<i64> = (0..listed_count).map(|k| integer(13 + k)).collect();
        let dont = integer(12) != 0;
        for c in 0..columns {
            for r in 0..rows {
                let number = c.saturating_mul(rows).saturating_add(r + 1);
                if !listed.is_empty() && listed.contains(&i64::try_from(number).unwrap_or(0)) == dont {
                    continue;
                }
                pen.budget().piece()?;
                let real = qymcad_value::real;
                let (lx, ly) = (real(c) * dc, real(r) * dr);
                let inst = Instance {
                    at: Vec3 { x: v(3) + lx * a.cos() - ly * a.sin(), y: v(4) + lx * a.sin() + ly * a.cos(), z: v(5) },
                    scale: Vec3 { x: s, y: s, z: s },
                };
                let placed = self.instance(at.de, at.place, &inst);
                self.draw_one(Placed { de: base, place: placed, depth: at.depth + 1 }, pen)?;
            }
        }
        Ok(())
    }
}

/// The parameters of an arc (100): its height, centre, start and end, counter-clockwise from start to end.
struct ArcParams {
    zt: f64,
    centre: Point2,
    start: Point2,
    end: Point2,
}

/// The number at `k` of the parameters of `e`, or 0 where it is missing or no number.
fn number(e: &Entity, k: usize) -> f64 {
    e.params.get(k).and_then(|s| num(s)).unwrap_or(0.0)
}

/// A curve entity - a line, an arc, copious data or a spline - drawn under `place`; a spline whose counts make no
/// curve is left out, named.
fn draw_curve(place: Affine3, e: &Entity, pen: &mut Pen) -> Result<(), FileRefusal> {
    let v = |k: usize| number(e, k);
    let point = |x: usize| Point3 { x: v(x), y: v(x + 1), z: v(x + 2) };
    match e.typ {
        types::LINE => line(place, Ends3 { from: point(1), to: point(4) }, pen)?,
        types::ARC => {
            let flat = |k: usize| Point2 { x: v(k), y: v(k + 1) };
            arc(place, &ArcParams { zt: v(1), centre: flat(2), start: flat(4), end: flat(6) }, pen)?;
        }
        types::COPIOUS => copious(place, e, pen)?,
        types::SPLINE if !spline(place, &e.params, pen)? => pen.count(type_name(e.typ), LeftOutWhy::Invalid),
        _ => {}
    }
    Ok(())
}

/// An arc, a whole circle when its two ends meet.
fn arc(place: Affine3, p: &ArcParams, pen: &mut Pen) -> Result<(), FileRefusal> {
    let lifted = Affine3 { linear: Matrix3::IDENTITY, shift: Vec3 { x: 0.0, y: 0.0, z: p.zt } }.then(place);
    let r = p.start.distance(p.centre);
    let whole = p.start.distance(p.end) < SAME_END * (1.0 + r);
    let from = p.start - p.centre;
    let to = p.end - p.centre;
    let t0 = from.heading().to_radians();
    let t1 = to.heading().to_radians();
    let sweep =
        if whole { Sweep::Whole } else { Sweep::Part(Angle::radians((t1 - t0).rem_euclid(Angle::TURN.to_radians()))) };
    round(lifted, Arc2 { centre: p.centre, radius: r, start: Angle::radians(t0), sweep }, pen)
}

/// A copious data entity (106): forms 11 and 63 (points in a plane at a common height), 12 (points in space), 13
/// (points with vectors) as a polyline, 63 closed; other forms are points or witness lines, not drawn.
fn copious(place: Affine3, e: &Entity, pen: &mut Pen) -> Result<(), FileRefusal> {
    let v = |k: usize| number(e, k);
    let ip = e.params.get(1).and_then(|s| int(s)).unwrap_or(0);
    let n = e.params.get(2).and_then(|s| int(s)).and_then(|n| usize::try_from(n).ok()).unwrap_or(0);
    // a count past the parameters given names points that are not there
    let n = n.min(e.params.len());
    let points: Vec<Point3> = match (ip, e.form) {
        (1, 11 | 63) => (0..n).map(|k| Point3 { x: v(4 + 2 * k), y: v(5 + 2 * k), z: v(3) }).collect(),
        (2, 12) => (0..n).map(|k| Point3 { x: v(3 + 3 * k), y: v(4 + 3 * k), z: v(5 + 3 * k) }).collect(),
        (3, 13) => (0..n).map(|k| Point3 { x: v(3 + 6 * k), y: v(4 + 6 * k), z: v(5 + 6 * k) }).collect(),
        _ => {
            pen.count(type_name(types::COPIOUS), LeftOutWhy::NotRead);
            return Ok(());
        }
    };
    for w in points.windows(2) {
        if let [a, b] = w {
            line(place, Ends3 { from: *a, to: *b }, pen)?;
        }
    }
    if e.form == 63
        && points.len() > 2
        && let (Some(first), Some(last)) = (points.first(), points.last())
        && first != last
    {
        line(place, Ends3 { from: *last, to: *first }, pen)?;
    }
    Ok(())
}

/// A rational B-spline curve (126). The counts come from the file: the upper index K, the degree M, then K + M + 2
/// knots, K + 1 weights, K + 1 points and the range V0, V1 (IGES 5.3, 4.23). Reported behaviour: K below M panicked
/// in the slicing of the knots, and a K past the list dropped the curve with no word. They are checked before
/// anything is taken by them. Returns whether the numbers made a curve.
fn spline(place: Affine3, p: &[String], pen: &mut Pen) -> Result<bool, FileRefusal> {
    let at = |k: usize| p.get(k).and_then(|s| num(s)).unwrap_or(0.0);
    let index = |k: usize| p.get(k).and_then(|s| int(s)).and_then(|v| usize::try_from(v).ok());
    let (Some(k), Some(degree)) = (index(1), index(2)) else { return Ok(false) };
    // V1 stands at 14 + 5K + M: after the type, the six numbers of the head, the knots, weights, points, V0
    let last = k.checked_mul(5).and_then(|f| f.checked_add(14 + degree));
    if k < degree || last.is_none_or(|l| l >= p.len()) {
        return Ok(false);
    }
    let nk = k + degree + 2;
    let knots: Vec<f64> = (0..nk).map(|i| at(7 + i)).collect();
    // a weight of zero is taken as one, as the writers that write it mean
    let weights: Vec<f64> = (0..=k).map(|i| at(7 + nk + i)).map(|w| if w == 0.0 { 1.0 } else { w }).collect();
    let poles: Vec<Point3> = (0..=k)
        .map(|i| Point3 { x: at(8 + nk + k + 3 * i), y: at(9 + nk + k + 3 * i), z: at(10 + nk + k + 3 * i) })
        .collect();
    let from = at(8 + nk + k + 3 * (k + 1));
    let to = at(9 + nk + k + 3 * (k + 1));
    let rational = Rational { degree, knots, weights, poles, span: Some(Span { from, to }) };
    if !rational.makes_a_curve() {
        return Ok(false);
    }
    rational.lay(place, pen)?;
    Ok(true)
}
