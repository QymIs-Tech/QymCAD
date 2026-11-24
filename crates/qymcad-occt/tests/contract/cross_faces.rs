//! The rows of the cross matrix that work on faces of the body or take it apart: shell, plate, draft, push, removal and
//! split of faces, the split of the body and a piece of it, the surface layer (trim, copy, offset, patch, replace,
//! stitch), and the bodies made from the body's own mesh and bytes.

use std::sync::Arc;

use qymcad_kernel_port::{
    Answer, BodyKey, Continuity, DraftAsk, FaceOn, FaceSet, ImportAsk, Intent, MeshAsk, NameId, OffsetAsk, OpKind,
    PatchAsk, PieceCount, PiecesTaken, PlateJoin, PushAsk, Question, ReplaceAsk, ShellAsk, ShellSide, SolidIndex,
    SplitAsk, SplitFacesAsk, StitchAsk, TakeSolidAsk, ThickenAsk, TrimAsk, Work,
};
use qymcad_math::{Angle, Length, Plane, Point3, Relative, Unit3};

/// The first solid of a body taken as a body of its own, its pieces named as they were.
const FIRST_SOLID: TakeSolidAsk = TakeSolidAsk { solid: SolidIndex { index: 0 }, pieces: PiecesTaken::AsCarried };

use super::bodies::{BASE, Facts, FlatFace, recognised};
use super::cross::{AUX, Bound, Expect, Plan, Probe, Size, Sizes};
use super::fixture::{Ask, Kernel, Lands, block_work};

/// The largest flat face of the body.
fn flat(facts: &Facts) -> Option<FlatFace> {
    facts.any_flat()
}

/// The plane across the body at a height its size sets: from a third of the way up.
fn level_across(f: &Facts, size: Size) -> Plane {
    let e = f.span.max - f.span.min;
    let up = e.z * (0.3 + 0.5 * size.length / f.size());
    Plane { origin: Point3 { z: f.span.min.z + up, ..f.span.min }, normal: Unit3::Z }
}

/// The faces of the body copied into a sheet held as `body`.
fn sheet_of(k: &mut Kernel, faces: Vec<NameId>, body: u64) -> Option<()> {
    let ask = Ask::on(Lands { body, from: BASE }, Work::CopyFaces(FaceSet { faces }), Intent::ChangesFaces);
    k.apply(ask).ok().map(|_| ())
}

/// The edges bounding a face of the body.
fn face_edges(k: &Kernel, face: NameId) -> Vec<NameId> {
    let answer = k.ask(&Question::FaceEdges { face: FaceOn { body: BodyKey::from_bits(BASE), face } });
    if let Answer::FaceEdges(edges) = answer { edges } else { panic!("the edges of a face answered {answer:?}") }
}

/// A face sharing an edge with `face`.
fn neighbour(k: &Kernel, f: &Facts, face: NameId) -> Option<NameId> {
    let rim = face_edges(k, face);
    f.faces.iter().map(|g| g.name).find(|g| *g != face && face_edges(k, *g).iter().any(|e| rim.contains(e)))
}

/// The bound of a body grown or cut by `v` across any one side of its box.
fn across_box(f: &Facts, v: f64) -> f64 {
    let e = f.span.max - f.span.min;
    (e.x * e.y + e.y * e.z + e.z * e.x) * v
}

/// A plate of `drawn` mm^3 by the area of its face's triangles, on `beside` mm^3 of body: the triangles of a round rim
/// stand inside it and those of a round hole outside, so the exact plate is within a hundredth of the drawn one (a disc
/// of R8 is drawn 0.3 per cent small at the ordinary quality).
fn plate(drawn: f64, beside: Beside) -> Expect {
    let beside = match beside {
        Beside::Nothing => 0.0,
        Beside::Body { volume } => volume,
    };
    Expect::Between { least: beside + 0.99 * drawn, most: beside + 1.01 * drawn }
}

