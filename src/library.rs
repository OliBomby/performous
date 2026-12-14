//! Discovery and header caching for the song library.
mod cache;
mod export;
pub use export::export_songs;
mod media;
mod scan;
pub use cache::{read_cache, save_cache};
pub use media::discover;
pub(crate) use scan::path;
pub use scan::{Scan, folders, scan};

#[allow(unsafe_code)]
#[cxx::bridge(namespace = "library")]
pub mod ffi {
    #[derive(Debug, Default)]
    struct ExportSong {
        artist_key: String,
        title_key: String,
        artist: String,
        title: String,
        cover: Vec<u8>,
    }
    #[derive(Debug)]
    struct CoverError {
        index: usize,
        message: String,
    }
    #[derive(Default, Debug)]
    struct Header {
        folder: String,
        filename: String,
        title: String,
        artist: String,
        edition: String,
        tags: String,
        version: String,
        year: i32,
        language: String,
        creator: String,
        provider: String,
        comment: String,
        genre: String,
        cover: String,
        background: String,
        midi: String,
        video: String,
        start: f64,
        end: f64,
        video_gap: f64,
        preview_start: f64,
        duration: f64,
        music: [String; 14],
        has_bpm: bool,
        bpm: f64,
        vocals: usize,
        keyboard: bool,
        drums: bool,
        dance: bool,
        guitars: bool,
        status: i32,
        by_title: String,
        title_only: String,
        by_artist: String,
        artist_only: String,
        mtime: i64,
    }

    #[derive(Default)]
    struct Cache {
        songs: Vec<Header>,
        skipped: usize,
    }

    #[derive(Debug, PartialEq, Eq)]
    enum Event {
        File,
        Ignored,
        DepthLimit,
        Error,
        Done,
        Continue,
    }

    struct Entry {
        event: Event,
        path: Vec<u8>,
        message: String,
    }

    struct Folder {
        name: Vec<u8>,
    }

    struct MediaPath<'a> {
        bytes: &'a [u8],
    }
    struct Asset {
        slot: usize,
        file: Vec<u8>,
    }
    #[derive(Default)]
    struct Discovery {
        scanned: bool,
        found: Vec<Asset>,
        missing: Vec<usize>,
    }

    extern "Rust" {
        fn discover(root: &[u8], fields: &[MediaPath]) -> Result<Discovery>;
        fn folders(root: &[u8], hidden: bool) -> Result<Vec<Folder>>;
        fn export_songs(folder: &[u8], songs: &[ExportSong]) -> Result<Vec<CoverError>>;
        fn read_cache(path: &str) -> Result<Cache>;
        fn save_cache(path: &str, headers: Vec<Header>) -> Result<()>;
        type Scan;
        fn scan(root: &[u8]) -> Result<Box<Scan>>;
        fn step(self: &mut Scan) -> Entry;
    }
}
