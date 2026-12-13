//! The built-in controllers and machines are baked in by `include_dir!`, which does not tell cargo what it read:
//! without these lines an edit of a file in `controllers` or `machines` would not rebuild the crate, and the program
//! would write G-code by the files of the previous build.

fn main() {
    println!("cargo:rerun-if-changed=controllers");
    println!("cargo:rerun-if-changed=machines");
}
