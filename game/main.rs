//! Program entry for the desktop executable. The native test executable
//! supplies its own main and shares the same Rust library.
#![forbid(unsafe_code)]

fn main() -> std::process::ExitCode {
    performous_core::cli::desktop()
}
