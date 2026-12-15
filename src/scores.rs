//! Score history and end-of-song results. Stable ties matter both when
//! choosing a winner and when writing old scores back to the XML database.
mod board;
mod book;
mod panel;
pub use board::{Board, board};
pub use book::{Book, book};
pub use panel::{ScorePanel, score_panel};
use std::cmp::Reverse;
use std::collections::HashMap;

#[allow(unsafe_code)]
#[cxx::bridge(namespace = "highscores")]
pub mod ffi {
    extern "C++" {
        include!("performous-core/src/xml.rs.h");
        #[namespace = "xml"]
        type Decoder = crate::xml::ffi::Decoder;
        include!("performous-core/src/database.rs.h");
        #[namespace = "saved"]
        #[cxx_name = "Score"]
        type Entry = crate::database::ffi::Score;
        include!("performous-core/src/catalog.rs.h");
        #[namespace = "catalog"]
        type SongIndex = crate::catalog::SongIndex;
        include!("performous-core/src/library.rs.h");
        #[namespace = "library"]
        type Chart = crate::library::ffi::Chart;
        #[namespace = "catalog"]
        type Text = crate::catalog::ffi::Text;
        include!("performous-core/src/profiles.rs.h");
        #[namespace = "profiles"]
        type Profiles = crate::profiles::Profiles;
        #[namespace = "profiles"]
        type ScoreEntry = crate::profiles::ScoreEntry;
        #[namespace = "profiles"]
        type Resources = crate::profiles::ffi::Resources;
        include!("performous-core/src/playback.rs.h");
        #[namespace = "vocals"]
        type Singers = crate::playback::Singers;
        #[namespace = "microphone"]
        type Inputs = crate::playback::Inputs;
        #[namespace = "playback"]
        type Output = crate::playback::Output;
        #[namespace = "sing"]
        type Voices = crate::sing::ffi::Voices;
        #[namespace = "charts"]
        type VocalParts = crate::charts::ffi::VocalParts;
        include!("performous-core/src/graph.rs.h");
        #[namespace = "notegraph"]
        type Painter = crate::graph::ffi::Painter;
        #[namespace = ""]
        type Window = crate::graph::ffi::Window;
        include!("performous-core/src/vocals.rs.h");
        #[namespace = "vocals"]
        type StarColor = crate::vocals::ffi::StarColor;
        #[namespace = "sing"]
        type Band = crate::sing::Band;
    }
    #[derive(Copy, Clone, Default)]
    struct Filter {
        level: u16,
        by_player: bool,
        player: u32,
        by_song: bool,
        song: u32,
        maximum: u32,
    }
    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    enum Category {
        Singing,
        Dancing,
        Band,
    }
    #[derive(PartialEq, Eq, Debug)]
    enum Award {
        NoPlayer,
        HitSinger,
        LeadSinger,
        Maniac,
        Hoofer,
        Virtuoso,
        Rocker,
        RisingStar,
        Amateur,
        Loser,
        ToneDeaf,
    }
    struct Placement {
        score: u32,
        category: Category,
        track: String,
        label: String,
        color: StarColor,
        text: String,
        bar: Bar,
    }
    #[derive(Default)]
    struct Bar {
        x: f32,
        fraction: f32,
    }
    struct PanelRow {
        index: usize,
        first: bool,
        last: bool,
    }

    #[derive(Copy, Clone)]
    struct Rules {
        level: u16,
        minimum: u32,
    }

