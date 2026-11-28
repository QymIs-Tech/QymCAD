//! ONE STRIP OF THE SHELL: a panel of the toolkit at an edge, its thickness asked, kept or dragged, and in it the
//! panels of the strip.

use egui::{Id, Rect, Ui};
use qymcad_settings::PanelKey;

use super::{Drawer, DrawnOver, HAIR, LaidOver, Pass, Placed, SIDE, StripAt, across_of, ground};
use crate::ask::{ShellAsk, ShellRequest};
use crate::layout::{Resize, ShellChange, Tabs};
use crate::place::{Edge, Place, Separator, Size};

/// Whether the places of a strip let the person drag its thickness.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Give {
    /// It may be dragged.
    Resizable,
    /// It is fixed.
    Fixed,
}

/// The thickness a strip asks and whether it may be dragged.
#[derive(Clone, Copy)]
struct Sizing {
    size: Option<f32>,
    give: Give,
}

/// How a strip holds its thickness this frame.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Held {
    /// Dragged by the person.
    Dragged,
    /// At the thickness of the layout.
    Layout,
    /// Fixed.
    Fixed,
}

impl<A: ShellAsk> Drawer<'_, A> {
    /// ONE STRIP: a panel of the toolkit at the edge, and in it the panels of the strip.
    pub(super) fn strip(&mut self, at: StripAt, members: &[Tabs], ui: &mut Ui) {
        let StripAt { edge, index, pass } = at;
        let keys: Vec<&PanelKey> = members.iter().flat_map(|tabs| tabs.keys.iter()).collect();
        let places: Vec<Place> = keys.iter().filter_map(|key| self.layout.registered(key).copied()).collect();
        // THE PANEL IS THE STRIP, the n-th from the edge, whatever stands in it: a panel joining it or leaving it does
        // not make another panel of the toolkit - which would be marked with a red frame and forget its width
        let id = Id::new("shell-strip").with(edge).with(index);
        let frame = self.frame_of(&places, ui.style());
        let sizing = self.sizing(edge, &keys, &places, frame.total_margin().sum());
        let held = held_of(ui, id, sizing.give);
        let mut panel = panel_at(edge, id);
        if let Some(across) = sizing.size {
            panel = sized(panel, across, held);
        }
        panel = dressed(panel, &places, frame);
        let shown = panel.show(ui, |ui| {
            // a strip over the view covers it: a click, a drag or the wheel on the strip is not the view's
            if pass == Pass::Over {
                let covered = ui.max_rect() + frame.total_margin();
                let _covers = ui.interact(covered, id.with("covers"), egui::Sense::click());
            }
            if let [only] = members {
                if let Some(head) = only.head() {
                    self.fill_tabs(head, only, ui, Placed::Edge(edge));
                }
                Vec::new()
            } else {
                self.stack(edge, members, ui)
            }
        });
        let outer = shown.response.rect;
        if pass == Pass::Over {
            self.note_over(edge, members, outer);
        }
        self.note_members(edge, members, outer, &shown.inner);
        if held == Held::Dragged {
            self.ask_across(edge, members, outer, sizing.size);
        }
    }

    /// THE THICKNESS A STRIP ASKS: kept by the person, else registered or measured from its content with the frame's
    /// `margin`, else a side's default, which may be dragged.
    fn sizing(&self, edge: Edge, keys: &[&PanelKey], places: &[Place], margin: egui::Vec2) -> Sizing {
        let kept = keys.iter().find_map(|key| self.layout.place_of(key).and_then(|place| place.across));
        let registered = places.iter().filter_map(|place| across_of(place.size)).reduce(f32::max);
        let resizable = places.iter().any(|place| matches!(place.size, Size::Resizable { .. }));
        let content = places
            .iter()
            .filter_map(|place| place.content)
            .map(|content| if edge.upright() { content.side + margin.x } else { content.flat + margin.y })
            .reduce(f32::max);
        let registered = registered.or(content);
        let side_default = registered.is_none() && edge.upright();
        let give = if resizable || side_default { Give::Resizable } else { Give::Fixed };
        Sizing { size: kept.or(registered).or(side_default.then_some(SIDE)), give }
    }

    /// A strip over the view recorded, with the panels drawn in it.
    fn note_over(&mut self, edge: Edge, members: &[Tabs], outer: Rect) {
        self.record.strip_overs.push(LaidOver { edge, rect: outer });
        let drawn = members.iter().filter_map(|tabs| tabs.head().and_then(|head| self.chosen(head, tabs)));
        let drawn: Vec<DrawnOver> = drawn.map(|key| DrawnOver { key, edge }).collect();
        self.record.drawn_over.extend(drawn);
    }

    /// The thickness the strip was dragged to, asked of the layout on its first panel where it differs from the one
    /// asked. A thickness is the person's only while the border of this strip is dragged: a press elsewhere (a list of
    /// the settings picked, the language changed) kept whatever width the strip stood at that frame.
    fn ask_across(&mut self, edge: Edge, members: &[Tabs], outer: Rect, size: Option<f32>) {
        let now = if edge.upright() { outer.width() } else { outer.height() };
        if let Some(first) = members.first().and_then(Tabs::head)
            && size.is_none_or(|asked| (asked - now).abs() > HAIR)
        {
            let change = ShellChange::Resize { key: first.clone(), size: Resize::Across(now) };
            self.asks.push(A::from(ShellRequest::Layout(change)));
        }
    }
}

/// The panel of the toolkit at `edge`.
fn panel_at(edge: Edge, id: Id) -> egui::Panel {
    match edge {
        Edge::Left => egui::Panel::left(id),
        Edge::Right => egui::Panel::right(id),
        Edge::Top => egui::Panel::top(id),
        Edge::Bottom => egui::Panel::bottom(id),
    }
}

/// How the strip holds its thickness: its border dragged while the toolkit's own handle of that border answers a drag
/// (or lets one go, the width it was let go at kept), else held at the thickness of the layout. The handle answers only
/// a press its layer took: a press on the line of the border in a window over it, or past the ends of the handle, drags
/// nothing.
fn held_of(ui: &Ui, id: Id, give: Give) -> Held {
    if give == Give::Fixed {
        return Held::Fixed;
    }
    let handle = ui.ctx().read_response(id.with(RESIZE_HANDLE));
    let dragged = handle.is_some_and(|handle| handle.dragged() || handle.drag_stopped());
    if dragged { Held::Dragged } else { Held::Layout }
}

/// The toolkit's name of the handle a resizable panel is dragged by, under the panel's id.
const RESIZE_HANDLE: &str = "__resize";

/// The panel sized as it holds its thickness.
fn sized(panel: egui::Panel, across: f32, held: Held) -> egui::Panel {
    match held {
        Held::Dragged => panel.default_size(across).resizable(true),
        // held at the thickness of the layout: words wider than it (another language) wrap and do not widen the strip
        // for good; Reported behaviour: the properties stood half again as wide after the language went there and back
        Held::Layout => panel.default_size(across).size_range(across..=across).resizable(true),
        Held::Fixed => panel.exact_size(across).resizable(false),
    }
}

/// The panel's ground at the opacity of its places, its line dropped where every place is bare.
fn dressed(panel: egui::Panel, places: &[Place], frame: egui::Frame) -> egui::Panel {
    let opacity = places.iter().map(|place| place.opacity.get()).fold(1.0, f32::min);
    let panel = panel.frame(ground(frame, opacity));
    if places.iter().all(|place| place.separator == Separator::Bare) { panel.show_separator_line(false) } else { panel }
}
