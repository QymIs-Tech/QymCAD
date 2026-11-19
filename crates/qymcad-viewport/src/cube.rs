//! The view cube in the corner of the 3D view, the triad of axes beside it and its home button. The one job owned
//! here: draw the cube's zones from the very polygons the view's [`viewcube_zone_at`] hits, shaded by how far each
//! turns to the eye, with the captions drawn on the faces, and turn a click on a zone into the turn to its view.

use egui::epaint::Vertex;
use egui::{
    Align2, Color32, ColorImage, FontId, Mesh, Painter, Pos2, Shape, Stroke, TextureHandle, TextureOptions, Vec2,
};
use qymcad_math::{Point3, Vec3};
use qymcad_phrase::{Key, key};
use qymcad_scheme::{Lighting, Palette, Role, lit, tint};
use qymcad_settings::ViewcubeSize;
use qymcad_ui::colour;
use qymcad_view::{
    Camera, CameraChange, CubeLayout, ScreenPoint, ScreenRect, StandardView, TURN_TIME, ViewCubeZone, ZoneKind,
    viewcube_zone_at, viewcube_zones,
};
use qymcad_words::Words;

/// The width of the line round a zone, in points.
const ZONE_LINE: f32 = 1.0;
/// The share of a face's width its caption spans: 80 per cent, so the caption stands clear of the chamfers.
const CAPTION_SPAN: f64 = 0.80;
/// The height a caption is baked at: this share of the cube's half size, within `CAPTION_PX_LEAST..=CAPTION_PX_MOST`
/// pixels; 43 px on the middle cube, a picture fine enough for the face it is stretched over.
const CAPTION_PX_SHARE: f32 = 0.9;
/// See [`CAPTION_PX_SHARE`].
const CAPTION_PX_LEAST: f32 = 24.0;
/// See [`CAPTION_PX_SHARE`].
const CAPTION_PX_MOST: f32 = 96.0;
/// The light of a zone by its kind, before its turn to the eye adds to it: a face, an edge, a corner. With the turn
/// weighed by `ZONE_TURN` and divided by `ZONE_SPREAD`, the light runs from 0 (the corner turned away) to 1 (a face
/// head on).
const FACE_LIGHT: f64 = 96.0;
/// See [`FACE_LIGHT`].
const EDGE_LIGHT: f64 = 78.0;
/// See [`FACE_LIGHT`].
const CORNER_LIGHT: f64 = 66.0;
/// See [`FACE_LIGHT`].
const ZONE_TURN: f64 = 70.0;
/// See [`FACE_LIGHT`].
const ZONE_SPREAD: f64 = 169.0;
/// The rounding of the home button's corners, in points.
const HOME_ROUNDING: f32 = 4.0;
/// The height of the home button's icon, in points.
const HOME_ICON: f32 = 12.0;
/// How much of the colour of the cube's edge the home button at rest is filled with: 220 of 255.
const HOME_ALPHA: u8 = 220;
/// Where the triad's origin stands from the cube's centre, in the cube's half sizes: left and down, at its lower left
/// corner, so it reads as part of the cube and not as an icon beside it.
const TRIAD_AT: Vec2 = Vec2 { x: -1.15, y: 0.95 };
/// The length of an axis of the triad, in the cube's half sizes.
const TRIAD_LENGTH: f32 = 0.95;
/// An axis whose arrow would be shorter than this share of its length points along the sight: only a dot is drawn.
const TRIAD_END_ON: f32 = 0.12;
/// The width of an axis pointing at the eye, in points.
const TRIAD_NEAR: f32 = 3.0;
/// The width of an axis pointing away, in points.
const TRIAD_FAR: f32 = 1.8;
/// The dot of an axis seen end on, in points.
const TRIAD_DOT: f32 = 3.0;
/// The dot at the triad's origin, in points.
const TRIAD_ORIGIN: f32 = 3.2;
/// The head of an axis: its length in the cube's half sizes, at least `HEAD_LEAST` points, and its half width as a
/// share of the length.
const HEAD_LENGTH: f32 = 0.22;
/// See [`HEAD_LENGTH`].
const HEAD_LEAST: f32 = 6.0;
/// See [`HEAD_LENGTH`].
const HEAD_HALF: f32 = 0.42;
/// How far past the head an axis' letter stands, as a share of the head's length.
const LETTER_PAST: f32 = 0.75;
/// The height of an axis' letter: this share of the cube's half size, within `LETTER_LEAST..=LETTER_MOST` points.
const LETTER_SIZE: f32 = 0.30;
/// See [`LETTER_SIZE`].
const LETTER_LEAST: f32 = 11.0;
/// See [`LETTER_SIZE`].
const LETTER_MOST: f32 = 17.0;
/// An axis pointing away from the eye is drawn at half its strength.
const TRIAD_FADE: f32 = 0.5;

