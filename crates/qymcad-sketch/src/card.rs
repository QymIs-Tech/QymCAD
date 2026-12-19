//! The panel of the sketch open, as the Sketch workbench declares it: a section of the properties standing while a
//! sketch is open, whatever is picked. The one job owned here: the rows of that panel as data and what its buttons
//! ask, so the interface draws them with its own widgets and a value edited in it goes through the same check and the
//! same operation as a dimension's box at the geometry.
//!
//! It reads as the released panel of a sketch read: its name, the plane it lies on, how many contours it closes, how
//! many points and constraints it holds, the line of its degrees of freedom in the tone of where it stands (yellow
//! while points can still move, green when nothing can, red while constraints argue), the button of the parameters,
//! how the sketch is worked, then its constraints and dimensions - a dimension as a value row, every other constraint
//! as an item of a list that lights it in the view. The origin, the axes and their pins are the sketch's own and are
//! not listed or counted, nor the constraints a figure holds itself by, nor the turn of a rectangle.

use std::collections::BTreeSet;

use qymcad_doc::{
    AnyId, BasePlane, ConstraintKind, ConstraintRec, ContourAsked, DependencyIndex, DimMode, DimensionValue, EntityRec,
    Evaluation, Id, Name, NameLinks, RoundSize, SketchPlane, SketchRec, Touch, ValueInput, ValueKey, body_part_name,
    display_name,
};
use qymcad_math::Length;
use qymcad_notice::Notice;
use qymcad_ops::SketchFreedom;
use qymcad_ops::{DeleteItems, OpRequest, SetDimMode, SketchItems, SketchOp, Stitch, rename_request, stitched_points};
use qymcad_phrase::{Arg, DisplayName, Key, Measure, MessageKey, Phrase, Precision, Tone, key};
use qymcad_pick::{ShowConstraints, SketchKind, WantKind};
use qymcad_scheme::Role;
use qymcad_tool::{
    ActOutcome, BenchAsk, BenchView, ButtonDoes, ButtonRow, DeclaredPanel, DialogKey, IconRef, ItemButton, ItemDelete,
    ItemExtras, ItemGlyph, ItemLit, ListItem, ListPicked, ListRow, Lit, NameEmpty, NameRow, PanelCode, PanelSlot,
    PanelSpec, RowCode, SwitchSet, TintedRow, ToggleRow, UiEvent, UiRow,
};

use crate::badge::BadgeTone;
use crate::common::{CurveNames, SHOW_CONSTRAINTS};
use crate::constraint_badges::Standings;
use crate::reading::Known;
use qymcad_tool::kit::KitFault;

/// The points of the screen two points of curves stand within to be stitched into one (released: 10 px).
const STITCH_POINTS: f64 = 10.0;
/// The least reach of a stitch, mm (released: 1e-4).
const STITCH_LEAST_MM: f64 = 1e-4;
/// The most reach of a stitch, mm (released: 1 mm, so a zoomed-out view never stitches what was drawn apart).
const STITCH_MOST_MM: f64 = 1.0;
/// The glyph of the ruler of a row of the list, named in the advice of a conflict (the phosphor ruler, `ph::RULER`).
const RULER_GLYPH: &str = "\u{E6B8}";
/// The glyph of the trash of a row of the list, named in the hint of the list (the phosphor trash, `ph::TRASH`).
const TRASH_GLYPH: &str = "\u{E4A6}";

/// The dialog of the parameters of the document, as the program names it.
const PARAMS_DIALOG: &str = "params";

/// The codes of the panel and of the rows that answer events.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CardCodes {
    /// The panel.
    panel: PanelCode,
    /// The name of the sketch.
    name: RowCode,
    /// The list of the constraints.
    list: RowCode,
    /// The button of the parameters.
    params: RowCode,
    /// The button that stitches the points standing together.
    stitch: RowCode,
    /// The toggle of the badges of the constraints shown.
    show: RowCode,
    /// The toggle of the dimensions shown.
    show_dims: RowCode,
    /// The dialog of the parameters.
    dialog: DialogKey,
}

