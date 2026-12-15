//! Browser media, cover carousel and foreground labels. Keep time reads
//! separate: opening a cover or uploading video can advance the audio clock.
use super::{
    BrowserArt, Screen,
    art::Result,
    ffi::{Carousel, Cover, Frame, Host, Matrix, Painter, Window},
    jukebox_title, queued_cover,
};
use crate::{
    display::{self, ffi::Layer},
    textures::ffi::Uv,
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

fn delayed(host: &Host) -> Result<f64> {
    Ok(host.output().position() - host.video_delay()?)
}

impl Screen {
    pub fn prepare_media(
        &self,
        host: &Host,
        painter: &Painter,
        art: &mut BrowserArt,
    ) -> Result<()> {
        art.media.prepare(painter, delayed(host)?)
    }

    fn media(
        &self,
        frame: &Frame,
        host: &Host,
        painter: &Painter,
        mut window: Pin<&mut Window>,
        art: &mut BrowserArt,
    ) -> Result<()> {
        if frame.total != 0 {
            let far = display::background(host.separation()?);
            painter.transformed(
                window.as_mut(),
                Layer::Model,
                &far,
                |mut window| -> Result<()> {
                    let length = host.output().duration();
                    let time = preview_time(delayed(host)?, length);
                    painter.image_at(window.as_mut(), &art.default, &painter.area(&art.default))?;
                    if art.media.has_picture() && !art.media.has_movie() {
                        let image = &art.media.picture;
                        let area = painter.area(image);
                        let bg = self.backdrop(painter.pixel_width(image), area.aspect);
                        if bg.zoom {
                            let scale = display::scale(bg.scale, bg.scale, bg.scale);
                            painter.transformed(
                                window.as_mut(),
                                Layer::Model,
                                &scale,
                                |window| painter.image_at(window, image, &area),
                            )?;
                        } else {
                            // This path uses repeat wrapping with the existing blend mode.
                            let uv = Uv {
                                left: bg.left,
                                top: 0.,
                                right: bg.right,
                                bottom: 5.,
                            };
                            painter.paint_quad(
                                window.as_mut(),
                                image,
                                &area.quad(frame.height, uv, false, &[]),
                            )?;
                        }
                    }
                    if art.media.has_movie() {
                        art.media.draw_movie(painter, window, time)?;
                    }
                    Ok(())
                },
            )?;
        }
        if self.jukebox() {
            return Ok(());
        }
        let theme = art.theme.as_ref().ok_or("Missing browser theme")?;
        for image in [&art.ground, &theme.bg] {
            painter.image_at(window.as_mut(), image, &painter.area(image))?;
        }
        let mut layout = Carousel {
            current: frame.current,
            total: frame.total,
            height: frame.height,
            ..Carousel::default()
        };
        let beats = if frame.total != 0 && self.follow_beats(host.chart()?, &mut layout) {
            layout.seconds = delayed(host)?;
            host.chart()?.timeline.beats.as_slice()
        } else {
            &[]
        };
        let covers = self.carousel(layout, beats);
        for cover in &covers.entries[..covers.count] {
            art.covers.carousel(
                painter,
                window.as_mut(),
                host.at(cover.index)?,
                &transform(cover),
                cover.brightness,
            )?;
        }
        let playlist = host.queue().snapshot();
        let c = covers.queue_brightness;
        let tint = display::diagonal(c, c, c, 1.);
        painter.transformed(window, Layer::Color, &tint, |mut window| {
            let count = playlist.items.len();
            for (index, entry) in playlist.items.iter().enumerate().rev() {
                let item = queued_cover(index, count);
                art.covers
                    .queued(painter, window.as_mut(), &entry.song, &transform(&item))?;
            }
            Ok(())
        })
    }

    pub fn paint(
        &mut self,
        host: &Host,
        painter: &Painter,
        mut window: Pin<&mut Window>,
        art: &mut BrowserArt,
    ) -> Result<()> {
        let frame = host.frame();
        let empty = frame.total == 0;
        self.media(&frame, host, painter, window.as_mut(), art)?;
        if empty {
            self.present_empty(frame.kind);
        } else {
            self.present_song(host.chart()?, host.scores()?);
        }
        let theme = art.theme.as_mut().ok_or("Missing browser theme")?;
        if self.jukebox() {
            let position = host.output().position();
            if !empty
                && jukebox_title(
                    position,
                    host.output().duration(),
                    art.media.has_picture() || art.media.has_movie(),
                )
            {
                let cover = &host.chart()?.cover.bytes;
                if !cover.is_empty() {
                    let image = art.covers.load(painter, cover)?;
                    if !painter.empty_image(image) {
                        let mut area = painter.area(image);
                        super::jukebox_cover(&mut area, &theme.song.dimensions, frame.height);
                        painter.place_image(window.as_mut(), image, &area)?;
                    }
                }
                theme
                    .song
                    .draw_bytes(painter, window.as_mut(), self.caption())?;
            }
        } else {
            theme
                .song
                .draw_bytes(painter, window.as_mut(), self.caption())?;
            let queue_empty = self.menu() == 0 && host.queue().empty();
            theme.order.draw_bytes(
                painter,
                window.as_mut(),
                self.order_text(empty, frame.kind, frame.order, queue_empty),
            )?;
            if !empty {
                self.prepare_instruments(host.chart()?, frame.height);
                painter.triangles(window.as_mut(), &art.instruments, self.icon_vertices())?;
            }
            theme
                .hiscores
                .draw_bytes(painter, window.as_mut(), self.score_text())?;
        }
        if self.popup_open() {
            art.popup
                .titles(painter, window, self.playlist_titles(), self.popup_index())?;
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
