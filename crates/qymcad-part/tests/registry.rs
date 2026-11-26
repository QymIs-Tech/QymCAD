//! The Part registered alone, against the help on disk: every command takes a registered tool and opens an article
//! that exists, every tool carries a contract without a gap against its spec, every kind of node a part holds has its
//! one reopening tool, every key of a button presses it on the tools the old program bound it to, and every field
//! that starts from a setting reads a row of the Part's section in the field's own range. The words are not checked
//! here: the catalogue stage adds the keys this crate introduces.

mod common;

use common::registry;
use qymcad_doc::FeatureCode;
use qymcad_pick::WantKind;
use qymcad_settings::{FieldId, RowKind, SettingValue};
use qymcad_tool::{FieldDefault, FieldValue, OpField, Runs, ToolState, Wanted, usual};

/// The nodes no Part tool reopens: the mirror of a part, an instance and a pattern of components are the assembly's,
/// a file brought in is the import's, and the node of a piece made a part has no command to reopen it (released: the
/// piece is made a part by its command once, its part renamed in the tree).
const NOT_THE_PARTS: [FeatureCode; 5] =
    [FeatureCode::MirrorPart, FeatureCode::Instance, FeatureCode::CompPattern, FeatureCode::Import, FeatureCode::Piece];

#[test]
fn the_part_registers_every_tool_under_contract_and_reopens_every_node_of_a_part() {
    let registry = registry();
    assert!(registry.tools_without_contract().is_empty(), "tools without a contract");
    let unreopened: Vec<FeatureCode> =
        registry.nodes_without_reopener().into_iter().filter(|code| !NOT_THE_PARTS.contains(code)).collect();
    assert!(unreopened.is_empty(), "nodes of a part no tool reopens: {unreopened:?}");
}

/// EVERY TOOL OF THE PART HAS A SOUND SPEC: no fault the program checks its tools for when it starts - a field naming a
/// number its operation holds under none of its choices among them. Reported behaviour: the program refused to start,
/// "the field tangency-weight of part.fillet names a value the operation does not hold in any of its variants".
#[test]
fn every_tool_of_the_part_has_a_spec_the_program_starts_with() {
    let registry = registry();
    let faults: Vec<String> = registry
        .tools()
        .iter()
        .flat_map(|tool| {
            let spec = tool.spec();
            spec.faults().into_iter().map(move |fault| format!("{:?}: {fault:?}", spec.id))
        })
        .collect();
    assert!(faults.is_empty(), "faults of the specs: {faults:?}");
}

/// NO KEY PRESSES A BUTTON OF A TOOL OF THE PART: the contours of a shape are clicked in the view, so the button that
/// went back to them and its key U are gone. Reported behaviour: the button "Pick contours" stood on the bar though
/// contours were picked in the 3D view, and it did not work as in the released program.
#[test]
fn no_key_presses_a_button_of_a_tool_of_the_part() {
    let registry = registry();
    let keys: Vec<&str> = registry
        .commands()
        .rows()
        .filter(|row| matches!(row.runs, Runs::Press(_)))
        .map(|row| row.id.command.as_str())
        .collect();
    assert!(keys.is_empty(), "keys of buttons of the Part: {keys:?}");
}

#[test]
fn every_field_that_starts_from_a_setting_reads_a_row_of_the_part_in_the_fields_own_range() {
    let registry = registry();
    let tools = registry.tools();
    let mut read = 0;
    for tool in tools.iter() {
        for field in &tool.spec().fields {
            let FieldDefault::Setting(setting) = &field.default else { continue };
            read += 1;
            let what = format!("{} of {}", field.key.as_str(), tool.spec().id.tool.as_str());
            let wanted = FieldId::Workbench {
                bench: setting.bench.settings_code().clone(),
                name: setting.name.as_str().to_owned(),
            };
            let row = registry
                .settings()
                .iter()
                .filter(|section| section.bench == setting.bench)
                .flat_map(|section| section.item.rows.iter())
                .find(|row| row.field == wanted)
                .unwrap_or_else(|| panic!("{what}: its workbench registers no row of {}", setting.name.as_str()));
            let RowKind::Number(range) = &row.kind else { panic!("{what}: its row is no number") };
            let FieldValue::Op(OpField::Feature { kind, field: number }) = &field.value else {
                panic!("{what}: a setting stands for a number of a node only")
            };
            assert_eq!(Some(range.spec), qymcad_ops::kind_field_spec(*kind, *number), "{what}: the row's range");
            let Some(SettingValue::Number(factory)) = &row.factory else { panic!("{what}: its row has no factory") };
            assert!(range.spec.judge(*factory).is_ok(), "{what}: the factory {factory} is out of the field's range");
        }
    }
    assert!(read > 0, "no field of the Part starts from a setting");
}

