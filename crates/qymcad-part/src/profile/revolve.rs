//! The revolution: regions of a sketch turned about an axis - an axis of the sketch, a line of it (a centreline), a
//! datum axis, or an axis taken off a body (a straight or round edge, a round face, two vertices) - added to the body,
//! cut out of it or intersected with it. The one job owned here: the revolution's spec, its hooks, its reopen and its
//! contract.

use std::f64::consts::PI;

use qymcad_doc::{
    AnyId, Axis2, Axis3, FeatureCode, FeatureField, FeatureKind, Id, ItemRef, Refusal, RevolveAxis, RevolveFeature,
    SketchRec, Turn, Value, Way,
};
use qymcad_math::{Point2, Point3};
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_pick::{AxisRef, PickScope, SheetAxis, SketchHit, SketchKind, WantKind};
use qymcad_select::Picked;
use qymcad_tool::{
    Aim, ChoiceKey, Condition, CurveCase, CurveKind, Derived, Draft, FieldCase, FieldKey, HitAnswer, IconId, IconRef,
    ItemGlyph, Lit, ModeCase, ModeGroup, ModeIs, ModeKey, ModeOutcome, Need, OpField, OpKind, OptionOf, OptionWords,
    Pick, ProductKind, RefusalKind, ReopenTarget, Reopens, Reset, RowKind, SheetPoint, Shown, SlotFill, SlotKey,
    SlotSpec, SlotValue, SwitchIs, SwitchKey, SwitchLook, SwitchSpec, Takes, TakesBefore, ToolContract, ToolHead,
    ToolRead, ToolSpec, ToolStart, ToolState, Upstream, UpstreamChange, Wanted, WrongAim, usual,
};

use super::REVOLVE;
use super::frame::{
    BUDGET, Combines, Corners, Framed, Hooks, NOWHERE, Size, SlotWords, body, choice, command_spec, field, fixture,
    modes, slot,
};
use super::regions::{Asks, FaceRegions, Held, Regions};
use crate::common::{
    AxisRead, PartFault, article, axis_hit, bench, body_axis, builtin, captioned, edited_kind, follows_unchanged,
    part_worked, sketch_on, tool_id,
};
use qymcad_tool::FrameHooks;

/// The keys of the revolution's spec.
#[derive(Clone, Debug)]
pub(super) struct Keys {
    regions: Regions,
    axis: SlotKey,
    /// The switch the axis is picked by: a click takes the axis only while it is on.
    pick_axis: SwitchKey,
    combines: Combines,
    way: ModeKey,
    one_side: ChoiceKey,
    symmetric: ChoiceKey,
    angle: FieldKey,
    /// The axis of the sketch's own plane turned about while no other is taken, and its two choices.
    sheet_axis: ModeKey,
    first_axis: ChoiceKey,
    second_axis: ChoiceKey,
}

impl Keys {
    fn new() -> Result<Keys, PartFault> {
        Ok(Keys {
            regions: Regions::new()?,
            axis: SlotKey::new("axis")?,
            pick_axis: SwitchKey::new("pick-axis")?,
            combines: Combines::new()?,
            way: ModeKey::new("way")?,
            one_side: ChoiceKey::new("one-side")?,
            symmetric: ChoiceKey::new("symmetric")?,
            angle: FieldKey::new("angle")?,
            sheet_axis: ModeKey::new("sheet-axis")?,
            first_axis: ChoiceKey::new("first-axis")?,
            second_axis: ChoiceKey::new("second-axis")?,
        })
    }
}

/// The revolution tool.
pub(super) fn tool() -> Result<Framed<Keys>, PartFault> {
    let keys = Keys::new()?;
    Ok(Framed { spec: spec(&keys)?, hooks: keys })
}

