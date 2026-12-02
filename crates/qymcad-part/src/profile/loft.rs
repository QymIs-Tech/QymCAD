//! The loft: a body or a surface through ordered sections, one contour of a sketch each - added to the body, cut out of
//! it, intersected with it, or left an open surface; its walls smooth or ruled; through the sections alone or along a
//! path - picked while "Pick the path" stands pressed: edges of a body, a curve or a contour clicked, or a sketch's
//! row. The one job owned here:
//! the loft's spec, its hooks, its reopen and its contract.
//!
//! A section given as the row of a sketch of one closed contour is that contour. A sketch of several is shown flat and
//! the contour of the section is clicked on it, taking the sketch's place in the order; the node keeps contours only,
//! so a reopened loft runs through the contours it was made through.

use qymcad_doc::{
    AnyId, ContourRec, DocView, FaceRef, FeatureCode, FeatureKind, Id, ItemRef, LoftFeature, LoftResult, LoftSection,
    LoftWalls, Refusal, RefusalPlace, SketchRec, TopoKind,
};
use qymcad_math::{Box3, Point2, Point3};
use qymcad_notice::Notice;
use qymcad_phrase::{Arg, Phrase, Tone, key};
use qymcad_pick::{Hit, SketchKind, WantKind};
use qymcad_select::Picked;
use qymcad_tool::{
    Aim, Borrows, ChoiceKey, CurveCase, CurveKind, Derived, Draft, DraftRefusal, FrameHooks, HitAnswer, IconId,
    IconRef, InputRef, ItemAt, ItemGlyph, ItemPick, Lit, ModeCase, ModeIs, ModeKey, ModeOutcome, OpKind, Outcome, Pick,
    ProductKind, RefusalKind, ReopenTarget, Reopens, Reset, RowKind, SheetOutcome, Shown, SlotFill, SlotItem, SlotKey,
    SlotSpec, SlotValue, SwitchKey, SwitchLook, SwitchSpec, Takes, ToolContract, ToolHead, ToolRead, ToolSpec,
    ToolStart, ToolState, Upstream, UpstreamChange, ViewRequest, Wanted, WrongAim, usual,
};

use super::LOFT;
use super::frame::{
    BUDGET, Combines, Corners, Framed, Hooks, NOWHERE, Size, SlotWords, body, choice, command_spec, fixture, modes,
    slot,
};
use super::path::{PathHeld, path_held, path_values};
use super::regions::{closed_contours, contour_item, contour_of_n, contour_value, open_sketch};
use crate::common::{
    PartFault, article, bench, builtin, captioned, element_of, face_ref, flat_plane_hit, is_face, put_ref, refused,
    sketch_on, tool_id,
};

/// The keys of the loft's spec.
#[derive(Clone, Debug)]
pub(super) struct Keys {
    sections: SlotKey,
    /// The path the sections run along, none needed.
    path: SlotKey,
    /// "Pick the path": pressed, the clicks go to the path; let go, to the sections.
    picking_path: SwitchKey,
    /// What a solid loft does to the body; the same group holds the surface.
    result: Combines,
    surface: ChoiceKey,
    walls: ModeKey,
    smooth: ChoiceKey,
    ruled: ChoiceKey,
}

impl Keys {
    fn new() -> Result<Keys, PartFault> {
        Ok(Keys {
            sections: SlotKey::new("sections")?,
            path: SlotKey::new("path")?,
            picking_path: SwitchKey::new("pick-path")?,
            result: Combines::new()?,
            surface: ChoiceKey::new("surface")?,
            walls: ModeKey::new("walls")?,
            smooth: ChoiceKey::new("smooth")?,
            ruled: ChoiceKey::new("ruled")?,
        })
    }
}