/// The cube of `camera`'s view at the size the settings chose, in the corner of `clear`, the part of the view no panel
/// lies over. It shows the axes of the level worked in, the ones its faces turn the view to: inside a part turned in
/// its assembly, the part's own. Reported behaviour: inside a sub-assembly turned in its assembly, the cube showed Y up
/// and Z to the left.
pub(crate) fn cube_of(camera: &Camera, clear: ScreenRect, size: ViewcubeSize) -> CubeLayout {
    CubeLayout::of(clear, camera.orbit.basis(), size)
}

/// THE CUBE OF A VIEW, where the view draws one: a 3D view draws it in the corner of `clear`, the part of the view no
/// panel lies over; a flat sheet draws none. What else stands over the view (the box of a tool) keeps off it.
#[must_use]
pub fn cube_in(view: &qymcad_view::View, clear: ScreenRect, size: ViewcubeSize) -> Option<CubeLayout> {
    match view {
        qymcad_view::View::Space(camera) => Some(cube_of(camera, clear, size)),
        qymcad_view::View::Flat(_) => None,
    }
}

/// The turn a click at `at` on the cube or its home button asks; `None` off them.
pub(crate) fn cube_click(cube: &CubeLayout, at: ScreenPoint) -> Option<CameraChange> {
    let view = if cube.home_button().contains(at) { StandardView::Home } else { viewcube_zone_at(cube, at)?.view };
    Some(CameraChange::TurnTo { view, over: TURN_TIME })
}

/// What the painting of the cube reads.
pub(crate) struct CubeAsk<'a> {
    pub(crate) painter: &'a Painter,
    pub(crate) cube: &'a CubeLayout,
    /// The size the settings chose: the small cube carries no captions, its letters would be 6 points high.
    pub(crate) size: ViewcubeSize,
    pub(crate) palette: &'a Palette,
    pub(crate) words: &'a Words,
    /// Where the pointer is, to light the zone under it.
    pub(crate) pointer: Option<ScreenPoint>,
}

/// Paints the cube, far zones first, each shaded by its kind and how far it turns to the eye and the zone under the
/// pointer lit, the captions lying on the faces, then the triad of axes and the home button.
pub(crate) fn paint_cube(ask: &CubeAsk<'_>) {
    let lit_zone = ask.pointer.and_then(|p| viewcube_zone_at(ask.cube, p));
    let mut zones: Vec<&ViewCubeZone> = viewcube_zones().iter().filter(|z| z.faces_eye(ask.cube)).collect();
    zones.sort_by(|a, b| b.depth(ask.cube).total_cmp(&a.depth(ask.cube)));
    let edge = colour(ask.palette.colour(Role::ViewcubeEdge));
    let hot = colour(ask.palette.colour(Role::Highlight));
    for zone in zones {
        let corners: Vec<Pos2> = zone.polygon.iter().map(|p| qymcad_ui::pos_of(ask.cube.project(*p).screen)).collect();
        let fill = if lit_zone.is_some_and(|l| std::ptr::eq(l, zone)) { hot } else { zone_fill(ask, zone) };
        ask.painter.add(Shape::convex_polygon(corners, fill, Stroke::new(ZONE_LINE, edge)));
        if ask.size != ViewcubeSize::Small {
            paint_caption(ask, zone);
        }
    }
    paint_triad(ask);
    paint_home(ask);
}

