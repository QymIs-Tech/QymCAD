//! STL: the probes of the released reader.

use qymcad_io::FormatId;
use qymcad_phrase::key;

use super::{Number, colour, name, read, said, triangle_colours};

/// A binary STL written by hand: an 80-byte header beginning with `header`, then every triangle - its nine
/// coordinates - with its attribute word.
fn binary(header: &[u8], tris: &[Facet]) -> Vec<u8> {
    let mut b = header.to_vec();
    b.resize(80, b' ');
    b.extend(u32::try_from(tris.len()).expect("a count").to_le_bytes());
    for t in tris {
        b.extend([0u8; 12]);
        for c in t.corners {
            b.extend(c.to_le_bytes());
        }
        b.extend(t.word.to_le_bytes());
    }
    b
}

/// A facet of a binary file: its nine coordinates and its attribute word.
#[derive(Clone, Copy)]
struct Facet {
    corners: [f32; 9],
    word: u16,
}

const TRI: [f32; 9] = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0];

/// An ASCII STL: a 10 x 10 square at z = 2, of two faces.
const FIXTURE: &str = "\
solid s
facet normal 0 0 1
 outer loop
  vertex 0 0 2
  vertex 10 0 2
  vertex 10 10 2
 endloop
endfacet
facet normal 0 0 1
 outer loop
  vertex 0 0 2
  vertex 10 10 2
  vertex 0 10 2
 endloop
endfacet
endsolid s
";

#[test]
fn an_ascii_square_reads() {
    let back = read(FormatId::Stl, FIXTURE.as_bytes()).expect("reads");
    let m = &back[0].piece.mesh;
    assert_eq!(m.triangles().len(), 2, "two faces");
    assert!(m.vertices().iter().all(|v| v.z.same_as(2.0)), "the plane z = 2");
    assert!(m.vertices().iter().any(|v| v.x.same_as(10.0) && v.y.same_as(10.0)));
}

/// SEVERAL SOLIDS IN ONE TEXT FILE come as pieces under their names, and all of their triangles come in.
#[test]
fn several_solids_come_as_pieces_under_their_names() {
    let pin = "solid pin\nfacet normal 0 0 1\n outer loop\n  vertex 20 0 0\n  vertex 21 0 0\n  vertex 20 1 0\n endloop\nendfacet\nendsolid pin\n";
    let text = format!("{}{pin}", FIXTURE.replace("solid s", "solid plate").replace("endsolid s", "endsolid plate"));
    let back = read(FormatId::Stl, text.as_bytes()).expect("reads");
    assert_eq!(back.iter().map(name).collect::<Vec<_>>(), ["plate", "pin"], "the solids do not come under their names");
    let triangles: Vec<usize> = back.iter().map(|b| b.piece.mesh.triangles().len()).collect();
    assert_eq!(triangles, [2, 1], "the solids do not come as pieces");
}

/// A BINARY FILE WHOSE HEADER BEGINS WITH "solid" reads as the binary file it is: ten triangles, and the count's first
/// byte is a newline.
#[test]
fn a_binary_file_whose_header_begins_with_solid_reads() {
    let back =
        read(FormatId::Stl, &binary(b"solid part, binary", &[Facet { corners: TRI, word: 0 }; 10])).expect("reads");
    let m = &back[0].piece.mesh;
    assert_eq!((m.triangles().len(), m.vertices().len()), (10, 3));
}

/// A BINARY FILE BRINGS ITS COLOURS, by either rule it can be written in.
#[test]
fn a_binary_file_brings_its_colours() {
    let mut head = b"COLOR=".to_vec();
    head.extend([204, 26, 26, 255]);
    let back = read(
        FormatId::Stl,
        &binary(&head, &[Facet { corners: TRI, word: 0x8000 }, Facet { corners: TRI, word: 31 << 5 }]),
    )
    .expect("reads");
    assert_eq!(colour(&back[0]), Some([204, 26, 26]), "the object's colour in the header was not read");
    assert_eq!(triangle_colours(&back[0]), [[204, 26, 26], [0, 255, 0]], "the triangles' colours by the header's rule");
    let blue_bit = Facet { corners: TRI, word: 0x8000 | 31 };
    let red_bit = Facet { corners: TRI, word: 0x8000 | (31 << 10) };
    let back = read(FormatId::Stl, &binary(b"", &[red_bit, red_bit, blue_bit])).expect("reads");
    assert_eq!(colour(&back[0]), Some([255, 0, 0]), "the piece is not in the colour most of its triangles have");
    assert_eq!(
        triangle_colours(&back[0]),
        [[255, 0, 0], [255, 0, 0], [0, 0, 255]],
        "the triangles' colours by the other rule"
    );
}

/// OF COLOURS TIED, the piece takes the one the last triangle of a tied colour has, as the released reader did.
#[test]
fn of_colours_tied_the_last_is_the_pieces() {
    let red = Facet { corners: TRI, word: 0x8000 | (31 << 10) };
    let blue = Facet { corners: TRI, word: 0x8000 | 31 };
    let back = read(FormatId::Stl, &binary(b"", &[red, blue])).expect("reads");
    assert_eq!(colour(&back[0]), Some([0, 0, 255]), "of two colours tied, the first one met was taken");
}

/// A LONE SOLID IS NAMED AFTER ITS FILE: the name on its line is most often the writer's stamp.
#[test]
fn a_lone_solid_is_named_after_its_file() {
    let back = read(FormatId::Stl, FIXTURE.as_bytes()).expect("reads");
    assert_eq!(back.iter().map(name).collect::<Vec<_>>(), [""], "a lone solid came in under its stamp");
}

/// A BROKEN FILE IS REFUSED IN THE RELEASED WORDS.
#[test]
fn a_broken_file_is_refused_in_the_released_words() {
    let facet = |v: &str| {
        format!(
            "solid s\nfacet normal 0 0 1\n outer loop\n  vertex {v}\n  vertex 1 0 0\n  vertex 0 1 0\n endloop\nendfacet\nendsolid s\n"
        )
    };
    let cases = [
        (facet("0 zero 0"), said(key!("io-stl-bad-facet"), &[])),
        (facet("0 0"), said(key!("io-stl-bad-facet"), &[])),
        // the three numbers are read before any is judged: a word that is no number after a `nan` is a broken facet
        (facet("nan zero 0"), said(key!("io-stl-bad-facet"), &[])),
        ("solid s\nendsolid s\n".to_owned(), said(key!("io-stl-no-faces"), &[])),
    ];
    for (text, words) in cases {
        assert_eq!(read(FormatId::Stl, text.as_bytes()).err(), Some(words), "{text}");
    }
    let mut short = binary(b"", &[Facet { corners: TRI, word: 0 }; 2]);
    short.truncate(120);
    assert_eq!(read(FormatId::Stl, &short).err(), Some(said(key!("io-stl-truncated"), &[])));
}
