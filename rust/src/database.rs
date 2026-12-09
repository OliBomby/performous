//! Persisted player profiles, song identifiers, and high scores.
//!
//! The reader accepts the game's existing `<performous>` XML database. Saves
//! preserve the original document verbatim and append new records into their
//! existing sections, so comments, extra attributes, and entries unknown to
//! this module survive a load/save cycle.

use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
};

use roxmltree::{Document, Node};

pub const MAX_SCORE: u32 = 10_000;
pub const MAX_STORED_SCORES: usize = 16;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerProfile {
    pub id: u32,
    pub name: String,
    pub picture: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SongRecord {
    pub id: u32,
    pub artist: String,
    pub title: String,
    pub broken: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HighScore {
    pub score: u32,
    pub player_id: u32,
    pub song_id: u32,
    pub track: String,
    pub level: u16,
    pub unix_time: i64,
}

#[derive(Debug)]
pub enum DatabaseError {
    Io(io::Error),
    Xml(String),
    InvalidEntry(String),
}

impl std::fmt::Display for DatabaseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(error) => write!(f, "database I/O error: {error}"),
            Self::Xml(error) => write!(f, "database XML error: {error}"),
            Self::InvalidEntry(error) => write!(f, "invalid database entry: {error}"),
        }
    }
}
impl std::error::Error for DatabaseError {}
impl From<io::Error> for DatabaseError {
    fn from(value: io::Error) -> Self {
        Self::Io(value)
    }
}

/// A persistent database and player-selection model.
pub struct Database {
    path: PathBuf,
    xml: String,
    players: Vec<PlayerProfile>,
    songs: Vec<SongRecord>,
    highscores: Vec<HighScore>,
    pending_players: Vec<String>,
    pending_songs: Vec<String>,
    pending_scores: Vec<String>,
    player_filter: String,
    current_player_id: Option<u32>,
}

