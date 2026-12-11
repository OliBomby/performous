/// Whether an idle song browser should move to the next song.
///
/// `preview_finished_or_stopped` follows the audio transport's playing and
/// finite-preview EOF state, including C++'s strict one-second and 35-second
/// timer boundaries.
pub(crate) fn should_advance_song(
    idle_seconds: f64,
    paused: bool,
    jukebox: bool,
    preview_finished_or_stopped: bool,
) -> bool {
    !paused
        && idle_seconds > 1.0
        && (preview_finished_or_stopped || (!jukebox && idle_seconds > 35.0))
}
