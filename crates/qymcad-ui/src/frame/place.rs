//! WHERE THE BOX OF A TOOL STANDS: one rule for every box at the geometry. A tool says only what its box stands by
//! (`BoxPlace` of its spec); the caller says where that stands on the screen ([`BoxPlacing`]: the slots' geometry
//! projected, the handles as the view laid them for its one picker); the box is laid beside it by [`place_box`], clear
//! of what has to stay in sight - what the box sizes, every handle drawn in the frame and, where there is room, the
//! model itself. It goes with them as the view moves. Moved by a person, it stands where it
//! was put until it is not drawn for a frame (the tool was put down).
//!
//! Reported behaviour: each box laid itself by a rule of its own - a datum's beside its handles, a feature's 10 px off
//! a point, a section's 12 px off its own, each pressed back against the edge of the view; a box by a mate near the
//! right edge was pressed over it, and nothing could be moved out of the way.

use egui::{Pos2, Rect, Vec2, pos2, vec2};
use qymcad_pick::HitShape;
use qymcad_tool::{BoxPlace, FieldAnchor, HandleKey, SlotKey, ToolSpec};

use crate::edge::{pos_of, rect_of};

/// How far a box stands from what it keeps clear of, on the screen, in points.
pub const CLEARANCE: f32 = 16.0;

/// The size a box is laid by before it was ever drawn: a caption, a field or four, and the two buttons.
pub const FIRST_SIZE: Vec2 = vec2(240.0, 140.0);

/// How much more covering what the box sizes or a handle weighs than covering the model, where no side is clear.
const NEAR_WEIGHT: f32 = 1000.0;
/// The corner a box with nothing to stand by takes, from the top left of the view: under the words of the tool along
/// its top.
const CORNER: Vec2 = vec2(16.0, 48.0);
/// The margins of the view a box keeps inside: the top one clears the bars laid over the view.
const INSET_TOP_LEFT: Vec2 = vec2(4.0, 32.0);
/// The margins of the view at the bottom right.
const INSET_BOTTOM_RIGHT: Vec2 = vec2(4.0, 4.0);
/// The size of the point a box stands by, kept clear like what it sizes.
const POINT_SIZE: f32 = 12.0;
/// How far above the point a box beside it starts, so its first row is level with the point.
const ROW_LIFT: f32 = 12.0;
/// What a rectangle kept clear is widened by when the overlap of a box with it is measured.
const OVERLAP_GROW: f32 = 4.0;
/// How far apart the places a box may take are tried where no side of what it keeps clear of is clear, in points: the
/// clearance a box keeps, so a gap a box fits in is never stepped over by more than its margin.
const SCAN_STEP: f32 = 16.0;
/// What the drawn arrow of a handle is widened by, as what a box by the handle sizes.
const ARROW_GROW: f32 = 8.0;

/// What a box stands by, on the screen: the point, and the place of what it sizes (`Rect::NOTHING` where the point is
/// all there is).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    /// The point.
    pub at: Pos2,
    /// What it sizes.
    pub subject: Rect,
}

/// Where the geometry a slot holds stands on the screen, as the caller projected it.
#[derive(Clone, Debug, PartialEq)]
pub struct SlotSpot {
    /// The slot.
    pub slot: SlotKey,
    /// Where it stands.
    pub spot: Spot,
}

/// Where a handle of the tool in hand stands on the screen: the shape the view laid it as, the one value its picker
/// hits and its painter draws, so a box by a handle stands by what the person sees and grabs.
#[derive(Clone, Debug, PartialEq)]
pub struct HandleOnScreen {
    /// The handle.
    pub handle: HandleKey,
    /// Its shape on the screen: a segment for an arrow, a run of chords for a ring.
    pub shape: HitShape,
    /// Where an arrow is drawn from, its foot; the part hit starts further along it. `None` for a ring.
    pub foot: Option<qymcad_view::ScreenPoint>,
}

