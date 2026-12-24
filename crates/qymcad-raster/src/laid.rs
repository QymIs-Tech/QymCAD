//! THE OVERLAYS LAID OUT: every item of a display list placed by the camera into marks in logical points of the
//! screen, in the colour its meaning has. The one job owned here: [`lay_overlays`], the one layout of the overlays the
//! processor's raster, the graphics card and the window's painter all draw from, so no painter projects a point,
//! follows a layout, clips at the near plane or picks a colour itself.
//!
//! A mark keeps whether a body in front hides it ([`OverDepth`]); a mark in the model carries the camera's reversed
//! depth number at each end, so a painter with a depth buffer tests it, and a painter without one draws it over.

use std::borrow::Cow;

use qymcad_doc::{ContourRec, Id};
use qymcad_math::work::{WorkKind, did};
use qymcad_math::{Angle, Frame3, Placement, Point3, Rgb};
use qymcad_mesh::Triangle3;
use qymcad_phrase::Phrase;
use qymcad_scene::{DrawnPiece, Scene, SceneSketch};
use qymcad_scheme::Palette;
use qymcad_view::{Camera, Facing, ScreenPoint, ScreenVec};

use crate::grid::PixelGrid;
use crate::light::{LineInk, line_ink, role_colour};
use crate::lit::{FacesOf, lit_by_paint};
use crate::overlay::Ball;
use crate::prepare::{Lifted, Projector};
use crate::{
    Anchor, Cover, Dash, GlyphPiece, KeptList, OverDepth, Overlay, OverlayList, OverlayRole, RegionFill, SmoothLine,
    Space, Stroke,
};

/// A layout may hand over marks that are layouts again; past this depth they are not followed, so a layout that
/// names itself cannot hang the frame.
pub(crate) const LAYOUT_DEPTH: u32 = 4;
/// The share of a pixel the fill of a profile picked covers: 110 of 255, so the lines drawn over it still read.
const PROFILE_COVER: f32 = 110.0 / 255.0;
/// The share of a pixel the fill of the region under the pointer covers: 90 of 255, lighter than a profile picked.
const UNDER_POINTER_COVER: f32 = 90.0 / 255.0;

/// What the overlays are laid out for.
#[derive(Clone, Copy)]
pub struct LayAsk<'a> {
    /// The display list.
    pub overlays: &'a OverlayList,
    /// The scene: where an item stands, the triangles of its faces.
    pub scene: &'a Scene,
    /// The camera: the projection, the near plane and the depth.
    pub camera: &'a Camera,
    /// The colours of the meanings.
    pub palette: &'a Palette,
    /// Pixels per logical point of the picture the marks land in: a line in the model is lifted towards the eye by a
    /// number of pixels ([`crate::LineNumbers::lift_px`]), so its depth depends on the size of a pixel.
    pub px_per_point: f64,
    /// Which marks are laid.
    pub marks: MarksAsked,
}

/// WHICH MARKS A PAINTER ASKS FOR: the marks it does not paint are not projected for it. The window paints over a
/// picture that holds the marks a body may hide, and laid them a second time each frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MarksAsked {
    /// Every mark.
    All,
    /// Those drawn over everything and the captions, but those the card holds: the marks of a kept list it draws from
    /// its buffer ([`Overlay::held_by_card`]) and the regions filled under one ([`MarksAsked::UnderKept`]).
    OnTop,
    /// THE FILLS OF REGIONS THAT COME BEFORE A KEPT LIST, whose lines lie over them: the card draws the lines, so it
    /// draws what lies under them too.
    UnderKept,
    /// Those a body may hide, but the lines of a kept list the card holds: the window paints the rest over the picture.
    Hidden,
    /// The captions alone: the picture holds the rest.
    Captions,
}

impl MarksAsked {
    /// Whether a mark of `depth` that is no caption is laid.
    fn lays(self, depth: OverDepth) -> bool {
        match self {
            MarksAsked::All => true,
            MarksAsked::OnTop | MarksAsked::UnderKept => depth == OverDepth::OnTop,
            MarksAsked::Hidden => depth == OverDepth::Hidden,
            MarksAsked::Captions => false,
        }
    }

