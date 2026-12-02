//! THE QUESTIONS OF A FACE: the normal of a face's surface, read at the middle of the surface's own bounds.

use qymcad_kernel_port::{
    Answer, BodyKey, EdgeChoice, FaceAxis, FaceOn, FilletAsk, FilletRadius, Intent, Question, SurfaceKind, Work,
};
use qymcad_math::{Length, Point3, Vec3};

use super::fixture::{Ask, Kernel, Lands};

/// The cylinder, and the block the rounded one is made of.
const BLOCK: u64 = 1;

/// A block with its edges filleted.
const ROUNDED: u64 = 2;

/// THE NORMAL OF A FACE'S SURFACE is read at the middle of the surface's own parameter bounds, the face's trimming not
/// read: on the side of a cylinder of the origin it points along -X (u = pi of the cylinder's own frame), on a plane it
/// is the plane's normal, and on the quarter rounds of a filleted block it stands across the round's axis though not
/// at the middle of the round (where [`qymcad_kernel_port::FaceInfo::normal`] is read).
#[test]
fn the_normal_of_a_surface_is_read_at_the_middle_of_its_own_bounds() {
    let mut k = Kernel::new();
    k.cylinder(BLOCK);
    for face in k.faces(BLOCK) {
        let surface = face.surface_normal.expect("every face of a cylinder has a normal").get();
        let want = match face.kind {
            SurfaceKind::Cylinder => Vec3 { x: -1.0, y: 0.0, z: 0.0 },
            SurfaceKind::Plane | SurfaceKind::Cone | SurfaceKind::Sphere | SurfaceKind::Torus | SurfaceKind::Free => {
                face.normal.get()
            }
        };
        assert!((surface - want).length() < 1e-9, "{:?} face: {surface:?}, want {want:?}", face.kind);
    }

    k.block(BLOCK + 10, 20.0, Point3 { x: 0.0, y: 0.0, z: 0.0 });
    let work = Work::Fillet(FilletAsk {
        spans: Vec::new(),
        partial: qymcad_kernel_port::FilletPartial::Whole,
        overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
        edges: EdgeChoice::Every,
        radius: FilletRadius::Constant { radius: Length::mm(2.0) },
        chain: qymcad_kernel_port::ChainReach::Tangent,
        corner: qymcad_kernel_port::FilletCorner::Ball,
        section: qymcad_kernel_port::FilletSection::Circular,
        turned: Vec::new(),
    });
    k.apply(Ask::on(Lands { body: ROUNDED, from: BLOCK + 10 }, work, Intent::ChangesFaces)).expect("a filleted block");
    let mut rounds = 0;
    let mut elsewhere = 0;
    for face in k.faces(ROUNDED) {
        let surface = face.surface_normal.expect("every face of a filleted block has a normal").get();
        match face.kind {
            SurfaceKind::Plane => {
                assert!(
                    (surface - face.normal.get()).length() < 1e-9,
                    "a plane: {surface:?} against {:?}",
                    face.normal
                );
            }
            SurfaceKind::Cylinder => {
                let on = FaceOn { body: BodyKey::from_bits(ROUNDED), face: face.name };
                let Answer::FaceAxis(FaceAxis::Axis { axis }) = k.ask(&Question::FaceAxis { face: on }) else {
                    panic!("a quarter round with no axis")
                };
                assert!(
                    surface.dot(axis.direction.get()).abs() < 1e-9,
                    "a round's surface normal {surface:?} along its axis {axis:?}"
                );
                rounds += 1;
                if (surface - face.normal.get()).length() > 1e-3 {
                    elsewhere += 1;
                }
            }
            // the corners of a block filleted at every edge are spheres, which this check does not read
            SurfaceKind::Cone | SurfaceKind::Sphere | SurfaceKind::Torus | SurfaceKind::Free => {}
        }
    }
    assert_eq!(rounds, 12, "a block of 12 edges filleted has 12 quarter rounds");
    assert!(elsewhere > 0, "every quarter round has its surface normal at its own middle: the face's bounds were read");
}
