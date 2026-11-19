//! THE CORES OF THE SETTINGS REACH THE WORKERS: the number of cores the settings ask for is the number of worker
//! threads the program starts with, one to one, and none asked for (0, as the settings row writes it) is every core
//! but one.

use qymcad_settings::{KernelThreads, Settings};
use qymcad_threads::ThreadCount;

use super::threads_of;

/// The settings asking for `cores` cores, as the row of the settings window writes the number.
fn asking(cores: u32) -> Settings {
    let mut settings = Settings::default();
    settings.general.kernel_threads = KernelThreads::from(cores);
    settings
}

#[test]
fn the_cores_the_settings_ask_for_are_the_workers_the_program_starts_with() {
    for cores in [1_u32, 3, 7] {
        let threads = threads_of(&asking(cores));
        let want = ThreadCount::new(usize::try_from(cores).expect("a small count"));
        assert_eq!(threads, want, "{cores} cores asked for start {threads:?}");
    }
    assert_eq!(threads_of(&asking(0)), ThreadCount::all_but_one(), "none asked for is not every core but one");
}
