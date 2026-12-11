# Video frame timing characterization

Run `python3 testing/desktop-parity/videos/probe_frame_policy.py` to compile the
isolated C++ queue/render policy recorder, retains the historical Rust picture
policy trace, and compares current production Rust alpha and queue leaves. The
C++ source files are SHA-256 pinned to baseline
`50fd87da1a76657cd72f07226cc802292c013a2b`. The fixture specifies an irregular
frame cadence, a late frame after a decode gap, and a 100ms configured video gap.

This is source-derived executable policy evidence. The C++ recorder transcribes
`Video::tryPop` and its 20-frame bound; it compiles the actual pinned
`Video::render` method and `AnimValue` implementation with a deterministic clock.
It also extracts the alpha initializer from the pinned `Video` constructor.
The source rate is 1.5/s; an earlier recorder incorrectly modeled it as 1/s,
and the expected C++ trace was corrected to match the source. The historical
Rust recorder preserves the pre-alpha `BackgroundVideo` one-slot result path
and 400ms `picture()` predicate; it is not a trace of the current worker. The
script also compares eight current production `VideoAlpha::step` outputs with
the pinned C++ alpha samples, and runs `probe_cpp_try_pop.py` to compare the
production Rust `video_queue` with the pinned C++ queue method. These checks do
not execute the graphics worker or `VideoDecoder`. No decode latency or desktop
pixels are measured. The retained trace is characterization evidence, not a
parity assertion.
