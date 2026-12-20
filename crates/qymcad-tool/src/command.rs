//! The commands: the one catalogue the bars, the "More" list, the menus, the search, the keys and the help read. The
//! one job owned here: a command is one row, and every door runs that row through [`Commands::run`], so a key, a
//! button, a search hit and a menu item leave the hand in the same state, and the second press of a lit row puts its
//! tool down.
//!
//! An alias of a command is a row with a preset (Cut is Extrude with the operation Cut), never an exception list.

use std::collections::BTreeMap;

use qymcad_doc::{ComponentKind, Refusal};
use qymcad_phrase::MessageKey;
use qymcad_pick::{PickScope, WantKind, Wants};
use qymcad_select::{Accepts, Picked};
use qymcad_settings::BarSet;
use qymcad_settings::hotkeys::{ActionId, Binding, HotkeyRow, HotkeySettings, KeyAgain, KeyPress, Rebind};

use crate::said::{self, HostSaid};
use crate::{
    ActOutcome, ActionCode, ArticleRef, BenchAsk, BenchView, CardKey, CommandId, GroupKey, HostEffect, HostView,
    IconRef, Lit, Origin, Preset, PressKey, PutDownWhy, RowKind, TakeRequest, ToolEvent, ToolHost, ToolId, ViewRequest,
    WorkbenchId,
};

/// The most rows the command search shows for a query: past eight a person does not read but types more (the
/// released `MAX_ROWS`).
pub const SEARCH_ROWS: usize = 8;

/// One command.
#[derive(Clone, Debug, PartialEq)]
pub struct CommandRow {
    /// Which command.
    pub id: CommandId,
    /// Its name: the button's tip, the menu item, the search row.
    pub name: MessageKey,
    /// The line under its name in the tip and the search.
    pub hint: MessageKey,
    /// Its icon.
    pub icon: IconRef,
    /// The article F1 opens on it.
    pub help: ArticleRef,
    /// The action its keys run: every command has one, so every command can be given a key.
    pub action: ActionId,
    /// Its factory key; [`Binding::Unbound`] for none.
    pub key: Binding,
    /// The group whose caption it stands under on the bar.
    pub group: Option<BarGroup>,
    /// Whether it is on the bar or found by search only.
    pub shelf: Shelf,
    /// Where it is offered besides its shelf.
    pub places: Vec<CommandPlace>,
    /// What it needs to run.
    pub needs: Needs,
    /// What it does.
    pub runs: Runs,
    /// What lights the row's button.
    pub lit_by: LitBy,
}

/// WHAT LIGHTS THE BUTTON OF A COMMAND.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LitBy {
    /// Its tool in hand, with its preset.
    Tool,
    /// The switch of the path bar it shows the light of, for a row that runs an action switching it: the button of
    /// construction stands lit while what is drawn next is construction, as the released button did.
    Switch(crate::PathSwitchRef),
    /// Nothing in hand: the arrow of a workbench, lit while the plain pointer picks, as the released bar lit Select
    /// once a tool was put down.
    EmptyHand,
}

/// Whether a command is on the bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Shelf {
    /// On the bar of its workbench (or in its "More" list, as the person arranges it).
    Bar,
    /// Found by the search, the keys and the menus only.
    SearchOnly,
}

/// Where a command is offered besides its shelf.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CommandPlace {
    /// The bar of its workbench.
    Toolbar,
    /// A menu, by the catalogue keys of its path.
    Menu(MenuPath),
    /// The menu of the canvas over these kinds.
    CanvasMenu(Vec<WantKind>),
    /// The menu of tree rows of these kinds.
    TreeMenu(Vec<RowKind>),
    /// The menu over a piece, in the view and on its row of the tree: a body of a part that shows more than one, which
    /// can leave its part.
    PieceMenu,
    /// A button of this card of the properties.
    PropertiesButton(CardKey),
}

impl CommandPlace {
    /// Whether the command stands in the menu over `at`: placed over its kind, a face, an edge or a vertex of a body
    /// counting as the body as a tool that takes a body takes them ([`Wants`]), or placed over a piece and `at` on one.
    /// Reported behaviour: "Make a part" never showed over a piece, the face under the pointer compared with "a body"
    /// as it was.
    #[must_use]
    pub fn over_canvas(&self, at: &CanvasSpot<'_>) -> bool {
        match self {
            CommandPlace::CanvasMenu(kinds) => match at.picked {
                Some(picked) => Wants { kinds: kinds.clone(), scope: PickScope::AnyVisible }.accepts(picked),
                None => kinds.contains(&at.kind),
            },
            CommandPlace::PieceMenu => at.piece == OnPiece::Yes,
            CommandPlace::Toolbar
            | CommandPlace::Menu(_)
            | CommandPlace::TreeMenu(_)
            | CommandPlace::PropertiesButton(_) => false,
        }
    }
}

