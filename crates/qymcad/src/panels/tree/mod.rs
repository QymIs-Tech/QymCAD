//! THE TREE OF THE DOCUMENT, drawn from the one module that says what it holds (`qymcad_tree`, read by [`seen`]):
//! in a part its bodies, sketches, datums and operations, in an assembly its components, each group under its
//! heading, as the released tree laid them out. A click selects a row as the selection's rule for a tree says (a range
//! by the rows' own order); a double click steps into a component, opens a sketch, or reopens the tool a node was
//! made with; the menu of a row holds what the released menu of its kind held ([`menus`]); a tick shows or hides a
//! component or a body, the tick of the Components heading all of them in one step.
//!
//! Over the rows stands the search ([`search`]): the rows whose words hold what is typed, with the rows above them,
//! by the one search rule of the words. A row named by F2 or its menu is renamed in place ([`rename`]); a row held and
//! carried is dropped before, after or into another ([`drag`]).

mod context;
mod drag;
mod menus;
mod rename;
mod search;
pub(crate) mod seen;

use qymcad_ui::glyph_words;
use std::collections::BTreeSet;

use egui_phosphor::regular as ph;
use qymcad_doc::{AnyId, ComponentKind, ComponentRec, DocView, FeatureKind, Id, ItemRef, Node, Visibility};
use qymcad_ops::{LandOp, OpRequest, VisibilityTarget};
use qymcad_phrase::{Arg, Phrase, Tone, key};
use qymcad_scene::{HandShown, SketchTicks};
use qymcad_scheme::{Palette, Role};
use qymcad_select::{Picked, PlaceKind, Selection, SelectionChange, SelectionOp, selection_op};
use qymcad_session::{ContextChange, FileRequest, ImportFrom, ImportRequest, SketchScopeChange};
use qymcad_shell::{Live, Panel, PanelView};
use qymcad_tool::{GrabBy, Origin, ReopenTarget, RowKind, ToolRequest};
use qymcad_tree::{Building, Group, Mark, NodeMenu, RowsInOrder, Shows, Tail};

pub(crate) use self::rename::{Typed, laid_renaming, renamed_of, typed_rename};
pub(crate) use self::seen::record_name;
use self::seen::{Seen, SeenRow};
use crate::ask::{Ask, FileAsk, ToolAsk};
use crate::program::{Program, World};

/// The indent of one level of the tree, points.
const INDENT: f32 = 14.0;

/// The height of the band the rollback bar is drawn and grabbed in, points: about the gap between two rows.
const BAR_BAND: f32 = 14.0;

/// THE ORDER OF THE ROWS of the tree of `world` now, top to bottom, as a range of the selection reads them.
pub(crate) fn order(world: &World) -> RowsInOrder {
    let rows: Vec<qymcad_tree::TreeRow> = seen::seen_now(world).rows.iter().map(|row| row.row).collect();
    RowsInOrder::of(&rows)
}

/// A heading of the tree: a group of rows, or the Origin standing over them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Heading {
    /// The base planes and the axes of the component, folded at first.
    Origin,
    /// A group of rows.
    Rows(Group),
}

/// The words of a heading, with its count where it has one.
fn heading_words(words: &qymcad_words::Words, heading: Heading, rows: &[&SeenRow]) -> String {
    let (icon, phrase) = match heading {
        Heading::Origin => (ph::SELECTION_ALL, Phrase::new(key!("tree-origin-node"))),
        Heading::Rows(Group::Bodies) => {
            (ph::CUBE, Phrase::new(key!("tree-part-bodies")).with("n", Arg::count(rows.len())))
        }
        Heading::Rows(Group::Sketches) => (ph::POLYGON, Phrase::new(key!("tree-sketches"))),
        Heading::Rows(Group::Datums) => (ph::SELECTION_PLUS, Phrase::new(key!("tree-datums"))),
        Heading::Rows(Group::Construction) => (ph::CUBE, Phrase::new(key!("tree-bodies"))),
        Heading::Rows(Group::Components) => (ph::STACK, Phrase::new(key!("tree-components"))),
        Heading::Rows(Group::Context) => (ph::EYE, Phrase::new(key!("tree-in-context"))),
    };
    glyph_words(icon, &words.say(&phrase))
}

