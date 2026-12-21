//! THE VISIBILITY RULE: whether an item of the document is shown in the view, and if not, why. One rule for bodies,
//! copies of patterns, sketches and datums; the scene is made from it and the pick reads the scene, so what is picked
//! is what is drawn.
//!
//! Reported behaviour: the render kept the body of a refused last feature on screen while the pick skipped it as
//! consumed, so a body that was seen could not be clicked; a component pattern's copies stood at the origin of the
//! assembly. Both came from a second derivation of one fact; here there is one.

use qymcad_doc::Nest;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use qymcad_doc::{
    AnyId, BodyRef, ComponentRec, DocView, FeatureKind, Id, ItemRef, Node, SketchRec, Visibility, world_by,
};
use qymcad_math::Placement;
use qymcad_phrase::{Phrase, Said, Tone, key};
use qymcad_rebuild::{BodyKey, NodeOutcome};

use crate::{Editing, HandShown, LookAsk, Neighbours, Outlines, SceneInput, UsedSketches};

/// Whether an item is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Shown {
    /// Shown, as the context's own or as a neighbour.
    Yes(Standing),
    /// Not shown, and why.
    No(HiddenBecause),
}

impl Shown {
    /// How the item stands when it is shown; `None` when it is not.
    #[must_use]
    pub fn standing(self) -> Option<Standing> {
        match self {
            Shown::Yes(standing) => Some(standing),
            Shown::No(_) => None,
        }
    }
}

/// How a shown item stands in the context.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Standing {
    /// It belongs to the context: drawn solid.
    Own,
    /// It stands beside the context (a part of the assembly around it, a datum of an assembly above it), shown
    /// because the neighbours are: drawn as a ghost.
    Neighbour,
}

/// Why an item is not shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HiddenBecause {
    /// The item is not in the document, or the derived data has no such body.
    Gone,
    /// The node that makes or places it has not built it: refused before it ever built, unbuilt, or not reached yet.
    NotBuilt,
    /// The body has no triangle.
    Empty,
    /// A later node consumed the body: a step of history, not a body of the part.
    Consumed {
        /// The node that consumed it.
        by: Id<Node>,
    },
    /// The node that makes it is switched off.
    Suppressed {
        /// That node.
        node: Id<Node>,
    },
    /// The node that makes it stands below the rollback bar.
    PastBar {
        /// That node.
        node: Id<Node>,
    },
    /// A feature is reopened: its result and what is built on it give way to the body it started from.
    EditedAway {
        /// The feature reopened.
        feature: Id<Node>,
    },
    /// A component it stands in is hidden in the tree.
    ComponentHidden {
        /// The hidden component nearest the item.
        component: Id<ComponentRec>,
    },
    /// It belongs to a component outside the context, and the neighbours are not shown.
    OutsideContext {
        /// The component worked in.
        context: Id<ComponentRec>,
    },
    /// A sketch is open, and "Show bodies" puts aside the bodies of the part it is drawn in.
    WhileSketching {
        /// The sketch open.
        sketch: Id<SketchRec>,
    },
    /// The person hid the item itself.
    HandHidden,
    /// An operation is made of the sketch, and the setting hides such a sketch while the person has not ticked it.
    UsedByOperation,
    /// Sketches are switched off in the 3D view, and this one is not in hand.
    OutlinesOff,
    /// The section cuts all of it away.
    CutAway,
    /// The item has no place in space (a parameter, a joint, a mate, a relation).
    NoPlace,
    /// The CAD stands aside for an add-on worked in, which shows what it lays itself.
    AsideForAddOn,
}

impl Said for HiddenBecause {
    fn phrase(&self) -> Phrase {
        Phrase::new(match self {
            HiddenBecause::Gone => key!("scene-hidden-gone"),
            HiddenBecause::NotBuilt => key!("scene-hidden-not-built"),
            HiddenBecause::Empty => key!("scene-hidden-empty"),
            HiddenBecause::Consumed { .. } => key!("scene-hidden-consumed"),
            HiddenBecause::Suppressed { .. } => key!("scene-hidden-suppressed"),
            HiddenBecause::PastBar { .. } => key!("scene-hidden-past-bar"),
            HiddenBecause::EditedAway { .. } => key!("scene-hidden-edited-away"),
            HiddenBecause::ComponentHidden { .. } => key!("scene-hidden-component-hidden"),
            HiddenBecause::OutsideContext { .. } => key!("scene-hidden-outside-context"),
            HiddenBecause::WhileSketching { .. } => key!("scene-hidden-while-sketching"),
            HiddenBecause::HandHidden => key!("scene-hidden-by-hand"),
            HiddenBecause::UsedByOperation => key!("scene-hidden-used-by-operation"),
            HiddenBecause::OutlinesOff => key!("scene-hidden-outlines-off"),
            HiddenBecause::CutAway => key!("scene-hidden-cut-away"),
            HiddenBecause::NoPlace => key!("scene-hidden-no-place"),
            HiddenBecause::AsideForAddOn => key!("scene-hidden-aside-for-add-on"),
        })
    }

