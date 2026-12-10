//! The tools built from plane profiles and numbers: prism, revolve, sweep, loft, primitive, the drill of holes. A tool
//! is built alone; its boolean with the source is [`super::boolean`]. Wraps the entries
//! of `build.cpp`.

#![expect(
    unsafe_code,
    reason = "the build entries of `crate::ffi`, called with requests whose lists point into storage that lives for \
              the call"
)]

use qymcad_curve2::wire::ProfileWire;
use qymcad_kernel_port::{
    Crossing, HoleDepth, LoftResult, LoftWalls, NameId, PlacedWire, PrimitiveShape, Recess, RevolveTurn, UpToWay, Way,
};
use qymcad_math::{AxisLine, Frame3, Length, Placement, Plane};

use crate::ffi::{
    Code, QymBlockSize, QymConeSize, QymCrossing, QymCylinderSize, QymEdgesPath, QymHoleAsk, QymHoleDepth, QymHoleTool,
    QymLoftAsk, QymLoftResult, QymLoftWalls, QymName, QymPlacedWire, QymPrimitiveAsk, QymPrimitiveShape, QymPrismAsk,
    QymPrismReach, QymProfiles, QymRecess, QymRecessSize, QymRevolveAsk, QymSlice, QymSpanReach, QymSweepAsk,
    QymSweepPath, QymThroughAllReach, QymToolEnds, QymTorusSize, QymUpToFaceReach, QymUpToPlaneReach, QymUpToWay,
    QymWay, QymWire, qym_build_hole_tool, qym_build_loft, qym_build_primitive, qym_build_prism, qym_build_revolve,
    qym_build_sweep,
};

use super::handles::shape_out;
use super::status::Refused;
use super::{Context, Shape, WireStore, axis_record, frame_record, name_record, name_records, placement_record};

/// The regions of a profile operation on their plane.
#[derive(Clone, Copy)]
pub(crate) struct ProfileSet<'a> {
    /// The sketch plane.
    pub(crate) plane: Frame3,
    /// One wire per region.
    pub(crate) regions: &'a [ProfileWire],
}

/// How far a prism tool reaches, its bodies held.
#[derive(Clone, Copy)]
pub(crate) enum PrismReach<'a> {
    /// A fixed span along the normal.
    Span {
        /// Where it starts.
        start: Length,
        /// How long.
        length: Length,
        /// The body a one-sided cut crosses; `None` keeps the ends as drawn.
        cut_against: Option<&'a Shape>,
    },
    /// Through the whole of a body.
    ThroughAll {
        /// Which way.
        way: Way,
        /// The body.
        against: &'a Shape,
    },
    /// Up to a face of a body, or to the one of several each region meets.
    UpToFace {
        /// Where it starts.
        start: Length,
        /// The body.
        body: &'a Shape,
        /// The faces.
        faces: &'a [NameId],
        /// Which way.
        way: UpToWay,
        /// Which crossing of the face.
        crossing: Crossing,
    },
    /// Up to a plane.
    UpToPlane {
        /// Where it starts.
        start: Length,
        /// The plane.
        plane: Plane,
        /// Which way.
        way: UpToWay,
    },
}

/// A prism tool.
#[derive(Clone, Copy)]
pub(crate) struct PrismTool<'a> {
    /// The regions.
    pub(crate) profiles: ProfileSet<'a>,
    /// How far.
    pub(crate) reach: PrismReach<'a>,
}

/// The path of a sweep, its body held.
#[derive(Clone, Copy)]
pub(crate) enum SweepLine<'a> {
    /// A chain of curves of a path sketch.
    Sketch(&'a PlacedWire),
    /// A chain of edges of a held body.
    Edges {
        /// The body.
        body: &'a Shape,
        /// The edges.
        edges: &'a [NameId],
    },
}

/// A sweep tool.
#[derive(Clone, Copy)]
pub(crate) struct SweepTool<'a> {
    /// The regions.
    pub(crate) profiles: ProfileSet<'a>,
    /// The path.
    pub(crate) path: SweepLine<'a>,
}

/// The drill of holes against a body.
#[derive(Clone, Copy)]
pub(crate) struct HoleTool<'a> {
    /// The body the holes go into.
    pub(crate) against: &'a Shape,
    /// The tool.
    pub(crate) tool: qymcad_kernel_port::HoleTool,
    /// The sites, drilled against their normals.
    pub(crate) sites: &'a [Frame3],
}

/// The records of the regions of a profile set, laid out for one call.
struct ProfileStore<'a> {
    /// The plane.
    plane: Frame3,
    /// The stores of the wires, kept alive for the records that point into them.
    _wires: Vec<WireStore<'a>>,
    /// Their records.
    records: Vec<QymWire>,
}

