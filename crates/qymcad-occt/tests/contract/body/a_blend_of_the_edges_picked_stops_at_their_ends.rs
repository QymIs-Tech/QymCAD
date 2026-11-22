//! A BLEND OF THE EDGES PICKED STOPS AT THEIR ENDS: on a block of 20 whose four upright edges are rounded R3, the rim
//! of the top is one tangent chain of four lines and four arcs. A blend of one or two of its lines, asked to reach the
//! picked edges only, lands sound and takes off the section of the blend along the 14 mm of each line - a rounding R1
//! (1 - pi / 4) mm^2, a bevel of 1 half a square millimetre - and at each of the ends it stopped at no more than the
//! section along one size past the end: a bevel is cut square at the end, a rounding runs out on the arc beside it in
//! one face of its own; asked along the tangent chain it takes the whole rim, more than the picked lines. On a plain block, whose edges no tangent edge runs on from, the two
//! reaches land the same body.

use std::f64::consts::PI;

use qymcad_kernel_port::{
    ChainReach, ChamferAsk, ChamferSize, Combine, EdgeChoice, FilletAsk, FilletRadius, Intent, NameId, Work,
};
use qymcad_math::{Length, Point3, Vec3};

use crate::contract::fixture::{Ask, Kernel, Lands, block_at};

/// The block.
const BLOCK: u64 = 1;
/// The block with its upright edges rounded.
const POSTS: u64 = 2;
/// The blend of the picked edges.
const OUT: u64 = 3;

/// The side of the block, mm.
const SIDE: f64 = 20.0;
/// The radius its upright edges are rounded by, mm.
const UPRIGHT: f64 = 3.0;
/// The size of the blend of the top, mm.
const SIZE: f64 = 1.0;
/// How far two volumes of one blend may stand apart, as a share: the blend along a line is the exact surface of its
/// section, so its volume is exact to the tolerance of its faces.
const SAME_SHARE: f64 = 1e-6;
/// The most a stopped end may take off past the line, as a length along it in sizes of the blend: the run-out of a
/// rounding R1 on the arc R3 beside it took 0.086 mm^3 at each end, the section along 0.40 of its size; a bevel 0.
const RUN_OUT: f64 = 1.0;

/// A blend of the top: its form and the section it takes off a straight edge, mm^2.
#[derive(Clone, Copy, Debug)]
enum Form {
    /// A rounding of `SIZE`.
    Round,
    /// A bevel of two legs of `SIZE`.
    Bevel,
}

impl Form {
    /// The section the blend takes off a straight edge between two square faces, mm^2.
    fn section(self) -> f64 {
        match self {
            Form::Round => SIZE * SIZE * (1.0 - PI / 4.0),
            Form::Bevel => SIZE * SIZE / 2.0,
        }
    }

    /// The work of the blend of `edges` reaching `chain`.
    fn work(self, edges: Vec<NameId>, chain: ChainReach) -> Work {
        let edges = EdgeChoice::Named { edges };
        match self {
            Form::Round => Work::Fillet(FilletAsk {
                edges,
                radius: FilletRadius::Constant { radius: Length::mm(SIZE) },
                chain,
                corner: qymcad_kernel_port::FilletCorner::Ball,
                section: qymcad_kernel_port::FilletSection::Circular,
            }),
            Form::Bevel => Work::Chamfer(ChamferAsk {
                edges,
                size: ChamferSize::Equal { leg: Length::mm(SIZE) },
                chain,
                corner: qymcad_kernel_port::ChamferCorner::Flat,
            }),
        }
    }
}

/// The picks of the top's lines: by the middles of the lines picked.
#[derive(Clone, Copy, Debug)]
enum Pick {
    /// The front line.
    Front,
    /// The front and the back line, with an arc and a line between them each way.
    FrontAndBack,
}

impl Pick {
    /// The middles of the lines picked.
    fn middles(self) -> Vec<Point3> {
        let front = Point3 { x: SIDE / 2.0, y: 0.0, z: SIDE };
        let back = Point3 { x: SIDE / 2.0, y: SIDE, z: SIDE };
        match self {
            Pick::Front => vec![front],
            Pick::FrontAndBack => vec![front, back],
        }
    }
}

/// The block of `SIDE` landed as `BLOCK`.
fn block(k: &mut Kernel) {
    let work = block_at(Vec3 { x: SIDE, y: SIDE, z: SIDE }, Point3::ORIGIN, Combine::NewBody);
    k.apply(Ask::new_body(BLOCK, work)).expect("the block");
}

