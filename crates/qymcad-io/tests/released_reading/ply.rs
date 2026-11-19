//! PLY: the probes of the released reader.

use qymcad_io::FormatId;
use qymcad_math::Point3;
use qymcad_phrase::key;

use super::{Number, bodies, colour, corners, read, said, tetra, triangle_colours};

/// TWO BODIES GO OUT AS ONE MESH AND COME BACK to the last bit - PLY holds one mesh, so they come back together.
#[test]
fn a_mesh_comes_back_to_the_last_bit() {
    let (first, second) = (tetra(Point3 { x: 0.0, y: 0.0, z: 0.0 }), tetra(Point3 { x: 30.0, y: 0.0, z: 0.0 }));
    let back =
        read(FormatId::Ply, &bodies(FormatId::Ply, &[first.clone(), second.clone()])).expect("the PLY reads back");
    assert_eq!(back.len(), 1, "a PLY is one mesh");
    let m = &back[0].piece.mesh;
    let mut want = corners(&first);
    want.extend(corners(&second).into_iter().map(|t| t.map(|i| i + 4)));
    assert_eq!(corners(m), want, "the triangles came back renumbered");
    for (p, q) in first.vertices().iter().chain(second.vertices()).zip(m.vertices()) {
        assert!(p.x.same_as(q.x) && p.y.same_as(q.y) && p.z.same_as(q.z), "a vertex came back moved: {p:?} -> {q:?}");
    }
}

/// A SCANNER'S TEXT FILE: normals and colours around the coordinates, a quad, a comment - read past, fanned.
#[test]
fn a_scanners_text_file_reads_as_it_means() {
    let text = "ply\nformat ascii 1.0\ncomment made by a scanner\nelement vertex 4\nproperty float x\nproperty float nx\nproperty float y\nproperty float ny\nproperty float z\nproperty float nz\nproperty uchar red\nproperty uchar green\nproperty uchar blue\nelement face 1\nproperty list uchar int vertex_indices\nproperty uchar flags\nend_header\n\
                0 0 0 0 0 1 255 0 0\n10 0 0 0 0 1 0 255 0\n10 0 10 0 0 1 0 0 255\n0 0 10 0 0 1 9 9 9\n4 0 1 2 3 7\n";
    let back = read(FormatId::Ply, text.as_bytes()).expect("reads");
    let m = &back[0].piece.mesh;
    assert_eq!(m.vertices().len(), 4);
    let v = m.vertices()[2];
    assert_eq!((v.x, v.y, v.z), (10.0, 10.0, 0.0), "y and z were taken from the wrong columns");
    assert_eq!(corners(m), [[0, 1, 2], [0, 2, 3]], "a quad is two triangles fanned from its first corner");
}

/// A BIG-ENDIAN BINARY FILE in floats, with a list counted by a byte - built here byte by byte.
#[test]
fn a_big_endian_binary_file_reads_as_it_means() {
    let mut b = b"ply\nformat binary_big_endian 1.0\nelement vertex 3\nproperty float x\nproperty float y\nproperty float z\nproperty uchar quality\nelement face 1\nproperty list uchar ushort vertex_indices\nend_header\n".to_vec();
    for p in [[0.0f32, 0.0, 0.0], [2.5, 0.0, 0.0], [0.0, -4.0, 1.5]] {
        for c in p {
            b.extend_from_slice(&c.to_be_bytes());
        }
        b.push(200);
    }
    b.push(3);
    for i in [0u16, 1, 2] {
        b.extend_from_slice(&i.to_be_bytes());
    }
    let back = read(FormatId::Ply, &b).expect("reads");
    let m = &back[0].piece.mesh;
    let v = m.vertices()[2];
    assert_eq!((v.x, v.y, v.z), (0.0, -4.0, 1.5), "the bytes were read in the wrong order");
    assert_eq!(corners(m), [[0, 1, 2]]);
}