impl CardCodes {
    /// The codes, checked once.
    pub(crate) fn new() -> Result<CardCodes, KitFault> {
        let row = |text: &'static str| RowCode::new(text).map_err(KitFault::from);
        Ok(CardCodes {
            panel: PanelCode::new("sketch").map_err(KitFault::from)?,
            name: row("name")?,
            list: row("constraints")?,
            params: row("params")?,
            stitch: row("stitch")?,
            show: row(SHOW_CONSTRAINTS)?,
            show_dims: row(crate::common::SHOW_DIMENSIONS)?,
            dialog: DialogKey::new(PARAMS_DIALOG).map_err(KitFault::from)?,
        })
    }

    /// Whether `panel` is this panel.
    pub(crate) fn is(&self, panel: &PanelCode) -> bool {
        self.panel == *panel
    }

    /// The panel as the registrar takes it: in the place of the cards, while a sketch is open.
    pub(crate) fn spec(&self) -> PanelSpec {
        PanelSpec { key: self.panel.clone(), slot: PanelSlot::Cards, title: MessageKey::Builtin(key!("sk-props")) }
    }
}

/// The rows of the panel of the sketch open, as the released panel of a sketch in editing read (`sketch_props`): its
/// name typed in place, the plane it lies on, its contours, the file it was read from; the counts, the line of its
/// freedom and what argues; the switch of the badges, the parameters, the stitch; then every constraint and dimension
/// in the order laid, each marked where it argues or repeats, a distance and an angle with their values, deleted from
/// its own row.
pub(crate) fn content(view: &BenchView<'_>, codes: &CardCodes, known: impl Fn(&SketchRec) -> Known) -> DeclaredPanel {
    let Some(sketch) = view.sketch.and_then(|id| view.doc.sketch(id)) else {
        return DeclaredPanel { rows: Vec::new() };
    };
    let known = known(sketch);
    let mut rows = head(view, sketch, &codes.name, &known.lineage);
    // a point made for a dimension is the dimension's own, not counted as the person's
    let own_points =
        sketch.points.iter().filter(|point| !sketch.frame.holds(point.id) && point.made.is_drawn()).count();
    let listed_count = sketch.constraints.iter().filter(|c| is_listed(sketch, c)).count();
    rows.push(UiRow::Note(
        Phrase::new(key!("sk-counts")).with("np", Arg::count(own_points)).with("nc", Arg::count(listed_count)),
    ));
    let reading = &known.reading;
    if let Some(reading) = reading {
        rows.extend(freedom_rows(&reading.freedom));
    }
    rows.push(UiRow::Line);
    rows.push(UiRow::Toggle(ToggleRow {
        id: codes.show.clone(),
        word: MessageKey::Builtin(key!("sk-show-constraints")),
        is: shown_lit(crate::constraint_badges::shown_constraints(view.switches)),
        hint: Some(MessageKey::Builtin(key!("sk-show-constraints-hint"))),
    }));
    rows.push(UiRow::Toggle(ToggleRow {
        id: codes.show_dims.clone(),
        word: MessageKey::Builtin(key!("sk-show-dimensions")),
        is: shown_lit(crate::dimension_marks::shown_dimensions(view.switches)),
        hint: Some(MessageKey::Builtin(key!("sk-show-dimensions-hint"))),
    }));
    rows.push(UiRow::Line);
    rows.push(UiRow::Button(ButtonRow {
        word: MessageKey::Builtin(key!("sk-params-btn")),
        icon: Some(IconRef::Glyph(ItemGlyph::Function)),
        does: ButtonDoes::Event(codes.params.clone()),
        hint: Some(MessageKey::Builtin(key!("sk-params-hint"))),
        can: qymcad_tool::ButtonCan::Pressable,
    }));
    rows.push(UiRow::Button(ButtonRow {
        word: MessageKey::Builtin(key!("sk-stitch-btn")),
        icon: Some(IconRef::Glyph(ItemGlyph::Link)),
        does: ButtonDoes::Event(codes.stitch.clone()),
        hint: Some(MessageKey::Builtin(key!("sk-merge-ends-hint"))),
        can: qymcad_tool::ButtonCan::Pressable,
    }));
    rows.push(UiRow::Note(Phrase::new(key!("sk-welcome"))));
    rows.push(UiRow::Line);
    rows.push(UiRow::Heading(Phrase::new(key!("sk-constraints-and-dims"))));
    rows.push(UiRow::Note(Phrase::new(key!("sk-list-hint")).with("icon", Arg::Text(TRASH_GLYPH.to_owned()))));
    if listed_count == 0 {
        rows.push(UiRow::Note(Phrase::new(key!("sk-not-yet"))));
    }
    let unjudged = Standings::default();
    let standings = reading.as_ref().map_or(&unjudged, |reading| &reading.standings);
    rows.extend(listed(sketch, standings, codes, &InBox { editing: view.editing, evaluation: view.evaluation }));
    DeclaredPanel { rows }
}