    fn tone(&self) -> Tone {
        match self {
            HiddenBecause::Gone
            | HiddenBecause::NotBuilt
            | HiddenBecause::Empty
            | HiddenBecause::Consumed { .. }
            | HiddenBecause::Suppressed { .. }
            | HiddenBecause::PastBar { .. }
            | HiddenBecause::EditedAway { .. }
            | HiddenBecause::ComponentHidden { .. }
            | HiddenBecause::OutsideContext { .. }
            | HiddenBecause::WhileSketching { .. }
            | HiddenBecause::HandHidden
            | HiddenBecause::UsedByOperation
            | HiddenBecause::OutlinesOff
            | HiddenBecause::CutAway
            | HiddenBecause::NoPlace
            | HiddenBecause::AsideForAddOn => Tone::Info,
        }
    }
}

/// THE VISIBILITY RULE for one item. A body is shown when it is built, has triangles, is not consumed (the source of a
/// reopened feature excepted; a suppressed node's body is the source it passes on, and is shown), is not given way to a
/// reopened feature, is not hidden by hand, every component above it up to the context is shown, it belongs to the
/// context (or to the assembly around it with the neighbours shown, as a ghost), and the section leaves some of it. The
/// body a refused node passes through is shown and picked like any other. A component, a node and the
/// copies of a pattern answer by their bodies; a sketch by its plane, its component and the outline switch; a datum by
/// its place and its component.
#[must_use]
pub fn shown(input: &SceneInput<'_>, item: ItemRef) -> Shown {
    let rules = Rules::of(input);
    match rules.item(item) {
        Shown::Yes(standing) => match (input.section, rules.drawn_mesh(item)) {
            (Some(section), Some(drawn)) if drawn.cut_away(section) => Shown::No(HiddenBecause::CutAway),
            (Some(_) | None, Some(_) | None) => Shown::Yes(standing),
        },
        no @ Shown::No(_) => no,
    }
}

/// The mesh an item draws and where.
pub(crate) struct DrawnMesh<'a> {
    /// The body whose mesh it is.
    pub(crate) body: BodyKey,
    /// The derived body.
    pub(crate) derived: &'a qymcad_rebuild::BodyDerived,
    /// Its world placement.
    pub(crate) world: Placement,
}

impl DrawnMesh<'_> {
    /// Whether the section leaves no triangle of it: every vertex on the side cut away. A triangle is cut away whole
    /// exactly when its three corners are, so this is the block's own rule.
    fn cut_away(&self, section: crate::SectionPlane) -> bool {
        self.derived.built.mesh().vertices().iter().all(|p| section.cuts_away(self.world.point(*p)))
    }
}

/// The facts of a document the rule reads, gathered once for a whole scene.
pub(crate) struct Rules<'a> {
    pub(crate) input: &'a SceneInput<'a>,
    pub(crate) view: DocView<'a>,
    /// The component worked in.
    pub(crate) context: Id<ComponentRec>,
    /// The node every record stands for ([`qymcad_doc::RecordNodes`]).
    holders: qymcad_doc::RecordNodes<'a>,
    /// The copies of patterns of components.
    copies: BTreeSet<Id<ComponentRec>>,
    /// The operations made of each sketch, when the rule hides such a sketch: the nodes reading anything inside it
    /// (its contours as profiles, paths or sections), its own node left out.
    made_of: BTreeMap<Id<SketchRec>, BTreeSet<Id<Node>>>,
    /// The bodies a reopened feature hides.
    edit_hidden: BTreeSet<BodyKey>,
    /// The bodies a reopened feature consumed: shown in its place.
    edit_sources: BTreeSet<BodyKey>,
}