/// What a menu over the view or over a row of a body is opened on.
#[derive(Clone, Copy, Debug)]
pub struct CanvasSpot<'a> {
    /// The kind of thing.
    pub kind: WantKind,
    /// The thing, when it is one of the document.
    pub picked: Option<&'a Picked>,
    /// Whether it is a piece ([`CommandPlace::PieceMenu`]).
    pub piece: OnPiece,
}

/// Whether a menu is opened on a piece.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnPiece {
    /// On a piece.
    Yes,
    /// On anything else.
    No,
}

/// The path of a menu item, by the catalogue keys of the menus it stands in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuPath {
    /// The menus, outermost first.
    pub path: Vec<MessageKey>,
}

/// What a command needs to run; a command run without it is refused in words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Needs {
    /// Nothing.
    Anything,
    /// An open sketch.
    SketchOpen,
    /// A part being worked in.
    InPart,
    /// An assembly being worked in.
    InAssembly,
    /// Something of these kinds selected.
    Picked(Vec<WantKind>),
}

/// What a command does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Runs {
    /// Takes a tool; a second press puts it down.
    Tool(ToolRun),
    /// Runs an action of its workbench.
    Action(ActionCode),
    /// Presses a one-shot button of the tool in hand, whichever tool of the row's workbench it is that shows a button
    /// of this key (the key U picks the contours again in every tool that takes profiles, extrude and revolve
    /// alike): the key of a button is a command row, rebound and searched like any other. One row per button, not per
    /// tool: the keys of one workbench are each held by one row, so a row per tool would leave the key to the first.
    Press(PressRun),
}

/// A one-shot button a command presses on the tool in hand.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PressRun {
    /// The button, as the tools of the row's workbench that have it declare it.
    pub press: PressKey,
}

/// A tool a command takes, with its preset.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolRun {
    /// The tool.
    pub tool: ToolId,
    /// The modes and switches it is taken with.
    pub preset: Option<Preset>,
}

/// What came of running a command.
#[derive(Clone, Debug, PartialEq)]
pub enum RunOutcome {
    /// Its tool is in hand.
    Taken,
    /// Its tool was in hand and is put down, or the section its tool left on is put away.
    PutDown,
    /// Its action ran.
    Acted,
    /// The button of the tool in hand was pressed.
    Pressed,
    /// Its tool was in hand and stays: a drawing tool pressed again under "Cycles through its modes", its key taking
    /// its next way of drawing.
    Stays,
    /// It was refused, and why.
    Refused(Refusal),
}

/// What running a command answers: the outcome, the effects of the tool host, the asks of the workbench's action.
#[derive(Clone, Debug, PartialEq)]
pub struct Ran {
    /// What came of it.
    pub outcome: RunOutcome,
    /// What the frame performs for the tool host.
    pub effects: Vec<HostEffect>,
    /// What the workbench's action asks.
    pub asks: Vec<BenchAsk>,
}

/// The door to the actions of the workbenches: the registry implements it.
pub trait ActDoor {
    /// Runs `action` of `bench`, run from `origin`.
    fn act(&self, bench: &WorkbenchId, action: &ActionCode, view: &BenchView<'_>, origin: &Origin) -> ActOutcome;
}

/// What running a command reads.
#[derive(Clone, Copy)]
pub struct RunView<'a> {
    /// What the tool host reads.
    pub host: HostView<'a>,
    /// What a workbench reads.
    pub bench: BenchView<'a>,
    /// The actions of the workbenches.
    pub acts: &'a dyn ActDoor,
    /// What a tool of the view left standing in the view.
    pub left: ViewLeft,
    /// What the key of the tool in hand does pressed again, as the settings say.
    pub again: KeyAgain,
}

/// What a tool of the view left standing in the view after it was put down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewLeft {
    /// Nothing: the view as the person turned it.
    Nothing,
    /// A section, kept on after Enter put its tool down.
    Section,
}

