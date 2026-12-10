//! A REFUSAL AFTER AN EDIT STANDS AS THE OPENING OF THE SAVED FILE FINDS IT: a part of a square base and a square
//! extruded on its top face, and a line of one of the two sketches deleted - the base's, which leaves the part no body
//! and its dependents unbuilt, or the top's, which leaves the base standing and only the top refused. The faults the
//! running program says after the edit are the faults the same document says saved and opened again, and built anew
//! from nothing. Reported behaviour: an extrusion whose contour lost its lines stood refused while its dependents kept
//! the bodies of its last good build; the project saved and opened came apart - every dependent unbuilt, the sketches
//! on their faces unplaced.

use qymcad_ops::{SketchItems, SketchSeat};
use qymcad_rebuild::BodyKey;

use crate::bench::{Bench, CurveKind, curves_of, delete_items};

/// Which sketch loses a line.
#[derive(Clone, Copy, Debug)]
enum Edited {
    /// The base's: the part keeps no body.
    Base,
    /// The top's, on a face of the base: the base stands.
    Top,
}

#[test]
fn every_refusal_said_after_an_edit_is_said_again_by_the_saved_file_opened() {
    for edited in [Edited::Base, Edited::Top] {
        let mut bench = Bench::new(&format!("refused-after-an-edit-{edited:?}"));
        let base_sketch = bench.sketch();
        bench.square(base_sketch, 10.0);
        let base = bench.extrude(base_sketch, 10.0);
        let top = bench.top_face(BodyKey::own(base));
        let top_sketch = bench.sketch_on(SketchSeat::Face(bench.face_ref(base, top)));
        bench.square(top_sketch, 3.0);
        let _boss = bench.extrude(top_sketch, 5.0);
        assert!(bench.faults().is_empty(), "GUARD {edited:?}: the part builds whole: {:?}", bench.faults());
        let sketch = match edited {
            Edited::Base => base_sketch,
            Edited::Top => top_sketch,
        };
        let gone = curves_of(&bench.sketch_held(sketch), CurveKind::Line).into_iter().next().expect("a line");
        let _deleted = bench.run(&delete_items(sketch, SketchItems { entities: vec![gone], ..SketchItems::default() }));
        bench.settle();
        let running = bench.faults();
        assert!(!running.is_empty(), "GUARD {edited:?}: the edit leaves a refusal");
        let mut opened = bench.reopened("edited.qcad");
        assert_eq!(running, opened.faults(), "{edited:?}: the running program and the file opened say alike");
        // the file opened builds from its cache; built again from nothing, it says the same
        opened.built_anew();
        assert_eq!(running, opened.faults(), "{edited:?}: the running program and the file built anew say alike");
    }
}
