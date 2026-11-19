//! The sweep: regions of a profile sketch carried along a path - a contour of another sketch or a chain of edges of a
//! body - added to the body, cut out of it or intersected with it. The one job owned here: the sweep's spec, its
//! hooks, its reopen and its contract.
//!
//! A path sketch of one contour gives that contour at once. A path sketch of several is shown flat and its contour is
//! clicked, the profile's regions staying as they are; the contour, never the sketch, is what the node keeps, so a
//! reopened sweep runs along the contour it was made along.

use qymcad_doc::{
    AnyId, ContourRec, DocView, EdgePath, FeatureCode, FeatureKind, Id, ItemRef, Refusal, RefusalPlace, SketchRec,
    SweepFeature, SweepPath, TopoKind, TopoRef,
};
use qymcad_math::Point3;
use qymcad_notice::Notice;
use qymcad_phrase::{Arg, Phrase, Tone, key};
use qymcad_pick::{Hit, WantKind};
use qymcad_select::{Picked, SubRef};
use qymcad_tool::{
    Borrows, Condition, Derived, Draft, DraftRefusal, HitAnswer, IconId, IconRef, InputRef, ItemGlyph, Lit, OpKind,
    OptionOf, OptionWords, Pick, PressAnswer, PressKey, PressSpec, ProductKind, RefusalKind, ReopenTarget, Reopens,
    Reset, RowKind, Shown, SlotFill, SlotKey, SlotSpec, SlotValue, Takes, ToolContract, ToolHead, ToolRead, ToolSpec,
    ToolStart, ToolState, Upstream, UpstreamChange, ViewRequest, Wanted, WrongAim, usual,
};

use super::SWEEP;
use super::frame::{
    BUDGET, Combines, Framed, Hooks, NOWHERE, Plan, Rise, SlotWords, command_spec, fixture, slab, slot,
};
use super::regions::{Asks, FaceRegions, Held, Regions, closed_contours, contour_item, contour_of_n, contour_value};
use crate::common::{
    PartFault, article, bench, builtin, element_of, picked_names, refused, seen_pick, sketch_on, tool_id,
};

/// The keys of the sweep's spec.
#[derive(Clone, Debug)]
pub(super) struct Keys {
    regions: Regions,
    path: SlotKey,
    /// The pick of the contour of a path sketch of several contours, again.
    path_contour: PressKey,
    combines: Combines,
}

impl Keys {
    fn new() -> Result<Keys, PartFault> {
        Ok(Keys {
            regions: Regions::new()?,
            path: SlotKey::new("path")?,
            path_contour: PressKey::new("path-contour")?,
            combines: Combines::new()?,
        })
    }
}

/// The sweep tool.
pub(super) fn tool() -> Result<Framed<Keys>, PartFault> {
    let keys = Keys::new()?;
    Ok(Framed { spec: spec(&keys)?, hooks: keys })
}

/// The spec: the profile sketch and its regions (the region picker one press away), then the path - the row of a
/// second sketch or a contour of it, or edges of a body clicked in the view - with a reset; how it meets the body. No
/// value: the shape is the sketches'. Two sketches selected before the tool are the profile and the path, in the order
/// selected.
fn spec(keys: &Keys) -> Result<ToolSpec, PartFault> {
    let head = ToolHead {
        name: builtin(key!("cmd-sweep")),
        icon: IconRef::Builtin(IconId::PartSweep),
        help: article("part/03-sweep")?,
    };
    let mut slots = keys.regions.slots(
        Asks { sketch: key!("msg-sweep-pick-profile"), regions: key!("hint-closed-contour") },
        FaceRegions::Taken,
    );
    slots.push(SlotSpec {
        rows: vec![RowKind::Sketch],
        takes: Takes::Many { max: None },
        reset: Reset::Offered,
        ..slot(
            keys.path.clone(),
            SlotWords { ask: key!("msg-sweep-pick-path"), readout: key!("cmd-path-edges-n") },
            vec![WantKind::Edge, WantKind::Contour],
        )
    });
    Ok(ToolSpec {
        modes: vec![keys.combines.modes()],
        presses: vec![contour_pick(&keys.path_contour, &keys.path, key!("cmd-open-path-flat"))],
        slots,
        reopens: vec![Reopens::Node(FeatureCode::Sweep)],
        ..command_spec(tool_id(&bench()?, SWEEP)?, head, ProductKind::Operation(OpKind::Feature(FeatureCode::Sweep)))
    })
}

