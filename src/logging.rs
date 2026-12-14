//! Buffered desktop logs and diagnostics from native libraries.
mod file;
mod redirect;
pub use file::{LogFile, open_log};
pub use redirect::{Redirect, redirect};

#[allow(unsafe_code)]
#[cxx::bridge(namespace = "logging")]
pub mod ffi {
    extern "Rust" {
        type LogFile;
        fn open_log(name: &[u8], header: &[u8], rolling: bool) -> Result<Box<LogFile>>;
        fn record(self: &mut LogFile, message: &[u8]) -> Result<()>;
        fn flush(self: &mut LogFile) -> Result<()>;

        type Redirect;
        fn redirect() -> Box<Redirect>;
        fn feed(self: &mut Redirect, data: &[u8]);
        fn advance(self: &mut Redirect) -> bool;
        fn text(self: &Redirect) -> &[u8];
        fn warning(self: &Redirect) -> bool;
        fn count(self: &Redirect) -> u32;
    }
}
