//! The dimension tool in hand: what a pick suits, the place of a point, the answers of the tool to the clicks and keys
//! of the frame, and the tool made.

use super::{
    After, Aim, BUDGET, Back, BoxKeyboard, ChoiceKey, Counted, Derived, DimPick, DimTool, Draft, EditingKind,
    FieldCase, FixtureCase, Follow, FrameHooks, Held, HitAnswer, KitFault, Laying, Lit, Made, Measuring, ModeCase,
    ModeIs, ModeOutcome, Moved, OverlayList, Phrase, Pick, Point2, Point3, PressAnswer, PressKey, Refusal, RefusalKind,
    ReopenTarget, Sheet, SketchReopen, Standing, SwitchCase, SwitchIs, Tool, ToolContract, ToolRead, ToolSpec,
    ToolStart, ToolState, WrongAim, as_a_dimension, builtin, dimension_draft, edge, edited, fixture, geometry,
    held_round, key, made, measured_default, offered, pick_not_taken, put_into, read_reference, reopened_dimension,
    start_in_sketch, steps, usual,
};

/// Whether a pick suits the dimension being laid.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Suits {
    /// It is taken.
    Yes,
    /// It is refused in words.
    No,
    /// It is taken for nothing.
    Ignored,
    /// It is passed over: nothing taken, nothing said.
    Nothing,
}

/// Where a pick that is a point of the sheet stands: a point of the sketch, or a place that is none; `None` for a
/// curve, an axis, an edge or a quadrant.
pub(super) fn point_place(sheet: Sheet<'_>, pick: &DimPick) -> Option<Point2> {
    match *pick {
        DimPick::Sheet(Held::Point(point)) => sheet.at(point),
        DimPick::Sheet(Held::Spot(at)) => Some(at),
        DimPick::Sheet(Held::Straight(_) | Held::Round(_) | Held::Oval(_) | Held::Spline(_) | Held::Middle(_))
        | DimPick::Edge(_)
        | DimPick::Made(_) => None,
    }
}

impl Tool for DimTool {
    fn hooks(&self) -> Option<&dyn FrameHooks> {
        Some(self)
    }

    // the box of a dimension takes the keyboard into its value each time it comes up, reopened by its label too
    //
    fn keyboard_at_box(&self) -> BoxKeyboard {
        BoxKeyboard::FirstField
    }

    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    fn start(&self, start: &ToolStart, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        start_in_sketch(&self.spec, start, read)
    }

    /// A click the dimension takes no second pick from - the line it measures itself, a line across it - puts its
    /// label where the click was, as a click on the empty sheet does. The click that puts the label sets the fact that
    /// shows its value ([`super::super::value::after_label`]).
    fn hit(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        let pick = &self.axis_pick(state, pick, read);
        let answer = usual::fill_by_wants(&self.spec, state, pick);
        let put = match self.suits(state, read, &answer) {
            Suits::Yes if put_into(&answer, &self.names.place).is_some() => match answer {
                HitAnswer::Fill(put) => put,
                other @ (HitAnswer::Toggle(_)
                | HitAnswer::Replace(_)
                | HitAnswer::Finish(_)
                | HitAnswer::Refuse(_)
                | HitAnswer::HandOver(_)
                | HitAnswer::Pass) => return other,
            },
            Suits::Yes => return answer,
            Suits::No => return HitAnswer::Refuse(pick_not_taken()),
            Suits::Nothing => return HitAnswer::Pass,
            Suits::Ignored => match self.placed(state, pick, read) {
                Some(put) => put,
                None => return HitAnswer::Pass,
            },
        };
        let mut next = state.clone();
        *next.slots.entry(put.slot).or_default().values_mut() = vec![put.value];
        next.facts.insert(self.names.put.clone());
        HitAnswer::Replace(Box::new(next))
    }

    fn pressed(&self, _state: &ToolState, _press: &PressKey, _read: &ToolRead<'_>) -> PressAnswer {
        PressAnswer::Pass
    }

