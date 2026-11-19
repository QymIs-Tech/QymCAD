//! The binary: the program, run until its window closes. A release build on Windows opens no console beside it.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() -> std::process::ExitCode {
    qymcad::run()
}
