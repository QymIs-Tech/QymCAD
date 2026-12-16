//! THE REGISTRY -> CONTRIBUTION ADAPTER: what the workbenches declared - panels in a place, cards for what is picked -
//! made panels and cards of the shell, each drawn from the rows its workbench answers for this frame by the interface
//! crate's one drawing of declared rows ([`declared_panel`], [`declared_card`]). A declared panel or card stands only
//! while its workbench is the one worked in; a card only while something it shows for is picked; a panel declared for
//! the place of the cards stands after the cards, whatever is picked; one declared for a window is a dialog its
//! workbench opens. The commands a workbench places on a card stand
//! under it as buttons.

use qymcad_doc::{DocView, SpecSource, ValueInput, ValueKey};
use qymcad_notice::Notice;
use qymcad_ops::OpsSettle;
use qymcad_phrase::Phrase;
use qymcad_pick::{PickScope, Wants};
use qymcad_select::Accepts;
use qymcad_settings::PanelKey;
use qymcad_shell::{
    Card, CardKey, CardSpec, Content, Contribution, ContributionId, Dialog, DialogId, DialogOutcome, Live, Modality,
    Panel, PanelSpec, PanelView, Place, Slot,
};
use qymcad_tool::{
    CardKey as BenchCardKey, CommandPlace, Owned, PanelCode, PanelSlot, Registry, WorkbenchId, usual::reopened_field,
    window_key,
};
use qymcad_ui::{
    Completion, DeclaredEvent, DeclaredLook, DeclaredState, DeclaredValues, Drivers, Judged, declared_card,
    declared_panel,
};
use qymcad_value::{Ident, Quantity};

use super::named::named_values;
use crate::ask::{Ask, BenchEvent, CommandAsk};
use crate::program::Program;

/// The width a declared panel at a side starts at, points.
const PANEL_WIDTH: f32 = 260.0;
/// The size the window of a declared panel starts at, points: a list, a text of 80 letters and a program beside each
/// other, inside a window of the program of 1280 by 720.
const WINDOW_SIZE: egui::Vec2 = egui::vec2(1080.0, 560.0);

/// WHAT THE WORKBENCHES DECLARED, as the shell registers it.
pub(crate) struct BenchPanels {
    panels: Vec<Owned<qymcad_tool::PanelSpec>>,
    cards: Vec<Owned<qymcad_tool::CardSpec>>,
}

impl BenchPanels {
    /// The declared panels and cards of every workbench of `registry`, the cards in their declared order.
    pub(crate) fn of(registry: &Registry) -> BenchPanels {
        let mut cards = registry.cards().to_vec();
        cards.sort_by_key(|card| card.item.order);
        BenchPanels { panels: registry.panels().to_vec(), cards }
    }
}

/// THE KEY OF A DECLARED PANEL in the layout: its workbench and its code (`machining.plan`), the one spelling.
pub(crate) fn panel_key(bench: &WorkbenchId, code: &PanelCode) -> PanelKey {
    PanelKey(format!("{bench}.{}", code.as_str()))
}

/// Whether the panel `key` of the layout is one the workbench `bench` declared.
pub(crate) fn declared_by(key: &PanelKey, bench: &WorkbenchId) -> bool {
    key.0.strip_prefix(bench.as_str()).is_some_and(|rest| rest.starts_with('.'))
}

impl Contribution<Ask> for BenchPanels {
    fn id(&self) -> ContributionId {
        ContributionId::new("workbenches")
    }

    fn panels(&self) -> Vec<PanelSpec<Ask>> {
        self.panels
            .iter()
            .filter_map(|owned| {
                let key = panel_key(&owned.bench, &owned.item.key).0;
                let slot = match owned.item.slot {
                    PanelSlot::Left => Slot::Left,
                    PanelSlot::Right => Slot::Right,
                    PanelSlot::Bottom => Slot::Bottom,
                    PanelSlot::Cards | PanelSlot::Window => return None,
                };
                Some(PanelSpec {
                    key: PanelKey(key),
                    place: Place::new(slot).resizable(PANEL_WIDTH),
                    content: Content::Panel(Box::new(panel_host(owned))),
                })
            })
            .collect()
    }

    fn cards(&self) -> Vec<CardSpec<Ask>> {
        self.cards
            .iter()
            .map(|owned| {
                let key = format!("{}.{}", owned.bench, owned.item.key.as_str());
                let host = DeclaredCardHost {
                    bench: owned.bench.clone(),
                    key: owned.item.key.clone(),
                    shows_for: Wants { kinds: owned.item.shows_for.clone(), scope: PickScope::AnyVisible },
                    state: DeclaredState::new(egui::Id::new("declared-card").with(&key)),
                };
                let card: Box<dyn Card<Ask>> = Box::new(host);
                CardSpec { key: CardKey::new(&key), card }
            })
            .chain(self.panels.iter().filter(|owned| owned.item.slot == PanelSlot::Cards).map(|owned| {
                let key = panel_key(&owned.bench, &owned.item.key).0;
                let card: Box<dyn Card<Ask>> = Box::new(panel_host(owned));
                CardSpec { key: CardKey::new(&key), card }
            }))
            .collect()
    }

