//! A BLEND OF THE EDGES PICKED STOPS AT THEIR ENDS: on a block of 20 whose four upright edges are rounded R3, the rim
//! of the top is one tangent chain of four lines and four arcs. A blend of one or two of its lines, asked to reach the
//! picked edges only, lands sound and takes off the section of the blend along the 14 mm of each line - a rounding R1
//! (1 - pi / 4) mm^2, a bevel of 1 half a square millimetre - and nothing past the ends it stopped at: each end is cut
//! square by a flat cap across the blend, as a pro-CAD's blend stopped at a vertex; asked along the tangent chain it
//! takes the whole rim, more than the picked lines. On a plain
//! block, whose edges no tangent edge runs on from, the two reaches land the same body.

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

/// A blend of the top: its form and the section it takes off a straight edge, mm^2.
#[derive(Clone, Copy, Debug)]
enum Form {
    /// A rounding of `SIZE`.
    Round,
    /// A bevel of two legs of `SIZE`.
    Bevel,
    /// A bevel of legs `SIZE` and half of it.
    TwoLegs,
    /// A bevel of a leg of `SIZE` at 30 deg to its face: the other leg `SIZE` tan(30 deg).
    LegAndAngle,
}

/// The angle of [`Form::LegAndAngle`], deg.
const LEANING: f64 = 30.0;

impl Form {
    /// The section the blend takes off a straight edge between two square faces, mm^2.
    fn section(self) -> f64 {
        match self {
            Form::Round => SIZE * SIZE * (1.0 - PI / 4.0),
            Form::Bevel => SIZE * SIZE / 2.0,
            Form::TwoLegs => SIZE * (SIZE / 2.0) / 2.0,
            Form::LegAndAngle => SIZE * SIZE * LEANING.to_radians().tan() / 2.0,
        }
    }

    /// The work of the blend of `edges` reaching `chain`.
    fn work(self, edges: Vec<NameId>, chain: ChainReach) -> Work {
        let edges = EdgeChoice::Named { edges };
        match self {
            Form::Round => Work::Fillet(FilletAsk {
                spans: Vec::new(),
                partial: qymcad_kernel_port::FilletPartial::Whole,
                overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
                edges,
                radius: FilletRadius::Constant { radius: Length::mm(SIZE) },
                chain,
                corner: qymcad_kernel_port::FilletCorner::Ball,
                section: qymcad_kernel_port::FilletSection::Circular,
                turned: Vec::new(),
            }),
            Form::Bevel | Form::TwoLegs | Form::LegAndAngle => {
                let from = qymcad_kernel_port::ReferenceFace::FirstSide;
                let size = match self {
                    Form::TwoLegs => {
                        ChamferSize::TwoLegs { first: Length::mm(SIZE), second: Length::mm(SIZE / 2.0), from }
                    }
                    Form::LegAndAngle => ChamferSize::LegAndAngle {
                        leg: Length::mm(SIZE),
                        angle: qymcad_math::Angle::degrees(LEANING),
                        from,
                    },
                    Form::Round | Form::Bevel => ChamferSize::Equal { leg: Length::mm(SIZE) },
                };
                Work::Chamfer(ChamferAsk {
                    overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
                    edges,
                    size,
                    sets: Vec::new(),
                    turned: Vec::new(),
                    chain,
                    corner: qymcad_kernel_port::ChamferCorner::Flat,
                    partial: qymcad_kernel_port::FilletPartial::Whole,
                    spans: Vec::new(),
                })
            }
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
        spans: Vec::new(),
        partial: qymcad_kernel_port::FilletPartial::Whole,
        overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
        edges: EdgeChoice::Named { edges: uprights },
        radius: FilletRadius::Constant { radius: Length::mm(UPRIGHT) },
        chain: ChainReach::Tangent,
        corner: qymcad_kernel_port::FilletCorner::Ball,
        section: qymcad_kernel_port::FilletSection::Circular,
        turned: Vec::new(),
    });
    k.apply(Ask::on(Lands { body: POSTS, from: BLOCK }, work, Intent::ChangesFaces)).expect("the posts");
}

