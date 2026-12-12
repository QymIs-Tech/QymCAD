//! The menu of the view: whether it stays open, what it offers for one component and for several, the items it expands,
//! the look of a body, and the tool lit.

use super::{
    AnyId, Arc, Ask, EdgeLook, FaceLook, FloorLook, Hit, ItemRef, MenuAt, MovingPicture, Origin, Overlay, PickPlace,
    Program, Scene, SegmentBudget, ToolHandles, ToolView, View, ViewCanvas, ViewLook, WantKind, tool_overlays,
};

/// Whether the menu of the view stays open after a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MenuStays {
    /// It stays.
    Open,
    /// An item was chosen or the person clicked elsewhere.
    Closes,
}

/// Whether the menu of the view opened in this frame: the click that opened it is no click elsewhere. Reported
/// behaviour: the menu closed in the very frame its right click opened it, taken for a click beside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MenuAge {
    /// It opened in this frame.
    OpenedNow,
    /// It stood before.
    Standing,
}

/// What a frame of the menu of the view answered.
pub(super) struct MenuAnswer {
    pub(super) menu: MenuStays,
    pub(super) asks: Vec<Ask>,
}

/// THE MENU OF THE VIEW at `at`: the menu the workbench worked in lays out over what is selected, else its commands
/// placed on what is under the pointer and the paste. Whether it stays open, and what was chosen.
pub(super) fn canvas_menu(ui: &mut egui::Ui, program: &Program, at: &MenuAt, age: MenuAge) -> MenuAnswer {
    let kind = at.hit.map_or(WantKind::Place(PickPlace::Space), |hit| hit.kind());
    let picked = at.hit.as_ref().and_then(Hit::picked);
    let piece = super::super::menu::piece_at(program, picked.as_ref());
    let spot = qymcad_tool::CanvasSpot { kind, picked: picked.as_ref(), piece };
    let mut asks = Vec::new();
    let world = &program.world;
    let commands: Vec<_> = world
        .active_bench()
        .map(|bench| {
            world
                .registry
                .commands()
                .rows()
                .filter(|row| row.id.bench == bench)
                .filter(|row| row.places.iter().any(|place| place.over_canvas(&spot)))
                .map(|row| row.id.clone())
                .collect()
        })
        .unwrap_or_default();
    let laid_out = world.active_bench().and_then(|bench| {
        let held = crate::program::tool::held_records(&program.hand.tools);
        world.with_bench(&held, |view| world.registry.view_menu(&bench, view))
    });
    let shown = egui::Area::new(egui::Id::new("view-menu"))
        .order(egui::Order::Foreground)
        .fixed_pos(qymcad_ui::pos_of(at.at))
        .show(ui.ctx(), |ui| {
            // the style and the layout egui's own context menu gives its rows - buttons without a frame, each as wide
            // as the widest - as the released menu over the view was drawn
            egui::containers::menu::menu_style(ui.style_mut());
            egui::Frame::menu(ui.style()).show(ui, |ui| {
                ui.with_layout(egui::Layout::top_down_justified(egui::Align::Min), |ui| {
                    expand_items(ui, program, at, &mut asks);
                    several_components(ui, program, &mut asks);
                    if let Some(menu) = &laid_out {
                        super::super::menu::bench_items(ui, program, &menu.items, &mut asks);
                        return;
                    }
                    for command in &commands {
                        super::super::menu::command_item(ui, program, command, &mut asks);
                    }
                    if ui.button(world.words.say_key(qymcad_phrase::key!("win-insert"))).clicked() {
                        asks.push(Ask::Paste);
                    }
                })
            })
        });
    let elsewhere = age == MenuAge::Standing && shown.response.clicked_elsewhere();
    let menu = if !asks.is_empty() || elsewhere { MenuStays::Closes } else { MenuStays::Open };
    MenuAnswer { menu, asks }
}

