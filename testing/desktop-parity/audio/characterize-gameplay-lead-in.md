# Gameplay audio lead-in source probe

Run `python3 testing/desktop-parity/audio/characterize-gameplay-lead-in.py`.
It compiles the pinned C++ `Music::seek` and callback cursor step with the
production Rust `playback_start` helper. The C++ callback is specified to
write silence for negative positions by `AudioBuffer::read`; it begins reading
song samples when the cursor reaches zero. The Rust probe reproduces
`Transport::poll`'s negative-position launch condition after decode completes.

The probe reports a source-level difference: a gameplay request at -5 seconds
keeps returning -5 from `playback_start` even as the transport clock advances
through zero, so the `position >= 0` launch gate never passes. A positive
generic preview start passes that gate; the PCM streaming preview path is a
separate queue and callback path. This is not a Windows or actual-device audio
runtime observation.

The exact C++ source hashes are embedded in the script and were checked
against parity-contract baseline `50fd87da1a76657cd72f07226cc802292c013a2b`.
