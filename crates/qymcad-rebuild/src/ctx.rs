//! What a translation reads: the revision, its evaluated values, the bodies of the timeline as the document states
//! them, and the derived data built so far (bodies, datum places, sketch planes, names, the solids of imported files).
//! The one job owned here is "read an input of a node, or say why it cannot be read": every typed number, body,
//! datum and reference a translator reads comes through these doors, so a missing input is one named refusal.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use qymcad_doc::{
    AnyId, AxisRec, DocView, Evaluation, FeatureField, FeatureValue, Id, NameTable, Node, PlaneRec, PointRec, RefFault,
    Refusal, RefusalCode, RefusalPlace, SketchRec, SourceRec, TopoRef, ValueKey,
};
use qymcad_kernel_port::{BodyKey as KernelKey, ShapeBytes};
use qymcad_math::{Angle, AxisLine, Frame3, Length, Point3, Relative};
use qymcad_ops::PlacedPlane;
use qymcad_phrase::{Phrase, key};
use qymcad_value::{CountRange, count_of};

use crate::chain::Chain;
use crate::derived::{Witness, Witnesses};
use crate::resolve::{Live, One, Resolved, Witnessing, resolve, resolve_one};
use crate::{BodyDerived, BodyKey, DatumPlace, Found, RebuildRefusal, Sheetness, SketchDerived};

/// One solid of an embedded file, as the kernel read it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct ImportOf {
    /// The embedded file.
    pub(crate) source: Id<SourceRec>,
    /// The place of the solid in the file.
    pub(crate) solid: u32,
}

impl ImportOf {
    /// Every solid of the file `source`, as a range of the solids read: they stand by their file, then their place.
    pub(crate) fn all_of(source: Id<SourceRec>) -> core::ops::RangeInclusive<ImportOf> {
        ImportOf { source, solid: 0 }..=ImportOf { source, solid: u32::MAX }
    }
}

/// Everything a translation reads.
pub(crate) struct Ctx<'a> {
    pub(crate) view: DocView<'a>,
    pub(crate) evaluation: &'a Evaluation,
    pub(crate) chain: &'a Chain,
    pub(crate) bodies: &'a BTreeMap<BodyKey, BodyDerived>,
    pub(crate) datums: &'a BTreeMap<AnyId, DatumPlace>,
    pub(crate) sketches: &'a BTreeMap<Id<SketchRec>, SketchDerived>,
    pub(crate) names: &'a Arc<NameTable>,
    pub(crate) imports: &'a BTreeMap<ImportOf, ShapeBytes>,
    /// Where the faces references name stood when last found by name, and where the pass writes the ones it finds.
    pub(crate) witnesses: WitnessDesk<'a>,
    /// Where the keys of the values a translation reads are written, for a check of what a node reads
    /// ([`crate::values_read`]); `None` in a pass and a trial.
    pub(crate) read: Option<&'a RefCell<BTreeSet<ValueKey>>>,
    /// Where each piece the node translated reads that is gone stands now ([`crate::Standing`]): found by the pass,
    /// read back from the node's derived data outside it.
    pub(crate) standing: &'a [crate::Standing],
    /// How a mesh read lighter is made lighter: on the threads of the pass until it is stopped; outside a pass on the
    /// caller's own, to the end.
    pub(crate) lighter: qymcad_mesh::Simplifying<'a>,
}

/// The witnesses a translation reads, and where a pass writes the faces its references find by name
/// ([`crate::derived::Witnesses`]).
#[derive(Clone, Copy)]
pub(crate) struct WitnessDesk<'a> {
    /// Where the faces stood when the last run found them by name.
    pub(crate) before: &'a Witnesses,
    /// Where this pass writes the faces it finds by name; `None` for a translation that is not a pass (a trial).
    pub(crate) seen: Option<&'a RefCell<Vec<Witness>>>,
}