    /// Whether the marks of `overlay` are laid; a layout is gone into, its marks asked one by one.
    fn wants(self, overlay: &Overlay) -> bool {
        match overlay {
            Overlay::Lines { stroke, .. } | Overlay::Curves { stroke, .. } => self.lays(stroke.depth),
            Overlay::Triangles { depth, .. } => self.lays(*depth),
            Overlay::Faces { .. } => self.lays(OverDepth::Hidden),
            Overlay::ScreenLines { .. } | Overlay::Region { .. } | Overlay::Glyph { .. } => self.lays(OverDepth::OnTop),
            Overlay::Text { .. } => self.lays_captions(),
            Overlay::Layout { .. } | Overlay::Kept(_) => true,
        }
    }

    /// Whether a caption is laid.
    fn lays_captions(self) -> bool {
        match self {
            MarksAsked::All | MarksAsked::OnTop | MarksAsked::Captions => true,
            MarksAsked::Hidden | MarksAsked::UnderKept => false,
        }
    }

    /// Whether `overlay` is laid at the place `at`: the card's part of the marks, and the window's.
    fn takes(self, overlay: &Overlay, at: Place) -> bool {
        let under = at.held == HeldPart::ListsAndFills && matches!(overlay, Overlay::Region { .. });
        match self {
            MarksAsked::OnTop => {
                !under && (at.held == HeldPart::Nothing || overlay.held_by_card() != Some(OverDepth::OnTop))
            }
            MarksAsked::UnderKept => under || matches!(overlay, Overlay::Kept(_)),
            MarksAsked::Hidden => at.of == ListOf::Frame || overlay.held_by_card() != Some(OverDepth::Hidden),
            MarksAsked::All | MarksAsked::Captions => true,
        }
    }
}

/// What a card draws of an overlay at a place of a display list ([`OverlayList::held_to`]).
#[derive(Clone, Copy, PartialEq, Eq)]
enum HeldPart {
    /// Nothing over everything: the window paints it.
    Nothing,
    /// The marks of the last kept list it draws.
    Lists,
    /// The marks of a kept list, and the fills of regions: a kept list comes after.
    ListsAndFills,
}

/// Where an overlay being laid stands.
#[derive(Clone, Copy)]
struct Place {
    /// What a card draws over everything of the overlay of the display list it is, or is in.
    held: HeldPart,
    of: ListOf,
}

/// The list an overlay is of.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ListOf {
    /// The display list of the frame, or a layout in it.
    Frame,
    /// A kept list of the frame, held by the card.
    Kept,
}

/// The marks of a display list, in its order, and how many of its overlays laid something.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LaidOverlays {
    /// The marks, the first drawn first.
    pub marks: Vec<LaidMark>,
    /// How many overlays of the list laid at least one mark: an item not shown or a point behind the eye lays none.
    pub drawn: u32,
}

/// One mark of the overlays, in logical points of the screen.
#[derive(Clone, Debug, PartialEq)]
pub enum LaidMark {
    /// A straight piece of a line.
    Line(MarkLine),
    /// A filled triangle: a piece of the fill of a face, or of a glyph.
    Fill(MarkFill),
    /// A disc or a ring of a glyph, over everything.
    Disc(MarkDisc),
    /// A caption, over everything, lettered by its painter.
    Text(MarkText),
}

impl LaidMark {
    /// Whether a body standing in front hides the mark.
    #[must_use]
    pub fn depth(&self) -> OverDepth {
        match self {
            LaidMark::Line(line) => line.depth,
            LaidMark::Fill(fill) => fill.depth,
            LaidMark::Disc(_) | LaidMark::Text(_) => OverDepth::OnTop,
        }
    }
}

