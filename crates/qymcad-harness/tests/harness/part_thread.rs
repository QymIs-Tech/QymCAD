//! THE THREAD SEEN: a thread made through the window on the cylinder of the fixtures, the view framed round it by the
//! menu and drawn as a picture under the home of the check, where a person opens it, as the released
//! `thread_runout_look` left its pictures; and what a person sees of it measured: the volume it took and where.

use qymcad_harness::{Driver, Fixture, measure_like};
use qymcad_math::{Box3, Point3};
use qymcad_phrase::key;
use qymcad_tool::{Aim, BodyOutcome, FieldKey, Outcome, code};

use crate::start;

/// The thread taken, the side of the shaft clicked at `side`, `typed` written into its box and Enter pressed.
fn thread_at(driver: &mut Driver, side: Point3, typed: &[Typed<'_>]) {
    let thread = driver.tool("part", code!("thread")).expect("the thread");
    driver.take(&thread).expect("the thread taken");
    driver.click_aim(&Aim::Face(side)).expect("the side of the shaft clicked");
    for one in typed {
        let key = FieldKey::new(one.field).expect("a field key");
        driver.type_field(&key, one.value).expect("a value typed");
    }
    driver.settle().expect("the box settled");
    driver.enter().expect("Enter");
    driver.settle().expect("the thread built");
}

/// The view framed round the part by the menu, as a person brings a part into sight, and drawn as `<name>.png`.
fn framed(driver: &mut Driver, name: &str) {
    driver.menu(&[key!("menu-view"), key!("menu-fit-view")]).expect("the view framed");
    driver.settle().expect("settled");
    let picture = driver.picture(qymcad_harness::CHECK_PICTURE).expect("the view drawn");
    let folder = looks();
    std::fs::create_dir_all(&folder).expect("the folder of the pictures");
    let path = folder.join(format!("{name}.png"));
    std::fs::write(&path, picture.png().expect("the picture encoded")).expect("the picture written");
}

/// Where the pictures of the thread are kept for a person to open: `thread-look` under the target the run builds into,
/// as the released pictures were, past the home of the check, which goes with it.
fn looks() -> std::path::PathBuf {
    let target = std::env::var_os("CARGO_TARGET_DIR").map_or_else(
        || std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target"),
        std::path::PathBuf::from,
    );
    target.join("thread-look")
}

/// A value typed into a field of the box.
struct Typed<'a> {
    field: &'static str,
    value: &'a str,
}

/// The body of the part, as the measure of a body takes it.
fn body(driver: &mut Driver) -> BodyOutcome {
    let like =
        Outcome::Body(BodyOutcome { volume: 0.0, faces: None, edges: None, bounds: Box3::of_points([Point3::ORIGIN]) });
    match measure_like(driver, &like) {
        Some(Outcome::Body(body)) => body,
        other => panic!("no body measured: {other:?}"),
    }
}

/// The volume of the body of the part, mm^3.
fn volume(driver: &mut Driver) -> f64 {
    body(driver).volume
}

/// A SHAFT THREADED ONLY NEAR ITS TOP keeps its plain length below: a cylinder 16 across and 60 high made by the
/// primitive, threaded 20 long from the top end clicked. The groove winds round the top 20 and the rest of the shaft is
/// one round face; the volume taken is never more than the whole ring of the groove's depth over the 20 threaded and
/// the 3 of its run-out, pi * (8^2 - 6.77^2) * 23 = 1311 for M16 x 2 (root radius 6.77), and none of the 40 below.
#[test]
fn a_shaft_threaded_only_near_its_top_keeps_its_plain_length_below() {
    let mut driver = start("thread-shaft-top");
    driver.new_document(qymcad_harness::NewDoc::Part).expect("a part");
    let cylinder = driver.tool("part", code!("cylinder")).expect("the cylinder");
    driver.take(&cylinder).expect("the cylinder taken");
    for one in [Typed { field: "radius", value: "8" }, Typed { field: "height", value: "60" }] {
        let key = FieldKey::new(one.field).expect("a field key");
        driver.type_field(&key, one.value).expect("a value typed");
    }
    driver.enter().expect("Enter");
    driver.settle().expect("the shaft built");
    let before = volume(&mut driver);
    // the side the view shows: the camera stays where it stood as the shaft was made, looking from the front right
    let side = Point3 { x: 8.0 * std::f64::consts::FRAC_1_SQRT_2, y: -8.0 * std::f64::consts::FRAC_1_SQRT_2, z: 55.0 };
    thread_at(&mut driver, side, &[Typed { field: "length", value: "20" }]);
    framed(&mut driver, "thread-shaft-top");
    let taken = before - volume(&mut driver);
    let height = body(&mut driver).bounds.size().z;
    driver.quit();
    assert!(taken > 50.0 && taken < 1311.0, "the thread took {taken:.1} mm^3");
    assert!((height - 60.0).abs() < 1e-3, "the shaft is {height:.3} high");
}