/// Where the box and the fields at the geometry are laid: the view, where the slots' geometry stands, the spot on the
/// sheet of a sketch, the handles as the view laid them, what else must stay in sight and where the model stands.
#[derive(Clone, Copy)]
pub struct BoxPlacing<'a> {
    /// The view, clear of the bars laid over it.
    pub view: Rect,
    /// Where the geometry of each slot stands.
    pub slots: &'a [SlotSpot],
    /// The spot on the sheet of the open sketch, by the pointer.
    pub sheet: Option<Spot>,
    /// The handles of the tool in hand as the view laid them this frame; none on a sheet laid flat.
    pub handles: &'a [HandleOnScreen],
    /// What else is kept in sight: gizmos and marks drawn this frame.
    pub kept: &'a [Rect],
    /// What the box keeps off without standing by it: the cube of the view.
    pub avoid: &'a [Rect],
    /// Where the model stands on the screen.
    pub model: Option<Rect>,
}

/// The side of what it sizes a box stands on. The side it stood on the frame before is asked first, so a box does not
/// jump from side to side while the view moves and both fit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// To the right.
    Right,
    /// To the left.
    Left,
    /// Under it.
    Below,
    /// Over it.
    Above,
}

/// Where the rule laid a box: its corner and the side it stands on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Laid {
    /// The top left corner.
    pub at: Pos2,
    /// The side.
    pub side: Side,
}

/// What laying a box by the rule takes.
#[derive(Clone, Copy, Debug)]
pub struct Laying<'a> {
    /// What it stands by.
    pub spot: Spot,
    /// Its size.
    pub size: Vec2,
    /// The view.
    pub view: Rect,
    /// The handles and gizmos kept in sight.
    pub kept: &'a [Rect],
    /// What it keeps off without standing by it.
    pub avoid: &'a [Rect],
    /// Where the model stands, when the box stands off it.
    pub model: Option<Rect>,
    /// The place the person clicked last in the view: the pointer rests there, and the box never covers it.
    pub clicked: Option<Pos2>,
    /// The side it stood on the frame before.
    pub was: Option<Side>,
}

/// Where a box stood, kept between frames: the frame it was drawn last, the kind of thing it stood by, the side, and
/// where a person put it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Stood {
    pub(crate) frame: u64,
    pub(crate) by: ByKind,
    pub(crate) side: Side,
    pub(crate) moved: Option<Pos2>,
    /// The point of the geometry a zoom holds still while it stands ([`StandBy::hold`]), a move by hand aside.
    pub(crate) hold: Pos2,
    /// Its top left corner, where it stood.
    pub(crate) at: Pos2,
}

/// The kind of thing a box stands by: the side of the frame before is asked first only by the same kind, so a pick let
/// go puts the box back where it stood before the pick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ByKind {
    Slot,
    Handle,
    Picks,
    Corner,
    Sheet,
}

