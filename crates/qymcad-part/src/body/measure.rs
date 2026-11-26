//! The measure in 3D: two things of a body clicked - vertices, edges, faces - and what lies between them is read: a
//! distance, an angle, a length, a diameter. One thing clicked reads its own size. It changes nothing, lays no step and
//! stays in hand for the next pair. The one job owned here: the measure tool, its spec, hooks and contract; the
//! numbers are the one door of measurement's ([`measure::one`], [`measure::pair`]), worked from the facts of the
//! geometry as it was last built.

use std::sync::Arc;

use qymcad_doc::{Refusal, TopoKind, TopoRef};
use qymcad_kernel_port::SurfaceKind;
use qymcad_math::measure::{self, Circle3, CurveLength, Cylinder, Item, ItemPair, Measured, Segment3, Size};
use qymcad_math::{Plane, Point3};
use qymcad_mesh::EdgeShape;
use qymcad_notice::Notice;
use qymcad_ops::{DatumBase, DatumOn, FaceAxis, datum_base_refusal};
use qymcad_phrase::{Arg, Key, Phrase, Tone, key};
use qymcad_pick::{Hit, WantKind};
use qymcad_select::Picked;
use qymcad_tool::{
    After, AfterApply, Aim, Back, BoxKeyboard, Derived, Draft, Ends, Follow, HitAnswer, Made, Outcome, Pick,
    PressAnswer, PressKey, PreviewKind, ProductKind, ReopenTarget, SequenceCase, SequenceOutcome, SlotFill, SlotHeld,
    SlotKey, SlotSpec, SlotValue, SpacePoint, Tool, ToolContract, ToolRead, ToolSpec, ToolStart, ToolState, usual,
};

use super::{Built, Fixture, MEASURE, VIEW_BUDGET, command_spec, empty_click, id};
use crate::common::{BLOCK, Element, PartFault, bare, element_of};

/// The measure tool.
struct MeasureTool {
    spec: ToolSpec,
    first: SlotKey,
    second: SlotKey,
}

/// A slot of one thing measured: the Part's one slot ([`crate::common::slot`]) of a vertex, an edge or a face.
fn measured(key: SlotKey) -> SlotSpec {
    let words = crate::common::SlotWords { ask: key!("in-measure-hint"), readout: key!("opt-selected-n") };
    crate::common::slot(key, words, vec![WantKind::AnyVertex, WantKind::Edge, WantKind::Face])
}

impl MeasureTool {
    fn new() -> Result<MeasureTool, PartFault> {
        let first = SlotKey::new("first")?;
        let second = SlotKey::new("second")?;
        let mut spec = command_spec(id(MEASURE)?, crate::commands::head_of(MEASURE)?, ProductKind::Nothing);
        spec.slots = vec![measured(first.clone()), measured(second.clone())];
        spec.ends = Ends::Close;
        spec.after_apply = AfterApply::Fresh;
        spec.preview = PreviewKind::InputsOnly;
        Ok(MeasureTool { spec, first, second })
    }
}

/// A thing measured as the one door of measurement takes it, and what its size is called.
struct Measurable {
    item: Item,
    /// What its size is said as: a diameter of a circle or of a cylinder, a length of an edge.
    size: SizeWord,
}

/// How the size of a thing measured is said.
#[derive(Clone, Copy, PartialEq, Eq)]
enum SizeWord {
    /// A circle's diameter.
    Circle,
    /// A cylinder's diameter.
    Cylinder,
    /// An edge's length.
    Edge,
    /// No size of its own (a vertex, a flat face).
    Nothing,
}

