//! WHAT THE PROGRAM BRINGS TO THE SHELL: its own places in the layout the program always had - the menu, the bar of the
//! path, the bar of the command in hand, the line of messages, the bar of the workbench's tools, the tree, the place of
//! the cards, the 3D view - its own cards and dialogs ([`ProgramPanels`]); and the adapter that turns what the
//! workbenches declared in the registry into panels and cards of the shell ([`bench::BenchPanels`]).
//!
//! Every panel reads the program through the shell's read view and answers requests of the program's type; none
//! changes anything itself.

mod add_ons;
mod bar_buttons;
pub(crate) mod bars;
pub(crate) mod bench;
mod body_picture;
pub(crate) use body_picture::LaidPictured;
pub(crate) mod delete;
pub(crate) mod dialogs;
pub(crate) mod doc_window;
pub(crate) mod faults;
pub(crate) mod file_menu;
pub(crate) mod font_window;
pub(crate) mod held;
pub(crate) mod help;
pub(crate) mod hotkeys;
mod kept_marks;
pub(crate) use kept_marks::{FrameMarks, KeptMarks, MarksOf};
mod laid_sheet;
pub(crate) mod landing;
pub(crate) mod library;
pub(crate) mod menu;
pub(crate) mod menu_walk;
pub(crate) mod named;
pub(crate) mod open_borders;
pub(crate) mod params;
pub(crate) mod picture;
pub(crate) mod plane_face;
pub(crate) mod press;
pub(crate) mod props;
mod props_component;
mod props_datum;
mod props_node;
pub(crate) mod question;
pub(crate) mod report;
pub(crate) mod rescale;
pub(crate) mod save_part;
pub(crate) mod seat;
pub(crate) mod seat_lost;
pub(crate) mod sheet_snap;
pub(crate) mod sheet_spot;
pub(crate) mod status;
pub(crate) mod tree;
pub(crate) mod unlink;
pub(crate) mod updates;
pub(crate) mod viewport;
pub(crate) mod windows;
pub(crate) mod work;

use std::cell::RefCell;

use egui_phosphor::regular as ph;
use qymcad_settings::{LayoutSettings, PanelKey};
use qymcad_shell::{
    CardSpec, Content, ContentSize, Contribution, ContributionId, Dialog, Opacity, PanelSpec, Place, ShellChange,
    ShellRequest, Slot,
};
use qymcad_threads::ThreadBudget;

use crate::ask::Ask;
use crate::start::Canvas;

/// The keys of the program's own places.
pub(crate) mod keys {
    /// The menu.
    pub(crate) const MENU: &str = "menubar";
    /// The bar of the path, its switches and the search of the commands.
    pub(crate) const PATH: &str = "toolbar";
    /// The bar of the command in hand.
    pub(crate) const COMMAND: &str = "command_bar";
    /// The line of messages.
    pub(crate) const STATUS: &str = "status";
    /// The bar of the tools of the workbench worked in.
    pub(crate) const TOOLS: &str = "wbtools";
    /// The tree of the document.
    pub(crate) const TREE: &str = "tree";
    /// The place of the cards.
    pub(crate) const PROPS: &str = "props";
    /// The 3D view.
    pub(crate) const VIEW: &str = "viewport";
}

/// The width the tree starts at, points.
const TREE_WIDTH: f32 = 260.0;
/// The width the place of the cards starts at, points.
const PROPS_WIDTH: f32 = 290.0;
/// The even margin round the buttons of the bar of tools, points: three, as the released program laid it (measured on
/// its window: buttons at 3 .. 37 and 40 .. 74 from the left edge).
pub(crate) const BAR_MARGIN: i8 = 3;
/// The side of a button of a command standing off the bar of tools (under a card), points; the bar of tools lays its
/// buttons at the side its setting gives.
pub(crate) const BUTTON: f32 = 28.0;

/// THE PROGRAM'S OWN CONTRIBUTION. The renderer of the 3D view is handed to its panel when the shell registers it.
pub(crate) struct ProgramPanels {
    canvas: RefCell<Option<Canvas>>,
    threads: ThreadBudget,
}

impl ProgramPanels {
    /// The program's places, the 3D view drawn by `canvas` (the processor's raster on `threads` when the canvas is
    /// the processor's). The bar of tools takes its shape from the settings at every frame ([`panels_as_set`]).
    pub(crate) fn new(canvas: Canvas, threads: ThreadBudget) -> ProgramPanels {
        ProgramPanels { canvas: RefCell::new(Some(canvas)), threads }
    }
}

/// THE TITLE OF A WINDOW: its glyph and the words of `key` in the language of the program ([`qymcad_ui::glyph_words`]),
/// what the frame of every window of the program is named by; empty before the program is up.
pub(crate) fn titled(view: &dyn qymcad_shell::PanelView, glyph: &'static str, key: qymcad_phrase::Key) -> String {
    crate::program::Program::of(view)
        .map(|program| qymcad_ui::glyph_words(glyph, &program.world.words.say_key(key)))
        .unwrap_or_default()
}

