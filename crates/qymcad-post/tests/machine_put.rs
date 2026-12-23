//! A FIELD OF THE FILE OF A MACHINE WRITTEN AGAIN AS A CARD PUTS IT: over every built-in machine and every field a card
//! changes, the text written reads, holds the value put, and keeps every comment and every other field as it stood; a
//! value the profile refuses writes nothing; a field an older file leaves out is added.

#[expect(dead_code, reason = "each probe of the post takes what it needs of the shared reference part")]
mod common;

use common::{comments, text_of};
use std::num::NonZeroU16;

use qymcad_phrase::DisplayName;
use qymcad_post::{
    Machine, MachinePut, NosePut, NoseShown, PlatePut, RatesPut, RpmPut, SpindleRange, Table, ToolChange, Travels,
    TravelsPut, built_in_machines,
};
use qymcad_toolpath::{ChangeSeconds, MachineFrame};

/// Travels put.
const TRAVELS: TravelsPut = TravelsPut { x_mm: 600.0, y_mm: 400.5, z_mm: 120.0 };
/// A table put with its thickness.
const THICK: PlatePut = PlatePut { width_mm: 700.0, depth_mm: 500.0, thickness_mm: Some(20.0) };
/// A table put with none.
const THIN: PlatePut = PlatePut { width_mm: 300.0, depth_mm: 200.0, thickness_mm: None };
/// Speeds put.
const RPM: RpmPut = RpmPut { min_rpm: 6000.0, max_rpm: 24000.0 };

/// A nose put: the body of a spindle of 52 mm round an ER11 collet, 80 mm of it drawn.
const NOSE: NosePut = NosePut { diameter_mm: 52.0, height_mm: 80.0 };

/// A field put and whether a machine holds it.
struct Asked {
    put: MachinePut,
    holds: fn(&Machine) -> bool,
}

/// Every field a card puts, known and not known.
fn asked() -> Vec<Asked> {
    vec![
        Asked {
            put: MachinePut::Travels(Some(TRAVELS)),
            holds: |machine| TravelsPut::of(machine.travels()) == Some(TRAVELS),
        },
        Asked {
            put: MachinePut::Name("The router \"by the window\"".to_owned()),
            holds: |machine| machine.shown() == DisplayName::Given("The router \"by the window\"".to_owned()),
        },
        Asked { put: MachinePut::Travels(None), holds: |machine| machine.travels() == Travels::Unknown },
        Asked { put: MachinePut::Table(Some(THICK)), holds: |machine| PlatePut::of(machine.table()) == Some(THICK) },
        Asked { put: MachinePut::Table(Some(THIN)), holds: |machine| PlatePut::of(machine.table()) == Some(THIN) },
        Asked { put: MachinePut::Table(None), holds: |machine| machine.table() == Table::Unknown },
        Asked { put: MachinePut::Spindle(Some(RPM)), holds: |machine| RpmPut::of(machine.spindle()) == Some(RPM) },
        Asked { put: MachinePut::Spindle(None), holds: |machine| *machine.spindle() == SpindleRange::Unknown },
        Asked {
            put: MachinePut::Rapid(Some(RatesPut { xy_mm_min: 5000.0, z_mm_min: 2000.0 })),
            holds: |machine| RatesPut::of(machine.rapid()) == Some(RatesPut { xy_mm_min: 5000.0, z_mm_min: 2000.0 }),
        },
        Asked {
            put: MachinePut::FeedMost(Some(RatesPut { xy_mm_min: 3000.0, z_mm_min: 1000.0 })),
            holds: |machine| {
                RatesPut::of(machine.feed_most()) == Some(RatesPut { xy_mm_min: 3000.0, z_mm_min: 1000.0 })
            },
        },
        Asked { put: MachinePut::FeedMost(None), holds: |machine| RatesPut::of(machine.feed_most()).is_none() },
        Asked {
            put: MachinePut::Frame(MachineFrame::Rigid),
            holds: |machine| machine.limits().frame == MachineFrame::Rigid,
        },
        Asked {
            put: MachinePut::Frame(MachineFrame::Desktop),
            holds: |machine| machine.limits().frame == MachineFrame::Desktop,
        },
        Asked {
            put: MachinePut::ToolChange(ToolChange::ByHand),
            holds: |machine| machine.tool_change() == ToolChange::ByHand,
        },
        Asked {
            put: MachinePut::ToolChange(ToolChange::Changer { pockets: NonZeroU16::new(12).expect("twelve") }),
            holds: |machine| matches!(machine.tool_change(), ToolChange::Changer { pockets } if pockets.get() == 12),
        },
        Asked {
            put: MachinePut::ChangeTime(Some(7.5)),
            holds: |machine| machine.change_time() == ChangeSeconds::new(7.5),
        },
        Asked { put: MachinePut::ChangeTime(None), holds: |machine| machine.change_time().is_none() },
        Asked {
            put: MachinePut::Nose(Some(NOSE)),
            holds: |machine| NoseShown::of(machine.spindle_nose()) == NoseShown::Cylinder(NOSE),
        },
        Asked {
            put: MachinePut::Nose(None),
            holds: |machine| NoseShown::of(machine.spindle_nose()) == NoseShown::Unknown,
        },
        Asked {
            put: MachinePut::Source("https://example.org/a \"quoted\" page".to_owned()),
            holds: |machine| machine.source() == "https://example.org/a \"quoted\" page",
        },
    ]
}

