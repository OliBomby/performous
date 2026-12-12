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

Build on Ubuntu with the MinGW-w64 cross compiler, binutils, and GNU make:

```sh
sudo apt-get install gcc-mingw-w64-x86-64-posix binutils-mingw-w64-x86-64 make
python3 rust/package/build_ffmpeg_windows.py /path/to/ffmpeg-root
```

The build script verifies the source SHA-256 before extraction or execution.
It records the compiler, binutils, configure command, and source/license hashes
in `BUILD.md`, preserves the source archive and GPLv2 license, and checks that
the executables only import Windows system DLLs. The same script runs in the
Ubuntu companion job in `rust-desktop.yml`.

FFmpeg 9.1 calls the GPLv3 switch `--enable-version3` (default: disabled), so
the recipe explicitly uses `--disable-version3` for GPLv2-only licensing.
`--disable-x86asm` avoids a NASM build dependency and retains the C
implementations. Do not add external codec libraries: FFmpeg's native decoders
remain enabled without extra codec DLL dependencies and their separate
source/license obligations. `--extra-ldflags=-static` statically links the
MinGW runtime so GCC's POSIX runtime does not add `libwinpthread-1.dll` as a
non-Windows dependency.

Package with:

```sh
python rust/package/desktop.py rust/target/release/performous.exe out/performous \
  --ffmpeg-root /path/to/ffmpeg-root --archive
```