/// The bar of a workbench, arranged: the buttons with their group captions, and the "More" list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Arranged {
    /// The bar, in order.
    pub bar: Vec<BarItem>,
    /// The commands put into "More".
    pub more: Vec<CommandId>,
}

/// A group of commands on the bar: its code and the words of its caption, drawn over its buttons while the settings
/// show the names of the groups.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BarGroup {
    /// Its code.
    pub key: GroupKey,
    /// The words of its caption.
    pub caption: MessageKey,
}

impl BarGroup {
    /// A group of the program's own: its code, and the catalogue key of its caption.
    ///
    /// # Errors
    ///
    /// The code is not a code.
    pub fn of(code: &str, caption: qymcad_phrase::Key) -> Result<BarGroup, qymcad_value::CodeError> {
        Ok(BarGroup { key: GroupKey::new(code)?, caption: MessageKey::Builtin(caption) })
    }

    /// A group of the program's own whose code is the catalogue key of its caption, so the caption is found by the
    /// code it is stored under.
    ///
    /// # Errors
    ///
    /// The code is not a code.
    pub fn builtin(code: &'static str) -> Result<BarGroup, qymcad_value::CodeError> {
        BarGroup::of(code, qymcad_phrase::Key::new(code))
    }
}

/// One item of a bar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BarItem {
    /// The caption of the group the buttons after it belong to.
    Caption(BarGroup),
    /// A button.
    Command(CommandId),
}

/// How well a row answers a search: the interface matches the words of the row (in the shown language and in
/// English) and the title of its article, and says how.
pub trait CommandMatch {
    /// How the row matches, or `None` when it does not.
    fn rank(&self, row: &CommandRow) -> Option<MatchRank>;
}

/// How a row matches a search; a better match stands first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum MatchRank {
    /// By its name.
    Name,
    /// By the title of its article.
    Article,
}

/// One row found by the search.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandHit {
    /// The command.
    pub command: CommandId,
    /// How it matched.
    pub rank: MatchRank,
}

/// Every command of the registry, in the order registered.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Commands {
    rows: BTreeMap<CommandId, CommandRow>,
    order: Vec<CommandId>,
}

impl Commands {
    /// The commands of these rows, in their order; a row whose id is taken already is left out (the registry refuses
    /// such a registration before it gets here).
    #[must_use]
    pub fn of(rows: Vec<CommandRow>) -> Commands {
        let mut commands = Commands::default();
        for row in rows {
            if !commands.rows.contains_key(&row.id) {
                commands.order.push(row.id.clone());
                commands.rows.insert(row.id.clone(), row);
            }
        }
        commands
    }

    /// The row `id`.
    #[must_use]
    pub fn row(&self, id: &CommandId) -> Option<&CommandRow> {
        self.rows.get(id)
    }

    /// Every row, in the order registered.
    pub fn rows(&self) -> impl Iterator<Item = &CommandRow> {
        self.order.iter().filter_map(|id| self.rows.get(id))
    }

    /// Runs a command, whatever door it came through: a lit row puts its tool down (or, for a drawing tool as the
    /// settings choose, keeps it in hand, its key taking its next way of drawing), another row takes its tool (the
    /// tool in hand put down first) or runs its action. A command whose needs are not met is refused in words.
    pub fn run(&self, id: &CommandId, origin: Origin, host: &mut ToolHost, view: &RunView<'_>) -> Ran {
        let refused = |cause: HostSaid| {
            let refusal = said::refusal(&cause);
            Ran { outcome: RunOutcome::Refused(refusal), effects: Vec::new(), asks: Vec::new() }
        };
        let Some(row) = self.rows.get(id) else {
            return refused(HostSaid::CommandUnknown);
        };
        if let Some(cause) = unmet(&row.needs, &view.bench) {
            return refused(cause);
        }
        match &row.runs {
            Runs::Tool(run) => {
                if let Some(ran) = put_away_view(run, host, view.left) {
                    return ran;
                }
                if host.holds(&run.tool, run.preset.as_ref()) {
                    // under "Cycles through its modes" a drawing tool pressed again stays in hand: its key takes its
                    // next way (none for a tool of one way), any other door leaves it as it is. Reported behaviour:
                    // the line pressed again was put down while the circle stayed, and the lit button of the circle
                    // took its next way as its key does.
                    if view.again == KeyAgain::NextWay && host.draws() {
                        let effects = match origin {
                            Origin::Key => host.next_way(&view.host).unwrap_or_default(),
                            Origin::Button
                            | Origin::More
                            | Origin::Search
                            | Origin::Menu
                            | Origin::CanvasMenu
                            | Origin::TreeMenu
                            | Origin::Properties
                            | Origin::DoubleClick
                            | Origin::Grab(_)
                            | Origin::Plugin(_) => Vec::new(),
                        };
                        return Ran { outcome: RunOutcome::Stays, effects, asks: Vec::new() };
                    }
                    let effects = host.put_down(PutDownWhy::PressedAgain);
                    return Ran { outcome: RunOutcome::PutDown, effects, asks: Vec::new() };
                }
                let request = TakeRequest::fresh(run.tool.clone(), run.preset.clone(), origin);
                let taken = host.take(request, &view.host);
                let outcome = taken.refused.map_or(RunOutcome::Taken, RunOutcome::Refused);
                Ran { outcome, effects: taken.effects, asks: Vec::new() }
            }
            Runs::Action(action) => {
                let acted = view.acts.act(&row.id.bench, action, &view.bench, &origin);
                Ran { outcome: RunOutcome::Acted, effects: Vec::new(), asks: acted.asks }
            }
            Runs::Press(run) => {
                let shown = host.held().is_some_and(|held| {
                    held.spec.id.bench == row.id.bench
                        && held.spec.press(&run.press).is_some_and(|press| press.shown.holds(held.state))
                });
                if !shown {
                    return refused(HostSaid::PressWithoutTool);
                }
                let effects = host.step(ToolEvent::Pressed(run.press.clone()), &view.host);
                Ran { outcome: RunOutcome::Pressed, effects, asks: Vec::new() }
            }
        }
    }

