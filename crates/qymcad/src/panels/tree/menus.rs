//! THE MENU OF A ROW OF THE TREE, by the kind of the row, as the released menus laid them: an operation's row edits,
//! renames, switches off or on, sets the rollback bar here or clears it, moves one row up or down and deletes - each
//! entry of the timeline asked through the one door of the menu ([`qymcad_tree::node_menu_request`]); a sketch's row
//! renames, copies, cuts and deletes; a datum's row renames; a component's row renames, copies, cuts, clones a part and
//! deletes (the root is neither renamed nor deleted). The commands a workbench or a plugin places on rows of the kind
//! follow, and in the CAD, by the name of each add-on that is on, its commands for rows of the kind.
//! An entry acting on the row makes the row the selection first, so a delete asks of the row the menu was opened on.

use egui_phosphor::regular as ph;
use qymcad_doc::{AnyId, ComponentKind, ItemRef};
use qymcad_io::FormatId;
use qymcad_ops::{AssemblyOp, ClipHow, ClipRequest, CloneComponent, OpRequest};
use qymcad_phrase::{Key, key};
use qymcad_pick::WantKind;
use qymcad_select::{SelectionChange, SelectionOp};
use qymcad_tool::{AfterMade, BenchAsk, CanvasSpot, CommandPlace, MakeAsk, Origin, ReopenTarget, RowKind, ToolRequest};
use qymcad_tree::{Building, Group, NodeMenu, Shows};

use super::super::menu::Enabled;
use super::seen::SeenRow;
use crate::ask::{Ask, ChooseFor, DeleteAsk, ExportChoice, ExportOf, FileAsk, RenameAsk, ToolAsk};
use crate::program::Program;

/// Where an operation's row stands among the rows of the operations, for the entries of its menu.
#[derive(Clone, Copy)]
pub(super) struct OperationPlace {
    /// Whether an operation stands above it to pass: it can move up.
    pub(super) up: Enabled,
    /// Whether an operation stands below it to pass: it can move down.
    pub(super) down: Enabled,
    /// Where the rollback bar stands: above the last operation, it can be cleared.
    pub(super) bar: Bar,
}

/// Where the rollback bar stands among the operations.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Bar {
    /// Below the last one: everything builds.
    AtEnd,
    /// Above some of them.
    RolledBack,
}

/// What a menu adds to the asks of the tree.
struct Menu<'a> {
    program: &'a Program,
    row: &'a SeenRow,
    asks: &'a mut Vec<Ask>,
}