/// THE COPY AND THE CUT OF SEVERAL COMPONENTS TAKEN, at the top of the menu of the view: two or more components
/// selected (by a frame, or with Shift) are copied or cut by the right button over the view as the tree offers it,
/// counted in the words, as the released menu over the view offered them (`frame_select::menu`).
fn several_components(ui: &mut egui::Ui, program: &Program, asks: &mut Vec<Ask>) {
    let world = &program.world;
    let read = world.session.read();
    let selected = read
        .selection()
        .items()
        .iter()
        .filter(|picked| matches!(picked.item, ItemRef::Record(AnyId::Component(_))))
        .count();
    if selected < 2 {
        return;
    }
    for how in [qymcad_ops::ClipHow::Copy, qymcad_ops::ClipHow::Move] {
        if ui.button(super::super::menu::clip_label(&world.words, how, Some(selected))).clicked()
            && let Some(ask) = Program::clip_ask(world, how, Origin::CanvasMenu)
        {
            crate::program::keys::mark_clipboard(ui.ctx());
            asks.push(ask);
        }
    }
    ui.separator();
}

/// THE ITEMS OF THE EXPANSION of the face or the edge under the pointer that the tool in hand takes
/// ([`qymcad_tool::expansions`]), under their title, the item last given to the tool marked; none outside a tool or
/// in an assembly.
fn expand_items(ui: &mut egui::Ui, program: &Program, at: &MenuAt, asks: &mut Vec<Ask>) {
    let world = &program.world;
    let read = world.session.read();
    let doc = read.doc();
    let worked_in = qymcad_ops::component_worked_in(doc, read.context());
    let Some(worked_in) = doc.component(worked_in).map(|component| component.kind) else { return };
    let held = program.hand.tools.held();
    // an element of a body of the CAD: what a workbench lays carries no description to find on a body
    let on = at.hit.and_then(|hit| hit.picked()).and_then(|picked| picked.sub).filter(|sub| sub.body().is_some());
    let Some(menu) =
        qymcad_tool::expansions(&qymcad_tool::ExpandAt { held: held.as_ref().map(|view| view.spec), worked_in, on })
    else {
        return;
    };
    let marked = program.expanded();
    ui.weak(world.words.say_key(qymcad_phrase::key!("expand-title")));
    for item in menu.items {
        let words = world.words.say_key(item.words());
        if ui.add(egui::Button::selectable(marked == Some(item), words)).clicked() {
            asks.push(Ask::Expand(crate::ask::ExpandAsk { item, on: menu.on, into: menu.into.slot.clone() }));
        }
    }
    ui.separator();
}

/// How a frame of the 3D view looks: the colours, the words, the floor, the light, the edges, and the picture of the
/// processor drawn at half while the view moves.
pub(super) fn look_of<'w>(
    world: &'w crate::program::World,
    settings: &qymcad_settings::ViewportSettings,
    canvas: &ViewCanvas,
) -> ViewLook<'w> {
    ViewLook {
        palette: &world.looks.palette,
        words: &world.words,
        floor: FloorLook::VIEW,
        faces: FaceLook { shading: settings.shading, ghost: settings.ghost },
        // the edges of the bodies drawn as the setting asks, in the colour of the idle edge of the scheme
        edges: match settings.edges {
            qymcad_settings::ModelEdges::Drawn => EdgeLook::On { picked: &[], budget: SegmentBudget::FRAME },
            qymcad_settings::ModelEdges::Hidden => EdgeLook::Off,
        },
        moving: match canvas {
            ViewCanvas::Card(_) => MovingPicture::Full,
            ViewCanvas::Processor(_) => MovingPicture::Half,
        },
    }
}

/// What the tool in hand lights over the view: its picks, its inputs and its handles, its curves laid as the view
/// draws curves ([`qymcad_math::tol::sag_on_screen`]).
pub(super) fn tool_lit(scene: &Scene, tool: &ToolView<'_>, laid: &Arc<ToolHandles>, shown: &View) -> Vec<Overlay> {
    tool_overlays(scene, tool, laid, qymcad_math::tol::sag_on_screen(shown.px_per_mm())).items
}
