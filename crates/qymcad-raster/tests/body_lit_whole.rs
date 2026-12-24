//! A WHOLE HEAVY BODY IS LIT BY ITS PAINT: every face of a body of many triangles under a fill lays no mark, and the
//! picture is the one the marks would give - a light body beside it, laid triangle by triangle, shows the same colours.
//! Reported behaviour: the pointer over a relief of a million triangles held every frame.

use std::sync::Arc;

use qymcad_doc::{ItemRef, LaidRef, NameId};
use qymcad_kernel_port::NodeKey;
use qymcad_math::work::{WorkKind, counted};
use qymcad_math::{Placement, Point3};
use qymcad_raster::{
    Anchor, Canvas, Cover, CpuRenderer, Dash, DrawResult, EdgeLook, FaceLook, FloorLook, FrameInput, GlyphPiece,
    GlyphShape, Grid, LaidMark, LayAsk, MarksAsked, NoLetters, OverDepth, Overlay, OverlayList, OverlayRole, Picture,
    PixelSize, Renderer, Space, Stroke, lay_overlays,
};
use qymcad_rebuild::drawn_mesh;
use qymcad_scene::{LaidBody, LaidLook, Scene};
use qymcad_settings::{FaceShading, GhostAlpha};
use qymcad_threads::{ThreadCount, ThreadPool};
use qymcad_view::{ScreenPoint, ScreenVec};

#[path = "../../qymcad-mesh/tests/common/cube.rs"]
mod cube;
#[path = "common/laid_scene.rs"]
mod laid_scene;

use laid_scene::{camera, scene_of_laid};

const PIXELS: PixelSize = PixelSize { width: 96, height: 72 };

/// The item the box of the check is laid as.
fn item() -> LaidRef {
    LaidRef::new("probe", 1)
}

/// A box laid in a scene.
struct Laid {
    scene: Arc<Scene>,
    /// The names of its faces.
    faces: Vec<NameId>,
}

/// The box of side 10 laid by `cells` squares along a side.
fn laid_box(cells: u32) -> Laid {
    let drawn = drawn_mesh(cube::cube(cells), NodeKey::from_bits(7)).expect("a box drawn");
    let faces = drawn.built.faces().iter().map(|face| face.name).collect();
    let body = LaidBody {
        item: item(),
        built: drawn.built,
        kinds: drawn.faces,
        lines: drawn.lines,
        vertices: Arc::default(),
        world: Placement::IDENTITY,
        look: LaidLook::Table,
    };
    Laid { scene: scene_of_laid(&[body]), faces }
}

/// The fill of `faces` of the box.
fn fill_of(faces: Vec<NameId>) -> OverlayList {
    let mut list = OverlayList::new();
    list.items.push(Overlay::Faces {
        item: ItemRef::Laid(item()),
        faces,
        role: OverlayRole::Preview,
        cover: Cover::Tinted,
    });
    list
}

/// The picture of `scene` under `overlays`.
fn picture(scene: &Scene, overlays: &OverlayList) -> Picture {
    let pool = ThreadPool::start(ThreadCount::new(2)).expect("a pool of two workers");
    let mut renderer = CpuRenderer::new(pool.budget());
    let camera = camera(Point3 { x: 5.0, y: 5.0, z: 5.0 }, PIXELS);
    let input = FrameInput {
        scene,
        camera: &camera,
        overlays,
        palette: &qymcad_scheme::dark(),
        floor: FloorLook { grid: Grid::Hidden, canvas: Canvas::Viewport },
        faces: FaceLook { shading: FaceShading::Flat, ghost: GhostAlpha::default() },
        edges: EdgeLook::Off,
        pixels: PIXELS,
        letters: &NoLetters,
    };
    let drawn = renderer.draw(&input);
    assert!(matches!(drawn, DrawResult::Drawn(_)), "{drawn:?}");
    renderer.read_back(PIXELS).expect("a picture read back")
}