/// A point of a mark: where it lands on the screen and the camera's reversed depth number there (nearer larger; a
/// line's lifted towards the eye, see [`LayAsk::px_per_point`]); 0 for a mark of the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MarkPoint {
    /// Where it lands, logical points.
    pub at: ScreenPoint,
    /// The reversed depth number.
    pub depth: f32,
}

/// A straight piece of a line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MarkLine {
    /// Where it starts.
    pub from: MarkPoint,
    /// Where it ends.
    pub to: MarkPoint,
    /// Its colour.
    pub colour: Rgb,
    /// How much of a pixel it covers, 0..1: below one for a line of the grid of a sheet alone.
    pub cover: f32,
    /// Its width, logical points.
    pub width: f64,
    /// Solid, or where the piece stands in the dashes of its polyline.
    pub dash: MarkDash,
    /// Whether a body in front hides it.
    pub depth: OverDepth,
}

/// Where a straight piece stands in the dashes of its polyline.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MarkDash {
    /// No dashes.
    Solid,
    /// Dashes and gaps of `length` points, the first dash at the start of the polyline; the piece starts `start` points
    /// along it.
    Dashed {
        /// The length of a dash and of a gap, logical points.
        length: f64,
        /// How far along the polyline the piece starts, logical points.
        start: f64,
    },
}

/// A filled triangle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MarkFill {
    /// The corners; either winding.
    pub corners: [MarkPoint; 3],
    /// The colour.
    pub colour: Rgb,
    /// How much of a pixel it covers, 0..1: a tinted fill lets the face's own light through.
    pub cover: f32,
    /// Whether a body in front hides it: a fill of a face is hidden where another body stands before the face.
    pub depth: OverDepth,
}

/// Whether a round mark is filled or a ring.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DiscShape {
    /// Filled.
    Filled,
    /// A ring of this width, logical points.
    Ring {
        /// The width, logical points.
        width: f64,
    },
}

/// A disc or a ring.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MarkDisc {
    /// The centre.
    pub centre: ScreenPoint,
    /// The radius, logical points.
    pub radius: f64,
    /// Filled or a ring.
    pub shape: DiscShape,
    /// The colour.
    pub colour: Rgb,
}

/// A caption centred on a point.
#[derive(Clone, Debug, PartialEq)]
pub struct MarkText {
    /// Where its middle stands.
    pub centre: ScreenPoint,
    /// What it says; the painter finds the words.
    pub phrase: Phrase,
    /// What it means: the painter may choose its weight by it.
    pub role: OverlayRole,
    /// Its colour.
    pub colour: Rgb,
    /// Its turn about its middle, positive clockwise as seen ([`Overlay::Text`]).
    pub turn: Angle,
    /// How it is lettered, and whether `centre` is its middle or, for a person's words, their bottom left corner.
    pub lettered: crate::Lettered,
}

/// The work of one layout.
#[derive(Clone, Copy)]
struct Work<'a> {
    ask: &'a LayAsk<'a>,
    projector: Projector<'a>,
    /// Where the overlay being laid stands.
    at: Place,
}

impl<'a> Work<'a> {
    /// The work of the marks inside a mark: those of a layout or a list within a kept list are no pieces of the card,
    /// so the window lays every one.
    fn nested(self) -> Work<'a> {
        let at = match self.at.of {
            ListOf::Kept => Place { held: HeldPart::Nothing, of: ListOf::Frame },
            ListOf::Frame => self.at,
        };
        Work { at, ..self }
    }
}

