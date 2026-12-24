//! A FACE OF A FREE FORM IS REFUSED IN ITS OWN WORDS: a chamfer and an engraving asked on a face that is not flat say
//! the part is a free form where no face of it is known flat or round, and keep the words of a wrong pick where one is.

use qymcad_cam::{Fingerprint, OwnOutlines, PartSource, ShapeSource};
use qymcad_doc::{BodyRef, BodySlot, IdAlloc, Name};
use qymcad_kernel_port::NodeKey;
use qymcad_math::{Bits128, Rotation3, Span3, Vec3};
use qymcad_mesh::{Mesh, Triangle, TriangleIndex};
use qymcad_rebuild::{GivenFace, drawn_faces};

use super::*;

/// A corner cut off a cube of 10: three flat sides, and the slope between them.
fn corner() -> Mesh {
    let points = vec![
        Point3::ORIGIN,
        Point3 { x: 10.0, y: 0.0, z: 0.0 },
        Point3 { x: 0.0, y: 10.0, z: 0.0 },
        Point3 { x: 0.0, y: 0.0, z: 10.0 },
    ];
    let triangles = [[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]].map(Triangle::from).to_vec();
    Mesh::new(points, triangles).expect("four corners")
}

/// The kinds the two faces of the corner are told as.
#[derive(Clone, Copy)]
struct Told {
    /// Of the bottom and the side at y = 0, which bend by a quarter turn: the face picked.
    bent: Option<SurfaceKind>,
    /// Of the two sides left.
    rest: Option<SurfaceKind>,
}

/// The corner drawn as two faces of the kinds `told`.
fn drawn_as(told: Told) -> Arc<Drawn> {
    let face = |places: [u32; 2], kind: Option<SurfaceKind>| {
        let triangles = places.map(TriangleIndex::new).to_vec();
        GivenFace { triangles, kind, axis: None }
    };
    let faces = vec![face([0, 1], told.bent), face([2, 3], told.rest)];
    Arc::new(drawn_faces(corner(), NodeKey::from_bits(1), faces).expect("the faces lie in the mesh"))
}

/// A part standing where its source does.
fn part() -> ImportedPart {
    let mut ids = IdAlloc::past(1, None);
    let component = ids.fresh();
    let body = BodyRef { node: ids.fresh(), slot: BodySlot { index: 0 } };
    ImportedPart {
        source: PartSource { component, shape: ShapeSource::Body(body) },
        name: Name::Given(String::from("Part")),
        print: Fingerprint { recipe: Bits128::of(1), shape: Bits128::of(1) },
        imports: 1,
        placed: Placement::IDENTITY,
        extent: Span3 { min: Point3::ORIGIN, max: Point3 { x: 10.0, y: 10.0, z: 10.0 } },
        outline: Vec::new(),
        sides: OwnOutlines::default(),
        laid_by: Vec3::ZERO,
        turned: Angle::ZERO,
        tipped: Rotation3::IDENTITY,
    }
}

/// The words the bent face of `drawn` is refused in for a cut asking `curves`.
fn refused(drawn: &Arc<Drawn>, curves: CurvesAsk) -> Phrase {
    let bent = drawn.built.faces()[0].name;
    let picked = CopyPicked { part: PartCopyId::of_raw(0), faces: vec![bent], edges: Vec::new() };
    let imported = part();
    let copy = PickedCopy { picked, imported: &imported, drawn: Arc::clone(drawn), index: CopyIndex::walked(drawn) };
    let Err(refused) = copy_loops(&copy, LoopsAsk { curves, from: SetupSide::Top }) else {
        panic!("a bent face gave loops to {curves:?}")
    };
    refused.phrase()
}

#[test]
fn a_bent_face_is_refused_as_of_a_free_form_only_where_no_face_is_known_flat_or_round() {
    let free = Some(SurfaceKind::Free);
    let none = Told { bent: None, rest: None };
    for told in [none, Told { bent: free, ..none }, Told { bent: free, rest: free }] {
        let drawn = drawn_as(told);
        assert!(of_free_form(&drawn), "{:?}", drawn.faces);
        for curves in [CurvesAsk::LINE, CurvesAsk::CHAMFER] {
            assert_eq!(refused(&drawn, curves), ChainSaid::FreeForm.phrase(), "{curves:?} on {:?}", drawn.faces);
        }
    }
    let round = [SurfaceKind::Cylinder, SurfaceKind::Cone, SurfaceKind::Sphere, SurfaceKind::Torus];
    for known in round.into_iter().chain([SurfaceKind::Plane]) {
        let drawn = drawn_as(Told { bent: free, rest: Some(known) });
        assert!(!of_free_form(&drawn), "{:?}", drawn.faces);
        assert_eq!(refused(&drawn, CurvesAsk::LINE), ChainSaid::FaceNotFlat.phrase(), "beside a {known:?}");
        assert_eq!(refused(&drawn, CurvesAsk::CHAMFER), CamRefusal::ChainNotLevel.phrase(), "beside a {known:?}");
    }
}
