//! THE MACHINE OF THE PROJECT: chosen once for every setup in one step, its copy kept in side files of the section that
//! are put and dropped with it; taken by the first setup of a project that has none; and a project whose setups were
//! each given a machine opens as it was and lets them go when one is chosen for all.

#[expect(dead_code, reason = "each probe of the section takes what it needs of the shared parts")]
mod common;

use common::{OwnKit, SetUp, brought, kit_of, set_up, span, with_own_kit};
use qymcad_cam::{
    Applied, CamOp, CamRefusal, CamSection, KitAsk, KitHeld, KitHome, Made, RecordOp, Setup, SetupAsk, SetupChangeAsk,
    SetupKit, apply, check, read_section, write_section,
};
use qymcad_doc::SideName;
use qymcad_home::ResourceId;
use qymcad_math::{Point3, Vec3};

/// The names of the side files `names`, as written.
fn names_of<'a>(names: impl IntoIterator<Item = &'a SideName>) -> Vec<&'a str> {
    names.into_iter().map(SideName::as_str).collect()
}

/// The files `change` puts and then those it drops.
struct Files<'a> {
    put: Vec<&'a str>,
    drop: Vec<&'a str>,
}

/// The side files `applied` puts and drops, by their names.
fn files_of(applied: &Applied) -> Files<'_> {
    let put = names_of(applied.change.put.iter().map(|put| &put.name));
    Files { put, drop: names_of(&applied.change.drop) }
}

/// `ask` chosen for the project.
fn choose(ask: KitAsk) -> CamOp {
    CamOp::Record(RecordOp::ChooseKit(ask))
}

/// The machine told apart by `mark`, chosen.
fn machine(mark: u8) -> CamOp {
    choose(KitAsk::Machine(kit_of(mark)))
}

/// The id of the machine every setup of `section` is written for, and what keeps it.
fn kits(section: &CamSection) -> Vec<KitHeld> {
    section.setups().map(|entry| section.kit_in(entry.id)).collect()
}

#[test]
fn a_machine_chosen_is_that_of_every_setup_and_its_files_go_when_another_is_chosen() {
    let held = set_up(2).section;
    let grbl = SetupKit::Unbound { controller: ResourceId::declared("grbl") };
    assert!(held.kit().is_none(), "a project has a machine before one is chosen");
    assert!(kits(&held).iter().all(|kit| kit.kit == grbl), "a setup of no machine is not written for the first one");

    let first = apply(&held, &machine(1)).expect("a machine chosen");
    assert_eq!(files_of(&first).put, ["project-1-machine.ron", "project-1-controller.ron"]);
    assert_eq!(files_of(&first).drop, [""; 0]);
    for kit in kits(&first.section) {
        assert_eq!(kit.home, KitHome::Project);
        assert_eq!(kit.kit.machine().map(ResourceId::as_str), Some("my-router"), "a setup is left without it");
    }
    let text = write_section(&first.section).expect("written");
    assert_eq!(read_section(&text), Ok(first.section.clone()), "the machine of the project is not read back");

    // the same bytes: nothing to change; other bytes of the same id: taken again into files of new names
    assert_eq!(check(&first.section, &machine(1)), Some(CamRefusal::KitUnchanged));
    let second = apply(&first.section, &machine(2)).expect("the files of the machine changed");
    assert_eq!(files_of(&second).put, ["project-2-machine.ron", "project-2-controller.ron"]);
    assert_eq!(files_of(&second).drop, ["project-1-machine.ron", "project-1-controller.ron"]);

    // a controller alone: the copy goes; the same again is no change
    let fanuc = || choose(KitAsk::Controller(ResourceId::declared("fanuc-0i")));
    let alone = apply(&second.section, &fanuc()).expect("a controller alone");
    assert_eq!(files_of(&alone).drop, ["project-2-machine.ron", "project-2-controller.ron"]);
    assert_eq!(files_of(&alone).put, [""; 0]);
    assert!(kits(&alone.section).iter().all(|kit| kit.kit.machine().is_none()));
    assert_eq!(check(&alone.section, &fanuc()), Some(CamRefusal::KitUnchanged));
    // a machine after it never takes the name of a file before it
    let third = apply(&alone.section, &machine(1)).expect("a machine again");
    assert_eq!(files_of(&third).put, ["project-3-machine.ron", "project-3-controller.ron"]);

    // a setup taken out leaves the files of the project where they are
    let setup = first.section.setups().next().expect("a setup").id;
    let gone = apply(&first.section, &CamOp::Record(RecordOp::RemoveSetup(setup))).expect("removed");
    assert!(files_of(&gone).drop.is_empty(), "the machine of the project went with a setup");
}