/// THE LAYOUT OF THE OVERLAYS: every item of `ask.overlays` placed by the camera, in its order. A polyline in the model
/// (in the world, on an item, on a plane, on the sheet of a sketch the scene shows) is cut at the near plane and laid
/// piece by piece, its dashes running on along it; a fill of faces lays the item's own triangles of those faces that
/// face the eye and stand in front of it; a fill of a region lays the triangles of the region of its contour on the
/// sketch's plane, over everything; a glyph lays its pieces about its anchor; a layout lays its own marks (followed
/// four deep). An item or a sketch the scene does not show, and an anchor behind the eye, lay nothing.
#[must_use]
pub fn lay_overlays(ask: &LayAsk<'_>) -> LaidOverlays {
    let ppp = ask.px_per_point.max(f64::MIN_POSITIVE);
    let at = Place { held: HeldPart::Nothing, of: ListOf::Frame };
    let work = Work { ask, projector: Projector::new(ask.camera, PixelGrid::even(ppp)), at };
    let mut laid = LaidOverlays::default();
    let held_to = ask.overlays.held_to();
    for (at, overlay) in ask.overlays.items.iter().enumerate() {
        let held = match at.saturating_add(1).cmp(&held_to) {
            std::cmp::Ordering::Less => HeldPart::ListsAndFills,
            std::cmp::Ordering::Equal => HeldPart::Lists,
            std::cmp::Ordering::Greater => HeldPart::Nothing,
        };
        lay(&Work { at: Place { held, of: ListOf::Frame }, ..work }, overlay, 0, &mut laid);
    }
    did(WorkKind::MarkLaid, laid.marks.len());
    laid
}

/// How triangles of no item are filled: the frame of their corners, what the fill means, how much shows through.
#[derive(Clone, Copy)]
struct TrianglesLook {
    space: Space,
    role: OverlayRole,
    cover: Cover,
    depth: OverDepth,
}

/// The fills of triangles of no item ([`Overlay::Triangles`]), in the frame of `look.space`.
fn fill_triangles(work: &Work<'_>, triangles: &[Triangle3], look: TrianglesLook, marks: &mut Vec<LaidMark>) {
    let fill =
        Fill { colour: role_colour(look.role, work.ask.palette), cover: Cover::share(look.cover), depth: look.depth };
    let Some(carrier) = Carrier::of(work.ask.scene, look.space) else { return };
    if look.space != Space::World {
        did(WorkKind::PointCarried, 3 * triangles.len());
    }
    for triangle in triangles {
        fill_one(work, Triangle3 { corners: triangle.corners.map(|p| carrier.point(p)) }, fill, marks);
    }
}

/// The colour and the cover of a fill.
#[derive(Clone, Copy)]
struct Fill {
    colour: Rgb,
    cover: f32,
    depth: OverDepth,
}

/// THE FILL OF ONE TRIANGLE OVER THE MODEL: laid when it faces the eye and stands wholly in front of it, behind what
/// the model hides - what a fill of the faces of an item and a fill of triangles of no item both lay.
fn fill_one(work: &Work<'_>, triangle: Triangle3, fill: Fill, marks: &mut Vec<LaidMark>) {
    let lens = &work.projector.lens;
    if lens.facing_triangle(triangle) == Facing::Back || !triangle.corners.iter().all(|c| work.projector.in_front(*c)) {
        return;
    }
    let corner = |p: Point3| {
        let projected = lens.project(p);
        MarkPoint { at: projected.screen, depth: lens.depth_ndc(projected.depth) }
    };
    let corners = triangle.corners.map(corner);
    marks.push(LaidMark::Fill(MarkFill { corners, colour: fill.colour, cover: fill.cover, depth: fill.depth }));
}

/// The marks of one overlay, appended, and the overlay counted as drawn when it laid any.
fn lay(work: &Work<'_>, overlay: &Overlay, depth: u32, laid: &mut LaidOverlays) {
    let before = laid.marks.len();
    if lay_marks(work, overlay, depth, laid) == Counted::ByItsMarks && laid.marks.len() > before {
        laid.drawn = laid.drawn.saturating_add(1);
    }
}

/// How an overlay is counted as drawn.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Counted {
    /// By the marks it laid.
    ByItsMarks,
    /// A layout, whose marks are each an overlay counted by itself.
    ByEachMark,
}

/// How a line of the model is drawn.
#[derive(Clone, Copy)]
struct LineLook {
    ink: LineInk,
    stroke: Stroke,
}

