//! Safe, cross-platform audio playback, decoding, capture, and pitch analysis.
//!
//! Decoding uses Symphonia and device access uses CPAL. Encoded stems are
//! decoded before playback and mixed by one output callback, giving them a
//! common seek position and audio clock.

mod analyzer;
mod clock;
mod decode;
mod device;
pub mod pitch;
#[doc(hidden)]
pub mod preview_ring;
mod synth;

pub use analyzer::{Analyzer, Tone};
pub use clock::AudioClock;
pub use decode::{DecodeError, DecodedAudio, decode_file, decode_file_with_normalization};
#[doc(hidden)]
pub use decode::{
    MIX_RATE, compressed_preview_duration, decode_gapless_preview_reference,
    pcm_s16le_wav_duration, stream_pcm_preview,
};
pub use device::{AudioDeviceInfo, AudioEngine, AudioError, AudioFrame, Microphone};
pub use pitch::{PitchFrame, PitchTracker};

/// A named, independently adjustable music stem.
#[derive(Clone, Debug)]
pub struct Stem {
    pub name: String,
    pub audio: DecodedAudio,
}