/// The spec: the sections in order - rows of sketches in the tree (a sketch of one closed contour gives it, of several
/// asks which) or contours picked in the view - with a reset; what it makes and how its walls run. The sketches
/// selected before the tool are its first sections, in the order selected. No value: the shape is the sections'.
fn spec(keys: &Keys) -> Result<ToolSpec, PartFault> {
    let head = ToolHead {
        name: builtin(key!("cmd-loft")),
        icon: IconRef::Builtin(IconId::PartLoft),
        help: article("part/04-loft")?,
    };
    let sections = SlotSpec {
        rows: vec![RowKind::Sketch],
        takes: Takes::Many { max: None },
        reset: Reset::Offered,
        ..slot(
            keys.sections.clone(),
            SlotWords { ask: key!("msg-loft-pick"), readout: key!("cmd-sections-n") },
            vec![WantKind::Contour, WantKind::Face],
        )
    };
    // a face of another part seen in context is a section too ([`crate::common::foreign_pick`])
    let mut sections = sections;
    sections.wants.scope = qymcad_pick::PickScope::AnyVisible;
    // the path: edges of a body, a curve, a contour or a sketch's row, picked while "Pick the path" stands pressed
    let path = SlotSpec {
        rows: vec![RowKind::Sketch],
        takes: Takes::Many { max: None },
        need: qymcad_tool::Need::Optional,
        reset: Reset::Offered,
        ..slot(
            keys.path.clone(),
            SlotWords { ask: key!("msg-loft-pick-path"), readout: key!("cmd-path-edges-n") },
            // a curve of a sketch clicked in the view stands for the run of curves it lies in (`path_held`)
            vec![WantKind::Edge, WantKind::Contour, WantKind::Sketch(SketchKind::Curve)],
        )
    };
    // the path takes clicks while "Pick the path" stands pressed: otherwise its curves would take the click a section's
    // rim stands under
    let mut path = path;
    path.shown = Shown::When(qymcad_tool::Condition::Switch(qymcad_tool::SwitchIs {
        key: keys.picking_path.clone(),
        is: Lit::On,
    }));
    Ok(ToolSpec {
        modes: vec![
            captioned(
                key!("cmd-faces"),
                modes(
                    &keys.walls,
                    &keys.smooth,
                    vec![
                        choice(&keys.smooth, builtin(key!("cmd-smooth"))),
                        choice(&keys.ruled, builtin(key!("cmd-ruled"))),
                    ],
                ),
            ),
            captioned(
                key!("cmd-result"),
                modes(&keys.result.group, &keys.result.add, {
                    let mut choices = keys.result.choices();
                    choices.push(choice(&keys.surface, builtin(key!("cmd-surface"))));
                    choices
                }),
            ),
        ],
        slots: vec![sections, path],
        switches: vec![SwitchSpec {
            look: SwitchLook::Pressed(ItemGlyph::Aim),
            key: keys.picking_path.clone(),
            word: builtin(key!("cmd-pick-path")),
            default: Lit::Off,
            shown: Shown::Always,
            hint: Some(builtin(key!("cmd-pick-path-hint"))),
        }],
        reopens: vec![Reopens::Node(FeatureCode::Loft)],
        ..command_spec(tool_id(&bench()?, LOFT)?, head, ProductKind::Operation(OpKind::Feature(FeatureCode::Loft)))
    })
}

/// What a section stands for.
enum Section {
    /// A contour: the contour picked, or the one closed contour of a sketch picked as its row.
    Contour(Id<ContourRec>),
    /// A flat face of a body.
    Face(FaceRef),
    /// A sketch of several closed contours, or of none: its contour is to be clicked on its sheet.
    Choose(Id<SketchRec>),
    /// Nothing a section is made of.
    Nothing,
}

/// The section a value of the sections slot stands for.
fn section_of(value: &SlotValue, read: &ToolRead<'_>) -> Section {
    if let Some(contour) = contour_value(value) {
        return Section::Contour(contour);
    }
    if let Some(element) = element_of(value).filter(|element| element.sub.kind() == TopoKind::Face) {
        return Section::Face(face_ref(read, element));
    }
    let Some(sketch) = value.sketch() else { return Section::Nothing };
    match closed_contours(read.doc, sketch).as_slice() {
        [] => Section::Nothing,
        [one] => Section::Contour(*one),
        _ => Section::Choose(sketch),
    }
}