/// The marks `overlays` lay over `scene`.
fn marks(scene: &Scene, overlays: &OverlayList) -> u64 {
    let camera = camera(Point3 { x: 5.0, y: 5.0, z: 5.0 }, PIXELS);
    let palette = qymcad_scheme::dark();
    let ask = LayAsk { overlays, scene, camera: &camera, palette: &palette, px_per_point: 1.0, marks: MarksAsked::All };
    counted(|| lay_overlays(&ask)).work.of(WorkKind::MarkLaid)
}

/// The farthest a channel of a pixel of the first of `two` stands from that of the second.
fn apart(two: [&Picture; 2]) -> u8 {
    let [one, other] = two.map(|picture| picture.pixels().iter().flat_map(|p| [p.r, p.g, p.b]).collect::<Vec<u8>>());
    one.into_iter().zip(other).map(|(a, b)| a.abs_diff(b)).max().unwrap_or(0)
}

#[test]
fn a_whole_heavy_body_is_lit_with_no_mark_and_looks_as_a_light_one_does() {
    let Laid { scene: light, faces: light_faces } = laid_box(4);
    let Laid { scene: heavy, faces: heavy_faces } = laid_box(60);
    let over_light = fill_of(light_faces);
    let over_heavy = fill_of(heavy_faces.clone());
    assert!(marks(&light, &over_light) > 0, "GUARD: a light body is lit by marks");
    assert_eq!(marks(&heavy, &over_heavy), 0, "a heavy body lit whole laid its triangles");
    assert_eq!(heavy_faces.len(), 6, "GUARD: a side of the box is a face");
    // a face looking away from the camera lays nothing: all of them are asked, one by one
    let one_by_one: u64 = heavy_faces.into_iter().map(|face| marks(&heavy, &fill_of(vec![face]))).sum();
    assert!(one_by_one > 0, "no face of a heavy body lit alone lays a mark");

    let bare = picture(&heavy, &OverlayList::new());
    let lit = picture(&heavy, &over_heavy);
    assert!(apart([&bare, &lit]) > 20, "the light of a heavy body is not seen: {}", apart([&bare, &lit]));
    // the tint mixed into the paint and the tint laid over the lit paint differ by the shade of the tint
    let by_marks = picture(&light, &over_light);
    let off = apart([&lit, &by_marks]);
    assert!(off < 80, "the heavy body lit by its paint stands {off} from the light one lit by marks");
}

/// ONE FACE OF A HEAVY BODY LIT READS ITS OWN TRIANGLES: a sixth of those of the box, whichever face it is.
#[test]
fn one_face_lit_reads_the_triangles_of_that_face_alone() {
    let Laid { scene, faces } = laid_box(60);
    let camera = camera(Point3 { x: 5.0, y: 5.0, z: 5.0 }, PIXELS);
    let palette = qymcad_scheme::dark();
    for face in faces {
        let overlays = fill_of(vec![face]);
        let ask = LayAsk {
            overlays: &overlays,
            scene: &scene,
            camera: &camera,
            palette: &palette,
            px_per_point: 1.0,
            marks: MarksAsked::All,
        };
        let read = counted(|| lay_overlays(&ask)).work.of(WorkKind::TriangleSought);
        assert_eq!(read, 7200, "{face:?}: a side of 60 x 60 squares holds 7200 triangles");
    }
}

#[test]
fn a_painter_of_the_top_is_given_none_of_the_marks_a_body_may_hide() {
    let Laid { scene, faces } = laid_box(4);
    let overlays = fill_of(faces);
    let camera = camera(Point3 { x: 5.0, y: 5.0, z: 5.0 }, PIXELS);
    let palette = qymcad_scheme::dark();
    let laid = |marks: MarksAsked| {
        let ask =
            LayAsk { overlays: &overlays, scene: &scene, camera: &camera, palette: &palette, px_per_point: 1.0, marks };
        lay_overlays(&ask).marks.len()
    };
    assert!(laid(MarksAsked::All) > 0, "GUARD: the faces are filled");
    assert_eq!(laid(MarksAsked::OnTop), 0, "the fill of faces behind the depth of the model was laid for the top");
}

