"""Run an opt-in packaged gameplay smoke test on the current desktop OS."""

import argparse
import array
import math
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import wave


def write_song(directory: Path) -> None:
    directory.mkdir()
    (directory / "song.txt").write_text(
        "#TITLE:Desktop Smoke\n"
        "#ARTIST:Performous\n"
        "#MP3:audio.wav\n"
        "#BPM:120\n"
        "#PREVIEWSTART:0\n"
        ": 0 8 0 Desktop\n"
        ": 8 8 4  smoke\n"
        "- 20\n"
        "* 32 12 7 Audio\n"
        ": 48 32 4  playback\n"
        "E\n",
        encoding="utf-8",
    )
    rate = 22050
    tone = array.array(
        "h",
        (
            round(2500 * math.sin(math.tau * 440 * index / rate))
            for index in range(rate)
        ),
    )
    if sys.byteorder != "little":
        tone.byteswap()
    with wave.open(str(directory / "audio.wav"), "wb") as file:
        file.setnchannels(1)
        file.setsampwidth(2)
        file.setframerate(rate)
        file.writeframes(tone.tobytes() * 12)


def run(package: Path) -> None:
    if sys.platform == "darwin":
        bundle = package / "Performous.app" / "Contents"
        binary = bundle / "MacOS" / "Performous"
        data = bundle / "Resources"
    else:
        binary = package / ("performous.exe" if sys.platform == "win32" else "performous")
        data = package / "data"

    for path in (binary, data / "config" / "schema.xml"):
        if not path.is_file():
            raise SystemExit(f"Desktop package is missing {path}")
    with tempfile.TemporaryDirectory(prefix="performous-playback-") as temp:
        state = Path(temp)
        write_song(state / "song")
        env = os.environ.copy()
        env.update(
            HOME=temp,
            USERPROFILE=temp,
            APPDATA=str(state / "appdata"),
            XDG_CONFIG_HOME=str(state / "config"),
            XDG_DATA_HOME=str(state / "data"),
        )
        # Exercise packaged asset discovery from outside the source tree.
        env.pop("PERFORMOUS_ROOT", None)
        if sys.platform == "darwin":
            config = state / "Library" / "Preferences" / "Performous"
        elif sys.platform == "win32":
            config = state / "appdata" / "performous"
        else:
            config = state / "config" / "performous"
        config.mkdir(parents=True)
        (config / "config.xml").write_text(
            '<performous><entry name="audio/devices" type="string_list">'
            '<stringvalue>out=2</stringvalue></entry></performous>',
            encoding="utf-8",
        )
        subprocess.run(
            [str(binary), "--desktop-smoke", str(state / "song")],
            cwd=state,
            env=env,
            timeout=45,
            check=True,
        )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("package", type=lambda value: Path(value).resolve())
    run(parser.parse_args().package)
