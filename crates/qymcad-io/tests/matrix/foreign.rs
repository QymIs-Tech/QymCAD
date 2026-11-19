//! Files other programs write, read as they mean: the conventions of the specifications the program's own writers do
//! not use. Each is generated over its whole range and checked against the geometry written:
//!
//! - OBJ: polygons of any size, indices counted back from the end (negative), corners written `v`, `v/vt`, `v//vn`
//!   and `v/vt/vn`, texture and normal lines between, no object line;
//! - OBJ concave polygons, random simple polygons on a random plane: cut inside themselves, every triangle facing the
//!   polygon's way and their areas summing to the polygon's, so none folds over another or reaches outside;
//! - PLY in text, little-endian and big-endian binary, coordinates as float or double, lists counted by a byte, a
//!   short or an int, extra properties on vertices and faces and an element the reader does not know;
//! - STL binary whose header begins with `solid`, as several writers put the part's name there, and STL text as
//!   other programs indent and number it.

use std::fmt::Write as _;

use proptest::prelude::*;
use proptest::test_runner::TestCaseError;
use qymcad_io::{FormatId, MeshTree, NoSideFiles, ReadLimits, read_mesh};
use qymcad_math::{Point3, Rotation3, Vec3};
use qymcad_mesh::Triangle3;

use crate::generate::{cases, run_generated};

/// A soup of triangles as a file of another program holds it: points and corners by place.
#[derive(Clone, Debug)]
struct Soup {
    points: Vec<Point3>,
    triangles: Vec<Corners>,
}

/// The places of a triangle's corners.
#[derive(Clone, Copy, Debug)]
struct Corners {
    a: usize,
    b: usize,
    c: usize,
}

impl Soup {
    fn placed(&self) -> Vec<Triangle3> {
        let at = |k: usize| self.points[k];
        self.triangles.iter().map(|t| Triangle3 { corners: [at(t.a), at(t.b), at(t.c)] }).collect()
    }
}

/// Points rounded to single precision, as the binary formats of single precision hold them.
fn single(p: Point3) -> Point3 {
    let round = |v: f64| f64::from(qymcad_math::single(v));
    Point3 { x: round(p.x), y: round(p.y), z: round(p.z) }
}

fn point(reach: f64) -> impl Strategy<Value = Point3> {
    (-reach..reach, -reach..reach, -reach..reach).prop_map(|(x, y, z)| Point3 { x, y, z })
}

/// Soups of three to forty points and one to thirty triangles of three different corners each.
fn soup() -> impl Strategy<Value = Soup> {
    proptest::collection::vec(point(1000.0), 3..40).prop_flat_map(|points| {
        let places: Vec<usize> = (0..points.len()).collect();
        let corners = proptest::sample::subsequence(places, 3).prop_map(|k| Corners { a: k[0], b: k[1], c: k[2] });
        (Just(points), proptest::collection::vec(corners, 1..30))
            .prop_map(|(points, triangles)| Soup { points, triangles })
    })
}

/// The triangles of the one piece of a tree, in the world.
fn read_triangles(tree: &MeshTree) -> Vec<Triangle3> {
    tree.flattened()
        .expect("in the world")
        .iter()
        .flat_map(|w| w.piece.mesh.placed_triangles().collect::<Vec<_>>())
        .collect()
}

/// A list of triangles written and the list read back.
struct Lists<'a> {
    want: &'a [Triangle3],
    got: &'a [Triangle3],
}

impl Lists<'_> {
    /// Whether the lists are the same, in order, corner by corner, to the bit.
    fn same(&self) -> bool {
        self.want.len() == self.got.len() && self.want.iter().zip(self.got).all(|(w, g)| w.corners == g.corners)
    }
}

/// How an OBJ corner is written.
#[derive(Clone, Copy, Debug)]
enum ObjCorner {
    Plain,
    Texture,
    Normal,
    Both,
}

/// How an OBJ index is counted.
#[derive(Clone, Copy, Debug)]
enum Counted {
    FromStart,
    FromEnd,
}