/// THE PICK OF A CONTOUR on the bar, once `slot` holds what it picks among: lit while its contour is picked on the flat
/// sheet, its words the contour held of how many ("contour 2/3 - pick"), offered only where there are two or more, as
/// the released bar offered the pick of the profile's contour and of the path's.
fn contour_pick(key: &PressKey, slot: &SlotKey, hint: qymcad_phrase::Key) -> PressSpec {
    PressSpec {
        key: key.clone(),
        word: builtin(key!("cmd-pick-contours")),
        icon: Some(IconRef::Glyph(ItemGlyph::Polygon)),
        shown: Shown::When(Condition::Filled(slot.clone())),
        hint: Some(builtin(hint)),
    }
}

/// A pick of a contour as it stands: what it picks among, the contour held, and whether it is being picked.
struct ContourPick {
    /// The contours it picks among.
    candidates: Vec<Id<ContourRec>>,
    /// The contour held.
    held: Option<Id<ContourRec>>,
    /// Lit while its contour is picked.
    lit: Lit,
}

/// The pick of a contour `key` laid on the bar for this take: its words and its light, or withheld where it has fewer
/// than two contours to pick among.
fn lay_pick(key: &PressKey, pick: Option<ContourPick>, derived: &mut Derived) {
    let Some(pick) = pick.filter(|pick| pick.candidates.len() > 1) else {
        derived.withheld.push(key.clone());
        return;
    };
    let word = contour_of_n(key!("cmd-pick-contour-n"), &pick.candidates, pick.held);
    derived.words.push(OptionWords { of: OptionOf::Press(key.clone()), word, hint: None });
    if pick.lit == Lit::On {
        derived.lit.push(key.clone());
    }
}

/// What the path slot holds, as the path of a sweep.
enum PathHeld {
    /// A path.
    Path(SweepPath),
    /// A sketch of several contours: one of them is to be clicked on its sheet.
    Choose(Id<SketchRec>),
    /// Nothing that makes a path.
    Nothing,
}

impl Keys {
    /// The path the path slot holds: a contour clicked; the one contour of a sketch picked as its row (a sketch of
    /// several asks which); or the edges picked, all of the body of the first.
    fn path_of(&self, state: &ToolState, read: &ToolRead<'_>) -> PathHeld {
        let values = state.values(&self.path);
        if let Some(contour) = values.iter().find_map(contour_value) {
            return PathHeld::Path(SweepPath::Contour(contour));
        }
        if let Some(sketch) = values.iter().find_map(SlotValue::sketch) {
            return match contours(read.doc, sketch).as_slice() {
                [one] => PathHeld::Path(SweepPath::Contour(*one)),
                _ => PathHeld::Choose(sketch),
            };
        }
        let edges: Vec<_> = values.iter().filter_map(element_of).filter(|e| e.sub.kind() == TopoKind::Edge).collect();
        let Some(body) = edges.first().map(|edge| edge.sub.body()) else { return PathHeld::Nothing };
        let picks = edges.iter().filter(|edge| edge.sub.body() == body).map(|edge| seen_pick(read, *edge)).collect();
        PathHeld::Path(SweepPath::Edges(EdgePath { body, edges: TopoRef::picks(picks) }))
    }

