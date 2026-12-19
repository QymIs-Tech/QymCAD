//! What a plugin's workbench declares and answers, across the boundary: its head, its commands, its panels and
//! cards, the rows they show, the events of those rows, its asks and its claims.

use std::collections::BTreeSet;

use qymcad_doc::ComponentKind;
use qymcad_help::SectionId;
use qymcad_settings::hotkeys::{Chord, KeyName, Modifier};
use qymcad_tool::{
    ActionCode, ActionId, ActionSpelling, BenchAsk, BenchHead, BenchView, Binding, ButtonDoes, ButtonRow, CardKey,
    CardSpec, ChoiceKey, ChoiceRow, Claim, CommandId, CommandPlace, CommandRow, DeclaredCard, DeclaredPanel, Fold,
    GroupKey, GroupRow, ItemDelete, ListItem, ListPicked, ListRow, Lit, MenuPath, ModeIs, ModeKey, Needs, Origin,
    PanelCode, PanelSlot, PanelSpec, Preset, ReadoutRow, RowCode, Runs, Shelf, SwitchIs, SwitchKey, TakeRequest,
    ToggleRow, ToolRequest, ToolRun, UiEvent, UiRow, ValueRow, WorkbenchId,
};

use super::{Scope, any_in, lit_in, lit_out, row_kind_in, value_key_in, want_in};
use crate::bindings::{wit, wit_req, wit_uit};

same_cases!(
    in key_in,
    KeyName,
    wit_uit::KeyName,
    [
        A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P, Q, R, S, T, U, V, W, X, Y, Z, Num0, Num1, Num2, Num3, Num4,
        Num5, Num6, Num7, Num8, Num9, F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12, Escape, Enter, Tab, Space,
        Backspace, Delete, Insert, Home, End, PageUp, PageDown, ArrowUp, ArrowDown, ArrowLeft, ArrowRight,
    ]
);

same_cases!(in item_delete_in, ItemDelete, wit_uit::ItemDelete, [Kept, Offered]);

/// A workbench a plugin declares: its id scoped to the plugin, its head, and its switch before the person sets it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct BenchDecl {
    /// The workbench.
    pub(crate) id: WorkbenchId,
    /// Its name, icon and help section.
    pub(crate) head: BenchHead,
    /// Its switch before the person sets it.
    pub(crate) default: Lit,
}

/// A row of a declared list and how many flat rows it took: itself and, for a group, its span.
struct TakenRow {
    row: UiRow,
    used: usize,
}

fn chord_in(chord: wit_uit::Chord) -> Chord {
    let mut modifiers = BTreeSet::new();
    if chord.modifiers.contains(wit_uit::Modifiers::CONTROL) {
        modifiers.insert(Modifier::Control);
    }
    if chord.modifiers.contains(wit_uit::Modifiers::COMMAND) {
        modifiers.insert(Modifier::Command);
    }
    if chord.modifiers.contains(wit_uit::Modifiers::SHIFT) {
        modifiers.insert(Modifier::Shift);
    }
    Chord { modifiers, key: key_in(chord.key) }
}

fn binding_in(binding: &wit_uit::Binding) -> Option<Binding> {
    match binding {
        wit_uit::Binding::Chord(chord) => Some(Binding::Chord(chord_in(*chord))),
        wit_uit::Binding::Sequence(chords) => Binding::of(chords.iter().copied().map(chord_in).collect()),
        wit_uit::Binding::Unbound => Some(Binding::Unbound),
    }
}

/// A preset a plugin wrote.
pub(crate) fn preset_in(preset: &wit_uit::Preset) -> Option<Preset> {
    Some(Preset {
        modes: preset
            .modes
            .iter()
            .map(|mode| {
                Some(ModeIs { group: ModeKey::new(&mode.group).ok()?, choice: ChoiceKey::new(&mode.choice).ok()? })
            })
            .collect::<Option<_>>()?,
        switches: preset
            .switches
            .iter()
            .map(|switch| Some(SwitchIs { key: SwitchKey::new(&switch.key).ok()?, is: lit_in(switch.is) }))
            .collect::<Option<_>>()?,
    })
}

