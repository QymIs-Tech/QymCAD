//! THE PANELS STAND WHERE THE LAYOUT PUTS THEM, driven through real frames of the toolkit: each panel of the program's
//! shape at every edge, alone or first in a stack with a partner, shown or hidden - put there by a saved layout read
//! back from its record of the settings, as a run kept it for the next one.
//!
//! The old cells were looked at in a sketch, a part and an assembly. The shell names no workbench and a place is the
//! same in every one, so the workbench is not a dimension here. In the shell the view lies under every strip but the
//! menu and the line of messages; "the view takes what is left" is therefore the view clear of the strips: at least
//! 200 x 200 points, and the corner of it the middle draws into is covered by no panel. Every button of the tools
//! whole on its bar is the plan of the bar, checked at every edge in `bar_room.rs`.

use std::collections::BTreeMap;

use egui::{Event, Modifiers, PointerButton, Pos2, Rect, pos2, vec2};
use egui_phosphor::regular as ph;
use qymcad_shell::{Edge, PanelPlace, Place, SavedLayout, Seen, ShellChange, ShellRequest, Slot};

use crate::{Bench, Draws, SCREEN, Setup, key, panel};

/// The panels of the matrix, by what a person calls them.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Named {
    Tree,
    Properties,
    Toolbar,
    CommandBar,
    Status,
    WorkbenchTools,
}

const NAMED: [Named; 6] =
    [Named::Tree, Named::Properties, Named::Toolbar, Named::CommandBar, Named::Status, Named::WorkbenchTools];

/// Where the panel stands at its edge.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Company {
    /// The only panel of its strip.
    Alone,
    /// First in a strip, its partner after it along the edge.
    Stacked,
}

/// One cell of the matrix.
#[derive(Clone, Copy, Debug)]
struct Cell {
    panel: Named,
    edge: Edge,
    company: Company,
    seen: Seen,
}

/// A panel and where a record of the settings puts it.
struct Put {
    panel: Named,
    edge: Edge,
    order: u32,
    seen: Seen,
}

/// A panel and where the last frame laid it.
struct Laid {
    panel: Named,
    rect: Rect,
}

/// THE STRIP THE CELL'S PANELS ARE PUT IN: one of their own, innermost at the edge, so the panel stands alone or with
/// its partner and nothing else.
const OWN_STRIP: u32 = 100;

/// A side of a panel and its neighbour that touch: the toolkit's separator between two strips is a point wide.
const TOUCH: f32 = 2.0;

/// The key the program registers a panel under.
fn code(panel: Named) -> &'static str {
    match panel {
        Named::Tree => "tree",
        Named::Properties => "props",
        Named::Toolbar => "toolbar",
        Named::CommandBar => "command_bar",
        Named::Status => "status",
        Named::WorkbenchTools => "wbtools",
    }
}

/// The panel that shares the strip with `panel` in a stack.
fn partner(panel: Named) -> Named {
    match panel {
        Named::Properties => Named::Toolbar,
        Named::Tree | Named::Toolbar | Named::CommandBar | Named::Status | Named::WorkbenchTools => Named::Properties,
    }
}

/// THE LINE OF MESSAGES IS PINNED to the bottom, as the menu is to the top: a record that puts it elsewhere is not
/// followed, and it stands alone in its strip outside the view.
fn pinned(panel: Named) -> bool {
    panel == Named::Status
}

/// The bar of the command in hand and the line of messages are never hidden: a tool with its bar hidden asks for what
/// nobody can see, and the line is where the program says what it waits for.
fn never_hidden(panel: Named) -> bool {
    matches!(panel, Named::CommandBar | Named::Status)
}

/// THE PROGRAM'S PLACES, in the shapes the program registers them (`qymcad/src/panels/mod.rs`): the menu, the bar of
/// the path and the bar of the command at the top, the line of messages pinned at the bottom, the tools of the
/// workbench and the tree at the left, the properties at the right, the view in the middle.
fn program() -> Bench {
    Bench::new(Setup {
        panels: vec![
            panel("menubar", Place::new(Slot::Menu), Draws::Button),
            panel("toolbar", Place::new(Slot::Top), Draws::Button),
            panel("command_bar", Place::new(Slot::Top).framed().never_hidden(), Draws::Button),
            panel("status", Place::new(Slot::Bottom).pinned().never_hidden(), Draws::Button),
            panel("wbtools", Place::new(Slot::Left).margin(3).bare(), Draws::Button),
            panel("tree", Place::new(Slot::Left).resizable(260.0).icon(ph::TREE_STRUCTURE), Draws::Button),
            panel("props", Place::new(Slot::Right).resizable(290.0).icon(ph::SLIDERS_HORIZONTAL), Draws::Button),
            panel("viewport", Place::new(Slot::Centre), Draws::Button),
        ],
        cards: Vec::new(),
        dialogs: Vec::new(),
    })
}

