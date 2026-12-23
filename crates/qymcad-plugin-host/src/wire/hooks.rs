//! What the hooks of a tool are handed and what they answer, across the boundary.
//!
//! The state of a tool and the values of its slots cross in their serde form (RON): the state a hook answers is the
//! state the host holds, whole. Everything else is typed: a hit, a place of the pointer, the answers of each hook.

use std::sync::Arc;

use qymcad_doc::{AnyId, Id, ItemRef, SketchRec};
use qymcad_math::{Point2, Point3};
use qymcad_pick::{EmptyPlace, Hit, QuadrantSide, SheetAxis, SketchHit};
use qymcad_raster::{Anchor, GlyphPiece, GlyphShape, Overlay, OverlayList, OverlayRole, Space, Stroke, VIEW_NUMBERS};
use qymcad_tool::{
    After, Animates, Apart, Back, Borrows, BoxCancel, BoxUndo, Derived, Draft, DraftRefusal, FieldKey, FieldSet,
    Follow, GrabBy, HandleKey, HandlePlace, HitAnswer, InputRef, Made, ModeIs, ModeKey, Offer, Origin, PointerPlace,
    Preset, PressAnswer, Previews, Product, Remembered, ReopenTarget, SlotKey, SlotPut, SlotValue, SwitchIs, ToolStart,
    ToolState, Wanted, WordsList,
};
use qymcad_view::ScreenVec;

use super::{
    Scope, any_out, item_out, lit_out, point2_out, point3_in, point3_out, request_in, sub_out, value_input_in,
    value_input_out, vector_in,
};
use crate::AnswerFault;
use crate::bindings::{wit, wit_req, wit_uit};

/// The radius of a point a tool draws over the view, logical points: the radius of a lit point of the view.
const GHOST_DOT: f64 = 4.5;

/// The state of a tool, as the package carries it.
pub(crate) fn state_out(state: &ToolState) -> Option<wit_uit::ToolState> {
    Some(wit_uit::ToolState { form: ron::to_string(state).ok()? })
}

/// The state a plugin answered.
pub(crate) fn state_in(state: &wit_uit::ToolState) -> Result<ToolState, AnswerFault> {
    ron::from_str(&state.form).map_err(|_| AnswerFault::State)
}

/// A value of a slot, as the package carries it.
pub(crate) fn slot_value_out(value: &SlotValue) -> Option<wit_uit::SlotValue> {
    Some(wit_uit::SlotValue { form: ron::to_string(value).ok()? })
}

/// A value of a slot a plugin answered.
pub(crate) fn slot_value_in(value: &wit_uit::SlotValue) -> Result<SlotValue, AnswerFault> {
    ron::from_str(&value.form).map_err(|_| AnswerFault::SlotValue)
}

/// Where a tool was taken, as the package writes it.
pub(crate) fn origin_out(origin: &Origin) -> wit_uit::Origin {
    match origin {
        Origin::Button => wit_uit::Origin::Button,
        Origin::More => wit_uit::Origin::More,
        Origin::Key => wit_uit::Origin::Key,
        Origin::Search => wit_uit::Origin::Search,
        Origin::Menu => wit_uit::Origin::Menu,
        Origin::CanvasMenu => wit_uit::Origin::CanvasMenu,
        Origin::TreeMenu => wit_uit::Origin::TreeMenu,
        Origin::Properties => wit_uit::Origin::Properties,
        Origin::DoubleClick => wit_uit::Origin::DoubleClick,
        Origin::Grab(GrabBy::Click) => wit_uit::Origin::Grab(wit_uit::GrabBy::Click),
        Origin::Grab(GrabBy::Drag) => wit_uit::Origin::Grab(wit_uit::GrabBy::Drag),
        Origin::Plugin(plugin) => wit_uit::Origin::Plugin(plugin.0.clone()),
    }
}

fn modes_out(modes: &[ModeIs]) -> Vec<wit_uit::ModeIs> {
    modes
        .iter()
        .map(|mode| wit_uit::ModeIs { group: mode.group.as_str().to_owned(), choice: mode.choice.as_str().to_owned() })
        .collect()
}

fn switches_out(switches: &[SwitchIs]) -> Vec<wit_uit::SwitchIs> {
    switches
        .iter()
        .map(|switch| wit_uit::SwitchIs { key: switch.key.as_str().to_owned(), is: lit_out(switch.is) })
        .collect()
}

