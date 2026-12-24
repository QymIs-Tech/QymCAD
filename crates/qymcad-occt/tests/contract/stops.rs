//! A STOP HEARD INSIDE A LONG WORK: OCCT's progress asks the stop of the call at its steps inside a boolean, inside
//! the offsets of a shell, between the stripes and corners of a rounding and at the steps of the walk of a stripe, so
//! a union of two blocks, a shell of a block, a rounding of its every edge and a rounding of one edge by a law ask it
//! more often than the door alone does around a body built without either; a stop asked part-way through - after any
//! count of asks short of all - refuses the call `Stopped` and lands nothing. Reported behaviour: a shell checked for
//! more than two minutes and could not be stopped. A STEP file read asks it inside its text, at its solids, faces and
//! edges, and a read stopped after any count of asks leaves the session reading the same file whole. Reported
//! behaviour: Cancel of an import left the file read to its end, the memory and the kernel held for as long.

use core::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use qymcad_kernel_port::{
    BodyKey, BooleanAsk, ChainReach, Combine, ExactFormat, ExactTree, ExchangeError, ExchangeSource, ExportNode,
    ExportTree, Intent, Joining, KernelRefusal, Landed, LengthUnit, MeshAsk, NeverStop, RefusalReason, ShellAsk,
    ShellSide, Stop, Work,
};
use qymcad_math::{Length, Placement, Point3, Vec3};
use qymcad_mesh::Mesh;

use super::bodies::{Bands, ball_mesh, flat_sheet, recognised, rough_relief};
use super::fixture::{Ask, Kernel, Lands, block_work};

/// The first block.
const LOWER: u64 = 1;
/// The second block, standing on it.
const UPPER: u64 = 2;
/// Their union.
const UNION: u64 = 3;

/// A stop that counts how often it is asked, and answers asked from its `from`-th ask on.
struct Counting {
    asks: AtomicUsize,
    from: usize,
}

impl Counting {
    /// A stop never asked within `from` asks.
    fn from(from: usize) -> Counting {
        Counting { asks: AtomicUsize::new(0), from }
    }

    /// How often it was asked.
    fn asks(&self) -> usize {
        self.asks.load(Ordering::SeqCst)
    }
}

impl Stop for Counting {
    fn asked(&self) -> bool {
        self.asks.fetch_add(1, Ordering::SeqCst) + 1 >= self.from
    }
}

/// The two blocks of 10 built, the second on the first.
fn two_blocks() -> Kernel {
    let mut k = Kernel::new();
    k.block(LOWER, 10.0, Point3::ORIGIN);
    k.block(UPPER, 10.0, Point3 { x: 5.0, y: 5.0, z: 5.0 });
    k
}

/// A long work of the kernel the stop is heard in.
#[derive(Clone, Copy, Debug)]
enum Long {
    /// The union of the two blocks.
    Union,
    /// The lower block opened at its top and walled 2 inward.
    Shell,
    /// Every edge of the lower block rounded R1.
    Rounding,
    /// An upright edge of the lower block rounded R1: one stripe, laid whole, no walk.
    UprightRounding,
    /// The same edge rounded by a law, R1 at its foot to R2 at its top: one stripe, walked.
    VariedRounding,
}

/// The middle of the upright edge of the lower block at x 10, y 0.
const UPRIGHT: Point3 = Point3 { x: 10.0, y: 0.0, z: 5.0 };
/// Its foot.
const UPRIGHT_FOOT: Point3 = Point3 { x: 10.0, y: 0.0, z: 0.0 };
/// Its top.
const UPRIGHT_TOP: Point3 = Point3 { x: 10.0, y: 0.0, z: 10.0 };