/// The volume `blend` takes off `from`, or the refusal said; a body it lands looser than the tolerance a sound body is
/// held to (`tol::HELD`) is said as such - a stopped end inside a chain left 3.2e-3 mm, the bevel 3.8e-3.
fn taken(k: &mut Kernel, from: u64, blend: Blend) -> Result<f64, String> {
    let edges = blend.pick.middles().into_iter().map(|at| k.edge(from, at)).collect();
    let work = blend.form.work(edges, blend.chain);
    k.session().drop_body(qymcad_kernel_port::BodyKey::from_bits(OUT));
    match k.apply(Ask::on(Lands { body: OUT, from }, work, Intent::ChangesFaces)) {
        Ok(_) => {
            let answer =
                k.ask(&qymcad_kernel_port::Question::Tolerance { body: qymcad_kernel_port::BodyKey::from_bits(OUT) });
            let qymcad_kernel_port::Answer::Tolerance(t) = answer else {
                return Err(format!("the tolerance not answered: {answer:?}"));
            };
            if t.mm > qymcad_math::tol::HELD.mm {
                return Err(format!("landed at a tolerance of {} mm, past {:?}", t.mm, qymcad_math::tol::HELD));
            }
            Ok(k.volume(from) - k.volume(OUT))
        }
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
fn a_blend_of_the_lines_picked_of_a_tangent_rim_takes_off_their_section_cut_square_at_each_end() {
    let mut faults = Vec::new();
    for form in [Form::Round, Form::Bevel, Form::TwoLegs, Form::LegAndAngle] {
        for pick in [Pick::Front, Pick::FrontAndBack] {
            let mut k = Kernel::new();
            posts(&mut k);
            let lines = f64::from(u8::try_from(pick.middles().len()).expect("a few lines"));
            let want = form.section() * (SIDE - 2.0 * UPRIGHT) * lines;
            match taken(&mut k, POSTS, Blend { form, pick, chain: ChainReach::Asked }) {
                Ok(off) if (off - want).abs() <= want * SAME_SHARE => {}
                Ok(off) => {
                    faults.push(format!("{form:?} {pick:?} picked only: took off {off} mm^3, not {want}, cut square"));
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
    for form in [Form::Round, Form::Bevel, Form::TwoLegs, Form::LegAndAngle] {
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

/// THE EDGES A BLEND TAKES ARE KNOWN BEFORE IT IS BUILT: the top front line of the block with its uprights rounded,
/// asked along tangent edges, takes the whole rim of the top - its four lines and four arcs, every one at the height of
/// the top - and asked alone takes itself only; asked twice, the same answer; and the edges the kernel then rounds
/// along the chain are the ones it answered (a rounding of all of them takes the volume of a rounding of the line
/// asked).
#[test]
fn the_edges_a_blend_takes_along_its_chain_are_known_before_it_is_built() {
    let mut k = Kernel::new();
    posts(&mut k);
    let line = k.edge(POSTS, Point3 { x: SIDE / 2.0, y: 0.0, z: SIDE });
    let ask = |k: &Kernel, chain: ChainReach| {
        let question = qymcad_kernel_port::Question::BlendChain {
            body: qymcad_kernel_port::BodyKey::from_bits(POSTS),
            edges: vec![line],
            chain,
        };
        let answer = k.ask(&question);
        let qymcad_kernel_port::Answer::BlendChain(edges) = answer else { panic!("the chain answered {answer:?}") };
        edges
    };
    let along = ask(&k, ChainReach::Tangent);
    let picked_only = ask(&k, ChainReach::Asked);
    let top: Vec<NameId> =
        k.edges(POSTS).into_iter().filter(|e| (e.edge.middle.z - SIDE).abs() < 1e-6).map(|e| e.edge.name).collect();
    let mut faults = Vec::new();
    if along.len() != 8 || along.iter().any(|edge| !top.contains(edge)) {
        faults.push(format!("along tangent edges: {} edges, not the 8 of the rim of the top", along.len()));
    }
    if picked_only != vec![line] {
        faults.push(format!("the line asked only: {picked_only:?}, not the line"));
    }
    if ask(&k, ChainReach::Tangent) != along {
        faults.push("asked twice, another answer".to_owned());
    }
    let rounded = |k: &mut Kernel, edges: Vec<NameId>, body: u64| {
        let work = Work::Fillet(FilletAsk {
            spans: Vec::new(),
            partial: qymcad_kernel_port::FilletPartial::Whole,
            overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
            edges: EdgeChoice::Named { edges },
            radius: FilletRadius::Constant { radius: Length::mm(1.0) },
            chain: ChainReach::Tangent,
            corner: qymcad_kernel_port::FilletCorner::Ball,
            section: qymcad_kernel_port::FilletSection::Circular,
            turned: Vec::new(),
        });
        k.apply(Ask::on(Lands { body, from: POSTS }, work, Intent::ChangesFaces)).expect("the rounding");
        k.volume(body)
    };
    let of_line = rounded(&mut k, vec![line], OUT);
    let of_chain = rounded(&mut k, along, OUT + 1);
    if (of_line - of_chain).abs() > 1e-6 {
        faults.push(format!("the line along its chain took {of_line} mm^3, the chain answered {of_chain}"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
