//! EVERY ENTRY OF THE BRIDGE IS GUARDED, AND EVERY `try` THAT SWALLOWS A FAULT SETS ITS OWN JUMP POINT;
//! NO NAME IS `near` OR `far`.
//!
//! An exception of OCCT that leaves through `extern "C"` aborts the whole program ("Rust cannot catch foreign
//! exceptions"); one that leaves a `noexcept` function ends it by `std::terminate`. A fault inside an algorithm of
//! OCCT - memory read that is not its own, a division by zero - is a signal, and becomes an exception only at a jump
//! point set by `OCC_CATCH_SIGNALS` on a thread whose handlers are set (`qym_signals_here`). So:
//!
//! * every entry the `extern "C"` blocks of `src/ffi.rs` and `src/ffi/ask_calls.rs` declare has one C++
//!   definition, `noexcept`, whose work runs inside `qym_guarded(...)`, with no word of OCCT before it;
//! * `qym_guarded` itself sets the handlers and the jump point first and catches everything;
//! * a `try` inside the bridge that swallows a failure (`catch (...)` or `catch (Standard_Failure ...)` with no
//!   `throw;`) opens with `OCC_CATCH_SIGNALS`: without its own jump point a fault flies past it to the outer guard,
//!   and outside any guard it ends the program, as a rounding of R9.9999998 on the arc of an R10 rounding did.
//!
//! And no name of the bridge is `near` or `far`: both are macros of the Windows headers, empty ones, and a header of
//! OCCT brings those in (`OSD_Parallel.hxx`), so a variable of such a name compiles here and declares nothing there.
//!
//! The check reads the sources, and the check of the check runs it on samples of each kind.

use std::path::Path;

/// THE WORDS OF OCCT: its types by their packages, and the shape a `QymShape` holds.
const OCCT: [&str; 24] = [
    "TopExp",
    "TopoDS",
    "TopTools",
    "TopAbs",
    "BRep",
    "Geom",
    "gp_",
    "BOPAlgo",
    "ShapeFix",
    "ShapeUpgrade",
    "ShapeAnalysis",
    "Handle(",
    "STEP",
    "IGES",
    "XCAF",
    "TDocStd",
    "TDF_",
    "Interface_",
    "Standard_",
    "BinTools",
    "OSD_",
    "Message",
    "IFSelect",
    "->shape",
];

/// The macros of the Windows headers a variable was named by.
const MACROS_OF_WINDOWS: [&str; 2] = ["near", "far"];

/// A C++ file of the bridge: its name and its code with comments and the insides of literals blanked.
struct Source {
    /// The name, from `cpp/`.
    name: String,
    /// The code.
    code: String,
}

/// `text` with every `//` comment and the inside of every string and character literal turned to spaces, newlines
/// kept: a brace in a string or a word of OCCT in a comment is no code, and the lines still count as they stand.
fn code_of(text: &str) -> String {
    /// Where the reading stands.
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum In {
        Code,
        Comment,
        Literal(char),
    }
    let mut out = String::with_capacity(text.len());
    let mut at = In::Code;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match at {
            In::Code if c == '/' && chars.peek() == Some(&'/') => {
                at = In::Comment;
                out.push(' ');
            }
            In::Code if c == '"' || c == '\'' => {
                at = In::Literal(c);
                out.push(c);
            }
            In::Code => out.push(c),
            In::Comment if c == '\n' => {
                at = In::Code;
                out.push('\n');
            }
            In::Comment => out.push(' '),
            In::Literal(_) if c == '\\' => {
                out.push(' ');
                if chars.next().is_some() {
                    out.push(' ');
                }
            }
            In::Literal(end) if c == end => {
                at = In::Code;
                out.push(c);
            }
            In::Literal(_) => out.push(if c == '\n' { '\n' } else { ' ' }),
        }
    }
    out
}

/// Every C++ file under `cpp/` of this crate.
fn sources() -> Vec<Source> {
    let cpp = Path::new(env!("CARGO_MANIFEST_DIR")).join("cpp");
    let mut out: Vec<Source> = std::fs::read_dir(&cpp)
        .expect("the C++ sources read")
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "cpp" || x == "hpp"))
        .map(|p| Source {
            name: p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            code: code_of(&std::fs::read_to_string(&p).unwrap_or_default()),
        })
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// Every entry the `extern "C"` blocks of `src/ffi.rs` and `src/ffi/ask_calls.rs` declare, by name.
fn declared_entries() -> Vec<String> {
    // the files of the declarations, read whole when the check is built
    let texts = [include_str!("../../../src/ffi.rs"), include_str!("../../../src/ffi/ask_calls.rs")];
    let mut names: Vec<String> = texts
        .iter()
        .flat_map(|text| {
            let block = text.split_once("extern \"C\" {").map(|(_, rest)| rest).unwrap_or_default();
            block.match_indices("fn qym_").filter_map(move |(at, _)| {
                let rest = &block[at + "fn ".len()..];
                rest.split(|c: char| !c.is_alphanumeric() && c != '_').next().map(str::to_owned)
            })
        })
        .collect();
    names.sort();
    names.dedup();
    names
}