/// THE HEADINGS A CONTEXT SHOWS, in order: the Origin, then every group that holds a row, as the released tree drew a
/// group only when it had something under it (the bodies only in a part).
fn headings(seen: &Seen) -> Vec<Heading> {
    let groups =
        [Group::Bodies, Group::Sketches, Group::Datums, Group::Construction, Group::Components, Group::Context];
    // the context of a part worked in context stands with its field even with nothing under it
    let in_context = seen.context == ComponentKind::Part && seen.around == qymcad_scene::Neighbours::Ghosted;
    let held = groups.into_iter().filter(|group| {
        (*group != Group::Bodies || seen.context == ComponentKind::Part)
            && (seen.rows.iter().any(|row| row.row.group == *group) || (*group == Group::Context && in_context))
    });
    std::iter::once(Heading::Origin).chain(held.map(Heading::Rows)).collect()
}

/// THE TREE PANEL: what is typed in its search, the field of a row being renamed, the row being carried, the headings
/// folded away from how they stand at first, where the rollback bar is carried to.
#[derive(Default)]
pub(crate) struct TreePanel {
    search: search::Search,
    /// The field that brings a component of another assembly into the context of the part worked in.
    context: context::ContextField,
    rename: rename::RenameField,
    drag: drag::Carry,
    /// The headings whose fold the person flipped; the Origin stands folded at first, every other heading open.
    flipped: BTreeSet<Heading>,
    /// The height of the pointer while the rollback bar is carried.
    bar_at: Option<f32>,
    /// The record whose row was last scrolled into view as the selection: it is not scrolled again, so the person
    /// scrolls the tree away from it freely.
    shown: Option<AnyId>,
}

/// THE WORDS OF A ROW AS DRAWN and what the pointer over it says.
struct RowText {
    /// The glyph and the words in the look of the row.
    rich: egui::RichText,
    /// The words under the pointer.
    hover: String,
}

/// What the rows are drawn with, and what they asked this frame.
struct Drawing<'a> {
    program: &'a Program,
    doc: DocView<'a>,
    selection: &'a Selection,
    /// The records the tool in hand holds in its slots: their rows stand lit as the selection's do.
    held: Vec<AnyId>,
    caption: &'a str,
    /// The ticks of the sketches, gathered once for the drawing.
    sketches: SketchTicks<'a>,
    asks: Vec<Ask>,
}

/// Where the rows of the operations and the rollback bar stood this frame: what the bar is let go among.
enum BarPlace {
    /// The row of an operation.
    Row {
        /// Its node.
        node: Id<Node>,
        /// Where it stands.
        rect: egui::Rect,
    },
    /// The bar, let go this frame at this height.
    LetGo(f32),
    /// The bar, standing or carried.
    Bar,
}

impl Panel<Ask> for TreePanel {
    fn fill(&mut self, ui: &mut egui::Ui, view: &dyn PanelView) -> Vec<Ask> {
        let Some(program) = Program::of(view) else { return Vec::new() };
        let world = &program.world;
        let read = world.session.read();
        let doc = read.doc();
        ui.strong(world.words.say_key(key!("tree-title")));
        self.search.field(ui, world, read.context().active());
        ui.separator();
        self.rename.follow(program);
        let seen = seen::seen_now(world);
        if read.selection().items().is_empty() {
            // nothing selected: the next selection shows its row again, even the same one
            self.shown = None;
        }
        let kept = self.search.kept(&seen.rows, &world.words);
        let searching = kept.contains(&search::Kept::Hidden);
        let caption = world.words.say_key(key!("act-rename"));
        let sketches = SketchTicks::with(seen.made_of.clone(), read.hand_shown(), crate::scene::used_sketches(world));
        let mut drawing = Drawing {
            program,
            doc,
            selection: read.selection(),
            held: crate::program::tool::held_records(&program.hand.tools).records,
            caption: &caption,
            sketches,
            asks: Vec::new(),
        };
        let mut laid = Vec::new();
        let _scrolled = egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            for heading in headings(&seen) {
                let rows: Vec<&SeenRow> = seen
                    .rows
                    .iter()
                    .zip(&kept)
                    .filter(|(row, keep)| Heading::Rows(row.row.group) == heading && **keep == search::Kept::Shown)
                    .map(|(row, _)| row)
                    .collect();
                if !self.heading(ui, &mut drawing, heading, &rows) {
                    continue;
                }
                if heading == Heading::Origin {
                    origin_rows(ui, &mut drawing);
                    continue;
                }
                // the field that brings a component in stands right under the heading, above what it brought
                if heading == Heading::Rows(Group::Context)
                    && let Some(part) = read.context().active()
                {
                    drawing.asks.extend(self.context.show(ui, doc, &world.words, part));
                }
                let operations = heading == Heading::Rows(Group::Construction);
                // The rollback bar is not drawn while searching: among half the rows it would separate nothing.
                let bar = operations && !searching;
                let mut places = Vec::new();
                for (place, row) in rows.iter().enumerate() {
                    if bar && place == seen.above_bar {
                        places.push(self.rollback_bar(ui, &world.looks.palette));
                    }
                    let menu = operations.then(|| menus::OperationPlace {
                        up: crate::panels::menu::Enabled::from(place > 0),
                        down: crate::panels::menu::Enabled::from(place + 1 < rows.len()),
                        bar: if seen.above_bar < rows.len() { menus::Bar::RolledBack } else { menus::Bar::AtEnd },
                    });
                    let Some(rect) = self.row(ui, &mut drawing, row, menu) else { continue };
                    if let (true, AnyId::Node(node)) = (operations, row.row.id) {
                        places.push(BarPlace::Row { node, rect });
                    }
                    if row.row.shows == Shows::Record {
                        // a row stands under what a drag of it carries: a sketch's row under the sketch
                        let key = carried_by_drag(&row.row).unwrap_or(row.row.id);
                        laid.push(qymcad_ui::LaidRow { key, rect });
                    }
                }
                if bar && seen.above_bar >= rows.len() {
                    places.push(self.rollback_bar(ui, &world.looks.palette));
                }
                bar_dropped(doc, &places, &mut drawing.asks);
            }
            ui.separator();
            self.drag.follow(ui, &laid, read.selection(), &mut drawing.asks);
            sources(ui, &mut drawing, qymcad_ops::component_worked_in(doc, read.context()));
        });
        let mut asks = drawing.asks;
        if let Some(request) = self.drag.dropped(doc, &world.words) {
            asks.push(request);
        }
        asks
    }

    /// Wanted while the CAD is worked in and no sketch is open: a sketch open gives its place to the sketch's tools, an
    /// add-on chosen on the path bar to its own panels.
    fn live(&self, view: &dyn PanelView) -> Live {
        match Program::of(view) {
            Some(program) if program.world.in_cad() && program.world.sketch().is_none() => Live::Wanted,
            Some(_) | None => Live::Absent,
        }
    }
}