/// The marks of the line through `points` given in `space`; none where the scene does not show what the space is of.
fn model_line(work: &Work<'_>, space: Space, points: &[Point3], look: LineLook, marks: &mut Vec<LaidMark>) {
    if let Some(world) = placed(work.ask.scene, space, points) {
        let pen = Pen { ink: look.ink, width: look.stroke.width, dash: look.stroke.dash };
        world_lines(work, &world, pen, look.stroke.depth, marks);
    }
}

/// The marks of a line with curves in it, each curve laid for the scale of the camera; none where the scene does not
/// show what the space is of. A solid line lays the curves on the screen alone; the dashes of a broken one run on
/// through every curve, so it is laid whole.
fn smooth_line(work: &Work<'_>, space: Space, line: &SmoothLine, look: LineLook, marks: &mut Vec<LaidMark>) {
    let camera = work.ask.camera;
    let Some(carrier) = Carrier::of(work.ask.scene, space) else { return };
    let sag = qymcad_math::tol::sag_on_screen(camera.scale.px_per_mm);
    match look.stroke.dash {
        Dash::Solid => {
            let seen = |ball: Ball| Ball { centre: carrier.point(ball.centre), ..ball }.on_screen(camera);
            for points in line.laid(sag, &seen) {
                model_line(work, space, &points, look, marks);
            }
        }
        Dash::Dashed { .. } => {
            let points = line.laid(sag, &|_| true).concat();
            model_line(work, space, &points, look, marks);
        }
    }
}

/// The marks of one overlay, by its kind.
fn lay_marks(work: &Work<'_>, overlay: &Overlay, depth: u32, laid: &mut LaidOverlays) -> Counted {
    if !work.ask.marks.wants(overlay) || !work.ask.marks.takes(overlay, work.at) {
        return Counted::ByItsMarks;
    }
    let palette = work.ask.palette;
    match overlay {
        Overlay::Lines { space, points, role, stroke } => {
            let look = LineLook { ink: line_ink(*role, palette), stroke: *stroke };
            model_line(work, *space, points, look, &mut laid.marks);
        }
        Overlay::Curves { space, line, role, stroke } => {
            let look = LineLook { ink: line_ink(*role, palette), stroke: *stroke };
            smooth_line(work, *space, line, look, &mut laid.marks);
        }
        Overlay::ScreenLines { points, role, stroke } => {
            let pen = Pen { ink: line_ink(*role, palette), width: stroke.width, dash: stroke.dash };
            screen_lines(points, pen, &mut laid.marks);
        }
        Overlay::Faces { item, faces, role, cover } => {
            let fill =
                Fill { colour: role_colour(*role, palette), cover: Cover::share(*cover), depth: OverDepth::Hidden };
            fill_faces(work, Shaded { item: *item, faces, fill }, &mut laid.marks);
        }
        Overlay::Triangles { space, triangles, role, cover, depth } => {
            let look = TrianglesLook { space: *space, role: *role, cover: *cover, depth: *depth };
            fill_triangles(work, triangles, look, &mut laid.marks);
        }
        Overlay::Region { sketch, contour, fill } => {
            if let Some(shown) = work.ask.scene.sketch(*sketch) {
                fill_region(work, FilledRegion { shown, contour: *contour, fill: *fill }, &mut laid.marks);
            }
        }
        Overlay::Glyph { at, glyph, role } => {
            if let Some(centre) = anchored(work, *at) {
                let colour = role_colour(*role, palette);
                for piece in &glyph.pieces {
                    glyph_piece(centre, piece, colour, &mut laid.marks);
                }
            }
        }
        Overlay::Text { at, phrase, role, turn, lettered } => {
            if let Some(centre) = anchored(work, *at) {
                let colour = role_colour(*role, palette);
                let text =
                    MarkText { centre, phrase: phrase.clone(), role: *role, colour, turn: *turn, lettered: *lettered };
                laid.marks.push(LaidMark::Text(text));
            }
        }
        Overlay::Layout { layout } => {
            if depth < LAYOUT_DEPTH {
                let nested = work.nested();
                for mark in layout.marks() {
                    lay(&nested, &mark, depth + 1, laid);
                }
            }
            return Counted::ByEachMark;
        }
        Overlay::Kept(kept) => {
            if depth < LAYOUT_DEPTH {
                lay_kept(work, kept, depth, laid);
            }
            return Counted::ByEachMark;
        }
    }
    Counted::ByItsMarks
}

