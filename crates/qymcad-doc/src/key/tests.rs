//! THE KEY OF A SKETCH BY ITS SUMS is the key of its serialization, bit for bit: summed whole, and carried from the
//! sketch before through every kind of write.

use qymcad_math::{Length, Point2};

use super::feed::KeyHasher;
use super::sources::feed_source;
use super::sums::{SketchSums, Summed};
use super::{StoreDigests, record_digest};
use crate::records::{
    BasePlane, ContourClosure, ContourRec, EntityKind, EntityRec, EntityUse, FrameShift, LinePoints, NoteRec, SideRec,
    SketchFrame, SketchPlane, SketchPointRec, SketchRec, SourceRec,
};
use crate::{Id, Name, RememberedRegions, Store, StoreEdit};

/// A sketch of two points, a line and a circle with its contour; no store holds as many records as another it could be
/// taken for.
fn drawn() -> SketchRec {
    let id = Id::<SketchPointRec>::from_raw;
    let mut sketch = SketchRec {
        id: Id::from_raw(1),
        name: Name::Given("s".to_owned()),
        plane: SketchPlane::World(BasePlane::Xy),
        frame: SketchFrame {
            anchor: id(2),
            origin: id(3),
            x_guide: id(4),
            y_guide: id(5),
            shift: FrameShift::Projected,
            seat: qymcad_math::SeatRule::PositiveAxes,
        },
        source: None,
        points: Store::default(),
        entities: Store::default(),
        constraints: Store::default(),
        figures: Store::default(),
        patterns: Store::default(),
        texts: Store::default(),
        notes: Store::default(),
        projections: Store::default(),
        offsets: Store::default(),
        contours: Store::default(),
        remembered: RememberedRegions::default(),
    };
    for raw in 2..7_u32 {
        let point = SketchPointRec::drawn(id(u64::from(raw)), Point2 { x: f64::from(raw), y: 1.5 });
        StoreEdit::over(&mut sketch.points).insert(point).expect("a fresh id");
    }
    let line = EntityKind::Line(LinePoints { start: id(2), end: id(6) });
    let circle = EntityKind::Circle { centre: id(6), radius: Length::mm(3.0) };
    for made in [
        EntityRec { id: Id::from_raw(8), kind: line, usage: EntityUse::Geometry },
        EntityRec { id: Id::from_raw(9), kind: circle, usage: EntityUse::Construction },
    ] {
        StoreEdit::over(&mut sketch.entities).insert(made).expect("a fresh id");
    }
    let note = NoteRec { id: Id::from_raw(10), at: Point2 { x: 1.0, y: 2.0 }, text: "n".to_owned() };
    for raw in 10..13 {
        StoreEdit::over(&mut sketch.notes)
            .insert(NoteRec { id: Id::from_raw(raw), ..note.clone() })
            .expect("a fresh id");
    }
    let contour = ContourRec {
        id: Id::from_raw(14),
        boundary: vec![Id::from_raw(9)],
        parent: None,
        closure: ContourClosure::Closed,
        glyph: None,
        mark: None,
        place: None,
    };
    StoreEdit::over(&mut sketch.contours).insert(contour).expect("a fresh id");
    sketch
}

/// The hash of `sketch` fed by `sums`.
fn fed(sketch: &SketchRec, sums: &SketchSums) -> u128 {
    let mut hasher = KeyHasher::start();
    sums.feed(sketch, &mut hasher);
    hasher.finish()
}

/// Every store of `sketch` digested by itself.
fn digested(sketch: &SketchRec) -> StoreDigests {
    StoreDigests {
        points: record_digest(&sketch.points),
        entities: record_digest(&sketch.entities),
        constraints: record_digest(&sketch.constraints),
        figures: record_digest(&sketch.figures),
        patterns: record_digest(&sketch.patterns),
        texts: record_digest(&sketch.texts),
        notes: record_digest(&sketch.notes),
        projections: record_digest(&sketch.projections),
        offsets: record_digest(&sketch.offsets),
        contours: record_digest(&sketch.contours),
    }
}

#[test]
fn a_sketch_fed_by_its_sums_is_fed_as_its_serialization_whatever_was_written() {
    let mut sketch = drawn();
    let mut sums = SketchSums::of(&sketch, None);
    assert_eq!(fed(&sketch, &sums), record_digest(&sketch), "summed whole");
    assert_eq!(sums.digests(), digested(&sketch), "the stores summed whole");
    let writes: [fn(&mut SketchRec); 7] = [
        |s| StoreEdit::over(&mut s.points).get_mut(Id::from_raw(6)).expect("a point").at.x = 9.0,
        |s| drop(StoreEdit::over(&mut s.notes).remove(Id::from_raw(11))),
        |s| {
            let point = SketchPointRec::drawn(Id::from_raw(20), Point2 { x: 0.0, y: -4.0 });
            StoreEdit::over(&mut s.points).insert(point).expect("a fresh id");
        },
        |s| StoreEdit::over(&mut s.contours).get_mut(Id::from_raw(14)).expect("a contour").boundary.clear(),
        |s| s.name = Name::Given("other".to_owned()),
        // written over and over with a copy held each time: the log no longer reaches back
        |s| {
            for _ in 0..12 {
                let held = s.points.clone();
                StoreEdit::over(&mut s.points).get_mut(Id::from_raw(6)).expect("a point").at.y += 1.0;
                drop(held);
            }
        },
        |s| drop(StoreEdit::over(&mut s.entities).remove(Id::from_raw(9))),
    ];
    let mut keys = vec![record_digest(&sketch)];
    for (at, write) in writes.into_iter().enumerate() {
        let before = sketch.clone();
        write(&mut sketch);
        sums = SketchSums::of(&sketch, Some(Summed { sketch: &before, sums: &sums }));
        assert_eq!(fed(&sketch, &sums), record_digest(&sketch), "after write {at}");
        assert_eq!(sums, SketchSums::of(&sketch, None), "after write {at}: carried as summed whole");
        assert_eq!(sums.digests(), digested(&sketch), "after write {at}: the stores");
        keys.push(record_digest(&sketch));
    }
    keys.sort_unstable();
    keys.dedup();
    assert_eq!(keys.len(), 8, "GUARD: every write made another sketch");
}

/// A SOURCE FED BY ITS DIGESTS IS THE KEY OF ITS SERIALIZATION, bit for bit, over every number of side files and every
/// length of bytes about the step of the digest; and feeding it passes over no bytes. The value is stamped into saved
/// files: another one would rebuild every document that embeds a file.
#[test]
fn a_source_fed_by_its_digests_is_the_key_of_its_serialization() {
    use qymcad_math::work::{WorkKind, counted};

    let run = |len: usize| (0..len).map(|k| u8::try_from(k % 251).unwrap_or(0)).collect::<Vec<u8>>();
    for len in [0, 1, 15, 16, 17, 4096] {
        for files in 0..3_usize {
            let side = (0..files)
                .map(|k| SideRec { name: format!("side-{k}.bin"), bytes: run(len + k).into() })
                .collect::<Vec<SideRec>>();
            let source = SourceRec {
                id: Id::from_raw(7),
                file_name: "engine.step".to_owned(),
                extension: "step".to_owned(),
                bytes: run(len).into(),
                side,
            };
            let mut hasher = KeyHasher::start();
            let fed = counted(|| feed_source(&source, &mut hasher));
            assert_eq!(hasher.finish(), record_digest(&source), "{len} bytes with {files} side files");
            assert_eq!(fed.work.of(WorkKind::ByteDigested), 0, "{len} bytes with {files} side files");
        }
    }
}
