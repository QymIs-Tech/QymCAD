//! A piece made a part: one of the bodies a split or a cut-through left in a part becomes a part of its own, in the
//! same place, standing in the assembly that holds the part, under the name the person types for it. Offered by the
//! search and the menu of the canvas over a body; the piece selected before is taken at once and the box asks the
//! name, Enter makes the part. The name field starts on the name offered: the part the piece came from with "piece"
//! after it, said in the person's language. No command reopens the node of the new part, as in the released program:
//! the node reads the piece, and the split or the cut that made it is edited instead. The one job owned here: the
//! piece tool, its spec, hooks and contract.

use std::sync::Arc;

use qymcad_doc::{AnyId, BodyRef, FeatureCode, FeatureKind, PieceFeature, Refusal, RefusalPlace};
use qymcad_math::Point3;
use qymcad_ops::{FeatureOp, GivenName, OpRequest, PieceToPart};
use qymcad_phrase::{Phrase, key};
use qymcad_tool::{
    After, Apart, Back, BoxKeyboard, Condition, Derived, Draft, EditingKind, FieldAnchor, FieldDefault, FieldKey,
    FieldSpec, FieldValue, Follow, HitAnswer, Made, Naming, Offer, OpKind, Outcome, PartsOutcome, Pick, PressAnswer,
    PressKey, Product, ProductKind, RefusalKind, ReopenTarget, Shown, SlotKey, SlotValue, Tool, ToolContract, ToolRead,
    ToolSpec, ToolStart, ToolState, Upstream, UpstreamChange, Wanted, WordsCase, WordsOutcome, usual,
};

use super::{BUDGET, Built, Fixture, PIECE_TO_PART, body_slot, command_spec, empty_click, id};
use crate::common::BLOCK;
use crate::common::{PartFault, builtin, part_of, sketch_on};

/// The piece tool.
struct PieceTool {
    spec: ToolSpec,
    piece: SlotKey,
    name: FieldKey,
}

impl PieceTool {
    fn new() -> Result<PieceTool, PartFault> {
        let piece = SlotKey::new("piece")?;
        let name = FieldKey::new("name")?;
        let mut spec = command_spec(
            id(PIECE_TO_PART)?,
            crate::commands::head_of(PIECE_TO_PART)?,
            ProductKind::Operation(OpKind::Feature(FeatureCode::Piece)),
        );
        spec.slots = vec![body_slot(piece.clone(), key!("piece-part-pick"))];
        // The name is asked of a part made; the part a piece already became keeps its own, renamed in the tree.
        spec.fields = vec![FieldSpec {
            key: name.clone(),
            caption: builtin(key!("piece-part-name")),
            value: FieldValue::Words,
            default: FieldDefault::Derived,
            anchor: FieldAnchor::InBox,
            naming: Naming::Plain,
            shown: Shown::When(Condition::Editing(EditingKind::New)),
        }];
        // the released item asked the name beside the cursor and showed nothing of the part to come: the piece stands
        // where it stands, only its part changes
        spec.preview = qymcad_tool::PreviewKind::InputsOnly;
        Ok(PieceTool { spec, piece, name })
    }
}

/// Whether `body` is the only body its part shows.
fn only_body(read: &ToolRead<'_>, body: BodyRef) -> bool {
    part_of(read, body).is_some_and(|part| read.facts.bodies_shown(part) < 2)
}

impl Tool for PieceTool {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    // a command of the Part opens with the keyboard in its first field, once
    fn keyboard_at_box(&self) -> BoxKeyboard {
        BoxKeyboard::FirstFieldOnce
    }

    fn start(&self, start: &ToolStart, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let state = usual::start_from_selection(&self.spec, start);
        if state.values(&self.piece).iter().filter_map(SlotValue::body).any(|body| only_body(read, body)) {
            return Err(Refusal::said(Phrase::new(key!("piece-part-only-body")), RefusalPlace::Whole));
        }
        Ok(state)
    }

    /// A body that is the only one its part shows is refused: taking it would leave the part with no body. Reported by
    /// the review of the tools: the command was offered, and taken, on the one body of any part.
    fn hit(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        let answer = usual::fill_by_wants(&self.spec, state, pick);
        if let HitAnswer::Fill(put) | HitAnswer::Toggle(put) = &answer
            && let Some(body) = put.value.body()
            && only_body(read, body)
        {
            return HitAnswer::Refuse(Refusal::said(Phrase::new(key!("piece-part-only-body")), RefusalPlace::Whole));
        }
        answer
    }

    fn pressed(&self, _state: &ToolState, _press: &PressKey, _read: &ToolRead<'_>) -> PressAnswer {
        PressAnswer::Pass
    }

    fn pointer(&self, _state: &ToolState, _at: &Pick, _read: &ToolRead<'_>) -> Follow {
        Follow::Nothing
    }

