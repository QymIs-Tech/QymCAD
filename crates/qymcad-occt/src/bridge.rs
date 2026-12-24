//! The safe side of the bridge: one wrapper module per family of C++ entries (`docs/FFI.md`, section 3), the context
//! every working entry is called with, the conversions between the records of `crate::ffi` and the types of the port,
//! the label a face or an edge carries, and the storage a profile wire is laid out in for one call.
//!
//! Only the family modules hold `unsafe`, each with a `SAFETY` comment on every block; this module builds records of
//! plain data and the borrowed lists of a wire, which carry pointers but read nothing through them. A record that
//! borrows a list is made only inside the call that reads it, from storage that outlives the call.

mod blend;
mod blob;
mod boolean;
mod build;
mod exchange;
mod faces;
mod handles;
mod heal;
mod helical;
mod mesh;
pub(crate) mod naming;
mod process;
mod questions;
mod recognised;
mod shell;
mod status;
mod stop;

pub(crate) use blend::{
    Alone, AloneReach, AloneTry, BlendPair, BlendSize, Blended, ChamferLegs, EdgeLegs, FilletForm, FilletSize, LegRow,
    LimitCorners, Room, add_contours_laid_on_surface, blend_chain, chamfer, chamfer_legs, contours_laid_on_surface,
    fillet, fillet_alone, full_round, kept_in, limit, room,
};
pub(crate) use blob::{
    read as read_blob, read_settled as read_settled_blob, settled as settled_blob, state as shape_state,
};
pub(crate) use boolean::{
    Combined, Mirrored, MovedLabels, boolean, gather, mirror, moved, pattern, scaled, split_body, take_solid,
};
pub(crate) use build::{
    HoleTool, LoftMakes, PrismReach, PrismTool, ProfileSet, SweepLine, SweepTool, hole_tool, loft, primitive, prism,
    revolve, sweep,
};
pub(crate) use exchange::{ExportRow, FileBytes, SolidRead, read as read_file, write as write_file};
pub(crate) use faces::{
    DraftTool, ReplaceTool, Trimmed, copy_faces, draft, patch, push_face, remove_faces, replace_faces, split_faces,
    stitch, trim,
};
pub(crate) use handles::Shape;
pub(crate) use heal::{drop_slivers, fix, pinched};
pub(crate) use helical::helical;
pub(crate) use mesh::{EdgeList, EdgeRow, Laying, Tessellation, TrianglesHeld, edges, from_mesh, strays, tessellate};
pub(crate) use naming::{
    EdgeOnFace, NamingFacts, OnFace, PieceSide, Relabel, Relabels, facts, piece_sides, relabel, unshare_edges,
};
pub(crate) use process::{fit_pool, heaps, init, leave, pool_threads, version};
pub(crate) use questions::{
    BodyKindOf, BoxMethod, CurvatureRow, Element, FaceCurvatureRow, FaceRow, PlacedPair, PlacedShape, Precision,
    blend_ribbon, bounds, edge_curvature, face_axis, face_edges, faces, interference, keep_exact_box, kind, marks,
    names_held, shares, solids, tolerance, validity, volume,
};
pub(crate) use recognised::{HeldTo, build as build_recognised, try_faces as try_recognised};
pub(crate) use shell::{Plate, PlateOf, ShellWalls, Walled, offset_faces, shell, thicken};
pub(crate) use status::{BlendCame, FileFault, Refused, Why};
pub(crate) use stop::Hearing;
use stop::stop_asked;

use qymcad_curve2::Closure;
use qymcad_curve2::wire::{EdgeShape, ProfileWire, WireLoop};
use qymcad_kernel_port::{FaceRole, NameId};
use qymcad_math::{AxisLine, Frame3, Matrix3, Placement, Plane, Point3, Rotation3, Unit3, Vec3, tol};