/// The marks of a kept list drawn placed: laid by the camera placed the other way, so each lands where it would with
/// the marks themselves moved; those the card draws from its buffer left to it.
fn lay_kept(work: &Work<'_>, kept: &KeptList, depth: u32, laid: &mut LaidOverlays) {
    let camera = work.ask.camera.on_placed(kept.by());
    let ask = LayAsk { camera: &camera, ..*work.ask };
    let at = if depth == 0 { Place { of: ListOf::Kept, ..work.at } } else { work.nested().at };
    let moved = Work { ask: &ask, projector: Projector::new(&camera, work.projector.grid), at };
    for mark in &kept.marks().items {
        lay(&moved, mark, depth + 1, laid);
    }
}

/// Faces of an item shaded: the item, the faces, and the fill they take.
#[derive(Clone, Copy)]
struct Shaded<'a> {
    item: qymcad_doc::ItemRef,
    faces: &'a [qymcad_doc::NameId],
    fill: Fill,
}

/// The triangles of the faces of an item shown, filled; none for a heavy body filled whole, lit by its paint
/// ([`crate::light_whole`]).
fn fill_faces(work: &Work<'_>, shaded: Shaded<'_>, marks: &mut Vec<LaidMark>) {
    let Shaded { item, faces, fill } = shaded;
    if lit_by_paint(work.ask.scene, FacesOf { item, faces }) {
        return;
    }
    if let Some(shown) = work.ask.scene.item(item) {
        // the names asked by a set: a rounding of a grid lights thousands of faces at once, and each triangle of the
        // body is read against them
        let faces: std::collections::BTreeSet<qymcad_doc::NameId> = faces.iter().copied().collect();
        if work.ask.scene.section().is_some() {
            // cut by the section the triangles are pieces, no more in the order of the mesh
            did(WorkKind::TriangleSought, shown.own_triangles().len());
            for t in shown.triangles().filter(|t| t.face.is_some_and(|f| faces.contains(&f))) {
                fill_one(work, t.corners, fill, marks);
            }
            return;
        }
        // whole, the triangles stand as the mesh numbers them: those of the faces alone are read
        for named in shown.built().faces().iter().filter(|named| faces.contains(&named.name)) {
            did(WorkKind::TriangleSought, named.face.triangles().len());
            let own = named.face.triangles().iter().filter_map(|at| usize::try_from(at.get()).ok());
            let own = own.filter_map(|at| shown.own_triangles().get(at)).filter(|t| t.face == Some(named.name));
            for t in own {
                fill_one(work, t.corners.moved(shown.world()), fill, marks);
            }
        }
    }
}

/// A region of a sketch shown and how it is filled.
#[derive(Clone, Copy)]
struct FilledRegion<'a> {
    shown: &'a SceneSketch,
    contour: Id<ContourRec>,
    fill: RegionFill,
}

/// The triangles of a region of a sketch ([`SceneSketch::region`]) in front of the camera, filled on top.
fn fill_region(work: &Work<'_>, region: FilledRegion<'_>, marks: &mut Vec<LaidMark>) {
    let FilledRegion { shown, contour, fill } = region;
    let look = region_look(fill);
    let colour = role_colour(look.role, work.ask.palette);
    let camera = work.ask.camera;
    let sag = qymcad_math::tol::sag_on_screen(camera.scale.px_per_mm);
    for piece in shown.region(contour, sag).iter() {
        let lifted = piece.corners.map(|corner| shown.lift(corner));
        if !lifted.iter().all(|c| work.projector.in_front(*c)) {
            continue;
        }
        let corner = |p: Point3| {
            let projected = work.projector.lens.project(p);
            MarkPoint { at: projected.screen, depth: work.projector.lens.depth_ndc(projected.depth) }
        };
        let corners = lifted.map(corner);
        marks.push(LaidMark::Fill(MarkFill { corners, colour, cover: look.cover, depth: OverDepth::OnTop }));
    }
}