/// The thing a slot value is, as the geometry was last built: a vertex as the point it was clicked at; a circular
/// edge as its circle; a straight edge as its segment; another curved edge as its length along it; a cylindrical face
/// as its cylinder; a flat face as its plane. `None` for a round face that is not a cylinder and geometry not built
/// yet: no number of the door belongs to them.
fn measurable(value: &SlotValue, read: &ToolRead<'_>) -> Option<Measurable> {
    let element = element_of(value)?;
    let bare = bare(element.sub.name());
    let body = element.sub.body();
    match element.sub.kind() {
        TopoKind::Vertex => element.at.map(|at| Measurable { item: Item::Point(at), size: SizeWord::Nothing }),
        TopoKind::Edge => edge(element, &bare, read),
        TopoKind::Face => {
            let face = read.facts.face_facts(body, &bare)?;
            match (face.surface, face.axis) {
                (SurfaceKind::Cylinder, FaceAxis::Round(round)) => Cylinder::new(round.axis, round.radius)
                    .map(|cylinder| Measurable { item: Item::Cylinder(cylinder), size: SizeWord::Cylinder }),
                (SurfaceKind::Plane, _) => read.facts.face_place(body, &bare).map(|place| Measurable {
                    item: Item::Plane(Plane { origin: place.origin, normal: place.normal }),
                    size: SizeWord::Nothing,
                }),
                (
                    SurfaceKind::Cylinder
                    | SurfaceKind::Cone
                    | SurfaceKind::Sphere
                    | SurfaceKind::Torus
                    | SurfaceKind::Free,
                    _,
                ) => None,
            }
        }
    }
}

/// An edge as a circle, a segment, or a curve of its length along it (an ellipse, a spline). Whether an edge is
/// straight is the door's that judges an edge for an axis ([`datum_base_refusal`]), so the measure and the datum agree
/// on it.
fn edge(element: Element, bare: &TopoRef, read: &ToolRead<'_>) -> Option<Measurable> {
    let body = element.sub.body();
    let facts = read.facts.edge_facts(body, bare)?;
    if let EdgeShape::Circular(circle) = facts.edge.shape {
        return Circle3::new(circle.centre, circle.axis, circle.radius)
            .map(|circle| Measurable { item: Item::Circle(circle), size: SizeWord::Circle });
    }
    let straight = datum_base_refusal(read.facts, DatumBase { on: DatumOn::AxisEdge, body, geometry: bare }).is_none();
    if !straight {
        return CurveLength::new(facts.length)
            .map(|curve| Measurable { item: Item::Curve(curve), size: SizeWord::Edge });
    }
    Segment3::new(facts.edge.start, facts.edge.end - facts.edge.start)
        .map(|segment| Measurable { item: Item::Line(segment), size: SizeWord::Edge })
}

/// A notice of the measure: one number, a length or an angle, said through the one display of a number.
fn said(key: Key, name: &'static str, value: Arg) -> Notice {
    Notice { tone: Tone::Info, phrase: Phrase::new(key).with(name, value) }
}

/// What a thing measured is called, as the released measure named its picks (`MeasurePick::what`): a vertex, a face,
/// an edge by its length, a circle or a cylinder by its diameter.
fn name_of(item: &Item) -> Phrase {
    match item {
        Item::Point(_) => Phrase::new(key!("m3-vertex")),
        Item::Plane(_) => Phrase::new(key!("m3-face")),
        Item::Line(segment) => Phrase::new(key!("m3-edge")).with("v", Arg::length(segment.length().mm)),
        Item::Curve(curve) => Phrase::new(key!("m3-edge")).with("v", Arg::length(curve.length().mm)),
        Item::Circle(circle) => Phrase::new(key!("m3-circle")).with("d", Arg::length(2.0 * circle.radius().mm)),
        Item::Cylinder(cylinder) => Phrase::new(key!("m3-cylinder")).with("d", Arg::length(2.0 * cylinder.radius().mm)),
    }
}

/// The names of the two things measured, first and second, as the released readout led with them ("vertex - edge").
fn pair_named(pair: &ItemPair) -> Phrase {
    Phrase::new(key!("m3-pair"))
        .with("first", Arg::Phrase(Box::new(name_of(&pair.first))))
        .with("second", Arg::Phrase(Box::new(name_of(&pair.second))))
}

/// The words of a measurement of two things: the names of the two, then what lies between them - its distance, its
/// angle, and for two points the run along X, Y and Z - as the released readout said them (`measure_text`); a pair
/// with no number names itself in the released words (`m3-not-parallel`), then says which things give a number.
fn pair_words(pair: ItemPair) -> Vec<Notice> {
    let named = pair_named(&pair);
    let Measured::Value(found) = measure::pair(pair) else {
        return vec![
            said(key!("m3-not-parallel"), "what", Arg::Phrase(Box::new(named))),
            Notice { tone: Tone::Info, phrase: Phrase::new(key!("m3-no-value")) },
        ];
    };
    let mut says = vec![Notice { tone: Tone::Info, phrase: named }];
    says.extend(words(Measured::Value(found), SizeWord::Nothing));
    if let Some(delta) = found.delta {
        let phrase = Phrase::new(key!("m3-delta"))
            .with("dx", Arg::length_digits(delta.x))
            .with("dy", Arg::length_digits(delta.y))
            .with("dz", Arg::length_digits(delta.z));
        says.push(Notice { tone: Tone::Info, phrase });
    }
    says
}

