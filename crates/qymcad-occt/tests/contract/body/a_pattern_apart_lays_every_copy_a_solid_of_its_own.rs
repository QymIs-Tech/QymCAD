//! A PATTERN APART LAYS EVERY COPY A SOLID OF ITS OWN, the source left out and left as it is: copies that touch (cubes
//! of 5 stepped 5), copies that cut one another (cylinders of R5 and 10 high stepped 3) and copies that stand apart
//! (cubes of 5 stepped 20) all come out as many solids as copies past the source, each of the volume of the body
//! copied - nothing united, nothing lost where two overlap - and the source keeps its volume.

use qymcad_kernel_port::{Answer, BodyKey, Combine, Intent, PatternAsk, PatternJoins, Question, Work};
use qymcad_math::{Placement, Point3, Vec3};

use crate::contract::fixture::{Ask, Kernel, Lands, Rod, block_work, rod_at};

/// The body copied.
const BODY: u64 = 1;
/// The pattern.
const OUT: u64 = 2;
/// How near a volume stands to the one worked out, as a share of it.
const WITHIN: f64 = 1e-6;

/// A row: the body copied, its volume, the step between copies and how many placements, the source counted.
struct Row {
    what: &'static str,
    body: Work,
    each: f64,
    step: f64,
    placements: u32,
}

#[test]
fn a_pattern_apart_lays_every_copy_a_solid_of_its_own_and_leaves_its_source() {
    let cylinder = std::f64::consts::PI * 25.0 * 10.0;
    let cube = |step: f64, placements: u32, what: &'static str| Row {
        what,
        body: block_work(5.0, Point3::ORIGIN, Combine::NewBody),
        each: 125.0,
        step,
        placements,
    };
    let rows = [
        cube(5.0, 6, "6 cubes of 5 touching"),
        cube(20.0, 4, "4 cubes of 5 apart"),
        cube(20.0, 2, "one copy of a cube"),
        Row {
            what: "10 cylinders of R5 overlapping",
            body: rod_at(Rod { radius: 5.0, height: 10.0 }, Point3::ORIGIN, Combine::NewBody),
            each: cylinder,
            step: 3.0,
            placements: 10,
        },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let mut k = Kernel::new();
        k.apply(Ask::new_body(BODY, row.body)).expect("the body");
        let copies = (0..row.placements)
            .map(|n| Placement::shift(Vec3 { x: f64::from(n) * row.step, y: 0.0, z: 0.0 }))
            .collect();
        let pattern = Work::Pattern(PatternAsk { copies, joins: PatternJoins::Apart });
        if let Err(refused) = k.apply(Ask::on(Lands { body: OUT, from: BODY }, pattern, Intent::Places)) {
            faults.push(format!("{}: refused {:?}", row.what, refused.reason));
            continue;
        }
        let solids = k.ask(&Question::SolidCount { body: BodyKey::from_bits(OUT) });
        let want = row.placements - 1;
        if !matches!(solids, Answer::SolidCount(count) if count == want) {
            faults.push(format!("{}: {solids:?}, not {want} solids", row.what));
        }
        let volume = k.volume(OUT);
        let whole = f64::from(want) * row.each;
        if (volume - whole).abs() > WITHIN * whole {
            faults.push(format!("{}: {volume} mm^3, not {whole}", row.what));
        }
        let source = k.volume(BODY);
        if (source - row.each).abs() > WITHIN * row.each {
            faults.push(format!("{}: the source holds {source} mm^3, not {}", row.what, row.each));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