/// The first section given as a sketch whose contour is still to be clicked.
fn to_choose(state: &ToolState, slot: &SlotKey, read: &ToolRead<'_>) -> Option<Id<SketchRec>> {
    state.values(slot).iter().find_map(|value| match section_of(value, read) {
        Section::Choose(sketch) => Some(sketch),
        Section::Contour(_) | Section::Face(_) | Section::Nothing => None,
    })
}

impl Hooks for Keys {
    /// A sketch with no closed contour is no section: given before the tool, it is refused and the tool not taken,
    /// as released (`msg-section-no-contour`). Reported behaviour: such a sketch was taken, shown flat
    /// for a contour that could not be clicked, and the tool could be left only by its cross.
    fn start(&self, spec: &ToolSpec, start: &ToolStart, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let state = usual::start_from_selection(spec, start);
        if state.values(&self.sections).iter().any(|value| open_sketch(value, read.doc)) {
            return Err(refused(key!("msg-section-no-contour"), RefusalPlace::Whole));
        }
        Ok(state)
    }

    /// A contour clicked on the sheet of a section given as its sketch takes the sketch's place in the order; any
    /// other pick goes where the wishes put it.
    fn hit(&self, spec: &ToolSpec, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        if let Hit::Contour { sketch, contour } = pick.on {
            let held = state.values(&self.sections);
            let place = held.iter().position(|value| value.sketch() == Some(sketch));
            if let Some(place) = place {
                let mut values = held.to_vec();
                if let Some(value) = values.get_mut(place) {
                    *value = contour_item(contour);
                }
                let mut next = state.clone();
                next.slots.insert(self.sections.clone(), SlotFill::of(values));
                return HitAnswer::Replace(Box::new(next));
            }
        }
        // "Pick the path" pressed: a pick adds no section; it is the path the sections run along
        if state.lit(&self.picking_path) == Lit::On {
            let mut to_path = spec.clone();
            to_path.slots.retain(|slot| slot.key == self.path);
            return usual::fill_by_wants(&to_path, state, pick);
        }
        // a face that is not flat is no section: refused at the click
        let answer = flat_plane_hit(usual::fill_by_wants(spec, state, pick), &self.sections, read);
        // a face of another part is taken in context only, as a sketch on it is
        if let Some(refused) = crate::common::foreign_refused(&answer, read, crate::common::Foreign::Face) {
            return refused;
        }
        // a sketch with no closed contour picked as a section is refused, as released
        if let HitAnswer::Fill(put) | HitAnswer::Toggle(put) = &answer
            && open_sketch(&put.value, read.doc)
        {
            return HitAnswer::Refuse(refused(key!("msg-section-no-contour"), RefusalPlace::Whole));
        }
        answer
    }

    /// Fewer than two sections are refused at the slot in the released words ("A loft needs at least 2 sections",
    /// `apply_loft_cmd`: `msg-loft-needs-two`), two of one sketch by the operation's own check; a section whose contour
    /// is still to be clicked keeps the draft waiting at the slot.
    fn request(&self, spec: &ToolSpec, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        let inputs = match usual::inputs(spec, state) {
            Ok(inputs) => inputs,
            Err(wanted) => return Draft::Waiting(wanted),
        };
        if to_choose(state, &self.sections, read).is_some() {
            return Draft::Waiting(Wanted::Slot(self.sections.clone()));
        }
        // the sections in the order picked
        let ordered: Vec<LoftSection> = inputs
            .items(&self.sections)
            .iter()
            .filter_map(|value| match section_of(value, read) {
                Section::Contour(contour) => Some(LoftSection::Contour(contour)),
                Section::Face(face) => Some(LoftSection::Face(face)),
                Section::Choose(_) | Section::Nothing => None,
            })
            .collect();
        if ordered.len() < 2 {
            let refusal = refused(key!("msg-loft-needs-two"), RefusalPlace::Whole);
            return Draft::Refused(DraftRefusal { refusal, at: InputRef::Slot(self.sections.clone()) });
        }
        let chosen = inputs.choice(&self.result.group);
        let result = if chosen == Some(&self.surface) {
            LoftResult::Surface
        } else {
            LoftResult::Solid(self.result.combine(chosen))
        };
        let walls = if inputs.choice(&self.walls) == Some(&self.ruled) { LoftWalls::Ruled } else { LoftWalls::Smooth };
        let path = match path_held(&self.path, state, read) {
            PathHeld::Path(path) => Some(path),
            PathHeld::Nothing => None,
            PathHeld::Choose(_) => return Draft::Waiting(Wanted::Slot(self.path.clone())),
        };
        let kind = FeatureKind::Loft(LoftFeature::of_sections(ordered, walls, result, path));
        crate::common::node_draft(inputs, read, kind)
    }