/// THE HEAD OF THE PANEL OF A SKETCH, open or not: its name typed in
/// place (row `name`), what it is built on and what is built on it, the plane it lies on, how many contours it closes,
/// and the file it was read from with its size (`sk-source`).
pub(crate) fn head(view: &BenchView<'_>, sketch: &SketchRec, name: &RowCode, lineage: &[UiRow]) -> Vec<UiRow> {
    let shown = display_name(&view.doc, AnyId::Sketch(sketch.id));
    let mut rows = vec![UiRow::Name(NameRow {
        id: name.clone(),
        caption: MessageKey::Builtin(key!("pp-name")),
        name: shown,
        empty: NameEmpty::Refused,
    })];
    rows.extend(lineage.iter().cloned());
    rows.push(UiRow::Line);
    rows.push(UiRow::Note(Phrase::new(key!("sk-on")).with("what", plane_words(view, sketch))));
    rows.push(UiRow::Heading(
        Phrase::new(key!("sk-contours-n")).with("n", Arg::count(sketch.usable_contours(ContourAsked::Region).count())),
    ));
    if let Some(source) = sketch.source.and_then(|id| view.doc.source(id)) {
        let bytes = qymcad_value::count32(source.bytes.len());
        let kb = Measure { value: f64::from(bytes) / 1024.0, precision: Precision::Tenths };
        rows.push(UiRow::Note(
            Phrase::new(key!("sk-source"))
                .with("name", Arg::Text(source.file_name.clone()))
                .with("kb", Arg::Number(kb)),
        ));
    }
    rows
}

/// What the node of `sketch` is built on (nodes and sketches) and what nodes are built on it, each under its caption,
/// one a line. A sketch's node makes no names of faces or edges, so what is
/// built on it through a name is none and the lines follow the document alone: they are remembered by its key.
pub(crate) fn lineage(view: &BenchView<'_>, sketch: &SketchRec) -> Vec<UiRow> {
    let Some(node) = qymcad_doc::node_holding(view.doc, AnyId::Sketch(sketch.id)) else {
        return Vec::new();
    };
    let id = AnyId::Node(node.id);
    let index = DependencyIndex::of(view.doc, NameLinks::Table(view.facts.names()));
    let built_on: BTreeSet<AnyId> = index
        .refs_of(id)
        .map(|refs| refs.ids().filter(|on| matches!(on, AnyId::Node(_) | AnyId::Sketch(_))).collect())
        .unwrap_or_default();
    // an extrusion reads the contours of the sketch, not its node: what is built on the sketch is what refers to
    // either
    // each reader as the node it stands for: a sketch or a datum reading the sketch by its own node
    let nodes = qymcad_doc::RecordNodes::of(view.doc);
    let dependents: BTreeSet<AnyId> = index.reader_nodes(node, &nodes).into_iter().map(AnyId::Node).collect();
    let mut rows = Vec::new();
    let mut listed = |caption: Key, items: BTreeSet<AnyId>| {
        if items.is_empty() {
            return;
        }
        rows.push(UiRow::Note(Phrase::new(caption)));
        rows.extend(items.into_iter().map(|item| {
            UiRow::Note(Phrase::new(key!("chain-item")).with("name", display_name(&view.doc, item).into()))
        }));
    };
    listed(key!("fp-built-on"), built_on);
    listed(key!("fp-dependents"), dependents);
    rows
}

/// The state of a switch of the marks shown (the badges of the constraints, the dimensions), as the person set it.
fn shown_lit(shown: ShowConstraints) -> Lit {
    match shown {
        ShowConstraints::All => Lit::On,
        ShowConstraints::ConflictsOnly => Lit::Off,
    }
}

