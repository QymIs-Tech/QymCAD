//! A LIST KEPT FROM FRAME TO FRAME IS DRAWN AS ITS MARKS MOVED: whoever draws it - the layout of the overlays, or a
//! card from the pieces of the model - each mark lands where the same mark laid afresh at its new place lands, in every
//! view.

use std::sync::Arc;

use qymcad_math::{Angle, Length, Placement, Point3, Rotation3, Unit3, Vec3};
use qymcad_raster::{
    Anchor, Dash, DiscShape, GlyphPiece, GlyphShape, HeldOf, KeptList, LaidMark, LayAsk, MarkDash, MarksAsked,
    ModelAsk, ModelEnd, ModelPiece, OverDepth, Overlay, OverlayList, OverlayRole, PieceLook, PixelSize, Space, Stroke,
    lay_overlays, model_pieces,
};
use qymcad_scene::Scene;
use qymcad_view::{Camera, Projection, ScreenPoint, ScreenVec};

#[path = "common/laid_scene.rs"]
mod laid_scene;

use laid_scene::{camera, scene_of_laid};

const PIXELS: PixelSize = PixelSize { width: 96, height: 72 };
/// How far the lists are drawn moved.
const SHIFT: Vec3 = Vec3 { x: 3.0, y: -2.0, z: 1.5 };
/// The same as a placement.
const BY: Placement = Placement { rotation: Rotation3::IDENTITY, shift: SHIFT };
/// Two places closer than this, points, are one: the rounding of a camera moved against that of points moved.
const SAME: f64 = 1e-6;

/// The marks of a drawing placed by `by`: a solid and a dashed line of three points, a dot, a ring and a cross about
/// points, a line of the grid of a sheet, and a line a body may hide.
fn drawing(by: Placement) -> OverlayList {
    let line = |y: f64, role: OverlayRole, dash: Dash, depth: OverDepth| Overlay::Lines {
        space: Space::World,
        points: [0.0, 7.0, 11.0].into_iter().map(|x| by.point(Point3 { x, y: y + 0.1 * x * x, z: 2.0 })).collect(),
        role,
        stroke: Stroke { width: 1.5, dash, depth },
    };
    let glyph = |x: f64, piece: GlyphPiece| Overlay::Glyph {
        at: Anchor::World { at: by.point(Point3 { x, y: 4.0, z: 1.0 }), shift: ScreenVec { x: 1.0, y: -2.0 } },
        glyph: Arc::new(GlyphShape { pieces: vec![piece] }),
        role: OverlayRole::SketchPointFree,
    };
    let off = ScreenVec { x: 2.0, y: 1.0 };
    let cross = [ScreenVec { x: -3.0, y: 0.0 }, ScreenVec::ZERO, ScreenVec { x: 3.0, y: 1.0 }];
    OverlayList {
        items: vec![
            line(0.0, OverlayRole::SketchLineFree, Dash::Solid, OverDepth::OnTop),
            line(2.0, OverlayRole::SketchConstruction, Dash::Dashed { length: 3.0 }, OverDepth::OnTop),
            line(5.0, OverlayRole::SheetGrid, Dash::Solid, OverDepth::OnTop),
            line(6.0, OverlayRole::Preview, Dash::Solid, OverDepth::Hidden),
            glyph(1.0, GlyphPiece::Disc { centre: off, radius: 2.5 }),
            glyph(3.0, GlyphPiece::Ring { centre: off, radius: 4.0, width: 1.2 }),
            glyph(5.0, GlyphPiece::Line { points: cross.to_vec(), width: 1.0 }),
        ],
    }
}

/// The views the marks are laid in: square and in perspective.
fn views() -> [Camera; 2] {
    let square = camera(Point3 { x: 5.0, y: 3.0, z: 2.0 }, PIXELS);
    [square, Camera { projection: Projection::Perspective { fov: Angle::degrees(35.0) }, ..square }]
}

/// The marks `asked` of `overlays` over `scene` seen by `camera`.
fn laid(scene: &Scene, camera: &Camera, overlays: &OverlayList, asked: MarksAsked) -> Vec<LaidMark> {
    let palette = qymcad_scheme::dark();
    lay_overlays(&LayAsk { overlays, scene, camera, palette: &palette, px_per_point: 1.0, marks: asked }).marks
}

/// The sizes of a mark, points but the cover.
#[derive(Clone, Copy, Debug, Default)]
struct Sizes {
    width: f64,
    /// The length of a dash; 0 for a solid line.
    dash: f64,
    /// Where the piece starts in the dashes of its line.
    start: f64,
    /// The radius of a ring; 0 for any other mark.
    radius: f64,
    cover: f64,
}

impl Sizes {
    /// The largest difference from `other`.
    fn apart(self, other: Sizes) -> f64 {
        let Sizes { width, dash, start, radius, cover } = self;
        let steps = [width - other.width, dash - other.dash, start - other.start, radius - other.radius];
        steps.into_iter().chain([cover - other.cover]).map(f64::abs).fold(0.0, f64::max)
    }
}