/// THE RULE: the box stands beside all it keeps clear of - the point it stands by, what it sizes, the handles - right
/// of them, left, under, over, the side of the frame before asked first: the first side where the whole box stands in
/// the view and covers none of them nor the model. Where none is, the same sides beside the model as well; then a side
/// pulled into the view over the model alone; then the place nearest the point clear of all but the model. Where none
/// is clear at all, the side covering the least, what it sizes and the handles counted far above the model, pulled into
/// the view, among those leaving the place clicked and the point seen; then the place nearest the point leaving them
/// seen. The place clicked and the point are never covered while any place in the view leaves them seen.
#[must_use]
pub fn place_box(l: &Laying<'_>) -> Laid {
    let view = Rect::from_min_max(l.view.min + INSET_TOP_LEFT, l.view.max - INSET_BOTTOM_RIGHT);
    let by = l.spot.at;
    let point = point_spot(by);
    let mut near: Vec<Rect> = l.kept.iter().copied().filter(Rect::is_positive).collect();
    if l.spot.subject.is_positive() {
        near.push(l.spot.subject);
    }
    near.push(point);
    let model = l.model.filter(Rect::is_positive);
    let around = |all: Rect, side: Side| {
        let all = all.expand(CLEARANCE);
        let corner = match side {
            Side::Right => pos2(all.right(), by.y - ROW_LIFT),
            Side::Left => pos2(all.left() - l.size.x, by.y - ROW_LIFT),
            Side::Below => pos2(by.x - l.size.x / 2.0, all.bottom()),
            Side::Above => pos2(by.x - l.size.x / 2.0, all.top() - l.size.y),
        };
        // Pulled into the view along the side it stands on, not across: a box right of a mate stays right of it.
        let top = (view.bottom() - l.size.y).max(view.top());
        let left = (view.right() - l.size.x).max(view.left());
        let at = match side {
            Side::Right | Side::Left => pos2(corner.x, corner.y.clamp(view.top(), top)),
            Side::Below | Side::Above => pos2(corner.x.clamp(view.left(), left), corner.y),
        };
        Laid { at, side }
    };
    let near_all = near.iter().fold(point, |all, r| all.union(*r));
    let overlap = |rects: &[Rect], at: Pos2| {
        let the_box = Rect::from_min_size(at, l.size);
        rects
            .iter()
            .map(|r| r.expand(OVERLAP_GROW).intersect(the_box))
            .filter(Rect::is_positive)
            .map(|r| r.area())
            .sum::<f32>()
    };
    let model_rects: Vec<Rect> = model.into_iter().collect();
    // the place clicked and the point stood by are never covered, whatever else is: the pointer rests there
    let never: Vec<Rect> = l.clicked.map(point_spot).into_iter().chain([point]).collect();
    let uncovered = |at: Pos2| overlap(&never, at) <= 0.0;
    let cost = |at: Pos2| NEAR_WEIGHT * (overlap(&near, at) + overlap(l.avoid, at)) + overlap(&model_rects, at);
    let sides: Vec<Side> = l.was.into_iter().chain([Side::Right, Side::Left, Side::Below, Side::Above]).collect();
    let mut tried: Vec<Laid> = sides.iter().map(|s| around(near_all, *s)).collect();
    if let Some(m) = model {
        tried.extend(sides.iter().map(|s| around(near_all.union(m), *s)));
    }
    let fits = |laid: &Laid| view.contains_rect(Rect::from_min_size(laid.at, l.size));
    let ask = ScanAsk { view, size: l.size, by };
    // what is kept in sight scattered about the point (the balls of the points of a stock, the boxes of its margins)
    // leaves room between its parts that no side of their whole reaches: the clear place nearest the point, the model
    // aside, comes before a box over any of them
    let kept_clear = |at: Pos2| uncovered(at) && overlap(&near, at) + overlap(l.avoid, at) <= 0.0;
    let clear = tried.iter().copied().find(|laid| fits(laid) && uncovered(laid.at) && cost(laid.at) <= 0.0);
    // a side pulled into the view over the model alone stands by the point as before the model was weighed
    let over_model = || tried.iter().map(|laid| pulled_in(ask, *laid)).find(|laid| kept_clear(laid.at));
    let pulled: Vec<Laid> = tried.iter().map(|laid| pulled_in(ask, *laid)).collect();
    let least = |of: &mut dyn Iterator<Item = Laid>| of.min_by(|a, b| cost(a.at).total_cmp(&cost(b.at)));
    // no place clear of all: the side covering the least that leaves the place clicked seen, else the place nearest
    // the point that does - a box over the outline it was opened on, the click beside it
    let least_seen = || least(&mut pulled.iter().copied().filter(|laid| uncovered(laid.at)));
    clear
        .or_else(over_model)
        .or_else(|| nearest_clear(ask, kept_clear))
        .or_else(least_seen)
        .or_else(|| nearest_clear(ask, uncovered))
        .unwrap_or_else(|| {
            least(&mut pulled.iter().copied()).unwrap_or_else(|| pulled_in(ask, around(near_all, Side::Right)))
        })
}

/// `laid` pulled into the view of `ask`, its side kept.
fn pulled_in(ask: ScanAsk, laid: Laid) -> Laid {
    let ScanAsk { view, size, .. } = ask;
    Laid {
        at: pos2(
            laid.at.x.clamp(view.left(), (view.right() - size.x).max(view.left())),
            laid.at.y.clamp(view.top(), (view.bottom() - size.y).max(view.top())),
        ),
        side: laid.side,
    }
}