/// An OBJ of another program: each triangle's points written just before it, every corner in its drawn form and
/// counting, texture and normal lines among them, no object line.
fn obj_of(soup: &Soup, forms: &[ObjCorner], counting: &[Counted]) -> Vec<u8> {
    let mut out = String::from("# written by another program\nmtllib missing.mtl\n");
    let mut written = 0usize;
    for (k, t) in soup.triangles.iter().enumerate() {
        for p in [t.a, t.b, t.c].map(|i| soup.points[i]) {
            let _ = writeln!(out, "v {} {} {}\nvt 0.5 0.5\nvn 0 0 1", p.x, p.y, p.z);
        }
        written += 3;
        out.push('f');
        for j in 0..3 {
            let pick = k * 3 + j;
            let from_start = written - 2 + j;
            let index = match counting[pick % counting.len()] {
                Counted::FromStart => format!("{from_start}"),
                Counted::FromEnd => format!("-{}", 3 - j),
            };
            let corner = match forms[pick % forms.len()] {
                ObjCorner::Plain => index,
                ObjCorner::Texture => format!("{index}/{index}"),
                ObjCorner::Normal => format!("{index}//{index}"),
                ObjCorner::Both => format!("{index}/{index}/{index}"),
            };
            let _ = write!(out, " {corner}");
        }
        out.push('\n');
    }
    out.into_bytes()
}

fn obj_corner() -> impl Strategy<Value = ObjCorner> {
    prop_oneof![Just(ObjCorner::Plain), Just(ObjCorner::Texture), Just(ObjCorner::Normal), Just(ObjCorner::Both)]
}

fn counted() -> impl Strategy<Value = Counted> {
    prop_oneof![Just(Counted::FromStart), Just(Counted::FromEnd)]
}

#[test]
fn an_obj_of_another_program_reads_its_negative_indices_and_corner_forms() {
    let strategy = (soup(), proptest::collection::vec(obj_corner(), 1..8), proptest::collection::vec(counted(), 1..8));
    run_generated("a generated OBJ", &strategy, cases(64), |(soup, forms, counting)| {
        let bytes = obj_of(&soup, &forms, &counting);
        let tree = read_mesh(&bytes, FormatId::Obj, &ReadLimits::STANDARD, &NoSideFiles)
            .map_err(|r| TestCaseError::fail(format!("refused: {r:?}")))?;
        let got = read_triangles(&tree);
        if (Lists { want: &soup.placed(), got: &got }).same() {
            Ok(())
        } else {
            Err(TestCaseError::fail(format!("read {got:?}")))
        }
    });
}

/// A simple polygon drawn: corners around a centre at growing angles and any radius, so it may be concave but
/// never crosses itself; laid on a plane turned and shifted anywhere.
#[derive(Clone, Debug)]
struct PolygonDraw {
    steps: Vec<f64>,
    radii: Vec<f64>,
    turn: Vec3,
    shift: Vec3,
}

fn polygon_draw() -> impl Strategy<Value = PolygonDraw> {
    (4usize..24).prop_flat_map(|n| {
        let vec3 = |reach: f64| (-reach..reach, -reach..reach, -reach..reach).prop_map(|(x, y, z)| Vec3 { x, y, z });
        (
            proptest::collection::vec(0.3f64..1.0, n),
            proptest::collection::vec(0.15f64..1.0, n),
            vec3(std::f64::consts::PI),
            vec3(500.0),
        )
            .prop_map(|(steps, radii, turn, shift)| PolygonDraw { steps, radii, turn, shift })
    })
}

impl PolygonDraw {
    /// The corners, in order around the centre, in the world.
    fn corners(&self) -> Vec<Point3> {
        let total: f64 = self.steps.iter().sum();
        let turn = Rotation3::of_vector(self.turn);
        let mut angle = 0.0f64;
        self.steps
            .iter()
            .zip(&self.radii)
            .map(|(step, radius)| {
                let flat = Vec3 { x: 50.0 * radius * angle.cos(), y: 50.0 * radius * angle.sin(), z: 0.0 };
                angle += step / total * std::f64::consts::TAU;
                Point3::from_vec(turn.apply(flat) + self.shift)
            })
            .collect()
    }
}