/// A mark in numbers: where it lands, then what it looks like.
#[derive(Debug)]
struct InNumbers {
    places: Vec<ScreenPoint>,
    sizes: Sizes,
    colour: qymcad_math::Rgb,
}

impl InNumbers {
    /// The mark `mark` in numbers; none for a fill and a caption, which the drawing has not.
    fn of(mark: &LaidMark) -> Option<InNumbers> {
        match mark {
            LaidMark::Line(line) => {
                let plain = Sizes { width: line.width, cover: f64::from(line.cover), ..Sizes::default() };
                let sizes = match line.dash {
                    MarkDash::Solid => plain,
                    MarkDash::Dashed { length, start } => Sizes { dash: length, start, ..plain },
                };
                Some(InNumbers { places: vec![line.from.at, line.to.at], sizes, colour: line.colour })
            }
            LaidMark::Disc(disc) => {
                let whole = Sizes { width: 2.0 * disc.radius, cover: 1.0, ..Sizes::default() };
                let sizes = match disc.shape {
                    DiscShape::Filled => whole,
                    DiscShape::Ring { width } => Sizes { width, radius: disc.radius, ..whole },
                };
                Some(InNumbers { places: vec![disc.centre, disc.centre], sizes, colour: disc.colour })
            }
            LaidMark::Fill(_) | LaidMark::Text(_) => None,
        }
    }

    /// How far the numbers stand from those of `other`; endless for another colour or another count of places.
    fn apart(&self, other: &InNumbers) -> f64 {
        if self.colour != other.colour || self.places.len() != other.places.len() {
            return f64::INFINITY;
        }
        let places = self.places.iter().zip(&other.places).map(|(a, b)| a.distance(*b));
        places.fold(self.sizes.apart(other.sizes), f64::max)
    }
}

/// The marks of `marks` in numbers.
fn numbers(marks: &[LaidMark]) -> Vec<InNumbers> {
    marks.iter().filter_map(InNumbers::of).collect()
}

/// Marks held against those they should be.
struct Against<'a> {
    want: &'a [InNumbers],
    got: &'a [InNumbers],
}

/// The farthest a mark got stands from the one wanted in its place; endless for another count.
fn farthest(marks: &Against<'_>) -> f64 {
    let Against { want, got } = *marks;
    if want.len() != got.len() {
        return f64::INFINITY;
    }
    want.iter().zip(got).map(|(a, b)| a.apart(b)).fold(0.0, f64::max)
}

/// The list `marks` kept, drawn placed by `by`, alone in a display list.
fn kept(marks: OverlayList, by: Placement) -> OverlayList {
    OverlayList { items: vec![Overlay::Kept(KeptList::new(Arc::new(marks), by))] }
}

#[test]
fn a_kept_list_drawn_moved_or_turned_lands_where_its_marks_moved_or_turned_land() {
    let scene = scene_of_laid(&[]);
    let about_z = Rotation3::about(Unit3::Z, Angle::degrees(37.0));
    let tilted = Rotation3::about(Unit3::X, Angle::degrees(-20.0)).after(about_z);
    let turned = [about_z, tilted].map(|rotation| Placement { rotation, shift: SHIFT });
    for camera in views() {
        for by in [BY].into_iter().chain(turned) {
            let asked = MarksAsked::All;
            let want = numbers(&laid(&scene, &camera, &drawing(by), asked));
            assert!(!want.is_empty(), "GUARD: {asked:?} has marks");
            let got = numbers(&laid(&scene, &camera, &kept(drawing(Placement::IDENTITY), by), asked));
            let far = farthest(&Against { want: &want, got: &got });
            assert!(far < SAME, "{:?}, {asked:?}: a mark stands {far} off", camera.projection);
            let still =
                numbers(&laid(&scene, &camera, &kept(drawing(Placement::IDENTITY), Placement::IDENTITY), asked));
            assert!(farthest(&Against { want: &want, got: &still }) > 1.0, "GUARD: the move is seen");
        }
    }
}