/// The preset of a command, as the package writes it.
pub(crate) fn preset_out(preset: &Preset) -> wit_uit::Preset {
    wit_uit::Preset { modes: modes_out(&preset.modes), switches: switches_out(&preset.switches) }
}

fn kept_out(kept: &Remembered) -> wit_uit::Remembered {
    wit_uit::Remembered {
        modes: modes_out(&kept.modes),
        switches: switches_out(&kept.switches),
        fields: kept
            .fields
            .iter()
            .map(|set| wit_uit::FieldSet { field: set.field.as_str().to_owned(), input: value_input_out(&set.input) })
            .collect(),
    }
}

/// What a tool starts with, as the package writes it. What of the selection no slot takes is said by the host on the
/// plate, and the numbers of settings are read by the host's own defaults, so neither is handed to the plugin.
pub(crate) fn start_out(start: &ToolStart) -> Option<wit_uit::ToolStart> {
    let taken = start
        .picks
        .iter()
        .map(|(slot, fill)| {
            let values = fill.values().iter().map(slot_value_out).collect::<Option<Vec<_>>>()?;
            Some(wit_uit::SlotFill { slot: slot.as_str().to_owned(), values })
        })
        .collect::<Option<Vec<_>>>()?;
    Some(wit_uit::ToolStart {
        taken,
        preset: start.preset.as_ref().map(preset_out),
        kept: start.kept.as_ref().map(kept_out),
        origin: origin_out(&start.origin),
    })
}

fn sketch_hit_out(hit: &SketchHit) -> Option<wit_uit::SketchHit> {
    let curve_at = |curve: Id<qymcad_doc::EntityRec>, at: Point2| wit_uit::CurveAt {
        curve: wit::EntityId { raw: curve.raw() },
        at: point2_out(at),
    };
    Some(match *hit {
        SketchHit::Point(point) => wit_uit::SketchHit::Point(wit::SketchPointId { raw: point.raw() }),
        SketchHit::Curve { curve, at } => wit_uit::SketchHit::Curve(curve_at(curve, at)),
        SketchHit::Midpoint { line, at } => wit_uit::SketchHit::Midpoint(curve_at(line, at)),
        SketchHit::Quadrant { curve, side, at } => wit_uit::SketchHit::Quadrant(wit_uit::QuadrantAt {
            curve: wit::EntityId { raw: curve.raw() },
            side: match side {
                QuadrantSide::First => wit_uit::QuadrantSide::First,
                QuadrantSide::Second => wit_uit::QuadrantSide::Second,
                QuadrantSide::FirstBack => wit_uit::QuadrantSide::FirstBack,
                QuadrantSide::SecondBack => wit_uit::QuadrantSide::SecondBack,
            },
            at: point2_out(at),
        }),
        SketchHit::Text(text) => wit_uit::SketchHit::Text(wit::TextId { raw: text.raw() }),
        SketchHit::Note(note) => wit_uit::SketchHit::Note(wit::NoteId { raw: note.raw() }),
        SketchHit::Dimension(dimension) => wit_uit::SketchHit::Dimension(wit::ConstraintId { raw: dimension.raw() }),
        SketchHit::Badge(badge) => wit_uit::SketchHit::Badge(wit::ConstraintId { raw: badge.raw() }),
        SketchHit::SizeCaption(curve) => wit_uit::SketchHit::SizeCaption(wit::EntityId { raw: curve.raw() }),
        SketchHit::Axis(SheetAxis::X) => wit_uit::SketchHit::Axis(wit::Axis2::X),
        SketchHit::Axis(SheetAxis::Y) => wit_uit::SketchHit::Axis(wit::Axis2::Y),
        SketchHit::Crossing { .. } | SketchHit::GridNode { .. } | SketchHit::Handle { .. } => return None,
    })
}

fn sub_hit_out(item: ItemRef, sub: qymcad_select::SubRef, at: Point3) -> Option<wit_uit::SubHit> {
    Some(wit_uit::SubHit { item: item_out(item)?, sub: sub_out(sub)?, at: point3_out(at) })
}

fn plane_out(plane: qymcad_pick::PlaneRef) -> wit_uit::PlaneRef {
    match plane {
        qymcad_pick::PlaneRef::Base(base) => wit_uit::PlaneRef::Base(match base {
            qymcad_doc::BasePlane::Xy => wit::BasePlane::Xy,
            qymcad_doc::BasePlane::Xz => wit::BasePlane::Xz,
            qymcad_doc::BasePlane::Yz => wit::BasePlane::Yz,
        }),
        qymcad_pick::PlaneRef::Datum(datum) => wit_uit::PlaneRef::Datum(wit::PlaneId { raw: datum.raw() }),
    }
}

