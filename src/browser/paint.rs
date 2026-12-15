//! Browser media, cover carousel and foreground labels. Keep time reads
//! separate: opening a cover or uploading video can advance the audio clock.
use super::{
    Screen,
    ffi::{Carousel, Cover, Frame, Matrix, Painter},
    jukebox_title, queued_cover,
};
use std::pin::Pin;

fn preview_time(time: f64, length: f64) -> f64 {
    // The transport can report NaN while a decoder opens. Preserve the
    // comparison order even with an unknown or negative duration.
    if time < 0. {
        0.
    } else if time > length {
        length
    } else {
        time
    }
}

fn transform(cover: &Cover) -> Matrix {
    crate::display::cover_transform(cover.x, cover.y, cover.z, cover.angle)
}

fn delayed(painter: &Painter) -> Result<f64, cxx::Exception> {
    Ok(painter.output().position() - painter.video_delay()?)
}

impl Screen {
    pub fn prepare_media(&self, painter: Pin<&mut Painter>) -> Result<(), cxx::Exception> {
        let time = delayed(&painter)?;
        painter.prepare_video(time)
    }

    fn media(&self, frame: &Frame, mut painter: Pin<&mut Painter>) -> Result<(), cxx::Exception> {
        if frame.total != 0 {
            painter.as_mut().begin_media()?;
            let length = painter.output().duration();
            let time = preview_time(delayed(&painter)?, length);
            painter.as_mut().default_layer()?;
            if frame.image && !frame.video {
                let size = painter.image_size()?;
                let bg = self.backdrop(size.width, size.aspect);
                painter.as_mut().image(&bg)?;
            }
            if frame.video {
                painter.as_mut().video(time)?;
            }
            painter.as_mut().end_media();
        }
        if self.jukebox() {
            return Ok(());
        }
        painter.as_mut().ground()?;
        let mut layout = Carousel {
            current: frame.current,
            total: frame.total,
            height: frame.height,
            ..Carousel::default()
        };
        let beats = if frame.total != 0 && self.follow_beats(painter.chart()?, &mut layout) {
            layout.seconds = delayed(&painter)?;
            painter.chart()?.timeline.beats.as_slice()
        } else {
            &[]
        };
        let covers = self.carousel(layout, beats);
        for cover in &covers.entries[..covers.count] {
            painter
                .as_mut()
                .cover(cover.index, &transform(cover), cover.brightness)?;
        }
        let count = painter.as_mut().begin_queue(covers.queue_brightness)?;
        for index in (0..count).rev() {
            let item = queued_cover(index, count);
            painter.as_mut().queued(index, &transform(&item))?;
        }
        painter.end_queue();
        Ok(())
    }

    pub fn paint(&mut self, mut painter: Pin<&mut Painter>) -> Result<(), cxx::Exception> {
        let frame = painter.frame();
        let empty = frame.total == 0;
        self.media(&frame, painter.as_mut())?;
        if empty {
            self.present_empty(frame.kind);
        } else {
            self.present_song(painter.chart()?, painter.scores()?);
        }
        if self.jukebox() {
            let position = painter.output().position();
            if !empty
                && jukebox_title(
                    position,
                    painter.output().duration(),
                    frame.image || frame.video,
                )
            {
                if !painter.chart()?.cover.bytes.is_empty() {
                    painter.as_mut().jukebox_art()?;
                }
                painter.as_mut().title(self.caption())?;
            }
        } else {
            painter.as_mut().title(self.caption())?;
            let queue_empty = self.menu() == 0 && painter.queue_empty()?;
            painter.as_mut().order_label(self.order_text(
                empty,
                frame.kind,
                frame.order,
                queue_empty,
            ))?;
            if !empty {
                self.prepare_instruments(painter.chart()?, frame.height);
                painter.as_mut().instruments(self.icon_vertices())?;
            }
            painter.as_mut().high_scores(self.score_text())?;
        }
        if self.popup_open() {
            painter.popup(self.playlist_titles(), self.popup_index())?;
        }
        Ok(())
    }
}

#[test]
fn preview_clock_handles_opening_audio_and_clamps_only_the_render_time() {
    assert!(preview_time(f64::NAN, 1.).is_nan());
    assert_eq!(preview_time(2., f64::NAN), 2.);
    assert_eq!(preview_time(-0.2, -1.), 0.);
    assert_eq!(preview_time(2., -1.), -1.);
    assert_eq!(preview_time(1.2, 1.), 1.);
}