/// A BROKEN FILE IS REFUSED IN THE RELEASED WORDS, never read as something else.
#[test]
fn a_broken_file_is_refused_in_the_released_words() {
    let head = "ply\nformat ascii 1.0\nelement vertex 3\nproperty float x\nproperty float y\nproperty float z\nelement face 1\nproperty list uchar int vertex_indices\nend_header\n";
    let cases = [
        ("solid a\nendsolid a\n".to_owned(), said(key!("io-ply-not-ply"), &[])),
        (format!("{head}0 0 0\n1 0 0\n"), said(key!("io-ply-truncated"), &[])),
        (format!("{head}0 0 0\n1 0 0\n0 1 0\n3 0 1 7\n"), said(key!("io-ply-bad-index"), &[])),
        ("ply\nelement vertex 0\nend_header\n".to_owned(), said(key!("io-ply-bad-header"), &[])),
        (
            "ply\nformat ascii 1.0\nelement vertex 1\nproperty float x\nproperty float y\nproperty float z\nend_header\n0 0 0\n".to_owned(),
            said(key!("io-ply-no-faces"), &[]),
        ),
    ];
    for (text, words) in cases {
        assert_eq!(read(FormatId::Ply, text.as_bytes()).err(), Some(words), "{text}");
    }
}

/// A PLY THAT COLOURS ITS FACES comes in in their colours: the mesh in the one most of its triangles have, and a colour
/// per triangle - a quad's colour on both triangles it fans into.
#[test]
fn a_ply_that_colours_its_faces_comes_in_in_their_colours() {
    let text = "ply\nformat ascii 1.0\nelement vertex 5\nproperty float x\nproperty float y\nproperty float z\nelement face 4\nproperty list uchar int vertex_indices\nproperty uchar red\nproperty uchar green\nproperty uchar blue\nend_header\n\
0 0 0\n10 0 0\n10 10 0\n0 10 0\n5 5 8\n\
4 0 1 2 3 26 204 26\n3 0 1 4 204 26 26\n3 1 2 4 204 26 26\n3 2 3 4 204 26 26\n";
    let back = read(FormatId::Ply, text.as_bytes()).expect("the PLY reads");
    let (red, green) = ([204, 26, 26], [26, 204, 26]);
    assert_eq!(colour(&back[0]), Some(red), "the mesh does not come in in the colour most of its triangles have");
    assert_eq!(
        triangle_colours(&back[0]),
        [green, green, red, red, red],
        "the triangles do not come in in their faces' colours"
    );
}

/// A PLY THAT COLOURS ITS VERTICES comes in in their colours, a triangle in the colour most of its corners have and its
/// first corner's where all three differ; where the faces carry colours of their own, those stand.
#[test]
fn a_ply_that_colours_its_vertices_comes_in_in_their_colours() {
    let (red, green, blue) = ([204, 26, 26], [26, 204, 26], [26, 51, 230]);
    let head = "ply\nformat ascii 1.0\nelement vertex 6\nproperty float x\nproperty float y\nproperty float z\nproperty uchar red\nproperty uchar green\nproperty uchar blue\n";
    let verts =
        "0 0 0 26 204 26\n10 0 0 204 26 26\n10 10 0 26 204 26\n0 10 0 26 204 26\n5 5 8 204 26 26\n0 20 0 26 51 230\n";
    let faces = "4 0 1 2 3\n3 0 1 4\n3 1 2 4\n3 2 3 4\n3 3 4 5\n";
    let text = format!("{head}element face 5\nproperty list uchar int vertex_indices\nend_header\n{verts}{faces}");
    let back = read(FormatId::Ply, text.as_bytes()).expect("the PLY reads");
    assert_eq!(
        triangle_colours(&back[0]),
        [green, green, red, red, green, green],
        "the triangles do not come in in their corners' colours"
    );
    assert_eq!(colour(&back[0]), Some(green), "the mesh does not come in in the colour most of its triangles have");
    let faces = "4 0 1 2 3 26 51 230\n3 0 1 4 26 51 230\n3 1 2 4 26 51 230\n3 2 3 4 26 51 230\n3 3 4 5 204 26 26\n";
    let text = format!(
        "{head}element face 5\nproperty list uchar int vertex_indices\nproperty uchar red\nproperty uchar green\nproperty uchar blue\nend_header\n{verts}{faces}"
    );
    let back = read(FormatId::Ply, text.as_bytes()).expect("the PLY reads");
    assert_eq!(
        triangle_colours(&back[0]),
        [blue, blue, blue, blue, blue, red],
        "the faces' colours do not stand over the vertices'"
    );
}
