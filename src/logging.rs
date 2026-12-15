//! Buffered desktop logs and diagnostics from native libraries.
mod file;
mod redirect;
mod terminal;
mod worker;
pub use file::{LogFile, open_log};
use redirect::{Capture, capture};
pub use redirect::{Redirect, redirect};
pub use worker::{active, fatal, finish, level, profile, record, start, stop, writing_file};

#[allow(unsafe_code)]
#[cxx::bridge(namespace = "logging")]
pub mod ffi {
    #[repr(u8)]
    #[derive(Debug, Copy, Clone, PartialEq, Eq)]
    enum System {
        AUDIO,
        CONFIG,
        CONTROLLERS,
        DANCING,
        DATABASE,
        ENGINE,
        FFMPEG,
        FILESYSTEM,
        I18N,
        IMAGE,
        INSTRUMENTS,
        JSON,
        LOGGER,
        MIDI,
        OPENGL,
        PROFILER,
        SINGING,
        SONGCACHE,
        SONGPARSER,
        SONGS,
        STDERR,
        TEXT,
        WEBCAM,
        WEBSERVER,
    }
    #[repr(u8)]
    #[derive(Debug, Copy, Clone, PartialEq, Eq)]
    enum Level {
        Trace,
        Debug,
        Info,
        Notice,
        Warning,
        Error,
        Off,
    }
    #[repr(u8)]
    #[derive(Debug, Copy, Clone, PartialEq, Eq)]
    enum ProfileAction {
        Unavailable,
        Start,
        Stop,
    }

    // SAFETY: platform functions operate synchronously on the supplied
    // slices. No buffers or OS handles are retained after returning.
    unsafe extern "C++" {
        include!("logplatform.hh");
        fn local_clock(seconds: i64, text: &mut [u8]);
        #[cfg(windows)]
        fn native_path(name: &[u8]) -> Result<Vec<u8>>;
        #[cfg(windows)]
        fn parent_path(path: &[u8]) -> Result<Vec<u8>>;
        #[cfg(windows)]
        fn narrow_path(path: &[u8]) -> Result<Vec<u8>>;
        #[cfg(windows)]
        fn windows_console(error: bool, color: u16, line: &[u8], begin: usize, end: usize);
    }

    extern "Rust" {
        fn level(name: &str) -> Level;
        fn start_desktop(package: &str, version: &str, date: &str, level: Level) -> Result<()>;
        fn record(system: System, level: Level, message: &[u8]);
        fn toggle_profile(enabled: bool) -> Result<()>;
        fn finish();

        type Capture;
        fn capture() -> Result<Box<Capture>>;
        fn endpoint(self: &Capture) -> usize;
        fn connected(self: &mut Capture);
    }
}

fn start_desktop(
    package: &str,
    version: &str,
    date: &str,
    level: ffi::Level,
) -> std::io::Result<()> {
    let cache = crate::library::path(&crate::assets::locations().cache.bytes)?;
    start(
        cache.join("infolog.txt").as_os_str().as_encoded_bytes(),
        cache.join("profiler.txt").as_os_str().as_encoded_bytes(),
        package,
        version,
        date,
        level,
    )
}

fn toggle_profile(enabled: bool) -> std::io::Result<()> {
    use ffi::{Level, ProfileAction, System};
    match profile(enabled) {
        ProfileAction::Start => {
            let paths = crate::assets::locations();
            let name = crate::library::path(&paths.cache.bytes)?.join("profiler.txt");
            let mut message = b"Starting profiler... saving log at=".to_vec();
            message.extend(paths.label(&name.into())?);
            record(System::LOGGER, Level::Notice, &message);
        }
        ProfileAction::Stop => record(System::LOGGER, Level::Notice, b"Stopping profiler..."),
        _ => {}
    }
    Ok(())
}
