//! The projection into the sketch: the edges of a body clicked, or the whole outline of the face the sketch sits on,
//! laid as curves that follow the body through every rebuild. The face outline is the outline of the sketch's own
//! face: on a sketch that sits on a plane it waits and says that it works on a face only, and a face clicked is
//! refused with the same words.

use qymcad_doc::{BodyRef, EntityUse, Picked, ProjectionFollow, Refusal, SketchPlane, TopoKind, TopoRef};
use qymcad_math::Point3;
use qymcad_ops::{EdgeRef, FaceRef, OpRequest, ProjSource, ProjectInto, SketchOp};
use qymcad_phrase::{Phrase, key};
use qymcad_pick::{PickScope, PlaceKind, WantKind, Wants};
use qymcad_tool::ChoicesLook;
use qymcad_tool::{
    After, AfterApply, Aim, Back, BoxLayout, BoxPlace, ChoiceKey, Condition, Derived, Draft, Ends, Flow, Follow,
    HitAnswer, Made, ModeCase, ModeChoice, ModeGroup, ModeIs, ModeKey, ModeOutcome, Need, OpKind, Pick, PressAnswer,
    PressKey, PreviewKind, Product, ProductKind, RefusalKind, Remember, ReopenTarget, Reset, Shown, SlotKey, SlotSpec,
    SlotValue, Takes, TakesBefore, Tool, ToolContract, ToolRead, ToolSpec, ToolStart, ToolState, Wanted, WrongAim,
    usual,
};

use super::shared::{Sheet, builtin, note};
use crate::commands::head;
use crate::common::reopens_no_record;
use crate::common::{BUDGET, Counted, fixture, named, open_sketch, said, tool_id};
use crate::names::SketchTool;
use qymcad_tool::kit::KitFault;

/// The projection tool.
pub(super) struct ProjectTool {
    spec: ToolSpec,
    source: ModeKey,
    face_outline: ChoiceKey,
    edges: SlotKey,
    face: SlotKey,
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
        let shown_in =
            |choice: &ChoiceKey| Shown::When(Condition::Mode(ModeIs { group: source.clone(), choice: choice.clone() }));
        let any_visible = |kind| Wants { kinds: vec![kind], scope: PickScope::AnyVisible };
        let spec = ToolSpec {
            id: tool_id(SketchTool::Project)?,
            head: head(SketchTool::Project)?,
            flow: Flow::Command,
            modes: vec![ModeGroup {
                look: ChoicesLook::ByCount,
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
            switches: Vec::new(),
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
                    before: TakesBefore::FromSelection,
                    reset: Reset::Offered,
                    shown: shown_in(&edge),
                    picks: Shown::Always,
                },
                SlotSpec {
                    key: face.clone(),
                    ask: builtin(key!("sk-face-outline-only")),
                    readout: builtin(key!("opt-selected-n")),
                    // a click anywhere on the sheet: the face is the one the sketch stands on, whatever is under it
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
            remembers: Remember::Nothing,
            box_place: BoxPlace::ViewCorner,
            // the edges picked are lit; nothing is laid before Apply
            preview: PreviewKind::InputsOnly,
            layout: BoxLayout::default(),
        };
        Ok(ProjectTool { spec, source, face_outline, edges, face })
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
            let pick = Picked { name: sub.name(), seen: None };
            match bodies.iter_mut().find(|held| held.body == sub.body()) {
                Some(held) => held.picks.push(pick),
                None => bodies.push(BodyEdges { body: sub.body(), picks: vec![pick] }),
            }
        }
        bodies.into_iter().map(|held| EdgeRef { body: held.body, edges: TopoRef::picks(held.picks) }).collect()
    }

    /// What is projected, or what it waits for.
    fn source_of(&self, state: &ToolState, sheet: Sheet<'_>) -> Result<ProjSource, Wanted> {
        if self.outlines(state) {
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
        open_sketch(read)?;
        Ok(usual::start_from_selection(&self.spec, start))
    }

    /// In "face contour" a click projects the contour of the face the sketch stands on, as the released tool did on the
    /// click; a sketch on no face is refused with why. Reported behaviour: every click was refused, even on the face,
    /// and only Enter laid the contour.
    fn hit(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        if self.outlines(state) {
            let on_a_face =
                Sheet::open(read).is_some_and(|sheet| matches!(sheet.rec().plane, SketchPlane::Face { .. }));
            return if on_a_face { HitAnswer::Finish(Box::new(state.clone())) } else { HitAnswer::Refuse(face_only()) };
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

    /// The hint on the plate while the tool is in hand, the words the released status line held from the take.
    fn derive(&self, _state: &ToolState, _read: &ToolRead<'_>) -> Derived {
        let says = vec![note(Phrase::new(key!("tb-project-hint"))), note(Phrase::new(key!("opt-project-hint")))];
        // an edge laid says it is driven and follows the part
        Derived { says, said_done: Some(note(Phrase::new(key!("sk-projected-hint")))), ..Derived::default() }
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
            follow: ProjectionFollow::Associative,
            usage: EntityUse::Geometry,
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

/// The projection tool and its contract: the sketch on the top face of the 40 x 30 x 10 block, the edge along X
/// clicked: one line from (0, 0) to (40, 0), driven by the part, leaving no freedom. The face outline brings the four
/// edges of the top face in at once.
pub(super) fn project() -> Result<super::Built, KitFault> {
    let tool = ProjectTool::new()?;
    let face = ModeIs { group: tool.source.clone(), choice: tool.face_outline.clone() };
    let contract = ToolContract {
        taken: qymcad_tool::TakenBy::Command,
        fixtures: Vec::new(),
        items: Vec::new(),
        sequences: Vec::new(),
        reopened: Vec::new(),
        switches: Vec::new(),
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