fn axis_out(axis: qymcad_pick::AxisRef) -> Option<wit_uit::AxisRef> {
    Some(match axis {
        qymcad_pick::AxisRef::Datum(datum) => wit_uit::AxisRef::Datum(wit::AxisId { raw: datum.raw() }),
        qymcad_pick::AxisRef::Edge(edge) => wit_uit::AxisRef::Edge(sub_out(edge)?),
        qymcad_pick::AxisRef::FaceAxis(face) => wit_uit::AxisRef::FaceAxis(sub_out(face)?),
    })
}

/// What a pick found, as the package writes it; `None` for what no slot of a plugin can want (a crossing of curves,
/// a node of the grid, a glyph or a handle of a layout), which the picker never hands a plugin's tool.
pub(crate) fn hit_out(hit: &Hit) -> Option<wit_uit::Hit> {
    Some(match *hit {
        Hit::Face { item, face, at } => wit_uit::Hit::Face(sub_hit_out(item, face, at)?),
        Hit::Edge { item, edge, at } => wit_uit::Hit::Edge(sub_hit_out(item, edge, at)?),
        Hit::Corner { item, vertex, at } => wit_uit::Hit::Corner(sub_hit_out(item, vertex, at)?),
        Hit::Body { item } => wit_uit::Hit::Body(item_out(item)?),
        Hit::Plane { plane, at } => {
            wit_uit::Hit::Plane(wit_uit::PlaneHit { plane: plane_out(plane), at: point3_out(at) })
        }
        Hit::Axis { axis } => wit_uit::Hit::Axis(axis_out(axis)?),
        Hit::DatumPoint { point, at } => wit_uit::Hit::DatumPoint(wit_uit::DatumPointHit {
            point: wit::PointId { raw: point.raw() },
            at: point3_out(at),
        }),
        Hit::Sketch { sketch, hit } => wit_uit::Hit::Sketch(wit_uit::InSketchHit {
            sketch: wit::SketchId { raw: sketch.raw() },
            hit: sketch_hit_out(&hit)?,
        }),
        Hit::Contour { sketch, contour } => wit_uit::Hit::Contour(wit_uit::ContourHit {
            sketch: wit::SketchId { raw: sketch.raw() },
            contour: wit::ContourId { raw: contour.raw() },
        }),
        Hit::Row { row } => wit_uit::Hit::Row(any_out(row)),
        Hit::Place { place } => wit_uit::Hit::Place(match place {
            EmptyPlace::Space { at } => wit_uit::EmptyPlace::Space(point3_out(at)),
            EmptyPlace::Sheet { sketch, at } => wit_uit::EmptyPlace::Sheet(wit_uit::SheetPlace {
                sketch: wit::SketchId { raw: sketch.raw() },
                at: point2_out(at),
            }),
        }),
        Hit::Glyph { .. } | Hit::Handle { .. } => return None,
    })
}

/// Where the pointer is, as the package writes it.
pub(crate) fn pointer_out(at: &PointerPlace) -> wit_uit::PointerPlace {
    match at {
        PointerPlace::Space(point) => wit_uit::PointerPlace::Space(point3_out(*point)),
        PointerPlace::Sheet(place) => wit_uit::PointerPlace::Sheet(wit_uit::SheetPlace {
            sketch: wit::SketchId { raw: place.sketch.raw() },
            at: point2_out(place.at),
        }),
        PointerPlace::Off => wit_uit::PointerPlace::Off,
    }
}

/// What a tool is reopened on, as the package writes it; `None` for a mate connector, a mate and a record of an
/// add-on's section, which the package does not carry yet.
pub(crate) fn reopen_out(target: &ReopenTarget) -> Option<wit_uit::ReopenTarget> {
    Some(match *target {
        ReopenTarget::Node(node) => wit_uit::ReopenTarget::Node(wit::NodeId { raw: node.raw() }),
        ReopenTarget::Joint(joint) => wit_uit::ReopenTarget::Joint(wit::JointId { raw: joint.raw() }),
        ReopenTarget::Relation(relation) => wit_uit::ReopenTarget::Relation(wit::RelationId { raw: relation.raw() }),
        ReopenTarget::SketchItem(item) => wit_uit::ReopenTarget::SketchItem(any_out(item)),
        ReopenTarget::CompPattern(pattern) => {
            wit_uit::ReopenTarget::CompPattern(wit::CompPatternId { raw: pattern.raw() })
        }
        ReopenTarget::Connector(_) | ReopenTarget::Mate(_) | ReopenTarget::AddOn(_) => return None,
    })
}

