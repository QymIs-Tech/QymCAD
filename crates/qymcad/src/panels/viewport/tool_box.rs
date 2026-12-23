//! The box and the plate of the tool the view shows, laid clear of the handles, of the model and of what its slots
//! hold. The one job owned here: where the frame of a tool stands over the view and what it is drawn from.

use super::{
    Ask, BoundsOf, BoxLook, BoxPlacing, Camera, Completion, Drivers, HandleKey, HandleOnScreen, HitLayout, LaidMark,
    LayAsk, MarksAsked, Picked, PlateLook, Program, Scene, SlotSpot, SlotValue, Spot, ToolAsk, ToolHandles, ToolView,
    draw_box, draw_plate, lay_overlays, picked_overlays, scene_bounds,
};
use crate::program::keys::{PressKeys, focus_now};

/// The tool whose frame the view shows: the one in hand with its handles laid.
pub(super) struct ShownTool<'a, 'b> {
    pub(super) held: Option<&'a ToolView<'b>>,
    pub(super) handles: Option<&'a ToolHandles>,
}

/// Where the frame of a tool is laid: the view, its camera and its scene.
#[derive(Clone, Copy)]
pub(super) struct FrameSpotsOf<'a> {
    pub(super) area: egui::Rect,
    pub(super) camera: &'a Camera,
    pub(super) scene: &'a Scene,
    /// What is laid over the view this frame, the captions of the dimensions among it.
    pub(super) layouts: &'a [&'a dyn HitLayout],
}

impl ShownTool<'_, '_> {
    /// The box and the plate of the tool in hand; with nothing in hand the box of a view left on after Enter, which
    /// stands as the released section's did.
    pub(super) fn frame(
        &self,
        ui: &mut egui::Ui,
        program: &Program,
        at: FrameSpotsOf<'_>,
        state: &mut qymcad_ui::ToolFrameState,
    ) -> Vec<Ask> {
        state.hear_click(ui.ctx(), at.area);
        if let (Some(tool), Some(laid)) = (self.held, self.handles) {
            let spots = FrameSpots {
                area: at.area,
                camera: at.camera,
                scene: at.scene,
                handles: laid,
                layouts: at.layouts,
                cube: cube_spot(program, at.area),
            };
            return tool_frame(ui, program, tool, &spots, state);
        }
        let Some(left) = program.hand.tools.standing() else {
            state.let_go();
            return Vec::new();
        };
        let laid = ToolHandles::lay(&left, at.camera, program.world.store.settings().viewport.gizmo);
        let spots = FrameSpots {
            area: at.area,
            camera: at.camera,
            scene: at.scene,
            handles: &laid,
            layouts: at.layouts,
            cube: cube_spot(program, at.area),
        };
        tool_frame(ui, program, &left, &spots, state)
    }
}

/// Where the parts of the tool's frame stand on the screen.
struct FrameSpots<'a> {
    area: egui::Rect,
    camera: &'a Camera,
    scene: &'a Scene,
    handles: &'a ToolHandles,
    layouts: &'a [&'a dyn HitLayout],
    cube: Option<egui::Rect>,
}

/// THE BOX AND THE PLATE of the tool in hand: the box laid clear of the handles and of the model, the plate in the
/// corner of the view.
fn tool_frame(
    ui: &mut egui::Ui,
    program: &Program,
    tool: &ToolView<'_>,
    spots: &FrameSpots<'_>,
    state: &mut qymcad_ui::ToolFrameState,
) -> Vec<Ask> {
    let world = &program.world;
    let read = world.session.read();
    let doc = read.doc();
    let handles = spots.handles;
    let on_screen: Vec<HandleOnScreen> = handles
        .elements()
        .iter()
        .filter_map(|element| {
            let handle: HandleKey = handles.handle(element.id)?.clone();
            Some(HandleOnScreen { handle, shape: element.shape.clone(), foot: handles.foot(element.id) })
        })
        .collect();
    // what the box keeps clear of is what the fit frames: the plate under the parts (a table of 1650 mm under a part
    // of 40) would cover the whole view and leave the box no place beside them
    let model = scene_bounds(spots.scene, BoundsOf::Framed).map(|span| {
        // All eight corners: seen from a corner of the box, four of them leave out a side of its outline on the screen.
        let points: Vec<egui::Pos2> =
            span.corners().into_iter().map(|corner| qymcad_ui::pos_of(spots.camera.project(corner).screen)).collect();
        egui::Rect::from_points(&points)
    });
    // The box of a shape of a sketch stands by the shape it edits, the box of a dimension or a note by what is laid
    // for it over the view.
    let sheet = tool.state.editing.record().and_then(|record| {
        let laid = super::super::sheet_spot::laid_spot(spots.layouts, record);
        laid.or_else(|| {
            let shown = spots.scene.sketch(doc.sketch_of(record)?)?;
            super::super::sheet_spot::sheet_spot(doc, shown, spots.camera, record)
        })
    });
    let ppp = f64::from(ui.ctx().pixels_per_point());
    let held_at = slot_spots(tool, spots, &SlotLay { palette: &world.looks.palette, px_per_point: ppp });
    // the box keeps off the cube of the view without standing by it
    let avoid: Vec<egui::Rect> = spots.cube.into_iter().collect();
    let placing =
        BoxPlacing { view: spots.area, slots: &held_at, sheet, handles: &on_screen, kept: &[], avoid: &avoid, model };
    let rows = crate::panels::named::named_values(world);
    let tips = PressKeys { world, focus: focus_now(ui.ctx()) };
    // the options of the tool in its popup, where the settings put them there: each on a line of its own over its
    // fields, the command bar hidden
    let bar = crate::panels::bars::bar_in_box(world).then(|| qymcad_ui::BarLook {
        words: &world.words,
        palette: &world.looks.palette,
        icons: &world.looks,
        tally: crate::panels::bars::bar_tally(world),
        tips: &tips,
    });
    let look = BoxLook {
        words: &world.words,
        palette: &world.looks.palette,
        doc,
        scope: read.state().evaluation.as_ref(),
        completion: Completion::Offered(Drivers { rows: &rows, view: doc }),
        tips: &tips,
        bar,
    };
    let mut events = draw_box(ui, tool, &placing, &look, state);
    let hint = crate::program::tool::plate_hint(program, &tool.spec.id.bench);
    let palette = &world.looks.palette;
    let id = egui::Id::new("tool-plate");
    let plate = PlateLook { canvas: spots.area, id, words: &world.words, palette, hint: hint.as_ref() };
    // a view left on is no tool in hand: it has no plate telling what to do next
    if tool.held_as == qymcad_tool::HeldAs::InHand {
        draw_plate(ui.ctx(), tool, &plate, state);
    }
    events.drain(..).map(|event| Ask::Tool(ToolAsk::Event(event))).collect()
}