/// The shown name of a record ([`qymcad_doc::display_name`]) in the language of `words`, for a label in a window.
pub(crate) fn said_name(words: &qymcad_words::Words, doc: qymcad_doc::DocView<'_>, id: qymcad_doc::AnyId) -> String {
    words.name(&qymcad_doc::display_name(&doc, id))
}

/// The buttons of the bar of tools as `layout` lays them: their side, rows, alignment and captions.
pub(crate) fn bar_geometry(layout: &LayoutSettings) -> qymcad_shell::BarGeometry {
    // The setting is the side of a button in points (34 by factory, judged 20 .. 48 by its row), not a factor of a
    // side.
    qymcad_shell::BarGeometry {
        button: qymcad_math::single(layout.bar.size.0),
        lines: layout.bar.lines,
        align: layout.bar.align,
        captions: layout.bar.captions,
    }
}

/// THE PANELS AS THE SETTINGS LAY THEM NOW, said to the shell at every frame: the size of the buttons of the bar of
/// tools, their rows and its opacity, and the opacity of the other panels over the view, changed on the page of the
/// settings, take hold in the next frame, as in the released program, whose shell was built afresh from the settings
/// each frame. None of it is saved with the layout.
pub(crate) fn panels_as_set(layout: &LayoutSettings) -> Vec<ShellRequest> {
    let geometry = bar_geometry(layout);
    // the buttons alone, at a side and at the top or the bottom (the captions stand above the buttons there): the
    // shell adds the margin of the place round them
    let size =
        ContentSize { side: geometry.across(qymcad_shell::Edge::Left), flat: geometry.across(qymcad_shell::Edge::Top) };
    let opacity = |percent: u32| Opacity::from_percent(percent).unwrap_or(Opacity::OPAQUE);
    let key = |key: &str| PanelKey(key.to_owned());
    let mut asks = vec![
        ShellRequest::Layout(ShellChange::Content { key: key(keys::TOOLS), size }),
        ShellRequest::Layout(ShellChange::Opacity { key: key(keys::TOOLS), opacity: opacity(layout.bar.opacity.0) }),
    ];
    let panels = opacity(layout.panel_opacity.0);
    asks.extend(
        OVER_THE_VIEW.iter().map(|over| ShellRequest::Layout(ShellChange::Opacity { key: key(over), opacity: panels })),
    );
    asks
}

/// The program's panels over the view besides the bar of tools, which has an opacity of its own: the menu and the line
/// of messages stand beside it.
const OVER_THE_VIEW: [&str; 4] = [keys::PATH, keys::COMMAND, keys::TREE, keys::PROPS];

impl Contribution<Ask> for ProgramPanels {
    fn id(&self) -> ContributionId {
        ContributionId::new("program")
    }

    fn panels(&self) -> Vec<PanelSpec<Ask>> {
        let canvas = self.canvas.borrow_mut().take().unwrap_or(Canvas::Processor);
        let panel = |key: &str, place: Place, content: Content<Ask>| PanelSpec {
            key: PanelKey(key.to_owned()),
            place,
            content,
        };
        vec![
            panel(keys::MENU, Place::new(Slot::Menu), Content::Panel(Box::new(menu::MenuBar))),
            panel(
                keys::PATH,
                // the bar of the path, the bar of the command and the tools of the workbench never fold: what the work
                // runs on stands at hand
                Place::new(Slot::Top),
                Content::Panel(Box::new(bars::PathPanel::default())),
            ),
            panel(
                keys::COMMAND,
                Place::new(Slot::Top).framed().never_hidden(),
                Content::Panel(Box::new(bars::CommandBar)),
            ),
            panel(
                keys::STATUS,
                Place::new(Slot::Bottom).pinned().never_hidden(),
                Content::Panel(Box::new(status::StatusLine)),
            ),
            panel(
                keys::TOOLS,
                Place::new(Slot::Left).margin(BAR_MARGIN).bare(),
                Content::Panel(Box::new(bars::BenchBar)),
            ),
            panel(
                keys::TREE,
                Place::new(Slot::Left).resizable(TREE_WIDTH).icon(ph::TREE_STRUCTURE),
                Content::Panel(Box::new(tree::TreePanel::default())),
            ),
            panel(
                keys::PROPS,
                Place::new(Slot::Right).resizable(PROPS_WIDTH).icon(ph::SLIDERS_HORIZONTAL),
                Content::Cards,
            ),
            panel(
                keys::VIEW,
                Place::new(Slot::Centre),
                Content::Panel(Box::new(viewport::ViewPanel::new(canvas, self.threads.clone()))),
            ),
        ]
    }

    fn cards(&self) -> Vec<CardSpec<Ask>> {
        props::cards()
    }

    fn dialogs(&self) -> Vec<Box<dyn Dialog<Ask>>> {
        dialogs::all()
    }
}