/// A boss 10 across and 6 high made by the primitive on the top of the block, placed by the numbers of its place.
fn boss_on_block(driver: &mut Driver) {
    Fixture::Block.build(driver).expect("the block");
    let cylinder = driver.tool("part", code!("cylinder")).expect("the cylinder");
    driver.take(&cylinder).expect("the cylinder taken");
    let typed = [
        Typed { field: "radius", value: "5" },
        Typed { field: "height", value: "6" },
        Typed { field: "shift-x", value: "20" },
        Typed { field: "shift-y", value: "15" },
        Typed { field: "shift-z", value: "10" },
    ];
    for one in typed {
        let key = FieldKey::new(one.field).expect("a field key");
        driver.type_field(&key, one.value).expect("a value typed");
    }
    driver.enter().expect("Enter");
    driver.settle().expect("the boss built");
}

/// A THREAD STARTED AT THE FOOT OF A BOSS RUNS UP THE BOSS, NOT INTO THE PLATE UNDER IT: the boss on the block clicked
/// once near its top and once near its foot, where the centre of the part's box lies below the rim. Both threads wind
/// up the same 6 of the boss and take the same volume within 5 per cent. Reported behaviour: a thread on a shaft past
/// a collar showed rings at its end and a step below, the groove run into the air.
#[test]
fn a_thread_started_at_the_foot_of_a_boss_runs_up_the_boss() {
    let taken = |name: &str, z: f64| {
        let mut driver = start(name);
        boss_on_block(&mut driver);
        let before = volume(&mut driver);
        thread_at(&mut driver, Point3 { x: 25.0, y: 15.0, z }, &[]);
        framed(&mut driver, name);
        let taken = before - volume(&mut driver);
        driver.quit();
        taken
    };
    let from_top = taken("thread-boss-top", 15.0);
    let from_foot = taken("thread-boss-foot", 11.0);
    assert!(from_top > 1.0, "the thread from the top took {from_top:.1} mm^3");
    assert!(
        (from_foot - from_top).abs() <= from_top * 0.05,
        "the thread from the foot took {from_foot:.1} mm^3, from the top {from_top:.1}"
    );
}

/// The groove of an inner thread of major diameter `d`, pitch `p` in a hole of `hole` over `length` by ISO 68-1: the
/// room of the bolt's tooth, 3/4 of the pitch wide at the basic minor diameter narrowing to P/8 at the major, summed
/// radius by radius by Pappus (the released `iso_inner`).
fn iso_inner(thread: IsoInner) -> f64 {
    const STEPS: u32 = 4000;
    let IsoInner { major, pitch, hole, length } = thread;
    let minor = major - 1.082_532 * pitch;
    let width = |r: f64| pitch * (0.75 - 0.625 * (r - minor / 2.0) / ((major - minor) / 2.0));
    let from = hole / 2.0;
    let step = (major / 2.0 - from) / f64::from(STEPS);
    let per_pitch: f64 = (0..STEPS)
        .map(|i| from + (f64::from(i) + 0.5) * step)
        .map(|r| width(r).max(0.0) * 2.0 * std::f64::consts::PI * r * step)
        .sum();
    per_pitch * length / pitch
}