/// The spec: the sketch and its regions (the region picker one press away), then the axis - one of the two axes of the
/// sketch's own plane chosen in the group "Axis" when none is picked; an axis of the sheet, a line of the sketch, a
/// datum axis, an edge or a round face of a body of the part, or two of its vertices one after the other; how it meets
/// the body, to one side or about the plane; the angle at the geometry, a whole turn by default, its sign the way it
/// turns to one side (no flip: a negative angle turns the other way).
fn spec(keys: &Keys) -> Result<ToolSpec, PartFault> {
    let head = ToolHead {
        name: builtin(key!("cmd-revolve")),
        icon: IconRef::Builtin(IconId::PartRevolve),
        help: article("part/02-revolve")?,
    };
    let mut slots = keys
        .regions
        .slots(Asks { sketch: key!("msg-pick-sketch-first"), regions: key!("msg-pick-a-contour") }, FaceRegions::Left);
    let mut axis = SlotSpec {
        rows: vec![RowKind::Axis],
        takes: Takes::Many { max: Some(2) },
        need: Need::Optional,
        before: TakesBefore::Never,
        reset: Reset::Offered,
        ..slot(
            keys.axis.clone(),
            SlotWords { ask: key!("cmd-pick-axis-hint"), readout: key!("opt-selected-n") },
            vec![
                WantKind::Sketch(SketchKind::Axis),
                WantKind::Sketch(SketchKind::Curve),
                WantKind::Axis,
                WantKind::Edge,
                WantKind::AnyVertex,
            ],
        )
    };
    // an edge of another part is seen by the pick and judged by the hit: taken in context, else refused in words
    axis.wants.scope = PickScope::AnyVisible;
    // the axis is asked for by its switch, as the released bar asked for it by "Pick an axis": with it off a click on
    // the rim of a contour takes the contour, not its line; an axis taken stands on the bar, its cross to let it go
    let picking = Condition::Switch(SwitchIs { key: keys.pick_axis.clone(), is: Lit::On });
    axis.shown = Shown::When(Condition::Any(vec![picking.clone(), Condition::Filled(keys.axis.clone())]));
    // a click lands in it only while asked for: an axis held and the switch let go, a click on a rim takes the contour
    axis.picks = Shown::When(picking);
    slots.push(axis);
    let pick_axis = SwitchSpec {
        look: SwitchLook::Pressed(ItemGlyph::Aim),
        key: keys.pick_axis.clone(),
        word: builtin(key!("cmd-pick-axis-3d")),
        default: Lit::Off,
        shown: Shown::Always,
        hint: Some(builtin(key!("cmd-pick-axis-hint"))),
    };
    let angle = OpField::Feature { kind: FeatureCode::Revolve, field: FeatureField::Angle };
    Ok(ToolSpec {
        modes: vec![
            keys.combines.modes(),
            // the two axes of the sketch's own plane while no other axis is taken, named by the world axes they lie
            // along (`Keys::derive`), as the released bar offered them
            ModeGroup {
                shown: Shown::When(Condition::Empty(keys.axis.clone())),
                ..captioned(
                    key!("cmd-axis"),
                    modes(
                        &keys.sheet_axis,
                        &keys.first_axis,
                        vec![
                            choice(&keys.first_axis, builtin(Axis3::X.word())),
                            choice(&keys.second_axis, builtin(Axis3::Y.word())),
                        ],
                    ),
                )
            },
            captioned(
                key!("cmd-angle"),
                modes(
                    &keys.way,
                    &keys.one_side,
                    vec![
                        choice(&keys.one_side, builtin(key!("cmd-one-side"))),
                        choice(&keys.symmetric, builtin(key!("cmd-symmetric"))),
                    ],
                ),
            ),
        ],
        slots,
        switches: vec![pick_axis],
        fields: vec![field(keys.angle.clone(), key!("f-angle"), angle, 360.0)],
        reopens: vec![Reopens::Node(FeatureCode::Revolve)],
        ..command_spec(
            tool_id(&bench()?, REVOLVE)?,
            head,
            ProductKind::Operation(OpKind::Feature(FeatureCode::Revolve)),
        )
    })
}

/// What the axis slot holds, read as the axis a revolution stores.
enum AxisHeld {
    /// An axis.
    Axis(RevolveAxis),
    /// One vertex of a body: the second is wanted.
    Waits,
    /// Nothing.
    Nothing,
}

