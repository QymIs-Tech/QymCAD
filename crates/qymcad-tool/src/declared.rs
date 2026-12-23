//! What a workbench puts on screen besides its tools, as data: its cards of the properties, its panels, its switches
//! of the path bar, its settings section, its words and its icons. The one job owned here: a workbench declares rows
//! and the interface draws them with its own widgets, so a workbench never holds a widget, and a value edited in a
//! card goes through the same check and the same operation as the field of a tool. The states of the path bar's
//! switches, as the person set them, are what a tool reads of them ([`PathSwitches`]).

use std::collections::BTreeMap;

use qymcad_doc::{AnyId, LaidRef, ValueInput, ValueKey};
use qymcad_notice::Notice;
use qymcad_ops::{OpRequest, SetValue, ValueOp};
use qymcad_phrase::{DisplayName, Key, LanguageCode, MessageKey, Phrase, PluginId};
use qymcad_pick::WantKind;
use qymcad_scheme::Role;
use qymcad_settings::{FieldId, SettingRow, SettingValue, SettingsChange, SettingsStore, Switched};

use crate::{
    ButtonRow, ButtonsRow, CardKey, ChoiceKey, Code, CodeRow, ColumnsRow, IconRef, ItemCell, ItemPlace, ItemState,
    ItemTick, ListHeads, Lit, ModeChoice, Owned, PanelCode, PictureOf, PictureRow, RowCode, SwitchKey, TextGiven,
    TextRow, WorkbenchId,
};

/// A card of the properties a workbench declares: shown when the selection holds things of these kinds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardSpec {
    /// Which card.
    pub key: CardKey,
    /// The kinds of selected things it is shown for.
    pub shows_for: Vec<WantKind>,
    /// Its place among the cards, lower first.
    pub order: u16,
}

/// A panel a workbench declares.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PanelSpec {
    /// Which panel.
    pub key: PanelCode,
    /// Where it docks.
    pub slot: PanelSlot,
    /// Its title.
    pub title: MessageKey,
}

/// Where a panel docks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PanelSlot {
    /// The left side.
    Left,
    /// The right side.
    Right,
    /// The bottom.
    Bottom,
    /// In the place of the cards, after them, while its workbench is worked in: a section of the properties, as the
    /// released program stood the joints of the Assembly under the properties of what is picked.
    Cards,
    /// In a window of its own over the others, opened by the workbench ([`crate::window_key`]) and closed with its
    /// cross, with Esc or when its workbench is left.
    Window(WindowRoom),
}

/// How much room the window of a panel takes when it opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WindowRoom {
    /// The width of the program's window: texts beside each other.
    Wide,
    /// A part of it, the view seen beside it: a list whose items are carried onto the view.
    BesideView,
}

/// A switch of the path bar a workbench declares (snap and grid in a sketch, the gizmo's snap in 3D).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PathSwitchSpec {
    /// Which switch.
    pub key: SwitchKey,
    /// Its word.
    pub word: MessageKey,
    /// Where its state is kept, and so what it is before the person sets it.
    pub held: SwitchHeld,
    /// Where the person sets it.
    pub shown: SwitchShown,
}

impl PathSwitchSpec {
    /// The change of the settings that sets the switch to `lit`, for a switch a settings row holds; `None` for one the
    /// path bar holds. A chip of the bar and a toggle of a panel set a held switch through it, so the settings window
    /// shows what they set.
    #[must_use]
    pub fn setting_to(&self, lit: Lit) -> Option<SettingsChange> {
        match &self.held {
            SwitchHeld::Bar { default: _ } | SwitchHeld::Shared { default: _ } => None,
            SwitchHeld::Setting { field } => {
                Some(SettingsChange { field: field.clone(), value: SettingValue::Switch(Switched::from(lit)) })
            }
        }
    }
}

/// Where the state of a switch of the path bar is kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SwitchHeld {
    /// By the path bar, for the while the program runs.
    Bar {
        /// Its state before the person sets it.
        default: Lit,
    },
    /// By the path bar, for the while the program runs, one state for every workbench that declares the same key: set
    /// in one, it stands so in all, as the released bar held "In context" once for every workbench
    /// (`in_context_switch`, the one `win.context`).
    Shared {
        /// Its state before the person sets it.
        default: Lit,
    },
    /// By a switch row of the settings: the chip and the row read and write one value, kept in the settings file,
    /// and the row's factory value is the state before the person sets it (the snap of the cursor, the ties laid
    /// while drawing, the badges of the constraints, the check of the interferences).
    Setting {
        /// The row.
        field: FieldId,
    },
}