/// An inner thread by its sizes, mm.
#[derive(Clone, Copy)]
struct IsoInner {
    major: f64,
    pitch: f64,
    hole: f64,
    length: f64,
}

/// AN INNER THREAD TAKES THE ISO GROOVE IN PROPORTION TO ITS LENGTH, as the released kernel's did
/// (`an_inner_thread_takes_the_iso_groove`): the rim of the tap drill of 17.5 through the block clicked, M20 typed with
/// no clearance and no run-out, over 6 and over 3 (short of the far side of the block by more than a pitch), takes the
/// room of the bolt's tooth by ISO 68-1 within 2 per cent.
/// The side is the hole's, read off the cylinder beside the rim. Reported behaviour: the rim clicked was threaded as a
/// shaft, the groove cut outward into the hole, 133.4 mm^3 over 8 where the nut's room is 239.9.
#[test]
fn an_inner_thread_takes_the_iso_groove_in_proportion_to_its_length() {
    let mut faults = Vec::new();
    for length in [6.0, 3.0] {
        let name = format!("thread-inner-{length}");
        let mut driver = start(&name);
        Fixture::BlockTappedForM20.build(&mut driver).expect("the block tapped for M20");
        let before = volume(&mut driver);
        let long = format!("{length}");
        let typed = [
            Typed { field: "nominal", value: "20" },
            Typed { field: "fit", value: "0" },
            Typed { field: "lead-in", value: "0" },
            Typed { field: "lead-out", value: "0" },
            Typed { field: "length", value: &long },
        ];
        thread_at(&mut driver, Point3 { x: 11.25, y: 15.0, z: 8.0 }, &typed);
        framed(&mut driver, &name);
        let got = before - volume(&mut driver);
        driver.quit();
        let want = iso_inner(IsoInner { major: 20.0, pitch: 2.5, hole: 17.5, length });
        if (got - want).abs() >= want * 0.02 {
            faults.push(format!("over {length}: took {got:.1} mm^3, the ISO groove is {want:.1}"));
        }
    }
    assert!(faults.is_empty(), "M20 inside: {faults:?}");
}

/// What a click takes the thread as: the fixture, where it is clicked and the side the thread should hold.
struct SideCase {
    name: &'static str,
    fixture: Fixture,
    click: Aim,
    side: &'static str,
}

/// THE SIDE OF A THREAD IS THE GEOMETRY'S, WHATEVER IS CLICKED, as the released geometry corrected a wrong side
/// (`matrix_thread_side`): the side of the cylinder and its top rim each take an outer thread, the rim of the tap drill
/// an inner one, the side shown on the bar before Enter.
#[test]
fn the_side_of_a_thread_is_the_geometrys_whatever_is_clicked() {
    let cases = [
        SideCase {
            name: "shaft-face",
            fixture: Fixture::CylinderBody,
            click: Aim::Face(Point3 { x: 27.071, y: 7.929, z: 7.5 }),
            side: "external",
        },
        SideCase {
            name: "shaft-rim",
            fixture: Fixture::CylinderBody,
            click: Aim::Edge(Point3 { x: 27.071, y: 7.929, z: 10.0 }),
            side: "external",
        },
        SideCase {
            name: "hole-rim",
            fixture: Fixture::BlockTappedForM20,
            click: Aim::Edge(Point3 { x: 11.25, y: 15.0, z: 10.0 }),
            side: "internal",
        },
    ];
    let mut wrong = Vec::new();
    for case in cases {
        let mut driver = start(&format!("thread-side-{}", case.name));
        case.fixture.build(&mut driver).expect("the fixture");
        let thread = driver.tool("part", code!("thread")).expect("the thread");
        driver.take(&thread).expect("the thread taken");
        driver.click_aim(&case.click).expect("clicked");
        driver.settle().expect("settled");
        let side = driver.harness().held(|tool| {
            tool.state.choice(&qymcad_tool::ModeKey::of(code!("side"))).map(|choice| choice.as_str().to_owned())
        });
        driver.quit();
        let side = side.flatten();
        if side.as_deref() != Some(case.side) {
            wrong.push(format!("{}: {side:?}, not {}", case.name, case.side));
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}
