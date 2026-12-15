//! Construct each display theme in native resource order. The empty image
//! allocates a texture ID without queuing a file, as on the singing screen.
use super::{Text, ffi::*};
use std::pin::Pin;

pub(crate) fn load_label(
    painter: &Painter,
    file: &str,
    factor: f32,
) -> Result<Label, cxx::Exception> {
    let mut text = super::text(painter.style(file)?, factor);
    Ok(Label {
        dimensions: *text.area(),
        text,
        size: TextSize::default(),
    })
}

impl Painter {
    pub(crate) fn caption(
        &self,
        name: &str,
        comment: &str,
    ) -> Result<crate::menu::ffi::Caption, cxx::Exception> {
        Ok(crate::menu::ffi::Caption {
            name: self.translate(name)?,
            comment: self.translate(comment)?,
        })
    }

    pub(crate) fn themed(&self, file: &str) -> Result<Label, cxx::Exception> {
        load_label(self, file, self.text_lod()?)
    }
}

impl Text {
    pub fn prepare_string(
        &mut self,
        painter: &Painter,
        text: &cxx::CxxString,
    ) -> Result<(), String> {
        self.prepare(painter, text.as_bytes())
    }
}

fn score_text(painter: &Painter) -> Result<Box<Text>, cxx::Exception> {
    let factor = painter.text_lod()?;
    Ok(super::text(painter.style("sing_score_text.svg")?, factor))
}

pub(super) struct SingerLabels {
    pub scores: [Box<Text>; 4],
    pub ranks: [Box<Text>; 4],
}

pub(super) fn singer_labels(painter: &Painter) -> Result<SingerLabels, cxx::Exception> {
    // All four score textures precede all four rank textures. Players
    // reuse slots in microphone order when more than four are active.
    let group = || -> Result<_, cxx::Exception> {
        Ok([
            score_text(painter)?,
            score_text(painter)?,
            score_text(painter)?,
            score_text(painter)?,
        ])
    };
    Ok(SingerLabels {
        scores: group()?,
        ranks: group()?,
    })
}

pub(crate) fn counters(painter: &Painter) -> Result<Counters, cxx::Exception> {
    Ok(Counters {
        score: score_text(painter)?,
        streak: score_text(painter)?,
    })
}

pub(crate) fn popup_text(painter: &Painter) -> Result<Box<Text>, cxx::Exception> {
    let factor = painter.text_lod()?;
    Ok(super::text(painter.style("sing_popup_text.svg")?, factor))
}

pub(crate) fn result_text(painter: &Painter) -> Result<Box<Text>, cxx::Exception> {
    Ok(super::text(painter.style("score_txt.svg")?, 1.))
}

impl Label {
    pub fn draw(
        &mut self,
        painter: &Painter,
        window: Pin<&mut Window>,
        text: &cxx::CxxString,
    ) -> Result<(), String> {
        self.draw_bytes(painter, window, text.as_bytes())
    }

    pub fn draw_bytes(
        &mut self,
        painter: &Painter,
        window: Pin<&mut Window>,
        bytes: &[u8],
    ) -> Result<(), String> {
        self.size = self.text.label(
            painter,
            window,
            bytes,
            &self.dimensions,
            painter.screen_height(),
        )?;
        Ok(())
    }

    pub fn draw_lyrics(
        &mut self,
        painter: &Painter,
        window: Pin<&mut Window>,
        track: &VocalLine,
        line: &Line,
    ) -> Result<(), String> {
        self.size = self.text.song_line(
            painter,
            window,
            track,
            line,
            &self.dimensions,
            painter.screen_height(),
        )?;
        Ok(())
    }
}

pub(crate) fn songs_theme(painter: &Painter) -> Result<SongsTheme, cxx::Exception> {
    let mut theme = SongsTheme {
        bg: painter.image("songs_bg.svg")?,
        song: painter.themed("songs_song.svg")?,
        order: painter.themed("songs_order.svg")?,
        has_hiscore: painter.themed("songs_has_hiscore.svg")?,
        hiscores: painter.themed("songs_hiscores.svg")?,
    };
    theme.order.dimensions.screen_bottom(-0.03);
    Ok(theme)
}

pub(crate) fn sing_theme(painter: &Painter) -> Result<SingTheme, cxx::Exception> {
    let mut theme = SingTheme {
        bg: painter.image("")?,
        bg_top: painter.image("sing_bg_top.svg")?,
        bg_bottom: painter.image("sing_bg_bottom.svg")?,
        lyrics_now: painter.themed("sing_lyricscurrent.svg")?,
        lyrics_next: painter.themed("sing_lyricsnext.svg")?,
        timer: painter.themed("sing_timetxt.svg")?,
        songinfo: painter.themed("sing-songinfo.svg")?,
    };
    theme
        .lyrics_now
        .text
        .highlight(&painter.style("sing_lyricshighlight.svg")?);
    Ok(theme)
}

pub(crate) fn audio_devices_theme(painter: &Painter) -> Result<AudioDevicesTheme, cxx::Exception> {
    Ok(AudioDevicesTheme {
        bg: painter.image("audiodevices_bg.svg")?,
        device: painter.themed("mainmenu_comment.svg")?,
        device_bg: painter.image("audiodevices_dev_bg.svg")?,
        comment: painter.themed("mainmenu_comment.svg")?,
        comment_bg: painter.image("mainmenu_comment_bg.svg")?,
        back_h: painter.image("")?,
    })
}

pub(super) fn intro_theme(painter: &Painter) -> Result<IntroTheme, cxx::Exception> {
    Ok(IntroTheme {
        bg: painter.image("intro_bg.svg")?,
        back_h: painter.image("mainmenu_back_highlight.svg")?,
        options: super::menu_labels(false),
        option_selected: painter.themed("mainmenu_option_selected.svg")?,
        comment: painter.themed("mainmenu_comment.svg")?,
        short_comment: painter.themed("mainmenu_short_comment.svg")?,
        notice: painter.themed("intro_webserver_notice.svg")?,
        comment_bg: painter.image("mainmenu_comment_bg.svg")?,
        short_comment_bg: painter.image("mainmenu_scomment_bg.svg")?,
    })
}

pub(crate) fn instrument_menu_theme(
    painter: &Painter,
) -> Result<InstrumentMenuTheme, cxx::Exception> {
    let mut theme = InstrumentMenuTheme {
        bg: painter.image("instrumentmenu_bg.svg")?,
        back_h: painter.image("instrumentmenu_back_highlight.svg")?,
        options: super::menu_labels(true),
        option_selected: painter.themed("instrumentmenu_option_selected.svg")?,
        comment: painter.themed("instrumentmenu_comment.svg")?,
    };
    theme.comment.text.set_align(Align::Center);
    Ok(theme)
}

pub(crate) fn playlist_screen_theme(
    painter: &Painter,
) -> Result<PlaylistScreenTheme, cxx::Exception> {
    Ok(PlaylistScreenTheme {
        bg: painter.image("songs_bg.svg")?,
        options: super::menu_labels(false),
        option_selected: painter.themed("mainmenu_option_selected.svg")?,
        comment: painter.themed("mainmenu_comment.svg")?,
        short_comment: painter.themed("mainmenu_short_comment.svg")?,
        comment_bg: painter.image("mainmenu_comment_bg.svg")?,
        short_comment_bg: painter.image("mainmenu_scomment_bg.svg")?,
    })
}
