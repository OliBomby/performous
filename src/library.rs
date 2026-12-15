//! Discovery and header caching for the song library.
mod cache;
mod chart;
mod import;
mod loader;
use loader::run_scan;
mod parser;
pub use chart::empty_chart;
mod diagnostics;
pub use diagnostics::Adjustment;
mod directory;
mod export;
pub use directory::directory;
pub use export::{export_ordered, export_songs};
mod media;
mod scan;
mod store;
pub use cache::{read_cache, save_cache};
pub use media::discover;
pub use scan::{Entry, Event, Scan, folders, scan};
pub(crate) use scan::{native_path, path};
pub use store::{Progress, Refresh, Reload, Store, progress, refresh, store};

#[allow(unsafe_code)]
#[cxx::bridge(namespace = "library")]
pub mod ffi {
    extern "C++" {
        include!("performous-core/src/settings.rs.h");
        #[namespace = "settings"]
        type Control = crate::settings::ffi::Control;
        include!("performous-core/src/assets.rs.h");
        #[namespace = "assets"]
        type Name = crate::assets::ffi::Name;
        include!("performous-core/src/settings.rs.h");
        #[namespace = "settings"]
        type Field = crate::settings::ffi::Field;
        include!("performous-core/src/charts.rs.h");
        #[namespace = "charts"]
        type Format = crate::charts::ffi::Format;
        #[namespace = "charts"]
        type SongInfo = crate::charts::ffi::SongInfo;
        #[namespace = "charts"]
        type Timeline = crate::charts::ffi::Timeline;
        #[namespace = "charts"]
        type VocalParts = crate::charts::ffi::VocalParts;
        #[namespace = "charts"]
        type DanceTracks = crate::charts::ffi::DanceTracks;
        include!("performous-core/src/guitar.rs.h");
        #[namespace = "instrument"]
        type Band = crate::guitar::ffi::Band;
        include!("song_fwd.hh");
        #[namespace = ""]
        type Song = crate::playlist::ffi::Song;
    }
    // SAFETY: the desktop's visitor is confined to this synchronous scan.
    // It may retain shared song handles, but no borrowed slices or references.
    unsafe extern "C++" {
        include!("songloader.hh");
        type ChartText;
        fn folder_time(self: &ChartText, folder: &[u8]) -> Result<i64>;
        fn collate_chart(self: &ChartText, chart: &mut Chart) -> Result<()>;
        fn decode(self: &ChartText, bytes: &[u8], filename: &[u8]) -> Result<String>;
        fn transcode(self: &ChartText, bytes: &[u8], encoding: &str) -> Result<String>;
        fn section_title(self: &ChartText, bytes: &[u8]) -> Result<String>;
        fn together(self: &ChartText) -> Result<String>;
        fn turkic(self: &ChartText) -> Result<bool>;
        fn chart_label(self: &ChartText, filename: &[u8]) -> Result<Vec<u8>>;
        fn asset_label(self: &ChartText, path: &[u8], basename: bool) -> Result<Vec<u8>>;
        fn decimal(self: &ChartText, value: f64, single: bool) -> Result<String>;

        type Visitor;
        fn song_random_index() -> i32;
        fn clear_songs(self: Pin<&mut Visitor>) -> Result<()>;
        #[cfg(windows)]
        fn native_folder(self: &Visitor, folder: &[u8]) -> Result<Vec<u8>>;
        fn display_path(self: &Visitor, path: &[u8]) -> Result<Vec<u8>>;
        fn export_list(self: Pin<&mut Visitor>) -> Result<()>;
        fn unchanged(self: &Visitor, path: &[u8], mtime: i64) -> Result<bool>;
        fn chart_text(self: &Visitor) -> &ChartText;
        fn publish_chart(
            self: Pin<&mut Visitor>,
            chart: Chart,
            headers: &mut Vec<Header>,
        ) -> Result<SharedPtr<Song>>;
        fn publish_again(
            self: Pin<&mut Visitor>,
            song: &SharedPtr<Song>,
            headers: &mut Vec<Header>,
        ) -> Result<()>;
    }