/// What the search for a clear place walks: the view a box stays inside, its size, the point it stands by.
#[derive(Clone, Copy)]
struct ScanAsk {
    view: Rect,
    size: Vec2,
    by: Pos2,
}

/// THE CLEAR PLACE NEAREST THE POINT: the corners of the view a box of `ask.size` may take, every [`SCAN_STEP`]
/// points across and down, the one whose box comes nearest `ask.by` among those `clear` passes; its side the one of
/// the point it stands on. `None` where none is clear.
fn nearest_clear(ask: ScanAsk, clear: impl Fn(Pos2) -> bool) -> Option<Laid> {
    let room = ask.view.size() - ask.size;
    if room.x < 0.0 || room.y < 0.0 {
        return None;
    }
    // every step, and the far end itself where the room is no whole number of steps: a box flush with the edge
    let steps = |length: f32| {
        (0..).map(move |step: u16| f32::from(step) * SCAN_STEP).take_while(move |at| *at < length).chain([length])
    };
    let mut best: Option<Laid> = None;
    let mut nearest = f32::INFINITY;
    for down in steps(room.y) {
        for across in steps(room.x) {
            let at = ask.view.min + vec2(across, down);
            let off = Rect::from_min_size(at, ask.size).distance_to_pos(ask.by);
            if off < nearest && clear(at) {
                nearest = off;
                best = Some(Laid { at, side: side_of(Rect::from_min_size(at, ask.size), ask.by) });
            }
        }
    }
    best
}

/// The side of the point `by` a box `the_box` stands on.
fn side_of(the_box: Rect, by: Pos2) -> Side {
    if the_box.left() >= by.x {
        Side::Right
    } else if the_box.right() <= by.x {
        Side::Left
    } else if the_box.top() >= by.y {
        Side::Below
    } else {
        Side::Above
    }
}

/// The spot of a point at `at` a box keeps clear: the point it stands by, or the place clicked last.
pub(crate) fn point_spot(at: Pos2) -> Rect {
    Rect::from_center_size(at, vec2(POINT_SIZE, POINT_SIZE))
}

/// The spot of the corner of a view: a box with nothing to stand by stands there.
pub(crate) fn corner_of(view: Rect) -> Spot {
    Spot { at: view.min + CORNER, subject: Rect::NOTHING }
}

/// What a box stands by in a frame, and the kind of thing that is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct StandBy {
    pub(crate) spot: Spot,
    pub(crate) by: ByKind,
    /// The point of the geometry a zoom holds still while the box stands: the spot, or for an arrow its foot, the
    /// place of the size it drives (the released zoom held the world tip of the command, `cmd_spot`), where the tip
    /// the box stands by is a fixed screen length past it and moves with every zoom.
    pub(crate) hold: Pos2,
}

impl StandBy {
    /// Standing by `spot`, the zoom holding it.
    fn at(spot: Spot, by: ByKind) -> StandBy {
        StandBy { spot, by, hold: spot.at }
    }
}

