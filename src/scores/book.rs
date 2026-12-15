//! Persistent player and score state. The scanner owns the live song handles
//! separately, so a save needs only a snapshot of the song ID table.
use super::{
    Board, History,
    ffi::{Catalog, Decoder, Profiles, Resources, SavedSong, ScoreEntry, Text},
};
use crate::database::{decode, ffi::Records};
use crate::logging::{
    ffi::{Level, System},
    record,
};
use std::io;

pub struct Book {
    filename: Vec<u8>,
    failed: bool,
    players: Profiles,
    history: History,
}

pub fn book(filename: &[u8]) -> Box<Book> {
    Box::new(Book {
        filename: filename.to_vec(),
        failed: false,
        players: Profiles::default(),
        history: History::default(),
    })
}

impl Book {
    pub fn load(
        &mut self,
        songs: &mut Catalog,
        text: &Text,
        resources: &Resources,
        decoder: &Decoder,
    ) -> Result<bool, String> {
        let result = self.read(songs, text, resources, decoder);
        // Keep the original file even if only the final score failed to
        // import. A later successful load must not clear an earlier failure.
        self.failed |= result.is_err();
        result
    }

    fn read(
        &mut self,
        songs: &mut Catalog,
        text: &Text,
        resources: &Resources,
        decoder: &Decoder,
    ) -> Result<bool, String> {
        let path = crate::library::native_path(&self.filename).map_err(|e| e.to_string())?;
        if !path.try_exists().map_err(|e| e.to_string())? {
            return Ok(false);
        }
        let document = crate::xml::read_document(&self.filename, decoder)?;
        let rows = decode(&document)?;
        self.players
            .load(rows.players, resources)
            .map_err(|e| e.to_string())?;
        songs.restore(&rows.songs, text)?;
        let minimum = resources.minimum_score().map_err(|e| e.to_string())?;
        self.history.restore(rows.scores, minimum)?;
        Ok(true)
    }

    pub fn snapshot(&self, songs: Vec<SavedSong>) -> Records {
        Records {
            players: self.players.saved_players(),
            songs,
            scores: self.history.saved_scores(),
        }
    }

    pub fn save(&self, songs: Vec<SavedSong>) -> io::Result<bool> {
        if self.failed {
            return Ok(false);
        }
        self.snapshot(songs).save(&self.filename)?;
        Ok(true)
    }

    pub fn players(&mut self) -> &mut Profiles {
        &mut self.players
    }

    pub fn player_count(&self) -> usize {
        self.players.count()
    }

    pub fn total_scores(&self) -> usize {
        self.history.entries().len()
    }

    pub fn score_count(&self, song: u32, level: u16) -> usize {
        self.history.for_song(song, level).len()
    }

    pub fn top(&self, song: u32, level: u16) -> u32 {
        self.history.top(song, level)
    }

    pub fn reached(
        &self,
        board: &Board,
        song: u32,
        level: u16,
        minimum: u32,
    ) -> Result<bool, String> {
        let Some(row) = board.rows().first() else {
            return Ok(false);
        };
        row.eligible(&self.history, song, level, minimum)
    }

    pub fn credit(
        &mut self,
        board: &Board,
        song: u32,
        level: u16,
        minimum: u32,
    ) -> Result<bool, String> {
        let Some(row) = board.rows().first() else {
            return Ok(false);
        };
        let player = self.players.selected_id();
        if !player.found {
            return Ok(false);
        }
        row.record(&mut self.history, player.id, song, level, minimum)?;
        Ok(true)
    }

    /// Credit the highlighted player before ranking the next row. In a tie,
    /// the first award can fill the last remaining place on that track.
    pub fn submit(
        &mut self,
        board: &mut Board,
        entry: &mut ScoreEntry,
        song: u32,
        level: u16,
        minimum: u32,
    ) -> Result<bool, String> {
        let Some(row) = board.rows().first() else {
            return Ok(false);
        };
        if self.credit(board, song, level, minimum)? {
            record(
                System::DATABASE,
                Level::Info,
                format!(
                    "Added new hiscore. Score={} on track={} for song id={song}, on level={level}",
                    row.score, row.track
                )
                .as_bytes(),
            );
        } else {
            record(
                System::DATABASE,
                Level::Error,
                format!(
                    "Cannot find player id for player={}",
                    self.players.current_name()
                )
                .as_bytes(),
            );
        }

        board.advance();
        let qualifies = self.reached(board, song, level, minimum)?;
        Ok(entry.next_score(qualifies, &mut self.players))
    }

    pub fn panel(
        &self,
        song: u32,
        level: u16,
        format: &str,
        resources: &Resources,
    ) -> Result<String, cxx::Exception> {
        let mut text = String::new();
        for line in self.history.panel(song, level) {
            let entry = &self.history.entries()[line.index];
            let player = self.players.find(entry.player).first();
            let date = if entry.timestamp == 0 {
                String::new()
            } else {
                resources.date(entry.timestamp, format)?
            };
            line.append(
                &mut text,
                entry,
                &resources.number(entry.score)?,
                player.is_some(),
                player.map_or("", |p| &p.name),
                &date,
            );
        }
        Ok(text)
    }
}