/// THE LAYOUT `puts` SAYS, written into the record of the settings and read back from it, restored through the one
/// request door.
fn restore(bench: &mut Bench, puts: &[Put]) {
    let mut places = BTreeMap::new();
    for put in puts {
        let place =
            PanelPlace { edge: put.edge, strip: OWN_STRIP, order: put.order, seen: put.seen, ..PanelPlace::default() };
        places.insert(key(code(put.panel)), place);
    }
    let record = SavedLayout::from_places(places).to_settings();
    let saved = SavedLayout::from_settings(&record);
    bench.shell.request(ShellRequest::Layout(ShellChange::Restore(saved))).expect("a saved layout restores");
}

/// Three frames: the view is cleared of the strips the frame before laid, so the second frame already stands still.
fn settle(bench: &mut Bench) {
    for _ in 0..3 {
        bench.frame(Vec::new());
    }
}

/// Where the last frame laid `name`.
fn laid(bench: &Bench, name: &str) -> Rect {
    bench.shell.laid_out(&key(name)).unwrap_or_else(|| panic!("`{name}` was not laid out"))
}

/// The side of a rectangle at an edge of the window and the side of it toward the middle, on the axis across the edge.
struct Span {
    outer: f32,
    inner: f32,
}

fn span(rect: Rect, edge: Edge) -> Span {
    match edge {
        Edge::Left => Span { outer: rect.min.x, inner: rect.max.x },
        Edge::Right => Span { outer: rect.max.x, inner: rect.min.x },
        Edge::Top => Span { outer: rect.min.y, inner: rect.max.y },
        Edge::Bottom => Span { outer: rect.max.y, inner: rect.min.y },
    }
}

/// Two places on the axis across an edge.
struct Step {
    from: f32,
    to: f32,
}

/// How far `step.to` stands further toward the middle than `step.from`, from `edge`.
fn inward(edge: Edge, step: &Step) -> f32 {
    match edge {
        Edge::Left | Edge::Top => step.to - step.from,
        Edge::Right | Edge::Bottom => step.from - step.to,
    }
}

/// A panel and its partner in a stack, where they were laid.
struct Pair {
    mine: Rect,
    other: Rect,
}

impl Pair {
    /// How much of the narrower of the two the other covers across `edge`: all of it for two panels of one strip.
    fn shared_across(&self, edge: Edge) -> f32 {
        let upright = edge.upright();
        let low = |rect: Rect| if upright { rect.min.x } else { rect.min.y };
        let high = |rect: Rect| if upright { rect.max.x } else { rect.max.y };
        let common = (high(self.mine).min(high(self.other)) - low(self.mine).max(low(self.other))).max(0.0);
        let narrower = (high(self.mine) - low(self.mine)).min(high(self.other) - low(self.other));
        common / narrower.max(1.0)
    }

    /// Does the panel stand before its partner along `edge`?
    fn first_along(&self, edge: Edge) -> bool {
        if edge.upright() {
            self.mine.max.y <= self.other.min.y + 1.5
        } else {
            self.mine.max.x <= self.other.min.x + 1.5
        }
    }

    /// Does one lie over the other by more than a hairline?
    fn overlap(&self) -> bool {
        self.mine.shrink(1.5).intersects(self.other.shrink(1.5))
    }
}

/// The edge a drawn panel stands at now.
fn edge_now(bench: &Bench, panel: Named) -> Option<Edge> {
    bench.shell.layout().place_of(&key(code(panel))).map(|place| place.edge)
}

/// THE VIEW CLEAR OF THE STRIPS: the room of the middle less every drawn panel at its edge.
fn clear_view(bench: &Bench, room: Rect, drawn: &[Laid]) -> Rect {
    let mut clear = room;
    for laid in drawn.iter().filter(|laid| !pinned(laid.panel)) {
        match edge_now(bench, laid.panel) {
            Some(Edge::Left) => clear.min.x = clear.min.x.max(laid.rect.max.x),
            Some(Edge::Right) => clear.max.x = clear.max.x.min(laid.rect.min.x),
            Some(Edge::Top) => clear.min.y = clear.min.y.max(laid.rect.max.y),
            Some(Edge::Bottom) => clear.max.y = clear.max.y.min(laid.rect.min.y),
            None => {}
        }
    }
    clear
}