    /// The pick of the path's contour on the bar: its words, lit while its contour is picked, withheld where the
    /// sketch has one contour to pick (or the path is a run of edges). The profile's contours are clicked in the view.
    fn contour_picks(&self, state: &ToolState, read: &ToolRead<'_>, derived: &mut Derived) {
        let path = match self.path_of(state, read) {
            PathHeld::Choose(sketch) => {
                Some(ContourPick { candidates: contours(read.doc, sketch), held: None, lit: Lit::On })
            }
            PathHeld::Path(SweepPath::Contour(contour)) => read.doc.sketch_of(AnyId::Contour(contour)).map(|sketch| {
                ContourPick { candidates: contours(read.doc, sketch), held: Some(contour), lit: Lit::Off }
            }),
            PathHeld::Path(SweepPath::Edges(_)) | PathHeld::Nothing => None,
        };
        lay_pick(&self.path_contour, path, derived);
    }
}

/// Every contour of a sketch, open or closed: a path is a run of curves end to end.
fn contours(doc: DocView<'_>, sketch: Id<SketchRec>) -> Vec<Id<ContourRec>> {
    doc.sketch(sketch).map_or_else(Vec::new, |s| s.contours.iter().map(|c| c.id).collect())
}

impl Hooks for Keys {
    /// A profile of no closed contour selected before the sweep is refused and the sweep is not taken, as released
    /// (`start_sweep_cmd`: "The profile sketch has no closed contour", the command not opened and not waiting).
    fn start(&self, spec: &ToolSpec, start: &ToolStart, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let state = usual::start_from_selection(spec, start);
        let open = |sketch| closed_contours(read.doc, sketch).is_empty();
        if state.values(&self.regions.sketch).iter().filter_map(SlotValue::sketch).any(open) {
            return Err(refused(key!("msg-profile-no-contour"), RefusalPlace::Whole));
        }
        Ok(self.regions.start(state, read.doc))
    }

    /// A contour of a sketch other than the profile's is the path, clicked on its sheet: it takes the place of what the
    /// path held; one of a sketch of another part is refused. Anything else goes by the rule of the profile.
    fn hit(&self, spec: &ToolSpec, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        if let Hit::Contour { sketch, contour } = pick.on
            && let Some(profile) = self.regions.sketch_of(state)
            && profile != sketch
        {
            // a path of a sketch of another part is refused, as its region would be ([`foreign_face_refused`])
            let put = HitAnswer::Fill(qymcad_tool::SlotPut { slot: self.path.clone(), value: contour_item(contour) });
            if let Some(refused) = crate::common::foreign_face_refused(&put, read) {
                return refused;
            }
            let mut next = state.clone();
            next.slots.insert(self.path.clone(), SlotFill { values: vec![contour_item(contour)] });
            return HitAnswer::Replace(Box::new(next));
        }
        self.regions.hit(spec, state, pick, read)
    }

    fn request(&self, spec: &ToolSpec, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        let inputs = match usual::inputs(spec, state) {
            Ok(inputs) => inputs,
            Err(wanted) => return Draft::Waiting(wanted),
        };
        let PathHeld::Path(path) = self.path_of(state, read) else {
            return Draft::Waiting(Wanted::Slot(self.path.clone()));
        };
        // a path of the profile's own sketch is refused in the released words (`apply_sweep_cmd`)
        if let SweepPath::Contour(contour) = path
            && read.doc.sketch_of(AnyId::Contour(contour)).is_some()
            && read.doc.sketch_of(AnyId::Contour(contour)) == self.regions.sketch_of(state)
        {
            let refusal = refused(key!("msg-profile-path-differ"), RefusalPlace::Whole);
            return Draft::Refused(DraftRefusal { refusal, at: InputRef::Slot(self.path.clone()) });
        }
        let combine = self.combines.combine(inputs.choice(&self.combines.group));
        let kind = FeatureKind::Sweep(SweepFeature {
            faces: self.regions.faces(state, read),
            profiles: self.regions.contours(state),
            path,
            combine,
        });
        crate::common::node_draft(inputs, read, kind)
    }

