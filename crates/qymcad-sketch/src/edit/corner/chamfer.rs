//! The corner chamfer: one leg for both curves, two legs, or a leg and an angle, for the set of corners picked, its
//! value carried from way to way and named on what it laid.

use super::{
    ANGLE, Back, BoxKeyboard, Built, CHAMFER_BY, CORNER_KEYBOARD, CORNERS, ChoiceKey, ChoicesLook, CornerTool, Counted,
    CutOf, Draft, EditHooks, FIRST, FIRST_ANGLE, FIRST_SIZE, FieldCase, FieldEntry, FieldKey, FieldOrigin, Follow,
    FrameHooks, HitAnswer, KitFault, LEG, LEG_ANGLE, ModeCase, ModeGroup, ModeIs, ModeKey, ModeOutcome, NameReach,
    Notice, OptionWords, OverlayList, Phrase, Pick, Refusal, SECOND, SIZE, SYMMETRIC, Shown, Sides, SketchOp,
    SketchRec, SketchSize, SketchTool, TWO_DISTANCES, ToolRead, ToolSpec, ToolStart, ToolState, ValueInput, Wanted,
    at_corners, built, builtin, choice, common, corner_back, corner_contract, corner_hit, corner_inputs,
    corner_pointer, corner_readout, corner_says, corner_spec, corner_start, cut_on, field, hint_first, kept, key,
    named, size, sketch_draft, steer_of, steered, usual, value,
};

/// The corner chamfer.
struct Chamfer {
    spec: ToolSpec,
}

impl Chamfer {
    /// The bevel the mode and its fields give.
    fn bevel(state: &ToolState) -> Result<CornerTool, Wanted> {
        let by = state.choice(&CHAMFER_BY);
        if by == Some(&LEG_ANGLE) {
            return Ok(CornerTool::ChamferAngle { leg: value(state, &LEG)?, angle: value(state, &ANGLE)? });
        }
        if by == Some(&TWO_DISTANCES) {
            return Ok(CornerTool::Chamfer { first: value(state, &FIRST)?, second: value(state, &SECOND)? });
        }
        let size = value(state, &SIZE)?;
        Ok(CornerTool::Chamfer { first: size.clone(), second: size })
    }
}

impl Chamfer {
    /// Whether the bevel of the mode has a first leg to lay on one curve or the other.
    fn sides(state: &ToolState) -> Sides {
        let by = state.choice(&CHAMFER_BY);
        if by == Some(&TWO_DISTANCES) || by == Some(&LEG_ANGLE) { Sides::FirstLeg } else { Sides::Same }
    }
}

/// The first field of each way of a chamfer: both legs alike, the first of two legs, the leg beside an angle.
const LEADING: [FieldKey; 3] = [SIZE, FIRST, LEG];

impl FrameHooks for Chamfer {
    /// ANOTHER WAY CHOSEN KEEPS THE FIRST VALUE TYPED AND SETS THE SECOND TO WHAT THE WAY MEANS: the released box had
    /// one first field for every way, its caption alone changed, so the number typed under one way reads under the next
    /// (`fields_now`), and its second value became the first leg again for two distances, 45 deg for a leg and an angle
    /// (`set_chamfer_mode`). Here each way has a first field of its own, and every way chosen writes the first value
    /// into all three; so the one value that stands apart is the one typed under the way left, and it is what the way
    /// chosen takes. The frame tells only a choice that changes the way.
    fn chose(&self, state: &ToolState, mode: &ModeIs, _read: &ToolRead<'_>) -> Option<ToolState> {
        if mode.group != CHAMFER_BY {
            return None;
        }
        let entries: Vec<&FieldEntry> = LEADING.iter().filter_map(|field| state.entry(field)).collect();
        // with every entry alike, the first stands for them all
        let apart = entries.iter().find(|entry| entries.iter().filter(|other| other.text == entry.text).count() == 1);
        let entry = (**apart.or(entries.first())?).clone();
        let mut next = state.clone();
        for field in &LEADING {
            let _replaced = next.fields.insert(field.clone(), entry.clone());
        }
        if mode.choice == TWO_DISTANCES {
            let _second = next.fields.insert(SECOND, entry);
        } else if mode.choice == LEG_ANGLE {
            let angle = FieldEntry::of_input(&ValueInput::Literal(FIRST_ANGLE), FieldOrigin::Default);
            let _angle = next.fields.insert(ANGLE, angle);
        }
        Some(next)
    }
}

impl EditHooks for Chamfer {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    fn keyboard_at_box(&self) -> BoxKeyboard {
        CORNER_KEYBOARD
    }

    fn box_anew_on(&self) -> Vec<ModeKey> {
        vec![CHAMFER_BY]
    }

    fn back(&self, state: &ToolState) -> Back {
        corner_back(&self.spec, state)
    }

    fn frame(&self) -> Option<&dyn FrameHooks> {
        Some(self)
    }

    /// Esc and Close take the set of lines with the tool, said once.
    fn cancelled(&self) -> Option<Notice> {
        Some(common::told(Phrase::new(key!("in-selection-cleared"))))
    }
    fn done(&self, state: &ToolState, sketch: &SketchRec, read: &ToolRead<'_>) -> Option<Notice> {
        super::super::kit::corners_done(&self.request(state, sketch, read))
    }