/// The fill of a zone at rest: the cube's face colour in the light of its kind and of its turn to the eye, the floor
/// of that light the scheme's.
fn zone_fill(ask: &CubeAsk<'_>, zone: &ViewCubeZone) -> Color32 {
    let base = match zone.kind {
        ZoneKind::Face => FACE_LIGHT,
        ZoneKind::Edge => EDGE_LIGHT,
        ZoneKind::Corner => CORNER_LIGHT,
    };
    let toward = -zone.dir.get().dot(ask.cube.basis.forward.get());
    let turn = qymcad_math::single(((base - CORNER_LIGHT) + toward * ZONE_TURN) / ZONE_SPREAD);
    let floor = ask.palette.shading().floor_viewcube;
    colour(tint(ask.palette.colour(Role::ViewcubeFace), lit(Lighting { floor, turn })))
}

/// The point of the cube at the offset `v` from its centre.
fn cube_point(v: Vec3) -> Point3 {
    Point3::ORIGIN + v
}

/// Lays the caption of a face on it as a drawing: the caption baked into a picture ([`qymcad_fonts::bake_line`]) is
/// stretched over a quadrilateral in the plane of the face, along the face's own right and up, so it turns, shrinks
/// and squeezes exactly as the face does. A flat text only turned by the face's angle keeps its letters' width on a
/// face seen at a grazing angle and stands off the face; a drawing on the face cannot.
fn paint_caption(ask: &CubeAsk<'_>, zone: &ViewCubeZone) {
    let Some(caption) = &zone.caption else { return };
    let words = ask.words.say_key(caption.key);
    let px = (qymcad_math::single(ask.cube.size) * CAPTION_PX_SHARE).clamp(CAPTION_PX_LEAST, CAPTION_PX_MOST).floor();
    let Some(texture) = caption_texture(ask.painter.ctx(), &words, px) else { return };
    let laid = texture.size_vec2();
    if laid.x <= 0.0 {
        return;
    }
    let middle = zone.dir.get();
    let right = caption.right.get();
    let up = caption.up.get();
    let half_width = zone.polygon.iter().map(|p| (p.to_vec() - middle).dot(right)).fold(0.0, f64::max) * CAPTION_SPAN;
    let half_height = half_width * f64::from(laid.y / laid.x);
    let corner = |across: f64, upward: f64| {
        qymcad_ui::pos_of(
            ask.cube.project(cube_point(middle + right * (across * half_width) + up * (upward * half_height))).screen,
        )
    };
    let quad = [corner(-1.0, 1.0), corner(1.0, 1.0), corner(1.0, -1.0), corner(-1.0, -1.0)];
    let uv = [Pos2::new(0.0, 0.0), Pos2::new(1.0, 0.0), Pos2::new(1.0, 1.0), Pos2::new(0.0, 1.0)];
    let ink = colour(ask.palette.colour(Role::PlateText));
    let mut mesh = Mesh::with_texture(texture.id());
    for (at, uv) in quad.into_iter().zip(uv) {
        mesh.vertices.push(Vertex { pos: at, uv, color: ink });
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    ask.painter.add(Shape::mesh(mesh));
}

/// The picture of the caption `words` baked at `px` pixels of height, made at the first asking and kept in the
/// toolkit's memory under the words and the height: baking a face every frame is thousands of glyphs a second for
/// nothing. Only the coverage is baked, in white; the face's ink comes from the vertices it is drawn with.
fn caption_texture(ctx: &egui::Context, words: &str, px: f32) -> Option<TextureHandle> {
    let id = egui::Id::new("viewcube-caption").with(words).with(px.to_bits());
    if let Some(kept) = ctx.data(|data| data.get_temp::<TextureHandle>(id)) {
        return Some(kept);
    }
    let baked = qymcad_fonts::bake_line(qymcad_fonts::LABEL_FONT, px, words)?;
    let pixels = baked.coverage().iter().map(|a| Color32::from_white_alpha(*a)).collect();
    let image = ColorImage::new([baked.width(), baked.height()], pixels);
    let texture = ctx.load_texture(format!("viewcube-caption-{words}-{px}"), image, TextureOptions::LINEAR);
    ctx.data_mut(|data| data.insert_temp(id, texture.clone()));
    Some(texture)
}

/// One axis of the triad.
struct TriadAxis {
    along: Vec3,
    role: Role,
    letter: Key,
}

/// Paints the triad of axes at the cube's lower left corner: an arrow with a head and a letter per axis, far ones first
/// and at half strength, so which axis runs where reads beside the cube's answer of where the eye stands.
fn paint_triad(ask: &CubeAsk<'_>) {
    let basis = ask.cube.basis;
    let half = qymcad_math::single(ask.cube.size);
    let origin = qymcad_ui::pos_of(ask.cube.centre) + TRIAD_AT * half;
    let mut axes = [
        TriadAxis { along: Vec3 { x: 1.0, y: 0.0, z: 0.0 }, role: Role::AxisX, letter: key!("viewport-axis-x") },
        TriadAxis { along: Vec3 { x: 0.0, y: 1.0, z: 0.0 }, role: Role::AxisY, letter: key!("viewport-axis-y") },
        TriadAxis { along: Vec3 { x: 0.0, y: 0.0, z: 1.0 }, role: Role::AxisZ, letter: key!("viewport-axis-z") },
    ];
    let away = |axis: &TriadAxis| axis.along.dot(basis.forward.get());
    axes.sort_by(|a, b| away(b).total_cmp(&away(a)));
    for axis in &axes {
        let far = away(axis) > 0.0;
        let full = colour(ask.palette.colour(axis.role));
        let ink = if far { full.gamma_multiply(TRIAD_FADE) } else { full };
        let seen = Vec2 {
            x: qymcad_math::single(axis.along.dot(basis.right.get())),
            y: -qymcad_math::single(axis.along.dot(basis.up.get())),
        };
        let length = seen.length();
        if length < TRIAD_END_ON {
            ask.painter.circle_filled(origin, TRIAD_DOT, ink);
            continue;
        }
        let unit = seen / length;
        let tip = origin + seen * (half * TRIAD_LENGTH);
        let width = if far { TRIAD_FAR } else { TRIAD_NEAR };
        ask.painter.line_segment([origin, tip], Stroke::new(width, ink));
        let head = (half * HEAD_LENGTH).max(HEAD_LEAST);
        let across = Vec2 { x: -unit.y, y: unit.x } * (head * HEAD_HALF);
        let neck = tip - unit * head;
        ask.painter.add(Shape::convex_polygon(vec![tip, neck + across, neck - across], ink, Stroke::NONE));
        let letter = ask.words.say_key(axis.letter);
        let size = (half * LETTER_SIZE).clamp(LETTER_LEAST, LETTER_MOST);
        let at = tip + unit * (head * LETTER_PAST);
        ask.painter.text(at, Align2::CENTER_CENTER, letter, FontId::proportional(size), ink);
    }
    ask.painter.circle_filled(origin, TRIAD_ORIGIN, colour(ask.palette.colour(Role::TextFaint)));
}

/// Paints the home button below the cube: lit under the pointer, its house in the plate's ink then.
fn paint_home(ask: &CubeAsk<'_>) {
    let home = qymcad_ui::rect_of(ask.cube.home_button());
    let hot = ask.pointer.is_some_and(|p| ask.cube.home_button().contains(p));
    let (fill, ink) = if hot {
        (colour(ask.palette.colour(Role::Highlight)), colour(ask.palette.colour(Role::PlateText)))
    } else {
        let edge = colour(ask.palette.colour(Role::ViewcubeEdge));
        (edge.gamma_multiply_u8(HOME_ALPHA), colour(ask.palette.colour(Role::TextStrong)))
    };
    ask.painter.rect_filled(home, HOME_ROUNDING, fill);
    ask.painter.text(
        home.center(),
        Align2::CENTER_CENTER,
        egui_phosphor::regular::HOUSE,
        FontId::proportional(HOME_ICON),
        ink,
    );
}