/// The index just past the bracket that closes the one opened right before `from`.
fn closing(code: &[u8], from: usize, brackets: [u8; 2]) -> Option<usize> {
    let [open, close] = brackets;
    let mut depth = 1_usize;
    for (i, c) in code.iter().enumerate().skip(from) {
        if *c == open {
            depth += 1;
        } else if *c == close {
            depth -= 1;
            if depth == 0 {
                return Some(i + 1);
            }
        }
    }
    None
}

/// A function defined in a file: where, whether it says `noexcept`, and its body.
struct Definition {
    /// The file and line.
    at: String,
    /// Whether it is declared `noexcept`.
    noexcept: Throws,
    /// The body, braces included.
    body: String,
}

/// What a definition promises of exceptions.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Throws {
    /// `noexcept`.
    Never,
    /// Nothing said.
    MayThrow,
}

/// Every definition of `name` in `source`: `name(` whose parameters close on `noexcept {` or `{`. A call is followed
/// by `;`, `)` or `,`, a declaration by `;`, so neither is taken.
fn definitions(source: &Source, name: &str) -> Vec<Definition> {
    let code = source.code.as_bytes();
    let mut out = Vec::new();
    let opened = format!("{name}(");
    for (at, _) in source.code.match_indices(&opened) {
        let before = source.code[..at].chars().next_back();
        if before.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '.' || c == '>') {
            continue;
        }
        let Some(params_end) = closing(code, at + opened.len(), *b"()") else { continue };
        let rest = source.code[params_end..].trim_start();
        let (noexcept, rest) = match rest.strip_prefix("noexcept") {
            Some(after) => (Throws::Never, after.trim_start()),
            None => (Throws::MayThrow, rest),
        };
        if !rest.starts_with('{') {
            continue;
        }
        let body_start = source.code.len() - rest.len();
        let Some(body_end) = closing(code, body_start + 1, *b"{}") else { continue };
        let line = source.code[..at].matches('\n').count() + 1;
        out.push(Definition {
            at: format!("{}:{line}", source.name),
            noexcept,
            body: source.code[body_start..body_end].to_owned(),
        });
    }
    out
}

/// Does the code say a word of OCCT? `->shape` only as a whole word: `->shapes`, a vector of a list, is not it.
fn touches_occt(code: &str) -> bool {
    OCCT.iter().any(|w| {
        if !w.starts_with("->") {
            return code.contains(w);
        }
        code.match_indices(w)
            .any(|(at, _)| code[at + w.len()..].chars().next().is_none_or(|c| !c.is_alphanumeric() && c != '_'))
    })
}

/// What is wrong with the definitions of the entry `name` found in `sources`, if anything.
fn entry_fault(sources: &[Source], name: &str) -> Option<String> {
    let found: Vec<Definition> = sources.iter().flat_map(|s| definitions(s, name)).collect();
    let [one] = found.as_slice() else {
        return Some(format!("{name} - defined {} times, not once", found.len()));
    };
    if one.noexcept != Throws::Never {
        return Some(format!("{} {name} - not noexcept", one.at));
    }
    // an entry that ends the process hands nothing back: what it does before that is no work of OCCT
    if one.body.contains("std::_Exit(") {
        return touches_occt(&one.body).then(|| format!("{} {name} - touches OCCT on its way out", one.at));
    }
    let Some(guard) = one.body.find("qym_guarded(") else {
        return Some(format!("{} {name} - its work runs outside qym_guarded", one.at));
    };
    touches_occt(&one.body[..guard]).then(|| format!("{} {name} - touches OCCT before qym_guarded", one.at))
}

/// A `try` with its handlers: the code of the block it guards, and each handler as its catch and its block.
struct TryBlock {
    /// The file and line.
    at: String,
    /// The guarded block, braces included.
    guarded: String,
    /// Each handler: `catch (...)` with its block.
    handlers: Vec<String>,
}