impl Keys {
    /// The axis a value of the sheet or of a datum names: an axis of the sheet, a line, a datum axis.
    fn sheet_axis(value: &SlotValue) -> Option<RevolveAxis> {
        match value {
            SlotValue::Sheet(SheetPoint { sketch: _, at: _, on: Some(SketchHit::Axis(axis)) }) => {
                Some(RevolveAxis::Sketch(match axis {
                    SheetAxis::X => Axis2::X,
                    SheetAxis::Y => Axis2::Y,
                }))
            }
            // A line clicked comes with the place on it the click stood at; a line selected before, as the line.
            SlotValue::Item(Picked { item: ItemRef::Record(AnyId::Entity(line)), sub: _ })
            | SlotValue::Sheet(SheetPoint { sketch: _, at: _, on: Some(SketchHit::Curve { curve: line, at: _ }) }) => {
                Some(RevolveAxis::Line(*line))
            }
            SlotValue::Item(Picked { item: ItemRef::Record(AnyId::Axis(axis)), sub: _ })
            | SlotValue::Axis(AxisRef::Datum(axis)) => Some(RevolveAxis::Datum(*axis)),
            SlotValue::Item(_)
            | SlotValue::Axis(AxisRef::Edge(_) | AxisRef::FaceAxis(_))
            | SlotValue::Plane(_)
            | SlotValue::Space(_)
            | SlotValue::Sheet(_) => None,
        }
    }

    /// The axis the slot holds: an axis of the sheet or a datum, else one taken off a body.
    fn axis_held(&self, state: &ToolState, read: &ToolRead<'_>) -> AxisHeld {
        let values = state.values(&self.axis);
        if let Some(axis) = values.iter().find_map(Keys::sheet_axis) {
            return AxisHeld::Axis(axis);
        }
        match body_axis(values, read) {
            AxisRead::Body(on) => AxisHeld::Axis(RevolveAxis::Body(on)),
            AxisRead::Waits => AxisHeld::Waits,
            AxisRead::Nothing => AxisHeld::Nothing,
        }
    }

    /// The axis stored by the revolution reopened, when it is one taken off a body: kept when the slot holds no axis,
    /// so Enter unchanged does not turn the shape about another axis.
    fn stored_body_axis(state: &ToolState, read: &ToolRead<'_>) -> Option<RevolveAxis> {
        match edited_kind(state, read) {
            Some(FeatureKind::Revolve(RevolveFeature { axis: axis @ RevolveAxis::Body(_), .. })) => Some(axis.clone()),
            Some(_) | None => None,
        }
    }

    /// The axis of the sketch's own plane chosen for the turn while no other is taken.
    fn sheet_axis_of(&self, state: &ToolState) -> Axis2 {
        if state.choice(&self.sheet_axis) == Some(&self.second_axis) { Axis2::Y } else { Axis2::X }
    }

    /// The values of the axis slot that hold an axis of a record: an axis taken off a body comes back on the body the
    /// record names, built or not.
    fn axis_values(axis: &RevolveAxis, sketch: Option<Id<SketchRec>>) -> Vec<SlotValue> {
        match axis {
            RevolveAxis::Sketch(axis) => sketch
                .map(|sketch| {
                    let on = Some(SketchHit::Axis(match axis {
                        Axis2::X => SheetAxis::X,
                        Axis2::Y => SheetAxis::Y,
                    }));
                    SlotValue::Sheet(SheetPoint { sketch, at: Point2::ORIGIN, on })
                })
                .into_iter()
                .collect(),
            RevolveAxis::Line(line) => vec![SlotValue::Item(Picked::whole(ItemRef::Record(AnyId::Entity(*line))))],
            RevolveAxis::Datum(axis) => vec![SlotValue::Axis(AxisRef::Datum(*axis))],
            RevolveAxis::Body(on) => usual::axis_values(on),
        }
    }
}

impl Hooks for Keys {
    fn start(&self, spec: &ToolSpec, start: &ToolStart, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let state = usual::start_from_selection(spec, start);
        let state = crate::common::kept_axis_picks(state, &self.axis, read, Some(part_worked(read)));
        Ok(self.regions.start(state, read.doc))
    }

    /// An edge of another part is taken while the person designs in context ([`crate::common::foreign_axis_pick`]); a
    /// face or a vertex of another part, or an edge outside it, is refused in words. Two vertices one after the other
    /// make the axis through them.
    fn hit(&self, spec: &ToolSpec, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        let answer = self.regions.hit(spec, state, pick, read);
        let (HitAnswer::Fill(put) | HitAnswer::Toggle(put)) = &answer else { return answer };
        if put.slot != self.axis {
            return answer;
        }
        if let Some(refusal) = crate::common::foreign_axis_pick(&put.value, read, Some(part_worked(read))) {
            return HitAnswer::Refuse(refusal);
        }
        // the axis taken lets its switch go, as the released pick of an axis ended with the pick; the first of two
        // vertices keeps it on for the second
        match axis_hit(state, &self.axis, answer) {
            HitAnswer::Replace(mut next) => {
                if let AxisHeld::Axis(_) = self.axis_held(&next, read) {
                    next.switches.insert(self.pick_axis.clone(), Lit::Off);
                }
                HitAnswer::Replace(next)
            }
            other @ (HitAnswer::Pass
            | HitAnswer::Fill(_)
            | HitAnswer::Toggle(_)
            | HitAnswer::Finish(_)
            | HitAnswer::Refuse(_)
            | HitAnswer::HandOver(_)) => other,
        }
    }