impl Database {
    /// Load the database at `path`, or create an empty in-memory database when
    /// the file does not exist.
    pub fn load(path: impl AsRef<Path>) -> Result<Self, DatabaseError> {
        let path = path.as_ref().to_path_buf();
        let xml = match fs::read_to_string(&path) {
            Ok(xml) => xml,
            Err(error) if error.kind() == io::ErrorKind::NotFound => empty_document(),
            Err(error) => return Err(error.into()),
        };
        let (players, songs, highscores) = {
            let document =
                Document::parse(&xml).map_err(|error| DatabaseError::Xml(error.to_string()))?;
            let root = document.root_element();
            if root.tag_name().name() != "performous" {
                return Err(DatabaseError::Xml(
                    "expected <performous> root element".into(),
                ));
            }
            let mut players = Vec::new();
            let mut songs = Vec::new();
            let mut highscores = Vec::new();
            if let Some(section) = child_element(root, "players") {
                for element in section.children().filter(|node| node.is_element()) {
                    if element.tag_name().name() == "player" {
                        players.push(parse_player(element)?);
                    }
                }
            }
            if let Some(section) = child_element(root, "songs") {
                for element in section.children().filter(|node| node.is_element()) {
                    if element.tag_name().name() == "song" {
                        songs.push(parse_song(element)?);
                    }
                }
            }
            if let Some(section) = child_element(root, "hiscores") {
                for element in section.children().filter(|node| node.is_element()) {
                    if element.tag_name().name() == "hiscore" {
                        highscores.push(parse_score(element)?);
                    }
                }
            }
            (players, songs, highscores)
        };
        let mut database = Self {
            path,
            xml,
            players,
            songs,
            highscores,
            pending_players: Vec::new(),
            pending_songs: Vec::new(),
            pending_scores: Vec::new(),
            player_filter: String::new(),
            current_player_id: None,
        };
        database.players.sort_by_key(|player| player.id);
        database.songs.sort_by_key(|song| song.id);
        sort_scores(&mut database.highscores);
        database.current_player_id = database.filtered_players().first().map(|player| player.id);
        Ok(database)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
    pub fn players(&self) -> &[PlayerProfile] {
        &self.players
    }
    pub fn songs(&self) -> &[SongRecord] {
        &self.songs
    }
    pub fn highscores(&self) -> &[HighScore] {
        &self.highscores
    }
    pub fn current_player(&self) -> Option<&PlayerProfile> {
        let id = self.current_player_id?;
        self.players.iter().find(|player| player.id == id)
    }
    pub fn no_players(&self) -> bool {
        self.players.is_empty()
    }

    /// Case-insensitive substring filtering used by the profile picker.
    pub fn set_player_filter(&mut self, filter: impl Into<String>) {
        self.player_filter = filter.into();
        if !self
            .filtered_players()
            .iter()
            .any(|player| Some(player.id) == self.current_player_id)
        {
            self.current_player_id = self.filtered_players().first().map(|player| player.id);
        }
    }

    pub fn filtered_players(&self) -> Vec<&PlayerProfile> {
        let filter = self.player_filter.to_lowercase();
        self.players
            .iter()
            .filter(|player| player.name.to_lowercase().contains(&filter))
            .collect()
    }

    /// Select a filtered player with circular indexing, including negative offsets.
    pub fn advance_player(&mut self, offset: isize) {
        let filtered = self.filtered_players();
        if filtered.is_empty() {
            self.current_player_id = None;
            return;
        }
        let current = filtered
            .iter()
            .position(|player| Some(player.id) == self.current_player_id)
            .unwrap_or(0);
        let len = filtered.len() as isize;
        let next = (current as isize + offset).rem_euclid(len) as usize;
        self.current_player_id = Some(filtered[next].id);
    }

    pub fn select_player(&mut self, id: u32) -> bool {
        if self.filtered_players().iter().any(|player| player.id == id) {
            self.current_player_id = Some(id);
            true
        } else {
            false
        }
    }

    /// Add a profile, retaining existing ids and assigning the next free id when needed.
    pub fn add_player(
        &mut self,
        name: impl Into<String>,
        picture: impl Into<String>,
        requested_id: Option<u32>,
    ) -> u32 {
        let id = requested_id
            .filter(|id| !self.players.iter().any(|player| player.id == *id))
            .unwrap_or_else(|| {
                self.players
                    .iter()
                    .map(|player| player.id)
                    .max()
                    .map_or(0, |id| id.saturating_add(1))
            });
        let player = PlayerProfile {
            id,
            name: name.into(),
            picture: picture.into(),
        };
        self.pending_players.push(player_xml(&player));
        self.players.push(player);
        self.players.sort_by_key(|player| player.id);
        if self.current_player_id.is_none() {
            self.current_player_id = Some(id);
        }
        id
    }

    /// Add a song record, reusing an existing id for a case-insensitive
    /// artist/title match.
    pub fn add_song(
        &mut self,
        artist: impl Into<String>,
        title: impl Into<String>,
        broken: bool,
    ) -> u32 {
        let artist = artist.into();
        let title = title.into();
        if let Some(existing) = self
            .songs
            .iter()
            .find(|song| fold(&song.artist) == fold(&artist) && fold(&song.title) == fold(&title))
        {
            return existing.id;
        }
        let id = self
            .songs
            .iter()
            .map(|song| song.id)
            .max()
            .map_or(0, |id| id.saturating_add(1));
        let song = SongRecord {
            id,
            artist,
            title,
            broken,
        };
        self.pending_songs.push(song_xml(&song));
        self.songs.push(song);
        id
    }

    /// C++ compatibility alias for the database facade.
    pub fn add_song_record(
        &mut self,
        artist: impl Into<String>,
        title: impl Into<String>,
        broken: bool,
    ) -> u32 {
        self.add_song(artist, title, broken)
    }

    pub fn reached_highscore(
        &self,
        score: u32,
        song_id: u32,
        level: u16,
        track: &str,
        minimum_score: u32,
    ) -> Result<bool, DatabaseError> {
        validate_score(score, track)?;
        if score < minimum_score {
            return Ok(false);
        }
        let matching = self
            .highscores
            .iter()
            .filter(|item| item.song_id == song_id && item.level == level && item.track == track)
            .collect::<Vec<_>>();
        Ok(matching.len() < MAX_STORED_SCORES
            || matching
                .iter()
                .take(MAX_STORED_SCORES)
                .any(|item| score > item.score))
    }

    /// Record a score if it qualifies for the top sixteen entries in its
    /// song/track/difficulty group. Existing XML score records are never deleted.
    pub fn record_score(
        &mut self,
        score: u32,
        player_id: u32,
        song_id: u32,
        level: u16,
        track: impl Into<String>,
        minimum_score: u32,
    ) -> Result<bool, DatabaseError> {
        let track = track.into();
        if !self.reached_highscore(score, song_id, level, &track, minimum_score)? {
            return Ok(false);
        }
        let item = HighScore {
            score,
            player_id,
            song_id,
            track,
            level,
            unix_time: now_unix_seconds(),
        };
        self.pending_scores.push(score_xml(&item));
        self.highscores.push(item);
        sort_scores(&mut self.highscores);
        Ok(true)
    }

    pub fn query_highscores(
        &self,
        player_id: Option<u32>,
        song_id: Option<u32>,
        track: Option<&str>,
        level: u16,
        limit: Option<usize>,
    ) -> Vec<&HighScore> {
        self.highscores
            .iter()
            .filter(|score| {
                player_id.is_none_or(|id| id == score.player_id)
                    && song_id.is_none_or(|id| id == score.song_id)
                    && track.is_none_or(|name| name.is_empty() || name == score.track)
                    && score.level == level
            })
            .take(limit.unwrap_or(usize::MAX))
            .collect()
    }

    pub fn has_highscore(&self, song_id: u32, level: u16) -> bool {
        self.highscores
            .iter()
            .any(|score| score.song_id == song_id && score.level == level)
    }

    pub fn best_score(&self, song_id: u32, level: u16) -> u32 {
        self.highscores
            .iter()
            .filter(|score| score.song_id == song_id && score.level == level)
            .map(|score| score.score)
            .max()
            .unwrap_or(0)
    }

    /// Write through a same-directory temporary file before replacing the
    /// destination. On Unix, rename atomically replaces an existing file. On
    /// Windows, the standard library cannot atomically replace an existing
    /// file; a backup/rename fallback preserves recoverability but has a brief
    /// non-atomic interval.
    pub fn save(&mut self) -> Result<(), DatabaseError> {
        let mut xml = self.xml.clone();
        for (section, entries) in [
            ("players", &self.pending_players),
            ("songs", &self.pending_songs),
            ("hiscores", &self.pending_scores),
        ] {
            if !entries.is_empty() {
                xml = insert_entries(&xml, section, entries)?;
            }
        }
        let parent = self
            .path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        fs::create_dir_all(parent)?;
        let temporary = sibling_path(&self.path, "tmp");
        let mut file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&temporary)?;
        let write_result = (|| -> Result<(), io::Error> {
            file.write_all(xml.as_bytes())?;
            file.sync_all()
        })();
        if let Err(error) = write_result {
            let _ = fs::remove_file(&temporary);
            return Err(error.into());
        }
        drop(file);
        replace_file(&temporary, &self.path)?;
        self.xml = xml;
        self.pending_players.clear();
        self.pending_songs.clear();
        self.pending_scores.clear();
        Ok(())
    }
}

