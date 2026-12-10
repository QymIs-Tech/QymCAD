//! The first start of a build: the build the last start ran as, kept on the machine, against the build starting.

use qymcad_settings::{BuildRun, MachineState, RanAs};

/// The build a start runs as in the table.
const THIS: &str = "v0.2.0-dev.20261210 (a8f629971, 2026-12-10)";

/// A row: what the machine says the last start ran as, and what a start of [`THIS`] is.
struct Row {
    ran_as: RanAs,
    wanted: BuildRun,
}

/// A START IS OF THE SAME BUILD ONLY WHEN THE MACHINE NAMES EXACTLY IT: no build kept (the version before, or a first
/// start), another release, the same version of another commit - each a new build; the same line - the same.
#[test]
fn a_start_is_of_the_same_build_only_when_the_machine_names_exactly_it() {
    let rows = [
        Row { ran_as: RanAs::Never, wanted: BuildRun::New },
        Row { ran_as: RanAs::Build { line: "v0.1.1-dev.20261026".to_owned() }, wanted: BuildRun::New },
        Row {
            ran_as: RanAs::Build { line: "v0.2.0-dev.20261210 (000000000, 2026-12-10)".to_owned() },
            wanted: BuildRun::New,
        },
        Row { ran_as: RanAs::Build { line: THIS.to_owned() }, wanted: BuildRun::Same },
    ];
    for row in rows {
        let machine = MachineState { ran_as: row.ran_as.clone(), ..MachineState::default() };
        assert_eq!(machine.build_run(THIS), row.wanted, "{:?}", row.ran_as);
    }
}

/// A MACHINE FILE OF THE VERSION BEFORE, which kept no build, reads as no build kept: its first start of this version
/// is a new build.
#[test]
fn a_machine_file_that_kept_no_build_reads_as_none_kept() {
    let machine: MachineState = ron::from_str("(recent: [])").expect("the file of the version before reads");
    assert_eq!(machine.ran_as, RanAs::Never);
    assert_eq!(machine.build_run(THIS), BuildRun::New);
}