impl TreePanel {
    /// THE HEADING of a group: its fold, the tick of the components and their count; answers whether it stands open.
    fn heading(&mut self, ui: &mut egui::Ui, drawing: &mut Drawing<'_>, heading: Heading, rows: &[&SeenRow]) -> bool {
        let open = (heading != Heading::Origin) != self.flipped.contains(&heading);
        let program = drawing.program;
        let doc = drawing.doc;
        let words = &program.world.words;
        let components = heading == Heading::Rows(Group::Components);
        let ticked: Vec<&SeenRow> = rows.iter().copied().filter(|row| tick_target(row).is_some()).collect();
        let head = ui.horizontal(|ui| {
            let arrow = if open { ph::CARET_DOWN } else { ph::CARET_RIGHT };
            let flip = ui.add(egui::Button::new(arrow).frame(false).small()).clicked();
            if components {
                components_tick(ui, drawing, &ticked);
            }
            let label = egui::Label::new(heading_words(words, heading, rows)).sense(egui::Sense::click());
            let flip = flip || ui.add(label).clicked();
            if components {
                let shown = ticked.iter().filter(|row| eye(doc, row) == Visibility::Shown).count();
                let count = Phrase::new(key!("tree-components-count"))
                    .with("shown", Arg::count(shown))
                    .with("n", Arg::count(ticked.len()));
                let _count = ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.weak(words.say(&count));
                });
            }
            flip
        });
        if head.inner && !self.flipped.remove(&heading) {
            let _new = self.flipped.insert(heading);
        }
        open
    }

    /// ONE ROW: its tick, its words in the look of its node, its click, double click and menu; the field of a rename
    /// in its place. Answers where the row stands.
    fn row(
        &mut self,
        ui: &mut egui::Ui,
        drawing: &mut Drawing<'_>,
        row: &SeenRow,
        menu: Option<menus::OperationPlace>,
    ) -> Option<egui::Rect> {
        let program = drawing.program;
        let doc = drawing.doc;
        let caption = drawing.caption;
        let selection = drawing.selection;
        let ticks = Ticks { doc, sketches: &drawing.sketches, words: &program.world.words };
        let asks = &mut drawing.asks;
        let inner = ui.horizontal(|ui| {
            ui.add_space(INDENT * f32::from(row.row.depth));
            tick(ui, &ticks, row, asks);
            let picked_record = match row.row.picked.item {
                ItemRef::Record(record) => Some(record),
                ItemRef::Body(_) | ItemRef::Laid(_) => None,
            };
            let renamed = match row.row.shows {
                Shows::Record => {
                    self.rename.stands_on(row.row.id) || picked_record.is_some_and(|id| self.rename.stands_on(id))
                }
                Shows::Body { body } => self.rename.stands_on_body(body),
                // a component around the part worked in context is not renamed from the part's tree
                Shows::Around { .. } => false,
            };
            if renamed {
                let words = &program.world.words;
                self.rename.draw(ui, &rename::Drawn { doc, caption, names: &|name| words.name(name) }, asks);
                return None;
            }
            let held = matches!(row.row.picked.item, ItemRef::Record(id) if drawing.held.contains(&id));
            let picked = selection.contains(&row.row.picked) || held;
            let text = row_text(program, ui, row);
            let response = ui.add(egui::Button::selectable(picked, text.rich).sense(egui::Sense::click_and_drag()));
            clone_mark(ui, program, row);
            Some(response.on_hover_text(text.hover))
        });
        let response = inner.inner?;
        if selection.items() == [row.row.picked] {
            self.show_in_view(ui, &response, row.row.id);
        }
        if row.row.shows == Shows::Record
            && let Some(carried) = carried_by_drag(&row.row)
        {
            self.drag.started(&response, carried, &program.world.words.name(&row.look.words));
        }
        if response.double_clicked() {
            if row.row.shows == Shows::Record {
                // the gizmo its first click took goes down: the double click opens the row, as the view's does
                let grabbed = program.hand.tools.held().is_some_and(|tool| tool.state.origin.taken_by_click());
                if grabbed {
                    asks.push(Ask::Tool(ToolAsk::Request {
                        request: ToolRequest::PutDown,
                        origin: Origin::Grab(GrabBy::Click),
                    }));
                }
                asks.extend(opened(doc, row.row.id));
            }
        } else if response.clicked() {
            let modifiers = ui.input(|input| input.modifiers);
            let op = selection_op(PlaceKind::Tree, qymcad_ui::selection_modifiers(modifiers));
            if let Some(ask) = row_clicked(program, &row.row.picked) {
                asks.push(ask);
            } else {
                let select = Ask::Select(SelectionChange::of(op, vec![row.row.picked]));
                if op == SelectionOp::Replace {
                    asks.extend(grabbed_by_row(program, &row.row, select));
                } else {
                    asks.push(select);
                }
            }
        }
        let _menu = response.context_menu(|ui| menus::row_menu(ui, program, row, menu, asks));
        Some(response.rect)
    }

    /// THE ROW OF THE SELECTION SHOWS ITSELF: selected from elsewhere - the view, the window of faults, a path in the
    /// window of parameters - it is scrolled into view, as the released tree did. It asks until it stands in the
    /// visible part of the tree, then stays where the person scrolls it: in the frame a heading opens its rows are
    /// still folded under it, and one request scrolled 69 points of the 1200 needed.
    fn show_in_view(&mut self, ui: &egui::Ui, row: &egui::Response, id: AnyId) {
        if self.shown == Some(id) {
            return;
        }
        if ui.clip_rect().contains_rect(row.rect) {
            self.shown = Some(id);
        } else {
            row.scroll_to_me(None);
        }
    }

    /// THE ROLLBACK BAR among the rows of the operations: a line with a grip drawn by the painter; carried, the line
    /// follows the pointer.
    fn rollback_bar(&mut self, ui: &mut egui::Ui, palette: &Palette) -> BarPlace {
        let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), BAR_BAND), egui::Sense::drag());
        let response = response.on_hover_cursor(egui::CursorIcon::ResizeVertical);
        let hot = response.hovered() || response.dragged();
        let colour = qymcad_ui::colour(palette.colour(if hot { Role::Selected } else { Role::Rollback }));
        if response.dragged() {
            self.bar_at = response.interact_pointer_pos().map(|at| at.y);
        }
        let y = self.bar_at.unwrap_or_else(|| rect.center().y);
        let painter = ui.painter();
        painter.hline((rect.left() + 16.0)..=(rect.right() - 4.0), y, egui::Stroke::new(2.0, colour));
        let grip = rect.left() + 8.0;
        for side in [-1.0_f32, 1.0] {
            let points = vec![
                egui::pos2(grip, y + 6.0 * side),
                egui::pos2(grip - 4.0, y + 1.5 * side),
                egui::pos2(grip + 4.0, y + 1.5 * side),
            ];
            let _grip = painter.add(egui::Shape::convex_polygon(points, colour, egui::Stroke::NONE));
        }
        if response.drag_stopped() {
            return BarPlace::LetGo(self.bar_at.take().unwrap_or(y));
        }
        BarPlace::Bar
    }
}