    fn dialogs(&self) -> Vec<Box<dyn Dialog<Ask>>> {
        self.panels
            .iter()
            .filter(|owned| owned.item.slot == PanelSlot::Window)
            .filter_map(|owned| {
                let id = DialogId::new(window_key(&owned.bench, &owned.item.key).ok()?.as_str());
                let dialog: Box<dyn Dialog<Ask>> = Box::new(DeclaredWindowHost { id, panel: panel_host(owned) });
                Some(dialog)
            })
            .collect()
    }
}

/// The panel `owned` as the program draws it, whatever its place.
fn panel_host(owned: &Owned<qymcad_tool::PanelSpec>) -> DeclaredPanelHost {
    let key = panel_key(&owned.bench, &owned.item.key).0;
    DeclaredPanelHost {
        bench: owned.bench.clone(),
        code: owned.item.key.clone(),
        title: Phrase::of_key(owned.item.title.clone()),
        state: DeclaredState::new(egui::Id::new("declared-panel").with(&key)),
    }
}

/// A declared panel of a workbench.
struct DeclaredPanelHost {
    bench: WorkbenchId,
    code: PanelCode,
    title: Phrase,
    state: DeclaredState,
}

impl DeclaredPanelHost {
    /// The rows of the panel, as its workbench declares them for this frame, and what the person did on them.
    fn rows(&mut self, ui: &mut egui::Ui, program: &Program) -> Vec<Ask> {
        let world = &program.world;
        let held = crate::program::tool::held_records(&program.hand.tools);
        let found = world.with_bench(&held, |bench| world.registry.panel(&self.bench, &self.code, bench));
        let Some(panel) = found else { return Vec::new() };
        let events = with_look(program, |look| declared_panel(ui, &panel, look, &mut self.state));
        asks_of(&self.bench, events)
    }
}

impl Panel<Ask> for DeclaredPanelHost {
    fn fill(&mut self, ui: &mut egui::Ui, view: &dyn PanelView) -> Vec<Ask> {
        let Some(program) = Program::of(view) else { return Vec::new() };
        ui.strong(program.world.words.say(&self.title));
        self.rows(ui, program)
    }

    fn live(&self, view: &dyn PanelView) -> Live {
        active(view, &self.bench)
    }
}

/// A declared panel standing in the place of the cards, after them: wanted while its workbench is worked in, whatever
/// is picked, as a section of the properties.
impl Card<Ask> for DeclaredPanelHost {
    fn wanted(&self, view: &dyn PanelView) -> Live {
        active(view, &self.bench)
    }

    fn fill(&mut self, ui: &mut egui::Ui, view: &dyn PanelView) -> Vec<Ask> {
        Panel::fill(self, ui, view)
    }
}

/// A DECLARED PANEL IN A WINDOW OF ITS OWN ([`PanelSlot::Window`]): the rows of its workbench under the title of the
/// panel, among the other windows; closed with its cross, or when its workbench is left.
struct DeclaredWindowHost {
    id: DialogId,
    panel: DeclaredPanelHost,
}

impl Dialog<Ask> for DeclaredWindowHost {
    fn id(&self) -> DialogId {
        self.id.clone()
    }

    fn modality(&self) -> Modality {
        Modality::Modeless
    }

    fn title(&self, view: &dyn PanelView) -> String {
        Program::of(view).map_or_else(String::new, |program| program.world.words.say(&self.panel.title))
    }

    fn size(&self) -> egui::Vec2 {
        WINDOW_SIZE
    }

    fn show(&mut self, ui: &mut egui::Ui, view: &dyn PanelView) -> DialogOutcome<Ask> {
        match Program::of(view) {
            Some(program) if active(view, &self.panel.bench) == Live::Wanted => {
                DialogOutcome::Open(self.panel.rows(ui, program))
            }
            Some(_) | None => DialogOutcome::Closed(Vec::new()),
        }
    }
}

/// A declared card of a workbench.
struct DeclaredCardHost {
    bench: WorkbenchId,
    key: BenchCardKey,
    shows_for: Wants,
    state: DeclaredState,
}

impl Card<Ask> for DeclaredCardHost {
    fn wanted(&self, view: &dyn PanelView) -> Live {
        let Some(program) = Program::of(view) else { return Live::Absent };
        let picked =
            program.world.session.read().selection().items().iter().any(|picked| self.shows_for.accepts(picked));
        if active(view, &self.bench) == Live::Wanted && picked { Live::Wanted } else { Live::Absent }
    }