impl Scope<'_> {
    /// A workbench a plugin declares.
    pub(crate) fn bench_decl(&self, decl: &wit_uit::BenchDecl) -> Option<BenchDecl> {
        let id = self.bench(&decl.id)?;
        let help = SectionId::new(id.as_str())?;
        Some(BenchDecl {
            head: BenchHead { name: self.key(&decl.name)?, icon: self.icon(&decl.icon)?, help },
            id,
            default: lit_in(decl.default),
        })
    }

    /// A tool a plugin's command or ask takes.
    pub(crate) fn tool_run(&self, run: &wit_uit::ToolRun) -> Option<ToolRun> {
        let preset = match &run.preset {
            Some(preset) => Some(preset_in(preset)?),
            None => None,
        };
        Some(ToolRun { tool: self.tool_id(&run.tool)?, preset })
    }

    /// A command a plugin declares. Its keys act in its workbench's area, under its own code unless the row names
    /// one.
    pub(crate) fn command_row(&self, row: &wit_uit::CommandRow) -> Option<CommandRow> {
        let bench = self.bench(&row.bench)?;
        let command = qymcad_value::Code::new(&row.id).ok()?;
        let action = match &row.hotkey {
            Some(hotkey) => ActionId::new(ActionSpelling { area: bench.as_str(), action: &hotkey.action })?,
            None => ActionId::new(ActionSpelling { area: bench.as_str(), action: command.as_str() })?,
        };
        let key = match &row.hotkey {
            Some(hotkey) => binding_in(&hotkey.binding)?,
            None => Binding::Unbound,
        };
        let group = match &row.group {
            // a plugin's group is captioned by the key of its own catalogue its code names
            Some(group) => Some(qymcad_tool::BarGroup {
                key: GroupKey::new(group).ok()?,
                caption: self.key(&wit::MessageKey::Own(group.clone()))?,
            }),
            None => None,
        };
        let places = row.places.iter().map(|place| self.place(place)).collect::<Option<_>>()?;
        Some(CommandRow {
            action,
            id: CommandId { bench, command },
            name: self.key(&row.name)?,
            hint: self.key(&row.hint)?,
            icon: self.icon(&row.icon)?,
            help: self.article(&row.help)?,
            key,
            group,
            shelf: match row.shelf {
                wit_uit::Shelf::Bar => Shelf::Bar,
                wit_uit::Shelf::SearchOnly => Shelf::SearchOnly,
            },
            places,
            needs: match &row.needs {
                wit_uit::Needs::Anything => Needs::Anything,
                wit_uit::Needs::SketchOpen => Needs::SketchOpen,
                wit_uit::Needs::InPart => Needs::InPart,
                wit_uit::Needs::InAssembly => Needs::InAssembly,
                wit_uit::Needs::Picked(kinds) => Needs::Picked(kinds.iter().map(|kind| want_in(*kind)).collect()),
            },
            runs: match &row.runs {
                wit_uit::Runs::Tool(run) => Runs::Tool(self.tool_run(run)?),
                wit_uit::Runs::Action(action) => Runs::Action(ActionCode::new(action).ok()?),
            },
            lit_by: qymcad_tool::LitBy::Tool,
        })
    }

    fn place(&self, place: &wit_uit::CommandPlace) -> Option<CommandPlace> {
        Some(match place {
            wit_uit::CommandPlace::Toolbar => CommandPlace::Toolbar,
            wit_uit::CommandPlace::Menu(path) => {
                CommandPlace::Menu(MenuPath { path: path.iter().map(|key| self.key(key)).collect::<Option<_>>()? })
            }
            wit_uit::CommandPlace::CanvasMenu(kinds) => {
                CommandPlace::CanvasMenu(kinds.iter().map(|kind| want_in(*kind)).collect())
            }
            wit_uit::CommandPlace::TreeMenu(kinds) => {
                CommandPlace::TreeMenu(kinds.iter().map(|kind| row_kind_in(*kind)).collect())
            }
            wit_uit::CommandPlace::PropertiesButton(card) => CommandPlace::PropertiesButton(CardKey::new(card).ok()?),
        })
    }

    /// A panel a plugin declares.
    pub(crate) fn panel_spec(&self, panel: &wit_uit::PanelSpec) -> Option<PanelSpec> {
        Some(PanelSpec {
            key: PanelCode::new(&panel.key).ok()?,
            slot: match panel.slot {
                wit_uit::PanelSlot::Left => PanelSlot::Left,
                wit_uit::PanelSlot::Right => PanelSlot::Right,
                wit_uit::PanelSlot::Bottom => PanelSlot::Bottom,
            },
            title: self.key(&panel.title)?,
        })
    }

    /// A card a plugin declares.
    pub(crate) fn card_spec(card: &wit_uit::CardSpec) -> Option<CardSpec> {
        Some(CardSpec {
            key: CardKey::new(&card.key).ok()?,
            shows_for: card.shows_for.iter().map(|kind| want_in(*kind)).collect(),
            order: card.order,
        })
    }

    /// The content of a plugin's card.
    pub(crate) fn declared_card(&self, card: &wit_uit::DeclaredCard, bench: &WorkbenchId) -> Option<DeclaredCard> {
        Some(DeclaredCard { title: self.phrase(&card.title)?, rows: self.rows(&card.rows, bench)? })
    }

    /// The content of a plugin's panel.
    pub(crate) fn declared_panel(&self, panel: &wit_uit::DeclaredPanel, bench: &WorkbenchId) -> Option<DeclaredPanel> {
        Some(DeclaredPanel { rows: self.rows(&panel.rows, bench)? })
    }

    /// Flat rows made a tree again: a group holds the `span` rows after it, its own nested groups and their rows
    /// counted. A span past the end of the list is refused.
    fn rows(&self, rows: &[wit_uit::UiRow], bench: &WorkbenchId) -> Option<Vec<UiRow>> {
        let mut at = 0;
        let mut out = Vec::new();
        while at < rows.len() {
            let taken = self.row(rows, at, bench)?;
            out.push(taken.row);
            at = at.checked_add(taken.used)?;
        }
        Some(out)
    }

    /// The row at `at` and how many flat rows it took (itself and, for a group, its span).
    fn row(&self, rows: &[wit_uit::UiRow], at: usize, bench: &WorkbenchId) -> Option<TakenRow> {
        let row = match rows.get(at)? {
            wit_uit::UiRow::Heading(phrase) => UiRow::Heading(self.phrase(phrase)?),
            wit_uit::UiRow::Say(notice) => UiRow::Say(self.notice(notice)?),
            wit_uit::UiRow::Readout(readout) => {
                UiRow::Readout(ReadoutRow { caption: self.key(&readout.caption)?, reads: self.phrase(&readout.reads)? })
            }
            wit_uit::UiRow::Value(value) => {
                UiRow::Value(ValueRow { key: value_key_in(&value.key)?, caption: self.key(&value.caption)? })
            }
            wit_uit::UiRow::Choice(choice) => UiRow::Choice(ChoiceRow {
                id: RowCode::new(&choice.id).ok()?,
                caption: self.key(&choice.caption)?,
                choices: choice.choices.iter().map(|c| self.mode_choice(c)).collect::<Option<_>>()?,
                chosen: ChoiceKey::new(&choice.chosen).ok()?,
                look: qymcad_tool::ChoiceLook::List,
            }),
            wit_uit::UiRow::Toggle(toggle) => UiRow::Toggle(ToggleRow {
                id: RowCode::new(&toggle.id).ok()?,
                word: self.key(&toggle.word)?,
                is: lit_in(toggle.is),
                hint: None,
            }),
            wit_uit::UiRow::Button(button) => UiRow::Button(ButtonRow {
                word: self.key(&button.word)?,
                icon: match &button.icon {
                    Some(icon) => Some(self.icon(icon)?),
                    None => None,
                },
                does: match &button.does {
                    wit_uit::ButtonDoes::Command(command) => ButtonDoes::Command(CommandId {
                        bench: bench.clone(),
                        command: qymcad_value::Code::new(command).ok()?,
                    }),
                    wit_uit::ButtonDoes::Event(event) => ButtonDoes::Event(RowCode::new(event).ok()?),
                },
                hint: None,
                can: qymcad_tool::ButtonCan::Pressable,
            }),
            wit_uit::UiRow::List(list) => UiRow::List(ListRow {
                id: RowCode::new(&list.id).ok()?,
                items: list.items.iter().map(|item| self.list_item(item)).collect::<Option<_>>()?,
                picks: list.picks.iter().map(|kind| want_in(*kind)).collect(),
                // a package's list declares no carry: its items are picked only
                carry: qymcad_tool::ListCarry::Fixed,
                search: None,
                heads: None,
            }),
            wit_uit::UiRow::Group(group) => {
                let span = usize::try_from(group.span).ok()?;
                let first = at.checked_add(1)?;
                let end = first.checked_add(span)?;
                let inner = rows.get(first..end)?;
                let row = UiRow::Group(GroupRow {
                    id: RowCode::new(&group.id).ok()?,
                    title: self.phrase(&group.title)?,
                    fold: match group.fold {
                        wit_uit::Fold::Open => Fold::Open,
                        wit_uit::Fold::Folded => Fold::Folded,
                    },
                    rows: self.rows(inner, bench)?,
                });
                return Some(TakenRow { row, used: span.checked_add(1)? });
            }
        };
        Some(TakenRow { row, used: 1 })
    }

    fn list_item(&self, item: &wit_uit::ListItem) -> Option<ListItem> {
        Some(ListItem {
            id: RowCode::new(&item.id).ok()?,
            text: self.phrase(&item.text)?,
            icon: match &item.icon {
                Some(icon) => Some(self.icon(icon)?),
                None => None,
            },
            about: match &item.about {
                Some(id) => Some(any_in(id)?),
                None => None,
            },
            delete: item_delete_in(item.delete),
            lit: qymcad_tool::ItemLit::Plain,
            extras: qymcad_tool::ItemExtras::default(),
        })
    }

    /// What a plugin's hook asks the program to do.
    pub(crate) fn asks(&self, asks: &[wit_uit::Ask]) -> Option<Vec<BenchAsk>> {
        asks.iter()
            .map(|ask| match ask {
                wit_uit::Ask::Tool(wit_uit::ToolRequest::Take(run)) => {
                    let run = self.tool_run(run)?;
                    Some(BenchAsk::Tool(ToolRequest::Take(TakeRequest::fresh(
                        run.tool,
                        run.preset,
                        Origin::Plugin(self.plugin.clone()),
                    ))))
                }
                wit_uit::Ask::Tool(wit_uit::ToolRequest::PutDown) => Some(BenchAsk::Tool(ToolRequest::PutDown)),
                wit_uit::Ask::Say(notice) => Some(BenchAsk::Say(self.notice(notice)?)),
            })
            .collect()
    }
}