/// THE BAR LET GO: the bar right above the row of the operation it stands over, or back below the last one - asked
/// through the menu's own door ([`qymcad_tree::node_menu_request`]), as the released bar asked.
fn bar_dropped(doc: DocView<'_>, places: &[BarPlace], asks: &mut Vec<Ask>) {
    let Some(at) = places.iter().find_map(|place| if let BarPlace::LetGo(y) = place { Some(*y) } else { None }) else {
        return;
    };
    let mut rows = places.iter().filter_map(|place| match place {
        BarPlace::Row { node, rect } => Some((*node, rect.center().y)),
        BarPlace::LetGo(_) | BarPlace::Bar => None,
    });
    let below = rows.clone().find(|(_, y)| *y > at).map(|(node, _)| node);
    let request = match (below, rows.next_back()) {
        (Some(node), _) => qymcad_tree::node_menu_request(&doc, node, NodeMenu::BarAbove),
        (None, Some((last, _))) => qymcad_tree::node_menu_request(&doc, last, NodeMenu::ClearRollback),
        (None, None) => None,
    };
    asks.extend(request.map(Ask::Operation));
}

/// THE WORDS OF A ROW AS DRAWN, and what the pointer over it says: the glyph and the words with what follows them; an
/// operation that does not build grey and slanted (a stop sign when the person switched it off); red when the rebuild
/// refused it and yellow when it built only part of what was asked, the mark of the tone before the words and the
/// rebuild's words under the pointer.
fn row_text(program: &Program, ui: &egui::Ui, row: &SeenRow) -> RowText {
    let words = &program.world.words;
    let palette = &program.world.looks.palette;
    let look = &row.look;
    let mut text = format!("{} {}", seen::icon_of(look.glyph), row_said(words, look));
    if look.building == Building::SwitchedOff {
        text = format!("{text}  {}", ph::PROHIBIT);
    }
    let tone = look.mark.as_ref().map(|mark| match mark {
        Mark::Failed(_) => Tone::Error,
        Mark::Warned(_) => Tone::Warning,
    });
    if let Some(icon) = tone.and_then(|tone| qymcad_ui::look_of(tone, palette).icon) {
        text = glyph_words(icon, &text);
    }
    let mut rich = egui::RichText::new(text);
    if look.building != Building::Built {
        rich = qymcad_ui::left_out(rich);
    } else if let Some(tone) = tone {
        rich = rich.color(qymcad_ui::tone_colour_in(tone, palette, ui));
    }
    let hover = match &look.mark {
        Some(Mark::Failed(reason)) => {
            words.say(&Phrase::new(key!("tree-feature-failed")).with("error", Arg::Phrase(Box::new(reason.clone()))))
        }
        Some(Mark::Warned(said)) => words.say(said),
        None => words.say_key(hint_of(row)),
    };
    RowText { rich, hover }
}