/// What an applied step made, as the package writes it.
pub(crate) fn made_out(made: &Made) -> wit_req::Applied {
    wit_req::Applied { made: made.made.iter().map(|id| any_out(*id)).collect(), removed: Vec::new() }
}

fn slot_put_in(put: &wit_uit::SlotPut) -> Result<SlotPut, AnswerFault> {
    Ok(SlotPut { slot: SlotKey::new(&put.slot).map_err(|_| AnswerFault::Code)?, value: slot_value_in(&put.value)? })
}

impl Scope<'_> {
    fn refused(&self, refusal: &wit::Refusal) -> Result<qymcad_doc::Refusal, AnswerFault> {
        self.refusal(refusal).ok_or(AnswerFault::Phrase)
    }

    /// What a tool does with a pick, as its plugin answered.
    pub(crate) fn hit_answer(&self, answer: &wit_uit::HitAnswer) -> Result<HitAnswer, AnswerFault> {
        Ok(match answer {
            wit_uit::HitAnswer::Fill(put) => HitAnswer::Fill(slot_put_in(put)?),
            wit_uit::HitAnswer::Toggle(put) => HitAnswer::Toggle(slot_put_in(put)?),
            wit_uit::HitAnswer::Replace(state) => HitAnswer::Replace(Box::new(state_in(state)?)),
            wit_uit::HitAnswer::Refuse(refusal) => HitAnswer::Refuse(self.refused(refusal)?),
            wit_uit::HitAnswer::Pass => HitAnswer::Pass,
        })
    }

    /// What a press does, as the plugin answered.
    pub(crate) fn press_answer(&self, answer: &wit_uit::PressAnswer) -> Result<PressAnswer, AnswerFault> {
        Ok(match answer {
            wit_uit::PressAnswer::Replace(state) => PressAnswer::Replace(Box::new(state_in(state)?)),
            wit_uit::PressAnswer::Refuse(refusal) => PressAnswer::Refuse(self.refused(refusal)?),
            wit_uit::PressAnswer::Pass => PressAnswer::Pass,
        })
    }

    /// What a tool derives for drawing, as the plugin answered. Lines of a sheet are drawn on the sketch open; with
    /// none open there is no sheet to draw them on.
    pub(crate) fn derived(
        &self,
        derived: &wit_uit::Derived,
        sketch: Option<Id<SketchRec>>,
    ) -> Result<Derived, AnswerFault> {
        let defaults = derived
            .defaults
            .iter()
            .map(|set| {
                Ok(FieldSet {
                    field: FieldKey::new(&set.field).map_err(|_| AnswerFault::Code)?,
                    input: value_input_in(&set.input).map_err(|_| AnswerFault::Request)?,
                })
            })
            .collect::<Result<Vec<FieldSet>, AnswerFault>>()?;
        let hidden = derived
            .hidden
            .iter()
            .map(|field| FieldKey::new(field).map_err(|_| AnswerFault::Code))
            .collect::<Result<Vec<FieldKey>, AnswerFault>>()?;
        let says = derived
            .says
            .iter()
            .map(|notice| self.notice(notice).ok_or(AnswerFault::Phrase))
            .collect::<Result<_, AnswerFault>>()?;
        let handles = derived.handles.iter().map(handle_place).collect::<Result<_, AnswerFault>>()?;
        let offers = derived
            .offers
            .iter()
            .map(|offer| {
                Ok(Offer {
                    field: FieldKey::new(&offer.field).map_err(|_| AnswerFault::Code)?,
                    words: self.phrase(&offer.words).ok_or(AnswerFault::Phrase)?,
                    apart: match offer.apart {
                        wit_uit::Apart::AsSaid => Apart::AsSaid,
                        wit_uit::Apart::FromComponents => Apart::FromComponents,
                    },
                })
            })
            .collect::<Result<_, AnswerFault>>()?;
        let lists = derived
            .lists
            .iter()
            .map(|list| {
                Ok(WordsList {
                    field: FieldKey::new(&list.field).map_err(|_| AnswerFault::Code)?,
                    items: list.items.iter().cloned().map(qymcad_phrase::DisplayName::Given).collect(),
                })
            })
            .collect::<Result<_, AnswerFault>>()?;
        let previews = match &derived.previews {
            wit_uit::Previews::Draft => Previews::Draft,
            wit_uit::Previews::Request(request) => {
                Previews::Request(Box::new(request_in(request).map_err(|_| AnswerFault::Request)?))
            }
        };
        Ok(Derived {
            defaults,
            hidden,
            says,
            // the package says nothing once of its own: a plugin's tool tells what it came to on the plate
            said_once: None,
            // nor words said after its step or at its cancel: the plugin's own words stand on its plate
            said_done: None,
            said_made: None,
            said_unchanged: None,
            said_cancelled: None,
            said_closed: None,
            said_pressed_again: None,
            // the box of a plugin's tool closes by Cancel as Esc steps back
            box_cancel: BoxCancel::StepBack,
            // and Undo with its box up is the field's text or the document's step: no box of a plugin stands at a shape
            // just drawn
            box_undo: BoxUndo::Kept,
            // nor words of a step held: the frame says its own; a choice of its bar keeps its picks
            said_held: None,
            restarts_on: Vec::new(),
            box_anew_on: Vec::new(),
            // nor a step of its take to take back at Esc
            takes_back: qymcad_tool::TakesBack::Nothing,
            handles,
            inputs: ghost_in(&derived.inputs, sketch),
            // The package carries neither a borrowed view, nor a tool told every frame, nor points dragged: a plugin's
            // tool borrows no view, is told of the pointer when it moves and lays its drafts through a preview; nor
            // where a curve drawn starts, which the snap of a sheet reads; nor a choice it cannot take now, which the
            // plugin's own check refuses instead; nor a name of what a slot holds, as its box titles name no part.
            borrows: Borrows::Nothing,
            offers,
            animates: Animates::Still,
            lists,
            // a plugin gives the choices of its groups in its spec: none live
            choices: Vec::new(),
            previews,
            // nor buttons of its bar named, lit or withheld for a take, nor values of a slot laid one by one: its bar
            // shows its spec as declared
            lit: Vec::new(),
            withheld: Vec::new(),
            items: Vec::new(),
            // a plugin's tool lights only what it holds: what a blend reaches along a chain is a blend's of the host
            taken: Vec::new(),
            moving: Vec::new(),
            drawing_from: None,
            closes_at: None,
            // a plugin's tool snaps as the settings say: the package carries no switch of ties
            ties: qymcad_pick::Ties::Held,
            // nor where a switch it has not set stands: a plugin's switches are as its state holds them
            switches: Vec::new(),
            unavailable: Vec::new(),
            // a package's options keep the words of its spec: the wire carries no words for a take
            words: Vec::new(),
            // nor words of no option on the bar: the package carries none
            bar_says: Vec::new(),
            carried: Vec::new(),
            // nor bodies of its own in the view, nor a track: the package carries neither
            lays: None,
            // nor a frame of its own for the view
            stand: None,
            track: None,
            // nor a legend: it lays no bodies to be coloured
            legend: Vec::new(),
            // nor a field greyed: a field a plugin's tool does not use is hidden by its conditions
            inactive: Vec::new(),
            names: Vec::new(),
        })
    }

    /// The request a tool would apply, as the plugin answered.
    pub(crate) fn draft(&self, draft: &wit_uit::Draft) -> Result<Draft, AnswerFault> {
        Ok(match draft {
            wit_uit::Draft::Waiting(wit_uit::Wanted::Slot(slot)) => {
                Draft::Waiting(Wanted::Slot(SlotKey::new(slot).map_err(|_| AnswerFault::Code)?))
            }
            wit_uit::Draft::Waiting(wit_uit::Wanted::Field(field)) => {
                Draft::Waiting(Wanted::Field(FieldKey::new(field).map_err(|_| AnswerFault::Code)?))
            }
            wit_uit::Draft::Ready(wit_uit::Product::Operation(request)) => {
                Draft::Ready(Product::Operation(Box::new(request_in(request).map_err(|_| AnswerFault::Request)?)))
            }
            wit_uit::Draft::Ready(wit_uit::Product::Nothing) => Draft::Ready(Product::Nothing),
            wit_uit::Draft::Refused(refused) => Draft::Refused(DraftRefusal {
                refusal: self.refused(&refused.refusal)?,
                at: input_ref_in(&refused.at)?,
            }),
        })
    }

    /// What follows the pointer, as the plugin answered.
    pub(crate) fn follow(follow: &wit_uit::Follow, sketch: Option<Id<SketchRec>>) -> Follow {
        match follow {
            wit_uit::Follow::Nothing => Follow::Nothing,
            wit_uit::Follow::Ghost(ghost) => Follow::Ghost(ghost_in(ghost, sketch)),
        }
    }
}