/// The block with its four upright edges rounded `UPRIGHT`, landed as `POSTS`.
fn posts(k: &mut Kernel) {
    block(k);
    let half = SIDE / 2.0;
    let uprights = [
        Point3 { x: 0.0, y: 0.0, z: half },
        Point3 { x: SIDE, y: 0.0, z: half },
        Point3 { x: 0.0, y: SIDE, z: half },
        Point3 { x: SIDE, y: SIDE, z: half },
    ]
    .into_iter()
    .map(|at| k.edge(BLOCK, at))
    .collect();
    let work = Work::Fillet(FilletAsk {
        edges: EdgeChoice::Named { edges: uprights },
        radius: FilletRadius::Constant { radius: Length::mm(UPRIGHT) },
        chain: ChainReach::Tangent,
        corner: qymcad_kernel_port::FilletCorner::Ball,
        section: qymcad_kernel_port::FilletSection::Circular,
    });
    k.apply(Ask::on(Lands { body: POSTS, from: BLOCK }, work, Intent::ChangesFaces)).expect("the posts");
}

/// The volume `blend` takes off `from`, or the refusal said.
fn taken(k: &mut Kernel, from: u64, blend: Blend) -> Result<f64, String> {
    let edges = blend.pick.middles().into_iter().map(|at| k.edge(from, at)).collect();
    let work = blend.form.work(edges, blend.chain);
    k.session().drop_body(qymcad_kernel_port::BodyKey::from_bits(OUT));
    match k.apply(Ask::on(Lands { body: OUT, from }, work, Intent::ChangesFaces)) {
        Ok(_) => Ok(k.volume(from) - k.volume(OUT)),
        Err(refused) => Err(format!("refused {:?}", refused.reason)),
    }
}

/// One blend asked: its form, the lines picked and how far it reaches.
#[derive(Clone, Copy, Debug)]
struct Blend {
    /// The form.
    form: Form,
    /// The lines.
    pick: Pick,
    /// The reach.
    chain: ChainReach,
}

#[test]
fn a_blend_of_the_lines_picked_of_a_tangent_rim_takes_off_their_section_and_at_most_a_size_past_each_end() {
    let mut faults = Vec::new();
    for form in [Form::Round, Form::Bevel] {
        for pick in [Pick::Front, Pick::FrontAndBack] {
            let mut k = Kernel::new();
            posts(&mut k);
            let lines = f64::from(u8::try_from(pick.middles().len()).expect("a few lines"));
            let want = form.section() * (SIDE - 2.0 * UPRIGHT) * lines;
            let most = want + form.section() * SIZE * RUN_OUT * 2.0 * lines;
            match taken(&mut k, POSTS, Blend { form, pick, chain: ChainReach::Asked }) {
                Ok(off) if off >= want * (1.0 - SAME_SHARE) && off <= most => {}
                Ok(off) => {
                    faults.push(format!("{form:?} {pick:?} picked only: took off {off} mm^3, not {want} to {most}"));
                }
                Err(said) => faults.push(format!("{form:?} {pick:?} picked only: {said}")),
            }
            match taken(&mut k, POSTS, Blend { form, pick, chain: ChainReach::Tangent }) {
                Ok(off) if off > want * (1.0 + 1e-3) => {}
                Ok(off) => faults.push(format!("{form:?} {pick:?} along the chain: took off {off}, not past {want}")),
                Err(said) => faults.push(format!("{form:?} {pick:?} along the chain: {said}")),
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn on_a_block_no_tangent_edge_runs_on_from_the_two_reaches_take_off_alike() {
    let mut faults = Vec::new();
    for form in [Form::Round, Form::Bevel] {
        for pick in [Pick::Front, Pick::FrontAndBack] {
            let mut k = Kernel::new();
            block(&mut k);
            let asked = taken(&mut k, BLOCK, Blend { form, pick, chain: ChainReach::Asked });
            let chain = taken(&mut k, BLOCK, Blend { form, pick, chain: ChainReach::Tangent });
            let alike = asked.as_ref().is_ok_and(|a| chain.as_ref().is_ok_and(|c| ((a - c) / c).abs() <= SAME_SHARE));
            if !alike {
                faults.push(format!("{form:?} {pick:?}: picked only {asked:?}, along the chain {chain:?}"));
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
