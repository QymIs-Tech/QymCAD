//! The projection into the sketch: the edges of a body clicked, or the whole outline of a face - the face clicked, or
//! the one the sketch sits on when the click lands on no face. "As construction, linked" lays construction that follows
//! the body through every rebuild; untick it and the curves laid are plain geometry, laid once and tied to nothing.
//! "Pick in 3D" shows the space while the tool is in hand, so the edges and faces of every body shown - of the part,
//! or of another part of the assembly - are picked turned in front of the person; the sheet comes back when the tool
//! is put down.

use qymcad_doc::{BodyRef, EntityUse, Picked, ProjectionFollow, Refusal, SketchPlane, TopoKind, TopoRef};
use qymcad_math::Point3;
use qymcad_ops::{EdgeRef, FaceRef, OpRequest, ProjSource, ProjectInto, SketchOp};
use qymcad_phrase::{Phrase, key};
use qymcad_pick::{PickScope, PlaceKind, WantKind, Wants};
use qymcad_tool::GroupPlace;
use qymcad_tool::{
    After, AfterApply, Aim, Back, Borrows, BoxLayout, BoxPlace, ChoiceKey, Condition, Derived, Draft, Ends, Flow,
    Follow, HitAnswer, Lit, Made, ModeCase, ModeChoice, ModeGroup, ModeIs, ModeKey, ModeOutcome, Need, OpKind, Pick,
    PressAnswer, PressKey, PreviewKind, Product, ProductKind, RefusalKind, Remember, ReopenTarget, Reset, Shown,
    SlotKey, SlotSpec, SlotValue, SwitchKey, SwitchLook, SwitchSpec, Takes, TakesBefore, Tool, ToolContract, ToolRead,
    ToolSpec, ToolStart, ToolState, ViewRequest, Wanted, WrongAim, usual,
};

use super::shared::{Sheet, builtin, face_of, note};
use crate::commands::head;
use crate::common::reopens_no_record;
use crate::common::{BUDGET, Counted, fixture, named, said, start_in_sketch, tool_id};
use crate::names::SketchTool;
use qymcad_tool::kit::KitFault;

/// The projection tool.
pub(super) struct ProjectTool {
    spec: ToolSpec,
    source: ModeKey,
    face_outline: ChoiceKey,
    edges: SlotKey,
    face: SlotKey,
    /// Lays construction that follows the body; off, plain geometry laid once.
    linked: SwitchKey,
    /// Shows the space while the tool is in hand.
    in_space: SwitchKey,
}

/// The words the face outline waits with and refuses a face clicked with.
fn face_only() -> Refusal {
    said(Phrase::new(key!("sk-face-outline-only")))
}

/// The edges picked of one body.
struct BodyEdges {
    body: BodyRef,
    picks: Vec<Picked>,
}