/// The work `long` of the two blocks as `UNION`, `stop` heard.
fn long_work(k: &mut Kernel, long: Long, stop: &dyn Stop) -> Result<Landed, KernelRefusal> {
    let intent = match long {
        Long::Union => Intent::AddsVolume,
        Long::Shell | Long::Rounding | Long::UprightRounding | Long::VariedRounding => Intent::ChangesFaces,
    };
    let work = match long {
        Long::Union => Work::Boolean(BooleanAsk {
            tool: BodyKey::from_bits(UPPER),
            joining: Joining::Add,
            carry: Placement::IDENTITY,
        }),
        Long::Shell => {
            let top = k.face(LOWER, Vec3 { x: 0.0, y: 0.0, z: 1.0 }, Point3 { x: 2.0, y: 2.0, z: 10.0 });
            let open = vec![top];
            Work::Shell(ShellAsk {
                reach: ChainReach::Asked,
                thickness: Length::mm(2.0),
                side: ShellSide::Inward,
                open,
            })
        }
        Long::Rounding => super::cross_shapes::fillet(qymcad_kernel_port::EdgeChoice::Every, 1.0),
        Long::UprightRounding => {
            let edge = k.edge(LOWER, UPRIGHT);
            super::cross_shapes::fillet(qymcad_kernel_port::EdgeChoice::Named { edges: vec![edge] }, 1.0)
        }
        Long::VariedRounding => {
            let edge = k.edge(LOWER, UPRIGHT);
            let mut work =
                super::cross_shapes::fillet(qymcad_kernel_port::EdgeChoice::Named { edges: vec![edge] }, 1.0);
            if let Work::Fillet(ask) = &mut work {
                ask.radius = qymcad_kernel_port::FilletRadius::Varied {
                    default: Length::mm(1.0),
                    at: vec![
                        qymcad_kernel_port::RadiusAt { at: UPRIGHT_FOOT, radius: Length::mm(1.0) },
                        qymcad_kernel_port::RadiusAt { at: UPRIGHT_TOP, radius: Length::mm(2.0) },
                    ],
                    along: Vec::new(),
                    transition: qymcad_kernel_port::RadiusTransition::Straight,
                };
            }
            work
        }
    };
    k.apply_hearing(Ask::on(Lands { body: UNION, from: LOWER }, work, intent), stop)
}

#[test]
fn a_long_work_asks_the_stop_while_it_works() {
    let mut faults = Vec::new();
    for long in [Long::Union, Long::Shell, Long::Rounding] {
        let mut k = two_blocks();
        let around = Counting::from(usize::MAX);
        k.apply_hearing(Ask::new_body(UNION + 1, block_work(10.0, Point3::ORIGIN, Combine::NewBody)), &around)
            .expect("a block built");
        let inside = Counting::from(usize::MAX);
        long_work(&mut k, long, &inside).expect("the work built");
        if inside.asks() <= around.asks() {
            faults.push(format!("{long:?} asked the stop {} times, a block alone {}", inside.asks(), around.asks()));
        }
    }
    assert!(faults.is_empty(), "the kernel does not hear the stop: {faults:#?}");
}

