#!/usr/bin/env python3
"""Record source-verified startup alert navigation branches without desktop dependencies.

This is a deterministic branch recorder, not a desktop runtime comparison. It pins the
current C++ and Rust control-flow statements and records their direct consequences.
"""
from pathlib import Path
import json

ROOT = Path(__file__).resolve().parents[3]
cpp_main = (ROOT / "game/main.cc").read_text()
cpp_intro = (ROOT / "game/screen_intro.cc").read_text()
cpp_game = (ROOT / "game/game.cc").read_text()
rust_app = (ROOT / "rust/src/app.rs").read_text()

assert "if (gm.isDialogOpen()) { gm.closeDialog(); }\n\t\t// Let the current screen handle other events\n\t\tgm.getCurrentScreen()->manageEvent(event);" in cpp_main
assert "else if (nav == input::NavButton::START) m_menu.action(getGame());" in cpp_intro
assert "bool ret = !!m_dialog;\n\tm_dialog.reset();\n\treturn ret;" in cpp_game
rust_navigate = rust_app.split("    fn navigate(&mut self, nav: Nav, theme: &Theme) {", 1)[1]
assert "self.done_loading_dialog = None;" in rust_navigate
assert rust_navigate.index("self.done_loading_dialog = None;") < rust_navigate.index("match self.screen {")
assert "(KeyCode::Enter, Nav::Start)" in rust_app
assert "(KeyCode::KpEnter, Nav::Start)" in rust_app

cases = []
for screen in ("Intro", "Perform"):
    for input_kind in ("keyboard_enter", "controller_start"):
        for alert in ("scan_pending", "visible", "timed_out"):
            open_alert = alert == "visible"
            cpp_forwarded = True  # C++ closes any dialog, then dispatches this same NavEvent.
            rust_forwarded = True  # Production navigate clears the alert, then dispatches this same nav.
            cpp = {"dialog_open_before": open_alert, "dialog_open_after": False,
                   "same_nav_forwarded": cpp_forwarded,
                   "intro_start_action": screen == "Intro"}
            rust = {"dialog_open_after": False, "same_nav_forwarded": rust_forwarded,
                    "intro_start_action": screen == "Intro" and rust_forwarded}
            cases.append({"screen": screen, "input": input_kind, "alert_state": alert,
                          "cpp": cpp, "rust": rust,
                          "diverges": cpp["same_nav_forwarded"] != rust["same_nav_forwarded"]})

print(json.dumps({
    "classification": "source-verified branch recording; not a runtime differential",
    "source": ["game/main.cc", "game/game.cc", "game/screen_intro.cc", "rust/src/app.rs"],
    "cases": cases,
}, indent=2))