/// What the panel of the cell does wrong where it was drawn: off its edge, out of the window, not innermost in its own
/// strip, out of the room of the view.
struct Standing<'a> {
    cell: &'a Cell,
    rect: Rect,
    room: Rect,
    drawn: &'a [Laid],
}

fn off_its_place(bench: &Bench, standing: &Standing<'_>) -> Vec<String> {
    let Standing { cell, rect, room, drawn } = *standing;
    let mut out = Vec::new();
    let screen = Rect::from_min_size(Pos2::ZERO, SCREEN);
    if !screen.expand(0.5).contains_rect(rect) {
        out.push(format!("out of the window: {rect:?}"));
    }
    if pinned(cell.panel) {
        if rect.min.y < room.max.y - 1.5 || rect.max.y < screen.max.y - 1.5 {
            out.push(format!("the line of messages is not at the bottom under the view: {rect:?}, the view {room:?}"));
        }
        return out;
    }
    if !room.expand(0.5).contains_rect(rect) {
        out.push(format!("out of the room of the view: {rect:?}, the room {room:?}"));
    }
    let edge = cell.edge;
    let mine = span(rect, edge);
    let neighbours: Vec<&Laid> = drawn
        .iter()
        .filter(|laid| laid.panel != cell.panel && !pinned(laid.panel) && edge_now(bench, laid.panel) == Some(edge))
        .collect();
    // its own strip is the innermost at the edge: no panel of the edge reaches further toward the middle
    for other in &neighbours {
        let step = Step { from: span(other.rect, edge).inner, to: mine.inner };
        if inward(edge, &step) < -1.5 {
            out.push(format!(
                "{:?} stands further in at {edge:?}: {:?} and the panel {rect:?}",
                other.panel, other.rect
            ));
        }
    }
    // and it stands at the edge: at the side of the room, or against the strip laid before it
    let at_room = (mine.outer - span(room, edge).outer).abs() <= TOUCH;
    let against = neighbours.iter().any(|other| (span(other.rect, edge).inner - mine.outer).abs() <= TOUCH);
    if !at_room && !against {
        out.push(format!("not at its edge {edge:?}: the panel {rect:?}, the room {room:?}"));
    }
    out
}

