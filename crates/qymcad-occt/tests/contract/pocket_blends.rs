//! A pocket whose last rounding the kernel refused, loaded as its document saved it: its three bottom edges
//! rounded together, on the body as saved and on the body of the rounding before rebuilt. Reported behaviour: a long and
//! a short bottom edge rounded R2 together built, and with the arc between them added the rounding was refused.

use qymcad_kernel_port::{
    BlendOverflow, BodyBlob, BodyBlobs, BodyKey, ChainReach, EdgeChoice, FilletAsk, FilletCorner, FilletPartial,
    FilletRadius, FilletSection, Intent, NameId, RadiusAt, RadiusTransition, ShapeBytes, Work,
};
use qymcad_math::{Length, Point3};

use super::fixture::{Ask, Kernel, Lands};

/// The pocket as saved before its last rounding: its upright corner rounded R2 down to a point at its top.
const BEFORE_LAST: u64 = 65_536_000;

/// The pocket before the rounding of its upright corner.
const BEFORE_CORNER: u64 = 65_470_464;

/// The bottom edges of the pocket its last rounding takes, by their middles.
struct Bottom {
    /// The long edge.
    long: Point3,
    /// The arc between the long and the short edge.
    arc: Point3,
    /// The short edge.
    short: Point3,
}

/// The bottom edges of the pocket.
const BOTTOM: Bottom = Bottom {
    long: Point3 { x: -1.5, y: -27.0, z: 0.0 },
    arc: Point3 { x: 55.121_3, y: -26.121_3, z: 0.0 },
    short: Point3 { x: 56.0, y: -8.5, z: 0.0 },
};

/// The body `key` of the pocket loaded into a kernel, as its document saved it; none where the sample is not on
/// this machine.
fn loaded(key: u64) -> Option<Kernel> {
    let file = crate::private_samples::sample(&format!("derived/test_ff_on_edge_3/{key}.qymb"))?;
    let bytes = std::fs::read(&file).expect("the body of the sample reads");
    let mut k = Kernel::new();
    let blobs = BodyBlobs { blobs: vec![BodyBlob { body: BodyKey::from_bits(key), shape: ShapeBytes::new(bytes) }] };
    k.session().load_bodies(&blobs).expect("the body loads");
    Some(k)
}

/// A rounding of `edges` at `radius`, reaching as `chain` asks.
fn rounding(edges: Vec<NameId>, radius: FilletRadius, chain: ChainReach) -> Work {
    Work::Fillet(FilletAsk {
        spans: Vec::new(),
        partial: FilletPartial::Whole,
        overflow: BlendOverflow::Auto,
        edges: EdgeChoice::Named { edges },
        radius,
        chain,
        corner: FilletCorner::Ball,
        section: FilletSection::Circular,
        turned: Vec::new(),
    })
}

/// The three bottom edges of the pocket rounded R2 together as `lands` says, reaching as `chain` asks: none where it is
/// built sound, else what was refused.
fn bottom_refused(k: &mut Kernel, lands: Lands, chain: ChainReach) -> Option<String> {
    let edges = [BOTTOM.long, BOTTOM.arc, BOTTOM.short].iter().map(|at| k.edge(lands.from, *at)).collect();
    let radius = FilletRadius::Constant { radius: Length::mm(2.0) };
    if let Err(refused) = k.apply(Ask::on(lands, rounding(edges, radius, chain), Intent::ChangesFaces)) {
        return Some(format!("{chain:?}: {:?}", refused.reason));
    }
    (!k.sound(lands.body)).then(|| format!("{chain:?}: built not sound"))
}

/// THE THREE BOTTOM EDGES OF A POCKET TAKE A ROUNDING OF TWO TOGETHER, on the body its document saved -
/// which holds the strip the rounding of its upright corner left - reaching the edges asked and their tangent chain,
/// each landed as a body of its own.
#[test]
fn the_three_bottom_edges_of_a_pocket_take_a_rounding_of_two_together() {
    let Some(mut k) = loaded(BEFORE_LAST) else { return };
    let asked = bottom_refused(&mut k, Lands { body: BEFORE_LAST + 7, from: BEFORE_LAST }, ChainReach::Asked);
    let tangent = bottom_refused(&mut k, Lands { body: BEFORE_LAST + 8, from: BEFORE_LAST }, ChainReach::Tangent);
    let faults: Vec<String> = asked.into_iter().chain(tangent).collect();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE ROUNDING OF A POCKET CORNER DOWN TO A POINT LEAVES A BODY ITS BOTTOM EDGES ROUND ON: the upright corner
/// rounded R2 to 0 at its top, as the document asks, and the three bottom edges rounded R2 together on what it made.
#[test]
fn the_rounding_of_a_pocket_corner_down_to_a_point_leaves_a_body_its_bottom_edges_round_on() {
    let Some(mut k) = loaded(BEFORE_CORNER) else { return };
    let upright = k.edge(BEFORE_CORNER, Point3 { x: 56.0, y: 27.0, z: 22.0 });
    let slant = k.edge(BEFORE_CORNER, Point3 { x: 54.803_032_429_012_92, y: 27.0, z: 27.594_723_023_212_754 });
    let top = Point3 { x: 51.691_595_339_052_03, y: 27.0, z: 29.756_605_354_625_02 };
    let radius = FilletRadius::Varied {
        default: Length::mm(2.0),
        at: vec![RadiusAt { at: top, radius: Length::mm(0.0) }],
        along: Vec::new(),
        transition: RadiusTransition::Smooth,
    };
    let corner = BEFORE_CORNER + 7;
    let work = rounding(vec![upright, slant], radius, ChainReach::Asked);
    k.apply(Ask::on(Lands { body: corner, from: BEFORE_CORNER }, work, Intent::ChangesFaces))
        .expect("the corner rounds");
    let refused = bottom_refused(&mut k, Lands { body: corner + 7, from: corner }, ChainReach::Asked);
    assert!(refused.is_none(), "{refused:?}");
}
