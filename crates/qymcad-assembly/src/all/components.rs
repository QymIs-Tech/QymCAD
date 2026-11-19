//! The components of an assembly made or brought: a new part and a new subassembly, each entered at once and one undo
//! step, and a component inserted from a file. The three commands are actions of the workbench (`crate::acts`), with
//! nothing to pick or type. A file holding one product many times brings it in once and makes every other place of it
//! a part that copies the first ([`qymcad_doc::InstanceFeature`]); that node is reopened by the insert tool of this
//! group, which names the part it copies: a click on the copy, then on the part it is to copy. No command takes the
//! tool: the released program had none, and the copy's node is its only door. The one job owned here: the insert
//! tool, its spec, hooks and contract.

use qymcad_doc::{AnyId, ComponentRec, FeatureCode, FeatureKind, Id, InstanceFeature, Node, NodePlace, Refusal};
use qymcad_math::Point3;
use qymcad_ops::OpRequest;
use qymcad_phrase::key;
use qymcad_pick::WantKind;
use qymcad_tool::{
    After, AfterApply, BoxLayout, BoxPlace, ContractPoint, Dependency, Derived, Editing, Ends, Flow, HitAnswer, IconId,
    Made, Need, OpKind, Outcome, Pick, PressAnswer, PressKey, PreviewKind, Product, ProductKind, Remember,
    ReopenTarget, Reopens, RowKind, Shown, Skip, SkipWhy, SlotFill, SlotKey, ToolRead, ToolSpec, ToolState, Wanted,
    usual,
};

use super::kit::{
    Basis, Built, Counts, Follows, Held, ONE, Outside, Recipe, Records, SlotDraft, component_of, contract, counted,
    head, no_press, nothing_derived, one_tool, put_down, refused, row_value, sketched_after, slot, values_only,
};
use crate::common::{KitFault, ToolGroup, bench, tool_id};

/// The insert tool: the part a copy of a product of a file copies.
pub(crate) const TOOL: &str = "insert";

/// The insert tool.
struct Insert {
    spec: ToolSpec,
    copy: SlotKey,
    source: SlotKey,
}

/// The node that makes a part a copy of another, when the part is one.
fn copy_node<'a>(read: &ToolRead<'a>, part: Id<ComponentRec>) -> Option<&'a Node> {
    read.doc.timeline().instance_of(part)
}

impl Insert {
    fn new() -> Result<Insert, KitFault> {
        let bench = bench()?;
        let copy = SlotKey::new("copy")?;
        let source = SlotKey::new("source")?;
        let part = |key: &SlotKey, ask| {
            slot(SlotDraft {
                key: key.clone(),
                ask,
                kinds: vec![WantKind::Body],
                rows: vec![RowKind::Component],
                takes: ONE,
                need: Need::Required,
                shown: Shown::Always,
            })
        };
        let spec = ToolSpec {
            id: tool_id(&bench, TOOL)?,
            head: head(key!("feat-name-instance"), IconId::AssemblyInsertComponent, "assembly/01-components")?,
            flow: Flow::Command,
            modes: Vec::new(),
            switches: Vec::new(),
            presses: Vec::new(),
            slots: vec![part(&copy, key!("insert-pick-copy")), part(&source, key!("insert-pick-source"))],
            fields: Vec::new(),
            handles: Vec::new(),
            ends: Ends::ApplyCancel,
            after_apply: AfterApply::PutDown,
            product: ProductKind::Operation(OpKind::Feature(FeatureCode::Instance)),
            reopens: vec![Reopens::Node(FeatureCode::Instance)],
            remembers: Remember::Nothing,
            box_place: BoxPlace::ByPicks,
            preview: PreviewKind::OfOperation,
            layout: BoxLayout::default(),
        };
        Ok(Insert { spec, copy, source })
    }

    /// The node the tool changes: the node reopened, or the node of the copy picked.
    fn node(&self, inputs: usual::Inputs<'_>, read: &ToolRead<'_>) -> Option<Id<Node>> {
        match inputs.editing() {
            Editing::Node(node) => Some(node),
            Editing::New
            | Editing::Joint(_)
            | Editing::Relation(_)
            | Editing::SketchItem(_)
            | Editing::CompPattern(_)
            | Editing::Connector(_)
            | Editing::Param(_)
            | Editing::Mate(_) => {
                let copy = inputs.items(&self.copy).first().and_then(|value| component_of(value, read.doc))?;
                copy_node(read, copy).map(|node| node.id)
            }
        }
    }
}