impl<'a> Rules<'a> {
    /// The facts of `input`.
    pub(crate) fn of(input: &'a SceneInput<'a>) -> Rules<'a> {
        let view = input.doc.view();
        let context = qymcad_ops::component_worked_in(view, input.context);
        let holders = qymcad_doc::RecordNodes::of(view);
        let copies = view.comp_patterns().iter().flat_map(|pattern| pattern.copies.iter().copied()).collect();
        let made_of = made_of_when(view, &holders, input.show.used_sketches);
        let mut rules = Rules {
            input,
            view,
            context,
            holders,
            made_of,
            copies,
            edit_hidden: BTreeSet::new(),
            edit_sources: BTreeSet::new(),
        };
        if let Editing::Feature(feature) = input.editing {
            rules.gather_edit(feature);
        }
        rules
    }

    /// The bodies a reopened feature hides (its own and, transitively, every body built on them) and the bodies it
    /// consumed. A feature that consumed nothing (a base feature) hides nothing: its body is what is edited.
    fn gather_edit(&mut self, feature: Id<Node>) {
        let derived = self.input.derived;
        let sources: BTreeSet<BodyKey> =
            derived.bodies().iter().filter(|(_, b)| b.consumed_by == Some(feature)).map(|(key, _)| *key).collect();
        if sources.is_empty() {
            return;
        }
        let mut hidden: BTreeSet<BodyKey> =
            derived.node(feature).map(|n| n.outputs.iter().copied().collect()).unwrap_or_default();
        let mut walk: Vec<BodyKey> = hidden.iter().copied().collect();
        while let Some(body) = walk.pop() {
            // a user the document no longer holds hides nothing: its outputs are gone already
            let consumer = derived.body(body).and_then(|b| b.consumed_by).filter(|c| self.view.node(*c).is_some());
            for output in consumer.and_then(|c| derived.node(c)).map(|n| n.outputs.as_slice()).unwrap_or_default() {
                if hidden.insert(*output) {
                    walk.push(*output);
                }
            }
        }
        self.edit_hidden = hidden;
        self.edit_sources = sources;
    }

    /// THE BODIES DRAWN IN PLACE OF THE OUTPUTS OF THE FEATURE REOPENED: each output the feature hides while it is
    /// edited, and the body it was made of, drawn instead (the body a move of the gizmo started from); a feature that
    /// consumed several bodies stands each output on the first of them. Empty with no feature reopened, or one that
    /// consumed nothing.
    pub(crate) fn drawn_for(&self) -> Vec<crate::scene::DrawnFor> {
        let Editing::Feature(feature) = self.input.editing else { return Vec::new() };
        let Some(source) = self.edit_sources.iter().next() else { return Vec::new() };
        let outputs = self.input.derived.node(feature).map(|n| n.outputs.clone()).unwrap_or_default();
        outputs
            .into_iter()
            .map(|output| crate::scene::DrawnFor {
                hidden: ItemRef::Body(BodyRef::from(output)),
                shown: ItemRef::Body(BodyRef::from(*source)),
            })
            .collect()
    }

    /// The operations made of `sketch`, as the rule gathered them.
    fn made_of(&self, sketch: Id<SketchRec>) -> &BTreeSet<Id<Node>> {
        static NONE: BTreeSet<Id<Node>> = BTreeSet::new();
        self.made_of.get(&sketch).unwrap_or(&NONE)
    }

    /// The node holding a sketch or a datum.
    pub(crate) fn holder(&self, held: AnyId) -> Option<Id<Node>> {
        self.holders.node_of(held)
    }

    /// The rule for any item, the section aside.
    pub(crate) fn item(&self, item: ItemRef) -> Shown {
        if self.aside(item) {
            return Shown::No(HiddenBecause::AsideForAddOn);
        }
        match item {
            ItemRef::Body(body) => self.body(body.into()),
            ItemRef::Record(id) => self.record(id),
            // laid by the workbench worked in: shown while it lays it
            ItemRef::Laid(laid)
                if self.input.laid.iter().any(|body| body.item == laid)
                    || self.input.plate.is_some_and(|plate| plate.item == laid) =>
            {
                Shown::Yes(Standing::Own)
            }
            ItemRef::Laid(_) => Shown::No(HiddenBecause::Gone),
        }
    }

    /// WHETHER THE CAD STANDS ASIDE FOR `item`: an add-on worked in shows what it lays itself, so every body and
    /// record of the document stands aside - but the sketch open and what the tool in hand asks for, which the person
    /// works on, and the sketches the add-on asks beside its copies ([`LookAsk::Beside`]).
    fn aside(&self, item: ItemRef) -> bool {
        if self.input.show.cad == crate::CadBodies::Shown
            || self.asked_in_hand(item)
            || self.asked_beside(item)
            || matches!(item, ItemRef::Laid(_))
        {
            return false;
        }
        let Editing::Sketch(open) = self.input.editing else { return true };
        let sketch = match item {
            ItemRef::Record(AnyId::Sketch(sketch)) => Some(sketch),
            ItemRef::Record(id) => self.view.sketch_of(id),
            ItemRef::Body(_) | ItemRef::Laid(_) => None,
        };
        sketch != Some(open)
    }

    /// The rule for a record.
    fn record(&self, id: AnyId) -> Shown {
        match id {
            AnyId::Component(component) if self.copies.contains(&component) => self.copy(component),
            AnyId::Component(component) => self.component(component),
            AnyId::Node(node) => self.node(node),
            AnyId::Sketch(sketch) => self.sketch(sketch),
            AnyId::Plane(_) | AnyId::Point(_) | AnyId::Axis(_) => self.datum(id),
            // a free contour stands on the XY plane of the world, beside every component, and is always drawn
            AnyId::FreeContour(_) if self.view.holds(id) => Shown::Yes(Standing::Own),
            AnyId::FreeContour(_) => Shown::No(HiddenBecause::Gone),
            AnyId::SketchPoint(_)
            | AnyId::Entity(_)
            | AnyId::Constraint(_)
            | AnyId::Figure(_)
            | AnyId::Pattern(_)
            | AnyId::Text(_)
            | AnyId::Note(_)
            | AnyId::Projection(_)
            | AnyId::Offset(_)
            | AnyId::Contour(_) => match self.view.sketch_of(id) {
                Some(sketch) => self.sketch(sketch),
                None => Shown::No(HiddenBecause::Gone),
            },
            AnyId::Connector(_)
            | AnyId::Param(_)
            | AnyId::Joint(_)
            | AnyId::Mate(_)
            | AnyId::Relation(_)
            | AnyId::CompPattern(_)
            | AnyId::ExternalRef(_)
            | AnyId::Source(_) => {
                if self.view.holds(id) {
                    Shown::No(HiddenBecause::NoPlace)
                } else {
                    Shown::No(HiddenBecause::Gone)
                }
            }
        }
    }

    /// Whether the person hid `item` by its tick.
    fn hand_hidden(&self, item: ItemRef) -> bool {
        hand_tick(self.input.hand, item) == Some(Visibility::Hidden)
    }

    /// Whether the node is switched off or past the bar.
    fn node_off(&self, node: Id<Node>) -> Option<HiddenBecause> {
        match self.input.derived.node(node).map(|n| &n.outcome) {
            Some(NodeOutcome::Suppressed) => Some(HiddenBecause::Suppressed { node }),
            Some(NodeOutcome::PastBar) => Some(HiddenBecause::PastBar { node }),
            Some(NodeOutcome::Built | NodeOutcome::Failed { .. } | NodeOutcome::Unbuilt { .. }) | None => None,
        }
    }

    /// The rule for a body of the derived data.
    pub(crate) fn body(&self, key: BodyKey) -> Shown {
        if self.view.node(key.node).is_none() {
            return Shown::No(HiddenBecause::Gone);
        }
        // a suppressed node passes its source on as a body of its own: that body is shown, as the body of the node
        // above would be. Reported behaviour: a rounding suppressed last, the part drew nothing - its copy hidden as
        // suppressed and the block hidden as used up by it
        let body = self.input.derived.body(key);
        match self.node_off(key.node) {
            Some(HiddenBecause::Suppressed { .. }) if body.is_some() => {}
            Some(off) => return Shown::No(off),
            None => {}
        }
        let Some(body) = body else { return Shown::No(HiddenBecause::NotBuilt) };
        if body.built.mesh().is_empty() {
            return Shown::No(HiddenBecause::Empty);
        }
        // the tick of a body is kept by the document ([`qymcad_doc::BodyMarks`]), as export reads it. Reported
        // behaviour: a body unticked in the tree stayed drawn, though it was left out of an export.
        if self.hand_hidden(ItemRef::Body(key.into()))
            || self.view.body_marks().visibility(key.into()) == Visibility::Hidden
        {
            return Shown::No(HiddenBecause::HandHidden);
        }
        if let Editing::Feature(feature) = self.input.editing
            && self.edit_hidden.contains(&key)
        {
            return Shown::No(HiddenBecause::EditedAway { feature });
        }
        // used up only while the node using it stands in the document: until the rebuild after a deletion lands, the
        // derived data still names the deleted node as the user. Reported behaviour: the last rounding of a part
        // deleted, the part drawn nothing.
        if let Some(by) = body.consumed_by
            && self.view.node(by).is_some()
            && !self.edit_sources.contains(&key)
        {
            return Shown::No(HiddenBecause::Consumed { by });
        }
        if let Some(aside) = self.put_aside(body.owner) {
            return Shown::No(aside);
        }
        self.placed(body.owner)
    }

    /// The rule for a node: its own body, or the sketch or datum it holds.
    fn node(&self, node: Id<Node>) -> Shown {
        let Some(record) = self.view.node(node) else { return Shown::No(HiddenBecause::Gone) };
        match &record.kind {
            FeatureKind::Sketch(id) => self.sketch(*id),
            FeatureKind::Plane(id) => self.datum(AnyId::Plane(*id)),
            FeatureKind::Point(id) => self.datum(AnyId::Point(*id)),
            FeatureKind::Axis(id) => self.datum(AnyId::Axis(*id)),
            FeatureKind::Prism(_)
            | FeatureKind::Revolve(_)
            | FeatureKind::Sweep(_)
            | FeatureKind::Loft(_)
            | FeatureKind::Primitive(_)
            | FeatureKind::Fillet(_)
            | FeatureKind::Chamfer(_)
            | FeatureKind::Shell(_)
            | FeatureKind::Draft(_)
            | FeatureKind::Hole(_)
            | FeatureKind::Thread(_)
            | FeatureKind::Auger(_)
            | FeatureKind::PushFace(_)
            | FeatureKind::RemoveFace(_)
            | FeatureKind::Thicken(_)
            | FeatureKind::FaceCopy(_)
            | FeatureKind::OffsetSurface(_)
            | FeatureKind::SurfaceReplace(_)
            | FeatureKind::Patch(_)
            | FeatureKind::Stitch(_)
            | FeatureKind::Trim(_)
            | FeatureKind::SplitFace(_)
            | FeatureKind::SplitBody(_)
            | FeatureKind::Mirror(_)
            | FeatureKind::LinearArray(_)
            | FeatureKind::CircularArray(_)
            | FeatureKind::BodyBoolean(_)
            | FeatureKind::Move(_)
            | FeatureKind::Piece(_)
            | FeatureKind::MirrorPart(_)
            | FeatureKind::Instance(_)
            | FeatureKind::CompPattern(_)
            | FeatureKind::Import(_)
            | FeatureKind::MeshPiece(_)
            | FeatureKind::MeshSolid(_)
            | FeatureKind::MeshRecognised(_) => self.body(BodyKey::own(node)),
        }
    }

    /// The rule for a component that is no copy: the components above it and the context.
    fn component(&self, component: Id<ComponentRec>) -> Shown {
        if self.view.component(component).is_none() {
            return Shown::No(HiddenBecause::Gone);
        }
        if self.hand_hidden(ItemRef::Record(AnyId::Component(component))) {
            return Shown::No(HiddenBecause::HandHidden);
        }
        self.placed(component)
    }

    /// The rule for a copy of a pattern: the body the rebuild made for it, a body of the pattern's node owned by the
    /// copy. A copy the rebuild made no body for is not built: it is never drawn with another body in its place.
    fn copy(&self, copy: Id<ComponentRec>) -> Shown {
        let derived = self.input.derived;
        let Some(body) = derived.part_body(copy).and_then(|key| derived.body(key)) else {
            return Shown::No(HiddenBecause::NotBuilt);
        };
        if body.built.mesh().is_empty() {
            return Shown::No(HiddenBecause::Empty);
        }
        self.component(copy)
    }

    /// The rule for a sketch, the CAD aside or not: [`Rules::item`] asks it.
    fn sketch(&self, sketch: Id<SketchRec>) -> Shown {
        if self.view.sketch(sketch).is_none() {
            return Shown::No(HiddenBecause::Gone);
        }
        let Some(node) = self.holder(AnyId::Sketch(sketch)) else { return Shown::No(HiddenBecause::NotBuilt) };
        if let Some(off) = self.node_off(node) {
            return Shown::No(off);
        }
        if self.input.derived.sketch(sketch).is_none() {
            return Shown::No(HiddenBecause::NotBuilt);
        }
        let item = ItemRef::Record(AnyId::Sketch(sketch));
        let open = self.input.editing == Editing::Sketch(sketch);
        let in_hand = open || self.asked_in_hand(item);
        let ticks = Ticks { hand: self.input.hand, used: self.input.show.used_sketches };
        if let Some(because) = ticks.hidden(sketch, self.made_of(sketch))
            && !in_hand
        {
            return Shown::No(because);
        }
        if self.input.show.sketches == Outlines::OnlyInHand && !in_hand {
            return Shown::No(HiddenBecause::OutlinesOff);
        }
        // beside the copy of its part, which an add-on lays whatever component is worked in
        if open || self.asked_beside(item) {
            return Shown::Yes(Standing::Own);
        }
        let Some(owner) = self.view.node(node).map(|n| n.part) else { return Shown::No(HiddenBecause::Gone) };
        // inside the part worked in its own; A SKETCH OF A NEIGHBOUR stands beside it as the neighbour's bodies do: a
        // ghost with "In context" on, so a region of it is picked into an extrusion of this part (the sketch held by
        // a reference); with a sketch open, the Sketch's "Show sketches" hides it and every other sketch
        self.placed(owner)
    }

    /// The rule for a datum: shown in its own component and from every assembly its part stands in, as the part's body
    /// is, unless the switch of the datums of the workbench hides those of the parts ([`ShowRules::datums`]) and no
    /// tool asks for it; the datums of an assembly above the context only with the neighbours shown, as ghosts.
    fn datum(&self, id: AnyId) -> Shown {
        if !self.view.holds(id) {
            return Shown::No(HiddenBecause::Gone);
        }
        let Some(node) = self.holder(id) else { return Shown::No(HiddenBecause::NotBuilt) };
        if let Some(off) = self.node_off(node) {
            return Shown::No(off);
        }
        if !self.input.derived.datums().contains_key(&id) {
            return Shown::No(HiddenBecause::NotBuilt);
        }
        // hidden by its tick unless it is asked shown in hand (selected whole in the tree)
        if self.hand_hidden(ItemRef::Record(id)) && !self.asked_in_hand(ItemRef::Record(id)) {
            return Shown::No(HiddenBecause::HandHidden);
        }
        let Some(owner) = self.view.node(node).map(|n| n.part) else { return Shown::No(HiddenBecause::Gone) };
        let seen_from = self.worked_in();
        // a datum of a part inside the assembly worked in stands with the part, as its body does: picked there as a
        // reference of the assembly (the axis of a pattern of components). Reported behaviour: the datum axis of a part
        // could not be clicked from the sub-assembly it stood in, so no pattern turned about it.
        if owner == seen_from {
            Shown::Yes(Standing::Own)
        } else if self.input.show.datums == Outlines::OnlyInHand && !self.asked_in_hand(ItemRef::Record(id)) {
            Shown::No(HiddenBecause::OutlinesOff)
        } else if self.view.components().within(Nest { inner: owner, outer: seen_from }) {
            self.chain(Nest { inner: owner, outer: seen_from }, Standing::Own)
        } else if self.view.components().within(Nest { inner: seen_from, outer: owner })
            && self.input.show.neighbours == Neighbours::Ghosted
        {
            Shown::Yes(Standing::Neighbour)
        } else {
            Shown::No(HiddenBecause::OutsideContext { context: self.context })
        }
    }

    /// Whether the tool in hand asks for `item` (a sketch, a datum): it stands though its switch of the workbench is
    /// off.
    fn asked_in_hand(&self, item: ItemRef) -> bool {
        self.input.tool_looks.iter().any(|look| look.item == item && matches!(look.ask, LookAsk::InHand | LookAsk::Hot))
    }

    /// Whether an add-on asks for `item` beside what it lays ([`LookAsk::Beside`]).
    fn asked_beside(&self, item: ItemRef) -> bool {
        self.input.tool_looks.iter().any(|look| look.item == item && look.ask == LookAsk::Beside)
    }

    /// The part whose face `sketch` lies on, when it lies on a face.
    fn host_part(&self, sketch: Id<SketchRec>) -> Option<Id<ComponentRec>> {
        let qymcad_doc::SketchPlane::Face { body, .. } = &self.view.sketch(sketch)?.plane else { return None };
        self.view.node(body.node).map(|node| node.part)
    }

    /// THE COMPONENT WORKED IN: the part of the sketch open, wherever the sketch was opened from (its row clicked from
    /// the assembly above leaves the context there), else the context.
    fn worked_in(&self) -> Id<ComponentRec> {
        match self.input.editing {
            Editing::Sketch(sketch) => {
                self.holder(AnyId::Sketch(sketch)).and_then(|n| self.view.node(n)).map_or(self.context, |n| n.part)
            }
            Editing::Nothing | Editing::Feature(_) => self.context,
        }
    }

    /// Why a body of `owner` is put aside while a sketch is open: "Show bodies" off puts aside the bodies of the part
    /// the sketch is drawn in alone, the parts around standing as "In context" says.
    fn put_aside(&self, owner: Id<ComponentRec>) -> Option<HiddenBecause> {
        let Editing::Sketch(sketch) = self.input.editing else { return None };
        let own = self.view.components().within(Nest { inner: owner, outer: self.worked_in() });
        (self.input.show.sketch_bodies == crate::SketchBodies::Hidden && own)
            .then_some(HiddenBecause::WhileSketching { sketch })
    }

    /// The rule of the components for something standing in `owner`: inside the component worked in
    /// ([`Self::worked_in`]), every component from it up to that one must be shown; beside it, inside the assembly
    /// around, only with the neighbours shown ("In context"), as ghosts, a sketch open or not, but for those the part
    /// worked in hides in its context. The part whose face the sketch open lies on stands beside it with the
    /// neighbours shown even where it stands outside that assembly or is hidden there, so the face it is drawn on is
    /// seen and its edges taken.
    fn placed(&self, owner: Id<ComponentRec>) -> Shown {
        let worked = self.worked_in();
        let nest = Nest { inner: owner, outer: worked };
        if self.view.components().within(nest) {
            return self.chain(nest, Standing::Own);
        }
        let ghosted = self.input.show.neighbours == Neighbours::Ghosted;
        // the part the sketch open lies on a face of stands shown, whatever the part worked in hides around it
        if ghosted
            && let Editing::Sketch(sketch) = self.input.editing
            && self.host_part(sketch) == Some(owner)
        {
            return Shown::Yes(Standing::Neighbour);
        }
        // a component listed around the part - beside it or brought in - stands as a neighbour, with what it holds
        // ([`qymcad_doc::ComponentTree::holding`]), unless the part hides it there
        let components = self.view.components();
        if ghosted
            && let Some(listed) = components.holding(&components.around(worked), owner)
            && let Some(outer) = components.get(listed.listed).and_then(|record| record.parent)
            && !self.hidden_in_context(worked, Nest { inner: owner, outer })
        {
            return self.chain(Nest { inner: owner, outer }, Standing::Neighbour);
        }
        Shown::No(HiddenBecause::OutsideContext { context: worked })
    }

    /// Whether the part `worked` hides, in its context, the component `nest.inner` or one it stands in below
    /// `nest.outer` ([`qymcad_doc::HiddenInContext`]): a subassembly hidden there hides what it holds.
    fn hidden_in_context(&self, worked: Id<ComponentRec>, nest: Nest) -> bool {
        let Some(hidden) = self.view.component(worked).map(|c| &c.context_hidden) else { return false };
        self.view
            .components()
            .ancestry(nest.inner)
            .into_iter()
            .take_while(|id| *id != nest.outer)
            .any(|id| hidden.hides(id))
    }

    /// Every component from the inner one up to the outer one (not the outer one itself, so a hidden assembly stepped
    /// into shows what is inside it) is shown.
    fn chain(&self, nest: Nest, standing: Standing) -> Shown {
        for id in self.view.components().ancestry(nest.inner) {
            if id == nest.outer {
                break;
            }
            if self.view.component(id).is_some_and(|c| c.visibility == Visibility::Hidden) {
                return Shown::No(HiddenBecause::ComponentHidden { component: id });
            }
        }
        Shown::Yes(standing)
    }

    /// The mesh `item` draws, and where it stands in the world: a body where its component stands
    /// ([`qymcad_rebuild::BodyDerived::placed_by`], the copy for the body of a copy of a pattern), a node by its own
    /// body, a component by the body its part leaves. `None` for an item that draws no mesh.
    pub(crate) fn drawn_mesh(&self, item: ItemRef) -> Option<DrawnMesh<'a>> {
        let derived = self.input.derived;
        let solved = derived.assembly();
        let (key, placed) = match item {
            ItemRef::Body(body) => {
                let key = BodyKey::from(body);
                (key, derived.body(key)?.placed_by())
            }
            ItemRef::Record(AnyId::Node(node)) => (BodyKey::own(node), derived.body(BodyKey::own(node))?.placed_by()),
            ItemRef::Record(AnyId::Component(component)) => (derived.part_body(component)?, item),
            ItemRef::Record(_) | ItemRef::Laid(_) => return None,
        };
        let body = derived.body(key)?;
        let world = world_by(&self.view, placed, solved).ok()?;
        // a body a gizmo drags stands carried in its part before its part is placed
        let world = match self.input.carried.iter().find(|carried| carried.item == item) {
            Some(carried) => carried.by.then(world),
            None => world,
        };
        Some(DrawnMesh { body: key, derived: body, world })
    }
}