/// THE WORDS A ROW WRITES AFTER ITS GLYPH: the name and what follows it (the way a loft meets the body, the number of
/// a pattern), as the row is drawn and as a person reads it.
pub(crate) fn row_said(words: &qymcad_words::Words, look: &qymcad_tree::RowLook) -> String {
    let tail = match &look.tail {
        Some(Tail::Words(phrase)) => words.say(phrase),
        Some(Tail::Signed(number)) => words.say(&Phrase::new(key!("number-tail")).with("n", number.clone())),
        None => String::new(),
    };
    format!("{}{tail}", words.name(&look.words))
}

/// THE MARK OF A CLONE after the row of a component made as a clone of another part, as the tree says it
/// ([`qymcad_tree::CloneMark`]).
fn clone_mark(ui: &mut egui::Ui, program: &Program, row: &SeenRow) {
    let Some(mark) = &row.look.clone_of else { return };
    let words = &program.world.words;
    let _mark = ui.weak(words.say(&mark.words)).on_hover_text(words.say(&mark.hint));
}

/// THE KEPT FILES OF THE IMPORTS the level `worked` shows, under the tree ([`qymcad_tree::source_rows`]): each brought
/// in again by its button or by the menu of its row, the session reading it from the document as a file chosen on the
/// disk; each let go by its bin or the menu's Delete.
fn sources(ui: &mut egui::Ui, drawing: &mut Drawing<'_>, worked: Id<ComponentRec>) {
    let Some(kept) = qymcad_tree::source_rows(drawing.doc, worked) else { return };
    let words = &drawing.program.world.words;
    let again = words.say_key(key!("tree-source-again"));
    let delete = words.say_key(key!("tree-source-delete"));
    let heading = glyph_words(ph::FILE, &words.say(&kept.heading));
    let _sources = egui::CollapsingHeader::new(heading).id_salt("sources").show(ui, |ui| {
        for source in &kept.rows {
            let mut asked = false;
            let mut dropped = false;
            let _row = ui.scope(|ui| {
                // the row ends at the visible edge of the panel: the tree scrolls, so its room runs on past it; the
                // buttons take their room first and the name what they leave, cut short and said whole on hovering
                let edge = ui.clip_rect().right().min(ui.max_rect().right());
                ui.set_max_width((edge - ui.cursor().min.x).max(0.0));
                let line = qymcad_shell::status_line(ui, words.say(&source.words).into(), |ui| {
                    dropped |= ui.small_button(ph::TRASH).on_hover_text(delete.as_str()).clicked();
                    asked |= ui.small_button(ph::ARROW_CLOCKWISE).on_hover_text(again.as_str()).clicked();
                });
                let _menu = line.message.context_menu(|ui| {
                    if ui.button(format!("{} {again}", ph::ARROW_CLOCKWISE)).clicked() {
                        asked = true;
                        ui.close();
                    }
                    if ui.button(format!("{} {delete}", ph::TRASH)).clicked() {
                        dropped = true;
                        ui.close();
                    }
                });
            });
            if asked {
                let names = qymcad_session::ShownNames::of(&drawing.doc, &|name| words.name(name));
                let request = FileRequest::Import(ImportRequest { from: ImportFrom::Embedded(source.source), names });
                drawing.asks.push(Ask::File(FileAsk::Request(request)));
            }
            // the kept file let go as one step of undo, as the released row's Delete dropped it
            if dropped {
                drawing.asks.push(Ask::Operation(OpRequest::Land(LandOp::RemoveSource(source.source))));
            }
        }
    });
}

