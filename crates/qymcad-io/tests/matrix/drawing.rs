//! The drawing rows: fixture curves written and read back, an IGES drawing read, and the damaged files of every
//! drawing reader.

use std::io::Cursor;

use dxf::entities::{Entity, EntityType, Insert, Line, Text};
use dxf::{Block, Drawing, Point};
use qymcad_curve2::{Arc2, BSpline, CubicBezier, Curve, EllipseArc2, Segment2, Sweep};
use qymcad_io::{
    CountWhat, EntityName, FileRefusal, FileUnit, FileUnitSeen, FormatId, LeftOutCount, LeftOutWhy, PieceLimit,
    ReadLimits, Shown, read_drawing, write_drawing,
};
use qymcad_math::{Angle, Length, Point2, Vec2};
use qymcad_value::Limits;

use crate::{Damage, Damaged, Expect};

/// The sag the curves are laid with to be compared.
const SAG: Length = Length::mm(1e-5);

/// A line, a circle, an arc, an ellipse and a spline.
pub(crate) fn fixture_curves() -> Vec<Curve> {
    vec![
        Curve::Line(Segment2 { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 20.0, y: 0.0 } }),
        Curve::Round(Arc2 {
            centre: Point2 { x: 10.0, y: 10.0 },
            radius: 3.0,
            start: Angle::ZERO,
            sweep: Sweep::Whole,
        }),
        Curve::Round(Arc2 {
            centre: Point2 { x: 30.0, y: 0.0 },
            radius: 5.0,
            start: Angle::ZERO,
            sweep: Sweep::Part(Angle::degrees(90.0)),
        }),
        Curve::Oval(EllipseArc2 {
            centre: Point2 { x: 0.0, y: 20.0 },
            major: Vec2 { x: 6.0, y: 0.0 },
            minor: Vec2 { x: 0.0, y: 3.0 },
            start: Angle::ZERO,
            sweep: Sweep::Whole,
        }),
        Curve::Spline(BSpline::bezier(CubicBezier {
            start: Point2 { x: 40.0, y: 0.0 },
            start_pull: Point2 { x: 45.0, y: 10.0 },
            end_pull: Point2 { x: 50.0, y: -10.0 },
            end: Point2 { x: 55.0, y: 0.0 },
        })),
    ]
}

/// The largest distance from a point of `from` to the nearest of the laid curves of `to`, both shifted so their
/// lowest corner is at the origin when `align` asks.
pub(crate) struct Lay {
    points: Vec<Point2>,
    segments: Vec<Segment2>,
}

impl Lay {
    pub(crate) fn of(curves: &[Curve], align: Align) -> Lay {
        let laid: Vec<Vec<Point2>> = curves.iter().map(|c| c.polyline(SAG)).collect();
        let all: Vec<Point2> = laid.iter().flatten().copied().collect();
        let shift = match align {
            Align::LowestCorner => {
                let x = all.iter().map(|q| q.x).fold(f64::INFINITY, f64::min);
                let y = all.iter().map(|q| q.y).fold(f64::INFINITY, f64::min);
                Vec2 { x: -x, y: -y }
            }
            Align::AsWritten => Vec2::ZERO,
        };
        let points = all.iter().map(|q| *q + shift).collect();
        let segments = laid
            .iter()
            .flat_map(|run| run.windows(2).map(move |w| Segment2 { from: w[0] + shift, to: w[1] + shift }))
            .collect();
        Lay { points, segments }
    }

    /// The farthest a point of `self` stands from the curves of `other`.
    pub(crate) fn farthest_from(&self, other: &Lay) -> f64 {
        self.points
            .iter()
            .map(|q| other.segments.iter().map(|s| s.distance(*q)).fold(f64::INFINITY, f64::min))
            .fold(0.0, f64::max)
    }
}

/// Whether drawings are compared where they stand, or each moved to its lowest corner (SVG writes a sheet).
#[derive(Clone, Copy)]
pub(crate) enum Align {
    AsWritten,
    LowestCorner,
}

