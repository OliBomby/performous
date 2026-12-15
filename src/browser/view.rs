//! Filter a scan snapshot in traversal order. Re-sorting an existing
//! snapshot must use the previous on-screen order to break ties.
use super::{
    Browser, Chart, Key, Order,
    ffi::{Live, Song, SongAccess},
};
use std::pin::Pin;

impl Order {
    fn tag(self, chart: &Chart) -> &[u8] {
        match self {
            Self::Title => &chart.keys.by_title,
            Self::Artist => &chart.keys.by_artist,
            Self::Edition => chart.info.edition.as_bytes(),
            Self::Genre => chart.info.genre.as_bytes(),
            Self::Language => chart.info.language.as_bytes(),
            Self::Creator => chart.info.creator.as_bytes(),
            _ => &[],
        }
    }
}

impl Browser {
    pub fn filter_rows(
        &self,
        rows: &mut Vec<Live>,
        mut access: Pin<&mut SongAccess>,
    ) -> Result<(), cxx::Exception> {
        let search = !self.filter.is_empty();
        if !search && self.kind == 0 {
            return Ok(());
        }
        let mut result = Ok(());
        rows.retain(|row| {
            let Some(song) = row.song.as_ref() else {
                return false;
            };
            if result.is_err() {
                return false;
            }
            if self.kind != 0 && !self.accepts(access.metadata(song)) {
                return false;
            }
            if !search {
                return true;
            }
            match access.as_mut().matches(song) {
                Ok(found) => found,
                Err(e) => {
                    result = Err(e);
                    false
                }
            }
        });
        result
    }

    fn keys<'a>(
        &self,
        count: usize,
        refresh: bool,
        make: impl Fn(usize) -> Key<'a>,
    ) -> Vec<Key<'a>> {
        if refresh {
            (0..count).map(make).collect()
        } else {
            self.visible.iter().copied().map(make).collect()
        }
    }

    pub fn sort_rows(
        &mut self,
        rows: &[Live],
        selected: &cxx::SharedPtr<Song>,
        access: &SongAccess,
        refresh: bool,
        descending: bool,
    ) -> Result<(), String> {
        if !refresh && rows.len() != self.visible.len() {
            return Err("Song list changed during sorting".into());
        }
        let mode = self.order;
        if matches!(
            mode,
            Order::Title
                | Order::Artist
                | Order::Edition
                | Order::Genre
                | Order::Language
                | Order::Creator
        ) {
            access.set_strength().map_err(|e| e.to_string())?;
        }
        let selected = selected.as_ref();
        let mut keys = self.keys(rows.len(), refresh, |index| {
            let mut key = Key {
                index,
                selected: false,
                number: 0,
                text: &[],
            };
            let Some(song) = rows[index].song.as_ref() else {
                return key;
            };
            key.selected = selected.is_some_and(|s| std::ptr::eq(s, song));
            match mode {
                Order::Random => key.number = i64::from(access.metadata(song).random_index),
                Order::FileTime | Order::MostSung | Order::Score => (),
                #[cfg(unix)]
                Order::Path => key.text = &access.metadata(song).folder,
                #[cfg(windows)]
                Order::Path => (),
                _ => key.text = mode.tag(access.metadata(song)),
            }
            key
        });
        if matches!(mode, Order::FileTime | Order::MostSung | Order::Score) {
            for key in &mut keys {
                let value = access.number(&rows[key.index], mode);
                key.number = if mode == Order::FileTime {
                    value.map_err(|e| e.to_string())?
                } else {
                    value.unwrap_or_default()
                };
            }
            if mode == Order::FileTime {
                // Capture all timestamps before waking the asynchronous logger.
                access.log_times(rows, &keys).map_err(|e| e.to_string())?;
            }
        }
        #[cfg(windows)]
        if mode == Order::Path {
            keys.sort_by(|a, b| access.compare_paths(&rows[a.index], &rows[b.index]).cmp(&0));
        }
        self.arrange(&mut keys, descending);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browser::new_browser;
    use crate::library::empty_chart;

    #[test]
    fn chart_keys_use_collated_names_and_original_tags() {
        let mut chart = empty_chart(-17);
        chart.info.title = "The Song".into();
        chart.keys.by_title = b"Song,The\0Artist".to_vec();
        chart.keys.by_artist = b"Artist\0Song,The".to_vec();
        chart.info.edition = "Vol. 2".into();
        chart.info.genre = "Pop".into();
        chart.info.language = "Español".into();
        chart.info.creator = "Júlia".into();
        for (order, text) in [
            (Order::Title, "Song,The\0Artist"),
            (Order::Artist, "Artist\0Song,The"),
            (Order::Edition, "Vol. 2"),
            (Order::Genre, "Pop"),
            (Order::Language, "Español"),
            (Order::Creator, "Júlia"),
        ] {
            assert_eq!(order.tag(&chart), text.as_bytes());
        }
    }

    #[test]
    fn refresh_uses_scan_order_and_resort_uses_the_previous_screen_order() {
        let mut browser = new_browser(0);
        let mut numbers = [19, 3, 10, 4];
        let key = |n: &[i64; 4], i: usize| Key {
            index: i,
            selected: i == 0 || i == 1,
            number: n[i],
            text: &[],
        };
        let mut keys = browser.keys(numbers.len(), true, |i| key(&numbers, i));
        browser.arrange(&mut keys, false);
        assert_eq!(browser.visible(), [1, 3, 2, 0]);
        numbers.fill(0);
        keys = browser.keys(numbers.len(), false, |i| key(&numbers, i));
        browser.arrange(&mut keys, true);
        assert_eq!(browser.visible(), [0, 2, 3, 1]);
        assert_eq!(browser.target(), 0);
        keys = browser.keys(2, true, |i| key(&numbers, i));
        browser.arrange(&mut keys, false);
        assert_eq!(browser.visible(), [0, 1]);
        keys = browser.keys(0, true, |i| key(&numbers, i));
        browser.arrange(&mut keys, false);
        assert!(browser.visible().is_empty());
        assert_eq!(browser.target(), 0);
    }
}
