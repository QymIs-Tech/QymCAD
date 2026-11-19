//! The part a schema-2 file was saved in: the released program wrote the component worked in (`active_component`) and
//! opened the file stepped into it; the step carries it as the component the file opens in, the root and an id the
//! file no longer holds as no component.

use qymcad_compat::upgrade;

use crate::table::id;

/// A document of schema 2 of an assembly 1 holding a part 2, saved with `active` as its active component.
fn document(active: &str) -> String {
    format!(
        r#"(
    components: [
        (id: 1, name: "name-assembly", kind: Assembly, parent: None),
        (id: 2, name: "Block", kind: Part, parent: Some(1)),
    ],
    root: 1,
    active_component: {active},
)"#
    )
}

/// One active component a file may hold and where the file opens.
struct Row {
    active: &'static str,
    opens_in: Option<u64>,
}

#[test]
fn a_file_of_schema_two_opens_in_the_component_it_was_saved_in() {
    let rows = [
        Row { active: "Some(2)", opens_in: Some(2) },
        Row { active: "Some(1)", opens_in: None },
        Row { active: "Some(0)", opens_in: None },
        Row { active: "Some(77)", opens_in: None },
        Row { active: "None", opens_in: None },
    ];
    let mut faults = Vec::new();
    for Row { active, opens_in } in rows {
        let wanted = opens_in.map(id);
        let upgraded = upgrade(document(active).as_bytes(), 2).expect("the file is brought up");
        let opened_in = upgraded.file.components.opened_in;
        if opened_in != wanted {
            faults.push(format!("active_component {active}: opens in {opened_in:?}, not {wanted:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
