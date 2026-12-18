//! THE NUMBERS OF THE TOOLS AND WHAT A DRILL IS GOOD FOR: an operation asked with any cutters and numbers leaves a
//! table where one number is one cutter and one cutter stands once; the cycle of a hole follows its depth; a drill is
//! refused where its flutes end.

#[expect(dead_code, reason = "each probe of the section takes what it needs of the shared parts")]
mod common;

use common::{SetUp, set_up};

use proptest::prelude::*;
use qymcad_cam::{
    CamOp, CamSection, CamTool, ContourRecord, DeepHole, DrillCycleKind, LibraryRecord, OperationDraft, OperationKind,
    RecordOp, apply,
};
use qymcad_math::Length;
use qymcad_toolpath::{Coolant, ToolNumber};

/// A contour asked with a cutter typed in its bar.
#[derive(Clone, Copy, Debug)]
struct Typed {
    /// The number typed.
    number: u32,
    /// The diameter typed, mm.
    diameter: u32,
}

fn typed() -> impl Strategy<Value = Typed> {
    (1_u32..5, 2_u32..6).prop_map(|(number, diameter)| Typed { number, diameter })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn one_number_of_the_table_is_one_cutter_whatever_is_typed(asked in proptest::collection::vec(typed(), 1..8)) {
        let SetUp { mut section, parts, setups } = set_up(1);
        for one in &asked {
            let wide = CamTool::fresh_end_mill().with_diameter(Length::mm(f64::from(one.diameter)));
            let wide = CamTool { number: one.number, ..wide };
            let given = section.numbered(&wide);
            prop_assert_eq!(&given.record, &wide.record, "another cutter given for {:?}", one);
            // the number typed is kept where no other cutter holds it and the cutter is not in the table yet
            let known = section.tools().any(|entry| entry.tool.record == wide.record);
            if !known && section.holder_of(one.number).is_none() {
                prop_assert_eq!(given.number, one.number, "the number typed is not kept");
            }
            let record = ContourRecord::of(vec![common::chain(parts[0], 4)], &given);
            let draft = OperationDraft { copies: qymcad_cam::OpCopies::One,
                setup: setups[0],
                name: None, coolant: Coolant::Off,
                tool: given,
                kind: OperationKind::Contour(record),
            };
            let op = CamOp::Record(RecordOp::AddRows(vec![draft.into()]));
            section = apply(&section, &op).expect("a contour added").section;
            for held in section.tools() {
                prop_assert_eq!(section.holder_of(held.tool.number), Some(held.id), "two cutters of one number");
                let alike = section.tools().filter(|entry| entry.tool.record == held.tool.record).count();
                prop_assert_eq!(alike, 1, "one cutter stands twice");
                prop_assert_eq!(section.number_shared(held.id), None);
            }
        }
    }

    #[test]
    fn a_hole_is_pecked_once_it_is_deeper_than_three_diameters(diameter in 0.5_f64..20.0, share in 0.1_f64..10.0) {
        prop_assume!((share - 3.0).abs() > 1e-6);
        let cutter = CamTool::fresh_drill(Length::mm(diameter)).hole_cutter().expect("a fresh drill");
        let hole = DeepHole { depth: Length::mm(diameter * share), cutter };
        let expected = if share > 3.0 {
            DrillCycleKind::Peck { step: Length::mm(diameter) }
        } else {
            DrillCycleKind::Drill
        };
        prop_assert_eq!(DrillCycleKind::by_tool(hole), expected);
    }
}

#[test]
fn a_cutter_of_a_library_is_kept_apart_from_one_typed_alike_and_found_again_under_its_own_number() {
    let SetUp { section, parts, setups } = set_up(1);
    let typed = CamTool::fresh_end_mill();
    let from = LibraryRecord { library: qymcad_home::ResourceId::declared("router-start"), key: "mine".to_owned() };
    let of_library = |number| CamTool::from_library(number, typed.record.clone(), from.clone());
    let cut = |section: &CamSection, tool: CamTool| {
        let record = ContourRecord::of(vec![common::chain(parts[0], 4)], &tool);
        let kind = OperationKind::Contour(record);
        let draft = OperationDraft {
            copies: qymcad_cam::OpCopies::One,
            setup: setups[0],
            name: None,
            coolant: Coolant::Off,
            tool,
            kind,
        };
        apply(section, &CamOp::Record(RecordOp::AddRows(vec![draft.into()]))).expect("a contour added").section
    };
    let first = cut(&section, typed.clone());
    let second = cut(&first, of_library(typed.number + 1));
    let held: Vec<u32> = second.tools().map(|entry| entry.tool.number).collect();
    assert_eq!(held, vec![typed.number, typed.number + 1], "the cutter of the library is taken for the one typed");
    let again = second.numbered(&of_library(9));
    assert_eq!(again, of_library(typed.number + 1), "the cutter of the library is not found again");
    assert_eq!(second.numbered(&typed), typed, "the cutter typed is not found again");
}

#[test]
fn past_the_highest_number_a_fresh_tool_takes_the_lowest_free() {
    let SetUp { section, parts, setups } = set_up(1);
    let mut section = section;
    for tool in [
        CamTool::fresh_end_mill(),
        CamTool { number: ToolNumber::MOST, ..CamTool::fresh_end_mill().with_diameter(Length::mm(4.0)) },
    ] {
        let record = ContourRecord::of(vec![common::chain(parts[0], 4)], &tool);
        let kind = OperationKind::Contour(record);
        let draft = OperationDraft {
            copies: qymcad_cam::OpCopies::One,
            setup: setups[0],
            name: None,
            coolant: Coolant::Off,
            tool,
            kind,
        };
        let op = CamOp::Record(RecordOp::AddRows(vec![draft.into()]));
        section = apply(&section, &op).expect("a contour added").section;
    }
    assert_eq!(section.next_tool_number(), 2);
    let third = CamTool::fresh_end_mill().with_diameter(Length::mm(3.0));
    assert_eq!(section.numbered(&third).number, 2, "T1 is held, and no number stands past the highest");
}
