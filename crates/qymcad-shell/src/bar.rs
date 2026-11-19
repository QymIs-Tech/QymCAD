//! A BAR OF BUTTONS LAID OUT BY ITS PLACE: in one or two columns at a side, in one or two rows at the top and the
//! bottom, its groups apart, set to the start, the middle or the end, and what does not fit gathered in a "More"
//! button at its end rather than cut off.
//!
//! The plan is worked out apart from the drawing, from the room, the look and the groups alone, so that where every
//! button lands is a pure function a check can call; the panel draws a button into each place the plan gives.

use egui::Rect;
use qymcad_settings::{BarAlign, BarLines, Captions};

use crate::place::Edge;

/// The gap between two buttons of one group, in points.
pub const BUTTON_GAP: f32 = 3.0;

/// The gap between two groups, a line across its middle, in points.
pub const GROUP_GAP: f32 = 9.0;

/// THE HEIGHT OF THE CAPTION OF A GROUP: one line of small words, in points.
pub const CAPTION_HEIGHT: f32 = 15.0;

/// A plan whose end passes the room by less than this still fits: half a point is the toolkit's rounding.
const FITS: f32 = 0.5;

/// THE GEOMETRY OF A BAR: the side of a button in points, the lines across the edge, the alignment along it, and the
/// captions of the groups. The choices are the settings' own; the side is in the toolkit's points.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct BarGeometry {
    /// The side of a button, in points.
    pub button: f32,
    /// The lines of buttons across the edge.
    pub lines: BarLines,
    /// Where the buttons stand along the edge.
    pub align: BarAlign,
    /// Whether the names of the groups are written on the bar.
    pub captions: Captions,
}

impl BarGeometry {
    /// The thickness of the bar across `edge`: its lines of buttons, and at the top or the bottom the line of the
    /// captions above them.
    #[must_use]
    pub fn across(&self, edge: Edge) -> f32 {
        let count = lines_of(self.lines);
        f32::from(count) * self.button + f32::from(count - 1) * BUTTON_GAP + self.head(edge)
    }

    /// What the captions take across the bar: a line above the buttons at the top or the bottom; at a side they stand
    /// along it, before each group.
    fn head(self, edge: Edge) -> f32 {
        if self.captions == Captions::Shown && !edge.upright() { CAPTION_HEIGHT + BUTTON_GAP } else { 0.0 }
    }
}

/// How many lanes across the edge.
fn lines_of(lines: BarLines) -> u16 {
    match lines {
        BarLines::One => 1,
        BarLines::Two => 2,
    }
}

/// THE CAPTION OF A GROUP laid on the bar: the first item of the group, and where its words stand.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct BarCaption {
    /// The first item of the group.
    pub item: usize,
    /// Where the words stand.
    pub rect: Rect,
}

/// A button laid on the bar: which of the items, and where.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct BarPlace {
    /// The item.
    pub item: usize,
    /// Where it stands.
    pub rect: Rect,
}

/// THE PLAN OF A BAR: the buttons on it, the lines between groups, the "More" button and what stands in it, and the
/// room the whole takes.
#[derive(Clone, PartialEq, Debug)]
pub struct BarPlan {
    /// The buttons on the bar, in order.
    pub on_bar: Vec<BarPlace>,
    /// The lines between groups, each across the bar from one end to the other.
    pub lines: Vec<Rect>,
    /// The "More" button, when anything is left over or the person put commands into it.
    pub more: Option<Rect>,
    /// The items that stand in "More", in their order.
    pub in_more: Vec<usize>,
    /// The captions of the groups, when they are written on the bar.
    pub captions: Vec<BarCaption>,
    /// The room the bar takes, from the top left of the room given.
    pub used: Rect,
}

/// Has a bar a "More" button only when something does not fit, or always - the person put some of its commands there.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MoreSlot {
    /// Only when something does not fit.
    WhenFull,
    /// Always.
    Always,
}

/// A slot along the edge and a lane across it.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Spot {
    slot: f32,
    lane: u16,
}

/// Where along the edge something starts, by the item it starts before.
struct Start {
    item: usize,
    at: f32,
}

/// The items walked along the edge.
struct Walk {
    /// Where each item stands.
    spots: Vec<Spot>,
    /// Where along the edge each group line stands.
    lines: Vec<f32>,
    /// Where along the edge each caption starts, by the first item of its group.
    captions: Vec<Start>,
    /// The end of the last slot.
    end: f32,
}

/// WHERE A BAR IS WALKED: at a side, where the captions stand along the edge, or at the top or the bottom.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Along {
    Side,
    Flat,
}

/// WALK THE ITEMS ALONG THE EDGE: lanes across first, then the next slot; a new group starts a slot, after a gap
/// with a line in it. With the captions written, at a side a caption takes a slot of its own before each group, and at
/// the top or the bottom it stands above the group, so the slots do not move.
fn walk(items: &[BarItem], look: BarGeometry, along: Along) -> Walk {
    let lanes = lines_of(look.lines);
    let captions = look.captions == Captions::Shown;
    let mut walked = Walk { spots: Vec::new(), lines: Vec::new(), captions: Vec::new(), end: 0.0 };
    let mut slot = 0.0;
    let mut lane: u16 = 0;
    let mut previous: Option<u32> = None;
    for (item, BarItem { group }) in items.iter().enumerate() {
        let starts = previous != Some(*group);
        if previous.is_some() {
            if starts {
                slot += look.button + GROUP_GAP;
                if !(captions && along == Along::Side) {
                    walked.lines.push(slot - GROUP_GAP / 2.0);
                }
                lane = 0;
            } else if lane == lanes {
                slot += look.button + BUTTON_GAP;
                lane = 0;
            }
        }
        if starts && captions {
            walked.captions.push(Start { item, at: slot });
            if along == Along::Side {
                slot += CAPTION_HEIGHT + BUTTON_GAP;
            }
        }
        walked.spots.push(Spot { slot, lane });
        lane += 1;
        walked.end = slot + look.button;
        previous = Some(*group);
    }
    walked
}