impl Menu<'_> {
    /// An entry: its icon and words; answers whether it was clicked, the menu closed then.
    fn entry(&self, ui: &mut egui::Ui, icon: &'static str, words: Key) -> bool {
        let clicked = ui.button(qymcad_ui::glyph_words(icon, &self.program.world.words.say_key(words))).clicked();
        if clicked {
            ui.close();
        }
        clicked
    }

    /// An entry with its hint under the pointer, drawn only when `enabled`.
    fn hinted(&self, ui: &mut egui::Ui, entry: Entry, enabled: Enabled) -> bool {
        let words = &self.program.world.words;
        let label = qymcad_ui::glyph_words(entry.icon, &words.say_key(entry.words));
        let button = ui.add_enabled(enabled == Enabled::Yes, egui::Button::new(label));
        let clicked = button.on_hover_text(words.say_key(entry.hint)).clicked();
        if clicked {
            ui.close();
        }
        clicked
    }

    /// The row made the selection alone.
    fn take(&mut self) {
        self.asks.push(Ask::Select(SelectionChange::of(SelectionOp::Replace, vec![self.row.row.picked])));
    }

    /// Rename in place.
    fn rename(&mut self, ui: &mut egui::Ui) {
        if self.entry(ui, ph::TEXT_T, key!("act-rename")) {
            self.take();
            self.asks.push(Ask::Rename(RenameAsk::Start));
        }
    }

    /// Delete, asking first, as every delete does.
    fn delete(&mut self, ui: &mut egui::Ui, words: Key) {
        if self.entry(ui, ph::TRASH, words) {
            self.take();
            self.asks.push(Ask::Delete(DeleteAsk::Ask));
        }
    }

    /// An entry of the timeline's menu asked of the document.
    fn timeline(&mut self, entry: NodeMenu) {
        let AnyId::Node(node) = self.row.row.id else { return };
        let read = self.program.world.session.read();
        let request = qymcad_tree::node_menu_request(&read.doc(), node, entry);
        self.asks.extend(request.map(Ask::Operation));
    }

    /// Copy and cut of what the row stands for: a sketch, or the components selected with it - counted in the words
    /// when there are several, as the released menu said them.
    fn clip(&mut self, ui: &mut egui::Ui, what: &Clipped) {
        let several = match what {
            Clipped::Components(components) if components.len() > 1 => Some(components.len()),
            Clipped::Components(_) | Clipped::Sketch(_) => None,
        };
        for how in [ClipHow::Copy, ClipHow::Move] {
            let label = super::super::menu::clip_label(&self.program.world.words, how, several);
            if ui.button(label).clicked() {
                ui.close();
                let request = match what {
                    Clipped::Sketch(sketch) => ClipRequest::Sketch { sketch: *sketch, how },
                    Clipped::Components(components) => ClipRequest::Components { components: components.clone(), how },
                };
                self.asks.push(Ask::Clip(request));
            }
        }
    }

    /// The export of what the row stands for, in a format chosen: a sketch's drawing to SVG or DXF, a component's
    /// bodies in the submenu of every format the program writes bodies in.
    fn export(&mut self, ui: &mut egui::Ui, of: ExportOf) {
        match of {
            ExportOf::Sketch(_) => {
                for drawing in DRAWING_EXPORTS {
                    let entry = Entry { icon: ph::EXPORT, words: drawing.words, hint: drawing.hint };
                    if self.hinted(ui, entry, Enabled::Yes) {
                        let choice =
                            ExportChoice { of, format: drawing.format, detail: qymcad_session::MeshDetail::AsShown };
                        self.asks.push(Ask::File(FileAsk::Choose(ChooseFor::Export(choice))));
                    }
                }
            }
            ExportOf::Component(_) | ExportOf::Everything => {
                super::super::file_menu::export_menu(ui, self.program, of, self.asks);
            }
        }
    }
}

/// AN EXPORT OF A SKETCH'S DRAWING from the menu of its row: the format, the words of the entry and its hint.
struct DrawingExport {
    format: FormatId,
    words: Key,
    hint: Key,
}

/// The exports of a sketch's drawing, as the released menu of a sketch's row offered them.
const DRAWING_EXPORTS: [DrawingExport; 2] = [
    DrawingExport { format: FormatId::Svg, words: key!("act-export-svg"), hint: key!("tree-export-svg-hint") },
    DrawingExport { format: FormatId::Dxf, words: key!("act-export-dxf"), hint: key!("tree-export-dxf-hint") },
];

/// An entry with a hint.
#[derive(Clone, Copy)]
struct Entry {
    icon: &'static str,
    words: Key,
    hint: Key,
}

/// What a copy or a cut from a row takes.
enum Clipped {
    /// A sketch.
    Sketch(qymcad_doc::Id<qymcad_doc::SketchRec>),
    /// Components.
    Components(Vec<qymcad_doc::Id<qymcad_doc::ComponentRec>>),
}

