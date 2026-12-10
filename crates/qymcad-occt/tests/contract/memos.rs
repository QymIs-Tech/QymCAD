//! WHAT A SESSION REMEMBERS answers as what it would compute: the exact volume asked twice is the same to the bit and
//! asking leaves the body's bytes as they were; a blend asked again of the same body (a trial, then the build; a second
//! node) gives the body, names and refusal the first ask gave; a blend asked of another body under the same key, at
//! another size, or after hundreds of other blends gives what a fresh session gives.

use qymcad_kernel_port::{
    BodyKey, ChamferAsk, ChamferSize, Combine, EdgeChoice, FilletAsk, FilletRadius, Intent, KernelRefusal, Landed,
    NameId, RefusalReason, Work,
};
use qymcad_math::{Length, Point3};
use qymcad_threads::ThreadCount;

use super::fixture::{Ask, Kernel, Lands};
use super::invariant::Held;

/// The block.
const BLOCK: u64 = 1;

/// What a blend came to, as compared: the bits of its volume and its names, or the refusal.
#[derive(Debug, PartialEq)]
enum Outcome {
    /// Landed.
    Landed {
        /// The bits of the exact volume.
        volume: u64,
        /// The face names, in the order of the mesh.
        faces: Vec<NameId>,
        /// The edge names.
        edges: Vec<NameId>,
    },
    /// Refused.
    Refused(KernelRefusal),
}

/// The outcome of `landed` as `body`.
fn outcome(k: &Kernel, body: u64, landed: Result<Landed, KernelRefusal>) -> Outcome {
    match landed {
        Ok(landed) => Outcome::Landed {
            volume: k.volume(body).to_bits(),
            faces: landed.built.faces().iter().map(|f| f.name).collect(),
            edges: landed.built.edges().iter().map(|e| e.name).collect(),
        },
        Err(refusal) => Outcome::Refused(refusal),
    }
}

/// A block of a side with the edge at the middle of its top's right side rounded at a radius, mm.
#[derive(Clone, Copy)]
struct Rounded {
    /// The side of the block.
    side: f64,
    /// The radius.
    radius: f64,
}

/// The rounding of `asked` of the block held.
fn rounding(k: &Kernel, asked: Rounded) -> Work {
    let side = asked.side;
    let edge = k.edge(BLOCK, Point3 { x: side, y: 0.5 * side, z: side });
    Work::Fillet(FilletAsk {
        spans: Vec::new(),
        partial: qymcad_kernel_port::FilletPartial::Whole,
        overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
        edges: EdgeChoice::Named { edges: vec![edge] },
        radius: FilletRadius::Constant { radius: Length::mm(asked.radius) },
        chain: qymcad_kernel_port::ChainReach::Tangent,
        corner: qymcad_kernel_port::FilletCorner::Ball,
        section: qymcad_kernel_port::FilletSection::Circular,
        turned: Vec::new(),
    })
}

/// The rounding of `asked` in a fresh session.
fn fresh(asked: Rounded) -> Outcome {
    let mut k = Kernel::new();
    k.block(BLOCK, asked.side, Point3::ORIGIN);
    let work = rounding(&k, asked);
    let landed = k.apply(Ask::on(Lands { body: 2, from: BLOCK }, work, Intent::ChangesFaces));
    outcome(&k, 2, landed)
}

#[test]
fn the_volume_asked_twice_is_the_same_and_asking_changes_no_byte() {
    let mut k = Kernel::new();
    k.block(BLOCK, 10.0, Point3::ORIGIN);
    let work = rounding(&k, Rounded { side: 10.0, radius: 2.0 });
    k.apply(Ask::on(Lands { body: 2, from: BLOCK }, work, Intent::ChangesFaces)).expect("the rounding");
    let held = Held::read(&mut k, &[2]);
    let first = k.volume(2);
    let again = k.volume(2);
    assert_eq!(first.to_bits(), again.to_bits(), "the volume asked again answered otherwise");
    let _faces = k.faces(2);
    let _edges = k.edges(2);
    assert_eq!(held.changed(&mut k), None, "asking changed the body");
    let mut other = Kernel::new();
    other.session().load_bodies(&k.session().save_bodies(&[BodyKey::from_bits(2)]).expect("saved")).expect("loaded");
    assert_eq!(other.volume(2).to_bits(), first.to_bits(), "a body loaded fresh measures otherwise than remembered");
}

