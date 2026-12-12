# Windows song browser video delivery diagnosis

## Compared paths

The reference is the C++ data/runtime baseline named by the delivered archive:
`50fd87da1a76657cd72f07226cc802292c013a2b`. In C++,
`ScreenSongs::update` creates a `Video` only when the song has a resolved video
path and `graphic/video` is enabled. `Video` constructs `VideoFFmpeg` in its
worker and decodes through the linked libav* APIs in `game/ffmpeg.cc`; it does
not look up `ffmpeg.exe` or `ffprobe.exe` on `PATH`. It applies the song's
`videoGap` in both prepare and render. The song browser retains selected media
until the ordered music-file identity changes (or the preview-ended override
fires), so the selected song's video can intentionally lag selection.

Rust resolves automatic video media from existing song files with extensions
avi, mpg, mpeg, flv, mov, mp4, mkv, m4v, and webm; explicit metadata is also
accepted. It carries the video's path and `videoGap` into the browser background.
The app dispatches that target only if `graphic/video` is enabled. Pending song
loads and active performance targets take precedence over browser background;
the screen and loading state also affect which target wins. Rust's decoder then
spawns `ffprobe` and `ffmpeg` by those names. A failed open is converted to
`None` by the decode worker. `BackgroundVideo::is_selected()` still returns
true for that target, and `view.rs` uses it to suppress static song art when no
video texture exists. This is a credible blank-background path when the tool
lookup fails. The C++ browser also suppresses its static art when a `Video`
object exists, so decode failures can look similar in both implementations;
the key difference established here is native linked decoding versus Rust's
external executable requirement.

Timestamp/gap behavior and EOF are separate possible causes. Rust's displayed
time is transport position minus `audio/video_delay` plus the current song's
gap; `VideoFrameQueue` handles frame selection and seeks, and the worker ends a
decode stream on EOF/error. A missing file, an unrecognized automatic
extension, a disabled setting, a different active target, an unsuitable gap,
and a normal EOF therefore remain alternatives. No specific user song or
settings were available to eliminate them.

## Delivered package and provisioned files

Inspected the exact archive `out/performous-windows11-x64-daad463d.zip`.
Its README says it is a portable Windows 11 x64 package, source commit
`daad463d6bcd5ad227846c0361ed6e3e0cef3a46`, data baseline C++
`50fd87da1a76657cd72f07226cc802292c013a2b`. The archive contains only its
README, license, executable, and `data/`; it contains no DLLs, `ffmpeg.exe`,
`ffprobe.exe`, or FFmpeg runtime DLLs (`avcodec`, `avformat`, `swscale`, or
`swresample`). The README documents no external video-tool prerequisite.

The exact pre-provisioned tree `/tmp/performous-mise/windows-x64-gcc16-deps`
does contain FFmpeg 9.1 headers, import/static libraries, and runtime DLLs:
`mingw64/bin/avcodec-63.dll`, `avformat-63.dll`, `swscale-10.dll`, and
`swresample-7.dll`, plus corresponding `.dll.a` libraries and headers. The
existing `build/windows-x64-linux-install` also has those DLLs. Neither this
tree nor `build/windows-x64-linux{,-install}` has `ffmpeg.exe` or
`ffprobe.exe`. The dependency extractor in `win32/mingw64/linux-deps.py`
explicitly extracts only `.dll` files from package `bin/`, not `.exe` files.
The exact delivered zip contains no FFmpeg DLLs either.

This gives a cached-input direction for library-backed video: the FFmpeg
development/runtime files are already provisioned, so a native library adapter
and package runtime imports could use them without obtaining new binaries.
That is not a ready-made safe Rust API: FFmpeg is a C API, so this direction
needs a small audited safe boundary (or an explicitly accepted safe wrapper
crate) and packaging changes. The current external-tool implementation cannot
work from the delivered package alone. No downloads, installs, Windows runtime
claims, or production changes were made here.

## Executable red check

`probe_missing_video_tools.rs` includes and executes the current production
`rust/src/video.rs` module. It creates a placeholder clip and calls the real
`VideoDecoder::open`, which exercises production PATH lookup. The environment
has no `ffprobe` or `ffmpeg` on PATH. With the provisioned Rust environment:

```sh
source /tmp/performous-rust/verify-env
rustc --edition=2024 -Awarnings \
  testing/desktop-parity/videos/probe_missing_video_tools.rs \
  -o /tmp/probe-missing-video-tools
/tmp/probe-missing-video-tools
```

Observed output:

```text
EXPECTED RED: production VideoDecoder cannot open <temporary placeholder path>: ffprobe: No such file or directory (os error 2)
```

This check proves the decoder's current tool-resolution failure path, not video
decode on Windows and not the user's exact song path. No synthetic encoded clip
was available because neither executable is provisioned. The archive contents,
metadata/target conditions, and browser fallback were inspected separately.
