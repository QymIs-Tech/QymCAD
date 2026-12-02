//! The read grant: a frozen revision of the document as a plugin queries it. The one job owned here: answer every
//! query of a `doc-view` from one [`DocSnapshot`] and the context of the event it was handed for, so all answers of
//! one view agree whatever the person does meanwhile.
//!
//! Authored records are answered from the document; values with the evaluation of the same revision; the build of
//! a node from the derived data of the same revision, `pending` while that is not built. The queries of sketch
//! geometry, datums, bodies, their faces and meshes, and of the world placement of an item are answered
//! `not-carried` by this host: their shapes are in the package, their translation is not written yet.

use qymcad_doc::{
    AnyId, ComponentKind, Grounding, Id, NodeState, RollbackBar, SketchItem, ValueKey, Visibility, display_name,
    stored_value,
};
use qymcad_doc::{FeatureCode, SpecSource};
use qymcad_math::{Placement, Unit3};
use qymcad_ops::{Specs, kind_field_spec};
use qymcad_phrase::Said;
use qymcad_rebuild::NodeOutcome;
use wasmtime::component::Resource;

use crate::bindings::{wit, wit_read, wit_req};
use crate::state::{Following, PluginState};
use crate::wire::{
    Scope, any_out, feature_code_out, feature_field_in, picked_out, quantity_out, tone_out, value_input_out,
    value_key_in, value_key_out, value_spec_out,
};
use crate::{AnswerFault, DocSnapshot, HostTrap, ViewContext};

/// A view handed to a plugin: one revision and the context of the event.
pub struct ViewHandle {
    snapshot: DocSnapshot,
    context: ViewContext,
}

impl ViewHandle {
    /// The view of `snapshot` in `context`.
    pub(crate) fn new(snapshot: DocSnapshot, context: ViewContext) -> ViewHandle {
        ViewHandle { snapshot, context }
    }

    /// What the view reads, for telling two calls of a hook apart: two views of one key answer every query alike.
    pub(crate) fn key(&self) -> ViewKey {
        ViewKey { rev: self.snapshot.rev(), context: self.context.clone() }
    }
}

/// The revision and the context a view reads.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ViewKey {
    rev: qymcad_doc::DocRev,
    context: ViewContext,
}

/// The record a value is stored on: what a read of a value of a record that is gone names.
fn owner(key: &ValueKey) -> AnyId {
    match key.clone() {
        ValueKey::Param(param) => AnyId::Param(param),
        ValueKey::Dimension(value) => AnyId::Constraint(value.constraint),
        ValueKey::Feature(value) => AnyId::Node(value.node),
        ValueKey::Datum(value) => value.record().id(),
        ValueKey::Joint(value) => AnyId::Joint(value.joint),
        ValueKey::Connector(value) => AnyId::Connector(value.connector),
        ValueKey::Relation(relation) => AnyId::Relation(relation),
        ValueKey::SketchItem(value) => match value.item {
            SketchItem::Pattern(number) => AnyId::Pattern(number.pattern),
            SketchItem::TextHeight(text) => AnyId::Text(text),
            SketchItem::PolygonSides(figure) | SketchItem::PolygonTurn(figure) => AnyId::Figure(figure),
            SketchItem::EllipseWidth(entity) | SketchItem::EllipseHeight(entity) | SketchItem::EllipseTurn(entity) => {
                AnyId::Entity(entity)
            }
        },
        ValueKey::CompPattern(value) => AnyId::CompPattern(value.pattern),
    }
}

fn placement_out(placement: Placement) -> wit::Placement {
    let axis = |unit: Unit3| {
        let v = placement.rotation.apply(unit.get());
        wit::Vector3 { x: v.x, y: v.y, z: v.z }
    };
    wit::Placement {
        origin: wit::Point3 { x: placement.shift.x, y: placement.shift.y, z: placement.shift.z },
        x_axis: axis(Unit3::X),
        z_axis: axis(Unit3::Z),
    }
}

/// THE ROLLBACK BAR A PLUGIN READS, which names no part: at the end when no part is rolled back; at the start when every
/// part rolled back stands at its start; else a part's bar after a node, which written back moves that part's bar alone
/// - never one at the start, which written back would roll back every part.
fn bar_read(timeline: &qymcad_doc::Timeline) -> RollbackBar {
    let mut after = timeline.bars().map(|part| part.bar).filter(|bar| matches!(bar, RollbackBar::After(_)));
    match after.next() {
        Some(bar) => bar,
        None if timeline.bars().next().is_some() => RollbackBar::AtStart,
        None => RollbackBar::AtEnd,
    }
}

