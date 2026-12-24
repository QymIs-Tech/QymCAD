//! A FREE FORM IS TOLD FROM A PART BEFORE IT IS TAKEN APART: a relief that splits into thousands of patches is refused
//! by a typed reason after a few hundred of its triangles, and a part of as many triangles is recognised. Reported
//! behaviour: a relief of a million triangles was recognised for minutes and came out a body nothing could be done
//! with.

use qymcad_math::work::{WorkKind, counted};
use qymcad_meshfit::{MOST_REGIONS, RecogniseRefusal, RecogniseSettings, recognise, surfaces_of};

use crate::shapes::sheet;
use crate::specimens::{Counting, Exact, cuboid};

/// How far the corners of the relief are moved: many times the tolerance, so its patches are a triangle or two each.
const ROUGH: f64 = 0.2;

#[test]
fn a_relief_is_refused_as_a_free_form_with_the_work_of_a_few_hundred_seeds() {
    let mut failures = Vec::new();
    let mut runs = Vec::new();
    for cells in [80_usize, 160] {
        let relief = sheet(50.0, cells, &|p| 3.0 * (p.x * 0.31).sin() * (p.y * 0.17).cos()).noisy(ROUGH);
        let mesh = relief.mesh().expect("a generated mesh");
        let done = counted(|| recognise(&mesh, &RecogniseSettings::default(), &Exact, None, &Counting::never()));
        match done.answer {
            Err(RecogniseRefusal::FreeForm { regions }) if regions > MOST_REGIONS => {}
            other => failures.push(format!("a relief of {} triangles: {other:?}", mesh.triangles().len())),
        }
        runs.push(done.work.of(WorkKind::RunMade));
    }
    if let [small, large] = runs[..]
        && large > 2 * small
    {
        failures
            .push(format!("four times the triangles took {large} fits against {small}: the relief was taken apart"));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_relief_has_no_surfaces_to_give() {
    let relief = sheet(50.0, 160, &|p| 3.0 * (p.x * 0.31).sin() * (p.y * 0.17).cos()).noisy(ROUGH);
    let mesh = relief.mesh().expect("a generated mesh");
    let told = surfaces_of(&mesh, &RecogniseSettings::default(), None, &Counting::never());
    let regions = match told {
        Err(RecogniseRefusal::FreeForm { regions }) => regions,
        other => panic!("a relief came back with {:?}", other.map(|found| found.len())),
    };
    assert!(regions > MOST_REGIONS, "{regions} regions are told as too many");
}

#[test]
fn a_box_of_as_many_triangles_is_recognised() {
    let mesh = cuboid(70).mesh().expect("a generated mesh");
    assert!(mesh.triangles().len() > 50_000, "setup: {} triangles", mesh.triangles().len());
    let found = recognise(&mesh, &RecogniseSettings::default(), &Exact, None, &Counting::never()).expect("a box");
    assert_eq!(found.faces.len(), 6, "a box has six faces");
}