impl ProjectTool {
    fn new() -> Result<ProjectTool, KitFault> {
        let source = named("source", ModeKey::new)?;
        let edge = named("edge", ChoiceKey::new)?;
        let face_outline = named("face-outline", ChoiceKey::new)?;
        let edges = named("edges", SlotKey::new)?;
        let face = named("face", SlotKey::new)?;
        let linked = named("linked-construction", SwitchKey::new)?;
        let in_space = named("pick-in-space", SwitchKey::new)?;
        let tick = |key: &SwitchKey, word, hint, default| SwitchSpec {
            look: SwitchLook::Tick,
            key: key.clone(),
            word: builtin(word),
            default,
            shown: Shown::Always,
            hint: Some(builtin(hint)),
        };
        let shown_in =
            |choice: &ChoiceKey| Shown::When(Condition::Mode(ModeIs { group: source.clone(), choice: choice.clone() }));
        let any_visible = |kind| Wants { kinds: vec![kind], scope: PickScope::AnyVisible };
        let spec = ToolSpec {
            id: tool_id(SketchTool::Project)?,
            head: head(SketchTool::Project)?,
            flow: Flow::Command,
            modes: vec![ModeGroup {
                place: GroupPlace::Row,
                key: source.clone(),
                caption: None,
                choices: vec![
                    ModeChoice {
                        key: edge.clone(),
                        word: builtin(key!("opt-edge")),
                        icon: None,
                        hint: Some(builtin(key!("opt-project-edge-hint"))),
                    },
                    ModeChoice {
                        key: face_outline.clone(),
                        word: builtin(key!("opt-face-outline")),
                        icon: None,
                        hint: Some(builtin(key!("opt-face-outline-hint"))),
                    },
                ],
                default: edge.clone(),
                shown: Shown::Always,
            }],
            switches: vec![
                tick(&linked, key!("sk-project-linked"), key!("sk-project-linked-hint"), Lit::On),
                tick(&in_space, key!("sk-project-in-space"), key!("sk-project-in-space-hint"), Lit::Off),
            ],
            presses: Vec::new(),
            slots: vec![
                SlotSpec {
                    key: edges.clone(),
                    ask: builtin(key!("tb-project-body-hint")),
                    readout: builtin(key!("cmd-edges-n")),
                    wants: any_visible(WantKind::Edge),
                    rows: Vec::new(),
                    takes: Takes::Many { max: None },
                    need: Need::Required,
                    // inside a sketch the edges of a body are picked only with a tool in hand that takes an edge, and
                    // entering a sketch lets a selected edge go, so the selection never holds one when it is taken
                    before: TakesBefore::Never,
                    reset: Reset::Offered,
                    shown: shown_in(&edge),
                    picks: Shown::Always,
                },
                SlotSpec {
                    key: face.clone(),
                    ask: builtin(key!("sk-face-outline-pick")),
                    readout: builtin(key!("opt-selected-n")),
                    // a face clicked, or a click anywhere on the sheet for the face the sketch stands on
                    wants: Wants {
                        kinds: vec![WantKind::Face, WantKind::Place(PlaceKind::Sheet)],
                        scope: PickScope::AnyVisible,
                    },
                    rows: Vec::new(),
                    takes: Takes::One,
                    need: Need::Optional,
                    before: TakesBefore::Never,
                    reset: Reset::Never,
                    shown: shown_in(&face_outline),
                    picks: Shown::Always,
                },
            ],
            fields: Vec::new(),
            handles: Vec::new(),
            ends: Ends::ApplyCancel,
            // Apply lays the edges picked and puts the tool down, the lines laid left selected
            after_apply: AfterApply::PutDown,
            product: ProductKind::Operation(OpKind::Sketch),
            reopens: Vec::new(),
            // the ticks stay as the last projection left them
            remembers: Remember::ModesAndFields,
            box_place: BoxPlace::ViewCorner,
            // the edges picked are lit; nothing is laid before Apply
            preview: PreviewKind::InputsOnly,
            layout: BoxLayout::default(),
        };
        Ok(ProjectTool { spec, source, face_outline, edges, face, linked, in_space })
    }

    /// How a projection follows its body: linked, it is laid again at every rebuild; plain, laid once.
    fn follow(&self, state: &ToolState) -> ProjectionFollow {
        match state.lit(&self.linked) {
            Lit::On => ProjectionFollow::Associative,
            Lit::Off => ProjectionFollow::Fixed,
        }
    }

    /// What the curves laid are: construction when linked, geometry when plain.
    fn usage(&self, state: &ToolState) -> EntityUse {
        match state.lit(&self.linked) {
            Lit::On => EntityUse::Construction,
            Lit::Off => EntityUse::Geometry,
        }
    }

    /// Whether the mode is the face outline.
    fn outlines(&self, state: &ToolState) -> bool {
        state.choice(&self.source) == Some(&self.face_outline)
    }