/// What a plate stands beside.
#[derive(Clone, Copy)]
enum Beside {
    /// Nothing: a plate apart.
    Nothing,
    /// The body it joins, of this volume, mm^3.
    Body {
        /// The volume.
        volume: f64,
    },
}

/// The rows of walls: shells and plates.
fn wall_rows() -> Vec<Probe> {
    vec![
        Probe {
            name: "the body hollowed inward, its largest flat face open",
            kind: OpKind::Shell,
            sizes: Sizes::Ranged,
            plan: |_, f, size| {
                let face = flat(f)?;
                let work = Work::Shell(ShellAsk {
                    reach: qymcad_kernel_port::ChainReach::Asked,
                    thickness: Length::mm(size.length),
                    side: ShellSide::Inward,
                    open: vec![face.name],
                });
                Some(Plan::on(work, Intent::RemovesVolumeInside, Expect::less(Bound { before: f.volume, limit: 0.0 })))
            },
        },
        Probe {
            name: "the largest flat face made a plate apart",
            kind: OpKind::Thicken,
            sizes: Sizes::Ranged,
            plan: |_, f, size| {
                let face = flat(f)?;
                let work = Work::Thicken(ThickenAsk {
                    face: face.name,
                    thickness: Length::mm(size.length),
                    join: PlateJoin::Apart,
                });
                Some(Plan::on(work, Intent::ChangesFaces, plate(face.area * size.length, Beside::Nothing)))
            },
        },
        Probe {
            name: "the largest flat face made a plate joined into the body",
            kind: OpKind::Thicken,
            sizes: Sizes::Ranged,
            plan: |_, f, size| {
                let face = flat(f)?;
                let work = Work::Thicken(ThickenAsk {
                    face: face.name,
                    thickness: Length::mm(size.length),
                    join: PlateJoin::Into { body: BodyKey::from_bits(BASE) },
                });
                Some(Plan::on(
                    work,
                    Intent::AddsVolume,
                    plate(face.area * size.length, Beside::Body { volume: f.volume }),
                ))
            },
        },
    ]
}

