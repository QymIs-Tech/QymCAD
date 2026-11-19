//! OBJ: the probes of the released reader.

use qymcad_io::FormatId;
use qymcad_math::Point3;
use qymcad_phrase::key;

use super::{Number, Sent, at, bodies, colour, corners, folder, mesh, name, read, read_beside, said, same_to_the_bit};

fn cube(at: f64) -> Vec<[f64; 3]> {
    let v = |x: f64, y: f64, z: f64| [at + x, y, z];
    vec![
        v(0.0, 0.0, 0.0),
        v(10.0, 0.0, 0.0),
        v(10.0, 10.0, 0.0),
        v(0.0, 10.0, 0.0),
        v(0.0, 0.0, 10.0),
        v(10.0, 0.0, 10.0),
        v(10.0, 10.0, 10.0),
        v(0.0, 10.0, 10.0),
    ]
}

const CUBE: [[u32; 3]; 12] = [
    [0, 2, 1],
    [0, 3, 2],
    [4, 5, 6],
    [4, 6, 7],
    [0, 1, 5],
    [0, 5, 4],
    [1, 2, 6],
    [1, 6, 5],
    [2, 3, 7],
    [2, 7, 6],
    [3, 0, 4],
    [3, 4, 7],
];

/// TWO BODIES GO OUT AND TWO COME BACK, every coordinate to the last bit, every triangle in its place.
#[test]
fn two_bodies_come_back_the_same_to_the_last_bit() {
    let mut odd = cube(30.0);
    odd[6] = [40.1, 10.000_000_000_000_002, 1.0 / 3.0];
    let out = [mesh(&cube(0.0), &CUBE), mesh(&odd, &CUBE)];
    let back = read(FormatId::Obj, &bodies(FormatId::Obj, &out)).expect("the OBJ reads back");
    assert_eq!(back.len(), 2, "two bodies went out, {} came back", back.len());
    assert_eq!((name(&back[0]), name(&back[1])), ("body_1", "body_2"), "the objects came back without their names");
    for (a, b) in out.iter().zip(&back) {
        same_to_the_bit(&Sent { out: a, back: &b.piece.mesh });
    }
}

/// WHAT OTHER PROGRAMS WRITE: polygons, indices from the end, `v/vt/vn`, comments, and no `o` at all.
#[test]
fn polygons_back_indices_and_slashes_read_as_they_mean() {
    let text = "# a quad and a triangle, the way many programs write them\n\
                mtllib x.mtl\nv 0 0 0\nv 10 0 0\nv 10 10 0\nv 0 10 0\nvt 0 0\nvn 0 0 1\n\
                usemtl a\ns 1\nf 1/1/1 2/1/1 3/1/1 4/1/1\n\
                v 0 0 5\nf -5 -4 -1\n";
    let back = read(FormatId::Obj, text.as_bytes()).expect("reads");
    assert_eq!(back.len(), 1, "a file without objects is one body");
    let m = &back[0].piece.mesh;
    assert_eq!(m.triangles().len(), 3, "a quad is two triangles and a triangle is one");
    assert_eq!(m.vertices().len(), 5, "every used vertex once");
    let z5 =
        u32::try_from(m.vertices().iter().position(|p| p.z.same_as(5.0)).expect("the vertex counted from the end"))
            .expect("an index");
    assert!(corners(m)[2].contains(&z5), "the index -1 did not reach the last vertex so far");
}

/// A CONCAVE POLYGON IS CUT INSIDE ITSELF: an arrowhead whose notch is the fourth corner, and an L whose inner corner
/// is the second.
#[test]
fn a_concave_polygon_is_cut_inside_itself() {
    let cases = [
        ("dart", "v 0 0 0\nv 4 2 0\nv 0 4 0\nv 1 2 0\nf 1 2 3 4\n", 6.0),
        ("ell", "v 2 1 0\nv 1 1 0\nv 1 2 0\nv 0 2 0\nv 0 0 0\nv 2 0 0\nf 1 2 3 4 5 6\n", 3.0),
    ];
    for (what, text, area) in cases {
        let back = read(FormatId::Obj, text.as_bytes()).expect("reads");
        let polygon = &back[0].piece.mesh;
        let points = polygon.vertices();
        let mut sum = 0.0;
        for (k, triangle) in corners(polygon).into_iter().enumerate() {
            let [first, second, third]: [Point3; 3] = triangle.map(|c| points[at(c)]);
            let up = (second.x - first.x) * (third.y - first.y) - (second.y - first.y) * (third.x - first.x);
            assert!(up > 0.0, "{what}: triangle {k} is folded over: {triangle:?}");
            sum += up / 2.0;
        }
        assert!((sum - area).abs() < 1e-9, "{what}: the triangles cover {sum}, the polygon is {area}");
    }
}

/// A BROKEN FILE IS REFUSED IN THE RELEASED WORDS, never read as something else.
#[test]
fn a_broken_file_is_refused_in_the_released_words() {
    let cases = [
        ("v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 9\n", said(key!("io-obj-bad-index"), &["4"])),
        ("v 0 zero 0\n", said(key!("io-obj-bad-line"), &["1"])),
        ("# nothing\n", said(key!("io-obj-no-faces"), &[])),
        ("v 0 0 0\nv 1 0 0\nv 0 1 0\nf 0 1 2\n", said(key!("io-obj-bad-index"), &["4"])),
        // the three numbers are read before any is judged
        ("v nan zero 0\n", said(key!("io-obj-bad-line"), &["1"])),
        ("v 0 0\n", said(key!("io-obj-bad-line"), &["1"])),
    ];
    for (text, words) in cases {
        assert_eq!(read(FormatId::Obj, text.as_bytes()).err(), Some(words), "{text}");
    }
}

/// AN OBJECT TAKES THE COLOUR OF ITS MATERIAL: `usemtl` names it, the `.mtl` beside the file gives its `Kd`, taken as
/// sRGB. A name that is only a writer's placeholder (`empty_2`) is no name.
#[test]
fn an_object_takes_the_colour_of_its_material() {
    let dir = folder("obj");
    std::fs::write(dir.join("colours.mtl"), "newmtl dark\nKd 0.149 0.149 0.165\nnewmtl red\nKd 0.8 0.1 0.1\n")
        .expect("written");
    let obj = "mtllib colours.mtl\nv 0 0 0\nv 1 0 0\nv 0 1 0\nv 5 0 0\nv 6 0 0\nv 5 1 0\no bolt\nusemtl dark\nf 1 2 3\no empty_2\nusemtl red\nf 4 5 6\n";
    let back = read_beside(FormatId::Obj, obj.as_bytes(), dir).expect("reads");
    assert_eq!(back.iter().map(name).collect::<Vec<_>>(), ["bolt", ""]);
    assert_eq!(back.iter().map(colour).collect::<Vec<_>>(), [Some([38, 38, 42]), Some([204, 26, 26])]);
}
