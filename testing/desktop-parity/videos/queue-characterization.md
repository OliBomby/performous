# C++ video queue characterization

`probe_cpp_try_pop.py` verifies the `game/video.cc::Video::tryPop` SHA-256 from
`source-provenance.json`, extracts that exact method body, compiles it with
typed queue/lock stubs, and executes deterministic timestamp cases. Run it from
the repository root with `python3 testing/desktop-parity/videos/probe_cpp_try_pop.py`.

Observed at baseline `50fd87da1a76657cd72f07226cc802292c013a2b`:

| Case | Result |
| --- | --- |
| Startup queue `0,.1,.2`; requests `0,.05,.1,.2,.2` | `0, none, .1, .2, none` |
| Fresh queue `0,.1,.2`; request `.2` | Delivers `.1` and leaves `.2`; discard loop tests strict `<` on the second queued timestamp, unlike the Rust decoder's `<=` pending-frame consumption |
| Backward request | Sets `m_seek_asked` and returns none; the request that detects the backward jump does not pop |
| Forward request at `readPosition + 4` | No seek |
| Fresh queue; forward request `4.01` from read position 0 | Sets seek and returns none without popping queued frames |
| Repeated request at same time | First request pops the frame; next finds an empty queue |
| Queue maximum | `m_max` is 20; `push` waits while `m_queue.size() < m_max` is false |

This is executable characterization of the source method, not an FFmpeg or
thread scheduling test. The blocked-producer statement follows directly from
the separately inspected `Video::push` wait predicate; this probe does not
schedule a blocked producer. The Rust worker instead has capacity-one request
and result channels and invokes `VideoDecoder::frame_at` serially. That decoder
returns the newest frame at or before the timestamp and restarts on backward
or greater-than-four-second-forward requests. These observations identify
different queue/scheduling designs; they do not establish an observed desktop
frame difference or a runtime differential.

`probe_cpp_try_pop.py` also compiles the production Rust `video_queue` module
and compares its output byte-for-byte with this pinned C++ probe. This validates
the Rust queue policy leaf; it does not yet validate the background worker's
prefetch, blocking, seek cancellation, or EOF scheduling.
