//! A RADIUS OF ZERO AT A VERTEX BRINGS A ROUNDING TO A POINT: the top front edge of a block of 10 rounded R2 at one end
//! and zero at the other runs linearly from 2 to a point and lands sound; rounded R2 along, it lands as asked, no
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
        edges: EdgeChoice::Named { edges: vec![edge] },
        radius,
        chain: ChainReach::Asked,
        corner: FilletCorner::Ball,
        section: qymcad_kernel_port::FilletSection::Circular,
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
            let to_a_point = FilletRadius::AtVertices {
                default: Length::mm(r),
                at: vec![RadiusAt { at: Point3 { x, y: 0.0, z: 10.0 }, radius: Length::mm(0.0) }],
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
