//! A SAVED PROJECT OPENS AS IT RAN: the copy of a reported project autosaved before the report, the two lines the base
//! of a part of the servo block was extruded from deleted as they were deleted in the report - the faults the running
//! program says are the faults the document says built anew from nothing, as the next opening of the file builds it.
//! Reported behaviour: the program showed the project whole, and the file saved and opened came apart, the sketches on
//! the faces of the base unplaced. The sample is private: passed over where this tree has it not.

use qymcad_doc::{EntityRec, Id};
use qymcad_ops::SketchItems;

use crate::bench::{Bench, delete_items};

/// The sketch of the base of the servo's part, and the two lines its contour was cut from, by their numbers in the
/// file.
const SKETCH: u64 = 18_725;
/// The lines deleted in the report.
const LINES: [u64; 2] = [161_818, 161_819];

#[test]
fn the_lines_of_a_base_deleted_in_a_project_say_the_same_running_as_built_anew() {
    let mut bench = Bench::new("saved-base-lines");
    if !bench.sample_opened("servo-block/autosave.qcad") {
        return;
    }
    let delete = {
        let read = bench.session.read();
        let sketch = read.doc().sketches().iter().find(|s| s.id.raw() == SKETCH).expect("the sketch of the base");
        let lines: Vec<Id<EntityRec>> =
            sketch.entities.iter().filter(|e| LINES.contains(&e.id.raw())).map(|e| e.id).collect();
        assert_eq!(lines.len(), LINES.len(), "GUARD: the two lines stand in the sample");
        delete_items(sketch.id, SketchItems { entities: lines, ..SketchItems::default() })
    };
    let _deleted = bench.run(&delete);
    bench.settle();
    let live = bench.faults();
    bench.built_anew();
    assert_eq!(live, bench.faults(), "the running program says what the next opening of the file says");
}

/// THE PROJECT AS SAVED OPENS WHOLE: the base of the servo's part extruded from the contours its sketch still
/// has, the four small tabs whose lines were deleted left out with a yellow note - no operation after it unbuilt, no
/// sketch on its faces unplaced. Reported behaviour: the file saved and opened came apart.
#[test]
fn the_project_as_saved_opens_with_the_base_built_from_the_contours_it_still_has() {
    let mut bench = Bench::new("saved-project");
    if !bench.sample_opened("servo-block/saved.qcad") {
        return;
    }
    bench.built_anew();
    let said = bench.faults();
    let broken = ["rebuild-input-not-built", "rebuild-sketch-not-placed", "ref-lost-was-at"];
    let fallen: Vec<&String> = said.iter().filter(|row| broken.iter().any(|key| row.contains(key))).collect();
    assert!(fallen.is_empty(), "nothing after the base falls: {fallen:#?}");
    assert!(said.iter().any(|row| row.contains("rebuild-contours-lost")), "the lost tabs are said");
}
