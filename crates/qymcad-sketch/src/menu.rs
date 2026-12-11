//! THE MENU OF THE VIEW IN AN OPEN SKETCH, laid out over what is selected as the released sketch laid it
//! (`sketch_context_menu`): delete (greyed with nothing selected), construction (greyed with no curve selected), the
//! curves lying along the one curve selected, a projection made ordinary, the arc length of an arc selected, the edge
//! distance laid at once (greyed unless two things are selected, one of them round), the nine constraints, select all. The one job
//! owned here: which item stands, live or greyed, for what is selected, and what choosing it runs - the command the
//! bar runs, the general action the key runs, or the release of the projections.

use qymcad_curve2::Curve;
use qymcad_doc::{AnyId, EntityKind, EntityRec, FigureShape, Id, ItemRef, PatternKind, ProjectionFollow, SketchRec};
use qymcad_notice::Notice;
use qymcad_ops::{Batch, BatchStep, OpRequest, ProjectionAt, SketchOp, StepDoes};
use qymcad_phrase::{Arg, Key, Phrase, Tone, key};
use qymcad_tool::{
    ActionId, ActionSpelling, AfterMade, BenchAsk, BenchView, CommandId, CommandRow, Live, MakeAsk, MenuDoes,
    MenuEntry, MenuItem, ReopenTarget, SubMenu, ToolRequest, ViewMenu,
};

use qymcad_tool::kit::KitFault;

/// The commands of the constraints the released menu offered, in its order.
const CONSTRAINTS: [&str; 9] = [
    "con-coincident",
    "con-horizontal",
    "con-vertical",
    "con-parallel",
    "con-perpendicular",
    "con-equal",
    "con-tangent",
    "con-midpoint",
    "con-fix",
];

/// What the items of the menu run, found once when the workbench is made.
#[derive(Clone, Debug)]
pub(crate) struct MenuCommands {
    /// The general delete, as the key runs it.
    delete: ActionId,
    /// Select all, as the key runs it.
    select_all: ActionId,
    /// The construction toggle.
    construction: CommandId,
    /// The arc length.
    arc_length: CommandId,
    /// The edge distance.
    edge_distance: CommandId,
    /// The constraints, each with the words the released menu gave it.
    constraints: Vec<NamedCommand>,
}

/// A command and the words its item shows.
#[derive(Clone, Debug)]
struct NamedCommand {
    /// The command.
    command: CommandId,
    /// The words.
    words: Key,
}

impl MenuCommands {
    /// The commands among the workbench's rows.
    ///
    /// # Errors
    ///
    /// A command the menu names that no row of the workbench runs, or a general action that is no action.
    pub(crate) fn new(rows: &[CommandRow]) -> Result<MenuCommands, KitFault> {
        let command = |code: &'static str| {
            rows.iter()
                .find(|row| row.id.command.as_str() == code)
                .map(|row| row.id.clone())
                .ok_or(KitFault::Action { code })
        };
        let general = |code: &'static str| {
            ActionId::new(ActionSpelling { area: "general", action: code }).ok_or(KitFault::Action { code })
        };
        let words = [
            key!("sk-coincident"),
            key!("sk-horizontal"),
            key!("sk-vertical"),
            key!("sk-parallel"),
            key!("sk-perpendicular"),
            key!("sk-equal"),
            key!("sk-tangency"),
            key!("sk-midpoint"),
            key!("sk-fix"),
        ];
        let constraints = CONSTRAINTS
            .iter()
            .zip(words)
            .map(|(code, words)| Ok(NamedCommand { command: command(code)?, words }))
            .collect::<Result<Vec<_>, KitFault>>()?;
        Ok(MenuCommands {
            delete: general("delete")?,
            select_all: general("select-all")?,
            construction: command("construction")?,
            arc_length: command("dim-arc-length")?,
            edge_distance: command("dim-edge-distance")?,
            constraints,
        })
    }
}

/// What is selected in the open sketch, as the menu reads it.
struct Chosen<'a> {
    /// The sketch.
    sketch: &'a SketchRec,
    /// Whether anything is selected.
    any: bool,
    /// The curves selected, in the order picked.
    curves: Vec<Id<EntityRec>>,
}