/// THE CARD AND THE WINDOW SHARE THE MARKS OF A KEPT LIST WITH NONE LOST AND NONE TWICE: the marks a card draws from
/// the pieces of the model and the marks the window is asked for beside a card are together the marks over everything.
#[test]
fn the_pieces_of_a_card_are_the_marks_the_window_leaves_to_it() {
    let scene = scene_of_laid(&[]);
    let palette = qymcad_scheme::dark();
    for camera in views() {
        let marks = drawing(BY);
        let list = kept(marks.clone(), Placement::IDENTITY);
        let depths = [(MarksAsked::OnTop, OverDepth::OnTop), (MarksAsked::Hidden, OverDepth::Hidden)];
        for (asked, over) in depths {
            let beside = laid(&scene, &camera, &list, asked);
            assert!(beside.is_empty(), "{:?}: what the card holds is laid again: {beside:?}", camera.projection);
            let on_top = numbers(&laid(&scene, &camera, &marks, asked));
            assert!(!on_top.is_empty(), "GUARD: {asked:?} has marks");
            let ask = ModelAsk { marks: &marks.items, scene: &scene, palette: &palette, sag: Length::mm(0.01), over };
            let end = |end: ModelEnd| camera.project(end.at).screen.moved(end.shift);
            let in_numbers = |piece: &ModelPiece| {
                let plain = Sizes { width: piece.width, cover: f64::from(piece.cover), ..Sizes::default() };
                let sizes = match piece.look {
                    PieceLook::Solid => plain,
                    PieceLook::Dashed { length, .. } => Sizes { dash: length, ..plain },
                    PieceLook::Ring { radius } => Sizes { radius, ..plain },
                };
                InNumbers { places: vec![end(piece.from), end(piece.to)], sizes, colour: piece.colour }
            };
            let mut pieces: Vec<InNumbers> = Vec::new();
            model_pieces(&ask, &mut |piece| pieces.push(in_numbers(&piece)));
            // where a dash starts is told in millimetres to the card and in points to the layout: the picture of a card
            // against the processor's holds it (`qymcad-harness` `tests/graphics.rs`)
            let without_start: Vec<InNumbers> = on_top
                .into_iter()
                .map(|mark| InNumbers { sizes: Sizes { start: 0.0, ..mark.sizes }, ..mark })
                .collect();
            let far = farthest(&Against { want: &without_start, got: &pieces });
            assert!(far < SAME, "{:?}: a piece of the card stands {far} off the mark of the layout", camera.projection);
        }
    }
}

/// A MARK OF THE WINDOW STAYS UNDER THE KEPT LISTS AFTER IT: beside a card the window paints over its picture, so of a
/// list - a kept list, the fill of a preview, a kept list again - the card draws the first alone and the window is
/// asked for the fill and the second, in their order.
#[test]
fn a_kept_list_after_a_mark_of_the_window_is_painted_by_the_window_over_it() {
    let scene = scene_of_laid(&[]);
    let fill = Overlay::Triangles {
        space: Space::World,
        triangles: Arc::from([qymcad_mesh::Triangle3 {
            corners: [(0.0, 0.0), (9.0, 0.0), (0.0, 9.0)].map(|(x, y)| Point3 { x, y, z: 3.0 }),
        }]),
        role: OverlayRole::Add,
        cover: qymcad_raster::Cover::Tinted,
        depth: OverDepth::OnTop,
    };
    let [first, second] =
        [Placement::IDENTITY, BY].map(|by| Overlay::Kept(KeptList::new(Arc::new(drawing(by)), Placement::IDENTITY)));
    let list = OverlayList { items: vec![first, fill.clone(), second] };
    let held: Vec<HeldOf> = list.held_lists().map(|held| held.of).collect();
    assert_eq!(held, [HeldOf::Whole, HeldOf::HiddenAlone], "what the card draws of the lists");
    let [camera, _] = views();
    let beside = laid(&scene, &camera, &list, MarksAsked::OnTop);
    // laid with no kept list, the same marks are all the window's
    let mut plain = OverlayList { items: vec![fill] };
    plain.items.extend(drawing(BY).items);
    let want = laid(&scene, &camera, &plain, MarksAsked::OnTop);
    assert!(want.len() > 5, "GUARD: the window has marks of its own");
    assert_eq!(beside, want, "the marks of the window, in their order");
}

/// WHAT STANDS INSIDE A MARK OF A KEPT LIST IS LAID BY THE WINDOW: a card holds the lines and the glyphs of the list
/// itself, not those of a layout or of a list within it, so beside a card the window lays each of those once.
#[test]
fn the_marks_within_a_mark_of_a_kept_list_are_laid_by_the_window() {
    /// A layout of the marks of a drawing.
    #[derive(Debug)]
    struct Group;
    impl qymcad_raster::DrawLayout for Group {
        fn marks(&self) -> Vec<Overlay> {
            drawing(BY).items
        }
    }
    let scene = scene_of_laid(&[]);
    let [camera, _] = views();
    let rows = [
        ("a layout", Overlay::Layout { layout: Arc::new(Group) }),
        ("a kept list", Overlay::standing(&Arc::new(drawing(BY)))),
    ];
    for (what, inside) in rows {
        let list = kept(OverlayList { items: vec![inside] }, Placement::IDENTITY);
        for asked in [MarksAsked::OnTop, MarksAsked::Hidden] {
            let want = laid(&scene, &camera, &drawing(BY), asked);
            assert!(!want.is_empty(), "GUARD: {asked:?} has marks");
            assert_eq!(laid(&scene, &camera, &list, asked), want, "{asked:?} of {what} within a kept list");
        }
    }
}