    /// The edges picked, by the body that holds them.
    fn edges_by_body(&self, state: &ToolState) -> Vec<EdgeRef> {
        let mut bodies: Vec<BodyEdges> = Vec::new();
        for value in state.values(&self.edges) {
            let SlotValue::Item(item) = value else { continue };
            let Some(sub) = item.sub.filter(|sub| sub.kind() == TopoKind::Edge) else { continue };
            let Some(body) = sub.body() else { continue };
            let pick = Picked { name: sub.name(), seen: None };
            match bodies.iter_mut().find(|held| held.body == body) {
                Some(held) => held.picks.push(pick),
                None => bodies.push(BodyEdges { body, picks: vec![pick] }),
            }
        }
        bodies.into_iter().map(|held| EdgeRef { body: held.body, edges: TopoRef::picks(held.picks) }).collect()
    }

    /// The face clicked, when the face slot holds one.
    fn face_clicked(&self, state: &ToolState) -> Option<FaceRef> {
        state.values(&self.face).iter().find_map(face_of)
    }

    /// What is projected, or what it waits for: the face clicked, or the face the sketch stands on.
    fn source_of(&self, state: &ToolState, sheet: Sheet<'_>) -> Result<ProjSource, Wanted> {
        if self.outlines(state) {
            if let Some(face) = self.face_clicked(state) {
                return Ok(ProjSource::FaceOutline(face));
            }
            return match &sheet.rec().plane {
                SketchPlane::Face { body, face } => {
                    Ok(ProjSource::FaceOutline(FaceRef { body: *body, face: face.clone() }))
                }
                SketchPlane::World(_) | SketchPlane::Datum(_) => Err(Wanted::Slot(self.face.clone())),
            };
        }
        let edges = self.edges_by_body(state);
        if edges.is_empty() { Err(Wanted::Slot(self.edges.clone())) } else { Ok(ProjSource::Edges(edges)) }
    }
}

impl Tool for ProjectTool {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    fn start(&self, start: &ToolStart, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        start_in_sketch(&self.spec, start, read)
    }

    /// In "face contour" a face clicked has its contour projected at the click; a click on no face projects the
    /// contour of the face the sketch stands on, and a sketch on no face refuses it with why. Reported behaviour: every
    /// click was refused, even on the face, and only Enter laid the contour; a face other than the sketch's own could
    /// not be projected.
    fn hit(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        if self.outlines(state) {
            let mut next = state.clone();
            if let HitAnswer::Fill(put) = usual::fill_by_wants(&self.spec, state, pick)
                && put.slot == self.face
                && face_of(&put.value).is_some()
            {
                next.slots.insert(self.face.clone(), qymcad_tool::SlotFill::of(vec![put.value]));
                return HitAnswer::Finish(Box::new(next));
            }
            // a click on no face takes the face the sketch stands on, never a face a click before held
            next.slots.remove(&self.face);
            let on_a_face =
                Sheet::open(read).is_some_and(|sheet| matches!(sheet.rec().plane, SketchPlane::Face { .. }));
            return if on_a_face { HitAnswer::Finish(Box::new(next)) } else { HitAnswer::Refuse(face_only()) };
        }
        // A CLICK ON AN EDGE TAKES IT INTO THE SET, a click on one held lets it go; Apply or Enter lays the set and
        // puts the tool down, Esc lets it go. Reported behaviour: each edge was projected at its click, the status
        // line spoke in the tone of an error and Apply did not put the tool down; the person picks the edges, then
        // applies.
        usual::fill_by_wants(&self.spec, state, pick)
    }

    fn pressed(&self, _state: &ToolState, _press: &PressKey, _read: &ToolRead<'_>) -> PressAnswer {
        PressAnswer::Pass
    }

    fn pointer(&self, _state: &ToolState, _at: &Pick, _read: &ToolRead<'_>) -> Follow {
        Follow::Nothing
    }