#[test]
fn a_blend_asked_again_answers_as_it_did_and_as_a_fresh_session_does() {
    let mut faults = Vec::new();
    for radius in [0.5, 2.0, 4.9, 5.0, 7.0] {
        let mut k = Kernel::new();
        k.block(BLOCK, 10.0, Point3::ORIGIN);
        let work = rounding(&k, Rounded { side: 10.0, radius });
        let tried = k.trial(Ask::on(Lands { body: 2, from: BLOCK }, work.clone(), Intent::ChangesFaces));
        let first = k.apply(Ask::on(Lands { body: 2, from: BLOCK }, work.clone(), Intent::ChangesFaces));
        let first_built = first.as_ref().ok().map(|l| l.built.clone());
        if tried.as_ref().ok().map(|t| t.built.clone()) != first_built || tried.as_ref().err() != first.as_ref().err() {
            faults.push(format!("R{radius}: the trial and the build differ"));
        }
        let first = outcome(&k, 2, first);
        // the node built again: the same key, so the same names
        k.session().drop_body(BodyKey::from_bits(2));
        let again = k.apply(Ask::on(Lands { body: 2, from: BLOCK }, work, Intent::ChangesFaces));
        let again = outcome(&k, 2, again);
        if first != again {
            faults.push(format!("R{radius}: asked again: {first:?} then {again:?}"));
        }
        let fresh = fresh(Rounded { side: 10.0, radius });
        if first != fresh {
            faults.push(format!("R{radius}: remembered {first:?}, a fresh session {fresh:?}"));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
fn a_blend_asked_again_in_another_session_is_taken_as_it_came() {
    // a block of 10 rounded R3 on one edge, then the same block built in another session of the factory and rounded
    // alike, as a trial hands it to the build of the document: no blend is built a second time, and the one taken is
    // the one built
    let mut k = Kernel::new();
    k.block(BLOCK, 10.0, Point3::ORIGIN);
    let asked = Rounded { side: 10.0, radius: 3.0 };
    let work = rounding(&k, asked);
    let first = k.apply(Ask::on(Lands { body: 2, from: BLOCK }, work, Intent::ChangesFaces));
    let first = outcome(&k, 2, first);
    let built = k.blends_built();
    assert_eq!(built, 1, "GUARD: the first rounding was counted {built} times, not once");
    let mut other = k.beside();
    other.block(BLOCK, 10.0, Point3::ORIGIN);
    let work = rounding(&other, asked);
    let again = other.apply(Ask::on(Lands { body: 2, from: BLOCK }, work, Intent::ChangesFaces));
    let again = outcome(&other, 2, again);
    assert_eq!(other.blends_built(), built, "the rounding asked again in another session was built again");
    assert_eq!(again, first, "the rounding taken is not the one built");
}

#[test]
fn a_blend_of_another_body_under_the_same_key_or_after_many_others_answers_as_a_fresh_session() {
    let mut k = Kernel::new();
    k.block(BLOCK, 10.0, Point3::ORIGIN);
    let work = rounding(&k, Rounded { side: 10.0, radius: 2.0 });
    k.apply(Ask::on(Lands { body: 2, from: BLOCK }, work, Intent::ChangesFaces)).expect("the first rounding");
    // the block held under the same key grows: its edges carry the same names, its bytes are another body's
    k.session().drop_body(BodyKey::from_bits(BLOCK));
    k.block(BLOCK, 14.0, Point3::ORIGIN);
    let work = rounding(&k, Rounded { side: 14.0, radius: 2.0 });
    k.session().drop_body(BodyKey::from_bits(2));
    let landed = k.apply(Ask::on(Lands { body: 2, from: BLOCK }, work, Intent::ChangesFaces));
    assert_eq!(
        outcome(&k, 2, landed),
        fresh(Rounded { side: 14.0, radius: 2.0 }),
        "a body changed under its key was answered from memory"
    );
    // hundreds of other blends, each of its own size, then the first again
    for step in 0..300_u32 {
        let leg = 0.05 + 0.01 * f64::from(step);
        let edge = k.edge(BLOCK, Point3 { x: 14.0, y: 7.0, z: 14.0 });
        let bevel = Work::Chamfer(ChamferAsk {
            overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
            edges: EdgeChoice::Named { edges: vec![edge] },
            size: ChamferSize::Equal { leg: Length::mm(leg) },
            sets: Vec::new(),
            turned: Vec::new(),
            chain: qymcad_kernel_port::ChainReach::Tangent,
            corner: qymcad_kernel_port::ChamferCorner::Flat,
            partial: qymcad_kernel_port::FilletPartial::Whole,
            spans: Vec::new(),
        });
        let _tried = k.trial(Ask::on(Lands { body: 4, from: BLOCK }, bevel, Intent::ChangesFaces));
    }
    let work = rounding(&k, Rounded { side: 14.0, radius: 2.0 });
    k.session().drop_body(BodyKey::from_bits(2));
    let landed = k.apply(Ask::on(Lands { body: 2, from: BLOCK }, work, Intent::ChangesFaces));
    assert_eq!(
        outcome(&k, 2, landed),
        fresh(Rounded { side: 14.0, radius: 2.0 }),
        "a blend asked after many others answered otherwise"
    );
}

/// A ROUNDING TRIED ON COPIES ANSWERS THE BUILD ON THE DOCUMENT: the window tries a command on a session of its own,
/// holding copies of the part's bodies loaded from their blobs, and Enter then builds the same node on the document's
/// session. The rounding is one the block refuses (R6 of four edges of a 10 mm cube), so each edge is tried alone at
/// smaller radii; the build after the trial is answered from the factory's memory, building no blend and no edge alone
/// where the trial built them. Measured in a test build while the memory was each session's own: the trial 0.31 s,
/// the build after it 0.27 s, all of it again.
#[test]
fn a_rounding_tried_on_copies_answers_the_build_on_the_document() {
    let mut document = Kernel::new();
    document.block(BLOCK, 10.0, Point3::ORIGIN);
    let edges: Vec<NameId> = [
        Point3 { x: 10.0, y: 5.0, z: 10.0 },
        Point3 { x: 0.0, y: 5.0, z: 10.0 },
        Point3 { x: 5.0, y: 0.0, z: 10.0 },
        Point3 { x: 5.0, y: 10.0, z: 10.0 },
    ]
    .into_iter()
    .map(|at| document.edge(BLOCK, at))
    .collect();
    let work = Work::Fillet(FilletAsk {
        spans: Vec::new(),
        partial: qymcad_kernel_port::FilletPartial::Whole,
        overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
        edges: EdgeChoice::Named { edges },
        radius: FilletRadius::Constant { radius: Length::mm(6.0) },
        chain: qymcad_kernel_port::ChainReach::Tangent,
        corner: qymcad_kernel_port::FilletCorner::Ball,
        section: qymcad_kernel_port::FilletSection::Circular,
        turned: Vec::new(),
    });
    let mut trial = document.beside();
    let copies = document.session().save_bodies(&[BodyKey::from_bits(BLOCK)]).expect("the block saved");
    trial.session().load_bodies(&copies).expect("the copies loaded");
    let worked = |k: &Kernel| Worked { blends: k.blends_built(), alone: k.edges_built_alone() };
    let before = worked(&document);
    let tried = trial.apply(Ask::on(Lands { body: 2, from: BLOCK }, work.clone(), Intent::ChangesFaces));
    let after_trial = worked(&document);
    let built = document.apply(Ask::on(Lands { body: 2, from: BLOCK }, work, Intent::ChangesFaces));
    let after_build = worked(&document);
    assert_eq!(tried.as_ref().err(), built.as_ref().err(), "the build answered otherwise than the trial");
    assert!(
        after_trial.blends + after_trial.alone > before.blends + before.alone,
        "GUARD: the trial built nothing: {before:?} -> {after_trial:?}"
    );
    assert_eq!(after_build, after_trial, "the build after the trial was not answered from the memory of the factory");
}

/// What the factory built of blends: whole, and an edge alone.
#[derive(Debug, PartialEq, Eq)]
struct Worked {
    blends: u64,
    alone: u64,
}

/// THE BODY A BLEND KEPT IS THE ONE THE DOOR CLEANED: a rounding of R3.999999 on the long top edge of a slab 4 wide
/// eats its top down to a strip 1e-6 wide, a crack the door takes out; asked again, the memo answers with the body
/// cleaned, and nothing is taken out a second time. Kept as the work made it, every answer was cleaned again (110 ms
/// of a 155 ms node of a fillet that leaves four cracks).
#[test]
fn a_blend_the_memo_answers_lands_with_no_crack_to_take_out_again() {
    let mut k = Kernel::new();
    let work = crate::contract::fixture::block_at(
        qymcad_math::Vec3 { x: 4.0, y: 20.0, z: 10.0 },
        Point3::ORIGIN,
        Combine::NewBody,
    );
    k.apply(Ask::new_body(BLOCK, work)).expect("the slab");
    let edge = k.edge(BLOCK, Point3 { x: 4.0, y: 10.0, z: 10.0 });
    let rounding = || {
        Work::Fillet(FilletAsk {
            spans: Vec::new(),
            partial: qymcad_kernel_port::FilletPartial::Whole,
            overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
            edges: EdgeChoice::Named { edges: vec![edge] },
            radius: FilletRadius::Constant { radius: Length::mm(3.999_999) },
            chain: qymcad_kernel_port::ChainReach::Tangent,
            corner: qymcad_kernel_port::FilletCorner::Ball,
            section: qymcad_kernel_port::FilletSection::Circular,
            turned: Vec::new(),
        })
    };
    let cracks = |k: &Kernel| k.notes().iter().filter(|n| n.step == "clean/slivers").count();
    k.notes();
    k.apply(Ask::on(Lands { body: 2, from: BLOCK }, rounding(), Intent::ChangesFaces)).expect("the rounding");
    assert_eq!(cracks(&k), 1, "setup: the rounding leaves a crack the door takes out");
    k.apply(Ask::on(Lands { body: 3, from: BLOCK }, rounding(), Intent::ChangesFaces)).expect("the rounding again");
    assert_eq!(cracks(&k), 0, "the body the memo answered with still had a crack to take out");
    assert_eq!(k.volume(3).to_bits(), k.volume(2).to_bits(), "the answer lands as the first build did");
}

/// The plate 40 x 30 x 4 the rounding of edges added one by one stands on.
fn plate(k: &mut Kernel) {
    let work = crate::contract::fixture::block_at(
        qymcad_math::Vec3 { x: 40.0, y: 30.0, z: 4.0 },
        Point3::ORIGIN,
        Combine::NewBody,
    );
    k.apply(Ask::new_body(BLOCK, work)).expect("the plate");
}

/// A rounding R10 of the edges of the plate whose middles stand at `at`.
fn rounding_at(k: &Kernel, at: &[Point3]) -> Work {
    Work::Fillet(FilletAsk {
        spans: Vec::new(),
        partial: qymcad_kernel_port::FilletPartial::Whole,
        overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
        edges: EdgeChoice::Named { edges: at.iter().map(|p| k.edge(BLOCK, *p)).collect() },
        radius: FilletRadius::Constant { radius: Length::mm(10.0) },
        chain: qymcad_kernel_port::ChainReach::Tangent,
        corner: qymcad_kernel_port::FilletCorner::Ball,
        section: qymcad_kernel_port::FilletSection::Circular,
        turned: Vec::new(),
    })
}

#[test]
fn an_edge_added_to_a_rounding_whose_edges_do_not_take_together_builds_no_edge_alone_again() {
    // two upright edges of the plate and its top edge at the front, 4 mm high, each take R10 alone - the top one rolled
    // on its far edge - and not together; together they take R4, what the faces of the top edge are measured to hold.
    // The group refuses, saying so, and each edge is tried alone once
    let upright = |x: f64, y: f64| Point3 { x, y, z: 2.0 };
    let first = [upright(0.0, 0.0), upright(40.0, 0.0), Point3 { x: 20.0, y: 0.0, z: 4.0 }];
    let added = [first[0], first[1], first[2], upright(40.0, 30.0)];
    let mut k = Kernel::new();
    plate(&mut k);
    let work = rounding_at(&k, &first);
    let before = k.edges_built_alone();
    let landed = k.apply(Ask::on(Lands { body: 2, from: BLOCK }, work, Intent::ChangesFaces));
    assert!(
        matches!(&landed, Err(refused) if matches!(refused.reason, RefusalReason::FilletRadiusTooBig { .. })),
        "setup: the rounding of three edges that take R10 each alone and R4 together: {landed:?}"
    );
    let built_first = k.edges_built_alone() - before;
    assert_eq!(built_first, 3, "setup: of three edges at R10 each is built alone once");
    // the edge added by a click: the same body asked with one edge more, landed as the next trial would
    let work = rounding_at(&k, &added);
    let before = k.edges_built_alone();
    let again = k.apply(Ask::on(Lands { body: 3, from: BLOCK }, work, Intent::ChangesFaces));
    let built = k.edges_built_alone() - before;
    let again = outcome(&k, 3, again);
    // a fresh session tries the edges side by side on its pool of two, and one on a single thread one after another:
    // all three answer alike
    for threads in [2, 1] {
        let mut fresh = Kernel::with_threads(ThreadCount::new(threads));
        plate(&mut fresh);
        let work = rounding_at(&fresh, &added);
        let alone = fresh.apply(Ask::on(Lands { body: 3, from: BLOCK }, work, Intent::ChangesFaces));
        let alone = outcome(&fresh, 3, alone);
        assert_eq!(again, alone, "the rounding with an edge added answers otherwise than a fresh session on {threads}");
    }
    // the others were built alone already
    assert_eq!(built, 1, "an edge added built {built} edges alone, not itself only");
    // the top edge at the back added, which takes R10 alone as the front one does: built alone, it and no other
    let named = [first[0], first[1], first[2], Point3 { x: 20.0, y: 30.0, z: 4.0 }];
    let work = rounding_at(&k, &named);
    let before = k.edges_built_alone();
    let _named = k.apply(Ask::on(Lands { body: 4, from: BLOCK }, work, Intent::ChangesFaces));
    let built = k.edges_built_alone() - before;
    assert_eq!(built, 1, "a top edge added built {built} edges alone, not itself only");
}

/// What the rounding R1 of the three edges at the corner of the plate at the origin, its corner as `corner` asks, takes
/// off the plate, landed as `body`.
fn corner_taken(k: &mut Kernel, body: u64, corner: qymcad_kernel_port::FilletCorner) -> f64 {
    let at =
        [Point3 { x: 20.0, y: 0.0, z: 0.0 }, Point3 { x: 0.0, y: 15.0, z: 0.0 }, Point3 { x: 0.0, y: 0.0, z: 2.0 }];
    let work = Work::Fillet(FilletAsk {
        spans: Vec::new(),
        partial: qymcad_kernel_port::FilletPartial::Whole,
        overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
        edges: EdgeChoice::Named { edges: at.iter().map(|p| k.edge(BLOCK, *p)).collect() },
        radius: FilletRadius::Constant { radius: Length::mm(1.0) },
        chain: qymcad_kernel_port::ChainReach::Tangent,
        corner,
        section: qymcad_kernel_port::FilletSection::Circular,
        turned: Vec::new(),
    });
    k.apply(Ask::on(Lands { body, from: BLOCK }, work, Intent::ChangesFaces)).expect("the rounding of the corner");
    k.volume(BLOCK) - k.volume(body)
}

/// A ROUNDING WITH ITS CORNER SET BACK IS KEPT APART FROM ONE MEETING THERE: the three edges at a corner of the plate
/// rounded R1 with their corner as they meet, then set back 3, then met again, on one session - the setback takes off
/// more than the ball, and the third answers as the first, never one memory for both.
#[test]
fn a_rounding_set_back_at_its_corner_is_never_answered_by_the_memory_of_one_met_there() {
    let mut k = Kernel::new();
    plate(&mut k);
    let met = corner_taken(&mut k, 2, qymcad_kernel_port::FilletCorner::Ball);
    let set_back = corner_taken(&mut k, 3, qymcad_kernel_port::FilletCorner::Setback { distance: Length::mm(3.0) });
    let again = corner_taken(&mut k, 4, qymcad_kernel_port::FilletCorner::Ball);
    assert!(set_back > met + 1e-6, "set back 3 took off {set_back} mm^3, the ball {met}");
    assert_eq!(again.to_bits(), met.to_bits(), "the ball asked again took off {again}, not {met}");
}