/// Where a switch a workbench declares is set: a chip of the path bar, or a toggle of the workbench's own panel, which
/// sets the same switch ([`crate::BenchAsk::Switch`]) - the released sketch set "show constraints" in its panel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SwitchShown {
    /// A chip of the path bar.
    #[default]
    PathBar,
    /// A toggle of a panel of its workbench; the path bar does not show it.
    Panel,
    /// A chip of the bar with nothing in hand, and the switch of the same key on the bars of the workbench's tools
    /// set with it: one mode of the workbench, as the released sketch held construction (`tool.construction`).
    RestBar,
}

/// A switch of the path bar, by the workbench that declares it and its key: two workbenches may each declare a snap.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PathSwitchRef {
    /// The workbench.
    pub bench: WorkbenchId,
    /// The switch.
    pub key: SwitchKey,
}

/// The state of every switch of the path bar of the workbenches that are on: what the hooks of a tool read (the snap,
/// the grid, the ties laid while drawing, the work on another part's face in context). Made from the switches the
/// registry holds, so a switch a tool reads is one some workbench declares.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PathSwitches {
    lit: BTreeMap<PathSwitchRef, Lit>,
}

impl PathSwitches {
    /// Every switch `declared`: one the path bar holds as `set` holds it, else at its state before the person sets it;
    /// one a settings row holds as `settings` holds that row. A state of a switch no workbench declares is not kept.
    #[must_use]
    pub fn of(
        declared: &[Owned<PathSwitchSpec>],
        set: &BTreeMap<PathSwitchRef, Lit>,
        settings: &SettingsStore,
    ) -> PathSwitches {
        let mut lit = BTreeMap::new();
        for owned in declared {
            let switch = PathSwitchRef { bench: owned.bench.clone(), key: owned.item.key.clone() };
            let is = match &owned.item.held {
                SwitchHeld::Bar { default } | SwitchHeld::Shared { default } => {
                    set.get(&switch).copied().unwrap_or(*default)
                }
                // a held switch names a switch row: a value of another kind reads as off
                SwitchHeld::Setting { field } => {
                    if let SettingValue::Switch(ticked) = settings.value(field) {
                        Lit::from(ticked)
                    } else {
                        Lit::Off
                    }
                }
            };
            lit.insert(switch, is);
        }
        PathSwitches { lit }
    }

    /// The state of a switch; `None` for a switch no workbench that is on declares.
    #[must_use]
    pub fn lit(&self, switch: &PathSwitchRef) -> Option<Lit> {
        self.lit.get(switch).copied()
    }
}

/// The content of a panel.
#[derive(Clone, Debug, PartialEq)]
pub struct DeclaredPanel {
    /// The rows, top to bottom.
    pub rows: Vec<UiRow>,
}

/// The content of a card.
#[derive(Clone, Debug, PartialEq)]
pub struct DeclaredCard {
    /// Its title.
    pub title: Phrase,
    /// The rows, top to bottom.
    pub rows: Vec<UiRow>,
}

/// One row of a declared panel or card.
#[derive(Clone, Debug, PartialEq)]
pub enum UiRow {
    /// A heading.
    Heading(Phrase),
    /// Words with their tone.
    Say(Notice),
    /// Words read less than the rows about them, small and dim: a count, where a thing stands, how to work it.
    Note(Phrase),
    /// Small words in the colour of a state of the scheme, with no mark of a tone: where a sketch stands (the colour of
    /// a sketch free to move, or held), the constraints that repeat the others (the colour of a note). A message - a
    /// warning, a refusal, an error - is [`UiRow::Say`], its colour and mark the voice's.
    Tinted(TintedRow),
    /// A line across, between the parts of a panel.
    Line,
    /// A caption and what it reads.
    Readout(ReadoutRow),
    /// A bar of how far a work stands: what is done of how much, the window kept drawing while it shows.
    Progress(ProgressRow),
    /// A value of the document, shown and edited in place through [`value_request`].
    Value(ValueRow),
    /// A choice among words.
    Choice(ChoiceRow),
    /// An on/off row.
    Toggle(ToggleRow),
    /// A button.
    Button(ButtonRow),
    /// A list; it takes the height of its container and scrolls.
    List(ListRow),
    /// A titled group of rows, foldable.
    Group(GroupRow),
    /// A name edited in place, given at every key that changes it ([`UiEvent::Renamed`]), as the released field gave
    /// it.
    Name(NameRow),
    /// A number of the workbench's own - no value of the document - edited in place, given once, by Enter or by leaving
    /// the field ([`UiEvent::Numbered`]).
    Number(NumberRow),
    /// A text of many lines edited in place.
    Text(TextRow),
    /// Words read line by line, not changed.
    Code(CodeRow),
    /// Parts beside each other.
    Columns(ColumnsRow),
    /// Buttons on one line.
    Buttons(ButtonsRow),
    /// A picture: of a body, of a drawing.
    Picture(PictureRow),
    /// A figure turned about an upright axis: a cutter in its holder.
    Profile(crate::ProfileRow),
}