    /// The profile, the path - the contour it runs along, or its edges - and the combine mode read back.
    fn reopen(&self, spec: &ToolSpec, target: &ReopenTarget, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let mut state = usual::reopen_from_values(spec, target, &read.doc)?;
        let ReopenTarget::Node(node) = target else { return Ok(state) };
        let Some(FeatureKind::Sweep(sweep)) = read.doc.node(*node).map(|n| &n.kind) else { return Ok(state) };
        self.regions.put_back(&mut state, Held { contours: &sweep.profiles, faces: &sweep.faces }, read.doc);
        let path = match &sweep.path {
            SweepPath::Contour(contour) => vec![contour_item(*contour)],
            SweepPath::Edges(edges) => picked_names(&edges.edges)
                .into_iter()
                .map(|name| {
                    SlotValue::Item(Picked {
                        item: ItemRef::Body(edges.body),
                        sub: Some(SubRef::edge(edges.body, name)),
                    })
                })
                .collect(),
        };
        state.slots.insert(self.path.clone(), SlotFill { values: path });
        state.modes.insert(self.combines.group.clone(), self.combines.choice(sweep.combine).clone());
        Ok(state)
    }

    /// The pick of the path's contour opened again: the path
    /// slot holds its sketch once more, so its sheet is shown flat and a contour of it is clicked.
    fn pressed(&self, state: &ToolState, press: &PressKey, read: &ToolRead<'_>) -> PressAnswer {
        if *press != self.path_contour {
            return PressAnswer::Pass;
        }
        let PathHeld::Path(SweepPath::Contour(contour)) = self.path_of(state, read) else { return PressAnswer::Pass };
        let Some(sketch) = read.doc.sketch_of(AnyId::Contour(contour)) else { return PressAnswer::Pass };
        let mut next = state.clone();
        let whole = SlotValue::Item(Picked::whole(ItemRef::Record(AnyId::Sketch(sketch))));
        next.slots.insert(self.path.clone(), SlotFill { values: vec![whole] });
        PressAnswer::Replace(Box::new(next))
    }

    /// The sheet of a path sketch of several contours shown flat while its contour is clicked, and said so; else the
    /// sheet of the profile while its regions are picked. The bar names the profile sketch ("Profile: name") and a path
    /// sketch by its name, as the released bar did; a path of edges stays counted ("edges: n").
    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let profile =
            usual::SlotNaming { slot: self.regions.sketch.clone(), words: key!("cmd-profile-is"), arg: "name" };
        let path = usual::SlotNaming { slot: self.path.clone(), words: key!("free-words"), arg: "text" };
        // a contour of the path (one clicked, or the one a reopened sweep goes along) is named by its sketch
        let path_words = |value: &SlotValue| match contour_value(value) {
            Some(contour) => read
                .doc
                .sketch_of(AnyId::Contour(contour))
                .map(|sketch| qymcad_doc::display_name_arg(&read.doc, AnyId::Sketch(sketch))),
            None => usual::value_words(&read.doc, value),
        };
        let path_held = state.values(&self.path).first().and_then(path_words);
        let words: Vec<OptionWords> = usual::named_readout(&read.doc, state, &profile)
            .into_iter()
            .chain(usual::slot_readout(state, &path, path_held))
            .collect();
        let mut derived = match self.path_of(state, read) {
            PathHeld::Choose(sketch) => {
                let what = Arg::Phrase(Box::new(Phrase::new(key!("g-slot-path"))));
                let phrase = Phrase::new(key!("g-contour-pick-of")).with("what", what);
                let says = vec![Notice { tone: Tone::Info, phrase }];
                Derived { borrows: Borrows::View(ViewRequest::Flat(sketch)), says, words, ..Derived::default() }
            }
            PathHeld::Path(_) | PathHeld::Nothing => {
                Derived { borrows: self.regions.borrows(state), words, ..Derived::default() }
            }
        };
        self.contour_picks(state, read, &mut derived);
        derived
    }
}

/// A bar standing on the base plane XY from the origin, 40 up, its square `side` across.
fn bar(side: f64) -> qymcad_tool::Outcome {
    slab(Plan { width: side, depth: side }, Rise { bottom: 0.0, top: 40.0 })
}

