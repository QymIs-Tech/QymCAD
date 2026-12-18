//! THE ACTIVE SETUP OF THE SECTION: whatever setups are made, removed and made active in any order, the active one is
//! the one last made or last made active of those that stand, it survives a file written and read, and a file naming
//! none opens on the last made; new work on parts goes into it when it machines them, else into the only setup that
//! does.

#[expect(dead_code, reason = "each probe of the section takes what it needs of the shared parts")]
mod common;

use common::{Brought, as_version, brought, span};
use proptest::prelude::*;
use qymcad_cam::{
    CamOp, CamRefusal, CamSection, Made, PartCopyId, RecordOp, SECTION_VERSION, Setup, SetupAsk, SetupFor, SetupId,
    apply, check, read_section, write_section,
};
use qymcad_math::{Point3, Vec3};

/// One thing done to the setups: the places are taken over what stands.
#[derive(Clone, Debug)]
enum Draw {
    /// A setup of the parts of these places made.
    Add(Vec<usize>),
    /// The setup of this place removed.
    Remove(usize),
    /// The setup of this place made active.
    Activate(usize),
}

fn draw() -> impl Strategy<Value = Draw> {
    prop_oneof![
        prop::sample::subsequence(vec![0usize, 1, 2], 1..=3).prop_map(Draw::Add),
        (0usize..6).prop_map(Draw::Remove),
        (0usize..6).prop_map(Draw::Activate),
    ]
}

fn three_parts() -> Brought {
    brought(&[span(Point3::ORIGIN, Vec3 { x: 10.0, y: 10.0, z: 10.0 }); 3])
}

fn active(section: &CamSection) -> Option<SetupId> {
    section.active_setup().map(|entry| entry.id)
}

/// Where new work on `parts` goes, told by the words of the rule over the setups that stand.
fn wanted(section: &CamSection, parts: &[PartCopyId]) -> SetupFor {
    let of_all: Vec<SetupId> = section
        .setups()
        .filter(|entry| parts.iter().all(|part| entry.setup.parts.contains(part)))
        .map(|entry| entry.id)
        .collect();
    let in_none = |part: &PartCopyId| section.setups().all(|entry| !entry.setup.parts.contains(part));
    match of_all.as_slice() {
        all if active(section).is_some_and(|id| all.contains(&id)) => {
            SetupFor::One(active(section).expect("an active one"))
        }
        [only] => SetupFor::One(*only),
        [] if parts.iter().any(in_none) => SetupFor::NoSetup,
        [] => SetupFor::NotTogether,
        _ => SetupFor::Several,
    }
}

proptest! {
    #[test]
    fn new_work_goes_into_the_active_setup_else_the_only_one_of_its_parts(
        draws in prop::collection::vec(draw(), 1..10),
    ) {
        let Brought { mut section, parts } = three_parts();
        // the setups that stand in the order they were made, and the one made active among them
        let mut stand: Vec<SetupId> = Vec::new();
        let mut chosen: Option<SetupId> = None;
        for draw in draws {
            let at = |place: usize| (!stand.is_empty()).then(|| stand[place % stand.len()]);
            let op = match &draw {
                Draw::Add(places) => {
                    let of = places.iter().map(|place| parts[*place]).collect();
                    RecordOp::AddSetup(Box::new(SetupAsk::plain(Setup::of(of))))
                }
                Draw::Remove(place) => match at(*place) {
                    Some(id) => RecordOp::RemoveSetup(id),
                    None => continue,
                },
                Draw::Activate(place) => match at(*place) {
                    Some(id) => RecordOp::ActivateSetup(id),
                    None => continue,
                },
            };
            let applied = apply(&section, &CamOp::Record(op.clone()));
            if let RecordOp::ActivateSetup(id) = op {
                if active(&section) == Some(id) {
                    prop_assert_eq!(applied.err(), Some(CamRefusal::SetupUnchanged { setup: id }));
                    continue;
                }
                chosen = Some(id);
            } else if let RecordOp::RemoveSetup(id) = op {
                stand.retain(|held| *held != id);
                chosen = chosen.filter(|held| *held != id);
            } else {
                chosen = None;
            }
            let applied = applied.expect("applied");
            if let Draw::Add(_) = draw {
                let Made::Setup(id) = applied.made else { panic!("a setup made") };
                stand.push(id);
            }
            section = applied.section;
            prop_assert_eq!(active(&section), chosen.or(stand.last().copied()));
            let bytes = write_section(&section).expect("written");
            let read = read_section(&bytes).expect("read");
            prop_assert_eq!(&read, &section);
            let text = String::from_utf8(bytes.clone()).expect("text");
            let older = as_version(&text, &["active"], SECTION_VERSION);
            let older = read_section(older.as_bytes()).expect("a file naming no active setup reads");
            prop_assert_eq!(active(&older), stand.last().copied());
            for of in [vec![parts[0]], vec![parts[1], parts[2]], parts.clone()] {
                prop_assert_eq!(section.setup_for(&of), wanted(&section, &of), "{:?}", of);
            }
        }
    }
}

#[test]
fn a_setup_the_section_does_not_hold_is_not_made_active() {
    let gone = SetupId::of_raw(7);
    let refused = check(&three_parts().section, &CamOp::Record(RecordOp::ActivateSetup(gone)));
    assert_eq!(refused, Some(CamRefusal::NoSuchSetup { setup: gone }));
}

#[test]
fn a_file_naming_an_active_setup_it_does_not_hold_opens_on_the_last_made() {
    let Brought { mut section, parts } = three_parts();
    let mut made = Vec::new();
    for _ in 0..2 {
        let setup = RecordOp::AddSetup(Box::new(SetupAsk::plain(Setup::of(parts.clone()))));
        let applied = apply(&section, &CamOp::Record(setup)).expect("a setup made");
        let Made::Setup(id) = applied.made else { panic!("a setup made") };
        made.push(id);
        section = applied.section;
    }
    let first = RecordOp::ActivateSetup(made[0]);
    section = apply(&section, &CamOp::Record(first)).expect("the first made active").section;
    let text = String::from_utf8(write_section(&section).expect("written")).expect("text");
    let names = |id: SetupId| format!("active: Some((\n            raw: {},", id.raw());
    assert!(text.contains(&names(made[0])), "GUARD: the file names the active setup: {text}");
    let gone = text.replace(&names(made[0]), &names(SetupId::of_raw(900)));
    let read = read_section(gone.as_bytes()).expect("the file reads");
    assert_eq!(active(&read), Some(made[1]));
}
