"""Package layout regression fixture for platform-specific desktop tools."""

import importlib.util
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch


SCRIPT = Path(__file__).with_name("desktop.py")
SPEC = importlib.util.spec_from_file_location("desktop_package", SCRIPT)
desktop = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(desktop)


class WindowsVideoToolsPackage(unittest.TestCase):
    def test_windows_package_bundles_isolated_tools_and_source_material(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            binary = root / "performous.exe"
            binary.write_bytes(b"game")
            package = root / "ffmpeg-root"
            (package / "bin").mkdir(parents=True)
            for name in ("ffmpeg.exe", "ffprobe.exe", "avcodec-63.dll", "avutil-61.dll"):
                if name.endswith(".exe"):
                    (package / "bin" / name).write_bytes(name.encode())
            licenses = package / "licenses"
            licenses.mkdir()
            (licenses / "COPYING.GPLv2").write_text("GPL text")
            sources = package / "sources"
            sources.mkdir()
            source = sources / "ffmpeg-9.1.tar.xz"
            source.write_bytes(b"corresponding source archive")
            (package / "BUILD.md").write_text("reproducible build recipe")
            destination = root / "out" / "performous"

            with patch.object(desktop.sys, "platform", "win32"):
                desktop.stage(binary, destination, package)

            self.assertTrue((destination / "performous.exe").is_file())
            self.assertTrue((destination / "tools" / "ffmpeg.exe").is_file())
            self.assertTrue((destination / "tools" / "ffprobe.exe").is_file())
            self.assertFalse((destination / "tools" / "avcodec-63.dll").exists())
            self.assertFalse((destination / "avcodec-63.dll").exists())
            self.assertTrue(
                (destination / "licenses" / "ffmpeg" / "COPYING.GPLv2").is_file()
            )
            self.assertTrue(
                (destination / "licenses" / "ffmpeg" / source.name).is_file()
            )
            self.assertTrue((destination / "licenses" / "ffmpeg" / "BUILD.md").is_file())

            without_tools = root / "out" / "without-tools"
            with patch.object(desktop.sys, "platform", "win32"):
                desktop.stage(binary, without_tools)
            self.assertTrue((without_tools / "performous.exe").is_file())
            self.assertFalse((without_tools / "tools").exists())


if __name__ == "__main__":
    unittest.main()
