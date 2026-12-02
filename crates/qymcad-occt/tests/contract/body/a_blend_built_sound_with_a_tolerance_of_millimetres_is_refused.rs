//! A BLEND BUILT SOUND WITH A TOLERANCE OF MILLIMETRES IS REFUSED, never landed: two bodies of reported faults the
//! kernel rounds sound but leaves a vertex tolerant by tens of millimetres or more - one, its edge between two planes
//! about (-23.25, -6.23, 10) rounded R0.5 and R1 (a vertex 54.4 mm tolerant, the body 9.5e-3 before), the other, its
//! two concave edges meeting at a vertex rounded R1.3 together (a vertex 3.9e4 tolerant) - are refused, or land a
//! sound body within the ceiling of a blend's result, 2e-2 mm. The bodies are not distributed: read from the private
//! samples, passed over without them. A wall of the first, as read, is built sound or refused for its tolerance.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use qymcad_kernel_port::{
    Answer, BodyKey, ChainReach, EdgeChoice, ExactFormat, ExchangeSource, FilletAsk, FilletCorner, FilletRadius,
    FilletSection, ImportAsk, Intent, Question, Validity, Work,
};
use qymcad_math::{Length, Point3, Relative};

use crate::contract::fixture::{Ask, Kernel, Lands};

/// The body read from a sample.
const BODY: u64 = 1;
/// The blend.
const OUT: u64 = 2;
/// The ceiling of the result of a blend, mm: `QYM_BLEND_RESULT_CEILING` of the bridge.
const CEILING: f64 = 2e-2;

/// The folder of the private samples: `QYMCAD_SAMPLES` where it is set, else `private/samples` of the tree.
fn samples() -> PathBuf {
    std::env::var_os("QYMCAD_SAMPLES")
        .map_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../private/samples"), PathBuf::from)
}

/// A body of a reported fault, the middles of the edges rounded together, and the radii they are rounded at in turn.
struct Fault {
    sample: &'static str,
    edges: Vec<Point3>,
    radii: Vec<f64>,
}

#[test]
fn a_blend_built_sound_with_a_vertex_tolerant_by_millimetres_is_refused_or_lands_within_the_ceiling() {
    let faults = [
        Fault {
            sample: "fc33433.step",
            edges: vec![Point3 { x: -23.254_336, y: -6.230_981, z: 10.0 }],
            radii: vec![0.5, 1.0],
        },
        Fault {
            sample: "occt1695.step",
            edges: vec![
                Point3 { x: 49.001_251, y: 0.0, z: -1.9 },
                Point3 { x: 48.558_126, y: -44.987_894, z: -2.456_458 },
            ],
            radii: vec![1.3],
        },
    ];
    let mut wrong = Vec::new();
    for fault in &faults {
        let path = samples().join(fault.sample);
        let Ok(bytes) = std::fs::read(&path) else {
            println!("PASSED OVER: the private sample {} is not in {}", fault.sample, samples().display());
            continue;
        };
        for radius in &fault.radii {
            let mut k = Kernel::new();
            let tree = k
                .session()
                .read(&ExchangeSource::Bytes { bytes: Arc::from(bytes.clone()) }, ExactFormat::Step)
                .expect("the sample read");
            let shape = tree.solids.first().expect("a solid").shape.clone();
            let land = Work::LandImport(ImportAsk { shape, scale: Relative::of(1.0) });
            k.apply(Ask { intent: Intent::ChangesFaces, ..Ask::new_body(BODY, land) }).expect("the body landed");
            let edges = fault.edges.iter().map(|at| k.edge(BODY, *at)).collect();
            let work = Work::Fillet(FilletAsk {
                spans: Vec::new(),
                partial: qymcad_kernel_port::FilletPartial::Whole,
                overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
                edges: EdgeChoice::Named { edges },
                radius: FilletRadius::Constant { radius: Length::mm(*radius) },
                chain: ChainReach::Tangent,
                corner: FilletCorner::Ball,
                section: FilletSection::Circular,
                turned: Vec::new(),
            });
            if k.apply(Ask::on(Lands { body: OUT, from: BODY }, work, Intent::ChangesFaces)).is_err() {
                continue;
            }
            let sound = k.ask(&Question::Validity { body: BodyKey::from_bits(OUT) });
            let tolerance = k.ask(&Question::Tolerance { body: BodyKey::from_bits(OUT) });
            let within = matches!(tolerance, Answer::Tolerance(t) if t.mm <= CEILING);
            if !matches!(sound, Answer::Validity(Validity::Sound)) || !within {
                wrong.push(format!("{} R{radius}: landed {sound:?}, tolerance {tolerance:?}", fault.sample));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A WALL OF A BODY LOOSER THAN A RESULT IS BUILT SOUND OR REFUSED FOR ITS TOLERANCE: the body of the first reported
/// fault, 9.5e-3 tolerant as read, opened at its highest face and walled 0.5 inward, comes out a sound wall holding less
/// than the body - its tolerances brought down to the ceiling of a result first - or is refused as a body too loose to
/// offset; never refused for another reason, where the offset took faces of a rounding for faces meeting at an angle.
#[test]
fn a_wall_of_a_body_looser_than_a_result_is_built_sound_or_refused_for_its_tolerance() {
    let path = samples().join("fc33433.step");
    let Ok(bytes) = std::fs::read(&path) else {
        println!("PASSED OVER: the private sample fc33433.step is not in {}", samples().display());
        return;
    };
    let mut k = Kernel::new();
    let tree = k
        .session()
        .read(&ExchangeSource::Bytes { bytes: Arc::from(bytes) }, ExactFormat::Step)
        .expect("the sample read");
    let shape = tree.solids.first().expect("a solid").shape.clone();
    let land = Work::LandImport(ImportAsk { shape, scale: Relative::of(1.0) });
    k.apply(Ask { intent: Intent::ChangesFaces, ..Ask::new_body(BODY, land) }).expect("the body landed");
    let top = k.faces(BODY).into_iter().max_by(|a, b| a.at.z.total_cmp(&b.at.z)).expect("a face").name;
    let work = Work::Shell(qymcad_kernel_port::ShellAsk {
        reach: ChainReach::Asked,
        thickness: Length::mm(0.5),
        side: qymcad_kernel_port::ShellSide::Inward,
        open: vec![top],
    });
    match k.apply(Ask::on(Lands { body: OUT, from: BODY }, work, Intent::ChangesFaces)) {
        Ok(_) => {
            let sound = k.ask(&Question::Validity { body: BodyKey::from_bits(OUT) });
            let wall = k.volume(OUT);
            let body = k.volume(BODY);
            assert!(matches!(sound, Answer::Validity(Validity::Sound)) && wall < body, "{sound:?}, {wall} of {body}");
        }
        Err(refused) => assert!(
            matches!(refused.reason, qymcad_kernel_port::RefusalReason::ToleranceOverCeiling { .. }),
            "refused for another reason: {:?}",
            refused.reason
        ),
    }
}