/// The line of the degrees of freedom in the colour of where the sketch stands, and what it means under it: how many
/// constraints argue (an error) and what to do about it, how many dimensions repeat the others while nothing argues
/// (the colour of a note), how many sizes are short, how many parts of the sketch the solve left unsolved (the colour
/// of a note), as the released panel drew them.
fn freedom_rows(freedom: &SketchFreedom) -> Vec<UiRow> {
    let mut rows = vec![UiRow::Tinted(freedom_line(freedom))];
    if freedom.conflicts > 0 {
        let argue = Phrase::new(key!("sk-conflicts-n")).with("n", Arg::count(freedom.conflicts));
        rows.push(UiRow::Say(Notice { tone: Tone::Error, phrase: argue }));
        rows.push(UiRow::Note(Phrase::new(key!("sk-conflict-advice")).with("icon", Arg::Text(RULER_GLYPH.to_owned()))));
    } else if freedom.redundant > 0 {
        let repeats = Phrase::new(key!("sk-redundant-n")).with("n", Arg::count(freedom.redundant));
        rows.push(UiRow::Tinted(TintedRow { role: Role::Note, words: repeats, hint: None }));
    }
    if freedom.free > 0 {
        rows.push(UiRow::Note(Phrase::new(key!("sk-dof-n")).with("n", Arg::count(freedom.free))));
    }
    if freedom.unsolved > 0 {
        let left = Phrase::new(key!("sk-unsolved-left")).with("n", Arg::count(freedom.unsolved));
        rows.push(UiRow::Tinted(TintedRow { role: Role::Note, words: left, hint: None }));
    }
    rows
}

/// The line of the degrees of freedom in the colour of where the sketch stands, small, with no mark:
/// the colour of a sketch free to move while points can, of a sketch held when nothing can (softer
/// while dimensions repeat the others), of an error while constraints argue.
pub(crate) fn freedom_line(freedom: &SketchFreedom) -> TintedRow {
    let (state, role) = if freedom.conflicts > 0 {
        (key!("dof-conflict"), Role::Error)
    } else if freedom.free > 0 {
        (key!("dof-underdefined"), Role::Underdefined)
    } else if freedom.redundant > 0 {
        (key!("dof-defined-ref"), Role::OkSoft)
    } else {
        (key!("dof-fully-defined"), Role::Ok)
    };
    let line = Phrase::new(key!("dof-line"))
        .with("n", Arg::count(freedom.free))
        .with("state", Arg::Phrase(Box::new(Phrase::new(state))));
    TintedRow { role, words: line, hint: None }
}

/// The words of the plane a sketch lies on.
fn plane_words(view: &BenchView<'_>, sketch: &SketchRec) -> Arg {
    let phrase = match &sketch.plane {
        SketchPlane::World(BasePlane::Xy) => Phrase::new(key!("sk-plane-xy")),
        SketchPlane::World(BasePlane::Xz) => Phrase::new(key!("sk-plane-xz")),
        SketchPlane::World(BasePlane::Yz) => Phrase::new(key!("sk-plane-yz")),
        SketchPlane::Datum(plane) => {
            Phrase::new(key!("sk-on-work-plane")).with("name", display_name(&view.doc, AnyId::Plane(*plane)).into())
        }
        SketchPlane::Face { body, face: _ } => {
            let part = body_part_name(&view.doc, *body).unwrap_or_else(|| DisplayName::Given(String::new()));
            Phrase::new(key!("sk-on-body-face")).with("name", part.into())
        }
    };
    Arg::Phrase(Box::new(phrase))
}