    fn hit(&self, state: &ToolState, pick: &Pick, sketch: &SketchRec) -> HitAnswer {
        corner_hit(&self.spec, state, pick, sketch, Chamfer::sides(state))
    }

    fn request(&self, state: &ToolState, sketch: &SketchRec, _read: &ToolRead<'_>) -> Draft {
        let Some(corners) = steered(state.values(&CORNERS), sketch, steer_of(state), Chamfer::sides(state)) else {
            return Draft::Waiting(Wanted::Slot(CORNERS));
        };
        match Chamfer::bevel(state) {
            Ok(tool) => sketch_draft(SketchOp::Corner(cut_on(sketch, corners, tool))),
            Err(wanted) => Draft::Waiting(wanted),
        }
    }

    fn says(&self, state: &ToolState, sketch: &SketchRec) -> Vec<Notice> {
        hint_first(state, key!("opt-chamfer-hint"), corner_says(state, sketch, key!("sk-corner-set-chamfer-n")))
    }

    fn readouts(&self, state: &ToolState, sketch: &SketchRec) -> Vec<OptionWords> {
        corner_readout(state, sketch, key!("sk-corner-set-chamfer-n"))
    }

    fn start(&self, start: &ToolStart, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let state = usual::start_from_selection(&self.spec, start);
        Ok(corner_start(&self.spec, start, read, Chamfer::sides(&state)))
    }

    fn pointer(&self, state: &ToolState, at: &Pick, sketch: &SketchRec, read: &ToolRead<'_>) -> Follow {
        corner_pointer(state, at, sketch, read, CutOf { tool: &Chamfer::bevel, sides: Chamfer::sides(state) })
    }

    fn inputs(&self, state: &ToolState, sketch: &SketchRec, read: &ToolRead<'_>) -> OverlayList {
        corner_inputs(state, sketch, read, CutOf { tool: &Chamfer::bevel, sides: Chamfer::sides(state) })
    }
}

/// The corner chamfer: one leg for both curves, two legs, or a leg and an angle, for the set of corners picked.
pub(super) fn chamfer() -> Result<Built, KitFault> {
    let mut spec = corner_spec(SketchTool::CornerChamfer)?;
    spec.modes = vec![ModeGroup {
        look: ChoicesLook::ByCount,
        key: CHAMFER_BY,
        caption: None,
        choices: vec![
            choice(&SYMMETRIC, builtin(key!("cmd-symmetric"))),
            choice(&TWO_DISTANCES, builtin(key!("cmd-two-distances"))),
            choice(&LEG_ANGLE, builtin(key!("cmd-leg-angle"))),
        ],
        default: SYMMETRIC,
        shown: Shown::Always,
    }];
    let by = |choice: ChoiceKey| ModeIs { group: CHAMFER_BY, choice };
    let leg = size(SketchSize::ChamferLeg);
    let both = size(SketchSize::ChamferEqualLegs);
    let second = size(SketchSize::ChamferSecondLeg);
    let every = NameReach::EveryLaid;
    // each way captions its first field as the released box did (`chamfer_d1_label`); each value names what it laid on
    // every corner of the set, the first named and the others reading it: equal legs both legs of each bevel, a value
    // of unequal legs its own leg or its angle of each
    spec.fields = vec![
        named(field(SIZE, key!("opt-chamfer-size"), both, kept(FIRST_SIZE), at_corners(by(SYMMETRIC))), every),
        named(field(FIRST, key!("cmd-leg1"), leg, kept(FIRST_SIZE), at_corners(by(TWO_DISTANCES))), every),
        named(field(SECOND, key!("cmd-leg2"), second, kept(FIRST_SIZE), at_corners(by(TWO_DISTANCES))), every),
        named(field(LEG, key!("cmd-chamfer-length"), leg, kept(FIRST_SIZE), at_corners(by(LEG_ANGLE))), every),
        named(
            field(
                ANGLE,
                key!("cmd-angle-deg"),
                size(SketchSize::ChamferAngle),
                kept(FIRST_ANGLE),
                at_corners(by(LEG_ANGLE)),
            ),
            every,
        ),
    ];
    // the corner at the origin cut by a line from (3, 0) to (0, 3): the two far ends, the corner kept, the two ends
    // of the bevel - five points, the two lines and the bevel; a leg of 3 at 45 deg is the same bevel
    let bevelled = Counted { points: 5, lines: 3, arcs: 0, circles: 0, ..Counted::default() }.outcome();
    let mut contract = corner_contract(&spec, key!("tool-chamfer"), &bevelled)?;
    contract.typical = vec![
        FieldCase { field: SIZE, typical: FIRST_SIZE, outcome: bevelled.clone() },
        FieldCase { field: FIRST, typical: FIRST_SIZE, outcome: bevelled.clone() },
        FieldCase { field: SECOND, typical: FIRST_SIZE, outcome: bevelled.clone() },
        FieldCase { field: LEG, typical: FIRST_SIZE, outcome: bevelled.clone() },
        FieldCase { field: ANGLE, typical: FIRST_ANGLE, outcome: bevelled.clone() },
    ];
    contract.modes = [TWO_DISTANCES, LEG_ANGLE]
        .into_iter()
        .map(|choice| ModeCase { mode: by(choice), outcome: ModeOutcome::Builds(bevelled.clone()) })
        .collect();
    Ok(built(Chamfer { spec }, contract))
}
