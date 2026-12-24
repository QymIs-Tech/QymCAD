//! A recognised mesh built into faces: every face of a [`Recognition`] laid out as the records of
//! `crate::ffi::recognised`, built on its surface, bounded by its loops, sewn, closed into a solid where the faces
//! close; or tried face by face, each face's area and unsewn sides told. Wraps the entries of `recognised.cpp`.

#![expect(
    unsafe_code,
    reason = "the recognised entries of `crate::ffi`, called with a request whose nested lists point into storage that \
              lives for the call"
)]

use qymcad_kernel_port::MeshStep;
use qymcad_math::Length;
use qymcad_meshfit::{
    EdgeCurve, EdgeEnds, EdgeSide, FaceBuild, FaceTried, Facing, Hold, RecognisedFace, RecognisedSurface, Recognition,
    Way,
};

use crate::ffi::{
    Code, QymAngleSpan, QymCircle, QymCoilFace, QymCone, QymCylinder, QymDrawnAt, QymEdgeUse, QymEllipse, QymFaceBuilt,
    QymFaceTriedRow, QymFacing, QymFreeFace, QymHelixFace, QymHold, QymLengthSpan, QymParamSpan, QymPoint3,
    QymRecCurve, QymRecEdge, QymRecEnds, QymRecFace, QymRecLoop, QymRecMeshFace, QymRecSide, QymRecSurface,
    QymRecSurfaceFace, QymRecognisedAsk, QymRecognisedOut, QymRoundHelixFace, QymRunWay, QymScrew, QymSlice, QymSphere,
    QymSplineFace, QymSplineFrame, QymTorus, QymTriangle3, qym_build_recognised, qym_try_recognised,
};

use super::handles::rows_out;
use super::status::{Refused, check};
use super::{Context, Shape, axis_record, plane_record, point_record, unit_record};

/// The lists of the records of one face, laid out before any record points into them.
#[derive(Default)]
struct FaceStore {
    /// The edge uses of every loop.
    uses: Vec<Vec<QymEdgeUse>>,
    /// The loops, pointing into `uses`.
    loops: Vec<QymRecLoop>,
    /// The samples of a free wall, the poles of a spline wall, or nothing.
    points: Vec<QymPoint3>,
    /// The triangles of a region left as mesh.
    triangles: Vec<QymTriangle3>,
}

/// A place of a recognition as the bridge counts it.
fn place(index: usize, step: &'static str) -> Result<u32, Refused> {
    u32::try_from(index).map_err(|_| Refused::fault(step, "a recognition too large for the bridge"))
}

/// The store of one face.
fn face_store(face: &RecognisedFace, step: &'static str) -> Result<FaceStore, Refused> {
    let mut store = FaceStore::default();
    match face {
        RecognisedFace::Surface(surface) => {
            for face_loop in &surface.loops {
                let uses = face_loop
                    .uses
                    .iter()
                    .map(|u| {
                        let way = match u.way {
                            Way::Along => QymRunWay::Along,
                            Way::Against => QymRunWay::Against,
                        };
                        Ok(QymEdgeUse { edge: place(u.edge, step)?, way: Code::of(way) })
                    })
                    .collect::<Result<Vec<_>, Refused>>()?;
                store.uses.push(uses);
            }
            store.loops = store.uses.iter().map(|uses| QymRecLoop { uses: QymSlice::of(uses) }).collect();
            store.points = match &surface.surface {
                RecognisedSurface::Free(free) => free.samples.iter().map(|p| point_record(*p)).collect(),
                RecognisedSurface::Spline(spline) => spline.poles().iter().map(|p| point_record(*p)).collect(),
                RecognisedSurface::Plane(_)
                | RecognisedSurface::Cylinder(_)
                | RecognisedSurface::Cone(_)
                | RecognisedSurface::Sphere(_)
                | RecognisedSurface::Torus(_)
                | RecognisedSurface::Helix(_)
                | RecognisedSurface::RoundHelix(_)
                | RecognisedSurface::Coil(_) => Vec::new(),
            };
        }
        RecognisedFace::Mesh(patch) => {
            store.triangles =
                patch.triangles.iter().map(|t| QymTriangle3 { corners: t.corners.map(point_record) }).collect();
        }
    }
    Ok(store)
}

/// The record of a screw motion.
fn screw_record(screw: qymcad_meshfit::Screw) -> QymScrew {
    QymScrew { axis: axis_record(screw.axis), reference: unit_record(screw.reference), rise: screw.rise }
}

/// The record of a span of angles.
fn angles(span: qymcad_meshfit::AngleSpan) -> QymAngleSpan {
    QymAngleSpan { from: span.from.to_radians(), to: span.to.to_radians() }
}

