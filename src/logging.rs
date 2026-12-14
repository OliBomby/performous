//! Buffered desktop logs and diagnostics from native libraries.
mod file;
mod redirect;
mod terminal;
mod worker;
pub use file::{LogFile, open_log};
pub use redirect::{Redirect, redirect};
pub use worker::{active, level, profile, record, start, stop, writing_file};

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
        fn windows_console(error: bool, color: u16, line: &[u8], begin: usize, end: usize);
    }

    extern "Rust" {
        fn level(name: &str) -> Level;
        fn start(
            info: &[u8],
            profiler: &[u8],
            package: &str,
            version: &str,
            date: &str,
            level: Level,
        ) -> Result<()>;
        fn active() -> bool;
        fn writing_file() -> bool;
        fn record(system: System, level: Level, message: &[u8]);
        fn profile(enabled: bool) -> ProfileAction;
        fn stop();

        type Redirect;
        fn redirect() -> Box<Redirect>;
        fn feed(self: &mut Redirect, data: &[u8]);
        fn advance(self: &mut Redirect) -> bool;
        fn text(self: &Redirect) -> &[u8];
        fn warning(self: &Redirect) -> bool;
        fn count(self: &Redirect) -> u32;
    }
}
