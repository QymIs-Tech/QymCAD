# qymcad-update

Layer: 4 resources

## Owns
Whether a newer version of the program exists, and what the answer means. The crate asks one question of the
program's own site and never downloads, installs or replaces anything. It decides from the person's choice of how
often and the time of the last ask whether to ask at this start (a clock gone back asks); tells how this copy was
installed (AppImage, a system package, the Windows installer, a macOS bundle, a portable copy, or Flatpak, which never
asks) and signs the request with the version, the system and the kind of install; reads the site's answer tolerantly
into the record of the newest release and compares release tags by the date inside them; says whether the running
version is one the site declared unfit; and runs the ask on one service thread at most, ticked once a frame from the
UI root without ever waiting. `ureq` is the only network client of the program. Every failure and every outcome is a
typed value with its catalogue key, never words.

## Doors
- `UpdateService`, `UpdateService::new`, `UpdateService::ask`, `UpdateService::tick` - the check of the run: ask on a service thread (`Asked` says whether a thread started), and once a frame take the answer without waiting
- `UpdateOutcome`, `UpdateOutcome::key`, `Found` - what the check came to (idle, asking, up to date, a newer release, unreachable) and the catalogue key of its status words
- `due`, `CheckClock`, `Due` - whether to ask at this start, from `UpdateEvery` and the last time asked
- `Install`, `Install::from_facts`, `Install::may_ask`, `InstallFacts`, `InstallFacts::of_this_process`, `Sandbox` - how this copy was installed and whether it may ask at all
- `UserAgent`, `UserAgent::new` - the signature of the request: version, system and kind of install
- `ReleaseTag`, `ReleaseTag::new`, `ReleaseTag::date`, `ReleaseTag::is_newer_than` - a release tag and the comparison of two tags by the date inside them
- `parse`, `Latest`, `Latest::fitness_of`, `Fitness`, `AnswerFault` - the site's answer read into the record of the newest release, and whether the running version is declared unfit
- `Fetch`, `HttpFetch`, `GivenAnswer`, `FetchFailure`, `FetchFailure::key`, `ENDPOINT` - the one way of asking, its network implementation, an answer given instead of the network (what a check of the window starts the program with), and why an ask got nowhere; a check hands the service its own `Fetch` (`Send + Sync`: the service keeps it and lends each ask a share)

## Must not
- depend on egui, eframe, wgpu or `qymcad-words`
- download, install or replace a program: it only reports that a newer version exists
- ask on the drawing thread or from a draw function: the tick never blocks
- start a thread outside `qymcad-threads`, or more than one at a time
- write words for the person: it returns typed values the edge turns into text