/// The record of a face, pointing into its store.
fn face_record(face: &RecognisedFace, store: &FaceStore, step: &'static str) -> Result<QymRecFace, Refused> {
    let surface = match face {
        RecognisedFace::Mesh(_) => {
            return Ok(QymRecFace::Mesh(QymRecMeshFace { triangles: QymSlice::of(&store.triangles) }));
        }
        RecognisedFace::Surface(surface) => surface,
    };
    let record = match &surface.surface {
        RecognisedSurface::Plane(plane) => QymRecSurface::Plane(plane_record(*plane)),
        RecognisedSurface::Cylinder(c) => {
            QymRecSurface::Cylinder(QymCylinder { axis: axis_record(c.axis()), radius: c.radius().mm })
        }
        RecognisedSurface::Cone(c) => QymRecSurface::Cone(QymCone {
            apex: point_record(c.apex),
            axis: unit_record(c.axis),
            half_angle: c.half_angle.to_radians(),
        }),
        RecognisedSurface::Sphere(s) => {
            QymRecSurface::Sphere(QymSphere { centre: point_record(s.centre), radius: s.radius.mm })
        }
        RecognisedSurface::Torus(t) => QymRecSurface::Torus(QymTorus {
            centre: point_record(t.centre),
            axis: unit_record(t.axis),
            major: t.major.mm,
            minor: t.minor.mm,
        }),
        RecognisedSurface::Helix(h) => QymRecSurface::Helix(QymHelixFace {
            screw: screw_record(h.screw),
            radial: h.radial,
            axial: h.axial,
            offset: h.offset.mm,
            turn: angles(h.turn),
            reach: QymLengthSpan { from: h.reach.from.mm, to: h.reach.to.mm },
        }),
        RecognisedSurface::RoundHelix(h) => QymRecSurface::RoundHelix(QymRoundHelixFace {
            screw: screw_record(h.screw),
            middle: h.middle.mm,
            height: h.height.mm,
            round: h.round.mm,
            turn: angles(h.turn),
            circle: angles(h.circle),
        }),
        RecognisedSurface::Coil(c) => QymRecSurface::Coil(QymCoilFace {
            screw: screw_record(c.screw),
            radius: c.radius.mm,
            lift: c.lift.mm,
            wire: c.wire.mm,
            turn: angles(c.turn),
        }),
        RecognisedSurface::Spline(spline) => {
            let frame = spline.frame();
            QymRecSurface::Spline(QymSplineFace {
                poles_u: place(spline.poles_u(), step)?,
                poles_v: place(spline.poles_v(), step)?,
                knots_u: QymSlice::of(spline.knots_u()),
                knots_v: QymSlice::of(spline.knots_v()),
                poles: QymSlice::of(&store.points),
                frame: QymSplineFrame {
                    first: unit_record(frame.first),
                    second: unit_record(frame.second),
                    u: QymParamSpan { start: frame.u.start, length: frame.u.length },
                    v: QymParamSpan { start: frame.v.start, length: frame.v.length },
                },
            })
        }
        RecognisedSurface::Free(free) => {
            QymRecSurface::Free(QymFreeFace { normal: unit_record(free.normal), samples: QymSlice::of(&store.points) })
        }
    };
    Ok(QymRecFace::Surface(QymRecSurfaceFace {
        surface: record,
        loops: QymSlice::of(&store.loops),
        inside: point_record(surface.inside),
        facing: Code::of(match surface.facing {
            Facing::Out => QymFacing::Out,
            Facing::In => QymFacing::In,
        }),
    }))
}

/// The record of an edge, pointing into `points`.
fn edge_record(
    edge: &qymcad_meshfit::RecognisedEdge,
    points: &[QymPoint3],
    step: &'static str,
) -> Result<QymRecEdge, Refused> {
    let right = match edge.right {
        EdgeSide::Face(face) => QymRecSide::Face { face: place(face, step)? },
        EdgeSide::Open => QymRecSide::Open,
    };
    let ends = match edge.ends {
        EdgeEnds::Closed => QymRecEnds::Closed,
        EdgeEnds::Between { start, end } => QymRecEnds::Between { start: place(start, step)?, end: place(end, step)? },
    };
    let curve = match edge.curve {
        EdgeCurve::Line(line) => QymRecCurve::Line(axis_record(line)),
        EdgeCurve::Circle(circle) => QymRecCurve::Circle(QymCircle {
            centre: point_record(circle.centre()),
            axis: unit_record(circle.axis()),
            radius: circle.radius().mm,
        }),
        EdgeCurve::Ellipse(e) => QymRecCurve::Ellipse(QymEllipse {
            centre: point_record(e.centre),
            normal: unit_record(e.normal),
            major_direction: unit_record(e.major_direction),
            major: e.major.mm,
            minor: e.minor.mm,
        }),
        EdgeCurve::Polyline => QymRecCurve::Polyline,
        EdgeCurve::Through(hold) => QymRecCurve::Through {
            hold: Code::of(match hold {
                Hold::Loose => QymHold::Loose,
                Hold::Close => QymHold::Close,
            }),
        },
    };
    Ok(QymRecEdge { left: place(edge.left, step)?, right, ends, curve, points: QymSlice::of(points) })
}