#[test]
fn every_tool_that_takes_regions_waits_with_nothing_selected_for_a_slot_a_click_on_a_region_fills() {
    let registry = registry();
    let tools = registry.tools();
    let mut takers = 0;
    let mut wrong: Vec<String> = Vec::new();
    for tool in tools.iter() {
        let spec = tool.spec();
        if !spec.slots.iter().any(|slot| slot.wants.takes(WantKind::Contour)) {
            continue;
        }
        takers += 1;
        let mut state = ToolState::empty();
        for mode in &spec.modes {
            state.modes.insert(mode.key.clone(), mode.default.clone());
        }
        for switch in &spec.switches {
            state.switches.insert(switch.key.clone(), switch.default);
        }
        let name = spec.id.tool.as_str();
        match usual::inputs(spec, &state) {
            Err(Wanted::Slot(slot)) => {
                if !spec.slot(&slot).is_some_and(|wanted| wanted.wants.takes(WantKind::Contour)) {
                    wrong.push(format!("{name}: waits for {} that a region does not fill", slot.as_str()));
                }
            }
            Err(Wanted::Field(field)) => wrong.push(format!("{name}: waits for the field {}", field.as_str())),
            Ok(_) => wrong.push(format!("{name}: complete with nothing picked")),
        }
    }
    assert!(takers > 0, "no tool of the Part takes regions");
    assert!(
        wrong.is_empty(),
        "with nothing selected a click on a region of a finished sketch is not taken: {wrong:#?}"
    );
}

/// A tool of the Part and the switches it folds in its box.
struct Folded {
    tool: &'static str,
    switches: &'static [&'static str],
}

/// THE SELDOM SWITCHES OF THE FILLET AND THE CHAMFER STAND FOLDED IN THEIR BOXES, NOT ON THE BAR: the fillet's corners
/// set back, surface kept, span of the edge and span per edge, the chamfer's surface kept - each placed in a section of
/// the box folded as it opens, so the bar over the view keeps to what every use asks. Reported behaviour: the bar of
/// the fillet ran past one line at a window 1280 wide once an edge was picked.
#[test]
fn the_seldom_switches_of_the_fillet_and_the_chamfer_stand_folded_in_their_boxes() {
    let registry = registry();
    let rows = [
        Folded { tool: "fillet", switches: &["setback-corners", "keep-surface", "span", "span-per-edge"] },
        Folded { tool: "chamfer", switches: &["keep-surface"] },
    ];
    let mut faults = Vec::new();
    let tools = registry.tools();
    for Folded { tool: tool_code, switches } in rows {
        let Some(tool) = tools.iter().find(|tool| tool.spec().id.tool.as_str() == tool_code) else {
            faults.push(format!("{tool_code}: not registered"));
            continue;
        };
        let spec = tool.spec();
        for &key in switches {
            let folded = spec.layout.sections.iter().any(|section| {
                section.opens == qymcad_tool::Opens::Folded
                    && section.rows.iter().flat_map(|row| &row.cells).any(|cell| {
                        matches!(cell, qymcad_tool::BoxCell::Option(qymcad_tool::BoxOption::Switch(s)) if s.as_str() == key)
                    })
            });
            if !folded {
                faults.push(format!("{tool_code}: the switch {key} is not folded in the box"));
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// EVERY CONTEXT OF EVERY CONTRACT OF THE PART IS LISTED ONCE, AND THOSE IT MISSES ARE ADDED: the work one level down
/// and after another tool for every tool, and for the three datums the work at an assembly over the part as well - the
/// datum the assembly's. A context named by a contract is kept, not replaced by the ones added.
#[test]
fn a_context_a_contract_names_is_kept_and_the_contexts_it_misses_are_added() {
    let registry = registry();
    let mut faults = Vec::new();
    for contract in registry.contracts() {
        let kinds: Vec<qymcad_tool::ContextKind> = contract.contexts.iter().map(|case| case.context).collect();
        let once = |kind: qymcad_tool::ContextKind| kinds.iter().filter(|k| **k == kind).count() == 1;
        let datum = ["datum-plane", "datum-axis", "datum-point"].contains(&contract.tool.tool.as_str());
        let over = !datum || once(qymcad_tool::ContextKind::AssemblyOverPart);
        if !once(qymcad_tool::ContextKind::PartInAssembly) || !once(qymcad_tool::ContextKind::AfterTool) || !over {
            faults.push(format!("{}: {kinds:?}", contract.tool.tool.as_str()));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