use crate::ffi::{
    Code, QymAxis, QymClosure, QymContext, QymEdgeShape, QymFrame3, QymLabel, QymLabelKind, QymLabelSource, QymName,
    QymParallel, QymPlacement, QymPlane, QymPoint3, QymSlice, QymSplineRecord, QymStopHook, QymTolerances, QymVec3,
    QymWire, QymWireEdge, QymWireLoop,
};
use crate::naming::NameOrder;

/// Whether the booleans of a call divide their work between the threads of OCCT's own pool (`SetRunParallel`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Lanes {
    /// On the calling thread alone: the budget is one thread, or other work of the program holds part of it.
    OneThread,
    /// On the threads of OCCT's pool (sized to `ThreadBudget::occt_share` once by the factory), under a lease of the
    /// whole budget held for the call.
    Pool,
}

/// What every working entry of one call is called with: whether its booleans run on OCCT's pool and the tolerances of
/// sameness from [`qymcad_math::tol`]. Made per call by the session, [`Lanes::Pool`] only while it holds the whole
/// thread budget; there is no process switch.
/// A CONTEXT THAT HEARS A STOP, borrowing the stop it points at: its context is lent out only while the stop lives.
pub(crate) struct Heard<'a> {
    cx: Context,
    stop: core::marker::PhantomData<&'a Hearing<'a>>,
}

impl Heard<'_> {
    /// The context, lent for as long as the stop it hears lives.
    pub(crate) fn cx(&self) -> &Context {
        &self.cx
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Context {
    record: QymContext,
}

impl Context {
    /// The context of a call running on `lanes`.
    pub(crate) fn new(lanes: Lanes) -> Context {
        let parallel = match lanes {
            Lanes::OneThread => QymParallel::OneThread,
            Lanes::Pool => QymParallel::Pool,
        };
        let tolerances = QymTolerances {
            same_point: tol::SAME_POINT.mm,
            profile_weld: tol::PROFILE_WELD.mm,
            weld: tol::WELD.mm,
            rough_volume: tol::ROUGH_VOLUME.share,
            held: tol::HELD.mm,
            parallel: tol::PARALLEL.to_radians(),
            tangent: tol::TANGENT.to_radians(),
        };
        Context {
            record: QymContext {
                parallel: Code::of(parallel),
                tolerances,
                stop: QymStopHook { asked: None, data: core::ptr::null() },
                tally: core::ptr::null(),
            },
        }
    }

    /// Whether a call of this context runs on OCCT's pool.
    pub(crate) fn on_the_pool(&self) -> bool {
        matches!(self.record.parallel.get(), Some(QymParallel::Pool))
    }

    /// This context with `stop` asked at every step OCCT takes inside a boolean of the call: the hook reads `stop`
    /// where it stands, so the context is lent out of a [`Heard`] that borrows `stop` - the compiler holds it within
    /// the life of the stop.
    pub(crate) fn hearing<'a>(&self, stop: &'a Hearing<'a>) -> Heard<'a> {
        let mut record = self.record;
        record.stop = QymStopHook { asked: Some(stop_asked), data: core::ptr::from_ref(stop).cast() };
        record.tally = &raw const stop.tally;
        Heard { cx: Context { record }, stop: core::marker::PhantomData }
    }

    /// The record, for a call.
    fn record(&self) -> *const QymContext {
        &raw const self.record
    }
}

/// What the C++ side calls a face or an edge of a shape it holds, decoded. Two labels are one when the fields their
/// kind reads are equal, which is what equality of this type is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) enum Label {
    /// A number in the walk of its own body.
    Positional {
        /// The number.
        index: u32,
    },
    /// A face the operation made, by its role in the recipe.
    Role(RoleLabel),
    /// A name of the document.
    Named {
        /// The name.
        name: NameId,
    },
}

/// The fields of a role label: the role, the places the recipe of the entry defines (`cpp/ffi.hpp`), and what they
/// are taken from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct RoleLabel {
    /// The role.
    pub(crate) role: FaceRole,
    /// The first place.
    pub(crate) index: u32,
    /// The second place.
    pub(crate) piece: u32,
    /// What the places are taken from.
    pub(crate) from: RoleFrom,
}