    fn reopen(&self, spec: &ToolSpec, target: &ReopenTarget, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let mut state = usual::reopen_from_values(spec, target, &read.doc)?;
        let ReopenTarget::Node(node) = target else { return Ok(state) };
        let Some(FeatureKind::Loft(loft)) = read.doc.node(*node).map(|n| &n.kind) else { return Ok(state) };
        state.slots.insert(self.sections.clone(), SlotFill::default());
        for section in loft.in_order() {
            match section {
                LoftSection::Contour(contour) => crate::common::put(&mut state, &self.sections, contour_item(contour)),
                LoftSection::Face(face) => put_ref(&mut state, &self.sections, face.body, &face.face, TopoKind::Face),
            }
        }
        let result = match loft.result {
            LoftResult::Solid(combine) => self.result.choice(combine),
            LoftResult::Surface => &self.surface,
        };
        state.modes.insert(self.result.group.clone(), result.clone());
        let walls = match loft.walls {
            LoftWalls::Smooth => &self.smooth,
            LoftWalls::Ruled => &self.ruled,
        };
        state.modes.insert(self.walls.clone(), walls.clone());
        if let Some(path) = &loft.path {
            state.slots.insert(self.path.clone(), SlotFill::of(path_values(path)));
        }
        Ok(state)
    }

    /// The sheet of a section given as a sketch of several contours shown flat while its contour is clicked, and said
    /// so; a result that works the body of the part (a cut, a union, an intersection) says it is a boolean with that
    /// body at the bar, or, the part holding none, that there is no body, as the released bar said (`cmd-bool-with-
    /// active`, `cmd-no-active-body`).
    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let chosen = state.choice(&self.result.group);
        let works_body = chosen.is_some_and(|choice| *choice != self.result.add && *choice != self.surface);
        let mut says = Vec::new();
        if works_body {
            // the body at the bar of the part worked in, as the released `current_body` read the active one
            let part = crate::common::part_worked(read);
            says.push(if read.facts.part_body(part).is_some() {
                Notice { tone: Tone::Info, phrase: Phrase::new(key!("cmd-bool-with-active")) }
            } else {
                Notice { tone: Tone::Refusal, phrase: Phrase::new(key!("cmd-no-active-body")) }
            });
        }
        let items = self.section_rows(state, read);
        let Some(sketch) = to_choose(state, &self.sections, read) else {
            return Derived { says, items, ..Derived::default() };
        };
        let what = Arg::Phrase(Box::new(Phrase::new(key!("g-slot-section"))));
        says.push(Notice { tone: Tone::Info, phrase: Phrase::new(key!("g-contour-pick-of")).with("what", what) });
        Derived { borrows: Borrows::View(ViewRequest::Flat(sketch)), says, items, ..Derived::default() }
    }

    fn frame(&self) -> Option<&dyn FrameHooks> {
        Some(self)
    }
}

impl FrameHooks for Keys {
    /// Enter while a section given as the row of a sketch of several contours waits for its contour names that sketch:
    /// "Click the contour of Sketch 2 on its sheet".
    fn short(&self, state: &ToolState, _wanted: &Wanted, read: &ToolRead<'_>) -> Option<Refusal> {
        let sketch = to_choose(state, &self.sections, read)?;
        let name = qymcad_doc::display_name_arg(&read.doc, AnyId::Sketch(sketch));
        Some(Refusal::said(Phrase::new(key!("msg-loft-contour-of")).with("sketch", name), RefusalPlace::Whole))
    }