fn child_element<'a, 'input>(node: Node<'a, 'input>, tag: &str) -> Option<Node<'a, 'input>> {
    node.children()
        .find(|child| child.is_element() && child.tag_name().name() == tag)
}

fn attribute<'a, 'input>(node: Node<'a, 'input>, key: &str) -> Result<&'a str, DatabaseError> {
    node.attribute(key).ok_or_else(|| {
        DatabaseError::InvalidEntry(format!("<{}> is missing `{key}`", node.tag_name().name()))
    })
}

fn parse_number<T: std::str::FromStr>(node: Node<'_, '_>, key: &str) -> Result<T, DatabaseError> {
    attribute(node, key)?.parse().map_err(|_| {
        DatabaseError::InvalidEntry(format!("invalid `{key}` on <{}>", node.tag_name().name()))
    })
}

fn parse_player(node: Node<'_, '_>) -> Result<PlayerProfile, DatabaseError> {
    Ok(PlayerProfile {
        id: parse_number(node, "id")?,
        name: attribute(node, "name")?.to_owned(),
        picture: child_element(node, "picture").map_or_else(String::new, |picture| {
            picture.text().unwrap_or_default().to_owned()
        }),
    })
}

fn parse_song(node: Node<'_, '_>) -> Result<SongRecord, DatabaseError> {
    Ok(SongRecord {
        id: parse_number(node, "id")?,
        artist: attribute(node, "artist")?.to_owned(),
        title: attribute(node, "title")?.to_owned(),
        broken: node.attribute("broken") == Some("true"),
    })
}