/// THE MENU OF `row`, by its kind; `place` is where an operation's row stands among the operations.
pub(super) fn row_menu(
    ui: &mut egui::Ui,
    program: &Program,
    row: &SeenRow,
    place: Option<OperationPlace>,
    asks: &mut Vec<Ask>,
) {
    let mut menu = Menu { program, row, asks };
    match (row.row.shows, row.row.group, row.row.picked.item) {
        (Shows::Record, Group::Construction, _) => {
            if let Some(place) = place {
                operation_menu(ui, &mut menu, place);
            }
        }
        (Shows::Record, Group::Sketches, ItemRef::Record(AnyId::Sketch(sketch))) => {
            menu.rename(ui);
            menu.clip(ui, &Clipped::Sketch(sketch));
            menu.delete(ui, key!("act-delete-sketch"));
            ui.separator();
            menu.export(ui, ExportOf::Sketch(sketch));
        }
        // a datum, and a body of a part, are renamed in their rows, as the released menus of their rows offered it
        (Shows::Record, Group::Datums, _) | (Shows::Body { .. }, _, _) => menu.rename(ui),
        (Shows::Record, Group::Components, ItemRef::Record(AnyId::Component(component))) => {
            component_menu(ui, &mut menu, component);
        }
        // a component of another assembly brought into the context is taken out of it again here
        (Shows::Around { part }, _, ItemRef::Record(AnyId::Component(other)))
            if program
                .world
                .session
                .read()
                .doc()
                .components()
                .around(part)
                .iter()
                .any(|around| around.listed == other && around.how == qymcad_doc::AroundHow::BroughtIn) =>
        {
            if menu.entry(ui, ph::MINUS_CIRCLE, key!("tree-context-remove")) {
                let member = qymcad_doc::ContextMember { part, other, membership: qymcad_doc::Membership::Removed };
                menu.asks.push(Ask::Operation(OpRequest::Assembly(AssemblyOp::ContextMember(member))));
            }
        }
        // a component around the part worked in context is that part's choice to show, no record to change here
        (Shows::Record | Shows::Around { .. }, _, _) => {}
    }
    workbench_commands(ui, program, row, menu.asks);
    add_on_commands(ui, program, row, menu.asks);
}

/// THE MENU OF AN OPERATION'S ROW: edit, rename, switch off or on; the rollback bar here or cleared; one row up or
/// down; delete.
fn operation_menu(ui: &mut egui::Ui, menu: &mut Menu<'_>, place: OperationPlace) {
    // the tool the operation was made with, reopened on it: the same request a double click on the row sends
    if menu.entry(ui, ph::PENCIL_SIMPLE, key!("act-edit"))
        && let AnyId::Node(node) = menu.row.row.id
    {
        menu.take();
        // an import is edited by asking its units and scale again, as the released menu's Edit did
        let read = menu.program.world.session.read();
        let rescaled = read.doc().node(node).is_some_and(crate::program::rescale::rescaled);
        if rescaled {
            menu.asks.push(Ask::Rescale(crate::ask::RescaleAsk::Open(node)));
        } else {
            menu.asks.extend(super::reopened(read.doc(), node, Origin::TreeMenu));
        }
    }
    menu.rename(ui);
    let (switch, entry) = if menu.row.look.building == Building::SwitchedOff {
        (NodeMenu::SwitchOn, Entry { icon: ph::CHECK, words: key!("act-unsuppress"), hint: key!("tree-suppress-hint") })
    } else {
        (
            NodeMenu::SwitchOff,
            Entry { icon: ph::PROHIBIT, words: key!("act-suppress"), hint: key!("tree-suppress-hint") },
        )
    };
    if menu.hinted(ui, entry, Enabled::Yes) {
        menu.timeline(switch);
    }
    ui.separator();
    let here = Entry { icon: ph::ARROW_LINE_UP, words: key!("act-rollback-here"), hint: key!("tree-rollback-hint") };
    if menu.hinted(ui, here, Enabled::Yes) {
        menu.timeline(NodeMenu::RollbackHere);
    }
    if place.bar == Bar::RolledBack && menu.entry(ui, ph::ARROW_LINE_DOWN, key!("act-clear-rollback")) {
        menu.timeline(NodeMenu::ClearRollback);
    }
    ui.separator();
    let up = Entry { icon: ph::ARROW_UP, words: key!("act-move-up"), hint: key!("tree-move-up-hint") };
    if menu.hinted(ui, up, place.up) {
        menu.timeline(NodeMenu::MoveUp);
    }
    let down = Entry { icon: ph::ARROW_DOWN, words: key!("act-move-down"), hint: key!("tree-move-down-hint") };
    if menu.hinted(ui, down, place.down) {
        menu.timeline(NodeMenu::MoveDown);
    }
    ui.separator();
    menu.delete(ui, key!("act-delete-feature"));
}