    /// The pick of the contour of a section pressed on its row: the section given back as its sketch, in its place in
    /// the order, so its sheet is shown flat and its contour clicked again.
    fn item_picked(&self, state: &ToolState, at: &ItemAt, read: &ToolRead<'_>) -> Option<ToolState> {
        if at.slot != self.sections {
            return None;
        }
        let sketch = state.values(&self.sections).get(at.at).and_then(|value| sketch_of_section(value, read.doc))?;
        let mut values = state.values(&self.sections).to_vec();
        let place = values.get_mut(at.at)?;
        *place = SlotValue::Item(Picked::whole(ItemRef::Record(AnyId::Sketch(sketch))));
        let mut next = state.clone();
        next.slots.insert(self.sections.clone(), SlotFill::of(values));
        Some(next)
    }
}

impl Keys {
    /// THE SECTIONS ON THE BAR ONE BY ONE, as the released loft bar listed them: each its number and the name of its
    /// sketch, "1:Sketch 2"; the pick of its contour where its sketch has two or more closed contours, "c2/3", lit
    /// while that contour is clicked; and a cross that takes it out.
    fn section_rows(&self, state: &ToolState, read: &ToolRead<'_>) -> Vec<SlotItem> {
        let doc = read.doc;
        let choosing = to_choose(state, &self.sections, read);
        let mut lit_given = false;
        let mut rows = Vec::new();
        for (at, value) in state.values(&self.sections).iter().enumerate() {
            // a face is a section of its own, named by its words
            if is_face(value) {
                let number = rows.len() + 1;
                let name = usual::value_words(&doc, value)
                    .unwrap_or_else(|| Arg::Phrase(Box::new(Phrase::new(key!("ref-face")))));
                let word = Phrase::new(key!("cmd-section-of")).with("n", Arg::count(number)).with("name", name);
                let at = ItemAt { slot: self.sections.clone(), at };
                rows.push(SlotItem { at, word, pick: None, out_hint: Phrase::new(key!("cmd-remove-section")) });
                continue;
            }
            let Some(sketch) = sketch_of_section(value, doc) else { continue };
            let name = qymcad_doc::display_name_arg(&doc, AnyId::Sketch(sketch));
            // numbered as listed: a value that makes no section takes no number
            let number = rows.len() + 1;
            let word = Phrase::new(key!("cmd-section-of")).with("n", Arg::count(number)).with("name", name);
            let candidates = closed_contours(doc, sketch);
            let pick = (candidates.len() > 1).then(|| {
                let held = contour_value(value);
                // the first section still to be clicked is the one its sheet is shown for
                let lit = if held.is_none() && choosing == Some(sketch) && !lit_given { Lit::On } else { Lit::Off };
                lit_given |= lit == Lit::On;
                ItemPick {
                    word: contour_of_n(key!("cmd-pick-contour-short"), &candidates, held),
                    hint: Some(Phrase::new(key!("cmd-open-section-flat"))),
                    lit,
                }
            });
            let at = ItemAt { slot: self.sections.clone(), at };
            rows.push(SlotItem { at, word, pick, out_hint: Phrase::new(key!("cmd-remove-section")) });
        }
        rows
    }
}

/// The sketch a section is of: the sketch of its contour, or the sketch given as its row.
fn sketch_of_section(value: &SlotValue, doc: DocView<'_>) -> Option<Id<SketchRec>> {
    match contour_value(value) {
        Some(contour) => doc.sketch_of(AnyId::Contour(contour)),
        None => value.sketch(),
    }
}

/// The height of the fixture's upper square over the lower.
const LOFT_RISE: f64 = 30.0;
/// How far the upper square of the fixture stands out past the lower on each side: what the walls of the loft lean
/// by over the rise.
const LOFT_LEAN: f64 = 5.0;