/// The tick the person gave `item`, when they gave one: the one reading of the ticks of [`HandShown`].
#[must_use]
pub fn hand_tick(hand: &[HandShown], item: ItemRef) -> Option<Visibility> {
    hand.iter().rev().find(|tick| tick.item == item).map(|tick| tick.visibility)
}

/// The operations made of every sketch of `view`: the operations reading its node - anything inside it - by the one
/// graph of reads ([`qymcad_doc::NodeReads`]), and those the rollback bar puts aside
/// ([`qymcad_doc::Timeline::put_aside`]): a sketch whose operation the bar put aside stands to be worked again.
fn made_of(view: DocView<'_>, holders: &qymcad_doc::RecordNodes<'_>) -> BTreeMap<Id<SketchRec>, BTreeSet<Id<Node>>> {
    let reads = qymcad_doc::NodeReads::of(view, holders);
    let timeline = view.timeline();
    let mut made = BTreeMap::new();
    for sketch in view.sketches().iter() {
        let Some(own) = holders.node_of(AnyId::Sketch(sketch.id)) else { continue };
        let nodes: BTreeSet<Id<Node>> = reads
            .readers_of(own)
            .filter(|node| !timeline.out_of_history(*node) && !timeline.put_aside(*node))
            .collect();
        made.insert(sketch.id, nodes);
    }
    made
}

