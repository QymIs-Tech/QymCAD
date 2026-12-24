//! DAMAGED INPUT IS REFUSED, NEVER A CRASH: the bytes of a STEP file, an IGES file, a saved body and an imported shape,
//! seeded and damaged every way a file is damaged (bits flipped, cut short, a run of garbage spliced in, a stretch
//! repeated), and meshes of loose, repeated, flat and far-flung triangles, are each read or refused in words. What does
//! come through lands as a sound body or is refused; the process lives through every case.

use std::sync::Arc;

use qymcad_kernel_port::{
    Answer, BodyBlob, BodyBlobs, BodyKey, ExactFormat, ExchangeSource, ExportNode, ExportTree, ImportAsk, Intent,
    LengthUnit, MeshAsk, NeverStop, Question, RecogniseAsk, ShapeBytes, Validity, Work,
};
use qymcad_math::{Angle, Length, Placement, Point3, Relative};
use qymcad_mesh::{Mesh, Triangle, VertexIndex};

use super::fixture::{Ask, Kernel};

/// How many damaged copies of each kind of bytes are read.
const CASES: u64 = 40;

/// A small seeded generator (64-bit linear congruential, the constants of Knuth's MMIX): every run reads the same
/// damaged bytes.
struct Seeded {
    /// The state.
    state: u64,
}

impl Seeded {
    /// The generator of `seed`.
    fn new(seed: u64) -> Seeded {
        Seeded { state: seed ^ 0x9e37_79b9_7f4a_7c15 }
    }

    /// The next 64 bits.
    fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        self.state
    }

    /// A place below `len`, or 0 for none.
    fn below(&mut self, len: usize) -> usize {
        let len = u64::try_from(len).unwrap_or(u64::MAX).max(1);
        usize::try_from(self.next() % len).unwrap_or(0)
    }

    /// A byte.
    fn byte(&mut self) -> u8 {
        self.next().to_le_bytes()[7]
    }
}

/// `bytes` damaged by the case's seed: one of the four ways a file is damaged, chosen by the seed.
fn damaged(bytes: &[u8], seed: &mut Seeded) -> Vec<u8> {
    let mut out = bytes.to_vec();
    match seed.next() % 4 {
        0 => {
            for _ in 0..=seed.below(8) {
                let at = seed.below(out.len());
                if let Some(b) = out.get_mut(at) {
                    *b ^= 1 << (seed.next() % 8);
                }
            }
        }
        1 => out.truncate(seed.below(out.len())),
        2 => {
            let at = seed.below(out.len());
            let garbage: Vec<u8> = (0..=seed.below(64)).map(|_| seed.byte()).collect();
            out.splice(at..at, garbage);
        }
        _ => {
            let from = seed.below(out.len());
            let to = (from + 1 + seed.below(256)).min(out.len());
            let stretch = out[from..to].to_vec();
            out.splice(from..from, stretch);
        }
    }
    out
}

/// The faults of what came through a reader, landed: a body that is not sound.
pub(crate) fn landed_sound(k: &mut Kernel, shape: ShapeBytes, body: u64) -> Option<String> {
    let work = Work::LandImport(ImportAsk { shape, scale: Relative::of(1.0) });
    let landed = k.apply(Ask { intent: Intent::ChangesFaces, ..Ask::new_body(body, work) }).ok()?;
    let validity = k.ask(&Question::Validity { body: landed.body });
    let kept = landed.notes.iter().any(|n| matches!(n, qymcad_kernel_port::LandingNote::KeptAsItCame { .. }));
    (matches!(validity, Answer::Validity(Validity::Broken)) && !kept)
        .then(|| String::from("a damaged shape landed broken without a word"))
}

/// A holed block written as `format`.
pub(crate) fn written(k: &mut Kernel, format: ExactFormat) -> Vec<u8> {
    k.block(1, 10.0, Point3::ORIGIN);
    let tree = ExportTree {
        nodes: vec![ExportNode {
            name: String::from("fuzzed"),
            parent: None,
            place: Placement::IDENTITY,
            body: Some(BodyKey::from_bits(1)),
            same_as: None,
            colour: None,
            face_colours: vec![],
        }],
    };
    k.session().write(&tree, format, LengthUnit::Millimetre).expect("written")
}

