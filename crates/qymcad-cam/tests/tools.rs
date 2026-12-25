//! THE NUMBERS OF THE TOOLS AND WHAT A DRILL IS GOOD FOR: an operation asked with any cutters and numbers leaves a
//! table where one number is one cutter and one cutter stands once; the cycle of a hole follows its depth; a drill is
//! refused where its flutes end.

#[expect(dead_code, reason = "each probe of the section takes what it needs of the shared parts")]
mod common;

use common::{SetUp, chain, flat, set_up};

use proptest::prelude::*;
use qymcad_cam::{
    CamOp, CamSection, CamTool, ContourRecord, DeepHole, DrillCycleKind, FaceRecord, FlatsRecord, LibraryRecord,
    OperationDraft, OperationKind, PocketRecord, RecordOp, SlotRecord, ToolOrigin, apply,
};
use qymcad_math::{Angle, Length, tol};
use qymcad_toolpath::{Coolant, CutterMaterial, CutterShape, FaceMillSize, FlatEndMillSize, ToolNumber, ToolRecord};

/// A contour asked with a cutter typed in its bar.
#[derive(Clone, Copy, Debug)]
struct Typed {
    /// The number typed.
    number: u32,
    /// The diameter typed, mm.
    diameter: u32,
}

/// A milling cutter of a fresh cut: its kind, its diameter and how long its flutes or inserts run up, mm.
#[derive(Clone, Copy, Debug)]
struct Mill {
    /// A face mill with inserts; an end mill without.
    kind: MillKind,
    /// The cutting diameter, mm.
    diameter: f64,
    /// How long its flutes or inserts run up, mm.
    flutes: f64,
}

/// The two kinds of milling cutter a fresh cut steps down with.
#[derive(Clone, Copy, Debug)]
enum MillKind {
    /// A flat end mill.
    EndMill,
    /// A face mill with square inserts.
    FaceMill,
}

fn mill() -> impl Strategy<Value = Mill> {
    let kind = prop_oneof![Just(MillKind::EndMill), Just(MillKind::FaceMill)];
    // the finest cutters of the table beside the usual ones: their shares are finer than a cut may take
    let diameter = prop_oneof![1.0_f64..80.0, 0.0001_f64..0.002];
    (kind, diameter, 0.5_f64..60.0).prop_map(|(kind, diameter, flutes)| Mill { kind, diameter, flutes })
}

/// The cutter of `mill`, typed.
fn tool_of(mill: Mill) -> CamTool {
    let diameter = Length::mm(mill.diameter);
    let shape = match mill.kind {
        MillKind::EndMill => {
            CutterShape::FlatEnd(FlatEndMillSize { diameter, flutes: 2, flute_length: Length::mm(mill.flutes) })
        }
        MillKind::FaceMill => CutterShape::FaceMill(FaceMillSize {
            diameter,
            inserts: 4,
            lead: Angle::degrees(90.0),
            depth: Length::mm(mill.flutes),
        }),
    };
    CamTool { number: 1, record: ToolRecord::of(shape, CutterMaterial::Carbide), origin: ToolOrigin::Typed }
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
            let record = ContourRecord::of(vec![chain(parts[0], 4)], &given);
            let draft = OperationDraft { zero: qymcad_cam::OpZero::AsSetup, copies: qymcad_cam::OpCopies::One,
                setup: setups[0],
                name: None, coolant: Coolant::Off, turn: qymcad_toolpath::SpindleTurn::Clockwise,
                tool: given,
                kind: OperationKind::Contour(record),
            };
            let op = CamOp::Record(RecordOp::AddRows(vec![draft.into()]));
            section = apply(&section, &op).expect("a contour added").section;
            for held in section.tools() {
                prop_assert_eq!(section.holder_of(held.tool.number), Some(held.id), "two cutters of one number");
                let alike = section.tools().filter(|entry| entry.tool.record == held.tool.record).count();
                prop_assert_eq!(alike, 1, "one cutter stands twice");
            }
        }
    }

    #[test]
    fn a_fresh_cut_steps_down_half_the_cutter_and_never_deeper_than_its_flutes(mill in mill()) {
        let SetUp { parts, .. } = set_up(1);
        let tool = tool_of(mill);
        let half = (mill.diameter / 2.0).max(tol::WELD.mm);
        let expected = half.min(mill.flutes);
        let curves = chain(parts[0], 4);
        let steps = [
            FaceRecord::of(qymcad_cam::FaceTo::Plane(curves.clone()), &tool).step_down,
            PocketRecord::of(vec![curves.clone()], &tool).step_down,
            FlatsRecord::of(vec![flat(curves.clone())], &tool).step_down,
            SlotRecord::of(curves, &tool).step_down,
        ];
        for step in steps {
            prop_assert!((step.mm - expected).abs() < 1e-9, "{mill:?}: steps {} mm, not {expected}", step.mm);
        }
        // the lead and the stepovers are no less than the least size a field takes, however fine the cutter
        let lead = ContourRecord::of(vec![chain(parts[0], 4)], &tool).lead_out;
        prop_assert_eq!(lead, qymcad_cam::OpLead::Arc { radius: Length::mm(half) });
        let overs = [FaceRecord::usual_stepover(&tool), PocketRecord::usual_stepover(&tool)];
        for over in overs {
            prop_assert!(over.mm >= tol::WELD.mm, "{mill:?}: a stepover of {} mm", over.mm);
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
        let record = ContourRecord::of(vec![chain(parts[0], 4)], &tool);
        let kind = OperationKind::Contour(record);
        let draft = OperationDraft {
            zero: qymcad_cam::OpZero::AsSetup,
            copies: qymcad_cam::OpCopies::One,
            setup: setups[0],
            name: None,
            coolant: Coolant::Off,
            turn: qymcad_toolpath::SpindleTurn::Clockwise,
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
        let record = ContourRecord::of(vec![chain(parts[0], 4)], &tool);
        let kind = OperationKind::Contour(record);
        let draft = OperationDraft {
            zero: qymcad_cam::OpZero::AsSetup,
            copies: qymcad_cam::OpCopies::One,
            setup: setups[0],
            name: None,
            coolant: Coolant::Off,
            turn: qymcad_toolpath::SpindleTurn::Clockwise,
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