/// Twice the area of a polygon along its normal (Newell's sum).
fn area_vector(corners: &[Point3]) -> Vec3 {
    let mut sum = Vec3::ZERO;
    for (k, here) in corners.iter().enumerate() {
        let next = corners[(k + 1) % corners.len()];
        sum += here.to_vec().cross(next.to_vec());
    }
    sum
}

#[test]
fn a_concave_obj_polygon_is_cut_inside_itself_without_a_fold() {
    run_generated("a generated simple polygon", &polygon_draw(), cases(128), |draw| {
        let corners = draw.corners();
        let mut text = String::new();
        for p in &corners {
            let _ = writeln!(text, "v {} {} {}", p.x, p.y, p.z);
        }
        text.push('f');
        for k in 1..=corners.len() {
            let _ = write!(text, " {k}");
        }
        text.push('\n');
        let tree = read_mesh(text.as_bytes(), FormatId::Obj, &ReadLimits::STANDARD, &NoSideFiles)
            .map_err(|r| TestCaseError::fail(format!("refused: {r:?}")))?;
        let triangles = read_triangles(&tree);
        let polygon = area_vector(&corners);
        let normal = polygon.unit().ok_or_else(|| TestCaseError::fail("a polygon of no area"))?.get();
        let mut covered = 0.0;
        for t in &triangles {
            let along = t.area_vector().dot(normal);
            // a fold is a triangle facing against the polygon; a sliver of no area faces nowhere
            if along < -1e-9 * polygon.length() {
                return Err(TestCaseError::fail(format!("a triangle folds over: {t:?}")));
            }
            covered += t.area_vector().length();
        }
        let gap = (covered - polygon.length()).abs();
        if triangles.len() != corners.len() - 2 || gap > 1e-6 * polygon.length() {
            return Err(TestCaseError::fail(format!(
                "{} triangles for {} corners cover {covered} of {}",
                triangles.len(),
                corners.len(),
                polygon.length()
            )));
        }
        Ok(())
    });
}

/// How a PLY body is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PlyEncoding {
    Text,
    Little,
    Big,
}

/// The types a PLY of another program declares.
#[derive(Clone, Copy, Debug)]
struct PlyTypes {
    encoding: PlyEncoding,
    double: Precision,
    count: CountType,
    extras: Extras,
}

/// Whether coordinates are written in double precision.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Precision {
    Single,
    Double,
}

/// The type of a list's count.
#[derive(Clone, Copy, Debug)]
enum CountType {
    Byte,
    Short,
    Int,
}

/// Whether the file carries properties and elements the reader passes over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Extras {
    None,
    Many,
}

fn ply_types() -> impl Strategy<Value = PlyTypes> {
    let encoding = prop_oneof![Just(PlyEncoding::Text), Just(PlyEncoding::Little), Just(PlyEncoding::Big)];
    let double = prop_oneof![Just(Precision::Single), Just(Precision::Double)];
    let count = prop_oneof![Just(CountType::Byte), Just(CountType::Short), Just(CountType::Int)];
    let extras = prop_oneof![Just(Extras::None), Just(Extras::Many)];
    (encoding, double, count, extras).prop_map(|(encoding, double, count, extras)| PlyTypes {
        encoding,
        double,
        count,
        extras,
    })
}

/// A PLY body being written in one encoding.
struct PlyBody {
    encoding: PlyEncoding,
    bytes: Vec<u8>,
}

impl PlyBody {
    fn number(&mut self, value: f64, precision: Precision) {
        match (self.encoding, precision) {
            (PlyEncoding::Text, Precision::Single) => self.text(&format!("{}", qymcad_math::single(value))),
            (PlyEncoding::Text, Precision::Double) => self.text(&format!("{value}")),
            (PlyEncoding::Little, Precision::Single) => {
                self.bytes.extend_from_slice(&qymcad_math::single(value).to_le_bytes());
            }
            (PlyEncoding::Little, Precision::Double) => self.bytes.extend_from_slice(&value.to_le_bytes()),
            (PlyEncoding::Big, Precision::Single) => {
                self.bytes.extend_from_slice(&qymcad_math::single(value).to_be_bytes());
            }
            (PlyEncoding::Big, Precision::Double) => self.bytes.extend_from_slice(&value.to_be_bytes()),
        }
    }