/// The contract: from the square of 10 on the table (the first sketch, from the origin) to the square of 20 thirty
/// above (the second sketch, from (-5, -5)), both selected before the tool - a frustum of 30 / 3 * (100 + 400 +
/// sqrt(100 * 400)) = 7000; a click on nothing refused; a cut or an intersection with no body refused; ruled walls make
/// the same frustum, two sections having nothing to be smooth between; left a surface, the four walls alone, each a
/// trapezoid of sides 10 and 20 whose height is the slant sqrt(30^2 + 5^2) = 30.41; the first square's first
/// dimension, its width, set to 20 makes it 20 x 10 (the square is two sizes, not one): a loft whose width stays 20 and
/// whose depth goes 10 -> 20 over 30, 20 * 15 * 30 = 9000, out to (20, 15, 30). A sketch laid on the top of the frustum
/// follows it.
pub(super) fn contract(keys: &Keys) -> Result<ToolContract, PartFault> {
    let low = Point3 { x: -LOFT_LEAN, y: -LOFT_LEAN, z: 0.0 };
    let high = Point3 { x: 15.0, y: 15.0, z: LOFT_RISE };
    let frustum = body(Size { volume: 7000.0, faces: 6, edges: 12 }, Corners { low, high });
    let slant = LOFT_RISE.hypot(LOFT_LEAN);
    let walls =
        Outcome::Sheet(SheetOutcome { area: 4.0 * (10.0 + 20.0) / 2.0 * slant, bounds: Box3::of_points([low, high]) });
    let mut modes = keys.result.cases(&frustum);
    modes.push(ModeCase {
        mode: ModeIs { group: keys.result.group.clone(), choice: keys.surface.clone() },
        outcome: ModeOutcome::Builds(walls),
    });
    modes.push(ModeCase {
        mode: ModeIs { group: keys.walls.clone(), choice: keys.ruled.clone() },
        outcome: ModeOutcome::Builds(frustum.clone()),
    });
    let slanted = body(
        Size { volume: 9000.0, faces: 6, edges: 12 },
        Corners { low: Point3 { x: -5.0, y: -5.0, z: 0.0 }, high: Point3 { x: 20.0, y: 15.0, z: 30.0 } },
    );
    Ok(ToolContract {
        taken: qymcad_tool::TakenBy::Command,
        fixtures: Vec::new(),
        items: Vec::new(),
        sequences: Vec::new(),
        reopened: Vec::new(),
        switches: Vec::new(),
        tool: tool_id(&bench()?, LOFT)?,
        fixture: fixture("loft-squares")?,
        picks: Vec::new(),
        wrong: vec![WrongAim { aim: Aim::Space(NOWHERE), refused: RefusalKind::Missed }],
        typical: Vec::new(),
        words: Vec::new(),
        modes,
        result: frustum.clone(),
        node: Some(FeatureCode::Loft),
        undo: Some(builtin(key!("f-loft"))),
        undo_steps: 1,
        kernel_refusal: None,
        upstream: Some(Upstream { change: UpstreamChange::SketchDimension { to: 20.0 }, outcome: slanted }),
        dependency: Some(sketch_on(Point3 { x: 5.0, y: 5.0, z: LOFT_RISE })?.making(frustum)),
        contexts: Vec::new(),
        // on a sketch of one curve, open and holding no region, a click on the curve is a path with no section: Enter
        // asks for two sections
        curves: CurveKind::ALL
            .into_iter()
            .map(|curve| CurveCase {
                curve,
                picks: vec![Aim::OnCurve(Point2 { x: 10.0, y: 0.0 })],
                outcome: ModeOutcome::Refuses(RefusalKind::Said(builtin(key!("msg-loft-needs-two")))),
            })
            .collect(),
        budget: BUDGET,
        skips: Vec::new(),
    })
}

/// The loft and its contract.
pub(super) fn made() -> Result<super::Made, PartFault> {
    super::Made::framed(Framed::keyed(Keys::new()?, spec)?, |made| contract(&made.hooks))
}