/// WHAT IS WRONG IN THE WINDOW OF `cell`, in words; empty when the cell holds.
fn faults(cell: Cell) -> Vec<String> {
    let mut bench = program();
    let mut puts = vec![Put { panel: cell.panel, edge: cell.edge, order: 0, seen: cell.seen }];
    if cell.company == Company::Stacked {
        puts.push(Put { panel: partner(cell.panel), edge: cell.edge, order: 1, seen: Seen::Shown });
    }
    restore(&mut bench, &puts);
    settle(&mut bench);
    let mut out = Vec::new();
    let Some(room) = bench.shell.laid_out(&key("viewport")) else { return vec!["the view is not laid out".to_owned()] };
    let drawn: Vec<Laid> = NAMED
        .iter()
        .filter_map(|named| bench.shell.laid_out(&key(code(*named))).map(|rect| Laid { panel: *named, rect }))
        .collect();
    let mine = drawn.iter().find(|laid| laid.panel == cell.panel).map(|laid| laid.rect);
    let seen = if never_hidden(cell.panel) { Seen::Shown } else { cell.seen };
    match mine {
        Some(rect) if seen == Seen::Hidden => out.push(format!("hidden, it is drawn at {rect:?}")),
        None if seen == Seen::Shown => out.push("shown, it is not drawn".to_owned()),
        Some(rect) => out.extend(off_its_place(&bench, &Standing { cell: &cell, rect, room, drawn: &drawn })),
        None => {}
    }
    if cell.company == Company::Stacked && !pinned(cell.panel) {
        let other = partner(cell.panel);
        let partner_at = drawn.iter().find(|laid| laid.panel == other).map(|laid| laid.rect);
        match partner_at {
            None => out.push(format!("its partner {other:?} is not drawn")),
            Some(other_rect) => {
                if let Some(rect) = mine.filter(|_| seen == Seen::Shown) {
                    let pair = Pair { mine: rect, other: other_rect };
                    if pair.shared_across(cell.edge) < 0.8 || !pair.first_along(cell.edge) {
                        out.push(format!(
                            "not in one stack with {other:?}: the panel {rect:?}, the partner {other_rect:?}"
                        ));
                    }
                }
            }
        }
    }
    let menu = bench.shell.laid_out(&key("menubar"));
    for (index, first) in drawn.iter().enumerate() {
        for second in drawn.iter().skip(index + 1) {
            if (Pair { mine: first.rect, other: second.rect }).overlap() {
                out.push(format!(
                    "{:?} and {:?} lie over each other: {:?} and {:?}",
                    first.panel, second.panel, first.rect, second.rect
                ));
            }
        }
        if let Some(menu) = menu.filter(|menu| (Pair { mine: first.rect, other: *menu }).overlap()) {
            out.push(format!("{:?} lies over the menu: {:?} and {menu:?}", first.panel, first.rect));
        }
    }
    // THE VIEW TAKES WHAT IS LEFT: room to work in, and the corner the middle draws into under no panel
    let clear = clear_view(&bench, room, &drawn);
    if clear.width() < 200.0 || clear.height() < 200.0 {
        out.push(format!("the view is left {clear:?} clear of the panels, of the room {room:?}"));
    }
    let corner = bench.rect("viewport");
    for laid in &drawn {
        if laid.rect.shrink(1.5).intersects(corner) {
            out.push(format!(
                "{:?} covers what the middle draws in its clear corner: {:?} over {corner:?}",
                laid.panel, laid.rect
            ));
        }
    }
    // every point of the window is in the menu, the room of the view or the line of messages
    let mut taken: Vec<Rect> = vec![room];
    taken.extend(menu);
    taken.extend(drawn.iter().filter(|laid| pinned(laid.panel)).map(|laid| laid.rect));
    let columns = 64_u16;
    let rows = 40_u16;
    let mut holes: Vec<Pos2> = Vec::new();
    for column in 0..columns {
        for row in 0..rows {
            let at = pos2(
                (f32::from(column) + 0.5) * SCREEN.x / f32::from(columns),
                (f32::from(row) + 0.5) * SCREEN.y / f32::from(rows),
            );
            if !taken.iter().any(|rect| rect.expand(2.0).contains(at)) {
                holes.push(at);
            }
        }
    }
    let points = usize::from(columns) * usize::from(rows);
    if let Some(first) = holes.first().filter(|_| holes.len() * 100 > points * 2) {
        out.push(format!("{} of {points} points of the window are in no place, the first at {first:?}", holes.len()));
    }
    out
}

/// Every cell of `panel`, checked; the faults of all of them reported at once. A cell that panics is a red cell, and
/// the next one is still looked at.
fn check_panel(panel: Named) {
    let mut red = Vec::new();
    let mut cells = 0;
    for edge in Edge::ALL {
        for company in [Company::Alone, Company::Stacked] {
            for seen in [Seen::Shown, Seen::Hidden] {
                let cell = Cell { panel, edge, company, seen };
                cells += 1;
                let found = std::panic::catch_unwind(|| faults(cell)).unwrap_or_else(|payload| {
                    let said = payload
                        .downcast_ref::<String>()
                        .cloned()
                        .or_else(|| payload.downcast_ref::<&str>().map(|text| (*text).to_owned()))
                        .unwrap_or_default();
                    vec![format!("panicked: {said}")]
                });
                if !found.is_empty() {
                    red.push(format!("{cell:?}: {}", found.join("; ")));
                }
            }
        }
    }
    assert!(red.is_empty(), "{} of {cells} cells of {panel:?} are red:\n{}", red.len(), red.join("\n"));
}

/// THE TREE at every edge, alone and over another panel, shown and hidden.
#[test]
fn the_tree_stands_where_the_layout_puts_it() {
    check_panel(Named::Tree);
}

/// THE PROPERTIES at every edge, alone and over another panel, shown and hidden.
#[test]
fn the_properties_stand_where_the_layout_puts_them() {
    check_panel(Named::Properties);
}

/// THE BAR OF THE PATH at every edge.
#[test]
fn the_toolbar_stands_where_the_layout_puts_it() {
    check_panel(Named::Toolbar);
}

