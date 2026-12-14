//! Each load uses a fresh source. Only the chart survives the gap between
//! reading metadata in the library and installing the notes on the stage.
use super::{
    ffi::{Adjustment, Chart, ChartText, Format, LoadStatus, ParseReport, Source},
    native_path,
};
use crate::{charts, midi};

fn message(error: impl std::fmt::Display) -> String {
    error.to_string()
}

impl Chart {
    pub fn read_source(&mut self, host: &ChartText, filename: &[u8]) -> Result<Source, String> {
        let bytes = charts::read_chart(filename)?;
        let text = host.decode(&bytes, filename).map_err(message)?;
        let format = self.detect(&bytes, &text)?;
        // XML declares its own encoding. Preserve the original bytes until
        // we have inspected the declaration, including on the notes pass.
        let bytes = if format == Format::Xml {
            bytes
        } else {
            text.into_bytes()
        };
        Ok(Source { format, bytes })
    }

    pub fn parse_song(
        &mut self,
        host: &ChartText,
        root: &[u8],
        format: Format,
        bytes: &[u8],
        report: &mut ParseReport,
    ) -> Result<(), String> {
        *report = ParseReport::default();
        self.parse_pass(host, root, format, bytes, report)
            .map_err(|why| {
                if report.warn {
                    why
                } else {
                    format!("Caught exception={why}")
                }
            })
    }

    fn parse_pass(
        &mut self,
        host: &ChartText,
        root: &[u8],
        format: Format,
        bytes: &[u8],
        report: &mut ParseReport,
    ) -> Result<(), String> {
        let full = self.status == LoadStatus::Header;
        let encoding = if format == Format::Xml {
            charts::xml_encoding(bytes)
        } else {
            String::new()
        };
        let converted;
        let text = if encoding.is_empty() {
            std::str::from_utf8(bytes).map_err(message)?
        } else {
            converted = host.transcode(bytes, &encoding).map_err(message)?;
            &converted
        };
        if full && format != Format::Txt {
            report.files = self.discover_media(root).map_err(message)?;
            self.timeline.prepare_tempos()?;
        }
        match format {
            Format::Txt => self.txt_pass(text, root, host.turkic().map_err(message)?, report)?,
            Format::Sm => self.read_sm(text, root, &mut report.line)?,
            Format::Xml if full => self.read_xml_notes(text, &mut report.changes)?,
            Format::Xml => self.read_xml_header(text, &host.together().map_err(message)?)?,
            Format::Ini if full => self.midi_pass(host, report)?,
            Format::Ini => self.read_ini(text, root, &mut report.line)?,
            _ => return Err("Does not look like a song file (wrong header)".into()),
        }
        if !full {
            report.files = self.discover_media(root).map_err(message)?;
            if !self.midi.bytes.is_empty() {
                report.bpm = midi::read_header(self)?;
                report.read_midi = true;
            }
            self.finish_header();
        }
        Ok(())
    }

    fn txt_pass(
        &mut self,
        text: &str,
        root: &[u8],
        turkic: bool,
        report: &mut ParseReport,
    ) -> Result<(), String> {
        // TXT repeats the header to recover the original BPM, GAP and
        // relative timing. Reusing the normalized timeline would shift it.
        let meta = self
            .read_txt_header(text, root, &mut report.line, turkic)
            .inspect_err(|why| match why.as_str() {
                "Required header fields missing" => {
                    report.line = 0;
                    report.warn = true;
                }
                "Invalid txt format, should be #key:value" => report.warn = true,
                _ => {}
            })?;
        if self.status != LoadStatus::Header {
            if !native_path(self.music.backing_audio())
                .and_then(|path| path.try_exists())
                .map_err(message)?
            {
                self.status = LoadStatus::ParserError;
                report.audio_missing = true;
                report.audio_path = self.music.backing_audio().to_vec();
            }
            if meta.bpm != 0. {
                self.timeline.initial_bpm(meta.bpm, meta.gap)?;
            }
            return Ok(());
        }
        report.files = self.discover_media(root).map_err(message)?;
        let mut lyrics = self
            .read_txt_notes(text, &meta, &mut report.line)
            .inspect_err(|_| report.warn = true)?;
        report.short_notes = std::mem::take(&mut lyrics.short_notes);
        report.warnings = std::mem::take(&mut lyrics.warnings);
        report.skipped_breaks = lyrics.skipped_breaks;
        report.overlaps = lyrics.overlaps;
        self.install_lyrics(lyrics, &mut report.changes)?;
        Ok(())
    }

    fn midi_pass(&mut self, host: &ChartText, report: &mut ParseReport) -> Result<(), String> {
        let mut notes = midi::read_notes(self)?;
        for track in &notes.file.tracks {
            let text = track
                .lyrics
                .iter()
                .map(|line| host.decode(&line.text, &[]))
                .collect::<Result<Vec<_>, _>>()
                .map_err(message)?;
            let mut voice = notes
                .file
                .voice(track, text, self.info.start)
                .inspect_err(|_| report.warn = true)?;
            let mut vocal = charts::vocal_part(&track.name, &track.name);
            let summary = vocal
                .import_voice(&mut voice, &self.timeline.tempos)
                .inspect_err(|_| report.warn = true)?;
            if summary.shift != 0. || !summary.corrections.is_empty() {
                report.changes.push(Adjustment {
                    summary,
                    low: voice.low,
                });
            }
            self.vocals.insert(vocal);
        }
        report.reversed = notes.finish_instruments(self);
        for section in notes.file.sections {
            let name = host
                .section_title(&section.name)
                .map_err(message)?
                .replace('_', " ");
            self.timeline.sections.push(charts::ffi::Section {
                begin: section.begin,
                name,
            });
        }
        self.status = LoadStatus::Full;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::empty_chart;

    #[test]
    fn txt_errors_distinguish_missing_fields_from_malformed_headers() {
        let mut chart = empty_chart(0);
        let mut report = ParseReport::default();
        let err = chart
            .txt_pass("#TITLE:Missing artist\n#BPM:120\n", b"", false, &mut report)
            .unwrap_err();
        assert_eq!(err, "Required header fields missing");
        assert!(report.warn);
        assert_eq!(report.line, 0);
        let mut report = ParseReport::default();
        let err = chart
            .txt_pass("#TITLE:Song\n#ARTIST\n", b"", false, &mut report)
            .unwrap_err();
        assert_eq!(err, "Invalid txt format, should be #key:value");
        assert!(report.warn);
        assert_eq!(report.line, 2);
    }
}