/// A number of a workbench edited in place.
#[derive(Clone, Debug, PartialEq)]
pub struct NumberRow {
    /// The row, as its event names it.
    pub id: RowCode,
    /// Its caption.
    pub caption: MessageKey,
    /// The number held; `None` for one not known, its field empty.
    pub value: Option<f64>,
    /// What it takes.
    pub spec: qymcad_value::ValueSpec,
    /// What its field left empty means.
    pub empty: NumberEmpty,
}

/// What the field of a number row left empty means.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NumberEmpty {
    /// Nothing: the number held stands.
    Refused,
    /// The number is not known ([`Numbered::value`] `None`): a size of a cutter the maker does not give.
    Unknown,
}

/// A name edited in place.
#[derive(Clone, Debug, PartialEq)]
pub struct NameRow {
    /// The row, as its event names it.
    pub id: RowCode,
    /// Its caption.
    pub caption: MessageKey,
    /// The name as the document holds it: given, or made by the program.
    pub name: DisplayName,
    /// Whether the text may be left empty.
    pub empty: NameEmpty,
}

/// What a name row does with a text left empty.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum NameEmpty {
    /// It gives none: the name held stands.
    #[default]
    Refused,
    /// It is given: a word that may be missing (a maker, a note), a name the program makes when none is typed.
    Given,
}

/// Small words in the colour of a role of the scheme, with what they say under the pointer.
#[derive(Clone, Debug, PartialEq)]
pub struct TintedRow {
    /// The role of the scheme whose colour they are drawn in.
    pub role: Role,
    /// The words.
    pub words: Phrase,
    /// What the words say under the pointer.
    pub hint: Option<Phrase>,
}

/// A caption and what it reads.
#[derive(Clone, Debug, PartialEq)]
pub struct ReadoutRow {
    /// The caption.
    pub caption: MessageKey,
    /// What it reads.
    pub reads: Phrase,
}

/// A bar of how far a work stands, its words on it.
#[derive(Clone, Debug, PartialEq)]
pub struct ProgressRow {
    /// What the work is and how far it stands, in words, written over the bar.
    pub caption: Phrase,
    /// How many of its parts are done.
    pub done: u32,
    /// How many parts it has; a work of none reads as begun.
    pub of: u32,
}

/// A value of the document shown and edited in place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValueRow {
    /// The value.
    pub key: ValueKey,
    /// Its caption.
    pub caption: MessageKey,
}

/// A choice among words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChoiceRow {
    /// The row, as its event names it.
    pub id: RowCode,
    /// Its caption.
    pub caption: MessageKey,
    /// The choices.
    pub choices: Vec<ModeChoice>,
    /// The choice standing.
    pub chosen: ChoiceKey,
    /// How the choices are laid.
    pub look: ChoiceLook,
}

/// How the choices of a row are laid.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ChoiceLook {
    /// In a drop-down list after the caption.
    #[default]
    List,
    /// All on one line, the one standing lit: the parts of a window, one shown at a time.
    Tabs,
}

/// An on/off row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToggleRow {
    /// The row.
    pub id: RowCode,
    /// Its word.
    pub word: MessageKey,
    /// Its state.
    pub is: Lit,
    /// What it says under the pointer.
    pub hint: Option<MessageKey>,
}