/// A recognition laid out as the records of the request: every list a record points into is owned here, so the
/// records stay valid while this lives (moving it moves no list's storage).
struct Laid {
    /// The lists of each face, which `faces` points into.
    _stores: Vec<FaceStore>,
    /// The points of each edge, which `edges` points into.
    _edge_points: Vec<Vec<QymPoint3>>,
    /// The corners.
    vertices: Vec<QymPoint3>,
    /// The face records.
    faces: Vec<QymRecFace>,
    /// The edge records.
    edges: Vec<QymRecEdge>,
}

impl Laid {
    /// `recognition` laid out.
    fn of(recognition: &Recognition, step: &'static str) -> Result<Laid, Refused> {
        let stores = recognition.faces.iter().map(|f| face_store(f, step)).collect::<Result<Vec<_>, Refused>>()?;
        let edge_points: Vec<Vec<QymPoint3>> =
            recognition.edges.iter().map(|e| e.points.iter().map(|p| point_record(*p)).collect()).collect();
        let vertices: Vec<QymPoint3> = recognition.vertices.iter().map(|p| point_record(*p)).collect();
        let faces = recognition
            .faces
            .iter()
            .zip(&stores)
            .map(|(face, store)| face_record(face, store, step))
            .collect::<Result<Vec<_>, Refused>>()?;
        let edges = recognition
            .edges
            .iter()
            .zip(&edge_points)
            .map(|(edge, points)| edge_record(edge, points, step))
            .collect::<Result<Vec<_>, Refused>>()?;
        Ok(Laid { _stores: stores, _edge_points: edge_points, vertices, faces, edges })
    }

    /// The request, borrowing the lists of `self`, held to `tolerance`.
    fn ask(&self, tolerance: Length) -> QymRecognisedAsk {
        QymRecognisedAsk {
            faces: QymSlice::of(&self.faces),
            edges: QymSlice::of(&self.edges),
            vertices: QymSlice::of(&self.vertices),
            tolerance: tolerance.mm,
        }
    }
}

/// The faces of `recognition` built on their surfaces and sewn, held to `tolerance`.
pub(crate) fn build(cx: &Context, recognition: &Recognition, tolerance: Length) -> Result<Shape, Refused> {
    let step = "recognise/build";
    let laid = Laid::of(recognition, step)?;
    let ask = laid.ask(tolerance);
    let mut out = core::ptr::null_mut();
    let mut report = QymRecognisedOut { faces_built: 0, faces_refused: 0, free_edges: 0, loose_dropped: 0 };
    // SAFETY: the request, its lists and the stores they point into live in `laid` for the call; `out` and `report`
    // are locals the entry writes once.
    let status = unsafe { qym_build_recognised(cx.record(), &raw const ask, &raw mut out, &raw mut report) };
    check(&status, step)?;
    Shape::from_handed(out, step)
}

/// What the faces of a trial are held to: the distance off their surfaces, and the step their body is to be drawn at.
#[derive(Clone, Copy, Debug)]
pub(crate) struct HeldTo {
    /// The distance.
    pub(crate) tolerance: Length,
    /// The step of the drawing.
    pub(crate) drawn: MeshStep,
}

/// What each face of `recognition` came to, held as `to` says: built or not and the area it took of its surface, and
/// the sides no second face met when the faces are sewn as [`build`] sews them; a face of a closed body the drawing has
/// a hole in is not built. One record per face, in order.
pub(crate) fn try_faces(cx: &Context, recognition: &Recognition, to: HeldTo) -> Result<Vec<FaceTried>, Refused> {
    let step = "recognise/trial";
    let laid = Laid::of(recognition, step)?;
    let ask = laid.ask(to.tolerance);
    let drawn = QymDrawnAt { deflection: to.drawn.deflection.mm, angle: to.drawn.angle.to_radians() };
    let rows: Vec<QymFaceTriedRow> = rows_out(step, |out| {
        // SAFETY: the request, its lists and the stores they point into live in `laid` for the call, and `drawn` is a
        // local; `out` points at a local the entry writes once.
        unsafe { qym_try_recognised(cx.record(), &raw const ask, &raw const drawn, out) }
    })?;
    if rows.len() != recognition.faces.len() {
        return Err(Refused::fault(step, "a trial told another number of faces than it was asked"));
    }
    rows.iter()
        .map(|row| {
            let build = match row.build.get() {
                Some(QymFaceBuilt::Built) => FaceBuild::Built { area: row.area },
                Some(QymFaceBuilt::Failed) => FaceBuild::Failed,
                None => return Err(Refused::fault(step, "a face tried came back with a code of no outcome")),
            };
            Ok(FaceTried { build, unsewn: row.unsewn })
        })
        .collect()
}