/// The rollback bar as the plugin's words carry it.
fn bar_out(bar: RollbackBar) -> wit_req::RollbackBar {
    match bar {
        RollbackBar::AtStart => wit_req::RollbackBar::AtStart,
        RollbackBar::After(node) => wit_req::RollbackBar::After(wit::NodeId { raw: node.raw() }),
        RollbackBar::AtEnd => wit_req::RollbackBar::AtEnd,
    }
}

fn not_carried<T>() -> Result<T, wit_read::ReadMiss> {
    Err(wit_read::ReadMiss::NotCarried)
}

impl ViewHandle {
    /// What a value reads in this view.
    fn value_info(&self, scope: &Scope<'_>, key: &ValueKey) -> Option<wit_read::ValueInfo> {
        let view = self.snapshot.view();
        let stored = stored_value(&view, key)?;
        let number = match self.snapshot.state().evaluation.number(key) {
            Ok(number) => Ok(number),
            Err(fault) => Err(wit::Refusal {
                cause: wit::RefusalCause::Value,
                at: wit::RefusalPlace::Whole,
                phrase: scope.phrase_out(&fault.phrase()),
                tone: tone_out(fault.tone()),
            }),
        };
        let name = match key {
            ValueKey::Param(param) => view.param(*param).map(|param| param.name.as_str().to_owned()),
            ValueKey::Dimension(_)
            | ValueKey::Feature(_)
            | ValueKey::Datum(_)
            | ValueKey::Joint(_)
            | ValueKey::Connector(_)
            | ValueKey::Relation(_)
            | ValueKey::SketchItem(_)
            | ValueKey::CompPattern(_) => view.names().name_of(key).map(|name| name.as_str().to_owned()),
        };
        Some(wit_read::ValueInfo {
            key: value_key_out(key)?,
            input: value_input_out(stored.input()),
            number,
            name,
            quantity: quantity_out(Specs.spec(view, key).quantity),
        })
    }

    /// The build of a node in this view.
    fn build(&self, scope: &Scope<'_>, node: Id<qymcad_doc::Node>) -> wit_read::NodeBuild {
        let Some(derived) = self.snapshot.derived() else { return wit_read::NodeBuild::Pending };
        let Some(built) = derived.node(node) else { return wit_read::NodeBuild::Pending };
        match &built.outcome {
            NodeOutcome::Built => match built.notes.first() {
                Some(warning) => wit_read::NodeBuild::Warned(scope.phrase_out(&warning.phrase())),
                None => wit_read::NodeBuild::Built,
            },
            NodeOutcome::Failed { refusal, .. } => wit_read::NodeBuild::Failed(scope.refusal_out(refusal)),
            NodeOutcome::Unbuilt { .. } => wit_read::NodeBuild::Pending,
            NodeOutcome::Suppressed | NodeOutcome::PastBar => wit_read::NodeBuild::NotBuilt,
        }
    }
}

impl wit_read::HostDocView for PluginState {
    fn revision(&mut self, view: Resource<ViewHandle>) -> wasmtime::Result<u64> {
        Ok(self.table.get(&view)?.snapshot.rev().number())
    }

    fn info(&mut self, view: Resource<ViewHandle>) -> wasmtime::Result<wit_read::DocInfo> {
        let handle = self.table.get(&view)?;
        let doc = handle.snapshot.view();
        let meta = doc.meta();
        Ok(wit_read::DocInfo {
            meta: wit_req::MetaChange {
                title: meta.title.clone(),
                author: meta.author.clone(),
                version: meta.version.clone(),
                comment: meta.comment.clone(),
            },
            units: match doc.units() {
                qymcad_doc::Units::Millimetre => wit_req::Units::Millimetre,
                qymcad_doc::Units::Inch => wit_req::Units::Inch,
            },
            root: wit::ComponentId { raw: doc.root().raw() },
            bar: bar_out(bar_read(doc.timeline())),
        })
    }