/// The input of a tool a refusal of its draft stands at, as the plugin answered.
fn input_ref_in(at: &wit_uit::InputRef) -> Result<InputRef, AnswerFault> {
    Ok(match at {
        wit_uit::InputRef::Field(field) => InputRef::Field(FieldKey::new(field).map_err(|_| AnswerFault::Code)?),
        wit_uit::InputRef::Slot(slot) => InputRef::Slot(SlotKey::new(slot).map_err(|_| AnswerFault::Code)?),
        wit_uit::InputRef::Mode(mode) => InputRef::Mode(ModeKey::new(mode).map_err(|_| AnswerFault::Code)?),
        wit_uit::InputRef::Whole => InputRef::Whole,
    })
}

/// What Esc releases, as the plugin answered.
pub(crate) fn back_in(back: &wit_uit::Back) -> Result<Back, AnswerFault> {
    Ok(match back {
        wit_uit::Back::Released(slot) => Back::Released(SlotKey::new(slot).map_err(|_| AnswerFault::Code)?),
        wit_uit::Back::Replace(state) => Back::Replace(Box::new(state_in(state)?)),
        wit_uit::Back::Nothing => Back::Nothing,
    })
}

/// What follows an applied step, as the plugin answered.
pub(crate) fn after_in(after: &wit_uit::After) -> Result<After, AnswerFault> {
    Ok(match after {
        wit_uit::After::PutDown => After::PutDown,
        wit_uit::After::Continue(state) => After::Continue(Box::new(state_in(state)?)),
    })
}

