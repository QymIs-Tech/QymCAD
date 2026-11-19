//! The stack every thread of the program gets.

/// The stack of every thread this crate starts, 8 MiB, the stack of the main thread of Linux and macOS by default, and of the
/// window's thread on Windows by the link of the program (its `build.rs`). A thread started by the standard library
/// gets 2 MiB, and the main thread of Windows 1 MiB unless the link asks for more: the parser of a formula and the
/// readers of a file go down a call per level of nesting (a formula of 4,375 parentheses ran a 2 MiB stack out in a
/// release build), so every thread that reads one is given the same room and the limits of nesting hold on each.
pub const THREAD_STACK: usize = 8 << 20;