    fn components(&mut self, view: Resource<ViewHandle>) -> wasmtime::Result<Vec<wit_read::ComponentInfo>> {
        let scope = self.scope();
        let handle = self.table.get(&view)?;
        let doc = handle.snapshot.view();
        let root = doc.root();
        let mut components: Vec<&qymcad_doc::ComponentRec> = doc.components().store().iter().collect();
        components.sort_by_key(|component| component.id);
        if let Some(at) = components.iter().position(|component| component.id == root) {
            let first = components.remove(at);
            components.insert(0, first);
        }
        Ok(components
            .into_iter()
            .map(|component| wit_read::ComponentInfo {
                id: wit::ComponentId { raw: component.id.raw() },
                name: scope.name_out(&display_name(&doc, AnyId::Component(component.id))),
                kind: match component.kind {
                    ComponentKind::Part => wit_req::ComponentKind::Part,
                    ComponentKind::Assembly => wit_req::ComponentKind::Assembly,
                },
                parent: component.parent.map(|parent| wit::ComponentId { raw: parent.raw() }),
                order: component.order,
                placement: placement_out(component.placement),
                visibility: match component.visibility {
                    Visibility::Shown => wit_req::Visibility::Shown,
                    Visibility::Hidden => wit_req::Visibility::Hidden,
                },
                grounding: match component.grounding {
                    Grounding::Grounded => wit_req::Grounding::Grounded,
                    Grounding::Free => wit_req::Grounding::Free,
                },
            })
            .collect())
    }

    fn params(&mut self, view: Resource<ViewHandle>) -> wasmtime::Result<Vec<wit_read::ParamInfo>> {
        let scope = self.scope();
        let handle = self.table.get(&view)?;
        let doc = handle.snapshot.view();
        Ok(doc
            .params()
            .iter()
            .filter_map(|param| {
                Some(wit_read::ParamInfo {
                    id: wit::ParamId { raw: param.id.raw() },
                    name: param.name.as_str().to_owned(),
                    value: handle.value_info(&scope, &ValueKey::Param(param.id))?,
                    comment: param.comment.clone(),
                })
            })
            .collect())
    }

    fn value(
        &mut self,
        view: Resource<ViewHandle>,
        key: wit::ValueKey,
    ) -> wasmtime::Result<Result<wit_read::ValueInfo, wit_read::ReadMiss>> {
        let scope = self.scope();
        let handle = self.table.get(&view)?;
        let Some(key) = value_key_in(&key) else { return Ok(Err(wit_read::ReadMiss::NotCarried)) };
        Ok(handle.value_info(&scope, &key).ok_or_else(|| wit_read::ReadMiss::Gone(any_out(owner(&key)))))
    }

    fn value_spec(
        &mut self,
        view: Resource<ViewHandle>,
        key: wit::ValueKey,
    ) -> wasmtime::Result<Result<wit::ValueSpec, wit_read::ReadMiss>> {
        let handle = self.table.get(&view)?;
        let Some(key) = value_key_in(&key) else { return Ok(Err(wit_read::ReadMiss::NotCarried)) };
        let doc = handle.snapshot.view();
        if stored_value(&doc, &key).is_none() {
            return Ok(Err(wit_read::ReadMiss::Gone(any_out(owner(&key)))));
        }
        Ok(Ok(value_spec_out(&Specs.spec(doc, &key))))
    }

    fn nodes(
        &mut self,
        view: Resource<ViewHandle>,
        part: wit::ComponentId,
    ) -> wasmtime::Result<Result<Vec<wit_read::NodeInfo>, wit_read::ReadMiss>> {
        let scope = self.scope();
        let handle = self.table.get(&view)?;
        let doc = handle.snapshot.view();
        let gone = wit_read::ReadMiss::Gone(wit::AnyId::Component(part));
        let Some(part) = crate::wire::id::<qymcad_doc::ComponentRec>(part.raw) else { return Ok(Err(gone)) };
        if doc.component(part).is_none() {
            return Ok(Err(gone));
        }
        Ok(Ok(doc
            .timeline()
            .in_order()
            .filter(|node| node.part == part)
            .map(|node| wit_read::NodeInfo {
                id: wit::NodeId { raw: node.id.raw() },
                name: scope.name_out(&display_name(&doc, AnyId::Node(node.id))),
                kind: feature_code_out(node.kind.code()),
                part: wit::ComponentId { raw: part.raw() },
                state: match node.state {
                    NodeState::Active => wit_req::NodeState::Active,
                    NodeState::Suppressed => wit_req::NodeState::Suppressed,
                },
                build: handle.build(&scope, node.id),
            })
            .collect()))
    }