    extern "Rust" {
        type Book;
        fn book(filename: &[u8]) -> Box<Book>;
        fn load(
            self: &mut Book,
            text: &Text,
            resources: &Resources,
            decoder: &Decoder,
        ) -> Result<bool>;
        fn song_index(self: &Book) -> Box<SongIndex>;
        fn save(self: &Book) -> Result<bool>;
        fn players(self: &mut Book) -> &mut Profiles;
        fn player_count(self: &Book) -> usize;
        fn total_scores(self: &Book) -> usize;
        fn live_count(self: &Book, song: &SharedPtr<Chart>, level: u16) -> Result<usize>;
        fn live_top(self: &Book, song: &SharedPtr<Chart>, level: u16) -> Result<u32>;
        fn qualifies(
            self: &Book,
            board: &Board,
            song: &SharedPtr<Chart>,
            text: &Text,
            rules: Rules,
        ) -> Result<bool>;
        fn award(
            self: &mut Book,
            board: &mut Board,
            entry: &mut ScoreEntry,
            song: &SharedPtr<Chart>,
            text: &Text,
            rules: Rules,
        ) -> Result<bool>;
        fn live_panel(
            self: &Book,
            song: &SharedPtr<Chart>,
            text: &Text,
            level: u16,
            format: &str,
            resources: &Resources,
        ) -> Result<String>;
        type ScorePanel;
        fn score_panel(painter: &Painter) -> Result<Box<ScorePanel>>;
        fn grade(
            self: &mut ScorePanel,
            painter: &Painter,
            board: &mut Board,
            singers: &mut Singers,
            band: &mut Band,
        ) -> Result<()>;
        fn draw(
            self: &mut ScorePanel,
            painter: &Painter,
            window: Pin<&mut Window>,
            board: &Board,
        ) -> Result<()>;
        #[derive(ExternType)]
        type Board;
        fn board() -> Box<Board>;
        fn start_vocals(
            self: &mut Board,
            singers: &mut Singers,
            inputs: &Inputs,
            vocals: &mut VocalParts,
            voices: &Voices,
            output: &Output,
        ) -> Result<()>;
        fn finish_vocals(self: &mut Board, singers: &mut Singers, vocals: &mut VocalParts);
        fn rows(self: &Board) -> &[Placement];
        fn advance(self: &mut Board);
    }
}

use ffi::{Award, Bar, Category, Entry, Filter};

const MAX_SCORE: u32 = 10_000;
const TOP: usize = 16;

#[derive(Default)]
pub struct History {
    entries: Vec<Entry>,
    // Posting lists are descending by score, then ascending by insertion order.
    by_song: HashMap<(u32, u16), Vec<usize>>,
}

pub fn history() -> Box<History> {
    Box::default()
}

impl History {
    /// Admission must see file order, including ties and earlier top-sixteen scores.
    pub fn restore(&mut self, scores: Vec<Entry>, minimum: u32) -> Result<(), String> {
        for score in scores {
            self.insert(score, minimum)?;
        }
        Ok(())
    }