    fn request(&self, spec: &ToolSpec, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        let inputs = match usual::inputs(spec, state) {
            Ok(inputs) => inputs,
            Err(wanted) => return Draft::Waiting(wanted),
        };
        let axis = match self.axis_held(state, read) {
            AxisHeld::Axis(axis) => axis,
            AxisHeld::Waits => return Draft::Waiting(Wanted::Slot(self.axis.clone())),
            AxisHeld::Nothing => {
                Keys::stored_body_axis(state, read).unwrap_or(RevolveAxis::Sketch(self.sheet_axis_of(state)))
            }
        };
        let way = if inputs.choice(&self.way) == Some(&self.symmetric) { Way::BothWays } else { Way::OneWay };
        let combine = self.combines.combine(inputs.choice(&self.combines.group));
        let angle = inputs.value(&self.angle).unwrap_or_else(|| Value::literal(0.0));
        let kind = FeatureKind::Revolve(RevolveFeature {
            profiles: self.regions.contours(state),
            axis,
            turn: Turn { angle, way },
            combine,
        });
        crate::common::node_draft(inputs, read, kind)
    }

    fn reopen(&self, spec: &ToolSpec, target: &ReopenTarget, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let mut state = usual::reopen_from_values(spec, target, &read.doc)?;
        let ReopenTarget::Node(node) = target else { return Ok(state) };
        let Some(record) = read.doc.node(*node) else { return Ok(state) };
        let FeatureKind::Revolve(revolve) = &record.kind else { return Ok(state) };
        self.regions.put_back(&mut state, Held { contours: &revolve.profiles, faces: &[] }, read.doc);
        let values = Keys::axis_values(&revolve.axis, self.regions.sketch_of(&state));
        state.slots.insert(self.axis.clone(), SlotFill { values });
        state.modes.insert(self.combines.group.clone(), self.combines.choice(revolve.combine).clone());
        let way = if revolve.turn.way == Way::BothWays { &self.symmetric } else { &self.one_side };
        state.modes.insert(self.way.clone(), way.clone());
        // the group of the sheet's axes reads the axis turned about, so letting go of the axis held keeps it
        let sheet = if revolve.axis == RevolveAxis::Sketch(Axis2::Y) { &self.second_axis } else { &self.first_axis };
        state.modes.insert(self.sheet_axis.clone(), sheet.clone());
        Ok(state)
    }