#[test]
fn a_machine_of_no_bytes_and_a_setup_asked_with_one_of_its_own_are_refused() {
    let SetUp { section, parts, setups } = set_up(1);
    let mut no_machine = kit_of(1);
    no_machine.machine.bytes = [].into();
    let mut no_controller = kit_of(1);
    no_controller.controller.bytes = [].into();
    for empty in [no_machine, no_controller] {
        let ask = KitAsk::Machine(empty);
        assert_eq!(check(&section, &choose(ask.clone())), Some(CamRefusal::KitEmpty));
        let first = SetupAsk { setup: Setup::of(parts.clone()), first: Some(ask) };
        assert_eq!(check(&section, &CamOp::Record(RecordOp::AddSetup(Box::new(first)))), Some(CamRefusal::KitEmpty));
    }
    let own = Setup { kit: Some(SetupKit::Unbound { controller: Setup::first_controller() }), ..Setup::of(parts) };
    let add = CamOp::Record(RecordOp::AddSetup(Box::new(SetupAsk::plain(own.clone()))));
    let change = CamOp::Record(RecordOp::ChangeSetup(Box::new(SetupChangeAsk { id: setups[0], setup: own })));
    for op in [add, change] {
        assert_eq!(check(&section, &op), Some(CamRefusal::KitNotHeld), "{op:?}");
        assert_eq!(apply(&section, &op).map(|applied| applied.section), Err(CamRefusal::KitNotHeld));
    }
}

#[test]
fn the_first_setup_brings_the_machine_worked_with_and_a_later_one_leaves_that_of_the_project() {
    let unit = span(Point3::ORIGIN, Vec3 { x: 10.0, y: 10.0, z: 10.0 });
    let brought = brought(&[unit]);
    let add = |mark| {
        let setup = Setup::of(brought.parts.clone());
        CamOp::Record(RecordOp::AddSetup(Box::new(SetupAsk { setup, first: Some(KitAsk::Machine(kit_of(mark))) })))
    };
    let first = apply(&brought.section, &add(1)).expect("the first setup");
    assert!(matches!(first.made, Made::Setup(_)));
    assert_eq!(files_of(&first).put, ["project-1-machine.ron", "project-1-controller.ron"]);
    let held = first.section.kit().cloned();
    let second = apply(&first.section, &add(2)).expect("the second setup");
    assert!(files_of(&second).put.is_empty(), "a later setup changes the machine of the project");
    assert_eq!(second.section.kit().cloned(), held);
}

#[test]
fn setups_each_given_a_machine_keep_them_until_one_is_chosen_for_all() {
    let held = set_up(2);
    let OwnKit { section, .. } = with_own_kit(&held.section, 1, 1);
    let homes: Vec<KitHome> = kits(&section).iter().map(|kit| kit.home).collect();
    assert_eq!(homes, [KitHome::Project, KitHome::Setup(held.setups[1])], "the setup lost its machine");
    let text = write_section(&section).expect("written");
    assert_eq!(read_section(&text), Ok(section.clone()), "written and read it is another project");

    // a margin changed keeps the machine of the setup; the setup asked without it is refused
    let own = section.setup(held.setups[1]).expect("the setup").clone();
    let change = |setup| CamOp::Record(RecordOp::ChangeSetup(Box::new(SetupChangeAsk { id: held.setups[1], setup })));
    let turned = Setup { side: qymcad_cam::SetupSide::Bottom, ..own.clone() };
    let kept = apply(&section, &change(turned)).expect("changed");
    assert_eq!(kept.section.kit_in(held.setups[1]), section.kit_in(held.setups[1]), "the change took the machine away");
    assert_eq!(check(&section, &change(Setup { kit: None, ..own })), Some(CamRefusal::KitNotHeld));

    // one chosen for all: the files of the setup go, every setup is written for the project's
    let own_files = [format!("setup-{}-1-machine.ron", held.setups[1].raw()), {
        format!("setup-{}-1-controller.ron", held.setups[1].raw())
    }];
    let chosen = apply(&section, &machine(1)).expect("one for all");
    assert_eq!(files_of(&chosen).drop, own_files, "the files of the machine of the setup stay");
    assert_eq!(files_of(&chosen).put, ["project-1-machine.ron", "project-1-controller.ron"]);
    assert!(kits(&chosen.section).iter().all(|kit| kit.home == KitHome::Project));

    // the setup taken out takes its own files
    let gone = apply(&section, &CamOp::Record(RecordOp::RemoveSetup(held.setups[1]))).expect("removed");
    assert_eq!(files_of(&gone).drop, own_files);
}
