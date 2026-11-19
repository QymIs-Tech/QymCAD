//! The numbers of the points of the open sketch, laid on its sheet while the settings of the sketch ask for them. The
//! one job owned here: which point is numbered and where its number stands.
//!
//! Every point a person sees in the view is numbered by its place among the points the sketch holds beside its frame,
//! the points no one sees ([`SketchRec::unseen_points`]) left out and their places kept; the number stands 5 points
//! right of the point and 5 above it, by its bottom left corner, as the released sheet wrote it, and a number whose
//! room another number already takes is left out, so the numbers never stand over each other. The rooms are looked up
//! on a grid of cells, so a sketch of many points costs a look at the cells about each number, not at every number
//! laid: the released sheet kept 70 000 points in sight under the frame time so. The numbers are not picked: the
//! layout holds no element.

use qymcad_curve2::arrange::BoxGrid;
use qymcad_doc::SketchRec;
use qymcad_math::{Box2, Length, Point2};
use qymcad_pick::{HitLayout, LayoutElement, LayoutId};
use qymcad_raster::{Anchor, DrawLayout, Overlay, OverlayRole};
use qymcad_view::{ScreenPoint, ScreenRect, ScreenVec, Sheet};

/// The number of the layout of the numbers of the points among the layouts drawn over the view: the tool's handles are
/// 1, the badges 2, the dimensions 3, the notes 4, the handles of splines 5.
pub const POINT_NUMBERS: LayoutId = LayoutId { number: 6 };

/// Where a number stands from its point, logical points: right and up, as the released sheet wrote it.
const OFF_POINT: ScreenVec = ScreenVec { x: 5.0, y: -5.0 };
/// The width one digit of a number takes, logical points: the advance of the monospace face at 10 points.
const DIGIT: f64 = 6.2;
/// The room a number takes beside its digits, logical points.
const PAD: f64 = 2.0;
/// The height a number takes, logical points: one line of the monospace face at 10 points.
const LINE: f64 = 11.0;
/// How far past the view a point is still numbered, logical points: a number of a point just outside shows its edge.
const SIGHT: f64 = 8.0;
/// The side of a cell of the grid the rooms are looked up on, points of the screen: about two rooms of a number.
const CELL: f64 = 24.0;

/// THE NUMBERS OF THE POINTS of the open sketch laid on its sheet: drawn ([`DrawLayout`]), never hit.
#[derive(Clone, Debug, PartialEq)]
pub struct SketchPointNumbers {
    numbers: Vec<LaidNumber>,
}

/// One number laid: where its bottom left corner stands, and the number.
#[derive(Clone, Copy, Debug, PartialEq)]
struct LaidNumber {
    at: ScreenPoint,
    number: usize,
}

impl SketchPointNumbers {
    /// The numbers of the points of `sketch` laid on `sheet`, each where its room is free.
    #[must_use]
    pub fn lay(sketch: &SketchRec, sheet: &Sheet) -> SketchPointNumbers {
        let mut numbers = Vec::new();
        let mut rooms: Vec<Box2> = Vec::new();
        // the grid of the rooms measures points of the screen, which it takes as its unit of length
        let mut taken = BoxGrid::new(Length::mm(CELL));
        let unseen = sketch.unseen_points();
        let sight = ScreenRect {
            min: sheet.viewport.min.moved(ScreenVec { x: -SIGHT, y: -SIGHT }),
            max: sheet.viewport.max.moved(ScreenVec { x: SIGHT, y: SIGHT }),
        };
        // a point is numbered by its place among the points of the sketch beside its frame, which every sketch holds
        // from its start: the first point drawn is 1, as the released sheet numbered it, and the number of a point
        // stays when a node of a copy an offset holds comes or goes
        let numbered = sketch.points.iter().filter(|point| !sketch.frame.holds(point.id)).enumerate();
        let seen = numbered.filter(|(_, point)| !unseen.contains(&point.id));
        for (index, point) in seen {
            let place = sheet.project(point.at);
            // a place that is no number (a point the sheet cannot project) takes no room and gets no number
            if !place.x.is_finite() || !place.y.is_finite() || !sight.contains(place) {
                continue;
            }
            let number = index + 1;
            let at = place.moved(OFF_POINT);
            let room = room_of(at, number);
            if taken.near(room).into_iter().all(|other: usize| rooms.get(other).is_none_or(|put| !put.meets(room))) {
                taken.put(rooms.len(), room);
                rooms.push(room);
                numbers.push(LaidNumber { at, number });
            }
        }
        SketchPointNumbers { numbers }
    }
}

/// The room the number `number` takes with its bottom left corner at `at`, in points of the screen.
fn room_of(at: ScreenPoint, number: usize) -> Box2 {
    let width = DIGIT * qymcad_value::real(number.to_string().len()) + PAD;
    Box2::of_points([Point2 { x: at.x, y: at.y - LINE }, Point2 { x: at.x + width, y: at.y }])
}

impl HitLayout for SketchPointNumbers {
    fn id(&self) -> LayoutId {
        POINT_NUMBERS
    }

    fn elements(&self) -> &[LayoutElement] {
        &[]
    }
}

impl DrawLayout for SketchPointNumbers {
    /// Every number by its bottom left corner at its place, in the colour of explanatory text.
    fn marks(&self) -> Vec<Overlay> {
        self.numbers
            .iter()
            .map(|laid| Overlay::number(Anchor::Screen(laid.at), laid.number, OverlayRole::CaptionDim))
            .collect()
    }
}