    #[derive(Clone)]
    struct Live {
        song: SharedPtr<Song>,
    }
    struct Cached {
        header: Header,
        random_index: i32,
        live: SharedPtr<Song>,
    }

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
    #[repr(u8)]
    enum LoadPass {
        Header,
        Parse,
        Notes,
        Reload,
    }
    #[repr(i32)]
    #[derive(Debug, PartialEq, Eq)]
    enum LoadStatus {
        ParserError = -1,
        Unloaded = 0,
        Header = 1,
        Full = 2,
    }
    #[derive(Default)]
    struct Collation {
        by_artist: Vec<u8>,
        by_title: Vec<u8>,
        artist_len: usize,
        title_len: usize,
    }
    struct Chart {
        folder: Vec<u8>,
        filename: Vec<u8>,
        keys: Collation,
        status: LoadStatus,
        format: Format,
        random_index: i32,
        mtime: i64,
        has_bre: bool,
        broken: bool,
        warnings: String,
        info: SongInfo,
        music: Music,
        cover: Name,
        background: Name,
        video: Name,
        midi: Name,
        timeline: Timeline,
        vocals: VocalParts,
        band: Band,
        dance: DanceTracks,
    }

    #[derive(Default, Debug)]
    struct Header {
        info: SongInfo,
        folder: String,
        filename: String,
        cover: String,
        background: String,
        midi: String,
        video: String,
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

    #[derive(Debug, Copy, Clone, PartialEq, Eq)]
    enum FolderAction {
        Show,
        Hide,
        Add,
        Remove,
        Parent,
        Child,
        Refresh,
    }

    struct FolderRow {
        action: FolderAction,
        path: Vec<u8>,
    }
    #[derive(Default)]
    struct Directory {
        rows: Vec<FolderRow>,
        warning: String,
    }

    struct Folder {
        name: Vec<u8>,
    }

    #[derive(Debug, Clone)]
    struct Stem {
        name: String,
        file: Vec<u8>,
    }
    #[derive(Default, Debug, Clone)]
    struct Music {
        stems: Vec<Stem>,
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
        missing: Vec<Asset>,
    }

    struct Source {
        format: Format,
        bytes: Vec<u8>,
    }
    #[derive(Default)]
    struct ParseReport {
        platform_error: bool,
        line: u32,
        warn: bool,
    }

    extern "Rust" {
        fn set_source(self: &mut Chart, folder: &[u8], filename: &[u8]);
        fn read_source(
            self: &mut Chart,
            host: &ChartText,
            report: &mut ParseReport,
        ) -> Result<Source>;
        fn update_chart(
            self: &mut Chart,
            host: &ChartText,
            pass: LoadPass,
            report: &mut ParseReport,
        ) -> Result<()>;
        fn parse_song(
            self: &mut Chart,
            host: &ChartText,
            format: Format,
            bytes: &[u8],
            report: &mut ParseReport,
        ) -> Result<()>;
        fn duration_seconds(self: &mut Chart) -> f64;
        fn has_controllers(self: &Chart) -> bool;
        fn preview_background(self: &Chart) -> &[u8];
        fn backing_audio(self: &Music) -> &[u8];
        fn set_track(self: &mut Music, name: &str, file: &[u8]);
        fn directory(root: &[u8], parent: &[u8], hidden: bool, configured: bool) -> Directory;
        fn choose(
            self: &Directory,
            index: usize,
            path: &[u8],
            folders: &mut Control,
            hidden: &mut bool,
        );
        fn export_ordered(
            folder: &[u8],
            songs: &[ExportSong],
            order: &[usize],
        ) -> Result<Vec<CoverError>>;
        fn empty_chart(random_index: i32) -> Chart;
        fn restore_chart(self: &Header, random_index: i32, locale: &ChartText) -> Result<Chart>;
        fn add_warning(self: &mut Chart, message: &str);
        fn collate(self: &mut Chart, artist: &[u8], title: &[u8], filename: &[u8]);
        fn cache_header(self: &Chart) -> Result<Header>;
        fn export_row(self: &Chart) -> Result<ExportSong>;
        fn drop_notes(self: &mut Chart);
        type Progress;
        fn progress() -> Box<Progress>;
        fn begin(self: &Progress, system: &[Field], user: &[Field]) -> Box<Reload>;
        fn cancel(self: &Progress);
        fn done(self: &Progress) -> bool;
        fn take_notice(self: &Progress) -> bool;

        type Reload;
        fn accepted(self: &Reload) -> bool;
        fn run_scan(request: Box<Reload>, visitor: Pin<&mut Visitor>);

        type Store;
        fn store() -> Box<Store>;
        fn clear(self: &mut Store);
        fn publish(self: &mut Store, song: SharedPtr<Song>);
        fn count(self: &Store) -> usize;
        fn changed(self: &Store) -> bool;
        fn snapshot(self: &Store) -> Vec<Live>;
        fn read_changes(self: &mut Store) -> Vec<Live>;
    }
}