/// How the fill of a region is drawn.
struct RegionLook {
    role: OverlayRole,
    cover: f32,
}

/// THE LOOK OF A FILL OF A REGION: a profile picked in the colour of a profile at 110 of 255, the region a click would
/// take in the colour of a contour under the pointer at 90 of 255, as the sketcher filled them.
fn region_look(fill: RegionFill) -> RegionLook {
    match fill {
        RegionFill::Profile => RegionLook { role: OverlayRole::ContourProfile, cover: PROFILE_COVER },
        RegionFill::UnderPointer => RegionLook { role: OverlayRole::ContourHover, cover: UNDER_POINTER_COVER },
    }
}

/// How a polyline is drawn.
#[derive(Clone, Copy)]
struct Pen {
    ink: LineInk,
    width: f64,
    dash: Dash,
}

/// The points of a polyline in the world: those given there as they stand, the others carried, each counted as
/// [`WorkKind::PointCarried`]; `None` for an item the scene does not show.
fn placed<'p>(scene: &Scene, space: Space, points: &'p [Point3]) -> Option<Cow<'p, [Point3]>> {
    if space == Space::World {
        return Some(Cow::Borrowed(points));
    }
    let carrier = Carrier::of(scene, space)?;
    did(WorkKind::PointCarried, points.len());
    Some(Cow::Owned(points.iter().map(|p| carrier.point(*p)).collect()))
}

/// How points given in a space are carried to the world.
pub(crate) enum Carrier {
    /// They are given there.
    AsGiven,
    /// With the item they are given in.
    ByItem(Placement),
    /// `x`, `y` along the axes of a plane, `z` along its normal.
    OnSheet(Frame3),
}

impl Carrier {
    /// The carrier of `space`; `None` for an item or a sketch the scene does not show.
    pub(crate) fn of(scene: &Scene, space: Space) -> Option<Carrier> {
        Some(match space {
            Space::World => Carrier::AsGiven,
            Space::Item(item) => Carrier::ByItem(scene.item(item)?.world()),
            Space::Sheet(frame) => Carrier::OnSheet(frame),
            Space::Sketch(sketch) => Carrier::OnSheet(scene.sketch(sketch)?.frame),
        })
    }

    /// Where `p` stands in the world.
    pub(crate) fn point(&self, p: Point3) -> Point3 {
        match self {
            Carrier::AsGiven => p,
            Carrier::ByItem(world) => world.point(p),
            Carrier::OnSheet(frame) => frame.lift(p.flat()) + frame.normal().get() * p.z,
        }
    }
}

/// Where a piece starting `along` points into its polyline stands in the dashes.
fn dash_at(dash: Dash, along: f64) -> MarkDash {
    match dash {
        Dash::Solid => MarkDash::Solid,
        Dash::Dashed { length } => MarkDash::Dashed { length, start: along },
    }
}

/// The end of the piece of a line laid last.
#[derive(Clone, Copy)]
struct Ended {
    at: Point3,
    lifted: Lifted,
}