/// THE ROWS UNDER THE ORIGIN of the component worked in ([`qymcad_tree::origin_rows`]): each drawn, and the request a
/// row carries sent on a click.
fn origin_rows(ui: &mut egui::Ui, drawing: &mut Drawing<'_>) {
    let words = &drawing.program.world.words;
    let context = qymcad_ops::component_worked_in(drawing.doc, drawing.program.world.session.read().context());
    for row in qymcad_tree::origin_rows(context) {
        let clicked = ui
            .horizontal(|ui| {
                ui.add_space(INDENT);
                let label = glyph_words(ph::DOT, &words.say(&row.words));
                if row.asks.is_none() {
                    ui.weak(label);
                    return false;
                }
                let mut drawn = ui.add(egui::Button::selectable(false, label));
                if let Some(hint) = &row.hint {
                    drawn = drawn.on_hover_text(words.say(hint));
                }
                drawn.clicked()
            })
            .inner;
        // with a tool in hand that takes a plane the base plane is its pick, as a click on the plane in the view is;
        // else the row makes a sketch on it
        let fed = row.base.filter(|_| takes_row(drawing.program, RowKind::Plane)).map(|base| {
            tool_pick(qymcad_pick::Hit::Plane {
                plane: qymcad_pick::PlaneRef::Base(base),
                at: qymcad_math::Point3::ORIGIN,
            })
        });
        if clicked && let Some(ask) = fed.or_else(|| row.asks.map(Ask::Operation)) {
            drawing.asks.push(ask);
        }
    }
}

/// The hint of a row's kind under the pointer, as the released tree said it.
fn hint_of(row: &SeenRow) -> qymcad_phrase::Key {
    match (row.row.shows, row.row.group) {
        (Shows::Body { .. }, _) | (Shows::Record, Group::Bodies) => key!("tree-body-hint"),
        (Shows::Record, Group::Sketches) => key!("tree-sketch-hint"),
        (Shows::Record, Group::Datums) => key!("tree-datum-hint"),
        (Shows::Record, Group::Construction) => key!("tree-feature-hint"),
        (Shows::Record, Group::Components) => key!("tree-component-hint"),
        (Shows::Around { .. }, _) | (Shows::Record, Group::Context) => key!("tree-in-context-hint"),
    }
}

/// Whether the component or the body of a row is shown; every other row is.
fn eye(doc: DocView<'_>, row: &SeenRow) -> Visibility {
    match (row.row.shows, row.row.id) {
        (Shows::Body { body }, _) => doc.body_marks().visibility(body),
        (Shows::Record, AnyId::Component(component)) => {
            doc.component(component).map_or(Visibility::Shown, |record| record.visibility)
        }
        // a component around the part worked in context: as the part shows it around itself
        (Shows::Around { part }, AnyId::Component(other)) => {
            doc.component(part).map_or(Visibility::Shown, |record| record.context_hidden.visibility_of(other))
        }
        (Shows::Record | Shows::Around { .. }, _) => Visibility::Shown,
    }
}