/// The contract: the square of 10 on XY (the first sketch) swept along the straight line of 40 up the front plane
/// (the second sketch, its one contour), both selected before the tool in that order - a bar of 10 x 10 x 40; a click
/// on nothing refused; a cut or an intersection with no body refused; the square's first dimension set to 20 makes the
/// bar wider. Along an edge of a body: the square of 4 on the side plane over the block's top front edge, swept along
/// that edge clicked in the view and added to the block, lays a rail of 4 x 4 x 40 on it, 12640 mm^3 in all, as the
/// released contract held it; the top front and the top back edges, which do not join, taken together are refused in
/// the words of a path whose edges are apart.
pub(super) fn contract(keys: &Keys) -> Result<ToolContract, PartFault> {
    let rail = qymcad_tool::Outcome::Body(qymcad_tool::BodyOutcome {
        volume: 12640.0,
        faces: Some(8),
        edges: Some(18),
        bounds: qymcad_math::Box3::of_points([Point3::ORIGIN, Point3 { x: 40.0, y: 30.0, z: 14.0 }]),
    });
    Ok(ToolContract {
        taken: qymcad_tool::TakenBy::Command,
        fixtures: vec![
            qymcad_tool::FixtureCase {
                fixture: fixture("square-over-edge")?,
                picks: vec![qymcad_tool::Aim::Edge(Point3 { x: 20.0, y: 0.0, z: 10.0 })],
                outcome: qymcad_tool::ModeOutcome::Builds(rail),
                mode: Some(qymcad_tool::ModeIs {
                    group: keys.combines.group.clone(),
                    choice: keys.combines.add.clone(),
                }),
            },
            qymcad_tool::FixtureCase {
                fixture: fixture("square-over-edge")?,
                picks: vec![
                    qymcad_tool::Aim::Edge(Point3 { x: 20.0, y: 0.0, z: 10.0 }),
                    qymcad_tool::Aim::Edge(Point3 { x: 20.0, y: 30.0, z: 10.0 }),
                ],
                outcome: qymcad_tool::ModeOutcome::Refuses(RefusalKind::Said(builtin(key!("kernel-path-edges-apart")))),
                mode: Some(qymcad_tool::ModeIs {
                    group: keys.combines.group.clone(),
                    choice: keys.combines.add.clone(),
                }),
            },
        ],
        items: Vec::new(),
        sequences: Vec::new(),
        reopened: Vec::new(),
        switches: Vec::new(),
        tool: tool_id(&bench()?, SWEEP)?,
        fixture: fixture("sweep-straight")?,
        picks: Vec::new(),
        wrong: vec![WrongAim { aim: qymcad_tool::Aim::Space(NOWHERE), refused: RefusalKind::Missed }],
        typical: Vec::new(),
        words: Vec::new(),
        modes: keys.combines.cases(&bar(10.0)),
        result: bar(10.0),
        node: Some(FeatureCode::Sweep),
        undo: Some(builtin(key!("f-sweep"))),
        undo_steps: 1,
        kernel_refusal: None,
        // the square's first dimension, its width, set to 20: the bar grows wider, its depth stays 10 (the square is two
        // sizes, not one)
        upstream: Some(Upstream {
            change: UpstreamChange::SketchDimension { to: 20.0 },
            outcome: slab(Plan { width: 20.0, depth: 10.0 }, Rise { bottom: 0.0, top: 40.0 }),
        }),
        dependency: Some(sketch_on(Point3 { x: 5.0, y: 5.0, z: 40.0 })?.making(bar(10.0))),
        contexts: Vec::new(),
        curves: Vec::new(),
        budget: BUDGET,
        skips: Vec::new(),
    })
}

/// The sweep and its contract.
pub(super) fn made() -> Result<super::Made, PartFault> {
    let made = tool()?;
    let contract = contract(&made.hooks)?;
    Ok(super::Made { tool: std::sync::Arc::new(made), contract })
}
