# Video frame timing characterization

Run `python3 testing/desktop-parity/videos/probe_frame_policy.py` to compile the
isolated C++ queue/render policy recorder and the current Rust picture-policy
recorder. The C++ source files are SHA-256 pinned to baseline
`50fd87da1a76657cd72f07226cc802292c013a2b`. The fixture specifies an irregular
frame cadence, a late frame after a decode gap, and a 100ms configured video gap.

This is source-derived executable policy evidence. The C++ recorder transcribes
`Video::tryPop`, its 20-frame bound, texture retention, and the linear
`AnimValue` alpha update; it does not compile `game/video.cc` or invoke FFmpeg.
The Rust recorder transcribes `BackgroundVideo`'s one-slot result path and
400ms `picture()` predicate; it does not execute the graphics worker or
`VideoDecoder`. In particular, no decode latency or desktop pixels are
measured. Expected outputs preserve the observed policy divergence. The
recording is a characterization, not a parity assertion.