/// The words of a measurement: its distance, its angle, the size of one thing; what has no number says nothing.
fn words(measured: Measured, size: SizeWord) -> Vec<Notice> {
    let Measured::Value(found) = measured else { return Vec::new() };
    let mut says = Vec::new();
    if let Some(distance) = found.distance {
        says.push(said(key!("m3-distance"), "v", Arg::length(distance.mm)));
    }
    if let Some(angle) = found.angle {
        says.push(said(key!("m3-angle"), "v", Arg::Angle(angle.to_degrees())));
    }
    match (found.size, size) {
        (Some(Size::Diameter(d)), SizeWord::Circle) => says.push(said(key!("m3-circle"), "d", Arg::length(d.mm))),
        (Some(Size::Diameter(d)), SizeWord::Cylinder | SizeWord::Edge | SizeWord::Nothing) => {
            says.push(said(key!("m3-cylinder"), "d", Arg::length(d.mm)));
        }
        (Some(Size::Length(length)), _) => says.push(said(key!("m3-edge"), "v", Arg::length(length.mm))),
        (None, _) => {}
    }
    says
}

impl Tool for MeasureTool {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    // a command of the Part opens with the keyboard in its first field, once
    fn keyboard_at_box(&self) -> BoxKeyboard {
        BoxKeyboard::FirstFieldOnce
    }

    fn start(&self, start: &ToolStart, _read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        Ok(usual::start_from_selection(&self.spec, start))
    }

    /// A vertex is held as the point where it stands, with the vertex it is: the distance between two vertices is
    /// read from the points the clicks gave; an edge or a face as the wishes take it. A click on a thing held lets it
    /// go; with two things held a click starts a new measurement with the thing clicked, rather than replacing one of
    /// the pair.
    fn hit(&self, state: &ToolState, pick: &Pick, _read: &ToolRead<'_>) -> HitAnswer {
        let value = if let Hit::Corner { item, vertex, at } = pick.on {
            SlotValue::Space(SpacePoint { at, on: Some(Picked { item, sub: Some(vertex) }), frame: None })
        } else {
            match usual::fill_by_wants(&self.spec, state, pick) {
                HitAnswer::Fill(put) | HitAnswer::Toggle(put) => put.value,
                other @ (HitAnswer::Replace(_)
                | HitAnswer::Finish(_)
                | HitAnswer::Refuse(_)
                | HitAnswer::HandOver(_)
                | HitAnswer::Pass) => {
                    return other;
                }
            }
        };
        let thing = |values: &[SlotValue]| values.first().and_then(element_of).map(|element| element.sub);
        let clicked = element_of(&value).map(|element| element.sub);
        let first = state.values(&self.first).to_vec();
        let second = state.values(&self.second).to_vec();
        let mut next = state.clone();
        let mut hold = |slot: &SlotKey, values: Vec<SlotValue>| {
            next.slots.insert(slot.clone(), SlotFill::of(values));
        };
        if clicked.is_some() && thing(&first) == clicked {
            hold(&self.first, second);
            hold(&self.second, Vec::new());
        } else if clicked.is_some() && thing(&second) == clicked {
            hold(&self.second, Vec::new());
        } else if first.is_empty() {
            hold(&self.first, vec![value]);
        } else if second.is_empty() {
            hold(&self.second, vec![value]);
        } else {
            hold(&self.first, vec![value]);
            hold(&self.second, Vec::new());
        }
        HitAnswer::Replace(Box::new(next))
    }

    fn pressed(&self, _state: &ToolState, _press: &PressKey, _read: &ToolRead<'_>) -> PressAnswer {
        PressAnswer::Pass
    }

    fn pointer(&self, _state: &ToolState, _at: &Pick, _read: &ToolRead<'_>) -> Follow {
        Follow::Nothing
    }