#[test]
fn every_field_put_on_every_built_in_machine_reads_back_and_keeps_the_comments_and_the_rest() {
    let mut failures = Vec::new();
    for built_in in built_in_machines() {
        let text = text_of(&built_in);
        let before = Machine::parse(text.as_bytes()).expect("a built-in machine reads");
        for asked in asked() {
            let written = match Machine::rewritten(&text, &asked.put) {
                Ok(written) => written,
                Err(problem) => {
                    failures.push(format!("{}: {:?} refused: {problem:?}", built_in.name.as_str(), asked.put));
                    continue;
                }
            };
            let after = Machine::parse(written.as_bytes()).expect("the text written reads");
            if !(asked.holds)(&after) {
                failures.push(format!("{}: {:?} does not hold", built_in.name.as_str(), asked.put));
            }
            if comments(&written) != comments(&text) {
                failures.push(format!("{}: {:?} lost a comment", built_in.name.as_str(), asked.put));
            }
            if after.id() != before.id() || after.controller() != before.controller() {
                failures.push(format!("{}: {:?} changed another field", built_in.name.as_str(), asked.put));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn a_value_the_profile_refuses_writes_nothing() {
    let text = built_in_machines().first().map(text_of).expect("a built-in machine");
    let refused = [
        MachinePut::Travels(Some(TravelsPut { x_mm: -1.0, y_mm: 100.0, z_mm: 100.0 })),
        MachinePut::Spindle(Some(RpmPut { min_rpm: 20000.0, max_rpm: 1000.0 })),
        MachinePut::Rapid(Some(RatesPut { xy_mm_min: 0.0, z_mm_min: 100.0 })),
        MachinePut::Nose(Some(NosePut { diameter_mm: 0.0, height_mm: 80.0 })),
        MachinePut::ChangeTime(Some(0.0)),
        MachinePut::ChangeTime(Some(-3.0)),
    ];
    for put in refused {
        assert!(Machine::rewritten(&text, &put).is_err(), "{put:?} is written");
    }
}

#[test]
fn a_field_an_older_file_leaves_out_is_added_and_reads_whatever_comments_stand_around_its_end() {
    // the record ending in a comment that holds a closing bracket, and a comment after the record holding one
    let tails = ["", "// the last (of all)\n", "/* closed ) here */\n"];
    for machine in built_in_machines() {
        let text = text_of(&machine);
        let without: String = text
            .lines()
            .filter(|line| !line.trim_start().starts_with("source:"))
            .fold(String::new(), |kept, line| kept + line + "\n");
        let close = without.rfind(')').expect("a record closes");
        let last_field = without[..close].trim_end().len();
        let mut shapes: Vec<String> = tails
            .iter()
            .map(|tail| format!("{}    // more (to come)\n{}{tail}", &without[..close], &without[close..]))
            .collect();
        shapes.push(format!("#![enable(implicit_some)]\n{without}"));
        shapes.push(format!("{} // the last (one){}", &without[..last_field], &without[last_field..]));
        for shape in shapes {
            let before = Machine::parse(shape.as_bytes()).expect("a file with no source reads");
            assert_eq!(before.source(), "");
            let written = Machine::rewritten(&shape, &MachinePut::Source("maker's page".to_owned()))
                .unwrap_or_else(|problem| panic!("{}: {problem:?}\n{shape}", machine.name.as_str()));
            let after = Machine::parse(written.as_bytes()).expect("reads");
            assert_eq!(after.source(), "maker's page");
            // each comment with the line it stands on, so a comment moved to another line is seen
            let lines = |text: &str| -> Vec<String> {
                qymcad_home::ron_comments(text)
                    .into_iter()
                    .map(|here| {
                        let start = text[..here.start].rfind('\n').map_or(0, |at| at + 1);
                        text[start..here.end].to_owned()
                    })
                    .collect()
            };
            assert_eq!(lines(&written), lines(&shape), "{}: a line of a comment changed", machine.name.as_str());
        }
    }
}
