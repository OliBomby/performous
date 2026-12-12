#!/usr/bin/env python3
"""Build the isolated, source-offered FFmpeg Windows command-line tools."""

import argparse
import hashlib
import os
from pathlib import Path
import re
import shutil
import subprocess
import tarfile
import tempfile
from urllib.request import urlopen


VERSION = "9.1"
SOURCE_URL = f"https://ffmpeg.org/releases/ffmpeg-{VERSION}.tar.xz"
SOURCE_SHA256 = "1a4d394ae63d190a526cd052eb4415c156b5c5e2df37efab41a7de0b8fde2433"
LICENSE_SHA256 = "8177f97513213526df2cf6184d8ff986c675afb514d4e68a404010521b880643"
WINDOWS_SYSTEM_DLLS = {
    "avicap32.dll",
    "bcrypt.dll",
    "gdi32.dll",
    "kernel32.dll",
    "msvcrt.dll",
    "ole32.dll",
    "oleaut32.dll",
    "shell32.dll",
    "shlwapi.dll",
    "user32.dll",
    "ws2_32.dll",
}
CONFIGURE = (
    "--target-os=mingw32",
    "--arch=x86_64",
    "--enable-gpl",
    "--disable-version3",
    "--disable-autodetect",
    "--disable-shared",
    "--enable-static",
    "--extra-ldflags=-static",
    "--disable-doc",
    "--disable-debug",
    "--disable-ffplay",
    "--enable-ffmpeg",
    "--enable-ffprobe",
    "--disable-x86asm",
)


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as source:
        for chunk in iter(lambda: source.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def run(
    command: list[str],
    cwd: Path,
    *,
    env: dict[str, str] | None = None,
    capture: bool = True,
) -> str:
    result = subprocess.run(
        command,
        cwd=cwd,
        env=env,
        check=True,
        stdout=subprocess.PIPE if capture else None,
        stderr=subprocess.STDOUT if capture else None,
        text=True,
    )
    return result.stdout.strip() if capture else ""


def download_source(destination: Path) -> None:
    with urlopen(SOURCE_URL, timeout=60) as response, destination.open("wb") as target:
        shutil.copyfileobj(response, target)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path, help="directory to create as ffmpeg-root")
    parser.add_argument(
        "--source-archive",
        type=Path,
        help="use a local copy of the exact upstream archive instead of downloading it",
    )
    parser.add_argument(
        "--cross-prefix",
        default=os.environ.get("FFMPEG_CROSS_PREFIX", "x86_64-w64-mingw32-"),
        help="MinGW-w64 cross-tool prefix (default: %(default)s)",
    )
    parser.add_argument("--jobs", type=int, default=2)
    arguments = parser.parse_args()

    output = arguments.output.resolve()
    if output.exists():
        raise SystemExit(f"output already exists: {output}")
    if arguments.jobs < 1:
        raise SystemExit("--jobs must be positive")

    cross_prefix = arguments.cross_prefix
    cc = shutil.which(f"{cross_prefix}gcc-posix") or shutil.which(f"{cross_prefix}gcc")
    objdump = shutil.which(f"{cross_prefix}objdump")
    make = shutil.which("make")
    if not cc or not objdump or not make:
        raise SystemExit(
            "MinGW-w64 GCC, objdump, and GNU make are required; "
            "install gcc-mingw-w64-x86-64-posix, binutils-mingw-w64-x86-64, and make"
        )

    output.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="ffmpeg-windows-", dir=output.parent) as temp:
        work = Path(temp)
        archive = work / f"ffmpeg-{VERSION}.tar.xz"
        if arguments.source_archive:
            shutil.copyfile(arguments.source_archive, archive)
        else:
            download_source(archive)
        if sha256(archive) != SOURCE_SHA256:
            raise SystemExit("FFmpeg source archive SHA-256 mismatch")

        with tarfile.open(archive, "r:xz") as source:
            source.extractall(work, filter="data")
        source_root = work / f"ffmpeg-{VERSION}"
        if not source_root.is_dir():
            raise SystemExit(f"source archive did not contain ffmpeg-{VERSION}/")

        license_file = source_root / "COPYING.GPLv2"
        if sha256(license_file) != LICENSE_SHA256:
            raise SystemExit("FFmpeg COPYING.GPLv2 SHA-256 mismatch")

        compiler_version = run([cc, "--version"], source_root).splitlines()[0]
        target = run([cc, "-dumpmachine"], source_root).splitlines()[0]
        if target != "x86_64-w64-mingw32":
            raise SystemExit(f"unexpected cross-compiler target: {target}")
        objdump_version = run([objdump, "--version"], source_root).splitlines()[0]
        make_version = run([make, "--version"], source_root).splitlines()[0]

        install = work / "install"
        configure = [
            str(source_root / "configure"),
            f"--prefix={install}",
            f"--cross-prefix={cross_prefix}",
            f"--cc={cc}",
            *CONFIGURE,
        ]
        run(configure, source_root, capture=False)
        run([make, f"-j{arguments.jobs}"], source_root, capture=False)
        run([make, "install"], source_root, capture=False)

        binaries = install / "bin"
        for name in ("ffmpeg.exe", "ffprobe.exe"):
            binary = binaries / name
            if not binary.is_file():
                raise SystemExit(f"FFmpeg install did not produce {binary.name}")
            imports = run([objdump, "-p", str(binary)], source_root)
            dlls = {
                match.group(1).lower()
                for match in re.finditer(r"^\s*DLL Name:\s*(\S+)", imports, re.MULTILINE)
            }
            unexpected = sorted(dlls - WINDOWS_SYSTEM_DLLS)
            if unexpected:
                raise SystemExit(f"{name} imports non-system DLLs: {', '.join(unexpected)}")

        output.mkdir()
        (output / "bin").mkdir()
        (output / "licenses").mkdir()
        (output / "sources").mkdir()
        for name in ("ffmpeg.exe", "ffprobe.exe"):
            shutil.copy2(binaries / name, output / "bin" / name)
        shutil.copy2(license_file, output / "licenses" / "COPYING.GPLv2")
        shutil.copy2(archive, output / "sources" / archive.name)
        configure_record = [
            "./configure",
            "--prefix=/path/to/install",
            f"--cross-prefix={cross_prefix}",
            f"--cc={Path(cc).name}",
            *CONFIGURE,
        ]
        continuation = " " + "\\" + "\n  "
        configure_text = continuation.join(configure_record)
        build_record = f"""# FFmpeg {VERSION} Windows CLI build record

## Inputs

- Upstream source: {SOURCE_URL}
- Source SHA-256: `{SOURCE_SHA256}`
- License: upstream `COPYING.GPLv2`, SHA-256 `{LICENSE_SHA256}`
- Configure command:

```sh
{configure_text}
make -j{arguments.jobs}
make install
```

## Toolchain

- Target: `{target}`
- Compiler: `{compiler_version}`
- Binutils: `{objdump_version}`
- Make: `{make_version}`

## Verification

The two executables were checked with MinGW `objdump -p`; all imported DLLs
were Windows system DLLs. FFmpeg was configured with GPLv2-only licensing,
without optional external libraries, shared libraries, FFplay, or x86 assembly.

"""
        (output / "BUILD.md").write_text(build_record)
        for name in ("ffmpeg.exe", "ffprobe.exe", "COPYING.GPLv2", archive.name):
            path = next(output.rglob(name))
            print(f"{sha256(path)}  {path.relative_to(output)}")


if __name__ == "__main__":
    main()
