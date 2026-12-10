//! THE CORNER FILLET of the sketch: a rounding by its radius, its chord, the length of its arc, or two distances - the
//! arc of an ellipse touching each side at its own distance from the corner. The one job owned here: the fillet tool,
//! its spec, hooks and contract.

use super::{
    ARC, Aim, AnyId, BY_ARC, BY_CHORD, BY_RADIUS, BY_TWO, Back, BoxKeyboard, Built, CHORD, CORNER_KEYBOARD, CORNERS,
    CROSSING_FIXTURE, ChoiceKey, CornerAt, CornerTool, Counted, CutOf, Draft, EditHooks, Editing, FILLET_BY, FIRST,
    FIRST_SIZE, FieldCase, FixtureCase, Follow, GroupPlace, HitAnswer, KitFault, ModeCase, ModeGroup, ModeIs, ModeKey,
    ModeOutcome, NameReach, Notice, OptionWords, OverlayList, Phrase, Pick, Point2, RADIUS, Refusal, ReopenTarget,
    Reopens, SECOND, Shown, Sides, SketchOp, SketchRec, SketchReopen, SketchSize, SketchTool, ToolRead, ToolSpec,
    ToolStart, ToolState, Wanted, at_corners, built, builtin, choice, common, corner_back, corner_contract, corner_hit,
    corner_inputs, corner_pointer, corner_readout, corner_says, corner_spec, corner_start, cut_on, field, fixture,
    hint_first, kept, key, named, rounding, size, sketch_draft, steer_of, steered, value,
};

/// The corner fillet.
pub(super) struct Fillet {
    spec: ToolSpec,
}

impl Fillet {
    /// The rounding the mode and its field give.
    pub(super) fn rounding(state: &ToolState) -> Result<CornerTool, Wanted> {
        let by = state.choice(&FILLET_BY);
        if by == Some(&BY_CHORD) {
            return value(state, &CHORD).map(|chord| CornerTool::FilletChord { chord });
        }
        if by == Some(&BY_TWO) {
            return Ok(CornerTool::FilletTwo { first: value(state, &FIRST)?, second: value(state, &SECOND)? });
        }
        if by == Some(&BY_ARC) {
            return value(state, &ARC).map(|length| CornerTool::FilletArc { length });
        }
        value(state, &RADIUS).map(|radius| CornerTool::Fillet { radius })
    }
}

impl EditHooks for Fillet {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    fn keyboard_at_box(&self) -> BoxKeyboard {
        CORNER_KEYBOARD
    }

    fn box_anew_on(&self) -> Vec<ModeKey> {
        vec![FILLET_BY]
    }

    fn back(&self, state: &ToolState) -> Back {
        corner_back(&self.spec, state)
    }

    /// Esc and Close take the set of lines with the tool, said once.
    fn cancelled(&self) -> Option<Notice> {
        Some(common::told(Phrase::new(key!("in-selection-cleared"))))
    }
    fn done(&self, state: &ToolState, sketch: &SketchRec, read: &ToolRead<'_>) -> Option<Notice> {
        super::super::kit::corners_done(&self.request(state, sketch, read))
    }

    fn hit(&self, state: &ToolState, pick: &Pick, sketch: &SketchRec) -> HitAnswer {
        corner_hit(&self.spec, state, pick, sketch, Sides::Same)
    }

    fn request(&self, state: &ToolState, sketch: &SketchRec, _read: &ToolRead<'_>) -> Draft {
        if let Editing::SketchItem(AnyId::Entity(corner)) = state.editing {
            return rounding::resized(state, CornerAt { sketch: sketch.id, corner });
        }
        let Some(corners) = steered(state.values(&CORNERS), sketch, steer_of(state), Sides::Same) else {
            return Draft::Waiting(Wanted::Slot(CORNERS));
        };
        match Fillet::rounding(state) {
            Ok(tool) => sketch_draft(SketchOp::Corner(cut_on(sketch, corners, tool))),
            Err(wanted) => Draft::Waiting(wanted),
        }
    }

    /// The arc of a rounded corner reopened by a double click on it ([`rounding::reopened`]).
    fn reopen(&self, target: &ReopenTarget, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        rounding::reopened(&self.spec, target, read)
    }

    fn says(&self, state: &ToolState, sketch: &SketchRec) -> Vec<Notice> {
        hint_first(state, key!("opt-fillet-hint"), corner_says(state, sketch, key!("sk-corner-set-n")))
    }

    fn readouts(&self, state: &ToolState, sketch: &SketchRec) -> Vec<OptionWords> {
        corner_readout(state, sketch, key!("sk-corner-set-n"))
    }

    fn start(&self, start: &ToolStart, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        Ok(corner_start(&self.spec, start, read, Sides::Same))
    }

    fn pointer(&self, state: &ToolState, at: &Pick, sketch: &SketchRec, read: &ToolRead<'_>) -> Follow {
        corner_pointer(state, at, sketch, read, CutOf { tool: &Fillet::rounding, sides: Sides::Same })
    }