/// The round trip of the fixture through a drawing format: DXF keeps every curve as the kind it is; SVG keeps the
/// geometry, its arcs coming back as the Bezier splines of the format, on a sheet of its own.
pub(crate) fn round_trip(id: FormatId) -> Vec<String> {
    let curves = fixture_curves();
    let bytes = match write_drawing(&curves, id) {
        Ok(bytes) => bytes,
        Err(refusal) => return vec![format!("{id:?}: the writer refused the fixture: {refusal:?}")],
    };
    let read = match read_drawing(&bytes, id, &ReadLimits::STANDARD) {
        Ok(read) => read,
        Err(refusal) => return vec![format!("{id:?}: the reader refused what the writer wrote: {refusal:?}")],
    };
    let mut out = Vec::new();
    // DXF writes 12 digits after the point. SVG writes 6, and its library lays an arc as cubic Beziers of a quarter
    // turn each, which stray 2.7e-4 of the radius (1.35 um at 5 mm), in single precision (about 1 um at 60 mm): 2.2 um
    // measured on the fixture
    let (align, tolerance) = if id == FormatId::Dxf { (Align::AsWritten, 1e-4) } else { (Align::LowestCorner, 5e-3) };
    let wanted = Lay::of(&curves, align);
    let got = Lay::of(&read.curves, align);
    let off = wanted.farthest_from(&got).max(got.farthest_from(&wanted));
    if off > tolerance {
        out.push(format!("{id:?}: the curves read stand {off} mm from the curves written"));
    }
    if id == FormatId::Dxf {
        let kind = |c: &Curve| std::mem::discriminant(c);
        if curves.iter().map(kind).collect::<Vec<_>>() != read.curves.iter().map(kind).collect::<Vec<_>>() {
            out.push(format!("{id:?}: the kinds of the curves changed: {:?}", read.curves));
        }
    }
    if !read.left_out.is_empty() {
        out.push(format!("{id:?}: left out {:?}", read.left_out));
    }
    if write_drawing(&[], id).err() != Some(FileRefusal::Empty { format: id }) {
        out.push(format!("{id:?}: nothing was written"));
    }
    out
}

/// An entity of an IGES file being made.
struct IgesEntity {
    typ: u32,
    status: &'static str,
    params: String,
}

/// The status of an entity drawn on its own.
const ON_ITS_OWN: &str = "00000000";

/// The status of an entity drawn only through what refers to it.
const THROUGH_ANOTHER: &str = "00010000";

/// An IGES file in millimetres of these entities, numbered 1, 3, 5, ... as their directory entries are.
fn iges(entities: &[IgesEntity]) -> Vec<u8> {
    let mut lines = vec![format!("{:<72}S{:>7}", "", 1)];
    let mut global: Vec<String> = vec!["1H,".to_owned(), "1H;".to_owned()];
    global.extend(std::iter::repeat_n(String::new(), 11));
    global.extend(["2".to_owned(), "2HMM".to_owned()]);
    lines.push(format!("{:<72}G{:>7}", format!("{};", global.join(",")), 1));
    let mut parameters = Vec::new();
    let mut directory = Vec::new();
    for (k, e) in entities.iter().enumerate() {
        let de = 2 * k + 1;
        let first_p = parameters.len() + 1;
        let text = e.params.clone();
        let chunks: Vec<String> = text.chars().collect::<Vec<char>>().chunks(64).map(|c| c.iter().collect()).collect();
        for chunk in &chunks {
            parameters.push(format!("{chunk:<64}{de:>8}P{:>7}", parameters.len() + 1));
        }
        let field = |v: &str| format!("{v:>8}");
        let first = [
            e.typ.to_string(),
            first_p.to_string(),
            "0".into(),
            "0".into(),
            "0".into(),
            "0".into(),
            "0".into(),
            "0".into(),
        ]
        .iter()
        .map(|v| field(v))
        .collect::<String>();
        directory.push(format!("{first}{}D{de:>7}", e.status));
        let second = [e.typ.to_string(), "0".into(), "0".into(), chunks.len().to_string(), "0".into()]
            .iter()
            .map(|v| field(v))
            .collect::<String>();
        directory.push(format!("{second:<72}D{:>7}", de + 1));
    }
    lines.extend(directory);
    lines.extend(parameters);
    lines.push(format!("{:<72}T{:>7}", "S      1G      1", 1));
    (lines.join("\n") + "\n").into_bytes()
}