/// What the geometry of the slots is laid with to find where it stands on the screen.
struct SlotLay<'a> {
    palette: &'a qymcad_scheme::Palette,
    px_per_point: f64,
}

/// WHERE THE GEOMETRY EACH SLOT HOLDS STANDS ON THE SCREEN: what it holds laid as the selection is drawn (a face's
/// triangles, an edge's line, a vertex's dot) and a point of space projected; the box by a slot stands beside all of
/// it, its row level with the middle of its right side. A slot holding nothing shown has no spot, and its box stands
/// in the corner.
fn slot_spots(tool: &ToolView<'_>, spots: &FrameSpots<'_>, lay: &SlotLay<'_>) -> Vec<SlotSpot> {
    tool.spec
        .slots
        .iter()
        .filter(|slot| qymcad_ui::stood_by(tool.spec, &slot.key))
        .filter_map(|slot| {
            let values = tool.state.values(&slot.key);
            let picked: Vec<Picked> = qymcad_viewport::items_of(values);
            let sag = qymcad_math::tol::sag_on_screen(spots.camera.scale.px_per_mm);
            let overlays = picked_overlays(spots.scene, &picked, sag);
            let laid = lay_overlays(&LayAsk {
                overlays: &overlays,
                scene: spots.scene,
                camera: spots.camera,
                palette: lay.palette,
                px_per_point: lay.px_per_point,
                marks: MarksAsked::All,
            });
            let mut points: Vec<egui::Pos2> = laid
                .marks
                .iter()
                .flat_map(|mark| match mark {
                    LaidMark::Line(line) => vec![line.from.at, line.to.at],
                    LaidMark::Fill(fill) => fill.corners.iter().map(|corner| corner.at).collect(),
                    LaidMark::Disc(disc) => vec![disc.centre],
                    LaidMark::Text(text) => vec![text.centre],
                })
                .map(qymcad_ui::pos_of)
                .collect();
            // a part, a body or the copy an add-on lays held whole is lit by no mark of its own: the box of its bodies
            // is where it stands, as the released box of a pattern of components stood by its source part (`By::Part`)
            // - and so of a heavy body picked by its one face, lit by its paint
            let unmarked = points.is_empty();
            for one in picked.iter().filter(|one| one.sub.is_none() || unmarked) {
                let whole = matches!(
                    one.item,
                    qymcad_doc::ItemRef::Body(_)
                        | qymcad_doc::ItemRef::Laid(_)
                        | qymcad_doc::ItemRef::Record(qymcad_doc::AnyId::Component(_))
                );
                if whole && let Some(span) = scene_bounds(spots.scene, BoundsOf::Selected(&[one.item])) {
                    let corners = span.corners().map(|corner| qymcad_ui::pos_of(spots.camera.project(corner).screen));
                    points.extend(corners);
                }
            }
            points.extend(values.iter().filter_map(|value| {
                match value {
                    SlotValue::Space(point) => Some(qymcad_ui::pos_of(spots.camera.project(point.at).screen)),
                    // a point of a sheet where the scene shows its sketch: the place a pick of a curve or a point was made
                    SlotValue::Sheet(point) => spots
                        .scene
                        .sketch(point.sketch)
                        .map(|shown| qymcad_ui::pos_of(spots.camera.project(shown.lift(point.at)).screen)),
                    SlotValue::Item(_) | SlotValue::Plane(_) | SlotValue::Axis(_) => None,
                }
            }));
            if points.is_empty() {
                return None;
            }
            let subject = egui::Rect::from_points(&points);
            let at = egui::pos2(subject.right(), subject.center().y);
            Some(SlotSpot { slot: slot.key.clone(), spot: Spot { at, subject } })
        })
        .collect()
}

/// Where the cube of the view stands on the screen, in the corner of `area`, the part of the view no panel covers: the
/// box of a tool keeps off it, as the released box was laid clear of it. None on a flat sheet, which shows no cube.
fn cube_spot(program: &Program, area: egui::Rect) -> Option<egui::Rect> {
    let world = &program.world;
    let read = world.session.read();
    let size = world.store.settings().viewport.viewcube;
    let cube = qymcad_viewport::cube_in(&read.view().view, qymcad_ui::screen_rect_of(area), size)?;
    Some(qymcad_ui::rect_of(cube.bounds()))
}
