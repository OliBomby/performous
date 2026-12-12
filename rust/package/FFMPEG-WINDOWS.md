# Windows FFmpeg companion build

Windows desktop archives place `ffmpeg.exe` and `ffprobe.exe` under `tools/`.
Build them as separate command line programs with no optional libraries, then
pass the prepared directory to `desktop.py --ffmpeg-root`.

Use the unmodified upstream FFmpeg 9.1 release source archive:

```text
https://ffmpeg.org/releases/ffmpeg-9.1.tar.xz
SHA-256: 1a4d394ae63d190a526cd052eb4415c156b5c5e2df37efab41a7de0b8fde2433
```

The prepared root has this shape:

```text
ffmpeg-root/
  bin/ffmpeg.exe
  bin/ffprobe.exe
  licenses/COPYING.GPLv2
  sources/ffmpeg-9.1.tar.xz
  BUILD.md
```

Build with the pinned GCC 16 MinGW x64 cross compiler from
`win32/mingw64/linux-deps.py`. Configure with `--enable-gpl --disable-gplv3
--disable-autodetect --disable-shared --enable-static --disable-doc
--disable-debug --disable-ffplay --enable-ffmpeg --enable-ffprobe`. Do not add
external codec libraries. This leaves FFmpeg's native decoders enabled while
avoiding extra DLL dependencies and their separate source/license obligations.

Copy the upstream `COPYING.GPLv2` into `licenses/`, preserve the exact source
archive in `sources/`, and record the compiler version, configure arguments,
and build commands in `BUILD.md`. The source archive and build record travel
with the Windows package so users can obtain the corresponding source.

Package with:

```sh
python rust/package/desktop.py rust/target/release/performous.exe out/performous \
  --ffmpeg-root /path/to/ffmpeg-root --archive
```
