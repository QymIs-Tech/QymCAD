//! THE GEOMETRY OF A SCENE GOES TO THE CARD AT ITS PACE: no frame sends more of the bodies brought in than it may, the
//! last of them shows the picture of the scene sent whole, a body in the picture is never missing from it, and what the
//! card holds is not sent again.

use qymcad_doc::LaidRef;
use qymcad_gpu::{ChoiceAsk, GpuRenderer, Pace, choose_graphics};
use qymcad_math::{Placement, Vec3};
use qymcad_scene::{LaidBody, SceneCache};
use qymcad_settings::{MachineState, Samples};

mod common;
#[path = "../../qymcad-mesh/tests/common/cube.rs"]
mod cube;
#[path = "../../qymcad-raster/tests/common/laid_scene.rs"]
mod laid_scene;
#[path = "common/row.rs"]
mod row;

use laid_scene::{scene_kept, scene_of_laid};
use row::{EDGES, Row, boxes, frame};

/// What a frame may send: less than one box of the row takes, so a box goes in several frames.
const A_FRAME: u64 = 300_000;

/// The points a millimetre is drawn by: the first boxes of the row are in the picture, the last ones past it.
const ZOOM: f64 = 4.0;

/// The box `number` of a row, `cells` squares along a side: a mesh of its own.
fn one(number: u64, cells: u32) -> LaidBody {
    let mut made = boxes(&Row { cells, count: 1 });
    let body = made.pop().expect("a box of the row");
    let x = f64::from(u32::try_from(number).expect("a small number")) * 15.0;
    LaidBody { item: LaidRef::new("probe", number), world: Placement::shift(Vec3 { x, y: 0.0, z: 0.0 }), ..body }
}

/// Six boxes of a row, each of a mesh of its own.
fn six() -> Vec<LaidBody> {
    (0..6_u64).map(|number| one(number, 60 + u32::try_from(number).expect("a small number"))).collect()
}

/// A renderer on the card of the machine, none where it has none.
fn renderer() -> Option<GpuRenderer> {
    let adapters = common::adapters();
    let ask = ChoiceAsk::after(&[], &MachineState::default(), Samples::Off);
    choose_graphics(&adapters, None, &ask).renderer().ok()
}

#[test]
fn a_scene_brought_in_is_sent_a_part_a_frame_and_ends_in_the_picture_of_it_sent_whole() {
    let Some(mut whole) = renderer() else {
        println!("PASSED OVER: no graphics card to draw with");
        return;
    };
    let Some(paced) = renderer() else {
        println!("PASSED OVER: no graphics card to draw with");
        return;
    };
    let mut paced = paced.paced(Pace::PerFrame { bytes: A_FRAME });
    let row = scene_of_laid(&six());
    let want = frame(&mut whole, &row, ZOOM, EDGES);
    assert_eq!(want.stats.card.waiting, 0, "a renderer told no pace leaves nothing for the next frame");
    let all = want.stats.card.sent;
    assert!(all > A_FRAME * 6, "GUARD: the scene is many frames of sending: {all} bytes");
    let mut sent = 0;
    let mut faults = Vec::new();
    for number in 0_u32.. {
        let drawn = frame(&mut paced, &row, ZOOM, EDGES);
        let card = drawn.stats.card;
        sent += card.sent;
        if card.sent == 0 || card.sent > A_FRAME {
            faults.push(format!("frame {number}: {} bytes sent of the {A_FRAME} a frame may", card.sent));
        }
        if card.waiting + sent != all {
            faults.push(format!("frame {number}: {} bytes wait, {sent} were sent, {all} in all", card.waiting));
        }
        if number == 0 && drawn.stats.solid >= want.stats.solid {
            faults.push(format!("the first frame drew all of {} triangles", want.stats.solid));
        }
        if card.waiting == 0 {
            assert!(drawn.picture == want.picture, "the picture is other than that of the scene sent whole");
            assert_eq!(drawn.stats.solid, want.stats.solid, "triangles drawn once everything is sent");
            break;
        }
        assert!(faults.is_empty(), "{faults:#?}");
    }
    assert!(faults.is_empty(), "{faults:#?}");
    let still = frame(&mut paced, &row, ZOOM, EDGES);
    assert_eq!(still.stats.card.sent, 0, "a scene that stands sends nothing");
}

/// A BODY ADDED WHILE THE SCENE IS ON ITS WAY: the buffers are made longer with a box half sent, and once everything
/// is sent the picture and the triangles are those of the scene sent whole.
#[test]
fn a_body_added_while_a_box_is_half_sent_leaves_every_box_whole() {
    let Some(mut whole) = renderer() else {
        println!("PASSED OVER: no graphics card to draw with");
        return;
    };
    let mut scenes = SceneCache::default();
    let first = six();
    let row = scene_kept(&first, &mut scenes);
    let mut more = first.clone();
    more.push(one(6, 20));
    let longer = scene_kept(&more, &mut scenes);
    let want = frame(&mut whole, &longer, ZOOM, EDGES);
    let mut faults = Vec::new();
    // the box is added after each count of frames in turn: some of them leave a box half sent
    for before in 1_u32..6 {
        let Some(paced) = renderer() else {
            println!("PASSED OVER: no graphics card to draw with");
            return;
        };
        let mut paced = paced.paced(Pace::PerFrame { bytes: A_FRAME });
        for _ in 0..before {
            let waits = frame(&mut paced, &row, ZOOM, EDGES).stats.card.waiting;
            assert!(waits > 0, "GUARD: the scene is on its way when the box is added");
        }
        let last = loop {
            let drawn = frame(&mut paced, &longer, ZOOM, EDGES);
            if drawn.stats.card.waiting == 0 {
                break drawn;
            }
        };
        if last.picture != want.picture || last.stats.solid != want.stats.solid {
            faults.push(format!("a box added after {before} frames: the picture is other than that sent whole"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_body_made_anew_stays_in_the_picture_and_one_added_sends_only_itself() {
    let Some(mut whole) = renderer() else {
        println!("PASSED OVER: no graphics card to draw with");
        return;
    };
    let Some(paced) = renderer() else {
        println!("PASSED OVER: no graphics card to draw with");
        return;
    };
    let mut paced = paced.paced(Pace::PerFrame { bytes: A_FRAME });
    let mut scenes = SceneCache::default();
    let mut bodies = six();
    let row = scene_kept(&bodies, &mut scenes);
    while frame(&mut paced, &row, ZOOM, EDGES).stats.card.waiting > 0 {}
    // the box in the middle of the picture cut finer: the same item, another mesh, longer buffers
    bodies[0] = one(0, 80);
    let row = scene_kept(&bodies, &mut scenes);
    let changed = frame(&mut paced, &row, ZOOM, EDGES);
    assert_eq!(changed.stats.card.waiting, 0, "a body that was in the picture waits for a later frame");
    let want = frame(&mut whole, &row, ZOOM, EDGES);
    assert!(changed.picture == want.picture, "the picture of a body made anew is other than that sent whole");
    let held = want.stats.card.sent;
    bodies.push(one(6, 20));
    let row = scene_kept(&bodies, &mut scenes);
    let more = frame(&mut whole, &row, ZOOM, EDGES);
    assert!(more.stats.card.sent * 10 < held, "{} bytes sent for one light box more of {held}", more.stats.card.sent);
    let mut anew = renderer().expect("the card drew a moment ago");
    assert!(
        more.picture == frame(&mut anew, &row, ZOOM, EDGES).picture,
        "the bodies carried to longer buffers draw other"
    );
}