fn line_entity(status: &'static str, params: &str) -> IgesEntity {
    IgesEntity { typ: 110, status, params: params.to_owned() }
}

/// An IGES drawing of a line and a quarter arc read as exactly those, in millimetres, as the file places them.
pub(crate) fn iges_fixture() -> Vec<String> {
    let bytes = iges(&[
        line_entity(ON_ITS_OWN, "110,0.,0.,0.,10.,0.,0.;"),
        IgesEntity { typ: 100, status: ON_ITS_OWN, params: "100,0.,20.,0.,25.,0.,20.,5.;".to_owned() },
    ]);
    let read = match read_drawing(&bytes, FormatId::Iges, &ReadLimits::STANDARD) {
        Ok(read) => read,
        Err(refusal) => return vec![format!("Iges: the drawing was refused: {refusal:?}")],
    };
    let wanted = vec![
        Curve::Line(Segment2 { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 10.0, y: 0.0 } }),
        Curve::Round(Arc2 {
            centre: Point2 { x: 20.0, y: 0.0 },
            radius: 5.0,
            start: Angle::ZERO,
            sweep: Sweep::Part(Angle::degrees(90.0)),
        }),
    ];
    let mut out = Vec::new();
    let off = Lay::of(&wanted, Align::AsWritten).farthest_from(&Lay::of(&read.curves, Align::AsWritten));
    if read.curves.len() != wanted.len() || off > 1e-9 {
        out.push(format!("Iges: read {:?}", read.curves));
    }
    if read.unit != FileUnitSeen::Stated(FileUnit::Millimetre) || read.shown != Shown::Placed {
        out.push(format!("Iges: unit {:?}, shown {:?}", read.unit, read.shown));
    }
    out
}

/// A DXF of these entities and blocks.
fn dxf_of(entities: Vec<EntityType>, blocks: Vec<Block>) -> Vec<u8> {
    let mut drawing = Drawing::new();
    drawing.header.version = dxf::enums::AcadVersion::R2000;
    for block in blocks {
        drawing.add_block(block);
    }
    for e in entities {
        drawing.add_entity(Entity::new(e));
    }
    let mut out = Cursor::new(Vec::new());
    drawing.save(&mut out).expect("a drawing");
    out.into_inner()
}

fn dxf_line(x: f64) -> EntityType {
    EntityType::Line(Line::new(Point::new(x, 0.0, 0.0), Point::new(10.0, 1.0, 0.0)))
}

fn insert_of(name: &str, size: i16) -> EntityType {
    EntityType::Insert(Insert {
        name: name.to_owned(),
        row_count: size,
        column_count: size,
        row_spacing: 1.0,
        column_spacing: 1.0,
        x_scale_factor: 1.0,
        y_scale_factor: 1.0,
        z_scale_factor: 1.0,
        ..Default::default()
    })
}

fn block(entities: Vec<EntityType>) -> Block {
    Block { name: "B".to_owned(), entities: entities.into_iter().map(Entity::new).collect(), ..Default::default() }
}

fn left(what: EntityName, why: LeftOutWhy) -> Vec<LeftOutCount> {
    vec![LeftOutCount { what, count: 1, why }]
}

fn named(name: &str) -> EntityName {
    EntityName::Named { name: name.to_owned() }
}