impl Recipe for Insert {
    /// The part a copy is made of may stand anywhere in the document, in an assembly above as well.
    fn outside(&self) -> Outside {
        Outside::Taken
    }

    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    /// A part that copies no other is refused as the copy; the copy itself is refused as the part it copies.
    fn hit(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        let answer = usual::fill_by_wants(&self.spec, state, pick);
        let HitAnswer::Fill(put) = &answer else { return answer };
        let part = component_of(&put.value, read.doc);
        if put.slot == self.copy && part.and_then(|part| copy_node(read, part)).is_none() {
            return HitAnswer::Refuse(refused(key!("insert-not-a-copy")));
        }
        let copy = state.values(&self.copy).first().and_then(|value| component_of(value, read.doc));
        if put.slot == self.source && part.is_some() && part == copy {
            return HitAnswer::Refuse(refused(key!("j-pick-other-part")));
        }
        answer
    }

    fn pressed(&self, _state: &ToolState, _press: &PressKey, _read: &ToolRead<'_>) -> PressAnswer {
        no_press()
    }

    fn derive(&self, _state: &ToolState, _read: &ToolRead<'_>) -> Derived {
        nothing_derived()
    }

    /// The node of the copy, changed to copy the part picked.
    fn build(&self, inputs: usual::Inputs<'_>, read: &ToolRead<'_>) -> Result<Product, Wanted> {
        let node = self.node(inputs, read).ok_or_else(|| Wanted::Slot(self.copy.clone()))?;
        let at = read.doc.node(node).ok_or_else(|| Wanted::Slot(self.copy.clone()))?.part;
        let source = inputs
            .items(&self.source)
            .first()
            .and_then(|value| component_of(value, read.doc))
            .ok_or_else(|| Wanted::Slot(self.source.clone()))?;
        let kind = FeatureKind::Instance(InstanceFeature { source });
        let request: OpRequest =
            usual::feature_request(&Editing::Node(node), &usual::NewAt { part: at, place: NodePlace::AtBar }, kind);
        Ok(Product::Operation(Box::new(request)))
    }

    /// The copy and the part it copies into their slots.
    fn reopen(&self, target: &ReopenTarget, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let mut state = values_only(&self.spec, target, read)?;
        let ReopenTarget::Node(node) = *target else { return Ok(state) };
        let Some(node) = read.doc.node(node) else { return Ok(state) };
        let FeatureKind::Instance(instance) = &node.kind else { return Ok(state) };
        state.slots.insert(self.copy.clone(), SlotFill { values: vec![row_value(AnyId::Component(node.part))] });
        state
            .slots
            .insert(self.source.clone(), SlotFill { values: vec![row_value(AnyId::Component(instance.source))] });
        Ok(state)
    }

    fn after(&self, _state: &ToolState, _made: &Made, _read: &ToolRead<'_>) -> After {
        put_down()
    }
}

/// The top of the copy of the fixture: the second plate of the file, 10 x 20 x 5, standing 30 along X.
const COPY_TOP: Point3 = Point3 { x: 35.0, y: 10.0, z: 5.0 };

/// The contract of the insert tool on the fixture the released door makes: the Insert command puts up the chooser, the
/// file of two plates is chosen, and the second plate comes in as a copy of the first, where the file places it. The
/// tool is taken by the double click on the row of the copy's node, the copy and the part it copies read into its
/// slots; applied as it read them it changes nothing and makes no step. The first plate came from the file, so nothing
/// upstream of the copy is changed by a tool; a sketch laid on the copy after its node leaves the parts as they are.
fn built() -> Result<Built, KitFault> {
    let tool = Insert::new()?;
    // a reopen applied as it read the node makes no node of its own to read the source of: the parts are counted
    let made = counted(&Counts { parts: 4, grounded: 0, joints: 0, assemblies: 2 }, Records::default());
    let mut contract = contract(Basis {
        tool: tool.spec.id.clone(),
        fixture: "block-and-copy-in-assembly",
        picks: Vec::new(),
        wrong: Vec::new(),
        typical: Vec::new(),
        reopened: Vec::new(),
        modes: Vec::new(),
        switches: Vec::new(),
        skips: vec![Skip { point: ContractPoint::Upstream, why: SkipWhy::BroughtFromFile }],
        result: Outcome::Unchanged,
        node: Some(FeatureCode::Instance),
        undo: None,
        fixtures: Vec::new(),
        sequences: Vec::new(),
        follows: Follows {
            upstream: None,
            dependency: Some(Dependency {
                laid: Some(sketched_after(COPY_TOP)?),
                follows: FeatureCode::Sketch,
                outcome: made,
            }),
        },
    })?;
    contract.taken = qymcad_tool::TakenBy::Reopen(FeatureCode::Instance);
    // a tool only reopened has no click of its own to refuse: the kit's click on empty space is no case of it
    contract.wrong.clear();
    Ok(Built { tool: Held::tool(tool), contract })
}

/// The tools of the group and their contracts.
pub(crate) fn group() -> ToolGroup {
    one_tool(built())
}