/// THE BAR OF THE COMMAND IN HAND at every edge; asked to hide, it stays.
#[test]
fn the_command_bar_stands_where_the_layout_puts_it() {
    check_panel(Named::CommandBar);
}

/// THE LINE OF MESSAGES, put at every edge and hidden by a record: it stays at the bottom and in sight.
#[test]
fn the_status_line_stands_at_the_bottom_whatever_the_layout_says() {
    check_panel(Named::Status);
}

/// THE TOOLS OF THE WORKBENCH at every edge.
#[test]
fn the_workbench_tools_stand_where_the_layout_puts_them() {
    check_panel(Named::WorkbenchTools);
}

/// THE PROPERTIES UNDER THE TREE: both in one strip at the left, the border between them dragged 120 points down by
/// the pointer, the strip dragged 80 points wider by its edge - and both sizes are there after the layout went through
/// its record of the settings into a new shell, as a restart takes it.
#[test]
fn the_properties_under_the_tree_keep_their_border_across_a_restart() {
    let puts = [
        Put { panel: Named::Tree, edge: Edge::Left, order: 0, seen: Seen::Shown },
        Put { panel: Named::Properties, edge: Edge::Left, order: 1, seen: Seen::Shown },
    ];
    let mut bench = program();
    restore(&mut bench, &puts);
    settle(&mut bench);
    let tree = laid(&bench, "tree");
    let props = laid(&bench, "props");
    assert!(
        tree.max.y <= props.min.y + 1.0 && (tree.min.x - props.min.x).abs() < 1.0,
        "the properties do not stand under the tree: {tree:?} and {props:?}"
    );
    let border = pos2(tree.center().x, f32::midpoint(tree.max.y, props.min.y));
    drag(&mut bench, &Stroke { from: border, to: border + vec2(0.0, 120.0) });
    settle(&mut bench);
    let tree_after = laid(&bench, "tree");
    assert!(
        (tree_after.height() - tree.height() - 120.0).abs() < 6.0,
        "the tree is {} tall after the border went 120 down; it was {}",
        tree_after.height(),
        tree.height()
    );
    let side = pos2(tree_after.max.x, tree_after.center().y);
    drag(&mut bench, &Stroke { from: side, to: side + vec2(80.0, 0.0) });
    settle(&mut bench);
    let wide = laid(&bench, "props");
    assert!(
        (wide.width() - props.width() - 80.0).abs() < 6.0,
        "the strip is {} wide after its edge went 80 out; it was {}",
        wide.width(),
        props.width()
    );
    let record = bench.shell.layout().saved().to_settings();
    let mut again = program();
    let saved = SavedLayout::from_settings(&record);
    again.shell.request(ShellRequest::Layout(ShellChange::Restore(saved))).expect("the kept layout restores");
    settle(&mut again);
    let tree_again = laid(&again, "tree");
    let props_again = laid(&again, "props");
    assert!(
        (tree_again.height() - tree_after.height()).abs() < 2.0,
        "after a restart the tree is {} tall, it was left {}",
        tree_again.height(),
        tree_after.height()
    );
    assert!(
        (props_again.width() - wide.width()).abs() < 2.0,
        "after a restart the strip is {} wide, it was left {}",
        props_again.width(),
        wide.width()
    );
}

/// A STROKE OF THE POINTER: where the button goes down and where it comes up, in points of the window.
struct Stroke {
    /// Where the button goes down.
    from: Pos2,
    /// Where it comes up.
    to: Pos2,
}

/// The frames the pointer is led through between the press and the release: the toolkit starts a drag only past a
/// few points of travel, and a border follows the pointer frame by frame, so one jump would test neither.
const STEPS: u16 = 8;

/// A DRAG AS A PERSON MAKES IT, through real frames: the pointer comes, the button goes down, the pointer is led to the
/// end in `STEPS` frames, the button comes up.
fn drag(bench: &mut Bench, stroke: &Stroke) {
    bench.frame(vec![Event::PointerMoved(stroke.from)]);
    bench.frame(vec![Event::PointerButton {
        pos: stroke.from,
        button: PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    }]);
    let travel = stroke.to - stroke.from;
    for step in 1..=STEPS {
        let at = stroke.from + travel * (f32::from(step) / f32::from(STEPS));
        bench.frame(vec![Event::PointerMoved(at)]);
    }
    bench.frame(vec![Event::PointerButton {
        pos: stroke.to,
        button: PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    }]);
}
