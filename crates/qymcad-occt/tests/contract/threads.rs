//! THREADS EQUAL ONE: the same document built on a budget of one thread and on a budget of several gives the same
//! bodies, bit for bit in their volumes, with the same names and the same meshes.

use qymcad_kernel_port::{
    Answer, BodyKey, BoxReading, Combine, EdgeChoice, FilletAsk, FilletRadius, Intent, Landed, NameId, Question, Work,
};
use qymcad_math::{Box3, Length, Point3};
use qymcad_threads::ThreadCount;

use super::fixture::{Ask, Kernel, Lands};

/// What a build gives that must not depend on the threads: the volume's bits, the names, the triangle count.
#[derive(Debug, PartialEq, Eq)]
struct Outcome {
    /// The bits of the exact volume.
    volume: u64,
    /// The face names, in the order of the mesh.
    faces: Vec<NameId>,
    /// The edge names, in the order of the mesh.
    edges: Vec<NameId>,
    /// How many triangles the mesh holds.
    triangles: usize,
}

/// A kernel holding a block 10 (body 1) and the block with every edge rounded R1 (body 2), and the landing of body 2.
struct Rounded {
    /// The kernel.
    k: Kernel,
    /// The landing of the rounded block.
    landed: Landed,
}

/// The rounded block on a budget of `threads`.
fn rounded(threads: ThreadCount) -> Rounded {
    let mut k = Kernel::with_threads(threads);
    k.block(1, 10.0, Point3 { x: 0.0, y: 0.0, z: 0.0 });
    let fillet = Work::Fillet(FilletAsk {
        spans: Vec::new(),
        partial: qymcad_kernel_port::FilletPartial::Whole,
        overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
        edges: EdgeChoice::Every,
        radius: FilletRadius::Constant { radius: Length::mm(1.0) },
        chain: qymcad_kernel_port::ChainReach::Tangent,
        corner: qymcad_kernel_port::FilletCorner::Ball,
        section: qymcad_kernel_port::FilletSection::Circular,
        turned: Vec::new(),
    });
    let landed: Landed =
        k.apply(Ask::on(Lands { body: 2, from: 1 }, fillet, Intent::ChangesFaces)).expect("the fillet");
    Rounded { k, landed }
}

/// A block with every edge rounded, on a budget of `threads`.
fn built(threads: ThreadCount) -> Outcome {
    let Rounded { k, landed } = rounded(threads);
    Outcome {
        volume: k.volume(2).to_bits(),
        faces: landed.built.faces().iter().map(|f| f.name).collect(),
        edges: landed.built.edges().iter().map(|e| e.name).collect(),
        triangles: landed.built.mesh().triangles().len(),
    }
}

#[test]
fn a_build_on_several_threads_equals_the_build_on_one() {
    assert_eq!(built(ThreadCount::ONE), built(ThreadCount::new(4)), "the threads changed the body");
}

/// The bits of the corners of the exact box of the rounded block (26 faces: planes, cylinders, spheres), on a budget
/// of `threads`: the faces are boxed on the pool when there is one.
fn exact_box(threads: ThreadCount) -> Vec<u64> {
    let Rounded { k, .. } = rounded(threads);
    let answer = k.ask(&Question::Bounds { body: BodyKey::from_bits(2), reading: BoxReading::Exact });
    let Answer::Bounds(Box3::Spanned(span)) = answer else { panic!("a bounds question answered {answer:?}") };
    [span.min.x, span.min.y, span.min.z, span.max.x, span.max.y, span.max.z].map(f64::to_bits).to_vec()
}

#[test]
fn the_exact_box_on_several_threads_equals_the_box_on_one() {
    assert_eq!(exact_box(ThreadCount::ONE), exact_box(ThreadCount::new(4)), "the threads changed the exact box");
}

/// What the door's cleaning of a crack gives that must not depend on the threads: how many cracks it noted taking out,
/// and the bits of the volume of the body cleaned.
#[derive(Debug, PartialEq, Eq)]
struct Cleaned {
    /// The notes of cracks taken out.
    cracks: usize,
    /// The bits of the exact volume.
    volume: u64,
}

/// A slab 4 wide whose long top edge is rounded R3.999999, eating its top down to a strip 1e-6 wide - a crack the door
/// finds among the faces and takes out - on a budget of `threads`: the faces are asked on the pool when there is one,
/// and the check of soundness runs there too.
fn cleaned(threads: ThreadCount) -> Cleaned {
    let mut k = Kernel::with_threads(threads);
    let slab = crate::contract::fixture::block_at(
        qymcad_math::Vec3 { x: 4.0, y: 20.0, z: 10.0 },
        Point3::ORIGIN,
        Combine::NewBody,
    );
    k.apply(Ask::new_body(1, slab)).expect("the slab");
    let edge = k.edge(1, Point3 { x: 4.0, y: 10.0, z: 10.0 });
    let rounding = Work::Fillet(FilletAsk {
        spans: Vec::new(),
        partial: qymcad_kernel_port::FilletPartial::Whole,
        overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
        edges: EdgeChoice::Named { edges: vec![edge] },
        radius: FilletRadius::Constant { radius: Length::mm(3.999_999) },
        chain: qymcad_kernel_port::ChainReach::Tangent,
        corner: qymcad_kernel_port::FilletCorner::Ball,
        section: qymcad_kernel_port::FilletSection::Circular,
        turned: Vec::new(),
    });
    k.notes();
    k.apply(Ask::on(Lands { body: 2, from: 1 }, rounding, Intent::ChangesFaces)).expect("the rounding");
    Cleaned { cracks: k.notes().iter().filter(|n| n.step == "clean/slivers").count(), volume: k.volume(2).to_bits() }
}

#[test]
fn a_crack_is_taken_out_on_several_threads_as_on_one() {
    let one = cleaned(ThreadCount::ONE);
    assert_eq!(one.cracks, 1, "setup: the rounding leaves a crack the door takes out");
    assert_eq!(one, cleaned(ThreadCount::new(4)), "the threads changed the cleaning");
}