/// THE MENU OF A COMPONENT'S ROW: rename, copy and cut (the components selected with it, when it is one of them),
/// delete. The root is the document itself: neither renamed nor deleted.
fn component_menu(ui: &mut egui::Ui, menu: &mut Menu<'_>, component: qymcad_doc::Id<qymcad_doc::ComponentRec>) {
    let read = menu.program.world.session.read();
    let doc = read.doc();
    let root = component == doc.root();
    // the pattern this component is the source or a copy of is edited from here, as the released menu offered it:
    // its tool reopened, as a double click on the pattern's own row does
    let pattern = doc
        .comp_patterns()
        .iter()
        .find(|pattern| pattern.source == component || pattern.copies.contains(&component))
        .and_then(|pattern| qymcad_doc::node_holding(doc, AnyId::CompPattern(pattern.id)))
        .map(|node| node.id);
    if let Some(node) = pattern
        && menu.entry(ui, ph::DOTS_THREE_OUTLINE, key!("act-edit-array"))
    {
        menu.asks.push(Ask::Tool(ToolAsk::Request {
            request: ToolRequest::Reopen(ReopenTarget::Node(node)),
            origin: Origin::TreeMenu,
        }));
    }
    if pattern.is_some() {
        ui.separator();
    }
    if !root {
        menu.rename(ui);
        ui.separator();
    }
    let selected: Vec<_> = read
        .selection()
        .items()
        .iter()
        .filter_map(|picked| match picked.item {
            ItemRef::Record(AnyId::Component(other)) => Some(other),
            ItemRef::Record(_) | ItemRef::Body(_) | ItemRef::Laid(_) => None,
        })
        .collect();
    let components = if selected.contains(&component) { selected } else { vec![component] };
    menu.clip(ui, &Clipped::Components(components));
    // what the clipboard holds pasted where the row stands, as the released menu offered it
    if read.clipboard().is_some() && menu.entry(ui, ph::CLIPBOARD, key!("act-paste-here")) {
        menu.take();
        menu.asks.push(Ask::Paste);
    }
    // a clone beside its original in the same assembly, selected once made, as the released menu of a part offered it
    let parent = doc.component(component).filter(|record| record.kind == ComponentKind::Part).and_then(|r| r.parent);
    let clone = Entry { icon: ph::CUBE_TRANSPARENT, words: key!("act-clone-part"), hint: key!("act-clone-part-hint") };
    if let Some(into) = parent
        && menu.hinted(ui, clone, Enabled::Yes)
    {
        let request = OpRequest::Assembly(AssemblyOp::Clone(CloneComponent { source: component, into }));
        menu.asks.push(Ask::BenchAsks(vec![BenchAsk::Make(MakeAsk { request, then: AfterMade::Selected })]));
    }
    ui.separator();
    menu.export(ui, ExportOf::Component(component));
    // the component saved into the person's library, as the released menu offered it; the root is the document itself
    let save = Entry { icon: ph::PACKAGE, words: key!("act-save-as-part"), hint: key!("tree-save-as-part-hint") };
    if !root && menu.hinted(ui, save, Enabled::Yes) {
        menu.asks.push(Ask::SavePart(component));
    }
    if !root {
        ui.separator();
        menu.delete(ui, key!("act-delete-part"));
    }
}