    fn node_values(
        &mut self,
        view: Resource<ViewHandle>,
        _node: wit::NodeId,
    ) -> wasmtime::Result<Result<Vec<wit_read::ValueInfo>, wit_read::ReadMiss>> {
        self.table.get(&view)?;
        Ok(not_carried())
    }

    fn sketches(
        &mut self,
        view: Resource<ViewHandle>,
        _part: wit::ComponentId,
    ) -> wasmtime::Result<Result<Vec<wit_read::SketchInfo>, wit_read::ReadMiss>> {
        self.table.get(&view)?;
        Ok(not_carried())
    }

    fn sketch(
        &mut self,
        view: Resource<ViewHandle>,
        _sketch: wit::SketchId,
    ) -> wasmtime::Result<Result<wit_read::SketchGeometry, wit_read::ReadMiss>> {
        self.table.get(&view)?;
        Ok(not_carried())
    }

    fn datums(
        &mut self,
        view: Resource<ViewHandle>,
        _part: wit::ComponentId,
    ) -> wasmtime::Result<Result<Vec<wit_read::DatumInfo>, wit_read::ReadMiss>> {
        self.table.get(&view)?;
        Ok(not_carried())
    }

    fn bodies(
        &mut self,
        view: Resource<ViewHandle>,
        _part: wit::ComponentId,
    ) -> wasmtime::Result<Result<Vec<wit_read::BodyInfo>, wit_read::ReadMiss>> {
        self.table.get(&view)?;
        Ok(not_carried())
    }

    fn subs(
        &mut self,
        view: Resource<ViewHandle>,
        _body: wit::BodyRef,
        _kind: wit::TopoKind,
    ) -> wasmtime::Result<Result<Vec<wit_read::SubInfo>, wit_read::ReadMiss>> {
        self.table.get(&view)?;
        Ok(not_carried())
    }

    fn body_mesh(
        &mut self,
        view: Resource<ViewHandle>,
        _body: wit::BodyRef,
    ) -> wasmtime::Result<Result<wit_read::Mesh, wit_read::ReadMiss>> {
        self.table.get(&view)?;
        Ok(not_carried())
    }

    fn world_of(
        &mut self,
        view: Resource<ViewHandle>,
        _item: wit::ItemRef,
    ) -> wasmtime::Result<Result<wit::Placement, wit_read::ReadMiss>> {
        self.table.get(&view)?;
        Ok(not_carried())
    }

    fn selection(&mut self, view: Resource<ViewHandle>) -> wasmtime::Result<Vec<wit::PickedItem>> {
        let handle = self.table.get(&view)?;
        Ok(handle.context.selection.iter().filter_map(|picked| picked_out(*picked)).collect())
    }

    fn path(&mut self, view: Resource<ViewHandle>) -> wasmtime::Result<Vec<wit::ComponentId>> {
        let handle = self.table.get(&view)?;
        Ok(handle.context.path.components().iter().map(|component| wit::ComponentId { raw: component.raw() }).collect())
    }

    fn open_sketch(&mut self, view: Resource<ViewHandle>) -> wasmtime::Result<Option<wit::SketchId>> {
        let handle = self.table.get(&view)?;
        Ok(handle.context.sketch.map(|sketch| wit::SketchId { raw: sketch.raw() }))
    }

    fn drop(&mut self, view: Resource<ViewHandle>) -> wasmtime::Result<()> {
        self.table.delete(view)?;
        Ok(())
    }
}

impl wit_read::Host for PluginState {
    fn head(&mut self) -> wasmtime::Result<Resource<ViewHandle>> {
        let handle = ViewHandle::new(self.doors.docs.head(), self.doors.docs.context());
        Ok(self.table.push(handle)?)
    }

    fn field_spec(&mut self, field: wit::FeatureField) -> wasmtime::Result<wit::ValueSpec> {
        let field = feature_field_in(field);
        FeatureCode::ALL
            .into_iter()
            .find_map(|code| kind_field_spec(code, field))
            .map(|spec| value_spec_out(&spec))
            .ok_or_else(|| wasmtime::Error::new(HostTrap { what: AnswerFault::Request }))
    }

    fn follow_changes(&mut self, follow: wit_read::Follow) -> wasmtime::Result<()> {
        self.following = match follow {
            wit_read::Follow::On => Following::On,
            wit_read::Follow::Off => Following::Off,
        };
        Ok(())
    }
}