/// A BUTTON TO LAY: only its group counts here - a line stands between two groups, and a group starts a slot of its
/// own along the edge.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct BarItem {
    /// The group, by any number; items of one group stand together and in order.
    pub group: u32,
}

/// The free spot after the first `count` items of a walk: a free lane of the last slot, or the slot after it.
fn free_after(walked: &Walk, count: usize, look: BarGeometry) -> Spot {
    match count.checked_sub(1).and_then(|last| walked.spots.get(last)) {
        Some(last) if last.lane + 1 < lines_of(look.lines) => Spot { slot: last.slot, lane: last.lane + 1 },
        Some(_) => Spot { slot: walked.end + BUTTON_GAP, lane: 0 },
        None => Spot { slot: 0.0, lane: 0 },
    }
}

/// THE PLAN OF A BAR at `edge` in `room`, for `items` in order. Everything fits: every item has its place. It does not: the items that fit before a "More" button at the end are
/// laid, the rest stand in it.
#[must_use]
pub fn plan_bar(edge: Edge, look: &BarGeometry, room: Rect, items: &[BarItem], more: MoreSlot) -> BarPlan {
    let upright = edge.upright();
    let along = if upright { Along::Side } else { Along::Flat };
    let along_room = if upright { room.height() } else { room.width() };
    let fits = |walked: &Walk, count: usize| free_after(walked, count, *look).slot + look.button <= along_room + FITS;
    let mut walked = walk(items, *look, along);
    let mut shown = items.len();
    let mut more_at = None;
    if more == MoreSlot::Always && fits(&walked, items.len()) {
        more_at = Some(free_after(&walked, items.len(), *look));
    } else if more == MoreSlot::Always || walked.end > along_room + FITS {
        // the longest start of the items that leaves room for "More" in a free lane of its last slot or a slot after it
        shown = 0;
        for count in (0..items.len()).rev() {
            let prefix = walk(items.get(..count).unwrap_or_default(), *look, along);
            if fits(&prefix, count) {
                shown = count;
                more_at = Some(free_after(&prefix, count, *look));
                walked = prefix;
                break;
            }
        }
        if more_at.is_none() {
            more_at = Some(Spot { slot: 0.0, lane: 0 });
        }
    }
    let laid_end = if shown > 0 { walked.end } else { 0.0 };
    let end = more_at.map_or(walked.end, |spot| spot.slot + look.button).max(laid_end);
    let shift = match look.align {
        BarAlign::Start => 0.0,
        BarAlign::Centre => ((along_room - end) / 2.0).max(0.0),
        BarAlign::End => (along_room - end).max(0.0),
    };
    let head = look.head(edge);
    let place = |spot: Spot| {
        let across = f32::from(spot.lane) * (look.button + BUTTON_GAP);
        let min = if upright {
            egui::pos2(room.min.x + across, room.min.y + shift + spot.slot)
        } else {
            egui::pos2(room.min.x + shift + spot.slot, room.min.y + head + across)
        };
        Rect::from_min_size(min, egui::vec2(look.button, look.button))
    };
    let thick = look.across(edge);
    let mut plan = BarPlan {
        on_bar: Vec::new(),
        lines: Vec::new(),
        more: None,
        in_more: Vec::new(),
        captions: Vec::new(),
        used: Rect::NOTHING,
    };
    for (item, spot) in walked.spots.iter().enumerate().take(shown) {
        plan.on_bar.push(BarPlace { item, rect: place(*spot) });
    }
    for at in &walked.lines {
        let mid = shift + at;
        plan.lines.push(if upright {
            Rect::from_min_max(
                egui::pos2(room.min.x, room.min.y + mid),
                egui::pos2(room.min.x + thick, room.min.y + mid),
            )
        } else {
            Rect::from_min_max(
                egui::pos2(room.min.x + mid, room.min.y + head),
                egui::pos2(room.min.x + mid, room.min.y + thick),
            )
        });
    }
    // a caption reaches along its group: at a side across the whole bar, at the top or the bottom over its slots
    for (number, caption) in walked.captions.iter().enumerate() {
        let ends = walked.captions.get(number + 1).map_or(shown, |next| next.item);
        let last = ends.saturating_sub(1).max(caption.item);
        let rect = if upright {
            Rect::from_min_size(
                egui::pos2(room.min.x, room.min.y + shift + caption.at),
                egui::vec2(thick, CAPTION_HEIGHT),
            )
        } else {
            let to = walked.spots.get(last).map_or(caption.at + look.button, |spot| spot.slot + look.button);
            Rect::from_min_max(
                egui::pos2(room.min.x + shift + caption.at, room.min.y),
                egui::pos2(room.min.x + shift + to, room.min.y + CAPTION_HEIGHT),
            )
        };
        plan.captions.push(BarCaption { item: caption.item, rect });
    }
    if let Some(spot) = more_at {
        plan.more = Some(place(spot));
        plan.in_more = (shown..items.len()).collect();
    }
    let length = shift + end;
    plan.used = if upright {
        Rect::from_min_size(room.min, egui::vec2(thick, length))
    } else {
        Rect::from_min_size(room.min, egui::vec2(length, thick))
    };
    plan
}