    /// The sheet of the sketch shown flat while its regions are picked; the two axes of the sketch's own plane named by
    /// the world axes they lie along, each saying it is turned about: on the front plane XZ the second is "Z", where
    /// calling it Y hid the axis a person came looking for.
    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let plane = self.regions.sketch_of(state).and_then(|sketch| read.facts.sketch_plane(sketch));
        let named = |choice: &ChoiceKey, own: Axis3, along: Option<qymcad_math::Unit3>| {
            let axis = along.and_then(Axis3::along).unwrap_or(own);
            OptionWords {
                of: OptionOf::Choice(ModeIs { group: self.sheet_axis.clone(), choice: choice.clone() }),
                word: Phrase::new(axis.word()),
                hint: Some(
                    Phrase::new(key!("cmd-revolve-about-axis"))
                        .with("axis", Arg::Phrase(Box::new(Phrase::new(axis.word())))),
                ),
            }
        };
        let mut words = vec![
            named(&self.first_axis, Axis3::X, plane.map(|plane| plane.x)),
            named(&self.second_axis, Axis3::Y, plane.map(|plane| plane.y)),
        ];
        // the axis taken named on the bar, as the released bar said "Axis: name": a line of the sketch is its
        // centreline, a datum axis its name
        let axis = state.values(&self.axis).first().and_then(|value| match value {
            SlotValue::Item(Picked { item: ItemRef::Record(AnyId::Entity(_)), sub: None }) => {
                Some(Arg::Phrase(Box::new(Phrase::new(key!("cmd-sketch-centreline")))))
            }
            other @ (SlotValue::Item(_)
            | SlotValue::Plane(_)
            | SlotValue::Axis(_)
            | SlotValue::Space(_)
            | SlotValue::Sheet(_)) => usual::value_words(&read.doc, other),
        });
        let naming = usual::SlotNaming { slot: self.axis.clone(), words: key!("cmd-axis-is"), arg: "what" };
        words.extend(usual::slot_readout(state, &naming, axis));
        // the reset of the axis taken names the two axes of the sketch it goes back to, "X/Y", as the released bar
        if !state.values(&self.axis).is_empty() {
            let pair = |choice: &ChoiceKey| {
                let of = OptionOf::Choice(ModeIs { group: self.sheet_axis.clone(), choice: choice.clone() });
                words.iter().find(|w| w.of == of).map(|w| Arg::Phrase(Box::new(w.word.clone())))
            };
            if let Some(first) = pair(&self.first_axis)
                && let Some(second) = pair(&self.second_axis)
            {
                words.push(OptionWords {
                    of: OptionOf::Reset(self.axis.clone()),
                    word: Phrase::new(key!("cmd-axis-pair")).with("first", first).with("second", second),
                    hint: Some(Phrase::new(key!("cmd-reset-axis-sketch"))),
                });
            }
        }
        Derived { borrows: self.regions.borrows(state), words, ..Derived::default() }
    }

    fn frame(&self) -> Option<&dyn FrameHooks> {
        Some(self)
    }
}

impl FrameHooks for Keys {
    /// The switch let go with one of two vertices held lets that vertex go: the axis waits for no click once its switch
    /// is off.
    fn switched(&self, state: &ToolState, switch: &SwitchIs, read: &ToolRead<'_>) -> Option<ToolState> {
        if switch.key != self.pick_axis || switch.is != Lit::Off {
            return None;
        }
        let AxisHeld::Waits = self.axis_held(state, read) else { return None };
        let mut next = state.clone();
        next.slots.remove(&self.axis);
        Some(next)
    }

    fn forward(&self, state: &ToolState) -> Option<ToolState> {
        self.regions.forward(state)
    }

    fn missed(&self, state: &ToolState) -> Option<Refusal> {
        self.regions.missed(state)
    }
}

/// A whole turn of the fixture's rectangle (40 along X, 30 along Y from the origin) about the sketch's X axis: a
/// cylinder of radius 30, `length` long - its side, its two ends; the two circles and the seam.
fn turned(length: f64) -> qymcad_tool::Outcome {
    body(
        Size { volume: PI * 900.0 * length, faces: 3, edges: 3 },
        Corners { low: Point3 { x: 0.0, y: -30.0, z: -30.0 }, high: Point3 { x: length, y: 30.0, z: 30.0 } },
    )
}

/// A whole turn of the fixture's rectangle about the sketch's Y axis: a cylinder of radius 40, 30 high along Y - its
/// side, its two ends; the two circles and the seam.
fn turned_about_y() -> qymcad_tool::Outcome {
    body(
        Size { volume: PI * 1600.0 * 30.0, faces: 3, edges: 3 },
        Corners { low: Point3 { x: -40.0, y: 0.0, z: -40.0 }, high: Point3 { x: 40.0, y: 30.0, z: 40.0 } },
    )
}

/// A quarter turn of the fixture's rectangle about the sketch's X axis, the positive way (+Y towards +Z): a quarter
/// of the cylinder of radius 30 and length 40, 9000 pi mm^3. Its faces are the quarter of the side, its two quarter
/// discs at x = 0 and x = 40, and the rectangle at its start (on XY) and at its end (on XZ); its edges the two arcs,
/// the axis the two rectangles share, their two far sides and their four sides along the ends.
fn quarter() -> qymcad_tool::Outcome {
    body(
        Size { volume: PI * 900.0 * 40.0 / 4.0, faces: 5, edges: 9 },
        Corners { low: Point3::ORIGIN, high: Point3 { x: 40.0, y: 30.0, z: 30.0 } },
    )
}