    fn whole(&mut self, value: u32, count: CountType) {
        let be = self.encoding == PlyEncoding::Big;
        match (self.encoding, count) {
            (PlyEncoding::Text, _) => self.text(&format!("{value}")),
            (_, CountType::Byte) => self.bytes.push(u8::try_from(value).expect("a byte")),
            (_, CountType::Short) => {
                let v = u16::try_from(value).expect("a short");
                self.bytes.extend_from_slice(&if be { v.to_be_bytes() } else { v.to_le_bytes() });
            }
            (_, CountType::Int) => {
                self.bytes.extend_from_slice(&if be { value.to_be_bytes() } else { value.to_le_bytes() });
            }
        }
    }

    fn text(&mut self, word: &str) {
        self.bytes.extend_from_slice(word.as_bytes());
        self.bytes.push(b' ');
    }

    fn end_item(&mut self) {
        if self.encoding == PlyEncoding::Text {
            self.bytes.push(b'\n');
        }
    }
}

/// A PLY of another program holding `soup`.
fn ply_of(soup: &Soup, types: PlyTypes) -> Vec<u8> {
    let format = match types.encoding {
        PlyEncoding::Text => "ascii",
        PlyEncoding::Little => "binary_little_endian",
        PlyEncoding::Big => "binary_big_endian",
    };
    let real = if types.double == Precision::Double { "double" } else { "float" };
    let count = match types.count {
        CountType::Byte => "uchar",
        CountType::Short => "ushort",
        CountType::Int => "int",
    };
    let many = types.extras == Extras::Many;
    let mut head = format!("ply\nformat {format} 1.0\ncomment scanned\nobj_info made elsewhere\n");
    let _ = writeln!(head, "element vertex {}", soup.points.len());
    if many {
        head.push_str("property uchar quality\n");
    }
    let _ = write!(head, "property {real} x\nproperty {real} y\nproperty {real} z\n");
    if many {
        let _ = writeln!(head, "property {real} nx\nproperty list uchar int texture_ids");
    }
    let _ = writeln!(head, "element face {}", soup.triangles.len());
    if many {
        head.push_str("property int flags\n");
    }
    let _ = writeln!(head, "property list {count} int vertex_indices");
    if many {
        head.push_str(
            "property list uchar float texcoord\nelement edge 1\nproperty int vertex1\nproperty int vertex2\n",
        );
    }
    head.push_str("end_header\n");
    let mut body = PlyBody { encoding: types.encoding, bytes: head.into_bytes() };
    for p in &soup.points {
        if many {
            body.whole(7, CountType::Byte);
        }
        for v in [p.x, p.y, p.z] {
            body.number(v, types.double);
        }
        if many {
            body.number(0.5, types.double);
            body.whole(2, CountType::Byte);
            body.whole(3, CountType::Int);
            body.whole(4, CountType::Int);
        }
        body.end_item();
    }
    for t in &soup.triangles {
        if many {
            body.whole(1, CountType::Int);
        }
        body.whole(3, types.count);
        for k in [t.a, t.b, t.c] {
            body.whole(u32::try_from(k).expect("a small index"), CountType::Int);
        }
        if many {
            body.whole(2, CountType::Byte);
            body.number(0.25, Precision::Single);
            body.number(0.75, Precision::Single);
        }
        body.end_item();
    }
    if many {
        body.whole(0, CountType::Int);
        body.whole(1, CountType::Int);
        body.end_item();
    }
    body.bytes
}