/// What a row of the panel asks: the button of the parameters opens their window; the name typed renames the sketch
/// as the tree renames it; the switch of the badges sets the switch the view reads; the stitch makes one the points of
/// curves standing 10 points of the screen apart, at most 1 mm,
/// and says how many; a row of the list picked selects its constraint, its trash
/// deletes it at once, one step, its ruler makes the dimension a
/// reference when the others hold what it holds, else refuses in words.
pub(crate) fn event(event: &UiEvent, view: &BenchView<'_>, codes: &CardCodes) -> ActOutcome {
    let Some(sketch) = view.sketch.and_then(|id| view.doc.sketch(id)) else { return ActOutcome::default() };
    let constraint_of = |picked: &ListPicked| {
        (picked.row == codes.list)
            .then(|| sketch.constraints.iter().find(|c| item_code(c).as_ref() == Some(&picked.item)))
            .flatten()
    };
    let asks = match event {
        UiEvent::Button(row) if *row == codes.params => vec![BenchAsk::Dialog(codes.dialog.clone())],
        UiEvent::Button(row) if *row == codes.stitch => stitch(sketch, view),
        UiEvent::Renamed(renamed) if renamed.row == codes.name => rename(view, sketch, &renamed.text),
        UiEvent::Toggled(toggled) if toggled.row == codes.show => show_switch(SHOW_CONSTRAINTS, toggled.is),
        UiEvent::Toggled(toggled) if toggled.row == codes.show_dims => {
            show_switch(crate::common::SHOW_DIMENSIONS, toggled.is)
        }
        UiEvent::ListPicked(picked) => {
            constraint_of(picked).map(|c| vec![BenchAsk::Pick(AnyId::Constraint(c.id))]).unwrap_or_default()
        }
        UiEvent::ListDeleted(picked) => constraint_of(picked)
            .map(|c| {
                let items = SketchItems { constraints: vec![c.id], ..SketchItems::default() };
                let delete = SketchOp::DeleteItems(DeleteItems { sketch: sketch.id, items });
                vec![BenchAsk::Operation(OpRequest::Sketch(delete))]
            })
            .unwrap_or_default(),
        UiEvent::ListPressed(picked) => {
            constraint_of(picked).map(|c| to_reference(sketch, view.evaluation, c.id)).unwrap_or_default()
        }
        UiEvent::Button(_)
        | UiEvent::ChoiceMade(_)
        | UiEvent::Toggled(_)
        | UiEvent::ListOpened(_)
        | UiEvent::ListChosen(_)
        | UiEvent::Renamed(_)
        | UiEvent::Numbered(_)
        | UiEvent::TextGiven(_)
        | UiEvent::FolderChosen(_)
        | UiEvent::ListCarried(_)
        | UiEvent::ListCarriedOut(_)
        | UiEvent::ListTicked(_) => Vec::new(),
    };
    ActOutcome { asks }
}

/// The stitch of the points of curves of `sketch` standing within 10 points of the screen at the zoom of `view`, at
/// most 1 mm, counted with the numbers and the solver of `view` as the stitch takes its pairs: the step and how many
/// points it made one with another, or that it found none, asking no step.
fn stitch(sketch: &SketchRec, view: &BenchView<'_>) -> Vec<BenchAsk> {
    let within = Length::mm(view.zoom.on_screen(STITCH_POINTS).clamp(STITCH_LEAST_MM, STITCH_MOST_MM));
    let n = stitched_points(sketch, within, view.evaluation, view.probe);
    if n == 0 {
        return vec![BenchAsk::Say(Notice { tone: Tone::Info, phrase: Phrase::new(key!("sk-no-coincident-points")) })];
    }
    let stitched = Phrase::new(key!("sk-stitched-n")).with("n", Arg::count(n));
    vec![
        BenchAsk::Operation(OpRequest::Sketch(SketchOp::Stitch(Stitch { sketch: sketch.id, within }))),
        BenchAsk::Say(Notice { tone: Tone::Info, phrase: stitched }),
    ]
}

/// The name typed for `sketch`: renamed as the tree renames it, its node with it; a name left as it is asks nothing.
pub(crate) fn rename(view: &BenchView<'_>, sketch: &SketchRec, text: &str) -> Vec<BenchAsk> {
    let record = qymcad_doc::node_holding(view.doc, AnyId::Sketch(sketch.id))
        .map_or(AnyId::Sketch(sketch.id), |node| AnyId::Node(node.id));
    rename_request(view.doc, record, Name::Given(text.to_owned()), &|name| view.words.name(name))
        .map(BenchAsk::Operation)
        .into_iter()
        .collect()
}

/// The switch of the marks shown, `code` (the badges, the dimensions), set from the panel.
fn show_switch(code: &str, lit: Lit) -> Vec<BenchAsk> {
    crate::common::path_switch(code)
        .ok()
        .map(|switch| vec![BenchAsk::Switch(SwitchSet { switch, lit })])
        .unwrap_or_default()
}