impl<'a> WitnessDesk<'a> {
    /// The witnesses of `body`.
    pub(crate) fn on(self, body: BodyKey) -> Witnessing<'a> {
        Witnessing { body, before: self.before, seen: self.seen }
    }
}

/// The phrase naming a reference for the person: what it is (the edges of a fillet, the face of a sketch).
pub(crate) fn what(key: qymcad_phrase::Key) -> Phrase {
    Phrase::new(key)
}

impl Ctx<'_> {
    /// The evaluated number of a field of `node`.
    pub(crate) fn number(&self, node: Id<Node>, field: FeatureField) -> Result<f64, Refusal> {
        let key = ValueKey::Feature(FeatureValue { node, field });
        self.value(&key)
    }

    /// The evaluated number of any value.
    pub(crate) fn value(&self, key: &ValueKey) -> Result<f64, Refusal> {
        if let Some(read) = self.read {
            let _new = read.borrow_mut().insert(key.clone());
        }
        self.evaluation.number(key).map_err(|fault| fault.refusal().at(key.clone()))
    }

    /// A field of `node` as a length in mm.
    pub(crate) fn length(&self, node: Id<Node>, field: FeatureField) -> Result<Length, Refusal> {
        self.number(node, field).map(Length::mm)
    }

    /// A field of `node` as an angle in degrees.
    pub(crate) fn angle(&self, node: Id<Node>, field: FeatureField) -> Result<Angle, Refusal> {
        self.number(node, field).map(Angle::degrees)
    }

    /// A field of `node` as a share: a scale, a tolerance as a part of a size, the shoulder of a conic.
    pub(crate) fn share(&self, node: Id<Node>, field: FeatureField) -> Result<Relative, Refusal> {
        self.number(node, field).map(|share| Relative { share })
    }

    /// A field of `node` as a whole count, rounded to the nearest whole number, at least zero.
    pub(crate) fn count(&self, node: Id<Node>, field: FeatureField) -> Result<u32, Refusal> {
        let number = self.number(node, field)?;
        Ok(whole(number))
    }

    /// The body `body` stands in: itself, or the body a piece gone stands in ([`crate::Standing`]).
    fn stands(&self, body: BodyKey) -> BodyKey {
        crate::derived::stands_in(self.standing, body)
    }

    /// The derived body `body` - where it stands now - or the refusal of a body that was not built.
    pub(crate) fn body(&self, body: BodyKey) -> Result<&BodyDerived, Refusal> {
        self.bodies
            .get(&self.stands(body))
            .ok_or_else(|| RebuildRefusal::InputNotBuilt { maker: body.node }.of_node(body.node))
    }

    /// THE BODIES OF THE OTHER PART `node` REPEATS - a mirror of a part, a clone, a pattern of components - each
    /// checked built ([`Ctx::body`]), as the record asks them: the one reading of them. None for a part with no body;
    /// refused when one of them was not built, never a copy of some of them.
    pub(crate) fn other_bodies(&self, node: Id<Node>) -> Result<Vec<BodyKey>, Refusal> {
        let all = self.chain.link_of(node).map(|l| l.other.clone()).unwrap_or_default();
        all.into_iter().map(|body| self.body(body).map(|_| body)).collect()
    }

    /// Whether `body` - where it stands now - is a bare mesh, which no kernel holds. A body not built is none: the
    /// translation reading it says so in its own words.
    pub(crate) fn is_mesh(&self, body: BodyKey) -> bool {
        self.body(body).is_ok_and(|held| held.sheet == Sheetness::Mesh)
    }

    /// The kernel key of a body the node reads - where it stands now - which must be built and must have an exact
    /// shape: a mesh is refused here, for every operation of the kernel alike.
    pub(crate) fn held(&self, body: BodyKey) -> Result<KernelKey, Refusal> {
        if self.body(body)?.sheet == Sheetness::Mesh {
            return Err(RebuildRefusal::MeshBody { maker: body.node }.of_node(body.node));
        }
        let key = self.stands(body);
        key.kernel().map_err(|r| r.of_node(key.node))
    }

    /// The live geometry of a body, to resolve references on.
    pub(crate) fn live(&self, body: BodyKey) -> Result<Live<'_>, Refusal> {
        let derived = self.body(body)?;
        let witnessing = Some(self.witnesses.on(body));
        Ok(Live {
            built: &derived.built,
            lines: &derived.lines,
            axes: derived.kinds.axes(),
            names: self.names,
            witnessing,
            pools: None,
        })
    }

    /// Resolves `reference` on `body`.
    pub(crate) fn resolve(&self, reference: &TopoRef, body: BodyKey, what: Phrase) -> Result<Resolved, Refusal> {
        let live = self.live(body)?;
        resolve(reference, &live, what).map_err(|fault| ref_refusal(fault, body.node))
    }

    /// Resolves a reference to exactly one element of `body`.
    pub(crate) fn resolve_one(&self, reference: &TopoRef, body: BodyKey, what: Phrase) -> Result<One, Refusal> {
        let live = self.live(body)?;
        resolve_one(reference, &live, what).map_err(|fault| ref_refusal(fault, body.node))
    }

    /// The plane of a flat face of `body`: its centre and its outward normal.
    pub(crate) fn face_plane(&self, body: BodyKey, face: qymcad_doc::NameId) -> Result<qymcad_math::Plane, Refusal> {
        self.body(body)?.face_plane(face).ok_or_else(|| RebuildRefusal::FaceNotFlat.of_node(body.node))
    }

    /// The point of a live vertex of `body`.
    pub(crate) fn vertex_point(&self, body: BodyKey, vertex: qymcad_doc::NameId) -> Result<Point3, Refusal> {
        let live = self.live(body)?;
        live.vertex_point(vertex)
            .ok_or_else(|| ref_refusal(RefFault::Lost { what: what(key!("rebuild-vertex")), was: None }, body.node))
    }

    /// Where a live edge of `body` starts, as the body walks it: the end the share of a point along it is counted
    /// from.
    pub(crate) fn edge_start(&self, body: BodyKey, edge: qymcad_doc::NameId) -> Result<Point3, Refusal> {
        self.edge_point(body, edge, EdgePoint::Start)
    }

    /// The point of a live edge of `body` a quarter of its length on from its start, as the body walks it: the way the
    /// share of a point along a closed edge is counted.
    pub(crate) fn edge_toward(&self, body: BodyKey, edge: qymcad_doc::NameId) -> Result<Point3, Refusal> {
        self.edge_point(body, edge, EdgePoint::Toward)
    }

    /// The point `which` of a live edge of `body`; the edge refused as a lost edge of a fillet where it has none.
    fn edge_point(&self, body: BodyKey, edge: qymcad_doc::NameId, which: EdgePoint) -> Result<Point3, Refusal> {
        let live = self.live(body)?;
        let point = match which {
            EdgePoint::Start => live.edge_start(edge),
            EdgePoint::Toward => live.edge_toward(edge),
        };
        point.ok_or_else(|| {
            ref_refusal(RefFault::Lost { what: what(key!("rebuild-what-fillet-edges")), was: None }, body.node)
        })
    }

    /// Where a datum plane stands.
    pub(crate) fn plane(&self, plane: Id<PlaneRec>) -> Result<PlacedPlane, Refusal> {
        match self.datums.get(&AnyId::Plane(plane)) {
            Some(DatumPlace::Plane(placed)) => Ok(*placed),
            Some(DatumPlace::Axis(_) | DatumPlace::Point(_)) | None => Err(self.unplaced(AnyId::Plane(plane))),
        }
    }

    /// Where a datum axis stands.
    pub(crate) fn axis(&self, axis: Id<AxisRec>) -> Result<AxisLine, Refusal> {
        match self.datums.get(&AnyId::Axis(axis)) {
            Some(DatumPlace::Axis(line)) => Ok(*line),
            Some(DatumPlace::Plane(_) | DatumPlace::Point(_)) | None => Err(self.unplaced(AnyId::Axis(axis))),
        }
    }

    /// Where a datum point stands.
    pub(crate) fn point(&self, point: Id<PointRec>) -> Result<Point3, Refusal> {
        match self.datums.get(&AnyId::Point(point)) {
            Some(DatumPlace::Point(at)) => Ok(*at),
            Some(DatumPlace::Plane(_) | DatumPlace::Axis(_)) | None => Err(self.unplaced(AnyId::Point(point))),
        }
    }

    /// Why a datum is not placed: gone from the document when it was deleted, not placed when it stands and its own
    /// node did not place it. Reported behaviour: a sketch on a plane deleted alone said the plane was not placed.
    fn unplaced(&self, datum: AnyId) -> Refusal {
        if self.view.holds(datum) { not_placed(datum) } else { gone(datum) }
    }

    /// The plane of a sketch, placed by its own node.
    pub(crate) fn sketch_frame(&self, sketch: Id<SketchRec>) -> Result<Frame3, Refusal> {
        self.sketches
            .get(&sketch)
            .map(|s| s.frame)
            .ok_or_else(|| RebuildRefusal::SketchNotPlaced { sketch }.at(RefusalPlace::Record(AnyId::Sketch(sketch))))
    }

    /// The sketch record as the nodes reading it are built from: the copy its constraints place
    /// ([`SketchDerived::settled`]) where the pass solved one, else the record; the refusal of a sketch gone.
    pub(crate) fn sketch(&self, sketch: Id<SketchRec>) -> Result<&SketchRec, Refusal> {
        let held = self.view.sketch(sketch).ok_or_else(|| gone(AnyId::Sketch(sketch)))?;
        Ok(self.sketches.get(&sketch).map_or(held, |d| d.settled.built_from(held)))
    }

    /// The body a tool of `node` meets: the body of its part above it, or the piece it names.
    pub(crate) fn target(&self, node: Id<Node>) -> Result<BodyKey, Refusal> {
        self.chain.link_of(node).and_then(|l| l.target).ok_or_else(|| RebuildRefusal::NoPartBody.of_node(node))
    }
}

