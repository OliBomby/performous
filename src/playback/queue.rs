//! The device callback polls the pending song without ever joining a decoder.
//! Loading another song on the UI thread reclaims retired and replaced readers.
use super::ffi::{Poll, Preparation};
use super::{AudioReader, Mixer, Output, Ticket, Transport, mixer, transport};

pub struct Music {
    time: Box<Transport>,
    mixer: Box<Mixer>,
    tracks: Vec<Track>,
}

struct Track {
    name: String,
    reader: Box<AudioReader>,
}

pub fn music(rate: u32, preview: bool, suppress: bool, fade: f64, start: f64) -> Box<Music> {
    let time = transport(rate, preview, suppress);
    time.seek(start);
    Box::new(Music {
        time,
        mixer: mixer(rate, fade),
        tracks: Vec::new(),
    })
}

impl Music {
    pub fn attach(&mut self, name: String, reader: Box<AudioReader>) {
        self.mixer
            .attach(&mut self.time, name.clone(), reader.samples());
        self.tracks.push(Track { name, reader });
    }
}

struct Decoders {
    ticket: Box<Ticket>,
    tracks: Vec<Track>,
}

#[derive(Default)]
pub struct Queue {
    songs: Vec<Decoders>,
    pending: Option<usize>,
}

pub fn queue() -> Box<Queue> {
    Box::default()
}

impl Queue {
    #[expect(clippy::boxed_local, reason = "CXX transfers the opaque Music by Box")]
    pub fn enqueue(&mut self, output: &Output, song: Box<Music>) {
        let Music {
            time,
            mixer,
            tracks,
        } = *song;
        let ticket = output.enqueue(time, mixer);
        self.songs.retain(|d| !d.ticket.expired());
        self.songs.push(Decoders { ticket, tracks });
        self.pending = Some(0);
    }

    /// The callback holds the host's queue lock across analysis. Resume
    /// immediately after that track, but restart at zero on a later block
    /// when a decoder has not reached the preload watermark yet.
    pub fn poll(&mut self, output: &Output, analyze: bool) -> Poll {
        let mut ready = false;
        if let Some(next) = &mut self.pending {
            let Some(song) = self.songs.last() else {
                return Poll::Idle;
            };
            while let Some(track) = song.tracks.get(*next) {
                let status = song.ticket.prepare(track.reader.samples(), &track.name);
                if status == Preparation::Waiting {
                    *next = 0;
                    break;
                }
                *next += 1;
                if analyze && status == Preparation::Analyze {
                    return Poll::Preview;
                }
            }
            ready = *next == song.tracks.len();
        }
        // Even when a new track is waiting, apply commands to the old one.
        if output.update(ready) {
            self.pending = None;
            Poll::Started
        } else {
            Poll::Idle
        }
    }

    pub fn preview_pcm(&self) -> Vec<f32> {
        let track = self
            .pending
            .and_then(|n| n.checked_sub(1))
            .and_then(|i| self.songs.last()?.tracks.get(i));
        let Some(track) = track else {
            return Vec::new();
        };
        let stream = track.reader.samples();
        let size = stream.lock().data.len() / 2;
        let mut mono = vec![0.0; size];
        stream.preview(
            &mut mono,
            crate::settings::music_volume(true) as f32 / 100.0,
        );
        mono
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::playback::output;

    #[test]
    fn only_enqueue_reclaims_displaced_and_retired_decoders() {
        let output = output();
        let mut q = queue();
        let silence = || music(48000, false, false, 0.0, 0.0);
        q.enqueue(&output, silence());
        q.enqueue(&output, silence());
        assert_eq!(q.songs.len(), 1);
        assert_eq!(q.poll(&output, true), Poll::Started);
        assert_eq!(q.poll(&output, true), Poll::Idle);
        output.music(&mut [0.0; 512]);
        assert_eq!(q.songs.len(), 1);
        q.enqueue(&output, silence());
        assert_eq!(q.songs.len(), 1);
    }
}