/// A list.
#[derive(Clone, Debug, PartialEq)]
pub struct ListRow {
    /// The row.
    pub id: RowCode,
    /// The items.
    pub items: Vec<ListItem>,
    /// The kinds an item picked lights in the view.
    pub picks: Vec<WantKind>,
    /// Whether the person may carry its items to another place ([`UiEvent::ListCarried`]).
    pub carry: ListCarry,
    /// What the field of a search over its items says while nothing is typed; `None`: no search. The items whose words
    /// hold what is typed stand with those over them.
    pub search: Option<Key>,
    /// The heads of its columns, the items sorted by a click on one; `None`: no heads, the items as declared.
    pub heads: Option<ListHeads>,
}

/// Whether the items of a list are carried by dragging.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ListCarry {
    /// Not carried: picked only.
    Fixed,
    /// Carried between items: a new order.
    Between,
    /// Carried between items and into one: a regrouping (an operation into a setup).
    BetweenAndInto,
    /// Carried out of the list onto the view ([`UiEvent::ListCarriedOut`]), never to another place of the list.
    OntoView,
}

/// One item of a list.
#[derive(Clone, Debug, PartialEq)]
pub struct ListItem {
    /// The item, as its event names it.
    pub id: RowCode,
    /// Its words.
    pub text: Phrase,
    /// Its icon.
    pub icon: Option<IconRef>,
    /// The record it stands for, lit in the view while the item is hovered.
    pub about: Option<AnyId>,
    /// Whether the item carries a button that deletes what it stands for ([`UiEvent::ListDeleted`]).
    pub delete: ItemDelete,
    /// Whether the item is drawn lit, as a state it is in (a part grounded) rather than a pick of the person.
    pub lit: ItemLit,
    /// Its mark, its value and its own button, where it has them.
    pub extras: ItemExtras,
}

/// What an item of a list may carry besides its words: none by default.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ItemExtras {
    /// The mark before its words, in the tone of where it stands, its words said under the pointer: a constraint
    /// arguing with the others (an error), one the others hold already (a warning). `None`: no mark.
    pub mark: Option<Notice>,
    /// A value of the document edited on the item, after its words, as a value row edits it.
    pub value: Option<ValueKey>,
    /// A button of its own before its delete ([`UiEvent::ListPressed`]).
    pub button: Option<ItemButton>,
    /// What the item says under the pointer: the released grounding row's "Ground or release a part".
    pub hint: Option<Phrase>,
    /// Words after its own, weak and small on the same line: the kind and the parts of a joint, what a connector
    /// holds, the ratio of a relation, as the released rows wrote them.
    pub note: Option<Phrase>,
    /// What the item says of its state after its note, small, in the tone of each, on the same line: a joint that
    /// could not enter the solve, one the others leave unsatisfied, one at its stop, as the released row wrote them.
    pub said: Vec<ItemSaid>,
    /// Where it stands in a list drawn as a tree.
    pub place: ItemPlace,
    /// The state of the work it stands for, its mark on the right of the item.
    pub state: Option<ItemState>,
    /// The short values in the columns on its right.
    pub cells: Vec<ItemCell>,
    /// The record of an add-on a click on it selects, beside what is selected as the keys held say; it stands lit
    /// while selected, and the right button on it opens the menu of the selection. `None`: a click is the workbench's
    /// ([`UiEvent::ListPicked`]).
    pub selects: Option<LaidRef>,
    /// The tick before its words ([`UiEvent::ListTicked`]).
    pub tick: ItemTick,
    /// The picture drawn small in place of its icon, the icon standing until it is drawn.
    pub picture: Option<PictureOf>,
}

/// A state an item of a list says on its line: the words in their tone, and what they say further under the pointer.
#[derive(Clone, Debug, PartialEq)]
pub struct ItemSaid {
    /// The words and their tone.
    pub notice: Notice,
    /// What they say under the pointer: why, and what to do.
    pub hint: Option<Phrase>,
}

/// A button of an item of a list besides its delete: pressed ([`UiEvent::ListPressed`]), or with entries a menu whose
/// entry picked is chosen ([`UiEvent::ListChosen`]), as the released row of a joint offered its stops.
#[derive(Clone, Debug, PartialEq)]
pub struct ItemButton {
    /// Its glyph.
    pub glyph: ItemGlyph,
    /// What it says under the pointer.
    pub hint: Phrase,
    /// The entries of its menu; none: a plain press.
    pub menu: Vec<ItemChoice>,
}