#[test]
fn a_ply_of_another_program_reads_in_every_encoding_and_type() {
    run_generated("a generated PLY", &(soup(), ply_types()), cases(128), |(soup, types)| {
        let bytes = ply_of(&soup, types);
        let tree = read_mesh(&bytes, FormatId::Ply, &ReadLimits::STANDARD, &NoSideFiles)
            .map_err(|r| TestCaseError::fail(format!("refused: {r:?}")))?;
        let want: Vec<Triangle3> =
            soup.placed().iter().map(|t| Triangle3 { corners: t.corners.map(|p| as_written(p, types)) }).collect();
        let got = read_triangles(&tree);
        if (Lists { want: &want, got: &got }).same() {
            Ok(())
        } else {
            Err(TestCaseError::fail(format!("read {got:?}")))
        }
    });
}

/// A point as a PLY of `types` holds it: single precision in binary, the shortest text of the single-precision
/// number in text (read back in double precision), every bit in double precision.
fn as_written(p: Point3, types: PlyTypes) -> Point3 {
    let one = |v: f64| match (types.encoding, types.double) {
        (_, Precision::Double) => v,
        (PlyEncoding::Text, Precision::Single) => {
            format!("{}", qymcad_math::single(v)).parse::<f64>().expect("a number")
        }
        (PlyEncoding::Little | PlyEncoding::Big, Precision::Single) => f64::from(qymcad_math::single(v)),
    };
    Point3 { x: one(p.x), y: one(p.y), z: one(p.z) }
}

/// How a binary STL's header begins.
#[derive(Clone, Copy, Debug)]
enum StlHeader {
    Zeros,
    Solid,
    SolidWithColour,
}

/// A binary STL of another program: its header begins as drawn, then the triangles of the soup.
fn binary_stl(soup: &Soup, header: StlHeader) -> Vec<u8> {
    let mut head = match header {
        StlHeader::Zeros => Vec::new(),
        StlHeader::Solid => b"solid part exported by a CAD program".to_vec(),
        StlHeader::SolidWithColour => b"solid part COLOR=\x10\x20\x30\xff MATERIAL=".to_vec(),
    };
    head.resize(80, 0);
    let mut out = head;
    out.extend_from_slice(&u32::try_from(soup.triangles.len()).expect("a count").to_le_bytes());
    for t in soup.placed() {
        out.extend_from_slice(&[0u8; 12]);
        for p in t.corners {
            for v in [p.x, p.y, p.z] {
                out.extend_from_slice(&qymcad_math::single(v).to_le_bytes());
            }
        }
        out.extend_from_slice(&[0u8; 2]);
    }
    out
}

/// A text STL as other programs write it: indented with tabs, numbers in exponent form, upper-case exponents.
fn text_stl(soup: &Soup) -> Vec<u8> {
    let mut out = String::from("solid scanned\n");
    for t in soup.placed() {
        out.push_str("\tfacet normal 0.000000e+00 0.000000e+00 1.000000e+00\n\t\touter loop\n");
        for p in t.corners {
            let _ = writeln!(
                out,
                "\t\t\tvertex {:E} {:E} {:E}",
                qymcad_math::single(p.x),
                qymcad_math::single(p.y),
                qymcad_math::single(p.z)
            );
        }
        out.push_str("\t\tendloop\n\tendfacet\n");
    }
    out.push_str("endsolid scanned\n");
    out.into_bytes()
}

fn stl_header() -> impl Strategy<Value = StlHeader> {
    prop_oneof![Just(StlHeader::Zeros), Just(StlHeader::Solid), Just(StlHeader::SolidWithColour)]
}

#[test]
fn an_stl_is_told_binary_by_its_length_whatever_its_header_begins_with() {
    run_generated("a generated STL", &(soup(), stl_header()), cases(128), |(soup, header)| {
        let want: Vec<Triangle3> = soup.placed().iter().map(|t| Triangle3 { corners: t.corners.map(single) }).collect();
        for (what, bytes) in [("binary", binary_stl(&soup, header)), ("text", text_stl(&soup))] {
            let tree = read_mesh(&bytes, FormatId::Stl, &ReadLimits::STANDARD, &NoSideFiles)
                .map_err(|r| TestCaseError::fail(format!("{what}: refused: {r:?}")))?;
            let got = read_triangles(&tree);
            if !(Lists { want: &want, got: &got }).same() {
                return Err(TestCaseError::fail(format!("{what}: read {got:?}")));
            }
        }
        Ok(())
    });
}