impl<'a> ProfileStore<'a> {
    /// The store of `set`.
    fn of(set: ProfileSet<'a>) -> ProfileStore<'a> {
        let wires: Vec<WireStore<'a>> = set.regions.iter().map(WireStore::of).collect();
        let records = wires.iter().map(WireStore::record).collect();
        ProfileStore { plane: set.plane, _wires: wires, records }
    }

    /// The record, pointing into the store.
    fn record(&self) -> QymProfiles {
        QymProfiles { plane: frame_record(self.plane), regions: QymSlice::of(&self.records) }
    }
}

/// The record of a way.
fn way_record(way: Way) -> Code<QymWay> {
    Code::of(match way {
        Way::Forward => QymWay::Forward,
        Way::Backward => QymWay::Backward,
        Way::BothWays => QymWay::BothWays,
    })
}

/// The record of the way a tool up to a face or a plane runs.
fn up_to_way_record(way: UpToWay) -> Code<QymUpToWay> {
    Code::of(match way {
        UpToWay::Toward => QymUpToWay::Toward,
        UpToWay::Forward => QymUpToWay::Forward,
        UpToWay::Backward => QymUpToWay::Backward,
    })
}

/// The tool of a prism: walls `Wall`, caps `CapStart` / `CapEnd`.
pub(crate) fn prism(cx: &Context, tool: PrismTool<'_>) -> Result<Shape, Refused> {
    let profiles = ProfileStore::of(tool.profiles);
    // the names of the faces up to which the tool goes, laid out for the call
    let face_names: Vec<QymName> = match tool.reach {
        PrismReach::UpToFace { faces, .. } => faces.iter().copied().map(name_record).collect(),
        PrismReach::Span { .. } | PrismReach::ThroughAll { .. } | PrismReach::UpToPlane { .. } => Vec::new(),
    };
    let reach = match tool.reach {
        PrismReach::Span { start, length, cut_against } => QymPrismReach::Span(QymSpanReach {
            start: start.mm,
            length: length.mm,
            ends: match cut_against {
                None => QymToolEnds::Kept,
                Some(body) => QymToolEnds::OneSidedCut { against: body.ptr() },
            },
        }),
        PrismReach::ThroughAll { way, against } => {
            QymPrismReach::ThroughAll(QymThroughAllReach { way: way_record(way), against: against.ptr() })
        }
        PrismReach::UpToFace { start, body, faces: _, way, crossing } => QymPrismReach::UpToFace(QymUpToFaceReach {
            start: start.mm,
            body: body.ptr(),
            faces: QymSlice::of(&face_names),
            way: up_to_way_record(way),
            crossing: Code::of(match crossing {
                Crossing::First => QymCrossing::First,
                Crossing::Last => QymCrossing::Last,
            }),
        }),
        PrismReach::UpToPlane { start, plane, way } => QymPrismReach::UpToPlane(QymUpToPlaneReach {
            start: start.mm,
            plane: super::plane_record(plane),
            way: up_to_way_record(way),
        }),
    };
    let ask = QymPrismAsk { profiles: profiles.record(), reach };
    shape_out("prism/tool", |out| {
        // SAFETY: the request, the stores its lists point into and the shapes it names live for the call; `out` points
        // at a local the entry writes once.
        unsafe { qym_build_prism(cx.record(), &raw const ask, out) }
    })
}

/// The tool of a revolve: walls `Revolved`.
pub(crate) fn revolve(
    cx: &Context,
    profiles: ProfileSet<'_>,
    axis: AxisLine,
    turn: RevolveTurn,
) -> Result<Shape, Refused> {
    let profiles = ProfileStore::of(profiles);
    let ask = QymRevolveAsk {
        profiles: profiles.record(),
        axis: axis_record(axis),
        angle: turn.angle.to_radians(),
        way: way_record(turn.way),
    };
    shape_out("revolve/tool", |out| {
        // SAFETY: the request and the stores its lists point into live for the call; `out` points at a local.
        unsafe { qym_build_revolve(cx.record(), &raw const ask, out) }
    })
}

/// The records of a sweep path, laid out for one call.
enum PathStore<'a> {
    /// A sketch path: its plane and its wire.
    Sketch {
        /// The plane.
        plane: Frame3,
        /// The wire.
        wire: WireStore<'a>,
    },
    /// Edges of a held body.
    Edges {
        /// The body.
        body: &'a Shape,
        /// The names of the edges.
        names: Vec<QymName>,
    },
}

impl<'a> PathStore<'a> {
    /// The store of `line`.
    fn of(line: SweepLine<'a>) -> PathStore<'a> {
        match line {
            SweepLine::Sketch(path) => PathStore::Sketch { plane: path.plane, wire: WireStore::of(&path.wire) },
            SweepLine::Edges { body, edges } => PathStore::Edges { body, names: name_records(edges) },
        }
    }

    /// The record, pointing into the store.
    fn record(&self) -> QymSweepPath {
        match self {
            PathStore::Sketch { plane, wire } => {
                QymSweepPath::Sketch(QymPlacedWire { plane: frame_record(*plane), wire: wire.record() })
            }
            PathStore::Edges { body, names } => {
                QymSweepPath::Edges(QymEdgesPath { body: body.ptr(), edges: QymSlice::of(names) })
            }
        }
    }
}

/// The tool of a sweep: walls `Swept`.
pub(crate) fn sweep(cx: &Context, tool: SweepTool<'_>) -> Result<Shape, Refused> {
    let profiles = ProfileStore::of(tool.profiles);
    let path = PathStore::of(tool.path);
    let ask = QymSweepAsk { profiles: profiles.record(), path: path.record() };
    shape_out("sweep/tool", |out| {
        // SAFETY: the request, the stores its lists point into and the body it names live for the call; `out` points
        // at a local the entry writes once.
        unsafe { qym_build_sweep(cx.record(), &raw const ask, out) }
    })
}

/// What a loft makes, as the entry is asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LoftMakes {
    /// A solid tool.
    Solid,
    /// An open sheet.
    Surface,
}