/// A whole count from an evaluated number: the nearest whole number by [`count_of`], zero for a number that names no
/// count (negative, past `u32::MAX`, not finite). The evaluation judged the number against its field's range already;
/// the translators of a node and of a pattern of components read their counts here alike.
pub(crate) fn whole(number: f64) -> u32 {
    count_of(number, CountRange { min: 0, max: u32::MAX }).unwrap_or(0)
}

/// The refusal of a reference that did not resolve, placed at the node that made the body it was looked for on.
pub(crate) fn ref_refusal(fault: RefFault, at: Id<Node>) -> Refusal {
    RebuildRefusal::Reference(fault).of_node(at)
}

/// The refusal of a datum not placed.
pub(crate) fn not_placed(datum: AnyId) -> Refusal {
    RebuildRefusal::DatumNotPlaced { datum }.at(RefusalPlace::Record(datum))
}

/// The refusal of a record gone.
pub(crate) fn gone(input: AnyId) -> Refusal {
    RebuildRefusal::InputGone { input }.at(RefusalPlace::Record(input))
}

/// The names carried onto others by a resolution.
pub(crate) fn carried(resolved: &Resolved) -> Vec<Found> {
    resolved.found.clone()
}

/// The refusal of the kernel, placed at the node it was asked for.
pub(crate) fn kernel_refusal(refusal: qymcad_kernel_port::KernelRefusal, node: Id<Node>) -> Refusal {
    Refusal { cause: RefusalCode::Kernel(refusal), at: RefusalPlace::Record(AnyId::Node(node)) }
}

/// Which point of a live edge is read: where the body walks it from, or a quarter of its length on.
#[derive(Clone, Copy)]
enum EdgePoint {
    Start,
    Toward,
}