    /// The row that presses the button `press` of the tool `tool`, when one does: what the bar shows the button's key
    /// by. The row of the tool's workbench pressing that button, whichever of its tools is in hand.
    #[must_use]
    pub fn presser(&self, tool: &ToolId, press: &PressKey) -> Option<&CommandRow> {
        self.rows()
            .find(|row| row.id.bench == tool.bench && matches!(&row.runs, Runs::Press(run) if run.press == *press))
    }

    /// Whether the row is lit: its tool is in hand with its preset, or the switch it shows the light of is on. Derived
    /// from the hand and the switches, never stored.
    #[must_use]
    pub fn lit(&self, id: &CommandId, host: &ToolHost, switches: &crate::PathSwitches) -> Lit {
        let Some(row) = self.rows.get(id) else { return Lit::Off };
        match &row.lit_by {
            LitBy::Switch(switch) => switches.lit(switch).unwrap_or(Lit::Off),
            LitBy::EmptyHand => {
                if host.held().is_none() {
                    Lit::On
                } else {
                    Lit::Off
                }
            }
            LitBy::Tool => match &row.runs {
                Runs::Tool(run) if host.holds(&run.tool, run.preset.as_ref()) => Lit::On,
                Runs::Tool(_) | Runs::Action(_) | Runs::Press(_) => Lit::Off,
            },
        }
    }

    /// The bar of a workbench as the person arranged it: their order first, a row they did not place standing after
    /// the row the registry puts before it, rows they put into "More" there; a caption before each change of group.
    #[must_use]
    pub fn bar(&self, bench: &WorkbenchId, set: &BarSet) -> Arranged {
        let rows: Vec<&CommandRow> = self.rows().filter(|r| r.id.bench == *bench && r.shelf == Shelf::Bar).collect();
        let mut ordered: Vec<&CommandRow> = Vec::new();
        for code in &set.order {
            if let Some(row) = rows.iter().find(|r| r.id.command.as_str() == code)
                && !ordered.iter().any(|o| o.id == row.id)
            {
                ordered.push(row);
            }
        }
        for (at, row) in rows.iter().enumerate() {
            if ordered.iter().any(|o| o.id == row.id) {
                continue;
            }
            let before = rows.iter().take(at).rev().find_map(|prev| ordered.iter().position(|o| o.id == prev.id));
            ordered.insert(before.map_or(0, |place| place + 1), row);
        }
        let mut arranged = Arranged::default();
        let mut group: Option<&BarGroup> = None;
        for row in ordered {
            if set.in_more.iter().any(|code| code == row.id.command.as_str()) {
                arranged.more.push(row.id.clone());
                continue;
            }
            if let Some(caption) = &row.group
                && group != Some(caption)
            {
                arranged.bar.push(BarItem::Caption(caption.clone()));
            }
            group = row.group.as_ref();
            arranged.bar.push(BarItem::Command(row.id.clone()));
        }
        arranged
    }