#[test]
fn damaged_exchange_files_are_read_or_refused_never_a_crash() {
    let mut faults = Vec::new();
    for format in [ExactFormat::Step, ExactFormat::Iges] {
        let mut k = Kernel::new();
        let sound = written(&mut k, format);
        for case in 0..CASES {
            let mut seed = Seeded::new(case);
            let bytes = damaged(&sound, &mut seed);
            let read = k.session().read(&ExchangeSource::Bytes { bytes: Arc::from(bytes) }, format, &NeverStop);
            let Ok(tree) = read else { continue };
            for (place, solid) in (10_u64..).zip(tree.solids) {
                faults.extend(landed_sound(&mut k, solid.shape, place).map(|f| format!("{format:?} case {case}: {f}")));
                k.session().drop_body(BodyKey::from_bits(place));
            }
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
fn damaged_body_bytes_load_or_are_refused_never_a_crash() {
    let mut faults = Vec::new();
    let mut k = Kernel::new();
    k.block(1, 10.0, Point3::ORIGIN);
    let sound = k.session().save_bodies(&[BodyKey::from_bits(1)]).expect("saved");
    let bytes = sound.blobs[0].shape.bytes().to_vec();
    for case in 0..CASES {
        let mut seed = Seeded::new(1000 + case);
        let shape = ShapeBytes::new(damaged(&bytes, &mut seed));
        let blobs = BodyBlobs { blobs: vec![BodyBlob { body: BodyKey::from_bits(2), shape: shape.clone() }] };
        if k.session().load_bodies(&blobs).is_ok() {
            let mesh = k.session().mesh(BodyKey::from_bits(2));
            let asked = k.session().ask(&Question::Volume { body: BodyKey::from_bits(2) });
            if mesh.is_ok() != asked.is_ok() {
                faults
                    .push(format!("case {case}: a loaded body answers a question and not its mesh, or the other way"));
            }
            k.session().drop_body(BodyKey::from_bits(2));
        }
        faults.extend(landed_sound(&mut k, shape, 3).map(|f| format!("import case {case}: {f}")));
        k.session().drop_body(BodyKey::from_bits(3));
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// A mesh of `points` and `corners`, or none where the mesh itself refuses them.
fn mesh_of(points: Vec<Point3>, corners: &[[u32; 3]]) -> Option<Mesh> {
    let triangles = corners.iter().map(|c| Triangle { corners: c.map(VertexIndex::new) }).collect();
    Mesh::new(points, triangles).ok()
}

#[test]
fn degenerate_meshes_are_made_bodies_or_refused_never_a_crash() {
    let mut cases: Vec<Mesh> = Vec::new();
    for case in 0..CASES {
        let mut seed = Seeded::new(5000 + case);
        let count = 3 + seed.below(30);
        let spread = [1e-9, 1.0, 1e6][seed.below(3)];
        let points: Vec<Point3> = (0..count)
            .map(|_| {
                let mut c = || (f64::from(seed.byte()) - 128.0) * spread;
                Point3 { x: c(), y: c(), z: c() }
            })
            .collect();
        let last = u32::try_from(count - 1).unwrap_or(0);
        let corners: Vec<[u32; 3]> = (0..=seed.below(40))
            .map(|_| {
                let mut i = || u32::try_from(seed.below(count)).unwrap_or(0).min(last);
                [i(), i(), i()]
            })
            .collect();
        cases.extend(mesh_of(points, &corners));
    }
    // flat: every point on one plane; repeated: one triangle many times
    let flat = vec![Point3::ORIGIN, Point3 { x: 1.0, y: 0.0, z: 0.0 }, Point3 { x: 0.0, y: 1.0, z: 0.0 }];
    cases.extend(mesh_of(flat.clone(), &[[0, 1, 2], [0, 2, 1]]));
    cases.extend(mesh_of(flat, &[[0, 1, 2]; 8]));
    let mut k = Kernel::new();
    for mesh in cases {
        let mesh = Arc::new(mesh);
        let made = Work::FromMesh(MeshAsk { mesh: mesh.clone() });
        let seen = Work::Recognise(RecogniseAsk {
            mesh,
            tolerance: Relative::of(1.0),
            sharp: Angle::degrees(30.0),
            within: Length::mm(0.0),
        });
        for work in [made, seen] {
            if let Ok(landed) = k.apply(Ask { intent: Intent::ChangesFaces, ..Ask::new_body(1, work) }) {
                // what came through is a body the kernel answers of
                let kind = k.session().ask(&Question::Kind { body: landed.body });
                assert!(kind.is_ok(), "a body made of a degenerate mesh answers no question: {kind:?}");
            }
            k.session().drop_body(BodyKey::from_bits(1));
        }
    }
}
