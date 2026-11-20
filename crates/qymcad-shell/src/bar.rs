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
    let fit = Fit { items, look: *look, along, room: along_room };
    let Fitted { walked, shown, more_at } = fit.fitted(more);
    let laid_end = if shown > 0 { walked.end } else { 0.0 };
    let end = more_at.map_or(walked.end, |spot| spot.slot + look.button).max(laid_end);
    let laying =
        Laying { room, along, look: *look, shift: fit.shift(end), head: look.head(edge), thick: look.across(edge) };
    let mut plan = BarPlan {
        on_bar: Vec::new(),
        lines: Vec::new(),
        more: None,
        in_more: Vec::new(),
        captions: Vec::new(),
        used: Rect::NOTHING,
    };
    for (item, spot) in walked.spots.iter().enumerate().take(shown) {
        plan.on_bar.push(BarPlace { item, rect: laying.place(*spot) });
    }
    plan.lines = walked.lines.iter().map(|at| laying.line(*at)).collect();
    plan.captions = laying.captions(&walked, shown);
    if let Some(spot) = more_at {
        plan.more = Some(laying.place(spot));
        plan.in_more = (shown..items.len()).collect();
    }
    plan.used = laying.used(laying.shift + end);
    plan
}

/// A bar walked along one edge: its items, its geometry, the way it runs, and the room along it.
struct Fit<'a> {
    items: &'a [BarItem],
    look: BarGeometry,
    along: Along,
    room: f32,
}

/// The items laid: their walk, how many stand on the bar, and where "More" stands.
struct Fitted {
    walked: Walk,
    shown: usize,
    more_at: Option<Spot>,
}

impl Fit<'_> {
    /// Whether the first `count` items of `walked` leave room for one more button.
    fn fits(&self, walked: &Walk, count: usize) -> bool {
        free_after(walked, count, self.look).slot + self.look.button <= self.room + FITS
    }

    /// The walk of the items fitted as `more` asks: every item, "More" after them where it is always shown and there is
    /// room; else the longest start of them that leaves room for "More".
    fn fitted(&self, more: MoreSlot) -> Fitted {
        let walked = walk(self.items, self.look, self.along);
        let all = self.items.len();
        if more == MoreSlot::Always && self.fits(&walked, all) {
            let more_at = Some(free_after(&walked, all, self.look));
            return Fitted { walked, shown: all, more_at };
        }
        if more == MoreSlot::Always || walked.end > self.room + FITS {
            return self.cut(walked);
        }
        Fitted { walked, shown: all, more_at: None }
    }

    /// The longest start of the items that leaves room for "More" in a free lane of its last slot or a slot after it;
    /// none at all: nothing laid, "More" first.
    fn cut(&self, walked: Walk) -> Fitted {
        for count in (0..self.items.len()).rev() {
            let prefix = walk(self.items.get(..count).unwrap_or_default(), self.look, self.along);
            if self.fits(&prefix, count) {
                let more_at = Some(free_after(&prefix, count, self.look));
                return Fitted { walked: prefix, shown: count, more_at };
            }
        }
        Fitted { walked, shown: 0, more_at: Some(Spot { slot: 0.0, lane: 0 }) }
    }

    /// How far the bar is shifted along the room to its alignment, for what it lays to `end`.
    fn shift(&self, end: f32) -> f32 {
        match self.look.align {
            BarAlign::Start => 0.0,
            BarAlign::Centre => ((self.room - end) / 2.0).max(0.0),
            BarAlign::End => (self.room - end).max(0.0),
        }
    }
}

/// Where a walk is laid in the room of an edge: the room, the way the bar runs, its geometry, its shift to its
/// alignment, the head before it and its thickness.
#[derive(Clone, Copy)]
struct Laying {
    room: Rect,
    along: Along,
    look: BarGeometry,
    shift: f32,
    head: f32,
    thick: f32,
}

impl Laying {
    /// The rectangle of a button at `spot`.
    fn place(&self, spot: Spot) -> Rect {
        let across = f32::from(spot.lane) * (self.look.button + BUTTON_GAP);
        let room = self.room;
        let min = match self.along {
            Along::Side => egui::pos2(room.min.x + across, room.min.y + self.shift + spot.slot),
            Along::Flat => egui::pos2(room.min.x + self.shift + spot.slot, room.min.y + self.head + across),
        };
        Rect::from_min_size(min, egui::vec2(self.look.button, self.look.button))
    }

    /// The rectangle of a line between groups at `at` along the edge.
    fn line(&self, at: f32) -> Rect {
        let mid = self.shift + at;
        let room = self.room;
        match self.along {
            Along::Side => Rect::from_min_max(
                egui::pos2(room.min.x, room.min.y + mid),
                egui::pos2(room.min.x + self.thick, room.min.y + mid),
            ),
            Along::Flat => Rect::from_min_max(
                egui::pos2(room.min.x + mid, room.min.y + self.head),
                egui::pos2(room.min.x + mid, room.min.y + self.thick),
            ),
        }
    }

    /// The captions of the groups, each reaching along its group: at a side across the whole bar, at the top or the
    /// bottom over its slots, the first `shown` items laid.
    fn captions(&self, walked: &Walk, shown: usize) -> Vec<BarCaption> {
        let room = self.room;
        let mut out = Vec::new();
        for (number, caption) in walked.captions.iter().enumerate() {
            let ends = walked.captions.get(number + 1).map_or(shown, |next| next.item);
            let last = ends.saturating_sub(1).max(caption.item);
            let rect = match self.along {
                Along::Side => Rect::from_min_size(
                    egui::pos2(room.min.x, room.min.y + self.shift + caption.at),
                    egui::vec2(self.thick, CAPTION_HEIGHT),
                ),
                Along::Flat => {
                    let to = walked
                        .spots
                        .get(last)
                        .map_or(caption.at + self.look.button, |spot| spot.slot + self.look.button);
                    Rect::from_min_max(
                        egui::pos2(room.min.x + self.shift + caption.at, room.min.y),
                        egui::pos2(room.min.x + self.shift + to, room.min.y + CAPTION_HEIGHT),
                    )
                }
            };
            out.push(BarCaption { item: caption.item, rect });
        }
        out
    }

    /// The room the bar uses, `length` along the edge.
    fn used(&self, length: f32) -> Rect {
        match self.along {
            Along::Side => Rect::from_min_size(self.room.min, egui::vec2(self.thick, length)),
            Along::Flat => Rect::from_min_size(self.room.min, egui::vec2(length, self.thick)),
        }
    }
}