fn parse_score(node: Node<'_, '_>) -> Result<HighScore, DatabaseError> {
    let score = node
        .text()
        .ok_or_else(|| DatabaseError::InvalidEntry("<hiscore> is missing score text".into()))?
        .trim()
        .parse()
        .map_err(|_| DatabaseError::InvalidEntry("invalid high score".into()))?;
    let level = node
        .attribute("level")
        .unwrap_or("0")
        .parse()
        .map_err(|_| DatabaseError::InvalidEntry("invalid high score level".into()))?;
    let unix_time = node
        .attribute("unixtime")
        .unwrap_or("0")
        .parse()
        .map_err(|_| DatabaseError::InvalidEntry("invalid high score unixtime".into()))?;
    let item = HighScore {
        score,
        player_id: parse_number(node, "playerid")?,
        song_id: parse_number(node, "songid")?,
        track: node.attribute("track").unwrap_or("vocals").to_owned(),
        level,
        unix_time,
    };
    validate_score(item.score, &item.track)?;
    Ok(item)
}

fn validate_score(score: u32, track: &str) -> Result<(), DatabaseError> {
    if score > MAX_SCORE {
        return Err(DatabaseError::InvalidEntry(format!(
            "score {score} exceeds {MAX_SCORE}"
        )));
    }
    if track.is_empty() {
        return Err(DatabaseError::InvalidEntry("score track is empty".into()));
    }
    Ok(())
}

fn sort_scores(scores: &mut [HighScore]) {
    scores.sort_by(|left, right| {
        right
            .score
            .cmp(&left.score)
            .then(left.song_id.cmp(&right.song_id))
            .then(left.track.cmp(&right.track))
            .then(left.level.cmp(&right.level))
    });
}

fn fold(value: &str) -> String {
    value.chars().flat_map(char::to_lowercase).collect()
}

fn player_xml(player: &PlayerProfile) -> String {
    let picture = if player.picture.is_empty() {
        String::new()
    } else {
        format!("<picture>{}</picture>", escape_text(&player.picture))
    };
    format!(
        "<player id=\"{}\" name=\"{}\">{picture}</player>",
        player.id,
        escape_attribute(&player.name)
    )
}

fn song_xml(song: &SongRecord) -> String {
    format!(
        "<song id=\"{}\" artist=\"{}\" title=\"{}\" broken=\"{}\"/>",
        song.id,
        escape_attribute(&song.artist),
        escape_attribute(&song.title),
        song.broken
    )
}

fn score_xml(score: &HighScore) -> String {
    format!(
        "<hiscore playerid=\"{}\" songid=\"{}\" track=\"{}\" level=\"{}\" unixtime=\"{}\">{}</hiscore>",
        score.player_id,
        score.song_id,
        escape_attribute(&score.track),
        score.level,
        score.unix_time,
        score.score
    )
}