    fn inputs(&self, state: &ToolState, sketch: &SketchRec, read: &ToolRead<'_>) -> OverlayList {
        corner_inputs(state, sketch, read, CutOf { tool: &Fillet::rounding, sides: Sides::Same })
    }
}

/// The corner fillet: one radius, chord, arc length or two distances for the set of corners picked.
pub(super) fn fillet() -> Result<Built, KitFault> {
    let mut spec = corner_spec(SketchTool::Corner)?;
    spec.modes = vec![ModeGroup {
        place: GroupPlace::Row,
        key: FILLET_BY,
        caption: None,
        choices: vec![
            choice(&BY_RADIUS, builtin(key!("opt-radius"))),
            choice(&BY_CHORD, builtin(key!("opt-fillet-chord"))),
            choice(&BY_ARC, builtin(key!("opt-fillet-arc-length"))),
            choice(&BY_TWO, builtin(key!("cmd-two-distances"))),
        ],
        default: BY_RADIUS,
        shown: Shown::Always,
    }];
    let by = |choice: ChoiceKey| ModeIs { group: FILLET_BY, choice };
    let every = NameReach::EveryLaid;
    let leg = size(SketchSize::ChamferLeg);
    let second = size(SketchSize::ChamferSecondLeg);
    spec.fields = vec![
        named(field(FIRST, key!("cmd-leg1"), leg, kept(FIRST_SIZE), at_corners(by(BY_TWO))), every),
        named(field(SECOND, key!("cmd-leg2"), second, kept(FIRST_SIZE), at_corners(by(BY_TWO))), every),
        named(
            field(
                RADIUS,
                key!("opt-radius"),
                size(SketchSize::FilletRadius),
                kept(FIRST_SIZE),
                at_corners(by(BY_RADIUS)),
            ),
            NameReach::EveryLaid,
        ),
        named(
            field(
                CHORD,
                key!("opt-fillet-chord"),
                size(SketchSize::FilletChord),
                kept(FIRST_SIZE),
                at_corners(by(BY_CHORD)),
            ),
            NameReach::EveryLaid,
        ),
        named(
            field(
                ARC,
                key!("opt-fillet-arc-length"),
                size(SketchSize::FilletArc),
                kept(FIRST_SIZE),
                at_corners(by(BY_ARC)),
            ),
            NameReach::EveryLaid,
        ),
    ];
    // the corner at the origin rounded 3 (a radius of 3, or a radius of 2.12 by a chord of 3, or of 1.91 by an arc of
    // 3): the two far ends, the corner kept as the point the sides are held by, the two ends of the arc and its
    // centre - six points, the two lines and the arc
    let rounded = Counted { points: 6, lines: 2, arcs: 1, circles: 0, ..Counted::default() }.outcome();
    spec.reopens = vec![Reopens::SketchItem(SketchReopen::Rounding)];
    let mut contract = corner_contract(&spec, key!("tool-fillet"), &rounded)?;
    contract.typical = vec![
        FieldCase { field: RADIUS, typical: FIRST_SIZE, outcome: rounded.clone() },
        FieldCase { field: CHORD, typical: FIRST_SIZE, outcome: rounded.clone() },
        FieldCase { field: ARC, typical: FIRST_SIZE, outcome: rounded.clone() },
    ];
    // by two distances of 3: the two far ends, the corner kept, the two ends of the arc and the centre and the two
    // ends of the axes of its ellipse - eight points, the two lines and the arc of the ellipse
    let stretched = Counted { points: 8, lines: 2, ellipses: 1, ..Counted::default() }.outcome();
    contract.typical.extend([
        FieldCase { field: FIRST, typical: FIRST_SIZE, outcome: stretched.clone() },
        FieldCase { field: SECOND, typical: FIRST_SIZE, outcome: stretched.clone() },
    ]);
    contract.modes = [BY_CHORD, BY_ARC]
        .into_iter()
        .map(|choice| ModeCase { mode: by(choice), outcome: ModeOutcome::Builds(rounded.clone()) })
        .chain(std::iter::once(ModeCase { mode: by(BY_TWO), outcome: ModeOutcome::Builds(stretched) }))
        .collect();
    // the two crossing lines picked: the corner follows the pointer, and the click at (5, 5) fixes it in the quarter
    // between (20, 0) and (0, 20); the pieces beyond the crossing go - the two far ends, the crossing kept as the sharp
    // corner, the two ends of the arc and its centre, as on the corner of a chain
    contract.fixtures = vec![FixtureCase {
        fixture: fixture(CROSSING_FIXTURE)?,
        picks: vec![Aim::Sheet(Point2 { x: 5.0, y: 5.0 })],
        outcome: ModeOutcome::Builds(rounded.clone()),
        mode: None,
        setup: qymcad_tool::FixtureSetup::default(),
    }];
    Ok(built(Fillet { spec }, contract))
}
