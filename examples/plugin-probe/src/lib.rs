//! The probe plugin `qymcad.probe`: one workbench, `probes`, with one tool, `probe`, reaching through Rust's standard
//! library for what WASI could hand a plugin, so the host's check reads what a plugin built for `wasm32-wasip2` meets.
//!
//! - `derive` reaches for the environment, the arguments, a folder, a file, a TCP and a UDP socket and a name lookup,
//!   and answers one code per reach as its hidden fields: `<reach>-met` when it got something, `<reach>-none` when it
//!   was refused or got nothing.
//! - `pressed` runs the probe its press names: `print` writes [`LINES`] lines to the standard output and as many to the
//!   standard error, interleaved; `sleep` sleeps [`LONG`]; `spin` reads the clock in a loop until [`LONG`] passed.

use std::io::Write as _;
use std::net::{TcpListener, TcpStream, ToSocketAddrs, UdpSocket};
use std::time::{Duration, Instant};

use qymcad_plugin_sdk::state;
use qymcad_plugin_sdk::wit::qymcad::plugin::types::Refusal;
use qymcad_plugin_sdk::wit::qymcad::plugin::ui_types::{
    ArticleRef, BenchDecl, Derived, Draft, IconRef, Lit, PressAnswer, Product, ProductKind, ToolHead, ToolRef,
    ToolSpec, ToolStart, ToolState,
};
use qymcad_plugin_sdk::words::own;
use qymcad_plugin_sdk::{Plugin, Tool, View, Workbench, command_spec, nothing_derived};

/// The code of the workbench.
const BENCH: &str = "probes";

/// The code of the tool.
const TOOL: &str = "probe";

/// The program's icon and article the bench and the tool are shown with.
const BUILTIN: &str = "part/box";

/// How many lines `print` writes to each standard stream: past the journal's pace of a second for each alone.
pub const LINES: usize = 150;

/// How long `sleep` sleeps and `spin` spins: far past the deadline of any call.
pub const LONG: Duration = Duration::from_secs(30);

/// The plugin.
#[derive(Default)]
struct Probes;

impl Plugin for Probes {
    fn workbenches(&self) -> Vec<Workbench> {
        let decl = BenchDecl {
            id: BENCH.to_owned(),
            name: own("bench-name"),
            icon: IconRef::Builtin(BUILTIN.to_owned()),
            help: ArticleRef::Builtin(BUILTIN.to_owned()),
            default: Lit::On,
        };
        vec![Workbench { decl, commands: Vec::new(), tools: vec![Box::new(Probe)] }]
    }
}

/// The tool reaching for what WASI could hand.
struct Probe;

/// One reach: its code and whether it got something.
struct Reach {
    code: &'static str,
    met: bool,
}

/// Every reach, as it stands now.
fn reaches() -> Vec<Reach> {
    vec![
        Reach { code: "env", met: std::env::vars_os().next().is_some() },
        Reach { code: "args", met: std::env::args_os().next().is_some() },
        // The working folder is not asked: the C library of the target names one of its own whatever the host
        // hands, and naming it opens nothing.
        Reach { code: "dir", met: std::fs::read_dir("/").is_ok() || std::fs::read_dir(".").is_ok() },
        Reach { code: "file", met: std::fs::File::open("/etc/hostname").is_ok() },
        Reach {
            code: "tcp",
            met: TcpStream::connect(("127.0.0.1", 9)).is_ok() || TcpListener::bind(("127.0.0.1", 0)).is_ok(),
        },
        Reach { code: "udp", met: UdpSocket::bind(("127.0.0.1", 0)).is_ok() },
        Reach { code: "lookup", met: ("localhost", 80).to_socket_addrs().is_ok() },
    ]
}

impl Tool for Probe {
    fn spec(&self) -> ToolSpec {
        let head = ToolHead {
            name: own("tool-name"),
            icon: IconRef::Builtin(BUILTIN.to_owned()),
            help: ArticleRef::Builtin(BUILTIN.to_owned()),
        };
        command_spec(ToolRef { bench: BENCH.to_owned(), tool: TOOL.to_owned() }, head, ProductKind::Nothing)
    }

    fn start(&self, start: ToolStart, _view: &View) -> Result<ToolState, Refusal> {
        state::taken(&start.origin).map_err(|miss| miss.refusal())
    }

    fn derive(&self, _state: ToolState, _view: &View) -> Derived {
        let mut derived = nothing_derived();
        derived.hidden = reaches()
            .into_iter()
            .map(|reach| format!("{}-{}", reach.code, if reach.met { "met" } else { "none" }))
            .collect();
        derived
    }

    fn pressed(&self, _state: ToolState, press: String, _view: &View) -> PressAnswer {
        match press.as_str() {
            "print" => {
                let mut out = std::io::stdout();
                let mut err = std::io::stderr();
                for line in 0..LINES {
                    // A refused write is what the probe reads by the journal, not here.
                    let _ = writeln!(out, "out {line}");
                    let _ = writeln!(err, "err {line}");
                }
            }
            "sleep" => std::thread::sleep(LONG),
            "spin" => {
                let start = Instant::now();
                while start.elapsed() < LONG {}
            }
            _ => {}
        }
        PressAnswer::Pass
    }

    fn request(&self, _state: ToolState, _view: &View) -> Draft {
        Draft::Ready(Product::Nothing)
    }
}

qymcad_plugin_sdk::plugin!(Probes);
