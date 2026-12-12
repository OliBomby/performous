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
`win32/mingw64/linux-deps.py`. The FFmpeg 9.1 configure script calls the GPLv3
switch `--enable-version3` (default: disabled), so use `--disable-version3` to
keep the GPLv2 build. Link the MinGW runtime statically with
`--extra-ldflags=-static`; otherwise GCC's POSIX runtime adds
`libwinpthread-1.dll` as a non-Windows dependency. Configure with:

```sh
./configure \
  --target-os=mingw32 --arch=x86_64 \
  --enable-gpl --disable-version3 --disable-autodetect \
  --disable-shared --enable-static --extra-ldflags=-static \
  --disable-doc --disable-debug --disable-ffplay \
  --enable-ffmpeg --enable-ffprobe --disable-x86asm
```

`--disable-x86asm` avoids a NASM build dependency; it leaves the C
implementations enabled. Do not add external codec libraries. This leaves
FFmpeg's native decoders enabled while avoiding extra codec DLL dependencies
and their separate source/license obligations. Run `make -j2` and
`make install` after configuring.

Copy the upstream `COPYING.GPLv2` into `licenses/`, preserve the exact source
archive in `sources/`, and record the compiler version, configure arguments,
and build commands in `BUILD.md`. The source archive and build record travel
with the Windows package so users can obtain the corresponding source.

Package with:

```sh
python rust/package/desktop.py rust/target/release/performous.exe out/performous \
  --ffmpeg-root /path/to/ffmpeg-root --archive
```