/// The operations made of every sketch of `view` while `used` hides such a sketch; none gathered while it does not.
fn made_of_when(
    view: DocView<'_>,
    holders: &qymcad_doc::RecordNodes<'_>,
    used: UsedSketches,
) -> BTreeMap<Id<SketchRec>, BTreeSet<Id<Node>>> {
    match used {
        UsedSketches::Shown => BTreeMap::new(),
        UsedSketches::Hidden => made_of(view, holders),
    }
}

/// What hides a sketch by its tick: the person's ticks, and whether a sketch an operation is made of is hidden while
/// it is not ticked.
#[derive(Clone, Copy)]
struct Ticks<'a> {
    hand: &'a [HandShown],
    used: UsedSketches,
}

impl Ticks<'_> {
    /// THE ONE RULE OF A SKETCH'S TICK: hidden by the person's tick, else, while not ticked and `used` hides such a
    /// sketch, by the operations `made` of it; `None` while it is shown. The scene and the tree read it alike.
    fn hidden(self, sketch: Id<SketchRec>, made: &BTreeSet<Id<Node>>) -> Option<HiddenBecause> {
        match hand_tick(self.hand, ItemRef::Record(AnyId::Sketch(sketch))) {
            Some(Visibility::Hidden) => Some(HiddenBecause::HandHidden),
            Some(Visibility::Shown) => None,
            None => (self.used == UsedSketches::Hidden && !made.is_empty()).then_some(HiddenBecause::UsedByOperation),
        }
    }
}

