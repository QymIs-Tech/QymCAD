//! THE KINDS A RECOGNITION COUNTS ARE THE KINDS OF THE FACES IT BUILDS: the count of a mesh the person reads before
//! Enter ([`qymcad_kernel_port::KernelSession::recognised_kinds`]) and the faces of the body the same recognition
//! builds, over the display meshes of a block, a cylinder, a cone, a sphere and a torus - every round kind the same
//! number, the free forms built the free forms, screws and coils counted, and with no region left as mesh the planes
//! built the planes counted (a region left as mesh goes in as its triangles, some of which drop out or meet on one
//! plane, so its planes are not counted exactly).

use std::sync::Arc;

use qymcad_kernel_port::{
    BlockSize, KindCounts, NeverStop, PrimitiveShape, RecogniseAsk, RecognisedKinds, SurfaceKind, Work,
};
use qymcad_math::work::{WorkKind, counted};
use qymcad_math::{Angle, Length, Relative};

use crate::contract::bodies::{primitive, recognised};
use crate::contract::fixture::{Ask, Kernel};

/// The primitive meshed.
const MESHED: u64 = 1;
/// The body recognised from its mesh.
const BUILT: u64 = 2;

/// The shapes meshed, mm.
fn shapes() -> [PrimitiveShape; 5] {
    let mm = Length::mm;
    [
        PrimitiveShape::Block { size: BlockSize { x: mm(30.0), y: mm(20.0), z: mm(10.0) } },
        PrimitiveShape::Cylinder { radius: mm(8.0), height: mm(20.0) },
        PrimitiveShape::Cone { bottom: mm(10.0), top: mm(4.0), height: mm(12.0) },
        PrimitiveShape::Sphere { radius: mm(9.0) },
        PrimitiveShape::Torus { ring: mm(20.0), tube: mm(5.0) },
    ]
}

/// The faces of `kind` among those of the body built.
fn built_of(k: &Kernel, kind: SurfaceKind) -> u32 {
    let faces = k.faces(BUILT).into_iter().filter(|face| face.kind == kind).count();
    u32::try_from(faces).unwrap_or(u32::MAX)
}

/// The counts a recognition gives the faces of the body it builds, by the kind the kernel reads each face as.
fn wanted(kinds: &RecognisedKinds) -> KindCounts {
    let c = kinds.counts;
    KindCounts {
        plane: if c.mesh == 0 { c.plane } else { 0 },
        free: c.free + c.helix + c.coil,
        helix: 0,
        coil: 0,
        mesh: 0,
        ..c
    }
}

#[test]
fn the_kinds_a_recognition_counts_are_the_kinds_of_the_faces_it_builds() {
    let mut faults = Vec::new();
    for shape in shapes() {
        let mut k = Kernel::new();
        let landed = match k.apply(Ask::new_body(MESHED, primitive(shape))) {
            Ok(landed) => landed,
            Err(refusal) => {
                faults.push(format!("{shape:?}: the primitive refused: {:?}", refusal.reason));
                continue;
            }
        };
        let mesh = landed.built.mesh().clone();
        let ask = RecogniseAsk {
            mesh: Arc::new(mesh.clone()),
            tolerance: Relative::of(1.0),
            sharp: Angle::degrees(30.0),
            within: Length::mm(0.0),
        };
        let counted = match k.session().recognised_kinds(&ask, &NeverStop) {
            Ok(counted) => counted,
            Err(refusal) => {
                faults.push(format!("{shape:?}: the count refused: {:?}", refusal.reason));
                continue;
            }
        };
        if let Err(refusal) = k.apply(Ask::new_body(BUILT, recognised(mesh))) {
            faults.push(format!("{shape:?}: the recognition refused: {:?}", refusal.reason));
            continue;
        }
        let want = wanted(&counted);
        let built = KindCounts {
            plane: if counted.counts.mesh == 0 { built_of(&k, SurfaceKind::Plane) } else { 0 },
            cylinder: built_of(&k, SurfaceKind::Cylinder),
            cone: built_of(&k, SurfaceKind::Cone),
            sphere: built_of(&k, SurfaceKind::Sphere),
            torus: built_of(&k, SurfaceKind::Torus),
            free: built_of(&k, SurfaceKind::Free),
            ..KindCounts::default()
        };
        if built != want {
            faults.push(format!("{shape:?}: counted {counted:?}, built {built:?}"));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// THE COUNT BEFORE ENTER IS THE RECOGNITION ENTER BUILDS: asked of one session and built by another of the same
/// factory, the mesh is fitted once - and again at another tolerance, or of another mesh.
#[test]
fn a_mesh_counted_is_built_with_no_recognition_of_its_own() {
    let mut k = Kernel::new();
    let shape = PrimitiveShape::Cylinder { radius: Length::mm(8.0), height: Length::mm(20.0) };
    let mesh = k.apply(Ask::new_body(MESHED, primitive(shape))).expect("a cylinder").built.mesh().clone();
    let ask = |tolerance: f64| RecogniseAsk {
        mesh: Arc::new(mesh.clone()),
        tolerance: Relative::of(tolerance),
        sharp: Angle::degrees(30.0),
        within: Length::mm(0.0),
    };
    let mut beside = k.beside();
    let counted_first = counted(|| beside.session().recognised_kinds(&ask(1.0), &NeverStop).expect("the count"));
    let fits = counted_first.work.of(WorkKind::RunMade);
    assert!(fits > 0, "GUARD: the fits of a recognition are counted");
    let built = counted(|| k.apply(Ask::new_body(BUILT, Work::Recognise(ask(1.0)))).expect("the build"));
    assert_eq!(built.work.of(WorkKind::RunMade), 0, "the build fitted the mesh again");
    let other =
        counted(|| k.session().recognised_kinds(&ask(2.0), &NeverStop).expect("the count at another tolerance"));
    assert!(other.work.of(WorkKind::RunMade) > 0, "another tolerance was answered by the recognition of the first");
}