fn escape_text(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn escape_attribute(value: &str) -> String {
    escape_text(value)
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn insert_entries(xml: &str, section: &str, entries: &[String]) -> Result<String, DatabaseError> {
    let insertion = entries
        .iter()
        .map(|entry| format!("\n\t\t{entry}"))
        .collect::<String>();
    if let Some(updated) = insert_into_existing_section(xml, section, &insertion)? {
        return Ok(updated);
    }
    let section_block = format!("\n\t<{section}>{insertion}\n\t</{section}>");
    let root_end = closing_tag_start(xml, "performous")?
        .ok_or_else(|| DatabaseError::Xml("missing </performous> closing tag".into()))?;
    let mut updated = xml.to_owned();
    updated.insert_str(root_end, &section_block);
    Ok(updated)
}

fn insert_into_existing_section(
    xml: &str,
    section: &str,
    insertion: &str,
) -> Result<Option<String>, DatabaseError> {
    let mut reader = quick_xml::Reader::from_str(xml);
    loop {
        let event = reader
            .read_event()
            .map_err(|error| DatabaseError::Xml(error.to_string()))?;
        match event {
            quick_xml::events::Event::Empty(element) if element.name().into_inner() == section => {
                let end = usize::try_from(reader.buffer_position())
                    .map_err(|_| DatabaseError::Xml("XML is too large".into()))?;
                let start = xml[..end]
                    .rfind('<')
                    .ok_or_else(|| DatabaseError::Xml("invalid empty section".into()))?;
                let replacement = format!("<{section}>{insertion}\n\t</{section}>");
                let mut updated = xml.to_owned();
                updated.replace_range(start..end, &replacement);
                return Ok(Some(updated));
            }
            quick_xml::events::Event::End(element) if element.name().into_inner() == section => {
                let end = usize::try_from(reader.buffer_position())
                    .map_err(|_| DatabaseError::Xml("XML is too large".into()))?;
                let start = xml[..end]
                    .rfind('<')
                    .ok_or_else(|| DatabaseError::Xml("invalid closing section".into()))?;
                let mut updated = xml.to_owned();
                updated.insert_str(start, insertion);
                return Ok(Some(updated));
            }
            quick_xml::events::Event::Eof => return Ok(None),
            _ => {}
        }
    }
}

fn closing_tag_start(xml: &str, tag: &str) -> Result<Option<usize>, DatabaseError> {
    let mut reader = quick_xml::Reader::from_str(xml);
    loop {
        let event = reader
            .read_event()
            .map_err(|error| DatabaseError::Xml(error.to_string()))?;
        match event {
            quick_xml::events::Event::End(end) if end.name().into_inner() == tag => {
                let position = usize::try_from(reader.buffer_position())
                    .map_err(|_| DatabaseError::Xml("XML is too large".into()))?;
                return xml[..position]
                    .rfind('<')
                    .map(Some)
                    .ok_or_else(|| DatabaseError::Xml("invalid closing tag".into()));
            }
            quick_xml::events::Event::Eof => return Ok(None),
            _ => {}
        }
    }
}

fn empty_document() -> String {
    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<performous>\n\t<players/>\n\t<songs/>\n\t<hiscores/>\n</performous>\n".into()
}

fn sibling_path(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{suffix}-{}", std::process::id()));
    path.with_file_name(name)
}

fn replace_file(temporary: &Path, destination: &Path) -> Result<(), DatabaseError> {
    match fs::rename(temporary, destination) {
        Ok(()) => Ok(()),
        Err(_error) if destination.exists() => {
            let backup = sibling_path(destination, "bak");
            fs::rename(destination, &backup)?;
            match fs::rename(temporary, destination) {
                Ok(()) => {
                    let _ = fs::remove_file(backup);
                    Ok(())
                }
                Err(replace_error) => {
                    let _ = fs::rename(&backup, destination);
                    let _ = fs::remove_file(temporary);
                    Err(replace_error.into())
                }
            }
        }
        Err(error) => {
            let _ = fs::remove_file(temporary);
            Err(error.into())
        }
    }
}

fn now_unix_seconds() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| {
            i64::try_from(duration.as_secs()).unwrap_or(i64::MAX)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_database(label: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "performous-database-{label}-{}-{}.xml",
            std::process::id(),
            now_unix_seconds()
        ))
    }

    #[test]
    fn reads_legacy_defaults_and_retains_unknown_xml_on_save() {
        let path = temp_database("legacy");
        let xml = "<?xml version=\"1.0\"?><performous custom=\"kept\"><!-- preserve me --><songs><song id=\"12\" artist=\"ABBA\" title=\"Dancing Queen\" vendor=\"x\"/></songs><players><player id=\"8\" name=\"Markus\"><picture>markus.jpg</picture><extra>value</extra></player></players><hiscores><hiscore songid=\"12\" playerid=\"8\">600</hiscore></hiscores><extensions><x a=\"1\"/></extensions></performous>";
        fs::write(&path, xml).expect("write fixture");
        let mut database = Database::load(&path).expect("load legacy database");
        assert_eq!(database.players()[0].picture, "markus.jpg");
        assert_eq!(database.highscores()[0].track, "vocals");
        assert_eq!(database.highscores()[0].level, 0);
        database.add_player("Zoë & Jo", "", None);
        database.save().expect("save updated database");
        let saved = fs::read_to_string(&path).expect("read saved database");
        assert!(saved.contains("<!-- preserve me -->"));
        assert!(saved.contains("vendor=\"x\""));
        assert!(saved.contains("<extra>value</extra>"));
        assert!(saved.contains("<extensions><x a=\"1\"/></extensions>"));
        assert!(saved.contains("name=\"Zoë &amp; Jo\""));
        assert_eq!(
            Database::load(&path)
                .expect("reload database")
                .players()
                .len(),
            2
        );
        let _ = fs::remove_file(path);
    }

    #[test]
    fn adds_profiles_songs_and_scores_without_replacing_existing_records() {
        let path = temp_database("add");
        fs::write(&path, include_str!("../../data/database.xml")).expect("write sample fixture");
        let mut database = Database::load(&path).expect("load sample fixture");
        let player_id = database.add_player("Singer", "portrait.png", None);
        let song_id = database.add_song("New Artist", "New Song", false);
        assert!(
            database
                .record_score(9000, player_id, song_id, 2, "vocals", 1000)
                .expect("record score")
        );
        database.save().expect("persist new records");
        let mut reloaded = Database::load(&path).expect("reload updated database");
        assert!(
            reloaded
                .players()
                .iter()
                .any(|player| player.id == 123 && player.name == "Markus")
        );
        assert!(
            reloaded
                .songs()
                .iter()
                .any(|song| song.id == 123 && song.title == "Dancing Queen")
        );
        assert!(
            reloaded
                .highscores()
                .iter()
                .any(|score| score.player_id == 123 && score.score == 600)
        );
        assert!(
            reloaded
                .highscores()
                .iter()
                .any(|score| score.player_id == player_id && score.score == 9000)
        );
        assert_eq!(reloaded.add_song("new artist", "new song", false), song_id);
        let _ = fs::remove_file(path);
    }

    #[test]
    fn player_filter_and_selection_wrap() {
        let path = temp_database("selection");
        let mut database = Database::load(&path).expect("load empty database");
        let first = database.add_player("Ari", "", None);
        let second = database.add_player("Mika", "", None);
        database.set_player_filter("mi");
        assert_eq!(database.filtered_players().len(), 1);
        assert!(database.select_player(second));
        database.advance_player(-1);
        assert_eq!(
            database.current_player().map(|player| player.id),
            Some(second)
        );
        database.set_player_filter("");
        database.select_player(first);
        database.advance_player(-1);
        assert_eq!(
            database.current_player().map(|player| player.id),
            Some(second)
        );
        let _ = fs::remove_file(path);
    }

    #[test]
    fn rejects_invalid_scores_and_keeps_high_score_order() {
        let path = temp_database("scores");
        let mut database = Database::load(&path).expect("load empty database");
        let player = database.add_player("Singer", "", None);
        let song = database.add_song("Artist", "Song", false);
        for score in [500, 9000, 1000] {
            assert!(
                database
                    .record_score(score, player, song, 0, "vocals", 0)
                    .expect("record score")
            );
        }
        assert_eq!(
            database
                .query_highscores(None, Some(song), Some("vocals"), 0, None)
                .iter()
                .map(|entry| entry.score)
                .collect::<Vec<_>>(),
            vec![9000, 1000, 500]
        );
        assert!(
            database
                .record_score(10_001, player, song, 0, "vocals", 0)
                .is_err()
        );
        assert!(database.record_score(900, player, song, 0, "", 0).is_err());
        let _ = fs::remove_file(path);
    }

    #[test]
    fn appends_to_self_closing_sections_in_empty_database() {
        let path = temp_database("empty");
        let mut database = Database::load(&path).expect("load empty database");
        database.add_player("Solo", "", None);
        database.add_song("Only", "Song", false);
        database.save().expect("save empty database");
        let reloaded = Database::load(&path).expect("reload empty database");
        assert_eq!(reloaded.players().len(), 1);
        assert_eq!(reloaded.songs().len(), 1);
        let _ = fs::remove_file(path);
    }
}