/// The commands of the workbench worked in placed on rows of this kind (a plugin's own entries); on the row of a body,
/// the commands the menu of the view offers over that body too, as the released menu of a piece's row offered "Make
/// a part" beside the one over the piece in the view.
fn workbench_commands(ui: &mut egui::Ui, program: &Program, row: &SeenRow, asks: &mut Vec<Ask>) {
    let Some(bench) = program.world.active_bench() else { return };
    // a row is offered the commands of its own kind and of the record it picks: a sketch's row stands for the node of
    // the timeline and picks the sketch, and a command of a sketch's row is declared for the sketch
    let kinds = [Some(RowKind::of(row.row.id)), picked_kind(&row.row.picked)];
    let body = matches!(row.row.shows, Shows::Body { .. });
    let piece = super::super::menu::piece_at(program, Some(&row.row.picked));
    let spot = CanvasSpot { kind: WantKind::Body, picked: Some(&row.row.picked), piece };
    let offered = |place: &CommandPlace| {
        matches!(place, CommandPlace::TreeMenu(offered) if kinds.iter().flatten().any(|kind| offered.contains(kind)))
            || (body && place.over_canvas(&spot))
    };
    let commands: Vec<_> = program
        .world
        .registry
        .commands()
        .rows()
        .filter(|command| command.id.bench == bench)
        .filter(|command| command.places.iter().any(offered))
        .map(|command| command.id.clone())
        .collect();
    if !commands.is_empty() {
        ui.separator();
    }
    // the row is made the selection before its command runs, as every entry acting on the row does: a command that
    // takes what is selected takes the row the menu was opened on, not what stood selected before
    for command in &commands {
        let mut chosen = Vec::new();
        super::super::menu::command_item(ui, program, command, &mut chosen);
        if !chosen.is_empty() {
            asks.push(Ask::Select(SelectionChange::of(SelectionOp::Replace, vec![row.row.picked])));
            asks.extend(chosen);
        }
    }
}

/// The commands an add-on that is on offers for rows of this kind of the tree of the CAD
/// ([`CommandPlace::CadTreeMenu`]), under its name: one chosen enters the add-on, makes the row the selection there and
/// runs, so its tool takes the row at once. The row is selected after the add-on is entered: entering puts the tool in
/// hand down.
fn add_on_commands(ui: &mut egui::Ui, program: &Program, row: &SeenRow, asks: &mut Vec<Ask>) {
    let world = &program.world;
    let Some(kind) = picked_kind(&row.row.picked).filter(|_| world.add_on.is_none()) else { return };
    let offered = |place: &CommandPlace| matches!(place, CommandPlace::CadTreeMenu(kinds) if kinds.contains(&kind));
    for add_on in world.registry.add_ons().iter().filter(|add_on| world.add_on_lit(&add_on.id)) {
        let rows = world.registry.commands().rows().filter(|command| command.id.bench == add_on.id);
        let commands: Vec<_> =
            rows.filter(|command| command.places.iter().any(offered)).map(|command| command.id.clone()).collect();
        if commands.is_empty() {
            continue;
        }
        let name = world.words.say(&qymcad_phrase::Phrase::of_key(add_on.head.name.clone()));
        let _submenu = ui.menu_button(name, |ui| {
            qymcad_ui::menu_rows(ui);
            for command in &commands {
                let mut chosen = Vec::new();
                super::super::menu::command_item(ui, program, command, &mut chosen);
                if !chosen.is_empty() {
                    asks.push(Ask::AddOn(Some(add_on.id.clone())));
                    asks.push(Ask::Select(SelectionChange::of(SelectionOp::Replace, vec![row.row.picked])));
                    asks.extend(chosen);
                }
            }
        });
    }
}

/// The kind of the record a row picks, when it picks a record.
fn picked_kind(picked: &qymcad_select::Picked) -> Option<RowKind> {
    match picked.item {
        ItemRef::Record(id) => Some(RowKind::of(id)),
        ItemRef::Body(_) | ItemRef::Laid(_) => None,
    }
}