    pub fn saved_scores(&self) -> Vec<Entry> {
        self.sorted()
            .into_iter()
            .map(|i| self.entries[i].clone())
            .collect()
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn sorted(&self) -> Vec<usize> {
        let mut order: Vec<_> = (0..self.entries.len()).collect();
        order.sort_by_key(|&i| Reverse(self.entries[i].score));
        order
    }

    pub fn for_song(&self, song: u32, level: u16) -> &[usize] {
        self.by_song.get(&(song, level)).map_or(&[], Vec::as_slice)
    }

    pub fn panel(&self, song: u32, level: u16) -> Vec<ffi::PanelRow> {
        // The input is already in score order. A stable sort by track keeps
        // equal scores in insertion order, including across saved games.
        let mut order = self.for_song(song, level).to_vec();
        let track = |i: usize| self.entries[i].track.as_str();
        order.sort_by_key(|&i| track(i));
        let mut rows = Vec::with_capacity(order.len());
        for group in order.chunk_by(|&a, &b| track(a) == track(b)).take(8) {
            rows.extend(group.iter().enumerate().map(|(i, &index)| ffi::PanelRow {
                index,
                first: i == 0,
                last: i + 1 == group.len(),
            }));
        }
        rows
    }

    pub fn top(&self, song: u32, level: u16) -> u32 {
        self.for_song(song, level)
            .first()
            .map_or(0, |&i| self.entries[i].score)
    }

    pub fn qualifies(
        &self,
        score: u32,
        song: u32,
        level: u16,
        track: &str,
        minimum: u32,
    ) -> Result<bool, String> {
        if score > MAX_SCORE {
            return Err(format!(
                "Invalid score value, maximum is {MAX_SCORE} but got {score}"
            ));
        }
        if score < minimum {
            return Ok(false);
        }
        let mut position = 0;
        for &i in self.for_song(song, level) {
            let item = &self.entries[i];
            if score > item.score {
                break;
            }
            if item.track == track {
                position += 1;
                if position == TOP {
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }

    pub fn insert(&mut self, item: Entry, minimum: u32) -> Result<(), String> {
        if item.track.is_empty() {
            return Err("No track given".into());
        }
        if self.qualifies(item.score, item.song, item.level, &item.track, minimum)? {
            // The threshold limits new admissions. Existing results survive
            // until the database is saved and read again.
            let order = self.by_song.entry((item.song, item.level)).or_default();
            let at = order.partition_point(|&i| self.entries[i].score >= item.score);
            order.insert(at, self.entries.len());
            self.entries.push(item);
        }
        Ok(())
    }

    pub fn query(&self, filter: Filter, track: &str) -> Vec<usize> {
        // Original optional limit is decremented before emitting a row.
        // Zero wraps around and behaves like an unlimited query.
        let limit = filter.maximum.wrapping_sub(1) as usize;
        let mut matches = Vec::new();
        let accepts = |&i: &usize| {
            let e = &self.entries[i];
            e.level == filter.level
                && (!filter.by_player || e.player == filter.player)
                && (track.is_empty() || e.track == track)
        };
        if filter.by_song {
            matches.extend(
                self.for_song(filter.song, filter.level)
                    .iter()
                    .copied()
                    .filter(accepts)
                    .take(limit),
            );
        } else {
            matches.extend((0..self.entries.len()).filter(accepts));
            matches.sort_by_key(|&i| Reverse(self.entries[i].score));
            matches.truncate(limit);
        }
        matches
    }
}

impl ffi::PanelRow {
    // The host formats numbers and dates using the active native locale.
    pub fn append(
        &self,
        text: &mut String,
        entry: &Entry,
        score: &str,
        known: bool,
        player: &str,
        date: &str,
    ) {
        use std::fmt::Write;
        if self.first {
            text.push_str(&entry.track);
            text.push_str(":\n");
        }
        text.push_str(score);
        text.push('\t');
        if known {
            text.push_str(player);
        } else {
            let _ = write!(text, "Unknown player ID: {}", entry.player);
        }
        if entry.timestamp != 0 {
            text.push_str(" \t");
            text.extend(date.chars().map(|ch| if ch == ' ' { '\t' } else { ch }));
        }
        text.push('\n');
        if self.last {
            text.push('\n');
        }
    }
}

pub fn active(score: u32, category: Category) -> bool {
    score
        >= if category == Category::Singing {
            500
        } else {
            100
        }
}

fn award(best: Option<(Category, u32)>) -> Award {
    match best {
        None => Award::NoPlayer,
        Some((Category::Singing, 8001..)) => Award::HitSinger,
        Some((Category::Dancing, 8001..)) => Award::Maniac,
        Some((_, 8001..)) => Award::Virtuoso,
        Some((Category::Singing, 6001..)) => Award::LeadSinger,
        Some((Category::Dancing, 6001..)) => Award::Hoofer,
        Some((_, 6001..)) => Award::Rocker,
        Some((_, 4001..)) => Award::RisingStar,
        Some((_, 2001..)) => Award::Amateur,
        Some((Category::Dancing, _)) => Award::Loser,
        _ => Award::ToneDeaf,
    }
}

pub fn bar(score: u32, index: usize, count: usize) -> Bar {
    let spacing = 0.1 + 0.1 / count.max(1) as f32;
    Bar {
        x: spacing * (0.5 + index as f32 - 0.5 * count as f32),
        fraction: score as f32 / MAX_SCORE as f32,
    }
}