/// A quarter turn of the fixture's rectangle about the sketch's X axis the negative way (+Y towards -Z): the
/// quarter of [`quarter`] mirrored below the base plane XY.
fn quarter_back() -> qymcad_tool::Outcome {
    body(
        Size { volume: PI * 900.0 * 40.0 / 4.0, faces: 5, edges: 9 },
        Corners { low: Point3 { x: 0.0, y: 0.0, z: -30.0 }, high: Point3 { x: 40.0, y: 30.0, z: 0.0 } },
    )
}

/// A point of the end of the turned shape at x = 40, inside the whole disc and inside the quarter disc a quarter turn
/// leaves: where the contract lays a sketch downstream.
const END_DISC: Point3 = Point3 { x: 40.0, y: 10.0, z: 10.0 };

/// The contract: the rectangle of the fixture's sketch turned a whole turn about the sketch's X axis; a click on
/// nothing refused; a cut or an intersection with no body refused; a whole turn the same about the plane; a quarter
/// turn typed negative turns the other way; the sheet's first axis chosen turns about X, the second about Y;
/// the angle typed as a quarter turn on the revolution reopened makes a quarter of the cylinder, and a sketch laid on
/// it follows that change; the sketch's first dimension set to 50 makes the cylinder longer.
pub(super) fn contract(keys: &Keys) -> Result<ToolContract, PartFault> {
    let reopened = vec![FieldCase { field: keys.angle.clone(), typical: 90.0, outcome: quarter() }];
    let mut modes = keys.combines.cases(&turned(40.0));
    modes.push(ModeCase {
        mode: ModeIs { group: keys.way.clone(), choice: keys.symmetric.clone() },
        outcome: ModeOutcome::Builds(turned(40.0)),
    });
    // the sketch's own axes, the first its X, the second its Y
    modes.push(ModeCase {
        mode: ModeIs { group: keys.sheet_axis.clone(), choice: keys.first_axis.clone() },
        outcome: ModeOutcome::Builds(turned(40.0)),
    });
    modes.push(ModeCase {
        mode: ModeIs { group: keys.sheet_axis.clone(), choice: keys.second_axis.clone() },
        outcome: ModeOutcome::Builds(turned_about_y()),
    });
    Ok(ToolContract {
        taken: qymcad_tool::TakenBy::Command,
        fixtures: Vec::new(),
        items: Vec::new(),
        sequences: Vec::new(),
        dependency: Some(follows_unchanged(sketch_on(END_DISC)?, &reopened, &turned(40.0))),
        reopened,
        switches: Vec::new(),
        tool: tool_id(&bench()?, REVOLVE)?,
        fixture: fixture("rectangle-sketch")?,
        // the sketch selected gives its region at once: a click on the region would let it go
        picks: Vec::new(),
        // a click past the regions of the sketch held is refused as the released click in the view refused it
        wrong: vec![WrongAim {
            aim: Aim::Space(NOWHERE),
            refused: RefusalKind::Said(builtin(key!("msg-miss-contour"))),
        }],
        typical: vec![
            FieldCase { field: keys.angle.clone(), typical: 360.0, outcome: turned(40.0) },
            FieldCase { field: keys.angle.clone(), typical: -90.0, outcome: quarter_back() },
        ],
        words: Vec::new(),
        modes,
        result: turned(40.0),
        node: Some(FeatureCode::Revolve),
        undo: Some(builtin(key!("f-revolution"))),
        undo_steps: 1,
        kernel_refusal: None,
        upstream: Some(Upstream { change: UpstreamChange::SketchDimension { to: 50.0 }, outcome: turned(50.0) }),
        contexts: Vec::new(),
        // on a sketch of one curve, open and holding no region, a click on the curve leaves nothing to turn
        curves: CurveKind::ALL
            .into_iter()
            .map(|curve| CurveCase {
                curve,
                picks: vec![Aim::OnCurve(Point2 { x: 10.0, y: 0.0 })],
                outcome: ModeOutcome::Refuses(RefusalKind::Structure),
            })
            .collect(),
        budget: BUDGET,
        skips: Vec::new(),
    })
}

/// The revolution and its contract.
pub(super) fn made() -> Result<super::Made, PartFault> {
    let made = tool()?;
    let contract = contract(&made.hooks)?;
    Ok(super::Made { tool: std::sync::Arc::new(made), contract })
}