/// What a box of `place` stands by in this frame.
pub(crate) fn spot_of(place: &BoxPlace, placing: &BoxPlacing<'_>) -> StandBy {
    let corner = corner_of(placing.view);
    match place {
        // a slot holding nothing (a dimension reopened by its caption) stands the box by the record's own place on
        // the sheet when it has one
        BoxPlace::BySlot(slot) => StandBy::at(
            placing.slots.iter().find(|s| s.slot == *slot).map_or(placing.sheet.unwrap_or(corner), |s| s.spot),
            ByKind::Slot,
        ),
        // a handle not laid in this frame gives way to the picks, then to the corner: a datum point at a vertex lays no
        // arrows and stands by the vertex, by its coordinates it stands by its arrows
        BoxPlace::ByHandle(handle) => {
            let laid = placing.handles.iter().find(|h| h.handle == *handle);
            let shape = laid.map(|h| &h.shape);
            match (shape.and_then(shape_spot), picks_spot(placing)) {
                (Some(spot), _) => {
                    // the foot of an arrow held, the point of the model it stands at: the start of the part hit lies
                    // 16 points along it, and a zoom of three lines of the wheel about that point moves the foot 3.8
                    // points
                    let hold = laid.and_then(|h| h.foot).map_or(spot.at, pos_of);
                    StandBy { spot, by: ByKind::Handle, hold }
                }
                (None, Some(spot)) => StandBy::at(spot, ByKind::Picks),
                (None, None) => StandBy::at(corner, ByKind::Corner),
            }
        }
        // with no picks the box takes the corner and is still told as standing by the picks: the side it stood on is
        // kept as the first pick comes
        BoxPlace::ByPicks => StandBy::at(picks_spot(placing).unwrap_or(corner), ByKind::Picks),
        BoxPlace::ViewCorner => StandBy::at(corner, ByKind::Corner),
        BoxPlace::OnSheet => StandBy::at(placing.sheet.unwrap_or(corner), ByKind::Sheet),
    }
}

/// WHETHER A BOX OR A FIELD OF THE TOOL OF `spec` MAY STAND BY WHAT `slot` HOLDS: a slot nothing stands by needs no
/// place on the screen. The picks of every slot are one place for a box by the picks, and for one by a handle not
/// laid. Reported behaviour: a drawing selected whole and dragged was laid again every frame for a box that stands
/// elsewhere.
#[must_use]
pub fn stood_by(spec: &ToolSpec, slot: &SlotKey) -> bool {
    let fields = spec.fields.iter().any(|field| matches!(&field.anchor, FieldAnchor::AtSlot(at) if at == slot));
    fields
        || match &spec.box_place {
            BoxPlace::BySlot(by) => by == slot,
            BoxPlace::ByPicks | BoxPlace::ByHandle(_) => !spec.fields.is_empty(),
            BoxPlace::ViewCorner | BoxPlace::OnSheet => false,
        }
}

/// What a box by the picks stands by: the top right corner of all of them, the box reading as theirs, beside them.
/// `None` with nothing picked on the screen.
fn picks_spot(placing: &BoxPlacing<'_>) -> Option<Spot> {
    let all = placing
        .slots
        .iter()
        .map(|s| s.spot.subject.union(Rect::from_center_size(s.spot.at, Vec2::ZERO)))
        .fold(Rect::NOTHING, Rect::union);
    all.is_positive().then(|| Spot { at: all.right_top(), subject: all })
}

/// What a box by a drawn shape stands by (a handle, the caption of a dimension): the tip of an arrow, clear of the
/// whole arrow; the right of a ring, of a box or of a turned caption, clear of it; a dot itself, clear of the square of
/// a point. `None` for a shape with no point on the screen.
pub fn shape_spot(shape: &HitShape) -> Option<Spot> {
    match shape {
        HitShape::Segment(segment) => {
            let tip = pos_of(segment.to);
            Some(Spot { at: tip, subject: Rect::from_two_pos(pos_of(segment.from), tip).expand(ARROW_GROW) })
        }
        HitShape::Polyline(points) => beside(
            points.iter().map(|p| Rect::from_center_size(pos_of(*p), Vec2::ZERO)).fold(Rect::NOTHING, Rect::union),
        ),
        HitShape::Box(rect) => beside(rect_of(*rect)),
        // A turned box is kept clear of by the square its turn can sweep: its diagonal.
        HitShape::Label(label) => {
            beside(Rect::from_center_size(pos_of(label.centre), Vec2::splat(qymcad_math::single(label.size.length()))))
        }
        // a ball - alone, or at the tip of an arrow only clicked - is kept clear of as a point a box stands by
        HitShape::Dot(at) => Some(Spot { at: pos_of(*at), subject: point_spot(pos_of(*at)) }),
    }
}

/// The spot beside a shape that takes `rect`: the middle of its right side, clear of all of it.
fn beside(rect: Rect) -> Option<Spot> {
    rect.is_finite().then(|| Spot { at: pos2(rect.right(), rect.center().y), subject: rect })
}