/// What the places of a role label are taken from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) enum RoleFrom {
    /// Places the recipe of the operation defines.
    Recipe,
    /// The place of a positional edge in its wire and the place of the region.
    WirePlace,
    /// The name of the face or edge the face is made after.
    Name {
        /// The name.
        name: NameId,
    },
}

impl Label {
    /// The label a record holds; `None` for a code that decodes to nothing (a fault of the C++ side).
    fn of(record: QymLabel) -> Option<Label> {
        Some(match record.kind.get()? {
            QymLabelKind::Positional => Label::Positional { index: record.index },
            QymLabelKind::Named => Label::Named { name: NameId::from_bits(record.name.bits) },
            QymLabelKind::Role => Label::Role(RoleLabel {
                role: record.role.get()?,
                index: record.index,
                piece: record.piece,
                from: match record.source.get()? {
                    QymLabelSource::Recipe => RoleFrom::Recipe,
                    QymLabelSource::WirePlace => RoleFrom::WirePlace,
                    QymLabelSource::Name => RoleFrom::Name { name: NameId::from_bits(record.name.bits) },
                },
            }),
        })
    }

    /// The record of the label; the fields its kind does not read are zero.
    fn record(self) -> QymLabel {
        let mut out = QymLabel {
            kind: Code::of(QymLabelKind::Positional),
            role: Code::of(FaceRole::CapStart),
            index: 0,
            piece: 0,
            source: Code::of(QymLabelSource::Recipe),
            name: QymName { bits: 0 },
        };
        match self {
            Label::Positional { index } => out.index = index,
            Label::Named { name } => {
                out.kind = Code::of(QymLabelKind::Named);
                out.name = name_record(name);
            }
            Label::Role(role) => {
                out.kind = Code::of(QymLabelKind::Role);
                out.role = Code::of(role.role);
                out.index = role.index;
                out.piece = role.piece;
                match role.from {
                    RoleFrom::Recipe => {}
                    RoleFrom::WirePlace => out.source = Code::of(QymLabelSource::WirePlace),
                    RoleFrom::Name { name } => {
                        out.source = Code::of(QymLabelSource::Name);
                        out.name = name_record(name);
                    }
                }
            }
        }
        out
    }

    /// The record of a Named label of `name`, its order in the two places the kind leaves free: `index` the node the
    /// name was handed out at, `piece` its place within the node (`cpp/ffi.hpp`, the merge rule).
    pub(crate) fn named_record(name: NameId, order: NameOrder) -> QymLabel {
        let mut out = Label::Named { name }.record();
        out.index = order.node;
        out.piece = order.within;
        out
    }

    /// The name of a Named label.
    pub(crate) fn name(self) -> Option<NameId> {
        match self {
            Label::Named { name } => Some(name),
            Label::Positional { .. } | Label::Role(_) => None,
        }
    }
}

/// The record of a name.
fn name_record(name: NameId) -> QymName {
    QymName { bits: name.bits() }
}

/// The records of names, for a list borrowed by one call.
fn name_records(names: &[NameId]) -> Vec<QymName> {
    names.iter().map(|n| name_record(*n)).collect()
}

/// The record of a point.
fn point_record(p: Point3) -> QymPoint3 {
    QymPoint3 { x: p.x, y: p.y, z: p.z }
}

/// The record of a displacement.
fn vector_record(v: Vec3) -> QymVec3 {
    QymVec3 { x: v.x, y: v.y, z: v.z }
}

/// The record of a direction.
fn unit_record(u: Unit3) -> QymVec3 {
    vector_record(u.get())
}

/// The record of a frame.
fn frame_record(f: Frame3) -> QymFrame3 {
    QymFrame3 { origin: point_record(f.origin), x: unit_record(f.x), y: unit_record(f.y) }
}

/// The record of a plane.
fn plane_record(p: Plane) -> QymPlane {
    QymPlane { origin: point_record(p.origin), normal: unit_record(p.normal) }
}

