//! Own the scorebook and the results shared across the singing and player screens.
//! Only the live game saves on drop. Temporary books used for queries never write.
use super::ffi::{Chart, Decoder, Registry, Resources, ScoreEntry, SongIndex, Text};
use super::{Board, Book, book};
use crate::logging::{
    ffi::{Level, System},
    record,
};
use crate::playback::Singers;
use cxx::SharedPtr;

pub struct Store {
    book: Box<Book>,
    board: Board,
    singers: Singers,
}

pub fn open_store(
    filename: &[u8],
    text: &Text,
    resources: &Resources,
    decoder: &Decoder,
) -> Box<Store> {
    let mut store = Box::new(Store {
        book: book(filename),
        board: Board::default(),
        singers: Singers::default(),
    });
    match store.book.load(text, resources, decoder) {
        Ok(true) => store.summary("Loaded", "from"),
        Ok(false) => (),
        Err(e) => store.log(Level::Error, "Error loading file=", &format!(", error={e}")),
    }
    store
}

impl Store {
    fn log(&self, level: Level, prefix: &str, suffix: &str) {
        let path = &self.book.filename;
        let label = crate::assets::locations().label_bytes(path);
        let path = label.as_deref().unwrap_or(path);
        record(
            System::DATABASE,
            level,
            &[prefix.as_bytes(), path, suffix.as_bytes()].concat(),
        );
    }

    fn summary(&self, action: &str, direction: &str) {
        let prefix = format!(
            "{action} {} players, {} songs, and {} hiscores {direction} ",
            self.book.player_count(),
            self.index().count(),
            self.book.total_scores()
        );
        self.log(Level::Info, &prefix, ".");
    }

    pub fn save(&self) {
        match self.book.save() {
            Ok(true) => self.summary("Saved", "to"),
            Ok(false) => self.log(Level::Error, "Skipping save after failing to read ", "."),
            Err(e) => self.log(Level::Error, "Error saving file=", &format!(", error={e}.")),
        }
    }

    pub fn index(&self) -> &SongIndex {
        &self.book.songs
    }
    pub fn history(&self) -> &Book {
        &self.book
    }
    pub(crate) fn results(&mut self) -> (&mut Singers, &mut Board) {
        (&mut self.singers, &mut self.board)
    }
    pub(crate) fn players(&mut self) -> &mut crate::profiles::Profiles {
        self.book.players()
    }
    pub fn singers(&mut self) -> &mut Singers {
        &mut self.singers
    }
    pub fn scores(&self) -> &Board {
        &self.board
    }

    pub fn qualifies(
        &self,
        song: &SharedPtr<Chart>,
        text: &Text,
        settings: &Registry,
    ) -> Result<bool, String> {
        self.book.qualifies(&self.board, song, text, settings)
    }

    pub fn award(
        &mut self,
        entry: &mut ScoreEntry,
        song: &SharedPtr<Chart>,
        text: &Text,
        settings: &Registry,
    ) -> Result<bool, String> {
        self.book
            .award(&mut self.board, entry, song, text, settings)
    }
}

impl Drop for Store {
    fn drop(&mut self) {
        self.save();
    }
}