/// The dimension `constraint` made a reference, and so said.
fn to_reference(sketch: &SketchRec, evaluation: &Evaluation, constraint: Id<ConstraintRec>) -> Vec<BenchAsk> {
    if qymcad_ops::as_reference(sketch, evaluation, constraint) == qymcad_ops::AsReference::TakesFreedom {
        return vec![BenchAsk::Say(Notice { tone: Tone::Refusal, phrase: Phrase::new(key!("sk-cannot-be-driven")) })];
    }
    let set = SetDimMode { sketch: sketch.id, constraint, mode: DimMode::Driven };
    vec![
        BenchAsk::Operation(OpRequest::Sketch(SketchOp::SetDriven(set))),
        BenchAsk::Say(Notice { tone: Tone::Info, phrase: Phrase::new(key!("sk-dim-now-driven")) }),
    ]
}

/// The beginning of the code of the item of a constraint in the list: the number of its id follows.
const CONSTRAINT_ITEM: &str = "c";

/// The code of the item of a constraint in the list.
fn item_code(constraint: &ConstraintRec) -> Option<RowCode> {
    RowCode::numbered(CONSTRAINT_ITEM, constraint.id.raw())
}

/// THE WORD OF A CONSTRAINT WITH WHAT IT STANDS ON: "Horizontal: Line 3" - the curves whose points it ties, each by its
/// name once; four rows of "Horizontal" told nothing apart. The word alone where it
/// stands on no curve.
fn with_parts(names: &CurveNames, kind: &ConstraintKind, word: Key) -> Phrase {
    let mut parts: Vec<Id<EntityRec>> = Vec::new();
    kind.each_point(&mut |point| {
        if let Some(owner) = names.owner(point).filter(|id| !parts.contains(id)) {
            parts.push(owner);
        }
    });
    let names: Vec<Arg> =
        parts.iter().filter_map(|id| names.name(*id)).map(|name| Arg::Phrase(Box::new(name))).collect();
    if names.is_empty() {
        return Phrase::new(word);
    }
    Phrase::new(key!("sk-constraint-parts"))
        .with("what", Arg::Phrase(Box::new(Phrase::new(word))))
        .with("parts", Arg::List(names))
}