/// A polyline in the world as pieces of lines on the screen, cut at the near plane, the dashes running on along it.
fn world_lines(work: &Work<'_>, points: &[Point3], pen: Pen, depth: OverDepth, out: &mut Vec<LaidMark>) {
    let mut along = 0.0_f64;
    // the end of a piece is where the next begins: projected once
    let mut ended: Option<Ended> = None;
    let lifted = |at: Point3| {
        did(WorkKind::PointProjected, 1);
        Ended { at, lifted: work.projector.lifted(at) }
    };
    for pair in points.windows(2) {
        let (Some(from), Some(to)) = (pair.first(), pair.get(1)) else { continue };
        let Some(kept) = work.projector.clip_segment(DrawnPiece { from: *from, to: *to }) else { continue };
        let a = ended.filter(|last| last.at == kept.from).unwrap_or_else(|| lifted(kept.from)).lifted;
        let end = lifted(kept.to);
        ended = Some(end);
        let b = end.lifted;
        out.push(LaidMark::Line(MarkLine {
            from: MarkPoint { at: a.screen, depth: a.z },
            to: MarkPoint { at: b.screen, depth: b.z },
            colour: pen.ink.colour,
            cover: pen.ink.cover,
            width: pen.width,
            dash: dash_at(pen.dash, along),
            depth,
        }));
        along += a.screen.distance(b.screen);
    }
}

/// A polyline on the screen as pieces of lines over everything.
fn screen_lines(points: &[ScreenPoint], pen: Pen, out: &mut Vec<LaidMark>) {
    let mut along = 0.0_f64;
    for pair in points.windows(2) {
        let (Some(from), Some(to)) = (pair.first(), pair.get(1)) else { continue };
        out.push(LaidMark::Line(MarkLine {
            from: MarkPoint { at: *from, depth: 0.0 },
            to: MarkPoint { at: *to, depth: 0.0 },
            colour: pen.ink.colour,
            cover: pen.ink.cover,
            width: pen.width,
            dash: dash_at(pen.dash, along),
            depth: OverDepth::OnTop,
        }));
        along += from.distance(*to);
    }
}

/// Where an anchor lands on the screen; `None` behind the eye or on an item not shown.
fn anchored(work: &Work<'_>, at: Anchor) -> Option<ScreenPoint> {
    let projector = &work.projector;
    let shifted =
        |p: Point3, shift: ScreenVec| projector.in_front(p).then(|| projector.lens.project(p).screen.moved(shift));
    match at {
        Anchor::World { at, shift } => shifted(at, shift),
        Anchor::Item { item, at, shift } => shifted(work.ask.scene.item(item)?.world().point(at), shift),
        Anchor::Sketch { sketch, at, shift } => shifted(work.ask.scene.sketch(sketch)?.lift(at), shift),
        Anchor::Screen(s) => Some(s),
    }
}

/// One piece of a glyph about `centre`, over everything.
fn glyph_piece(centre: ScreenPoint, piece: &GlyphPiece, colour: Rgb, out: &mut Vec<LaidMark>) {
    let at = |v: ScreenVec| centre.moved(v);
    match piece {
        GlyphPiece::Line { points, width } => {
            let screen: Vec<ScreenPoint> = points.iter().map(|v| at(*v)).collect();
            screen_lines(&screen, Pen { ink: LineInk { colour, cover: 1.0 }, width: *width, dash: Dash::Solid }, out);
        }
        GlyphPiece::Fill { corners } => {
            let screen: Vec<MarkPoint> = corners.iter().map(|v| MarkPoint { at: at(*v), depth: 0.0 }).collect();
            for k in 1..screen.len().saturating_sub(1) {
                let (Some(a), Some(b), Some(c)) = (screen.first(), screen.get(k), screen.get(k + 1)) else { continue };
                out.push(LaidMark::Fill(MarkFill {
                    corners: [*a, *b, *c],
                    colour,
                    cover: 1.0,
                    depth: OverDepth::OnTop,
                }));
            }
        }
        GlyphPiece::Ring { centre: c, radius, width } => {
            let shape = DiscShape::Ring { width: *width };
            out.push(LaidMark::Disc(MarkDisc { centre: at(*c), radius: *radius, shape, colour }));
        }
        GlyphPiece::Disc { centre: c, radius } => {
            out.push(LaidMark::Disc(MarkDisc { centre: at(*c), radius: *radius, shape: DiscShape::Filled, colour }));
        }
    }
}