/// The record of an axis.
fn axis_record(a: AxisLine) -> QymAxis {
    QymAxis { origin: point_record(a.origin), direction: unit_record(a.direction) }
}

/// The record of a placement: the images of the three axes and the shift.
fn placement_record(p: Placement) -> QymPlacement {
    let axis = |x: f64, y: f64, z: f64| vector_record(p.direction(Vec3 { x, y, z }));
    QymPlacement {
        x_axis: axis(1.0, 0.0, 0.0),
        y_axis: axis(0.0, 1.0, 0.0),
        z_axis: axis(0.0, 0.0, 1.0),
        shift: vector_record(p.shift),
    }
}

/// A point of a record.
fn point_of(p: QymPoint3) -> Point3 {
    Point3 { x: p.x, y: p.y, z: p.z }
}

/// A displacement of a record.
fn vector_of(v: QymVec3) -> Vec3 {
    Vec3 { x: v.x, y: v.y, z: v.z }
}

/// A direction of a record; `None` for one of no length.
fn unit_of(v: QymVec3) -> Option<Unit3> {
    vector_of(v).unit()
}

/// The placement of a record, its axes taken to the nearest rotation (a record the C++ side wrote is orthonormal to
/// its rounding).
fn placement_of(p: QymPlacement) -> Placement {
    let rotation =
        Rotation3::nearest(Matrix3 { x: vector_of(p.x_axis), y: vector_of(p.y_axis), z: vector_of(p.z_axis) });
    Placement { rotation, shift: vector_of(p.shift) }
}

/// The records of one profile wire, laid out for the length of one call: the edges of every loop, the loops of the
/// holes. The spline lists are borrowed from the wire itself. Built once and never changed, so the pointers the
/// records hold stay valid while the store lives.
struct WireStore<'a> {
    /// The wire, for its version.
    wire: &'a ProfileWire,
    /// The edges of the outer loop.
    outer: Vec<QymWireEdge>,
    /// The edges of every hole.
    _holes: Vec<Vec<QymWireEdge>>,
    /// The loops of the holes, pointing into `_holes`.
    hole_loops: Vec<QymWireLoop>,
}

impl<'a> WireStore<'a> {
    /// The store of `wire`.
    fn of(wire: &'a ProfileWire) -> WireStore<'a> {
        let holes: Vec<Vec<QymWireEdge>> = wire.holes().iter().map(loop_edges).collect();
        let hole_loops = holes.iter().map(|edges| QymWireLoop { edges: QymSlice::of(edges) }).collect();
        WireStore { wire, outer: loop_edges(wire.outer()), _holes: holes, hole_loops }
    }

    /// The record of the wire, pointing into the store.
    fn record(&self) -> QymWire {
        QymWire {
            version: self.wire.version(),
            outer: QymWireLoop { edges: QymSlice::of(&self.outer) },
            holes: QymSlice::of(&self.hole_loops),
        }
    }
}

/// The edge records of one loop; a spline's lists borrowed from the loop.
fn loop_edges(wire_loop: &WireLoop) -> Vec<QymWireEdge> {
    wire_loop
        .edges
        .iter()
        .map(|edge| QymWireEdge {
            shape: match &edge.shape {
                EdgeShape::Segment(s) => QymEdgeShape::Segment(*s),
                EdgeShape::Arc(a) => QymEdgeShape::Arc(*a),
                EdgeShape::Circle(c) => QymEdgeShape::Circle(*c),
                EdgeShape::Oval(o) => QymEdgeShape::Oval(*o),
                EdgeShape::Spline(s) => QymEdgeShape::Spline(QymSplineRecord {
                    poles: QymSlice::of(&s.poles),
                    knots: QymSlice::of(&s.knots),
                    closure: Code::of(match s.closure {
                        Closure::Open => QymClosure::Open,
                        Closure::Closed => QymClosure::Closed,
                    }),
                }),
            },
            role: edge.role,
        })
        .collect()
}
