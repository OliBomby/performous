//! Vocal views keep their own lyric cursors in track selection order.
use super::{
    ffi::{Line, SingerPosition, SingerView, VocalScene, Window},
    singer_position, skip_to,
};
use crate::{charts::ffi::SungNote, graph::Lyrics};
use std::pin::Pin;

struct Singer {
    view: cxx::UniquePtr<SingerView>,
    lyrics: Lyrics,
}

#[derive(Default)]
pub struct VocalViews(Vec<Singer>);

pub fn vocal_views() -> Box<VocalViews> {
    Box::default()
}

impl VocalScene {
    fn lines<'a>(
        &self,
        lyrics: &'a mut Lyrics,
        notes: &[SungNote],
        position: SingerPosition,
    ) -> &'a [Line] {
        // Pausing hides the text without advancing the cursor, even when
        // the instrument menu changes playback state during this frame.
        if self.paused {
            return &[];
        }
        lyrics.prepare_lines(notes, self.time, position, self.karaoke, self.progressive);
        lyrics.visible()
    }
}

impl VocalViews {
    pub fn add(&mut self, view: cxx::UniquePtr<SingerView>) {
        if !view.is_null() {
            self.0.push(Singer {
                view,
                lyrics: Lyrics::default(),
            });
        }
    }

    pub fn empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    pub fn reset(&mut self) {
        for singer in &mut self.0 {
            singer.lyrics.reset();
        }
    }

    pub fn skip(&self, time: f64) -> f64 {
        skip_to(
            time,
            self.0
                .iter()
                .map(|singer| singer.lyrics.next_begin(&singer.view.part().notes)),
        )
    }

    pub fn draw(
        &mut self,
        mut window: Pin<&mut Window>,
        scene: VocalScene,
    ) -> Result<(), cxx::Exception> {
        let count = self.0.len();
        for (index, Singer { view, lyrics }) in self.0.iter_mut().enumerate() {
            let position = singer_position(index, count, scene.instruments);
            if scene.karaoke == 0 {
                view.pin_mut()
                    .staff(window.as_mut(), scene.time, position)?;
            }
            for line in scene.lines(lyrics, &view.part().notes, position) {
                view.pin_mut().lyric(window.as_mut(), line)?;
            }
            if scene.karaoke == 0 {
                view.pin_mut().score(window.as_mut(), position)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::charts::ffi::SungNote;
    #[test]
    fn paused_singers_keep_the_next_phrase_for_skip_and_resume() {
        let mut scene = VocalScene {
            time: 3.,
            paused: true,
            instruments: false,
            karaoke: 0,
            progressive: false,
        };
        let mut lyrics = Lyrics::default();
        let notes = [
            SungNote {
                begin: 4.,
                end: 5.,
                kind: b':',
                ..Default::default()
            },
            SungNote {
                kind: b'-',
                ..Default::default()
            },
            SungNote {
                begin: 11.,
                end: 12.,
                kind: b':',
                ..Default::default()
            },
        ];
        let pos = SingerPosition::Full;
        assert!(scene.lines(&mut lyrics, &notes, pos).is_empty());
        assert_eq!(lyrics.next_begin(&notes), 4.);
        scene.paused = false;
        assert_eq!(scene.lines(&mut lyrics, &notes, pos).len(), 1);
        assert_eq!(lyrics.next_begin(&notes), 11.);
        scene.time = 10.;
        scene.paused = true;
        assert!(scene.lines(&mut lyrics, &notes, pos).is_empty());
        assert_eq!(lyrics.next_begin(&notes), 11.);
        scene.paused = false;
        scene.karaoke = 2;
        assert_eq!(scene.lines(&mut lyrics, &notes, pos)[0].start, 2);
        lyrics.reset();
        assert_eq!(lyrics.next_begin(&notes), 4.);
    }
}