/// Lines and points a tool draws over the view: lines of space in the world, lines of a sheet in the frame of the
/// sketch open, each at the width of an edge, each point a dot.
fn ghost_in(ghost: &wit_uit::Ghost, sketch: Option<Id<SketchRec>>) -> OverlayList {
    let stroke = Stroke::solid(VIEW_NUMBERS.lines.edge_points);
    let dot = Arc::new(GlyphShape { pieces: vec![GlyphPiece::Disc { centre: ScreenVec::ZERO, radius: GHOST_DOT }] });
    let mut list = OverlayList::new();
    for line in &ghost.lines {
        list = list.with(Overlay::Lines {
            space: Space::World,
            points: Arc::from([point3_in(line.start), point3_in(line.end)]),
            role: OverlayRole::PreviewHelper,
            stroke,
        });
    }
    for point in &ghost.points {
        list = list.with(Overlay::Glyph {
            at: Anchor::World { at: point3_in(*point), shift: ScreenVec::ZERO },
            glyph: Arc::clone(&dot),
            role: OverlayRole::PreviewHelper,
        });
    }
    if let Some(sketch) = sketch {
        let item = ItemRef::Record(AnyId::Sketch(sketch));
        let on_sheet = |p: wit::Point2| Point3 { x: p.x, y: p.y, z: 0.0 };
        for line in &ghost.sheet_lines {
            list = list.with(Overlay::Lines {
                space: Space::Item(item),
                points: Arc::from([on_sheet(line.start), on_sheet(line.end)]),
                role: OverlayRole::PreviewHelper,
                stroke,
            });
        }
        for point in &ghost.sheet_points {
            list = list.with(Overlay::Glyph {
                at: Anchor::Item { item, at: on_sheet(*point), shift: ScreenVec::ZERO },
                glyph: Arc::clone(&dot),
                role: OverlayRole::PreviewHelper,
            });
        }
    }
    list
}

/// A handle of a plugin's tool laid where the plugin says, moved by the amount dragged.
fn handle_place(handle: &wit_uit::HandlePlace) -> Result<HandlePlace, AnswerFault> {
    Ok(HandlePlace {
        item: qymcad_tool::HandleItem::Whole,
        rate: qymcad_tool::HandleRate::AsDragged,
        handle: HandleKey::new(&handle.handle).map_err(|_| AnswerFault::Code)?,
        at: point3_in(handle.at),
        dir: vector_in(handle.dir).unit().ok_or(AnswerFault::Request)?,
    })
}