/// The rows that tilt, push, remove and split faces.
fn face_rows() -> Vec<Probe> {
    vec![
        Probe {
            name: "an upright flat face drafted about the bottom of the box",
            kind: OpKind::Draft,
            sizes: Sizes::Ranged,
            plan: |_, f, size| {
                let side = f
                    .faces
                    .iter()
                    .find(|g| g.kind == qymcad_kernel_port::SurfaceKind::Plane && g.normal.get().z.abs() < 1e-9)?;
                let work = Work::Draft(DraftAsk {
                    faces: vec![side.name],
                    angle: Angle::degrees(40.0 * size.length / f.size()),
                    pull: Unit3::Z,
                    neutral: Plane { origin: f.span.min, normal: Unit3::Z },
                });
                let expect = Expect::Between { least: 0.5 * f.volume, most: 1.5 * f.volume };
                Some(Plan::on(work, Intent::ChangesFaces, expect))
            },
        },
        Probe {
            name: "the largest flat face pushed out",
            kind: OpKind::PushFace,
            sizes: Sizes::Ranged,
            plan: |_, f, size| {
                let face = flat(f)?;
                let work = Work::PushFace(PushAsk { face: face.name, distance: Length::mm(size.length) });
                Some(Plan::on(
                    work,
                    Intent::AddsVolume,
                    Expect::more(Bound { before: f.volume, limit: f.volume + across_box(f, size.length) }),
                ))
            },
        },
        Probe {
            name: "the largest flat face pushed in",
            kind: OpKind::PushFace,
            sizes: Sizes::Ranged,
            plan: |_, f, size| {
                let face = flat(f)?;
                let work = Work::PushFace(PushAsk { face: face.name, distance: Length::mm(-size.length) });
                let least = f.volume - across_box(f, size.length);
                Some(Plan::on(
                    work,
                    Intent::RemovesVolumeInside,
                    Expect::less(Bound { before: f.volume, limit: least }),
                ))
            },
        },
        Probe {
            name: "the walls of the holes removed and healed over",
            kind: OpKind::RemoveFaces,
            sizes: Sizes::Once,
            plan: |_, f, _| {
                let bores = f.bores();
                if bores.is_empty() {
                    return None;
                }
                let e = f.span.max - f.span.min;
                let work = Work::RemoveFaces(FaceSet { faces: bores });
                Some(Plan::on(
                    work,
                    Intent::ChangesFaces,
                    Expect::more(Bound { before: f.volume, limit: e.x * e.y * e.z }),
                ))
            },
        },
        Probe {
            name: "the faces split by a level plane, the body kept whole",
            kind: OpKind::SplitFaces,
            sizes: Sizes::Ranged,
            plan: |_, f, size| {
                let work = Work::SplitFaces(SplitFacesAsk { plane: level_across(f, size) });
                Some(Plan::on(work, Intent::ChangesFaces, Expect::about(f.volume)).split_on_purpose())
            },
        },
        Probe {
            name: "the body split in two by a level plane",
            kind: OpKind::SplitBody,
            sizes: Sizes::Ranged,
            plan: |_, f, size| {
                let work = Work::SplitBody(SplitAsk { plane: level_across(f, size) });
                let intent = Intent::SplitsInto { pieces: PieceCount::of(2) };
                Some(Plan::on(work, intent, Expect::about(f.volume)).split_on_purpose())
            },
        },
        Probe {
            name: "the lower piece of a split taken as a body",
            kind: OpKind::TakeSolid,
            sizes: Sizes::Ranged,
            plan: |k, f, size| {
                let split = Work::SplitBody(SplitAsk { plane: level_across(f, size) });
                let intent = Intent::SplitsInto { pieces: PieceCount::of(2) };
                k.apply(Ask::on(Lands { body: AUX, from: BASE }, split, intent)).ok()?;
                let work = Work::TakeSolid(FIRST_SOLID);
                let ask = Ask::on(Lands { body: super::cross::OUT, from: AUX }, work, Intent::ChangesFaces);
                Some(Plan::of(ask, Expect::less(Bound { before: f.volume, limit: 0.0 })).reading(&[AUX]))
            },
        },
    ]
}