/// The list of the constraints and dimensions of the sketch open, in the order laid: a distance and an angle by the
/// word of a dimension with the field of their value, every other one by its word and the curves it stands on; each
/// marked red where it argues with the others, yellow where it is a constraint the others hold already (a dimension
/// that agrees with them is no fault, released `flagged_redundant`), with the ruler of a dimension that argues and the
/// trash of its own.
fn listed(sketch: &SketchRec, standings: &Standings, codes: &CardCodes, in_box: &InBox<'_>) -> Vec<UiRow> {
    let mut items = Vec::new();
    let names = CurveNames::of(sketch);
    for constraint in sketch.constraints.iter().filter(|c| is_listed(sketch, c)) {
        let Some(id) = item_code(constraint) else { continue };
        let dimension = constraint.dimension();
        let typed = match constraint.kind {
            ConstraintKind::Distance { .. } => Some(key!("sk-dim")),
            ConstraintKind::Angle { .. } => Some(key!("sk-angle")),
            ConstraintKind::Fixed { .. }
            | ConstraintKind::FixedRadius { .. }
            | ConstraintKind::Horizontal { .. }
            | ConstraintKind::Vertical { .. }
            | ConstraintKind::Orientation { .. }
            | ConstraintKind::Coincident { .. }
            | ConstraintKind::Parallel { .. }
            | ConstraintKind::Perpendicular { .. }
            | ConstraintKind::Equal { .. }
            | ConstraintKind::Collinear { .. }
            | ConstraintKind::Midpoint { .. }
            | ConstraintKind::MidpointOnArc { .. }
            | ConstraintKind::Tangent { .. }
            | ConstraintKind::CircleTangent { .. }
            | ConstraintKind::Symmetric { .. }
            | ConstraintKind::PointOnLine { .. }
            | ConstraintKind::EqualRadius { .. }
            | ConstraintKind::PointOnCircle { .. }
            | ConstraintKind::PointOnEllipse { .. }
            | ConstraintKind::PointOnCurve { .. }
            | ConstraintKind::TangentCurves { .. }
            | ConstraintKind::Concentric { .. }
            | ConstraintKind::AngleLines { .. }
            | ConstraintKind::Diameter { .. }
            | ConstraintKind::DistancePL { .. }
            | ConstraintKind::EdgeDistance { .. }
            | ConstraintKind::CurveDistance { .. }
            | ConstraintKind::ArcLength { .. } => None,
        };
        let (text, value) = match typed {
            Some(word) => {
                let key = ValueKey::Dimension(DimensionValue { sketch: sketch.id, constraint: constraint.id });
                (Phrase::new(word), dimension.is_some().then_some(key))
            }
            None => (with_parts(&names, &constraint.kind, word(&constraint.kind)), None),
        };
        let tone = standings.tone(constraint.id);
        let argues = tone == BadgeTone::Conflict;
        let mark = if argues {
            Some(Notice { tone: Tone::Error, phrase: Phrase::new(key!("sk-conflict-hint")) })
        } else if tone == BadgeTone::Redundant && dimension.is_none() {
            Some(Notice { tone: Tone::Warning, phrase: Phrase::new(key!("sk-overdefined-hint")) })
        } else {
            None
        };
        // the dimension whose box stands at the geometry is typed there: its row says its formula and value in words
        let boxed = in_box.editing == Some(AnyId::Constraint(constraint.id));
        let note = value.as_ref().filter(|_| boxed).and_then(|key| {
            let held = dimension?;
            let number =
                in_box.evaluation.number(key).ok().or_else(|| held.value.input().number(in_box.evaluation).ok())?;
            Some(in_its_box(&constraint.kind, held.value.input(), number))
        });
        let value = if note.is_some() { None } else { value };
        let driving = dimension.is_some_and(|d| d.mode == DimMode::Driving);
        let button = (argues && driving).then(|| ItemButton {
            glyph: ItemGlyph::Ruler,
            hint: Phrase::new(key!("sk-make-driven-hint")),
            menu: Vec::new(),
        });
        items.push(ListItem {
            id,
            text,
            icon: None,
            about: Some(AnyId::Constraint(constraint.id)),
            delete: ItemDelete::Trash,
            lit: ItemLit::Plain,
            extras: ItemExtras { mark, value, button, note, ..ItemExtras::default() },
        });
    }
    if items.is_empty() {
        return Vec::new();
    }
    let picks = vec![WantKind::Sketch(SketchKind::Badge)];
    vec![UiRow::List(ListRow {
        id: codes.list.clone(),
        items,
        picks,
        carry: qymcad_tool::ListCarry::Fixed,
        search: None,
        heads: None,
    })]
}

/// What the list reads of the tool in hand: the record it reopened, and the numbers of the document.
struct InBox<'v> {
    editing: Option<AnyId>,
    evaluation: &'v Evaluation,
}

/// THE WORDS OF A DIMENSION WHOSE BOX STANDS AT THE GEOMETRY, in place of its field in the list: the formula it was
/// typed as and an equals sign, then its value with its unit, as the released list wrote it while the box held it
/// (`value_of_a_dimension`, `Typed::InItsBox`); a bare number leads with nothing.
fn in_its_box(kind: &ConstraintKind, input: &ValueInput, number: f64) -> Phrase {
    let value = if matches!(kind, ConstraintKind::Angle { .. }) {
        Phrase::new(key!("sk-dim-caption-angle")).with("value", Arg::Angle(number))
    } else {
        Phrase::new(key!("sk-dim-caption-length")).with("value", Arg::length(number))
    };
    match input {
        ValueInput::Formula(formula) if !input.is_plain_number() => Phrase::new(key!("sk-dim-caption-led"))
            .with("lead", Arg::Text(formula.text().trim().to_owned()))
            .with("caption", Arg::Phrase(Box::new(value))),
        ValueInput::Formula(_) | ValueInput::Literal(_) => value,
    }
}

