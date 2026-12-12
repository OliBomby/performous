# Gameplay audio lead-in source probe

Run `python3 testing/desktop-parity/audio/characterize-gameplay-lead-in.py`.
It compiles the pinned C++ `Music::seek` and callback cursor step with the
production Rust `playback_start` helper. The C++ callback is specified to
write silence for negative positions by `AudioBuffer::read`; it begins reading
song samples when the cursor reaches zero. It checks gameplay requests at -1
and -5 seconds over elapsed time, plus a positive preview replacement while
the previous stream has a different position. The Rust probe reproduces
`Transport::poll`'s launch condition after decode completes and fails on an
activation mismatch.

The original Rust characterization found that gameplay kept returning the
negative requested start after decode, so the activation gate never passed.
The current probe is green: normal gameplay follows the signed transport clock
through zero, while previews still use their stored positive offset instead
of the old stream position. The PCM streaming preview path remains separate.
This is not a Windows or actual-device audio runtime observation.

The exact C++ source hashes are embedded in the script and were checked
against parity-contract baseline `50fd87da1a76657cd72f07226cc802292c013a2b`.