    /// THE DIMENSION BEING PLACED FOLLOWS THE POINTER AS IT IS: its label stands where the pointer stands, never caught
    /// by the snaps of the line it measures, until a click puts it there or a pick of a second curve makes it a
    /// distance between them. Reported behaviour: the dimension followed the snapped pointer, the middle of its own line
    /// caught it, and it stuck on the line until a firm pull tore it off.
    fn pointer(&self, state: &ToolState, at: &Pick, read: &ToolRead<'_>) -> Follow {
        // a label put stays where it was put while its value is typed
        if state.facts.contains(&self.names.put) {
            return Follow::Nothing;
        }
        let at = &self.axis_pick(state, at, read);
        let answer = usual::fill_by_wants(&self.spec, state, at);
        if self.suits(state, read, &answer) == Suits::Yes && put_into(&answer, &self.names.second).is_some() {
            return Follow::Nothing;
        }
        let Some(put) = self.placed(state, at, read) else { return Follow::Nothing };
        let mut next = state.clone();
        *next.slots.entry(put.slot).or_default().values_mut() = vec![put.value];
        Follow::Moves(Box::new(Moved { state: next, ghost: OverlayList::default() }))
    }

    /// The value the dimension measures, and on the plate the hint of the released bar of a dimension tool.
    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let measuring = |laid| Measuring { value: &self.names.value, laid, conflict: self.conflict_words(state, read) };
        let mut derived = match self.laid(state, read) {
            Ok(Laying::Sheet(laid)) => measured_default(read, state, measuring(Some(&laid))),
            Ok(Laying::Made(on)) => {
                let number = Sheet::open(read).and_then(|sheet| geometry::measured(on.made.on(sheet), &on.laid.kind));
                offered(&self.names.value, number, Vec::new())
            }
            Ok(Laying::Edge(on)) => edge::measured_default(read, &self.keys(state), &on),
            Err(_) => measured_default(read, state, measuring(None)),
        };
        let step = self.step_words(state, read, Standing::of(&derived)).map(Phrase::new);
        derived.says = steps::plate(step, state, key!("opt-dim-hint"), derived.says);
        as_a_dimension(derived)
    }

    fn request(&self, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        if let Some(draft) = edited(&self.keys(state), state, read) {
            return draft;
        }
        match self.laid(state, read) {
            Ok(Laying::Sheet(laid)) => dimension_draft(state, read, &self.keys(state), Ok(laid)),
            Ok(Laying::Made(on)) => made::draft(state, read, &self.keys(state), &on),
            Ok(Laying::Edge(on)) => edge::draft(state, read, &self.keys(state), &on),
            Err(wanted) => Draft::Waiting(wanted),
        }
    }

    /// ESC: with the box of a label put, the label is let go and follows the pointer again, the value closed, nothing
    /// laid (a refused value and Esc leave the document as it was); with the label following the pointer, every pick is
    /// let go at once - the place follows the pointer and was refilled at each move, so letting go of one pick did
    /// nothing a person could see. Reported behaviour: Esc did nothing visible the first time.
    fn back(&self, state: &ToolState) -> Back {
        // a dimension reopened is left as it was
        if state.editing.kind() == EditingKind::Existing {
            return Back::Nothing;
        }
        if state.facts.contains(&self.names.put) {
            let mut next = state.clone();
            next.facts.remove(&self.names.put);
            next.slots.remove(&self.names.place);
            return Back::Replace(Box::new(next));
        }
        usual::release_every_pick(&self.spec, state)
    }

    fn after(&self, _state: &ToolState, _applied: &Made, _read: &ToolRead<'_>) -> After {
        After::PutDown
    }

    fn reopen(&self, target: &ReopenTarget, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let is_dimension = match target {
            ReopenTarget::SketchItem(item) => SketchReopen::of(*item, &read.doc) == Some(SketchReopen::Dimension),
            ReopenTarget::Node(_)
            | ReopenTarget::Joint(_)
            | ReopenTarget::Relation(_)
            | ReopenTarget::CompPattern(_)
            | ReopenTarget::Connector(_)
            | ReopenTarget::Mate(_) => false,
        };
        if !is_dimension {
            return Err(pick_not_taken());
        }
        let mut state = usual::reopen_from_values(&self.spec, target, &read.doc)?;
        read_reference(&mut state, &self.names.reference, read);
        // a round dimension shows its sign, set to the size it measures
        if let Some(held) = reopened_dimension(&state, read)
            && let Some(size) = held_round(held, read)
        {
            state.facts.insert(self.sign.round().clone());
            self.sign.set(&mut state, size);
        }
        // a gap between circles shows the switch of its edges
        if let Some(held) = reopened_dimension(&state, read) {
            self.gap.reopened(&mut state, held, read);
        }
        Ok(state)
    }
}