impl LoftMakes {
    /// What `result` makes.
    pub(crate) fn of(result: LoftResult) -> LoftMakes {
        match result {
            LoftResult::Solid { .. } => LoftMakes::Solid,
            LoftResult::Surface => LoftMakes::Surface,
        }
    }
}

/// A loft through `sections`, along `path` where one is given: walls `Lofted` after the edges of the first section.
pub(crate) fn loft(
    cx: &Context,
    sections: &[PlacedWire],
    walls: LoftWalls,
    makes: LoftMakes,
    path: Option<SweepLine<'_>>,
) -> Result<Shape, Refused> {
    let path = path.map(PathStore::of);
    let path_record = path.as_ref().map(PathStore::record);
    let stores: Vec<WireStore<'_>> = sections.iter().map(|s| WireStore::of(&s.wire)).collect();
    let records: Vec<QymPlacedWire> = sections
        .iter()
        .zip(&stores)
        .map(|(section, store)| QymPlacedWire { plane: frame_record(section.plane), wire: store.record() })
        .collect();
    let ask = QymLoftAsk {
        sections: QymSlice::of(&records),
        walls: Code::of(match walls {
            LoftWalls::Smooth => QymLoftWalls::Smooth,
            LoftWalls::Ruled => QymLoftWalls::Ruled,
        }),
        result: Code::of(match makes {
            LoftMakes::Solid => QymLoftResult::Solid,
            LoftMakes::Surface => QymLoftResult::Surface,
        }),
        path: path_record.as_ref().map_or(core::ptr::null(), core::ptr::from_ref),
    };
    shape_out("loft/build", |out| {
        // SAFETY: the request, the records, the path and the stores they point into live for the call; `out` points at
        // a local.
        unsafe { qym_build_loft(cx.record(), &raw const ask, out) }
    })
}

/// A primitive placed in the world.
pub(crate) fn primitive(cx: &Context, shape: PrimitiveShape, placement: Placement) -> Result<Shape, Refused> {
    let shape = match shape {
        PrimitiveShape::Block { size } => {
            QymPrimitiveShape::Block(QymBlockSize { x: size.x.mm, y: size.y.mm, z: size.z.mm })
        }
        PrimitiveShape::Cylinder { radius, height } => {
            QymPrimitiveShape::Cylinder(QymCylinderSize { radius: radius.mm, height: height.mm })
        }
        PrimitiveShape::Sphere { radius } => QymPrimitiveShape::Sphere { radius: radius.mm },
        PrimitiveShape::Cone { bottom, top, height } => {
            QymPrimitiveShape::Cone(QymConeSize { bottom: bottom.mm, top: top.mm, height: height.mm })
        }
        PrimitiveShape::Torus { ring, tube } => QymPrimitiveShape::Torus(QymTorusSize { ring: ring.mm, tube: tube.mm }),
    };
    let ask = QymPrimitiveAsk { shape, placement: placement_record(placement) };
    shape_out("primitive/build", |out| {
        // SAFETY: the request lives for the call; `out` points at a local the entry writes once.
        unsafe { qym_build_primitive(cx.record(), &raw const ask, out) }
    })
}

/// The drill of every site fused into one tool: bores `Hole` `index = site`, the other faces `HoleTool`.
pub(crate) fn hole_tool(cx: &Context, holes: HoleTool<'_>) -> Result<Shape, Refused> {
    let tool = holes.tool;
    let depth = match tool.depth {
        HoleDepth::Blind { depth } => QymHoleDepth::Blind { depth: depth.mm },
        HoleDepth::ThroughAll => QymHoleDepth::ThroughAll,
    };
    let recess = match tool.recess {
        Recess::Plain => QymRecess::Plain,
        Recess::Counterbore { diameter, depth } => {
            QymRecess::Counterbore(QymRecessSize { diameter: diameter.mm, depth: depth.mm })
        }
        Recess::Countersink { diameter, depth } => {
            QymRecess::Countersink(QymRecessSize { diameter: diameter.mm, depth: depth.mm })
        }
    };
    let sites: Vec<_> = holes.sites.iter().map(|f| frame_record(*f)).collect();
    let ask = QymHoleAsk {
        against: holes.against.ptr(),
        tool: QymHoleTool { diameter: tool.diameter.mm, depth, recess },
        sites: QymSlice::of(&sites),
    };
    shape_out("hole/tool", |out| {
        // SAFETY: the request, the list of sites and the body it names live for the call; `out` points at a local.
        unsafe { qym_build_hole_tool(cx.record(), &raw const ask, out) }
    })
}