/// EVERY PART OF THE MARKS IS EXACTLY ITS SHARE OF ALL OF THEM: over a list of a line a body hides, a line on top, a
/// line of the screen, faces, a cross and a caption, every member of [`MarksAsked`] lays the marks of `All` that are
/// its own, in their order, and the captions alone lay one mark. A line of 9 points projects 9.
#[test]
fn every_part_of_the_marks_is_its_share_of_all_of_them() {
    let Laid { scene, faces } = laid_box(4);
    let camera = camera(Point3 { x: 5.0, y: 5.0, z: 5.0 }, PIXELS);
    let palette = qymcad_scheme::dark();
    let line = |depth: OverDepth| Overlay::Lines {
        space: Space::World,
        points: (0..9_u32).map(|k| Point3 { x: f64::from(k), y: 0.0, z: 20.0 }).collect(),
        role: OverlayRole::Preview,
        stroke: Stroke { width: 1.0, dash: Dash::Solid, depth },
    };
    let middle = Anchor::World { at: Point3 { x: 5.0, y: 5.0, z: 20.0 }, shift: ScreenVec { x: 0.0, y: 0.0 } };
    let mut overlays = fill_of(faces);
    let rounded = GlyphShape {
        pieces: vec![GlyphPiece::Line {
            points: vec![ScreenVec { x: 0.0, y: 0.0 }, ScreenVec { x: 9.0, y: 0.0 }],
            width: 1.0,
        }],
    };
    overlays.items.extend([
        line(OverDepth::Hidden),
        line(OverDepth::OnTop),
        Overlay::ScreenLines {
            points: vec![ScreenPoint { x: 1.0, y: 1.0 }, ScreenPoint { x: 30.0, y: 20.0 }],
            role: OverlayRole::Preview,
            stroke: Stroke { width: 1.0, dash: Dash::Solid, depth: OverDepth::OnTop },
        },
        Overlay::Glyph { at: middle, glyph: Arc::new(rounded), role: OverlayRole::Preview },
        Overlay::words(middle, "todo", OverlayRole::Preview),
    ]);
    let laid = |overlays: &OverlayList, marks: MarksAsked| {
        let ask = LayAsk { overlays, scene: &scene, camera: &camera, palette: &palette, px_per_point: 1.0, marks };
        counted(|| lay_overlays(&ask).marks)
    };
    let all = laid(&overlays, MarksAsked::All).answer;
    let caption = |mark: &LaidMark| matches!(mark, LaidMark::Text(_));
    for asked in [MarksAsked::All, MarksAsked::OnTop, MarksAsked::Hidden, MarksAsked::Captions] {
        let own = |mark: &&LaidMark| match asked {
            MarksAsked::All => true,
            MarksAsked::OnTop => caption(mark) || mark.depth() == OverDepth::OnTop,
            MarksAsked::Hidden => !caption(mark) && mark.depth() == OverDepth::Hidden,
            MarksAsked::Captions => caption(mark),
            // no kept list here, so no fill lies under one (`kept_lists.rs`)
            MarksAsked::UnderKept => false,
        };
        let wanted: Vec<&LaidMark> = all.iter().filter(own).collect();
        assert!(!wanted.is_empty(), "GUARD: {asked:?} has marks of its own");
        let got = laid(&overlays, asked);
        assert_eq!(format!("{:?}", got.answer), format!("{wanted:?}"), "{asked:?}");
        if asked == MarksAsked::Captions {
            assert_eq!(got.work.of(WorkKind::MarkLaid), 1, "the captions alone laid more than the one caption");
        }
    }
    let mut one = OverlayList::new();
    one.items.push(line(OverDepth::OnTop));
    let projected = laid(&one, MarksAsked::All).work.of(WorkKind::PointProjected);
    assert_eq!(projected, 9, "a joint of a line of 9 points is projected once");
}
