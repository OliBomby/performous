"""Stage the Rust executable and desktop assets for the current host."""

import argparse
from pathlib import Path
import plistlib
import shutil
import sys


def stage(binary: Path, destination: Path) -> None:
    root = Path(__file__).resolve().parents[2]
    destination.mkdir(parents=True, exist_ok=True)
    if sys.platform == "darwin":
        bundle = destination / "Performous.app" / "Contents"
        executable = bundle / "MacOS" / "Performous"
        assets = bundle / "Resources"
        executable.parent.mkdir(parents=True, exist_ok=True)
        with (bundle / "Info.plist").open("wb") as file:
            plistlib.dump(
                {
                    "CFBundleExecutable": executable.name,
                    "CFBundleIdentifier": "org.performous.Performous",
                    "CFBundleName": "Performous",
                    "CFBundlePackageType": "APPL",
                    "NSHighResolutionCapable": True,
                    "NSCameraUsageDescription": (
                        "Performous can display your camera during a performance."
                    ),
                    "NSMicrophoneUsageDescription": (
                        "Performous listens to your microphone to score singing and tune your voice."
                    ),
                },
                file,
            )
    else:
        executable = destination / ("performous.exe" if sys.platform == "win32" else "performous")
        assets = destination / "data"

    shutil.copy2(binary, executable)
    shutil.copytree(
        root / "data",
        assets,
        dirs_exist_ok=True,
        ignore=shutil.ignore_patterns("www", "CMakeLists.txt"),
    )
    shutil.copy2(root / "LICENSE.md", destination / "LICENSE.md")

    notices = destination / "licenses"
    skrifa_notices = notices / "skrifa"
    skrifa_notices.mkdir(parents=True, exist_ok=True)
    for license_name in ("LICENSE-MIT", "LICENSE-APACHE"):
        shutil.copy2(
            root / "rust/vendor/skrifa" / license_name,
            skrifa_notices / license_name,
        )
    shutil.copy2(
        root / "rust/src/desktop/render/TITLE_EMBOLDEN_PROVENANCE.md",
        notices / "TITLE_EMBOLDEN_PROVENANCE.md",
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executable", type=Path)
    parser.add_argument("destination", type=Path)
    parser.add_argument("--archive", action="store_true")
    arguments = parser.parse_args()
    stage(arguments.executable, arguments.destination)

    if arguments.archive:
        shutil.make_archive(
            str(arguments.destination),
            "zip" if sys.platform == "win32" else "gztar",
            root_dir=arguments.destination.parent,
            base_dir=arguments.destination.name,
        )