/// An entry of the menu of an item's button.
#[derive(Clone, Debug, PartialEq)]
pub struct ItemChoice {
    /// What the entry is told by in the event.
    pub code: RowCode,
    /// Its words.
    pub words: Phrase,
    /// What it says under the pointer.
    pub hint: Option<Phrase>,
}

/// An entry of the menu of an item's button picked: the item, and the entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemChosen {
    /// The item.
    pub item: ListPicked,
    /// The entry's code.
    pub choice: RowCode,
}

/// A glyph of the toolkit's font of icons a button of a panel wears before its words, a button of an item of a list or
/// a held switch of a tool in their place, as the released panels and bars drew `ph::*` there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ItemGlyph {
    /// A ruler: a dimension made a reference.
    Ruler,
    /// A function: the parameters of the document.
    Function,
    /// A link: points made one.
    Link,
    /// A simple pencil: a thing opened for editing.
    Pencil,
    /// A trash: a thing deleted.
    Trash,
    /// Arrows into a line: a joint driven to a stop.
    Stop,
    /// A closed lock: a value set and held (the switch of a tool held on).
    Lock,
    /// An open lock: a value left free.
    LockOpen,
    /// Two arrows past each other: two roles swapped.
    Swap,
    /// An arrow down and an arrow up: a direction turned over.
    Flip,
    /// A polygon: the contours of a sketch picked again.
    Polygon,
    /// A cube: a face of a body to pick, a part.
    Cube,
    /// Sheets over each other: an assembly.
    Stack,
    /// Four arrows outwards: a thing moved where it stands (a sketch along its plane).
    Move,
    /// A square with an arrow out of it: a thing set onto another base (a sketch onto another plane).
    Place,
    /// An arrow round clockwise: a turn by a step (a quarter turn of an axis).
    Turn,
    /// A crosshair: the next click aims at something (the axis of an end of a joint).
    Aim,
    /// A triangle pointing on: a motion played.
    Play,
    /// Two bars: what plays stands.
    Pause,
    /// An arrow back to a line: back to the start.
    ToStart,
    /// An arrow on to a line: on to the end.
    ToEnd,
    /// A triangle back to a bar: one step back.
    StepBack,
    /// A triangle on to a bar: one step on.
    StepOn,
    /// Two triangles back: a stretch back.
    Back,
    /// Two triangles on: a stretch on.
    On,
    /// A round box with a dot: the one of several that is in use.
    Chosen,
    /// A round box with none: one that may be put in use in its place.
    Unchosen,
}

/// Whether an item of a list is drawn lit: a state of what it stands for shown on the item itself, as a grounded part
/// of the grounding list stands lit and a free one plain.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ItemLit {
    /// Drawn plain.
    #[default]
    Plain,
    /// Drawn lit.
    Lit,
}

/// Whether an item of a list carries a button that deletes what it stands for: a joint, a mate, a relation or a
/// connector of the panel of joints is deleted from its own row, as the list is where a person finds it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ItemDelete {
    /// No button: the item is only picked.
    #[default]
    Kept,
    /// A cross beside the item asks its workbench to delete it.
    Offered,
    /// A trash beside the item asks its workbench to delete it, as the released list of the constraints of a sketch
    /// wore it.
    Trash,
}

/// A titled group of rows.
#[derive(Clone, Debug, PartialEq)]
pub struct GroupRow {
    /// The group, as the interface keeps its fold by.
    pub id: RowCode,
    /// Its title.
    pub title: Phrase,
    /// Whether it starts folded.
    pub fold: Fold,
    /// Its rows.
    pub rows: Vec<UiRow>,
}

/// Whether a group, or a section of the box of a tool, is folded.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub enum Fold {
    /// Open.
    Open,
    /// Folded.
    Folded,
}

impl Fold {
    /// The other of the two: what a press of its arrow leaves.
    #[must_use]
    pub fn flipped(self) -> Fold {
        match self {
            Fold::Open => Fold::Folded,
            Fold::Folded => Fold::Open,
        }
    }
}

