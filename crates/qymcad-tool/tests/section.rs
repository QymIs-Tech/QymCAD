//! The plane the section of the view cuts by, against the released program's own planes: every row of
//! `data/released/section_eff.txt` (stand `bench-old/src/bin/section_eff`, the released `section_eff` and
//! `section_flip` over three base planes and three faces, five offsets and tilts, as laid and flipped) is laid by
//! [`qymcad_tool::section_plane`] the way the tool lays it - the base's normal reversed and the offset field read turned
//! when flipped - and must stand at the same point facing the same way.

use qymcad_math::{Angle, Plane, Point3, Vec3};
use qymcad_tool::{SectionBy, section_plane};

/// How far this program's point and normal may stand from the released, mm and unit length: the released numbers are
/// printed to nine places.
const WITHIN: f64 = 1e-7;

/// One row of the released table, by its words.
struct Row<'a> {
    words: Vec<&'a str>,
}

impl Row<'_> {
    /// The `count` numbers after `word`.
    fn after(&self, word: &str, count: usize) -> Vec<f64> {
        let at = self.words.iter().position(|w| *w == word).expect("the word in the row");
        self.words[at + 1..at + 1 + count].iter().map(|w| w.parse().expect("a number")).collect()
    }
}

/// The base of a row, as the released section took it.
fn base(name: &str) -> Plane {
    let (origin, normal) = match name {
        "XY" => (Point3::ORIGIN, Vec3 { x: 0.0, y: 0.0, z: 1.0 }),
        "XZ" => (Point3::ORIGIN, Vec3 { x: 0.0, y: -1.0, z: 0.0 }),
        "YZ" => (Point3::ORIGIN, Vec3 { x: 1.0, y: 0.0, z: 0.0 }),
        "face-top" => (Point3 { x: 20.0, y: 15.0, z: 10.0 }, Vec3 { x: 0.0, y: 0.0, z: 1.0 }),
        "face-slant" => (Point3 { x: 1.0, y: 2.0, z: 3.0 }, Vec3 { x: 0.6, y: 0.0, z: 0.8 }),
        "face-x" => (Point3 { x: 5.0, y: 0.0, z: 0.0 }, Vec3 { x: 0.95, y: 0.312_249_899_919_919_97, z: 0.0 }),
        other => panic!("a base not in the table: {other}"),
    };
    Plane { origin, normal: normal.unit().expect("a normal") }
}

#[test]
fn every_section_of_the_released_table_is_laid_where_the_released_one_stood() {
    let table = include_str!("data/released/section_eff.txt");
    let mut faults = Vec::new();
    let mut rows = 0;
    for row in table.lines().filter(|line| line.starts_with("ROW ")) {
        rows += 1;
        let name = row.split_whitespace().nth(1).expect("the base");
        let words = Row { words: row.split_whitespace().collect() };
        let offset = words.after("offset", 1)[0];
        let tilts = words.after("tilts", 2);
        let flipped = row.contains("flipped true");
        let point = words.after("point", 3);
        let normal = words.after("normal", 3);
        let laid = base(name);
        let (laid, offset) = if flipped {
            (Plane { origin: laid.origin, normal: laid.normal.reversed() }, -offset)
        } else {
            (laid, offset)
        };
        let by = SectionBy { offset, tilt_first: Angle::degrees(tilts[0]), tilt_second: Angle::degrees(tilts[1]) };
        let cut = section_plane(laid, by);
        let n = cut.normal.get();
        let off = |a: f64, b: f64| (a - b).abs() > WITHIN;
        if off(cut.origin.x, point[0])
            || off(cut.origin.y, point[1])
            || off(cut.origin.z, point[2])
            || off(n.x, normal[0])
            || off(n.y, normal[1])
            || off(n.z, normal[2])
        {
            faults.push(format!("{row}\n   laid at {:?} facing {n:?}", cut.origin));
        }
    }
    assert_eq!(rows, 60, "the released table holds 60 rows");
    assert!(faults.is_empty(), "{} of {rows} rows differ:\n{}", faults.len(), faults.join("\n"));
}
