# Native desktop capture: C++ `50fd87da`

## Baseline and build

This reference was built from `/tmp/performous-cpp-50fd87da`, a source archive verified byte-for-byte against `git archive 50fd87da1a76657cd72f07226cc802292c013a2b` (965 tracked files, no missing or differing files). The build and desktop runtime are preserved in Docker container `performous-cpp-50fd87da-native`, based on `ubuntu:24.04`. The executable is `/out/build/performous` inside that container (SHA-256: `c48b970e75bff16427ad6d9bff1d8007492fe215f08e5e02743b0e0ad52c267e`).

Configure and build commands used:

```sh
cmake -S /src -B /out/build -G Ninja \
  -DCMAKE_BUILD_TYPE=Release \
  -DPERFORMOUS_WERROR=OFF \
  -DENABLE_WEBSERVER=OFF \
  -DENABLE_WEBCAM=OFF \
  -DENABLE_MIDI=OFF
ninja -C /out/build -j2 performous
```

The container has the Ubuntu 24.04 development packages for GCC, CMake/Ninja, Boost, ICU, GLibmm, SDL2, Pango/Cairo, librsvg, libxml++, FFmpeg, PortAudio, GLM, epoxy, fmt/spdlog, Aubio, BLAS, PulseAudio, Xvfb, xdotool and ImageMagick. CED and nlohmann JSON were fetched by the pinned source's CMake configuration.

## Replay and artifacts

The host copy of the replay script is `/tmp/performous-cpp-native-out/capture5.sh` (SHA-256: `59f0cbaa015b7c575509abf1e7aff5170bca96c55dc5be0aa0fa5769d972d41e`). Run the preserved capture script with:

```sh
docker exec performous-cpp-50fd87da-native /out/capture5.sh
```

The script writes raw XWD and PNG captures plus logs to `/out/captures/run-05` inside the container, mounted at `/tmp/performous-cpp-native-out/captures/run-05` on the host. It launches the default theme at 1280x720x24 on Xvfb `:77` using llvmpipe. Locale is English (`C`). Audio uses a PulseAudio null sink named `performous`; its stereo monitor is exposed via the ALSA Pulse plugin as the default duplex device. The command line assigns input channels to virtual microphones `blue,red` and stereo output. The runtime log records `default (32 in, 32 out); channels assigned: input=2, output=2`.

Settings are `/out/config/performous/config.xml` (the active saved config used for the replay, SHA-256 `2c0ecfbe9924fcc86b98e45e8fdfad3a4c7c864f86132c6f8cc52ca04db39f96`; seed file `/out/config.xml`, SHA-256 `47a7a2d70a84614696db75148fb03e89b9cd52a25727e1b0813c32201bce13d7`). They set a 1280x720 window, FPS display on, high DPI/fullscreen/video/webcam off, and SVG/text LOD 1.5. The chart is `/out/chart-duet/song.txt` (SHA-256 `039a35b7d2538148d104f681d77807832d01b3201572bde6293adb33b525d165`) with two named vocal tracks, `Lead Singer` and `Harmony Singer`; its audio is `song.wav` (SHA-256 `b86ab4834b132fda9592a33f50f47e148fb1decca6fe3d7f7861c3bfcbb59979`).

Replay order: launch and wait 2 seconds; capture intro; Return; wait 2 seconds and capture song browser; Return; wait 4 seconds and capture duet setup; Down, Right; wait 1 second and capture Normal mode; Left, Up, Return; wait 2 seconds and capture performance; Pause; wait 1 second and capture paused menu; Escape; wait 1 second and capture the resulting screen. The exact timing and environment are also recorded in `run-05/metadata.txt`.

Key PNGs are `intro.png`, `song-browser.png`, `song-setup.png`, `normal-mode.png`, `performance.png`, and `paused.png`. These are runtime evidence stored under `/tmp`; they are not checked into the repository. Startup also shows the transient “Done Loading!” notification in the intro capture. The component probes remain component evidence; this is the first captured original desktop run for these scenes.