/// What the tick of a row shows or hides in the document: a body alone, a component alone; a sketch's row has a tick
/// of the view of its own ([`tick`]), every other row none.
fn tick_target(row: &SeenRow) -> Option<VisibilityTarget> {
    match (row.row.shows, row.row.id) {
        (Shows::Body { body }, _) => Some(VisibilityTarget::Body(body)),
        (Shows::Record, AnyId::Component(component)) => Some(VisibilityTarget::One(component)),
        (Shows::Around { part }, AnyId::Component(other)) => Some(VisibilityTarget::InContext { part, other }),
        (Shows::Record | Shows::Around { .. }, _) => None,
    }
}

/// What the ticks of the rows read: the document, the ticks of the sketches and the words of the hover.
struct Ticks<'a> {
    doc: DocView<'a>,
    sketches: &'a SketchTicks<'a>,
    words: &'a qymcad_words::Words,
}

/// THE TICK of a component's or a body's row: it shows or hides that alone, one step
/// ([`qymcad_ops::visibility_request`]); the tick of a sketch's row shows or hides the sketch in 3D, view state of the
/// document and no step, as the released row ticked it (`tree-sketch-visible-hint`); the tick of a datum's row alike
/// (`tree-datum-visible-hint`).
fn tick(ui: &mut egui::Ui, ticks: &Ticks<'_>, row: &SeenRow, asks: &mut Vec<Ask>) {
    let doc = ticks.doc;
    if let (Shows::Record, ItemRef::Record(AnyId::Sketch(sketch))) = (row.row.shows, row.row.picked.item) {
        let mut shown = ticks.sketches.ticked(sketch) == Visibility::Shown;
        let hint = ticks.words.say_key(key!("tree-sketch-visible-hint"));
        if ui.checkbox(&mut shown, "").on_hover_text(hint).changed() {
            let visibility = if shown { Visibility::Shown } else { Visibility::Hidden };
            asks.push(Ask::HandShow(HandShown { item: ItemRef::Record(AnyId::Sketch(sketch)), visibility }));
        }
        return;
    }
    if let (Shows::Record, ItemRef::Record(datum @ (AnyId::Plane(_) | AnyId::Point(_) | AnyId::Axis(_)))) =
        (row.row.shows, row.row.picked.item)
    {
        let mut shown = ticks.sketches.datum_ticked(datum) == Visibility::Shown;
        let hint = ticks.words.say_key(key!("tree-datum-visible-hint"));
        if ui.checkbox(&mut shown, "").on_hover_text(hint).changed() {
            let visibility = if shown { Visibility::Shown } else { Visibility::Hidden };
            asks.push(Ask::HandShow(HandShown { item: ItemRef::Record(datum), visibility }));
        }
        return;
    }
    let Some(target) = tick_target(row) else { return };
    let mut shown = eye(doc, row) == Visibility::Shown;
    if ui.checkbox(&mut shown, "").changed() {
        let visibility = if shown { Visibility::Shown } else { Visibility::Hidden };
        asks.extend(qymcad_ops::visibility_request(doc, &[target], visibility).map(Ask::Operation));
    }
}

/// THE TICK OF THE COMPONENTS HEADING: every component listed shown or hidden in one step, half-ticked when only some
/// are shown, as the released heading did.
fn components_tick(ui: &mut egui::Ui, drawing: &mut Drawing<'_>, rows: &[&SeenRow]) {
    let shown = rows.iter().filter(|row| eye(drawing.doc, row) == Visibility::Shown).count();
    let mut all = !rows.is_empty() && shown == rows.len();
    let mixed = shown != 0 && shown != rows.len();
    let hint = drawing.program.world.words.say_key(key!("tree-components-all-hint"));
    if ui.add(egui::Checkbox::without_text(&mut all).indeterminate(mixed)).on_hover_text(hint).changed() {
        let visibility = if all { Visibility::Shown } else { Visibility::Hidden };
        let targets: Vec<VisibilityTarget> = rows.iter().filter_map(|row| tick_target(row)).collect();
        drawing.asks.extend(qymcad_ops::visibility_request(drawing.doc, &targets, visibility).map(Ask::Operation));
    }
}

/// A ROW CLICKED WITH A TOOL IN HAND THAT TAKES ROWS OF ITS KIND is the tool's pick: a datum plane clicked in the tree
/// with the sketch in hand is the plane it stands on, as the released tree gave the plane to the tool waiting for one
/// (a reference is a pick, the row as the view). Any other row clicked is selected.
fn row_clicked(program: &Program, picked: &Picked) -> Option<Ask> {
    let ItemRef::Record(id) = picked.item else { return None };
    takes_row(program, RowKind::of(id)).then(|| tool_pick(qymcad_pick::Hit::Row { row: id }))
}