impl FrameHooks for DimTool {
    fn chose(&self, state: &ToolState, mode: &ModeIs, _read: &ToolRead<'_>) -> Option<ToolState> {
        self.sign.chose(state, mode, &self.names.value)
    }

    fn switched(&self, state: &ToolState, switch: &SwitchIs, read: &ToolRead<'_>) -> Option<ToolState> {
        self.gap.switched(state, switch, &self.names.value, read)
    }
}

/// The dimension tool and its contract: the bottom side of the 40 x 30 rectangle clicked, the label put below it, 40
/// typed; the rectangle takes the width typed. Reopened, the dimension takes 50 and the rectangle widens with it; laid
/// as a reference it holds nothing and the rectangle keeps its 40. The arc length and the edge distance refuse a line.
pub(in crate::measure) fn dim() -> Result<super::super::Built, KitFault> {
    let tool = DimTool::new()?;
    // the four turns of its sides, its centre on the middle, the dimension
    let width = Counted { points: 5, lines: 4, constraints: Some(7), ..Counted::default() }.outcome();
    let refused = || ModeOutcome::Refuses(RefusalKind::pick_not_taken());
    let mode = |choice: &ChoiceKey| ModeIs { group: tool.names.measures.clone(), choice: choice.clone() };
    // on the sketch seated on the top of the 40 x 30 x 10 block: the near edge of the top alone, projected as a line
    // that follows the body with its length laid on it as a reference; and the near and the far edge, both projected
    // in the one step, with the distance between them
    let block = fixture("sketch-on-block-top")?;
    let near = Aim::Edge(Point3 { x: 20.0, y: 0.0, z: 10.0 });
    let far = Aim::Edge(Point3 { x: 20.0, y: 30.0, z: 10.0 });
    let contract = ToolContract {
        taken: qymcad_tool::TakenBy::Command,
        fixtures: vec![
            FixtureCase {
                fixture: block.clone(),
                picks: vec![near.clone(), Aim::Sheet(Point2 { x: 20.0, y: -10.0 })],
                outcome: ModeOutcome::Builds(Counted { points: 2, lines: 1, ..Counted::default() }.outcome()),
                mode: None,
                setup: qymcad_tool::FixtureSetup::default(),
            },
            FixtureCase {
                fixture: block,
                picks: vec![near, far, Aim::Sheet(Point2 { x: -10.0, y: 15.0 })],
                outcome: ModeOutcome::Builds(Counted { points: 4, lines: 2, ..Counted::default() }.outcome()),
                mode: None,
                setup: qymcad_tool::FixtureSetup::default(),
            },
        ],
        items: Vec::new(),
        sequences: Vec::new(),
        reopened: vec![FieldCase { field: tool.names.value.clone(), typical: 50.0, outcome: width.clone() }],
        switches: vec![SwitchCase {
            mode: None,
            switch: SwitchIs { key: tool.names.reference.clone(), is: Lit::On },
            outcome: ModeOutcome::Builds(width.clone()),
        }],
        tool: tool.spec.id.clone(),
        fixture: fixture("rectangle-in-sketch")?,
        picks: vec![Aim::Sheet(Point2 { x: 20.0, y: 0.0 }), Aim::Sheet(Point2 { x: 20.0, y: -10.0 })],
        wrong: vec![WrongAim { aim: Aim::Sheet(Point2 { x: 100.0, y: 100.0 }), refused: RefusalKind::Missed }],
        typical: vec![FieldCase { field: tool.names.value.clone(), typical: 40.0, outcome: width.clone() }],
        words: Vec::new(),
        modes: vec![
            ModeCase { mode: mode(&tool.names.arc_length), outcome: refused() },
            ModeCase { mode: mode(&tool.names.edge_distance), outcome: refused() },
        ],
        result: width,
        node: None,
        undo: Some(builtin(key!("sk-dim"))),
        undo_steps: 1,
        kernel_refusal: None,
        upstream: None,
        dependency: None,
        contexts: Vec::new(),
        curves: Vec::new(),
        budget: BUDGET,
        skips: Vec::new(),
    };
    Ok(super::super::Built::of(tool, contract))
}