    /// The name offered for the part a piece becomes: the name of the part the piece came from with "piece" after it
    /// (`piece-part-name-offered`), numbered when a component is shown by it already ([`Apart::FromComponents`]), as
    /// the old program numbered it; standing in the field until the person types. Only a part made is named here.
    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        if state.editing.kind() != EditingKind::New {
            return Derived::default();
        }
        let Some(from) =
            state.values(&self.piece).first().and_then(SlotValue::body).and_then(|body| part_of(read, body))
        else {
            return Derived::default();
        };
        let name = qymcad_doc::display_name_arg(&read.doc, AnyId::Component(from));
        let words = Phrase::new(key!("piece-part-name-offered")).with("name", name);
        Derived {
            offers: vec![Offer { field: self.name.clone(), words, apart: Apart::FromComponents }],
            ..Derived::default()
        }
    }

    /// The piece, the name typed and the assembly the part worked in stands in: the new part stands beside it. On the
    /// node of a part made from a piece, the node read from the piece now taken.
    fn request(&self, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        let inputs = match usual::inputs(&self.spec, state) {
            Ok(inputs) => inputs,
            Err(wanted) => return Draft::Waiting(wanted),
        };
        let Some(piece) = inputs.items(&self.piece).first().and_then(SlotValue::body) else {
            return Draft::Waiting(Wanted::Slot(self.piece.clone()));
        };
        if inputs.editing().kind() == EditingKind::Existing {
            return crate::common::node_draft(inputs, read, FeatureKind::Piece(PieceFeature { source: piece }));
        }
        let Some(name) = inputs.words(&self.name) else {
            return Draft::Waiting(Wanted::Field(self.name.clone()));
        };
        let name = GivenName::Typed(name.trim().to_owned());
        let part = crate::common::part_worked(read);
        let parent = read.doc.component(part).and_then(|part| part.parent).unwrap_or_else(|| read.doc.root());
        let request = OpRequest::Feature(FeatureOp::PieceToPart(PieceToPart { piece, parent, name }));
        Draft::Ready(Product::Operation(Box::new(request)))
    }

    fn back(&self, state: &ToolState) -> Back {
        usual::release_every_pick(&self.spec, state)
    }

    fn after(&self, _state: &ToolState, _applied: &Made, _read: &ToolRead<'_>) -> After {
        After::PutDown
    }

    /// No command reopens the node of a part made from a piece: the spec reopens nothing.
    fn reopen(&self, target: &ReopenTarget, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        usual::reopen_from_values(&self.spec, target, read)
    }
}

/// Two parts and nothing else of an assembly: what making the piece a part leaves.
fn two_parts() -> Outcome {
    Outcome::Parts(PartsOutcome {
        parts: 2,
        grounded: 0,
        joints: 0,
        assemblies: 0,
        mates: None,
        connectors: None,
        relations: None,
        source: None,
    })
}

/// Where the contract's downstream move clicks: the top of the upper piece, made a part, standing where it stood.
const UPPER_TOP: Point3 = BLOCK.top();

/// The contract: the upper of the two bodies the split left, selected before, made a part of its own under the name
/// typed: two parts. A name left empty or blank keeps the tool asking for it. The block widened upstream, the two
/// parts stay; a sketch laid on the new part's body follows it.
fn contract(tool: &PieceTool) -> Result<ToolContract, PartFault> {
    let asks = || WordsOutcome::Refused(RefusalKind::Said(builtin(key!("tool-wants-value"))));
    let words = |text: &str, outcome| WordsCase { field: tool.name.clone(), text: text.to_owned(), outcome };
    Ok(ToolContract {
        taken: qymcad_tool::TakenBy::Command,
        fixtures: Vec::new(),
        items: Vec::new(),
        sequences: Vec::new(),
        reopened: Vec::new(),
        switches: Vec::new(),
        tool: tool.spec.id.clone(),
        fixture: Fixture::PiecesUpperPicked.of()?,
        picks: Vec::new(),
        wrong: vec![empty_click()],
        typical: Vec::new(),
        words: vec![words("Upper piece", WordsOutcome::Takes(two_parts())), words("", asks()), words("   ", asks())],
        modes: Vec::new(),
        result: two_parts(),
        node: Some(FeatureCode::Piece),
        undo: Some(tool.spec.head.name.clone()),
        undo_steps: 1,
        kernel_refusal: None,
        upstream: Some(Upstream { change: UpstreamChange::SketchDimension { to: 50.0 }, outcome: two_parts() }),
        dependency: Some(sketch_on(UPPER_TOP)?.making(two_parts())),
        contexts: Vec::new(),
        curves: Vec::new(),
        budget: BUDGET,
        skips: Vec::new(),
    })
}

/// The piece tool and its contract.
pub(super) fn built() -> Result<Built, PartFault> {
    let tool = PieceTool::new()?;
    let contract = contract(&tool)?;
    Ok(Built { tool: Arc::new(tool), contract })
}