    /// The hint on the plate while the tool is in hand; the space shown while "Pick in 3D" is ticked.
    fn derive(&self, state: &ToolState, _read: &ToolRead<'_>) -> Derived {
        let says = vec![note(Phrase::new(key!("tb-project-hint"))), note(Phrase::new(key!("opt-project-hint")))];
        let borrows = match state.lit(&self.in_space) {
            Lit::On => Borrows::View(ViewRequest::Space),
            Lit::Off => Borrows::Nothing,
        };
        // a projection laid says it follows the part, or that it is laid as plain geometry
        let done = match state.lit(&self.linked) {
            Lit::On => key!("sk-projected-hint"),
            Lit::Off => key!("sk-projected-plain-hint"),
        };
        Derived { says, borrows, said_done: Some(note(Phrase::new(done))), ..Derived::default() }
    }

    fn request(&self, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        let Some(sheet) = Sheet::open(read) else { return Draft::Waiting(Wanted::Slot(self.edges.clone())) };
        let source = match self.source_of(state, sheet) {
            Ok(source) => source,
            Err(wanted) => return Draft::Waiting(wanted),
        };
        let request = OpRequest::Sketch(SketchOp::Project(ProjectInto {
            sketch: sheet.rec().id,
            source,
            follow: self.follow(state),
            usage: self.usage(state),
        }));
        Draft::Ready(Product::Operation(Box::new(request)))
    }

    fn back(&self, state: &ToolState) -> Back {
        usual::release_every_pick(&self.spec, state)
    }

    fn after(&self, _state: &ToolState, _applied: &Made, _read: &ToolRead<'_>) -> After {
        After::PutDown
    }

    fn reopen(&self, target: &ReopenTarget, _read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        // a projection has no value to open again: the spec reopens nothing
        reopens_no_record(target)
    }
}

/// A tick of the tool set and the one line from (0, 0) to (40, 0) the edge along X lays.
fn switch_case(key: &SwitchKey, is: Lit) -> qymcad_tool::SwitchCase {
    qymcad_tool::SwitchCase {
        mode: None,
        switch: qymcad_tool::SwitchIs { key: key.clone(), is },
        outcome: ModeOutcome::Builds(Counted { points: 2, lines: 1, ..Counted::default() }.outcome()),
    }
}

/// The projection tool and its contract: the sketch on the top face of the 40 x 30 x 10 block, the edge along X
/// clicked: one line from (0, 0) to (40, 0), construction that follows the part, leaving no freedom. The face outline
/// brings the four edges of the top face in at once.
pub(super) fn project() -> Result<super::Built, KitFault> {
    let tool = ProjectTool::new()?;
    let face = ModeIs { group: tool.source.clone(), choice: tool.face_outline.clone() };
    let contract = ToolContract {
        taken: qymcad_tool::TakenBy::Command,
        fixtures: Vec::new(),
        items: Vec::new(),
        sequences: Vec::new(),
        reopened: Vec::new(),
        // the edge laid as plain geometry, or picked with the space shown: the same one line
        switches: vec![switch_case(&tool.linked, Lit::Off), switch_case(&tool.in_space, Lit::On)],
        tool: tool.spec.id.clone(),
        fixture: fixture("sketch-on-block-top")?,
        picks: vec![Aim::Edge(Point3 { x: 20.0, y: 0.0, z: 10.0 })],
        // the top the sketch lies on is its empty sheet there: a click on it is a miss
        wrong: vec![WrongAim { aim: Aim::Face(qymcad_tool::kit::BLOCK.top()), refused: RefusalKind::Missed }],
        typical: Vec::new(),
        words: Vec::new(),
        modes: vec![ModeCase {
            mode: face,
            outcome: ModeOutcome::Builds(Counted { points: 4, lines: 4, ..Counted::default() }.outcome()),
        }],
        result: Counted { points: 2, lines: 1, ..Counted::default() }.outcome(),
        node: None,
        undo: Some(builtin(key!("sk-project"))),
        undo_steps: 1,
        kernel_refusal: None,
        upstream: None,
        dependency: None,
        contexts: Vec::new(),
        curves: Vec::new(),
        budget: BUDGET,
        skips: Vec::new(),
    };
    Ok(super::Built::of(tool, contract))
}
