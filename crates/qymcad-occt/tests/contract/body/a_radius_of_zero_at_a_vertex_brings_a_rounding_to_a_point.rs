//! A RADIUS OF ZERO AT A VERTEX BRINGS A ROUNDING TO A POINT: the top front edge of a block of 10 rounded R2 at one end
//! and zero at the other runs from 2 to a point and lands sound; rounded R2 along, it lands as asked, no
//! run-out said. Holds the one rounding of an edge the probes of the body ask and read back ([`rounded`]).

use std::f64::consts::PI;

use qymcad_kernel_port::{
    Answer, BodyKey, ChainReach, EdgeChoice, FilletAsk, FilletCorner, FilletRadius, Intent, LandingNote, Question,
    RadiusAt, Validity, Work,
};
use qymcad_math::{Length, Point3};

use crate::contract::fixture::{Ask, Kernel, Lands};

/// The block.
const BODY: u64 = 1;
/// The body a rounding of [`rounded`] lands.
pub(crate) const OUT: u64 = 3;

/// What a rounding of `radius` of the edge of `body` nearest `at`, the edge alone, came to as [`OUT`]: its notes, the
/// body sound or not, and the volume it took off; or the refusal said.
pub(crate) fn rounded(k: &mut Kernel, body: u64, at: Point3, radius: FilletRadius) -> Result<Came, String> {
    let edge = k.edge(body, at);
    let work = Work::Fillet(FilletAsk {
        spans: Vec::new(),
        partial: qymcad_kernel_port::FilletPartial::Whole,
        overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
        edges: EdgeChoice::Named { edges: vec![edge] },
        radius,
        chain: ChainReach::Asked,
        corner: FilletCorner::Ball,
        section: qymcad_kernel_port::FilletSection::Circular,
        turned: Vec::new(),
    });
    let landed = k
        .apply(Ask::on(Lands { body: OUT, from: body }, work, Intent::ChangesFaces))
        .map_err(|refusal| format!("{:?}", refusal.reason))?;
    let sound = k.ask(&Question::Validity { body: BodyKey::from_bits(OUT) });
    Ok(Came {
        notes: landed.notes,
        sound: matches!(sound, Answer::Validity(Validity::Sound)),
        taken: k.volume(body) - k.volume(OUT),
    })
}

/// What a rounding came to.
#[derive(Debug)]
pub(crate) struct Came {
    /// What the landing said of it.
    pub(crate) notes: Vec<LandingNote>,
    /// Whether the body the check reads is sound.
    pub(crate) sound: bool,
    /// The volume it took off, mm^3.
    pub(crate) taken: f64,
}

impl Came {
    /// Whether it ran out to nothing at an end.
    pub(crate) fn ran_out(&self) -> bool {
        self.notes.iter().any(|note| matches!(note, LandingNote::RanOut { .. }))
    }
}

/// The end of the top front edge of the block a radius of zero is set at.
#[derive(Clone, Copy, Debug)]
enum End {
    /// At x = 0.
    Left,
    /// At x = 10.
    Right,
}

/// How much more a rounding running from r to a point takes than its sections integrated along the edge, as a share of
/// them: the kernel rolls a ball whose section across the edge leans by the slope of the law. Measured: 0.061810 at R1,
/// 0.061809 at R2 and 0.061807 to 0.061808 at R3, either end alike.
const SLOPE_TAKES: f64 = 0.061_809;
/// How far the share measured may stand from [`SLOPE_TAKES`].
const SLOPE_WITHIN: f64 = 1e-5;