/// Every `try` of `source` with its handlers.
fn try_blocks(source: &Source) -> Vec<TryBlock> {
    let code = source.code.as_bytes();
    let mut out = Vec::new();
    for (at, _) in source.code.match_indices("try") {
        let before = source.code[..at].chars().next_back();
        let rest = source.code[at + "try".len()..].trim_start();
        if before.is_some_and(|c| c.is_alphanumeric() || c == '_') || !rest.starts_with('{') {
            continue;
        }
        let start = source.code.len() - rest.len();
        let Some(end) = closing(code, start + 1, *b"{}") else { continue };
        let mut handlers = Vec::new();
        let mut next = end;
        loop {
            let ahead = source.code[next..].trim_start();
            if !ahead.starts_with("catch") {
                break;
            }
            let from = source.code.len() - ahead.len();
            let Some(open) = source.code[from..].find('{').map(|o| from + o) else { break };
            let Some(close) = closing(code, open + 1, *b"{}") else { break };
            handlers.push(source.code[from..close].to_owned());
            next = close;
        }
        let line = source.code[..at].matches('\n').count() + 1;
        let guarded = source.code[start..end].to_owned();
        out.push(TryBlock { at: format!("{}:{line}", source.name), guarded, handlers });
    }
    out
}

/// Whether a handler swallows a failure: it catches everything or `Standard_Failure` and does not throw on.
fn swallows(handler: &str) -> bool {
    let head = handler.split('{').next().unwrap_or_default();
    let catches_failure = head.contains("...") || head.contains("Standard_Failure");
    catches_failure && !handler.contains("throw;")
}

/// Whether a guarded block sets its own jump point first (after the handlers of its thread, if it sets them).
fn opens_with_signals(guarded: &str) -> bool {
    let inside = guarded.trim_start_matches('{').trim_start();
    let inside = inside.strip_prefix("qym_signals_here();").map_or(inside, str::trim_start);
    inside.starts_with("OCC_CATCH_SIGNALS")
}

/// What is wrong with a `try`, if anything.
fn try_fault(block: &TryBlock) -> Option<String> {
    (block.handlers.iter().any(|h| swallows(h)) && !opens_with_signals(&block.guarded))
        .then(|| format!("{} - swallows a failure with no OCC_CATCH_SIGNALS of its own", block.at))
}

#[test]
fn every_entry_of_the_bridge_runs_inside_the_guard() {
    let sources = sources();
    let entries = declared_entries();
    // the extern blocks of src/ffi.rs and src/ffi/ask_calls.rs declare 85 entries; a parse that found a handful would
    // pass all
    assert!(entries.len() >= 80, "the parse found {} entries of the bridge - it is reading them wrong", entries.len());
    let faults: Vec<String> = entries.iter().filter_map(|name| entry_fault(&sources, name)).collect();
    assert!(faults.is_empty(), "an exception of OCCT can leave the bridge ({}):\n{}", faults.len(), faults.join("\n"));
}

#[test]
fn the_guard_sets_its_jump_point_first_and_catches_everything() {
    let sources = sources();
    let found: Vec<Definition> = sources.iter().flat_map(|s| definitions(s, "qym_guarded")).collect();
    let [guard] = found.as_slice() else { panic!("qym_guarded is defined {} times, not once", found.len()) };
    assert_eq!(guard.noexcept, Throws::Never, "{}: qym_guarded is not noexcept", guard.at);
    let blocks = try_blocks(&Source { name: guard.at.clone(), code: guard.body.clone() });
    let [only] = blocks.as_slice() else {
        panic!("{}: qym_guarded holds {} try blocks, not one", guard.at, blocks.len());
    };
    assert!(only.guarded.contains("qym_signals_here();"), "{}: the guard does not set the handlers", guard.at);
    assert!(opens_with_signals(&only.guarded), "{}: the guard sets no jump point first", guard.at);
    assert!(only.handlers.iter().any(|h| h.starts_with("catch (...)")), "{}: the guard does not catch all", guard.at);
}

#[test]
fn every_try_that_swallows_a_failure_sets_its_own_jump_point() {
    let sources = sources();
    let blocks: Vec<TryBlock> = sources.iter().flat_map(try_blocks).collect();
    // the bridge holds 13 try blocks; a walk that found none would pass all
    assert!(blocks.len() >= 8, "only {} try blocks found: the walk does not see the bridge", blocks.len());
    let faults: Vec<String> = blocks.iter().filter_map(try_fault).collect();
    assert!(faults.is_empty(), "a fault of OCCT flies past these ({}):\n{}", faults.len(), faults.join("\n"));
}