/// The damaged files of every drawing reader.
pub(crate) fn damages() -> Vec<Damage> {
    let few_pieces = ReadLimits { pieces: PieceLimit { most: 1000 }, ..ReadLimits::STANDARD };
    let standard = ReadLimits::STANDARD;
    let svg = |body: &str| {
        format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"10mm\" height=\"10mm\">{body}</svg>").into_bytes()
    };
    let curves = |count: usize, left_out: Vec<LeftOutCount>| Expect::Curves { count, left_out };
    let refused = Expect::Refused;
    vec![
        Damage {
            format: FormatId::Dxf,
            damaged: Damaged::NotANumber,
            bytes: dxf_of(vec![dxf_line(f64::NAN), dxf_line(0.0)], Vec::new()),
            limits: standard,
            expect: curves(1, left(named("LINE"), LeftOutWhy::Invalid)),
        },
        Damage {
            format: FormatId::Dxf,
            damaged: Damaged::FanOut,
            bytes: dxf_of(vec![insert_of("B", 30_000)], vec![block(vec![dxf_line(0.0)])]),
            limits: few_pieces,
            expect: refused(FileRefusal::TooMany { what: CountWhat::Pieces, limit: 1000 }),
        },
        Damage {
            format: FormatId::Dxf,
            damaged: Damaged::DeepNesting,
            bytes: dxf_of(vec![insert_of("B", 1)], vec![block(vec![dxf_line(0.0), insert_of("B", 1)])]),
            limits: standard,
            expect: curves(Limits::MAX_DEPTH_DXF_INSERTS, left(named("INSERT"), LeftOutWhy::NotRead)),
        },
        Damage {
            format: FormatId::Dxf,
            damaged: Damaged::Empty,
            bytes: dxf_of(vec![EntityType::Text(Text::default())], Vec::new()),
            limits: standard,
            expect: curves(0, left(named("TEXT"), LeftOutWhy::NotRead)),
        },
        Damage {
            format: FormatId::Svg,
            damaged: Damaged::NotANumber,
            bytes: svg("<path d=\"M 0 0 L nan 5\" stroke=\"black\"/>"),
            limits: standard,
            // usvg stops the path data at the number that is not one and drops the path of a point before the reader
            // sees it, as it did for the released reader: nothing comes in and nothing is named
            expect: curves(0, Vec::new()),
        },
        Damage {
            format: FormatId::Svg,
            damaged: Damaged::DeepNesting,
            bytes: svg(&format!("{}{}", "<g>".repeat(2000), "</g>".repeat(2000))),
            limits: standard,
            expect: refused(FileRefusal::TooDeep { format: FormatId::Svg, limit: Limits::MAX_DEPTH_SVG }),
        },
        Damage {
            format: FormatId::Svg,
            damaged: Damaged::Empty,
            bytes: Vec::new(),
            limits: standard,
            expect: refused(FileRefusal::NotThisFormat { format: FormatId::Svg }),
        },
        Damage {
            format: FormatId::Iges,
            damaged: Damaged::NotANumber,
            bytes: iges(&[
                line_entity(ON_ITS_OWN, "110,NaN,0.,0.,10.,0.,0.;"),
                line_entity(ON_ITS_OWN, "110,0.,0.,0.,10.,0.,0.;"),
            ]),
            limits: standard,
            expect: curves(1, left(EntityName::IgesType { number: 110 }, LeftOutWhy::Invalid)),
        },
        Damage {
            format: FormatId::Iges,
            damaged: Damaged::FanOut,
            bytes: iges(&[
                line_entity(THROUGH_ANOTHER, "110,0.,0.,0.,10.,0.,0.;"),
                IgesEntity {
                    typ: 412,
                    status: ON_ITS_OWN,
                    params: "412,1,1.,0.,0.,0.,1000,1000,1.,1.,0.,0;".to_owned(),
                },
            ]),
            limits: few_pieces,
            expect: refused(FileRefusal::TooMany { what: CountWhat::Pieces, limit: 1000 }),
        },
        Damage {
            format: FormatId::Iges,
            damaged: Damaged::DeepNesting,
            // a subfigure (3) holding a line (1) and itself, placed once by an instance (5)
            bytes: iges(&[
                line_entity(THROUGH_ANOTHER, "110,0.,0.,0.,10.,0.,0.;"),
                IgesEntity { typ: 308, status: THROUGH_ANOTHER, params: "308,0,4HCELL,2,1,3;".to_owned() },
                IgesEntity { typ: 408, status: ON_ITS_OWN, params: "408,3,0.,0.,0.,1.;".to_owned() },
            ]),
            limits: standard,
            expect: curves(Limits::MAX_DEPTH_IGES_SUBFIGURES - 1, Vec::new()),
        },
        Damage {
            format: FormatId::Iges,
            damaged: Damaged::Empty,
            bytes: Vec::new(),
            limits: standard,
            expect: refused(FileRefusal::NotThisFormat { format: FormatId::Iges }),
        },
    ]
}