/// What the person did in a declared row, as the package writes it.
pub(crate) fn ui_event_out(event: &UiEvent) -> wit_uit::UiEvent {
    match event {
        UiEvent::Button(row) => wit_uit::UiEvent::Button(row.as_str().to_owned()),
        UiEvent::ChoiceMade(made) => wit_uit::UiEvent::ChoiceMade(wit_uit::ChoiceMade {
            row: made.row.as_str().to_owned(),
            choice: made.choice.as_str().to_owned(),
        }),
        UiEvent::Toggled(toggled) => wit_uit::UiEvent::Toggled(wit_uit::Toggled {
            row: toggled.row.as_str().to_owned(),
            is: lit_out(toggled.is),
        }),
        // the package's lists know a pick only: the second click of a double click reaches it as a pick again, and so
        // would the button, the tick and the carry its items have not
        UiEvent::ListPicked(picked)
        | UiEvent::ListOpened(picked)
        | UiEvent::ListPressed(picked)
        | UiEvent::ListCarriedOut(picked)
        | UiEvent::ListTicked(picked) => wit_uit::UiEvent::ListPicked(list_picked_out(picked)),
        UiEvent::ListDeleted(picked) => wit_uit::UiEvent::ListDeleted(list_picked_out(picked)),
        // a package's items carry no button of their own and it declares no row of a name, of a number or of a text:
        // the program's own rows send these, which never reach a package; read as a pick of the item and a press of
        // the row if they did
        UiEvent::ListChosen(chosen) => wit_uit::UiEvent::ListPicked(list_picked_out(&chosen.item)),
        UiEvent::ListCarried(carried) => wit_uit::UiEvent::ListPicked(wit_uit::ListPicked {
            row: carried.row.as_str().to_owned(),
            item: carried.item.as_str().to_owned(),
        }),
        UiEvent::Renamed(renamed) => wit_uit::UiEvent::Button(renamed.row.as_str().to_owned()),
        UiEvent::Numbered(numbered) => wit_uit::UiEvent::Button(numbered.row.as_str().to_owned()),
        UiEvent::TextGiven(given) => wit_uit::UiEvent::Button(given.row.as_str().to_owned()),
        UiEvent::FolderChosen(chosen) => wit_uit::UiEvent::Button(chosen.row.as_str().to_owned()),
    }
}

/// An item of a list, as the package writes it.
fn list_picked_out(picked: &ListPicked) -> wit_uit::ListPicked {
    wit_uit::ListPicked { row: picked.row.as_str().to_owned(), item: picked.item.as_str().to_owned() }
}

/// What a workbench is shown in, as the package writes it.
pub(crate) fn context_out(view: &BenchView<'_>) -> wit_uit::ContextView {
    let component = qymcad_ops::component_worked_in(view.doc, view.context);
    let kind = match view.doc.component(component).map(|c| c.kind) {
        Some(ComponentKind::Part) => wit_req::ComponentKind::Part,
        Some(ComponentKind::Assembly) | None => wit_req::ComponentKind::Assembly,
    };
    wit_uit::ContextView {
        component: wit::ComponentId { raw: component.raw() },
        kind,
        sketch: view.sketch.map(|sketch| wit::SketchId { raw: sketch.raw() }),
    }
}

/// Whether a plugin's bench claims the context, as it answered.
pub(crate) fn claim_in(claim: wit_uit::Claim) -> Claim {
    match claim {
        wit_uit::Claim::Active => Claim::Active,
        wit_uit::Claim::Available => Claim::Available,
        wit_uit::Claim::No => Claim::No,
    }
}