/// What the person did in a declared row.
#[derive(Clone, Debug, PartialEq)]
pub enum UiEvent {
    /// A button of this row pressed.
    Button(RowCode),
    /// A choice made.
    ChoiceMade(ChoiceMade),
    /// A toggle switched.
    Toggled(Toggled),
    /// An item of a list picked: a single click.
    ListPicked(ListPicked),
    /// An item of a list opened: the second click of a double click, sent after its [`UiEvent::ListPicked`].
    ListOpened(ListPicked),
    /// The delete button of an item of a list pressed ([`ItemDelete::Offered`]).
    ListDeleted(ListPicked),
    /// The button of its own of an item of a list pressed ([`ItemExtras::button`]).
    ListPressed(ListPicked),
    /// An entry of the menu of the button of an item of a list picked ([`ItemButton::menu`]).
    ListChosen(ItemChosen),
    /// A name given in a name row.
    Renamed(Renamed),
    /// A number given in a number row.
    Numbered(Numbered),
    /// A text given in a text row.
    TextGiven(TextGiven),
    /// An item of a list carried and let go on another ([`ListRow::carry`]): the workbench turns it into its one
    /// operation, or refuses it in words.
    ListCarried(ListCarried),
    /// An item of a list carried out of it and let go over the view ([`ListCarry::OntoView`]).
    ListCarriedOut(ListPicked),
    /// The tick of an item of a list pressed ([`ItemExtras::tick`]).
    ListTicked(ListPicked),
    /// The folder the person chose for a row that asked one ([`crate::BenchAsk::ChooseFolder`]).
    FolderChosen(FolderChosen),
}

/// A folder chosen for a row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolderChosen {
    /// The row that asked.
    pub row: RowCode,
    /// The folder.
    pub folder: std::path::PathBuf,
}

/// An item of a list carried and let go.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListCarried {
    /// The row.
    pub row: RowCode,
    /// The item carried.
    pub item: RowCode,
    /// The item it was let go on.
    pub onto: RowCode,
    /// The zone of that item: before it, after it, into it.
    pub zone: qymcad_ops::DropZone,
}

/// A number given in a number row: another than it held, judged by its spec.
#[derive(Clone, Debug, PartialEq)]
pub struct Numbered {
    /// The row.
    pub row: RowCode,
    /// The number; `None` for a field of [`NumberEmpty::Unknown`] left empty.
    pub value: Option<f64>,
}

/// A name given in a name row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Renamed {
    /// The row.
    pub row: RowCode,
    /// The name given, as typed.
    pub text: String,
}

/// A choice made in a row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChoiceMade {
    /// The row.
    pub row: RowCode,
    /// The choice.
    pub choice: ChoiceKey,
}

/// A toggle switched.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Toggled {
    /// The row.
    pub row: RowCode,
    /// Its state now.
    pub is: Lit,
}

/// An item of a list picked, or its delete button pressed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListPicked {
    /// The row.
    pub row: RowCode,
    /// The item.
    pub item: RowCode,
}

/// The request an edit of the value `key` on a card or a panel makes: the document's one door for a value, so a card
/// cannot set a value the field of a tool would refuse.
#[must_use]
pub fn value_request(key: ValueKey, input: ValueInput) -> OpRequest {
    OpRequest::Value(ValueOp::SetValue(SetValue { key, input }))
}

/// A workbench's section of the settings window: its title and its rows. The record behind the rows is the
/// workbench's own, kept in the settings under its code.
#[derive(Clone, Debug, PartialEq)]
pub struct SettingsSectionSpec {
    /// The title.
    pub title: MessageKey,
    /// The rows.
    pub rows: Vec<SettingRow>,
}

/// The words a workbench brings: nothing for a built-in one (its words are in the program's catalogue), the
/// catalogue files of a plugin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalogueSource {
    /// The plugin whose catalogue it is.
    pub plugin: PluginId,
    /// Its files, one per language.
    pub files: Vec<CatalogueFile>,
}

/// One catalogue file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalogueFile {
    /// The language.
    pub language: LanguageCode,
    /// The file's text.
    pub text: String,
}

/// The icons a plugin brings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IconSource {
    /// The plugin.
    pub plugin: PluginId,
    /// Its icons.
    pub files: Vec<IconFile>,
}

/// One icon of a plugin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IconFile {
    /// Its name.
    pub name: Code,
    /// Its SVG.
    pub svg: Vec<u8>,
}