#[test]
fn a_stop_asked_inside_a_long_work_refuses_stopped_and_lands_nothing() {
    let mut faults = Vec::new();
    for long in [Long::Union, Long::Shell, Long::Rounding, Long::UprightRounding, Long::VariedRounding] {
        let all = {
            let mut k = two_blocks();
            let counted = Counting::from(usize::MAX);
            long_work(&mut k, long, &counted).expect("the work built");
            counted.asks()
        };
        for from in 1..=all {
            let mut k = two_blocks();
            let stop = Counting::from(from);
            match long_work(&mut k, long, &stop) {
                Err(refusal) if refusal.reason == RefusalReason::Stopped => {}
                Err(refusal) => faults.push(format!("{long:?} stopped at ask {from}: refused {:?}", refusal.reason)),
                Ok(_) => faults.push(format!("{long:?} stopped at ask {from}: it landed")),
            }
            if k.session().save_bodies(&[BodyKey::from_bits(UNION)]).is_ok() {
                faults.push(format!("{long:?} stopped at ask {from}: it is in the session"));
            }
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// A ROUNDING OF ONE STRIPE ASKS THE STOP ALONG ITS WALK: an upright edge of the lower block rounded by a law R1 to R2
/// (one stripe, walked step by step) asks the stop more than ten times more than the same edge rounded R1 (one stripe
/// laid whole, no walk), so a stop asked while a long stripe is walked is heard at its next step. Reported behaviour: a
/// long rounding left with Esc held the kernel to the end of its stripe.
#[test]
fn a_rounding_of_one_stripe_asks_the_stop_along_its_walk() {
    let asks_of = |long: Long| {
        let mut k = two_blocks();
        let counted = Counting::from(usize::MAX);
        long_work(&mut k, long, &counted).expect("the work built");
        counted.asks()
    };
    let laid = asks_of(Long::UprightRounding);
    let walked = asks_of(Long::VariedRounding);
    assert!(walked > laid + 10, "the walked stripe asked the stop {walked} times, the laid one {laid}");
}

/// The faces of a block.
const BLOCK_FACES: usize = 6;

/// THE DISPLAY MESH OF A BODY ASKS THE STOP AT EVERY FACE: a block built asks the stop at least twice for each of its
/// faces - once in each pass over the faces the mesher left without triangles - besides what the mesher and the door
/// ask, so a stop asked while a body of thousands of faces is meshed is heard at its next face. Reported behaviour:
/// Cancel of a rebuild could be pressed again and again, and the window stood for minutes, the rounding of a grid
/// meshed whole after its stop.
#[test]
fn the_display_mesh_of_a_body_asks_the_stop_at_every_face() {
    let mut k = Kernel::new();
    let counted = Counting::from(usize::MAX);
    k.apply_hearing(Ask::new_body(UNION + 1, block_work(10.0, Point3::ORIGIN, Combine::NewBody)), &counted)
        .expect("a block built");
    assert!(
        counted.asks() >= 2 * BLOCK_FACES,
        "a block of {BLOCK_FACES} faces asked the stop {} times while built and meshed",
        counted.asks()
    );
}

/// The body made of a mesh.
const OF_MESH: u64 = 1;

/// A body of `mesh` as it is.
fn as_it_is(mesh: Mesh) -> Work {
    Work::FromMesh(MeshAsk { mesh: Arc::new(mesh) })
}

/// `work` made as [`OF_MESH`], `stop` heard.
fn made_of_mesh(k: &mut Kernel, work: Work, stop: &dyn Stop) -> Result<Landed, KernelRefusal> {
    k.apply_hearing(Ask { intent: Intent::ChangesFaces, ..Ask::new_body(OF_MESH, work) }, stop)
}

/// The squares along a side of the flat sheet: 80 000 triangles, one face.
const SHEET: u32 = 200;

/// How many times at the least the stop is asked over a triangle and its neighbours: the corners welded, the triangles
/// read, their sides laid out and the border of the face walked, each a pass asking at every 1 024.
const PASSES: usize = 3;

/// A MESH TAKEN AS IT IS ASKS THE STOP WHILE ITS FACES ARE MADE: one flat face of 80 000 triangles asks at every
/// thousand of them in each pass, not at the faces of the body alone. Reported behaviour: a body made of a heavy mesh
/// and cancelled went on to the end of the step it was in.
#[test]
fn a_body_of_a_mesh_asks_the_stop_within_a_face_of_many_triangles() {
    let mesh = flat_sheet(SHEET);
    let triangles = mesh.triangles().len();
    let mut k = Kernel::new();
    let counted = Counting::from(usize::MAX);
    made_of_mesh(&mut k, as_it_is(mesh), &counted).expect("the sheet built");
    assert_eq!(k.faces(OF_MESH).len(), 1, "GUARD: the sheet is one face");
    let asks = counted.asks();
    assert!(asks >= PASSES * triangles / 1_024, "{triangles} triangles asked the stop {asks} times");
}

/// The most stops tried on one mesh, spread evenly over its asks.
const MOST_TRIES: usize = 40;

/// A mesh made a body of, and how.
struct OfMesh {
    name: &'static str,
    work: Work,
}

/// STOPPED ANYWHERE, A BODY OF A MESH LANDS NOTHING, AND THE NEXT RUN IS WHOLE: a ball recognised as a sphere, a relief
/// no surface holds recognised as its triangles, and the ball taken as it is, each stopped over all of its asks -
/// within the split, the trial of the faces, their building and sewing - is refused `Stopped`, stands nowhere, and in
/// the same session, stopped no more, comes to the faces and the volume it comes to undisturbed.
#[test]
fn a_body_of_a_mesh_stopped_anywhere_lands_nothing_and_the_next_run_is_whole() {
    let ball = || ball_mesh(10.0, Bands { around: 40, up: 20 });
    let rows = [
        OfMesh { name: "a ball recognised", work: recognised(ball()) },
        OfMesh { name: "a relief recognised", work: recognised(rough_relief(12)) },
        OfMesh { name: "a ball as it is", work: as_it_is(ball()) },
    ];
    let mut faults = Vec::new();
    for OfMesh { name, work } in rows {
        let mut alone = Kernel::new();
        let counted = Counting::from(usize::MAX);
        made_of_mesh(&mut alone, work.clone(), &counted).expect("the body built");
        let all = counted.asks();
        for from in (1..=all).step_by(all.div_ceil(MOST_TRIES).max(1)) {
            let mut k = Kernel::new();
            match made_of_mesh(&mut k, work.clone(), &Counting::from(from)) {
                Err(refusal) if refusal.reason == RefusalReason::Stopped => {}
                Err(refusal) => faults.push(format!("{name} stopped at ask {from}: refused {:?}", refusal.reason)),
                Ok(_) => faults.push(format!("{name} stopped at ask {from}: it landed")),
            }
            if k.session().save_bodies(&[BodyKey::from_bits(OF_MESH)]).is_ok() {
                faults.push(format!("{name} stopped at ask {from}: it is in the session"));
                continue;
            }
            made_of_mesh(&mut k, work.clone(), &Counting::from(usize::MAX)).expect("the body built after the stop");
            let apart = (k.volume(OF_MESH) - alone.volume(OF_MESH)).abs();
            if k.faces(OF_MESH).len() != alone.faces(OF_MESH).len() || apart > 1e-9 {
                faults.push(format!("{name} stopped at ask {from}: the next run came to another body"));
            }
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// The blocks of the file read below.
const FILE_BLOCKS: u64 = 8;
/// The edges of a block.
const BLOCK_EDGES: usize = 12;

/// `FILE_BLOCKS` blocks 10 a side, 20 apart, as a STEP file.
fn blocks_file(k: &mut Kernel) -> ExchangeSource {
    let mut nodes = Vec::new();
    let mut x = 0.0;
    for body in 1..=FILE_BLOCKS {
        k.block(body, 10.0, Point3 { x, y: 0.0, z: 0.0 });
        x += 20.0;
        nodes.push(ExportNode {
            name: format!("block {body}"),
            parent: None,
            place: Placement::IDENTITY,
            body: Some(BodyKey::from_bits(body)),
            same_as: None,
            colour: None,
            face_colours: vec![],
        });
    }
    let bytes = k.session().write(&ExportTree { nodes }, ExactFormat::Step, LengthUnit::Millimetre).expect("written");
    ExchangeSource::Bytes { bytes: Arc::from(bytes) }
}

/// A STEP FILE READ ASKS THE STOP AT EVERY FACE AND EDGE of its solids, so a stop asked while a file of thousands of
/// faces is read is heard at the next of them.
#[test]
fn a_step_file_read_asks_the_stop_at_every_face_and_edge() {
    let mut k = Kernel::new();
    let file = blocks_file(&mut k);
    let counted = Counting::from(usize::MAX);
    let read = k.session().read(&file, ExactFormat::Step, &counted).expect("the file reads");
    let pieces = read.solids.len() * (BLOCK_FACES + BLOCK_EDGES);
    assert_eq!(u64::try_from(read.solids.len()), Ok(FILE_BLOCKS), "the solids of the file");
    assert!(counted.asks() >= pieces, "{pieces} faces and edges read, the stop asked {} times", counted.asks());
}

/// How many moments of one read a stop is asked at below.
const MOMENTS: usize = 60;

/// A STEP FILE STOPPED AT ANY MOMENT OF ITS READING IS REFUSED `Stopped`, and the session that stopped reads the same
/// file whole after it.
#[test]
fn a_step_file_stopped_anywhere_is_refused_stopped_and_reads_whole_after_it() {
    let mut k = Kernel::new();
    let file = blocks_file(&mut k);
    let counted = Counting::from(usize::MAX);
    let whole = k.session().read(&file, ExactFormat::Step, &counted).expect("the file reads");
    let all = counted.asks();
    let faces = |tree: &ExactTree| tree.solids.iter().map(|solid| solid.faces).collect::<Vec<_>>();
    let mut faults = Vec::new();
    for from in (1..=all).step_by((all / MOMENTS).max(1)) {
        let stop = Counting::from(from);
        let read = k.session().read(&file, ExactFormat::Step, &stop);
        // the solids are read side by side: the last of the asks may not come
        let stopped = stop.asks() >= from;
        if (read == Err(ExchangeError::Stopped)) != stopped {
            let came = read.map(|tree| tree.solids.len());
            faults.push(format!("stopped at ask {from} of {all}, {} asked: {came:?}", stop.asks()));
        }
        let after = k.session().read(&file, ExactFormat::Step, &NeverStop);
        if !after.is_ok_and(|tree| tree.nodes == whole.nodes && faces(&tree) == faces(&whole)) {
            faults.push(format!("after a stop at ask {from} of {all} the file reads otherwise"));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}
