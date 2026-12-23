//! The facts of a document nothing was derived for: every question answers that there is nothing yet. The one job owned
//! here: that answer to each question of [`DerivedFacts`].

use qymcad_doc::{
    AnyId, BodyRef, ComponentRec, ConnectorRec, DocView, Id, JointRec, NameId, NameTable, Node, PlaceHint, Refusal,
    RelationSlot, SideChoice, SketchRec, TopoRef,
};
use qymcad_kernel_port::Fineness;
use qymcad_math::{Box3, Frame3, Placement, Point2, Point3, Relative, Unit3};

use super::{
    AnchorAsk, BlendChainAsk, BodyFacts, ChainFacts, ClashFacts, DatumAt, DeriveAsk, DerivedAnswer, DerivedFacts,
    EdgeAt, EdgeFacts, EdgeVertices, FaceFacts, FacePlace, Keeps, KindFacts, KindsAsk, ProjectedEdge, PullAsk,
    PullFacts, RuleState, ShapeDrawn, ShownBody,
};
use crate::ProjSource;

/// The table of names of a document nothing was built for.
static NO_NAMES: NameTable = NameTable::EMPTY;

/// Derived facts of a document nothing was derived for yet: every question answers `None`, a copy stands where its
/// original stands, and the table of names is empty.
#[derive(Clone, Copy, Debug, Default)]
pub struct NothingDerived;

impl DerivedFacts for NothingDerived {
    fn solved_placement(&self, _component: Id<ComponentRec>) -> Option<Placement> {
        None
    }

    fn solved_world(&self, _view: &DocView<'_>, _component: Id<ComponentRec>) -> Option<Placement> {
        None
    }

    fn slot_reading(&self, _slot: RelationSlot) -> Option<f64> {
        None
    }

    fn part_body(&self, _part: Id<ComponentRec>) -> Option<BodyRef> {
        None
    }

    fn body_outline(&self, _body: BodyRef, _plane: Frame3) -> Vec<Point2> {
        Vec::new()
    }

    fn body_recipe(&self, _body: BodyRef) -> Option<qymcad_math::Bits128> {
        None
    }

    fn part_body_after(&self, _part: Id<ComponentRec>, _node: Id<Node>) -> Option<BodyRef> {
        None
    }

    fn passed_on(&self, _view: DocView<'_>, _node: Id<Node>) -> Option<BodyRef> {
        None
    }

    fn stands_in(&self, _node: Id<Node>, asked: BodyRef) -> BodyRef {
        asked
    }

    fn shown_bodies(&self) -> Vec<ShownBody> {
        Vec::new()
    }

    fn standing_body(&self, _body: BodyRef) -> Option<BodyRef> {
        None
    }

    fn part_box(&self, _component: Id<ComponentRec>) -> Option<Box3> {
        None
    }

    fn free_place_beside(&self, _component: Id<ComponentRec>, _clear_of: &[Box3]) -> Placement {
        Placement::IDENTITY
    }

    fn connector_frame(&self, _connector: Id<ConnectorRec>) -> Option<Frame3> {
        None
    }

    fn anchor_frame(&self, _ask: AnchorAsk<'_>) -> Option<Frame3> {
        None
    }

    fn edge_at(&self, _body: BodyRef, _edge: &TopoRef, _share: Relative) -> Option<EdgeAt> {
        None
    }

    fn edge_out(&self, _body: BodyRef, _edge: &TopoRef, _share: Relative) -> Option<Unit3> {
        None
    }

    fn edge_vertices(&self, _body: BodyRef, _edge: &TopoRef) -> Option<EdgeVertices> {
        None
    }

    fn face_place(&self, _body: BodyRef, _face: &TopoRef) -> Option<FacePlace> {
        None
    }

    fn edges_in_sketch(&self, _sketch: Id<SketchRec>, _source: &ProjSource) -> Option<Vec<ProjectedEdge>> {
        None
    }

    fn projection_refusal(&self, _sketch: Id<SketchRec>, _source: &ProjSource) -> Option<Refusal> {
        None
    }

    fn projected_curves(&self, _sketch: Id<SketchRec>) -> Option<Vec<ProjectedEdge>> {
        None
    }

    fn sketch_plane(&self, _sketch: Id<SketchRec>) -> Option<Frame3> {
        None
    }

    fn body_facts(&self, _body: BodyRef) -> Option<BodyFacts> {
        None
    }

    fn face_facts(&self, _body: BodyRef, _face: &TopoRef) -> Option<FaceFacts> {
        None
    }

    fn edge_facts(&self, _body: BodyRef, _edge: &TopoRef) -> Option<EdgeFacts> {
        None
    }

    fn vertex_at(&self, _body: BodyRef, _vertex: &TopoRef) -> Option<Point3> {
        None
    }

    fn edges_on_face(&self, _body: BodyRef, _face: NameId) -> Vec<NameId> {
        Vec::new()
    }

    fn drawn_shape(&self, _side: &qymcad_doc::SideFile, _fineness: Fineness) -> ShapeDrawn {
        ShapeDrawn::Unfinished
    }

    fn body_drawn(&self, _body: BodyRef) -> ShapeDrawn {
        ShapeDrawn::Unfinished
    }

    fn derived(&self, _ask: &DeriveAsk<'_>) -> DerivedAnswer {
        DerivedAnswer::Unfinished
    }

    fn derived_known(&self, _key: u128, _keeps: Keeps) -> Option<DerivedAnswer> {
        None
    }

    fn seen_place(&self, _body: BodyRef, _name: NameId) -> Option<PlaceHint> {
        None
    }

    fn names_now(&self, _body: BodyRef, _reference: &TopoRef) -> Option<Vec<NameId>> {
        None
    }

    fn blend_chain(&self, _ask: BlendChainAsk<'_>) -> ChainFacts {
        ChainFacts::NotDerived
    }

    fn clashes(&self, _assembly: Id<ComponentRec>) -> ClashFacts {
        ClashFacts::NotDerived
    }

    fn pull(&self, _ask: PullAsk) -> PullFacts {
        PullFacts::NotDerived
    }

    fn surface_kinds(&self, _ask: KindsAsk) -> KindFacts {
        KindFacts::NotDerived
    }

    fn freedom(&self, _component: Id<ComponentRec>) -> Option<u32> {
        None
    }

    fn rule_state(&self, _rule: AnyId) -> RuleState {
        RuleState::NotDerived
    }

    fn datum_at(&self, _datum: AnyId) -> Option<DatumAt> {
        None
    }

    fn names(&self) -> &NameTable {
        &NO_NAMES
    }

    fn joint_side(&self, _joint: Id<JointRec>) -> Option<SideChoice> {
        None
    }
}