impl<'a> Chosen<'a> {
    /// What `view` has selected in its open sketch; `None` with no sketch open.
    fn of(view: &BenchView<'a>) -> Option<Chosen<'a>> {
        let sketch = view.doc.sketch(view.sketch?)?;
        let items = view.selection.items();
        let curves = items
            .iter()
            .filter_map(|picked| match picked.item {
                ItemRef::Record(AnyId::Entity(curve)) if sketch.entities.contains(curve) => Some(curve),
                ItemRef::Record(_) | ItemRef::Body(_) | ItemRef::Laid(_) => None,
            })
            .collect();
        Some(Chosen { sketch, any: !items.is_empty(), curves })
    }
}

/// THE MENU of the view over what `view` has selected in its open sketch; `None` with no sketch open.
pub(crate) fn view_menu(view: &BenchView<'_>, commands: &MenuCommands) -> Option<ViewMenu> {
    let chosen = Chosen::of(view)?;
    let live = |yes: bool| if yes { Live::Yes } else { Live::Greyed };
    let entry = |words: Key, open: Live, does: MenuDoes| {
        MenuItem::Entry(MenuEntry { words: Phrase::new(words), tip: None, live: open, does })
    };
    let mut items = vec![
        entry(key!("props-delete"), live(chosen.any), MenuDoes::General(commands.delete.clone())),
        entry(
            key!("sk-construction-toggle"),
            live(!chosen.curves.is_empty()),
            MenuDoes::Command(commands.construction.clone()),
        ),
    ];
    if let [one] = chosen.curves.as_slice() {
        items.extend(lying_here(chosen.sketch, *one));
    }
    items.extend(make_ordinary(chosen.sketch, &chosen.curves));
    items.extend(edit_pattern(chosen.sketch, &chosen.curves));
    let arc = chosen
        .curves
        .iter()
        .any(|c| chosen.sketch.entities.get(*c).is_some_and(|e| matches!(e.kind, EntityKind::Arc(_))));
    if arc {
        items.push(entry(key!("sk-arc-length-dim"), Live::Yes, MenuDoes::Command(commands.arc_length.clone())));
    }
    // two things selected, a point or a round curve each, one of them round: the gap laid at once and selected, as
    // the released item laid it; greyed otherwise
    let picked: Vec<ItemRef> = view.selection.items().iter().map(|one| one.item).collect();
    let gap = crate::measure::gap_at_once(chosen.sketch, &picked);
    items.push(MenuItem::Entry(MenuEntry {
        words: Phrase::new(key!("sk-tangent-dim")),
        tip: Some(Phrase::new(key!("sk-gap-hint"))),
        live: live(gap.is_some()),
        does: gap.map_or(MenuDoes::Command(commands.edge_distance.clone()), |laid| {
            MenuDoes::Asks(vec![BenchAsk::Make(MakeAsk { request: laid, then: AfterMade::Selected })])
        }),
    }));
    items.push(MenuItem::Line);
    let constraints = commands
        .constraints
        .iter()
        .map(|named| entry(named.words, Live::Yes, MenuDoes::Command(named.command.clone())))
        .collect();
    items.push(MenuItem::Sub(SubMenu { words: Phrase::new(key!("sk-constraint")), items: constraints }));
    items.push(MenuItem::Line);
    items.push(entry(key!("sk-select-all"), Live::Yes, MenuDoes::General(commands.select_all.clone())));
    Some(ViewMenu { items })
}

/// THE CURVES LYING HERE: the curve selected and every curve lying along it over more than a point, either way round,
/// each by its name and length - a side of a rectangle by the rectangle's number too -
/// and the one chosen becomes the selection. None when no other curve lies along it.
fn lying_here(sketch: &SketchRec, one: Id<EntityRec>) -> Option<MenuItem> {
    let curve_of = |id: Id<EntityRec>| sketch.entities.get(id).and_then(|e| sketch.curve(e));
    let me = curve_of(one)?;
    let over = |c: &Curve| me.lies_along(c) || c.lies_along(&me);
    let here: Vec<Id<EntityRec>> = std::iter::once(one)
        .chain(sketch.entities.iter().filter(|e| e.id != one && curve_of(e.id).is_some_and(|c| over(&c))).map(|e| e.id))
        .collect();
    if here.len() < 2 {
        return None;
    }
    let items = here.iter().filter_map(|id| lying_item(sketch, *id)).collect();
    Some(MenuItem::Sub(SubMenu { words: Phrase::new(key!("sk-overlapping")).with("n", Arg::count(here.len())), items }))
}

/// The item of one curve lying here: its name and length, chosen it is selected and named on the status line.
fn lying_item(sketch: &SketchRec, id: Id<EntityRec>) -> Option<MenuItem> {
    let entity = sketch.entities.get(id)?;
    let length = sketch.curve(entity)?.length();
    let name = crate::common::CurveNames::of(sketch).name(entity.id)?;
    let len = Arg::length(length);
    let rect = sketch
        .figures
        .iter()
        .filter(|figure| matches!(figure.shape, FigureShape::Rectangle(_)))
        .position(|figure| figure.curves.contains(&id));
    let words = match rect {
        Some(k) => Phrase::new(key!("sk-overlapping-side"))
            .with("name", Arg::Phrase(Box::new(name.clone())))
            .with("rect", Arg::place(k))
            .with("len", len),
        None => {
            Phrase::new(key!("sk-overlapping-item")).with("name", Arg::Phrase(Box::new(name.clone()))).with("len", len)
        }
    };
    let said = Notice {
        tone: Tone::Info,
        phrase: Phrase::new(key!("sk-overlapping-picked")).with("name", Arg::Phrase(Box::new(name))),
    };
    let does = MenuDoes::Asks(vec![BenchAsk::Pick(AnyId::Entity(id)), BenchAsk::Say(said)]);
    Some(MenuItem::Entry(MenuEntry { words, tip: None, live: Live::Yes, does }))
}

/// A PROJECTION MADE ORDINARY: the projections following their body that a curve selected belongs to, let go of it -
/// their curves stay where they are as plain geometry - in one step. None when no
/// curve selected is such a projection's.
fn make_ordinary(sketch: &SketchRec, curves: &[Id<EntityRec>]) -> Option<MenuItem> {
    let steps: Vec<BatchStep> = sketch
        .projections
        .iter()
        .filter(|p| p.follow == ProjectionFollow::Associative)
        .filter(|p| p.curves.iter().any(|c| curves.contains(&c.entity)))
        .map(|p| BatchStep {
            at: None,
            does: StepDoes::Request(OpRequest::Sketch(SketchOp::ReleaseProjection(ProjectionAt {
                sketch: sketch.id,
                projection: p.id,
            }))),
        })
        .collect();
    if steps.is_empty() {
        return None;
    }
    let said = Notice { tone: Tone::Info, phrase: Phrase::new(key!("sk-made-ordinary")) };
    let does = MenuDoes::Asks(vec![BenchAsk::Operation(OpRequest::Batch(Batch { steps })), BenchAsk::Say(said)]);
    Some(MenuItem::Entry(MenuEntry {
        words: Phrase::new(key!("sk-make-ordinary")),
        tip: Some(Phrase::new(key!("sk-make-ordinary-hint"))),
        live: Live::Yes,
        does,
    }))
}

/// THE PATTERN OR THE MIRROR OF THE CURVES SELECTED REOPENED: a curve of its source or a copy it laid selected, its
/// tool in hand on its record - the way to a pattern from its source, whose double click opens the source's own
/// figure. None when no curve selected belongs to one.
fn edit_pattern(sketch: &SketchRec, curves: &[Id<EntityRec>]) -> Option<MenuItem> {
    let pattern = curves.iter().find_map(|curve| sketch.pattern_of(AnyId::Entity(*curve)))?;
    let words = match pattern.kind {
        PatternKind::Mirror(_) => key!("sk-edit-mirror"),
        PatternKind::Linear(_) | PatternKind::Circular(_) | PatternKind::Path(_) => key!("sk-edit-pattern"),
    };
    let reopen = ToolRequest::Reopen(ReopenTarget::SketchItem(AnyId::Pattern(pattern.id)));
    Some(MenuItem::Entry(MenuEntry {
        words: Phrase::new(words),
        tip: None,
        live: Live::Yes,
        does: MenuDoes::Asks(vec![BenchAsk::Tool(reopen)]),
    }))
}