/// The rows of the surface layer.
fn sheet_rows() -> Vec<Probe> {
    vec![
        Probe {
            name: "a copy of the largest flat face trimmed by a block across its middle",
            kind: OpKind::Trim,
            sizes: Sizes::Ranged,
            plan: |k, f, size| {
                let face = flat(f)?;
                sheet_of(k, vec![face.name], AUX)?;
                let e = f.span.max - f.span.min;
                let cut = f.span.min.x + e.x * (0.3 + 0.5 * size.length / f.size());
                let reach = e.x + e.y + e.z + 10.0;
                let corner = Point3 { x: cut, y: f.span.min.y - reach, z: f.span.min.z - reach };
                k.apply(Ask::new_body(AUX + 1, block_work(3.0 * reach, corner, qymcad_kernel_port::Combine::NewBody)))
                    .ok()?;
                let keep = Point3 { x: f.span.min.x - 1.0, ..face.at };
                let work = Work::Trim(TrimAsk { tool: BodyKey::from_bits(AUX + 1), keep });
                let ask = Ask::on(Lands { body: super::cross::OUT, from: AUX }, work, Intent::ChangesFaces);
                Some(Plan::of(ask, Expect::Sheet).reading(&[AUX, AUX + 1]))
            },
        },
        Probe {
            name: "the largest flat face copied into a sheet",
            kind: OpKind::CopyFaces,
            sizes: Sizes::Once,
            plan: |_, f, _| {
                let work = Work::CopyFaces(FaceSet { faces: vec![flat(f)?.name] });
                Some(Plan::on(work, Intent::ChangesFaces, Expect::Sheet))
            },
        },
        Probe {
            name: "the largest flat face offset into a sheet",
            kind: OpKind::OffsetFaces,
            sizes: Sizes::Ranged,
            plan: |_, f, size| {
                let work =
                    Work::OffsetFaces(OffsetAsk { faces: vec![flat(f)?.name], distance: Length::mm(size.length) });
                Some(Plan::on(work, Intent::ChangesFaces, Expect::Sheet))
            },
        },
        Probe {
            name: "a patch spanned over the rim of the largest flat face",
            kind: OpKind::Patch,
            sizes: Sizes::Once,
            plan: |k, f, _| {
                let edges = face_edges(k, flat(f)?.name);
                let work = Work::Patch(PatchAsk { edges, continuity: Continuity::Position });
                Some(Plan::on(work, Intent::ChangesFaces, Expect::Sheet).may_refuse())
            },
        },
        Probe {
            name: "the largest flat face replaced by a copy of itself",
            kind: OpKind::ReplaceFaces,
            sizes: Sizes::Once,
            plan: |k, f, _| {
                let face = flat(f)?;
                sheet_of(k, vec![face.name], AUX)?;
                let work = Work::ReplaceFaces(ReplaceAsk { faces: vec![face.name], surface: BodyKey::from_bits(AUX) });
                Some(Plan::on(work, Intent::ChangesFaces, Expect::about(f.volume)).reading(&[AUX]))
            },
        },
        Probe {
            name: "copies of the largest flat face and a neighbour stitched along their edge",
            kind: OpKind::Stitch,
            sizes: Sizes::Once,
            plan: |k, f, _| {
                let face = flat(f)?;
                let next = neighbour(k, f, face.name)?;
                sheet_of(k, vec![face.name], AUX)?;
                sheet_of(k, vec![next], AUX + 1)?;
                let sheets = vec![BodyKey::from_bits(AUX), BodyKey::from_bits(AUX + 1)];
                let work = Work::Stitch(StitchAsk { sheets, gap: Length::mm(1e-3) });
                Some(Plan::made(work, Expect::Sheet).reading(&[AUX, AUX + 1]))
            },
        },
    ]
}

/// The rows that make a body of the body's own mesh and bytes.
fn made_rows() -> Vec<Probe> {
    vec![
        Probe {
            name: "the display mesh of the body made a body of flat faces",
            kind: OpKind::FromMesh,
            sizes: Sizes::Once,
            plan: |_, f, _| {
                let mesh = f.built.mesh().clone();
                let volume = mesh.volume();
                Some(Plan::made(Work::FromMesh(MeshAsk { mesh: Arc::new(mesh) }), Expect::about(volume)))
            },
        },
        Probe {
            name: "the display mesh of the body recognised into exact faces",
            kind: OpKind::Recognise,
            sizes: Sizes::Once,
            plan: |_, f, _| {
                let mesh = f.built.mesh().clone();
                let drawn = mesh.volume();
                let room = (drawn - f.volume).abs() * 2.0 + 1e-3 * f.volume;
                let expect = Expect::Between { least: f.volume - room, most: f.volume + room };
                Some(Plan::made(recognised(mesh), expect).may_refuse())
            },
        },
        Probe {
            name: "the bytes of the body landed as an import at a scale",
            kind: OpKind::LandImport,
            sizes: Sizes::Ranged,
            plan: |k, f, size| {
                let blobs = k.session().save_bodies(&[BodyKey::from_bits(BASE)]).ok()?;
                let shape = blobs.blobs.first()?.shape.clone();
                let scale = 0.5 + 3.0 * size.length / f.size();
                let work = Work::LandImport(ImportAsk { shape, scale: Relative::of(scale) });
                Some(Plan::made(work, Expect::about(f.volume * scale * scale * scale)))
            },
        },
    ]
}

/// Every row of this file.
pub(crate) fn probes() -> Vec<Probe> {
    let mut all = wall_rows();
    all.extend(face_rows());
    all.extend(sheet_rows());
    all.extend(made_rows());
    all
}
