//! A thread is cut where it fits and refused where it does not: an M10 on a rod of 10 builds, takes the rod in and
//! leaves less than it; an M20 on the same rod, a thread longer than the rod, a groove 4.9 deep on a radius of 5 (a
//! pitch of 8, past 0.95 of the radius) and one 12.3 deep (a pitch of 20) are refused, each for its own reason; a
//! coarse pitch of 5, its groove 3.1 deep and sharp, is built.

use qymcad_curve2::thread::{Hand, Pitch, ThreadSide, ThreadStandard};
use qymcad_doc::{
    ByStandard, Combine, FeatureKind, HelixRun, Id, Node, PrimitiveFeature, PrimitiveShape, ThreadFeature, ThreadPitch,
    ThreadSize, TopoRef, Value,
};
use qymcad_math::{Length, Placement};

use crate::bench::Bench;
use crate::kit::{Came, made_node, make};

/// A rod of radius 5 and 20 high on the table, its node.
fn rod(bench: &mut Bench) -> Id<Node> {
    made_node(
        bench,
        FeatureKind::Primitive(PrimitiveFeature {
            shape: PrimitiveShape::Cylinder { radius: Value::literal(5.0), height: Value::literal(20.0) },
            placement: Placement::IDENTITY,
            combine: Combine::NewBody,
        }),
    )
}

/// A thread of the table: its nominal, its pitch, the length it runs, and whether it builds.
struct Cut {
    name: &'static str,
    nominal: Length,
    pitch: Pitch,
    length: Length,
    builds: Builds,
}

/// What a thread of the table comes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Builds {
    /// Built, the rod taken in.
    Yes,
    /// Refused for the reason named.
    No(&'static str),
}

/// The thread of `cut` on the top rim of the rod `on`.
fn thread(bench: &Bench, on: Id<Node>, cut: &Cut) -> FeatureKind {
    let lit = Value::literal;
    let rim = bench.edges_at(on, 20.0).first().copied().expect("the top rim of the rod");
    FeatureKind::Thread(ThreadFeature {
        source: Bench::body_ref(on),
        rim: TopoRef::picks(vec![bench.pick(on, rim)]),
        size: ThreadSize {
            standard: ThreadStandard::MetricIso,
            nominal: lit(cut.nominal.mm),
            pitch: match cut.pitch {
                Pitch::Given(pitch) => ThreadPitch::Given(lit(pitch.mm)),
                Pitch::Standard => ThreadPitch::Standard,
            },
            fit: lit(0.0),
            crest_radius: ByStandard::Standard,
            root_radius: ByStandard::Standard,
            profile_angle: lit(60.0),
            depth: ByStandard::Standard,
            starts: lit(1.0),
            hand: Hand::Right,
            side: ThreadSide::External,
        },
        run: HelixRun { length: lit(cut.length.mm), lead_in: lit(0.0), lead_out: lit(0.0) },
    })
}

#[test]
fn a_thread_is_cut_where_it_fits_and_refused_where_it_does_not() {
    let mm = Length::mm;
    let pitch = |p: f64| Pitch::Given(Length::mm(p));
    let rows = [
        Cut { name: "M10 x 1.5 over 15", nominal: mm(10.0), pitch: pitch(1.5), length: mm(15.0), builds: Builds::Yes },
        Cut {
            name: "M20 on a rod of 10",
            nominal: mm(20.0),
            pitch: pitch(2.5),
            length: mm(15.0),
            builds: Builds::No("ThreadNotOfFace"),
        },
        Cut {
            name: "M10 over 30 on a rod of 20",
            nominal: mm(10.0),
            pitch: pitch(1.5),
            length: mm(30.0),
            builds: Builds::No("ThreadLongerThanFace"),
        },
        Cut {
            name: "M10 at a pitch of 8",
            nominal: mm(10.0),
            pitch: pitch(8.0),
            length: mm(15.0),
            builds: Builds::No("ThreadTooDeep"),
        },
        Cut {
            name: "M10 at a pitch of 20",
            nominal: mm(10.0),
            pitch: pitch(20.0),
            length: mm(15.0),
            builds: Builds::No("ThreadTooDeep"),
        },
        Cut {
            name: "M10 at a coarse pitch of 5",
            nominal: mm(10.0),
            pitch: pitch(5.0),
            length: mm(15.0),
            builds: Builds::Yes,
        },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let mut bench = Bench::new(&format!("ported-thread-{}", row.name.replace(' ', "-")));
        let on = rod(&mut bench);
        // the rod as laid, before the thread: what a groove cut leaves less of
        let whole = bench.node_volume(on);
        let spec = thread(&bench, on, &row);
        let came = make(&mut bench, spec);
        let fine = match (row.builds, &came) {
            (Builds::Yes, Came::Built(held)) => {
                held.bodies == 1 && held.volume < whole - 1.0 && bench.body(on).consumed_by.is_some()
            }
            (Builds::No(reason), Came::Refused(said)) => said.contains(reason),
            (Builds::Yes, Came::Refused(_)) | (Builds::No(_), Came::Built(_)) => false,
        };
        if !fine {
            faults.push(format!("{}: {came:?}, wanted {:?} (the rod holds {whole})", row.name, row.builds));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