/// Whether a constraint is the person's: not a pin of the frame of the sketch, not one a figure holds itself by, not
/// the turn of a rectangle, not a tie of a point a dimension stands on by itself ([`SketchRec::ties_an_anchor`]). The
/// rule the card lists constraints by and the view shows their badges by.
pub(crate) fn is_listed(sketch: &SketchRec, constraint: &ConstraintRec) -> bool {
    let own = sketch.figures.iter().any(|figure| figure.own.contains(&constraint.id));
    let kept = match &constraint.kind {
        ConstraintKind::Fixed { point } | ConstraintKind::FixedRadius { centre: point } => !sketch.frame.holds(*point),
        ConstraintKind::Orientation { .. } => false,
        ConstraintKind::Horizontal { .. }
        | ConstraintKind::Vertical { .. }
        | ConstraintKind::Coincident { .. }
        | ConstraintKind::Distance { .. }
        | ConstraintKind::Parallel { .. }
        | ConstraintKind::Perpendicular { .. }
        | ConstraintKind::Equal { .. }
        | ConstraintKind::Angle { .. }
        | ConstraintKind::Collinear { .. }
        | ConstraintKind::Midpoint { .. }
        | ConstraintKind::MidpointOnArc { .. }
        | ConstraintKind::Tangent { .. }
        | ConstraintKind::CircleTangent { .. }
        | ConstraintKind::Symmetric { .. }
        | ConstraintKind::PointOnLine { .. }
        | ConstraintKind::EqualRadius { .. }
        | ConstraintKind::PointOnCircle { .. }
        | ConstraintKind::PointOnEllipse { .. }
        | ConstraintKind::PointOnCurve { .. }
        | ConstraintKind::TangentCurves { .. }
        | ConstraintKind::Concentric { .. }
        | ConstraintKind::AngleLines { .. }
        | ConstraintKind::Diameter { .. }
        | ConstraintKind::DistancePL { .. }
        | ConstraintKind::EdgeDistance { .. }
        | ConstraintKind::CurveDistance { .. }
        | ConstraintKind::ArcLength { .. } => true,
    };
    kept && !own && !sketch.ties_an_anchor(constraint)
}

/// The word of a kind of constraint, as its row of the card names it.
fn word(kind: &ConstraintKind) -> Key {
    match kind {
        ConstraintKind::Fixed { .. } => key!("con-fixed"),
        ConstraintKind::FixedRadius { .. } => key!("con-fixed-radius"),
        ConstraintKind::Horizontal { .. } => key!("con-horizontal"),
        ConstraintKind::Vertical { .. } => key!("con-vertical"),
        ConstraintKind::Orientation { .. } => key!("con-rect-turn"),
        ConstraintKind::Coincident { .. } => key!("con-coincident"),
        ConstraintKind::Distance { .. } | ConstraintKind::CurveDistance { .. } => key!("con-name-distance"),
        ConstraintKind::Parallel { .. } => key!("con-parallel"),
        ConstraintKind::Perpendicular { .. } => key!("con-perpendicular"),
        ConstraintKind::Equal { .. } => key!("con-equal-length"),
        ConstraintKind::Angle { .. } | ConstraintKind::AngleLines { .. } => key!("con-name-angle"),
        ConstraintKind::Collinear { .. } => key!("con-collinear"),
        ConstraintKind::Midpoint { .. } | ConstraintKind::MidpointOnArc { .. } => key!("con-midpoint"),
        ConstraintKind::Tangent { .. } | ConstraintKind::TangentCurves { .. } => key!("con-tangent"),
        ConstraintKind::CircleTangent { touch: Touch::External, .. } => key!("con-circle-tangent-out"),
        ConstraintKind::CircleTangent { touch: Touch::Internal, .. } => key!("con-circle-tangent-in"),
        ConstraintKind::Symmetric { .. } => key!("con-symmetric"),
        ConstraintKind::PointOnLine { .. } => key!("con-point-on-line"),
        ConstraintKind::EqualRadius { .. } => key!("con-equal-radius"),
        ConstraintKind::PointOnCircle { .. } => key!("con-point-on-circle"),
        ConstraintKind::PointOnEllipse { .. } => key!("con-point-on-ellipse"),
        ConstraintKind::PointOnCurve { .. } => key!("con-point-on-curve"),
        ConstraintKind::Concentric { .. } => key!("con-concentric"),
        ConstraintKind::Diameter { size: RoundSize::Diameter, .. } => key!("con-name-diameter"),
        ConstraintKind::Diameter { size: RoundSize::Radius, .. } => key!("con-name-radius"),
        ConstraintKind::DistancePL { .. } => key!("con-name-distance-pl"),
        ConstraintKind::EdgeDistance { .. } => key!("con-name-edge-distance"),
        ConstraintKind::ArcLength { .. } => key!("con-name-arc-length"),
    }
}