    /// The readout on the plate: the size of the first thing alone, then what lies between the two; put down by Esc,
    /// "Measuring is off" (`in-measure-off`).
    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let first = state.values(&self.first).first().and_then(|value| measurable(value, read));
        let second = state.values(&self.second).first().and_then(|value| measurable(value, read));
        let says = match (first, second) {
            (Some(first), Some(second)) => pair_words(ItemPair { first: first.item, second: second.item }),
            (Some(one), None) | (None, Some(one)) => words(measure::one(&one.item), one.size),
            (None, None) => Vec::new(),
        };
        // put down by Esc it says measuring is off, as the released measure did (`in-measure-off`)
        let off = Notice { tone: Tone::Info, phrase: Phrase::new(key!("in-measure-off")) };
        Derived { says, said_cancelled: Some(off), ..Derived::default() }
    }

    fn request(&self, state: &ToolState, _read: &ToolRead<'_>) -> Draft {
        usual::makes_nothing(&self.spec, state)
    }

    fn back(&self, state: &ToolState) -> Back {
        usual::release_every_pick(&self.spec, state)
    }

    fn after(&self, _state: &ToolState, _applied: &Made, _read: &ToolRead<'_>) -> After {
        After::PutDown
    }

    fn reopen(&self, target: &ReopenTarget, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        usual::reopen_from_values(&self.spec, target, &read.doc)
    }
}

/// The three corners of the block's top the runs of clicks of the contract take: the two ends of its front top edge
/// and the far corner of its top.
const FRONT_LEFT: Point3 = Point3 { x: 0.0, y: 0.0, z: BLOCK.height };
/// The right end of the front top edge.
const FRONT_RIGHT: Point3 = Point3 { x: BLOCK.width, y: 0.0, z: BLOCK.height };
/// The far corner of the top.
const BACK_RIGHT: Point3 = BLOCK.far_top_corner();

/// The contract: the two corners of the front top edge of the block clicked, 40 apart; the document is untouched.
/// The runs of clicks, as the old measure took them: a third thing starts a new measurement with it alone; a click on
/// the first thing held lets it go and the second becomes the first; a click on the second lets it go alone; one
/// thing clicked twice is let go.
fn contract(tool: &MeasureTool) -> Result<ToolContract, PartFault> {
    let spec = &tool.spec;
    let held = |first: u32, second: u32| {
        let mut slots = Vec::new();
        if first > 0 {
            slots.push(SlotHeld { slot: tool.first.clone(), count: first });
        }
        if second > 0 {
            slots.push(SlotHeld { slot: tool.second.clone(), count: second });
        }
        SequenceOutcome::Holds(slots)
    };
    let run = |clicks: Vec<Point3>, outcome| SequenceCase {
        fixture: None,
        mode: None,
        clicks: clicks.into_iter().map(Aim::Vertex).collect(),
        outcome,
        switch: None,
    };
    Ok(ToolContract {
        taken: qymcad_tool::TakenBy::Command,
        fixtures: Vec::new(),
        items: Vec::new(),
        sequences: vec![
            run(vec![FRONT_LEFT, FRONT_RIGHT, BACK_RIGHT], held(1, 0)),
            run(vec![FRONT_LEFT, FRONT_RIGHT, FRONT_LEFT], held(1, 0)),
            run(vec![FRONT_LEFT, FRONT_RIGHT, FRONT_RIGHT], held(1, 0)),
            run(vec![FRONT_LEFT, FRONT_LEFT], held(0, 0)),
            run(vec![FRONT_LEFT, FRONT_RIGHT, BACK_RIGHT, FRONT_LEFT], held(1, 1)),
        ],
        reopened: Vec::new(),
        switches: Vec::new(),
        tool: spec.id.clone(),
        fixture: Fixture::Block.of()?,
        picks: vec![Aim::Vertex(FRONT_LEFT), Aim::Vertex(FRONT_RIGHT)],
        wrong: vec![empty_click()],
        typical: Vec::new(),
        words: Vec::new(),
        modes: Vec::new(),
        result: Outcome::Unchanged,
        node: None,
        undo: None,
        undo_steps: 0,
        kernel_refusal: None,
        upstream: None,
        dependency: None,
        contexts: Vec::new(),
        curves: Vec::new(),
        budget: VIEW_BUDGET,
        skips: Vec::new(),
    })
}

/// The measure tool and its contract.
pub(super) fn built() -> Result<Built, PartFault> {
    let tool = MeasureTool::new()?;
    let contract = contract(&tool)?;
    Ok(Built { tool: Arc::new(tool), contract })
}

#[cfg(test)]
mod tests;