/// THE CHECK SEES WHAT IT IS FOR: an entry walking a shape with no guard, one touching OCCT before its guard, one that
/// is not `noexcept` and one defined twice are caught; a guarded one is not, a call and a declaration are no
/// definition, a brace in a string and a word of OCCT in a comment are no code; a `try` swallowing a failure with no
/// jump point is caught, one with its own, one that throws on and one catching a narrower type are not.
#[test]
fn the_check_tells_a_guarded_entry_and_try_from_a_bare_one() {
    let sample = |code: &str| Source { name: String::from("sample.cpp"), code: code_of(code) };
    let entries = sample(
        &[
            "QymStatus qym_bare(const QymShape* s) noexcept { TopExp_Explorer ex(s->shape, TopAbs_FACE); return ok; }",
            "QymStatus qym_guarded_one(const QymShape* s) noexcept { if (out) *out = nullptr; // TopoDS here",
            "    return qym_guarded(\"one {\", [&]() -> QymStatus { return s->shape.IsNull() ? a : b; }); }",
            "QymStatus qym_early(const QymShape* s) noexcept { TopoDS_Shape x = s->shape;",
            "    return qym_guarded(\"e\", w); }",
            "QymStatus qym_throwing(const QymShape* s) { return qym_guarded(\"t\", w); }",
            "QymStatus qym_twice(int a) noexcept { return qym_guarded(\"a\", w); }",
            "QymStatus qym_twice(int a) noexcept { return qym_guarded(\"b\", w); }",
            "QymStatus qym_declared(const QymShape* s) noexcept;",
            "void other() { if (qym_bare(s)) { x(); } }",
        ]
        .join("\n"),
    );
    let sources = [entries];
    let told: Vec<String> = ["qym_bare", "qym_guarded_one", "qym_early", "qym_throwing", "qym_twice", "qym_declared"]
        .into_iter()
        .map(|name| format!("{name}: {}", entry_fault(&sources, name).is_some()))
        .collect();
    assert_eq!(
        told,
        [
            "qym_bare: true",
            "qym_guarded_one: false",
            "qym_early: true",
            "qym_throwing: true",
            "qym_twice: true",
            "qym_declared: true"
        ],
        "the entries open to an exception are not the ones caught"
    );
    let tries = sample(
        &[
            "void a() { try { work(); } catch (...) { fallback(); } }",
            "void b() { try { OCC_CATCH_SIGNALS work(); } catch (...) { fallback(); } }",
            "void c() { try { qym_signals_here(); OCC_CATCH_SIGNALS work(); }",
            "    catch (Standard_Failure const&) { f(); } }",
            "void d() { try { work(); } catch (...) { close(); throw; } }",
            "void e() { try { work(); } catch (const Standard_ProgramError&) { } }",
            "void f() { try { work(); } catch (Standard_Failure const& x) { f(); } catch (...) { throw; } }",
        ]
        .join("\n"),
    );
    let caught: Vec<String> =
        try_blocks(&tries).iter().map(|b| format!("{}: {}", b.handlers.len(), try_fault(b).is_some())).collect();
    assert_eq!(
        caught,
        ["1: true", "1: false", "1: false", "1: false", "1: false", "2: true"],
        "the try blocks a fault flies past are not the ones caught"
    );
}

/// Every word of `source` that is one of [`MACROS_OF_WINDOWS`], as `file:line: name`.
fn macros_named(source: &Source) -> Vec<String> {
    let lines = source.code.lines().enumerate();
    lines
        .flat_map(|(at, line)| {
            let words = line.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'));
            words
                .filter(|word| MACROS_OF_WINDOWS.contains(word))
                .map(move |word| format!("{}:{}: {word}", source.name, at + 1))
        })
        .collect()
}

/// Reported behaviour: the package for Windows did not build, `gp_Pnt2d near` declaring nothing.
#[test]
fn no_name_of_the_bridge_is_near_or_far_the_macros_of_windows() {
    let sources = sources();
    assert!(!sources.is_empty(), "GUARD: no source of the bridge was read");
    let found: Vec<String> = sources.iter().flat_map(macros_named).collect();
    assert!(found.is_empty(), "rename, each is a macro of the Windows headers:\n{}", found.join("\n"));
}

/// THE CHECK OF THE NAMES SEES A VARIABLE, and neither a longer name, a comment nor a string.
#[test]
fn the_check_tells_a_macro_of_windows_from_a_name_that_holds_it() {
    let code = ["gp_Pnt2d near = x;", "int near_side = 1; // near", "say(\"far\");", "f(a, far);"].join("\n");
    let sample = Source { name: String::from("sample.cpp"), code: code_of(&code) };
    assert_eq!(macros_named(&sample), ["sample.cpp:1: near", "sample.cpp:4: far"]);
}