/// Whether the tool in hand takes a row of `kind` in a slot it shows now; false with nothing in hand.
fn takes_row(program: &Program, kind: RowKind) -> bool {
    program.hand.tools.held().is_some_and(|tool| {
        tool.spec.slots.iter().any(|slot| slot.shown.holds(tool.state) && slot.rows.contains(&kind))
    })
}

/// The pick of `on` a row of the tree gives the tool in hand ([`qymcad_tool::Pick::off_view`]).
fn tool_pick(on: qymcad_pick::Hit) -> Ask {
    Ask::Tool(ToolAsk::Event(qymcad_tool::ToolEvent::Pick(qymcad_tool::Pick::off_view(on))))
}

/// A ROW OF A COMPONENT CLICKED WITH NOTHING IN HAND takes what a click on its body in the view takes - the gizmo of
/// the assembly - as the released program showed its gizmo on the component selected in the tree. Reported
/// behaviour: a part or a sub-assembly picked in the tree was selected, but no gizmo came up.
fn grabbed_by_row(program: &Program, row: &qymcad_tree::TreeRow, select: Ask) -> Vec<Ask> {
    let picked = &row.picked;
    // a gizmo a click took goes down first and is taken again on the row clicked, the row selected between; any other
    // tool in hand keeps the hand
    let mut asks = Vec::new();
    match program.hand.tools.held() {
        Some(tool) if tool.state.origin.taken_by_click() => {
            asks.push(Ask::Tool(ToolAsk::Request {
                request: ToolRequest::PutDown,
                origin: Origin::Grab(GrabBy::Click),
            }));
        }
        Some(_) => return vec![select],
        None => {}
    }
    asks.push(select);
    let ItemRef::Record(id @ AnyId::Component(_)) = picked.item else { return asks };
    let world = &program.world;
    let Some(bench) = world.active_bench() else { return asks };
    // the component as its body is picked in the view: the gizmo takes the component a body of which was clicked
    let pick = qymcad_tool::Pick::off_view(qymcad_pick::Hit::Body { item: ItemRef::Record(id) });
    let Some(take) = world.registry.grab(&bench, GrabBy::Click, &pick, row.stands()) else { return asks };
    asks.push(Ask::Tool(ToolAsk::Request { request: ToolRequest::Take(take), origin: Origin::Grab(GrabBy::Click) }));
    asks
}

/// What a double click on a row opens: a component stepped into, a sketch opened, a node reopened in its tool.
fn opened(doc: DocView<'_>, id: AnyId) -> Vec<Ask> {
    if let AnyId::Component(component) = id {
        return vec![Ask::Navigate(ContextChange::Enter(component))];
    }
    let AnyId::Node(node) = id else { return Vec::new() };
    let Some(record) = doc.node(node) else { return Vec::new() };
    // an import has no tool of its own: a double click asks its units and scale again, as released
    if crate::program::rescale::rescaled(record) {
        return vec![Ask::Rescale(crate::ask::RescaleAsk::Open(node))];
    }
    if let FeatureKind::Sketch(sketch) = record.kind {
        return vec![Ask::Sketch(SketchScopeChange::Enter(sketch))];
    }
    reopened(doc, node, Origin::DoubleClick)
}

/// THE REQUESTS THAT REOPEN A NODE IN ITS TOOL, from the row, its menu or the properties alike: the component it is
/// changed from stepped to first where that is not the part it stands in ([`qymcad_doc::changed_from`]: a mirror is
/// changed from the assembly its part is picked in), then the tool reopened. The step goes first since stepping puts
/// the tool in hand down.
pub(crate) fn reopened(doc: DocView<'_>, node: Id<Node>, origin: Origin) -> Vec<Ask> {
    let reopen = Ask::Tool(ToolAsk::Request { request: ToolRequest::Reopen(ReopenTarget::Node(node)), origin });
    match qymcad_doc::changed_from(doc, node) {
        Some(home) => vec![Ask::Navigate(ContextChange::To(qymcad_ops::ContextPath::to_component(doc, home))), reopen],
        None => vec![reopen],
    }
}

/// WHAT A DRAG OF THE ROW `row` CARRIES: a component, an operation of the history, a sketch as the sketch (which goes
/// into a component and nowhere else); a datum and a body carry nothing. A sketch and a datum stand out of the history:
/// no drag reorders them, as their menus offer no up or down.
fn carried_by_drag(row: &qymcad_tree::TreeRow) -> Option<AnyId> {
    match row.group {
        Group::Construction | Group::Components => Some(row.id),
        Group::Sketches => {
            if let ItemRef::Record(sketch @ AnyId::Sketch(_)) = row.picked.item {
                Some(sketch)
            } else {
                None
            }
        }
        Group::Bodies | Group::Datums | Group::Context => None,
    }
}