/// ZERO AT EITHER END OF A BLOCK'S EDGE, AT EVERY RADIUS: the top front edge of a block of 10 rounded from r at one end
/// to a point at the other lands sound and takes the share of the square of the radius taken across it integrated along
/// it, 10 (1 - pi/4) r^2 / 3, and the lean of its sections more ([`SLOPE_TAKES`]); rounded r along, 10 (1 - pi/4) r^2
/// to a millionth.
#[test]
fn zero_at_either_end_of_an_edge_brings_its_rounding_to_a_point_at_every_radius() {
    let front = Point3 { x: 5.0, y: 0.0, z: 10.0 };
    let mut off = Vec::new();
    for r in [1.0, 2.0, 3.0] {
        let mut k = Kernel::new();
        k.block(BODY, 10.0, Point3::ORIGIN);
        let whole = 10.0 * r * r * (1.0 - PI / 4.0);
        match rounded(&mut k, BODY, front, FilletRadius::Constant { radius: Length::mm(r) }) {
            Ok(came) if came.sound && !came.ran_out() && (came.taken - whole).abs() < 1e-6 => {}
            other => off.push(format!("R{r} along: {other:?}, not {whole}")),
        }
        for end in [End::Left, End::Right] {
            let x = match end {
                End::Left => 0.0,
                End::Right => 10.0,
            };
            let to_a_point = FilletRadius::Varied {
                default: Length::mm(r),
                at: vec![RadiusAt { at: Point3 { x, y: 0.0, z: 10.0 }, radius: Length::mm(0.0) }],
                along: Vec::new(),
                transition: qymcad_kernel_port::RadiusTransition::Smooth,
            };
            let want = whole / 3.0;
            match rounded(&mut k, BODY, front, to_a_point) {
                Ok(came) if came.sound && ((came.taken - want) / want - SLOPE_TAKES).abs() <= SLOPE_WITHIN => {}
                other => off.push(format!("R{r} to a point at {end:?}: {other:?}, not about {want}")),
            }
        }
    }
    assert!(off.is_empty(), "{}", off.join("\n"));
}

/// THE RADII AT THE VERTICES OF AN EDGE LAND AT THOSE VERTICES, whichever way the body walks the edge: every edge of a
/// block of 10 rounded zero at its end nearer the origin and R2 at the other comes to a point at the first - the
/// corner of the block stays a vertex of the body - and takes the corner off at the second. Reported behaviour: on an
/// edge the body walks backward the radii changed ends (1 asked at x = 0 and 3 at x = 40, the rounding 2.976 at x = 1).
#[test]
fn the_radii_at_the_vertices_of_every_edge_land_at_those_vertices() {
    let mut k = Kernel::new();
    k.apply(Ask::new_body(
        BODY,
        crate::contract::fixture::block_work(10.0, Point3::ORIGIN, qymcad_kernel_port::Combine::NewBody),
    ))
    .expect("the block");
    let edges = k.edges(BODY);
    let mut faults = Vec::new();
    let mut landed_as = OUT;
    for (i, info) in edges.iter().enumerate() {
        let Some(first) = info.polyline.first().copied() else { continue };
        let Some(last) = info.polyline.last().copied() else { continue };
        let key = |p: Point3| p.x + p.y + p.z;
        let near = if key(first) < key(last) { first } else { last };
        let far = if key(first) < key(last) { last } else { first };
        landed_as += 1;
        let radius = FilletRadius::Varied {
            default: Length::mm(2.0),
            at: vec![RadiusAt { at: near, radius: Length::mm(0.0) }, RadiusAt { at: far, radius: Length::mm(2.0) }],
            along: Vec::new(),
            transition: qymcad_kernel_port::RadiusTransition::Smooth,
        };
        let work = Work::Fillet(FilletAsk {
            spans: Vec::new(),
            partial: qymcad_kernel_port::FilletPartial::Whole,
            overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
            edges: EdgeChoice::Named { edges: vec![info.edge.name] },
            radius,
            chain: ChainReach::Asked,
            corner: FilletCorner::Ball,
            section: qymcad_kernel_port::FilletSection::Circular,
            turned: Vec::new(),
        });
        let landed = match k.apply(Ask::on(Lands { body: landed_as, from: BODY }, work, Intent::ChangesFaces)) {
            Ok(landed) => landed,
            Err(refused) => {
                faults.push(format!("edge {i}: refused {:?}", refused.reason));
                continue;
            }
        };
        let stands = |p: Point3| landed.vertices.iter().any(|v| v.at.distance(p) < 1e-6);
        if !stands(near) || stands(far) {
            faults.push(format!("edge {i}: the corner at zero stands {}, at R2 {}", stands(near), stands(far)));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