/// THE TICKS OF THE SKETCHES IN THE TREE, gathered once for a drawing of the tree: a sketch is ticked shown unless
/// [`Ticks::hidden`] hides it - the rule of the scene without the open sketch and the tool in hand, which show it for a
/// while and leave the tick as it is.
pub struct SketchTicks<'a> {
    ticks: Ticks<'a>,
    made_of: SketchesMadeOf,
}

/// THE OPERATIONS MADE OF EVERY SKETCH of a document while the view hides such a sketch, gathered by the index of its
/// dependents: what the ticks of the sketches read ([`SketchTicks`]). A reader that asks every frame keeps it for its
/// revision: the index of the dependents of the whole document costs a tenth of a frame of a rounding of a grid
/// reopened.
#[derive(Clone, Debug, Default)]
pub struct SketchesMadeOf {
    made_of: Arc<BTreeMap<Id<SketchRec>, BTreeSet<Id<Node>>>>,
}

impl SketchesMadeOf {
    /// The operations made of every sketch of `view` while `used` hides such a sketch; none while it does not.
    #[must_use]
    pub fn of(view: DocView<'_>, used: UsedSketches) -> SketchesMadeOf {
        SketchesMadeOf { made_of: Arc::new(made_of_when(view, &qymcad_doc::RecordNodes::of(view), used)) }
    }
}

impl<'a> SketchTicks<'a> {
    /// The ticks with the operations made of each sketch gathered before ([`SketchesMadeOf::of`] of the same view and
    /// `used`), the person's `hand`.
    #[must_use]
    pub fn with(made_of: SketchesMadeOf, hand: &'a [HandShown], used: UsedSketches) -> SketchTicks<'a> {
        SketchTicks { ticks: Ticks { hand, used }, made_of }
    }

    /// The tick of `sketch`.
    #[must_use]
    pub fn ticked(&self, sketch: Id<SketchRec>) -> Visibility {
        static NONE: BTreeSet<Id<Node>> = BTreeSet::new();
        let made = self.made_of.made_of.get(&sketch).unwrap_or(&NONE);
        if self.ticks.hidden(sketch, made).is_some() { Visibility::Hidden } else { Visibility::Shown }
    }

    /// The tick of a datum's row: hidden only by the person's tick, as the scene hides it (`hand_hidden`).
    #[must_use]
    pub fn datum_ticked(&self, datum: AnyId) -> Visibility {
        hand_tick(self.ticks.hand, ItemRef::Record(datum)).unwrap_or(Visibility::Shown)
    }
}
