//! Discovery and header caching for the song library.
mod cache;
mod chart;
mod import;
pub use chart::empty_chart;
mod directory;
mod export;
pub use directory::directory;
pub use export::export_songs;
mod media;
mod scan;
mod store;
pub use cache::{read_cache, save_cache};
pub use media::discover;
pub use scan::{Scan, folders, scan};
pub(crate) use scan::{native_path, path};
pub use store::{Progress, Refresh, Store, progress, refresh, store};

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
        include!("performous-core/src/charts.rs.h");
        #[namespace = "charts"]
        type Metadata = crate::charts::ffi::Metadata;
        #[namespace = "charts"]
        type Summary = crate::charts::ffi::Summary;
        #[namespace = "charts"]
        type Lyrics = crate::charts::ffi::Lyrics;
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
        type Visitor;
        fn song_random_index() -> i32;
        fn visit(
            self: Pin<&mut Visitor>,
            entry: &Entry,
            cached: &mut [Cached],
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
    struct Adjustment {
        summary: Summary,
        low: f32,
    }
    struct Chart {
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

    extern "Rust" {
        fn read_ini(self: &mut Chart, text: &str, root: &[u8], line: &mut u32) -> Result<()>;
        fn read_sm(self: &mut Chart, text: &str, root: &[u8], line: &mut u32) -> Result<()>;
        fn read_xml_header(self: &mut Chart, xml: &str, together: &str) -> Result<()>;
        fn read_xml_notes(self: &mut Chart, xml: &str, changes: &mut Vec<Adjustment>)
        -> Result<()>;
        fn read_txt_header(
            self: &mut Chart,
            text: &str,
            root: &[u8],
            line: &mut u32,
            turkic: bool,
        ) -> Result<Metadata>;
        fn read_txt_notes(
            self: &mut Chart,
            text: &str,
            meta: &Metadata,
            line: &mut u32,
        ) -> Result<Lyrics>;
        fn install_lyrics(
            self: &mut Chart,
            lyrics: Lyrics,
            changes: &mut Vec<Adjustment>,
        ) -> Result<()>;
        fn discover_media(self: &mut Chart, root: &[u8]) -> Result<Discovery>;
        fn preview_background(self: &Chart) -> &[u8];
        fn backing_audio(self: &Music) -> &[u8];
        fn set_track(self: &mut Music, name: &str, file: &[u8]);
        fn same_files(self: &Music, other: &Music) -> bool;
        fn directory(root: &[u8], parent: &[u8], hidden: bool, configured: bool) -> Directory;
        fn choose(
            self: &Directory,
            index: usize,
            path: &[u8],
            folders: &mut Control,
            hidden: &mut bool,
        );
        fn export_songs(folder: &[u8], songs: &[ExportSong]) -> Result<Vec<CoverError>>;
        fn empty_chart(random_index: i32) -> Chart;
        fn restore(self: &Header, random_index: i32) -> Chart;
        fn detect(self: &mut Chart, raw: &[u8], text: &str) -> Result<Format>;
        fn finish_header(self: &mut Chart);
        fn add_warning(self: &mut Chart, message: &str);
        fn collate(self: &mut Chart, artist: &[u8], title: &[u8], filename: &[u8]);
        fn cache_header(self: &Chart) -> Result<Header>;
        fn export_row(self: &Chart) -> Result<ExportSong>;
        fn drop_notes(self: &mut Chart);
        fn read_cache(path: &str) -> Result<Cache>;
        type Progress;
        fn progress() -> Box<Progress>;
        fn start(self: &Progress) -> bool;
        fn running(self: &Progress) -> bool;
        fn finish(self: &Progress);
        fn cancel(self: &Progress);
        fn done(self: &Progress) -> bool;
        fn take_notice(self: &Progress) -> bool;

        type Refresh;
        fn refresh(capacity: usize) -> Box<Refresh>;
        fn begin_refresh(self: &Progress, cache: Cache) -> Box<Refresh>;
        fn visit_folder(
            self: &mut Refresh,
            root: &[u8],
            progress: &Progress,
            visitor: Pin<&mut Visitor>,
        ) -> Result<()>;
        fn save(self: &mut Refresh, path: &str, state: &Progress) -> Result<()>;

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