    /// The rows the search finds, at most [`SEARCH_ROWS`]: the better matches first (a name before a hint), and within
    /// each the commands of the workbench worked in before the rest. A person searches for what they are busy with: a
    /// command of another workbench never pushes one of their own named alike out of the list, as the released search
    /// listed them (`command_search_hits`); the released search found names only, so a hint never pushes a name out.
    #[must_use]
    pub fn search(&self, matcher: &dyn CommandMatch, worked_in: Option<&WorkbenchId>) -> Vec<CommandHit> {
        let mut hits: Vec<CommandHit> = self
            .rows()
            .filter_map(|row| matcher.rank(row).map(|rank| CommandHit { command: row.id.clone(), rank }))
            .collect();
        hits.sort_by_key(|hit| worked_in != Some(&hit.command.bench));
        hits.sort_by_key(|hit| hit.rank);
        hits.truncate(SEARCH_ROWS);
        hits
    }

    /// The rows of the table of keys, one per command, in the order registered. The general rows are the settings'
    /// own and are added by the program.
    #[must_use]
    pub fn hotkey_rows(&self) -> Vec<HotkeyRow> {
        self.rows()
            .map(|row| HotkeyRow {
                action: row.action.clone(),
                factory: row.key.clone(),
                what: row.name.clone(),
                rebind: Rebind::Free,
            })
            .collect()
    }

    /// The command whose keys run `action`.
    #[must_use]
    pub fn by_action(&self, action: &ActionId) -> Option<&CommandId> {
        self.rows().find(|row| row.action == *action).map(|row| &row.id)
    }

    /// The command a chord pressed runs in its area (the active workbench's), by the person's bindings on the system it
    /// is pressed on; the caller runs it through [`Commands::run`] with [`Origin::Key`], so a key does what the button
    /// does.
    #[must_use]
    pub fn for_chord(&self, keys: &HotkeySettings, press: KeyPress<'_>) -> Option<&CommandId> {
        let action = keys.action_for(&self.hotkey_rows(), press)?;
        self.by_action(&action)
    }
}

/// Why a command's needs are not met, when they are not.
fn unmet(needs: &Needs, view: &BenchView<'_>) -> Option<HostSaid> {
    let kind = || {
        let component = qymcad_ops::component_worked_in(view.doc, view.context);
        view.doc.component(component).map(|c| c.kind)
    };
    match needs {
        Needs::Anything => None,
        Needs::SketchOpen => view.sketch.is_none().then_some(HostSaid::NeedsSketch),
        Needs::InPart => (kind() != Some(ComponentKind::Part)).then_some(HostSaid::NeedsPart),
        Needs::InAssembly => (kind() != Some(ComponentKind::Assembly)).then_some(HostSaid::NeedsAssembly),
        Needs::Picked(kinds) => {
            let wants = Wants { kinds: kinds.clone(), scope: PickScope::AnyVisible };
            (!view.selection.items().iter().any(|picked| wants.accepts(picked))).then_some(HostSaid::NeedsPick)
        }
    }
}

/// THE SECTION PUT AWAY by its command pressed again, as the released one was (`toggle_section`): with its tool in hand
/// (picking its plane or showing it) or with the section it left on after Enter, the press takes the tool down, gives
/// the view back whole and says "Section is off"; another tool in hand stays. A section another tool left on is no
/// press again: the press takes this tool. `None` when the row's tool is no tool of the view, or neither is the case:
/// the row runs as every other.
fn put_away_view(run: &ToolRun, host: &mut ToolHost, left: ViewLeft) -> Option<Ran> {
    if !host.makes_view(&run.tool) {
        return None;
    }
    let held = host.holds(&run.tool, run.preset.as_ref());
    // a section left on by another tool (the Part's, the document before) gives way to this one: the press takes
    // this tool, which replaces it, rather than only putting it away
    let left_by_another = host.standing().is_some_and(|standing| standing.spec.id != run.tool);
    if !held && (left == ViewLeft::Nothing || left_by_another) {
        return None;
    }
    let mut effects = vec![HostEffect::View(ViewRequest::Restore)];
    let said = host.put_away_standing();
    if held {
        effects.extend(host.put_down(PutDownWhy::PressedAgain));
    } else {
        effects.extend(said.map(HostEffect::Say));
    }
    Some(Ran { outcome: RunOutcome::PutDown, effects, asks: Vec::new() })
}