    fn fill(&mut self, ui: &mut egui::Ui, view: &dyn PanelView) -> Vec<Ask> {
        let Some(program) = Program::of(view) else { return Vec::new() };
        let world = &program.world;
        let held = crate::program::tool::held_records(&program.hand.tools);
        let found = world.with_bench(&held, |bench| world.registry.card(&self.bench, &self.key, bench));
        let Some(card) = found else { return Vec::new() };
        let events = with_look(program, |look| declared_card(ui, &card, look, &mut self.state));
        let mut asks = asks_of(&self.bench, events);
        let buttons: Vec<_> = world
            .registry
            .commands()
            .rows()
            .filter(|row| {
                row.places.iter().any(|place| matches!(place, CommandPlace::PropertiesButton(key) if *key == self.key))
            })
            .map(|row| row.id.clone())
            .collect();
        if !buttons.is_empty() {
            let _row = ui.horizontal_wrapped(|ui| {
                for command in &buttons {
                    if let Some(ask) = super::bars::command_button(ui, program, command, super::BUTTON) {
                        asks.push(ask);
                    }
                }
            });
        }
        asks
    }
}

/// Wanted while `bench` is the workbench worked in.
fn active(view: &dyn PanelView, bench: &WorkbenchId) -> Live {
    match Program::of(view).and_then(|program| program.world.active_bench()) {
        Some(active) if active == *bench => Live::Wanted,
        Some(_) | None => Live::Absent,
    }
}

/// The look a declared row is drawn with: the words, the colours, the document's values with the completion of their
/// names, the icons.
pub(super) fn with_look<R>(program: &Program, draw: impl FnOnce(&DeclaredLook<'_>) -> R) -> R {
    let world = &program.world;
    let read = world.session.read();
    let doc = read.doc();
    let specs = OpsSettle::new(world.pool.budget());
    let rows = named_values(world);
    let values = DocValues { doc, specs: &specs };
    let look = DeclaredLook {
        words: &world.words,
        palette: &world.looks.palette,
        values: &values,
        completion: Completion::Offered(Drivers { rows: &rows, view: doc }),
        icons: &world.looks,
        pointed: program.hand.pointed,
    };
    draw(&look)
}

/// The requests of what the person did on a declared panel or card.
pub(super) fn asks_of(bench: &WorkbenchId, events: Vec<DeclaredEvent>) -> Vec<Ask> {
    events
        .into_iter()
        .map(|event| match event {
            DeclaredEvent::Row(event) => Ask::Bench(BenchEvent { bench: bench.clone(), event }),
            DeclaredEvent::Command(command) => {
                Ask::Command(CommandAsk { command, origin: qymcad_tool::Origin::Properties })
            }
            DeclaredEvent::Operation(request) => Ask::Operation(*request),
            DeclaredEvent::Hovered(record) => Ask::Listed(record),
            DeclaredEvent::Said(notice) => Ask::Say(notice),
        })
        .collect()
}

/// THE DOCUMENT'S VALUES as a field of a stored value reads them - a declared row, a number of a node's card, a
/// formula of the parameters window: the text a field holds, the judge of a text typed, the quantity of a value, each
/// by the document's own door.
pub(super) struct DocValues<'a> {
    /// The document the values are stored in.
    pub(super) doc: DocView<'a>,
    /// Who declares the spec of each value.
    pub(super) specs: &'a OpsSettle,
}

impl DeclaredValues for DocValues<'_> {
    fn stored(&self, key: &ValueKey) -> String {
        reopened_field(&self.doc, key).map(|entry| entry.text).unwrap_or_default()
    }

    fn judge(&self, key: &ValueKey, text: &str) -> Judged {
        match ValueInput::of_shown_text(text, self.quantity(key)) {
            Ok(input) => Judged::of_check(qymcad_ops::value_checked(self.doc, key, &input, self.specs)),
            Err(error) => Judged::refused(Notice::of(&error)),
        }
    }

    fn quantity(&self, key: &ValueKey) -> Quantity {
        self.specs.spec(self.doc, key).quantity
    }

    fn name(&self, key: &ValueKey) -> Option<Ident> {
        self.doc.names().name_of(key).cloned()
    }

    fn judge_name(&self, key: &ValueKey, text: &str) -> Judged {
        let text = text.trim();
        if text.is_empty() {
            return Judged::Taken;
        }
        match Ident::new(text) {
            Ok(name) if self.name(key).as_ref() == Some(&name) => Judged::Taken,
            Ok(name) => match qymcad_doc::check_name(&self.doc, key, &name) {
                Ok(()) => Judged::Taken,
                Err(refusal) => Judged::of_refusal(&refusal),
            },
            Err(error) => Judged::refused(Notice::of(&error)),
        }
    }
}
