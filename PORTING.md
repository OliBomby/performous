# Native Rust migration

The target is a standalone Rust Performous desktop game on Linux, Windows and
macOS. The web frontend and game assets stay in place. The temporary boundary
is a Rust static library linked into the game and its test host. The original
reference is commit `d7ed6e21`. Do not remove the remaining desktop code until
the corresponding paths can be exercised in Rust.

## Acceptance

Replay the same timestamped inputs against the same song, configuration,
clock and randomness. Compare per-frame state, notifications, rendered frames
(minor antialiasing differences only), audio samples, file outputs, errors and
network responses. Compare release builds on the same hardware for frame
times and latency distributions during load, input, seek and transitions.
Exercise malformed files, cancellation, restarts and device changes under
sanitizers and with long play sessions on all three platforms. Undefined
behavior, invalid memory access and crashes are never required outcomes.

The two graph classes and the replay driver consume the instrument engines.
The two MIDI song parser paths consume the MIDI file reader. Vocal scoring
is consumed by Player and song normalization. Keep the existing GoogleTest
cases and recordings as independent inputs. Their historical wall-clock
tolerance for sustain scores is a regression check only. Passing it cannot
establish exact equivalence or certify the rest of the application.

## Building and testing this checkout

Install the native build dependencies linked in the README and a Rust toolchain
with Cargo (Rust 1.88 or newer). Use a Rust host matching the C++ architecture.
For 64-bit MinGW install the GNU target with
`rustup target add x86_64-pc-windows-gnu`. For MSVC use the MSVC Rust host.
Run from the repository root with a C++ compiler on PATH.

```sh
cargo test --locked --all-features
cargo fmt --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cmake -S . -B build -DBUILD_TESTS=ON -DCMAKE_BUILD_TYPE=Release
cmake --build build --config Release
ctest --test-dir build -C Release --output-on-failure
```

CMake invokes Cargo and links the release library into both executables.
Cargo alone builds the library and core tests. Use the existing CMake install
or packaging procedure for the desktop executable, dependencies and data.

## Migration boundaries

* Rust owns the dance, guitar, bass and drum rules, vocal scoring, animation
  interpolation, microphone FFT and pitch analysis, audio buffering and mixing
  primitives, playlist mutations, karaoke note scaling and geometry.
* Rust reads binary MIDI and handles tempo conversion, MIDI track mapping,
  note processing for UltraStar, SingStar and StepMania and parts of INI
  parsing. The C++ loaders still coordinate file discovery, metadata,
  encodings, XML traversal and construction of the shared song model.
* The remaining C++ host includes startup, input devices, screens, OpenGL,
  fonts, FFmpeg and PortAudio integration, configuration, song library,
  database, networking and the web server. The web frontend is unchanged.
* The CXX bridge includes the existing replaceable animation clock and
  opaque shared song references. Rust denies unsafe code outside the bridge
  modules. The host still needs native sanitizers. Extremely large MIDI beat
  grids are rejected before expansion to prevent unbounded memory use
  (8,388,608 beat entries, 64 MiB).
* The replay unit test uses the repository's recorded games and deterministic
  timestamps. It checks hashes of the original engine's frame-by-frame score,
  streak, longest streak and instrument meter. Run it alongside the native
  tests to exercise both the Rust rules and their callers.
