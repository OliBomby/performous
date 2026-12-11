#!/usr/bin/env python3
"""Run pinned C++ Song::status and current Rust Performance::vocal_status_at."""
import hashlib
import json
import pathlib
import subprocess
import tempfile

ROOT = pathlib.Path(__file__).resolve().parents[3]
BASELINE = "50fd87da1a76657cd72f07226cc802292c013a2b"


def block(text, marker):
    start = text.index(marker)
    brace = text.index("{", start)
    depth, pos = 1, brace + 1
    while depth:
        if text[pos] == "{":
            depth += 1
        elif text[pos] == "}":
            depth -= 1
        pos += 1
    return text[start:pos]


def cpp_capture():
    rel = "game/song_playback.cc"
    source = (ROOT / rel).read_text()
    expected = json.loads((ROOT / "testing/desktop-parity/source-provenance.json").read_text())
    if hashlib.sha256((ROOT / rel).read_bytes()).hexdigest() != expected["files"][rel]:
        raise SystemExit(f"{rel} does not match pinned C++ baseline {BASELINE}")
    screen_rel = "game/screen_sing.cc"
    if hashlib.sha256((ROOT / screen_rel).read_bytes()).hexdigest() != expected["files"][screen_rel]:
        raise SystemExit(f"{screen_rel} does not match pinned C++ baseline {BASELINE}")
    method = block(source, "Song::Status Song::status(double time, ScreenSing* song) {")
    return r'''#include <algorithm>
#include <iostream>
#include <vector>
struct Note { double begin, end; };
using Notes = std::vector<Note>;
struct VocalTrack { Notes notes; };
namespace SongParserUtil { constexpr int DUET_BOTH = 2; }
struct ScreenSing {
 bool menu = false, duet = false; int selected = 0;
 struct Menu { bool open; bool isOpen() const { return open; } };
 Menu getMenu() const { return {menu}; }
 bool singingDuet() const { return duet; }
 int selectedVocalTrack() const { return selected; }
};
struct Song {
 enum class Status { NORMAL, FINISHED, INSTRUMENTAL_BREAK };
 std::vector<VocalTrack> vocalTracks;
 VocalTrack& getVocalTrack(int i) { return vocalTracks.at(i); }
 Status status(double, ScreenSing*);
};
''' + method + r'''
static const char* name(Song::Status s) {
 switch(s) { case Song::Status::NORMAL:return "normal"; case Song::Status::FINISHED:return "finished";
 case Song::Status::INSTRUMENTAL_BREAK:return "break"; } return "?";
}
int main() {
 Song s; s.vocalTracks.resize(3); ScreenSing x;
 s.vocalTracks[0].notes={{1,5},{30,31}}; // Lead: ended, then a distant note
 s.vocalTracks[1].notes={{19,22}};       // P2: currently singing
 s.vocalTracks[2].notes={{19,22}};       // DUET_BOTH: merged singing lane
 x.duet=true;
 std::cout << "lead_ended_p2_active=" << name(s.status(20,&x)) << '\n';
 s.vocalTracks[0].notes={{30,31}}; s.vocalTracks[1].notes={{19,22}};
 s.vocalTracks[2].notes={{19,22}};
 std::cout << "lead_break_p2_active=" << name(s.status(20,&x)) << '\n';
 s.vocalTracks[2].notes={{30,31}};
 std::cout << "both_break=" << name(s.status(20,&x)) << '\n';
 x.duet=false; x.selected=0; s.vocalTracks[0].notes={{19,22}};
 std::cout << "selected_track_path=" << name(s.status(20,&x)) << '\n';
 x.menu=true; s.vocalTracks[0].notes={{1,5}};
 std::cout << "menu_open=" << name(s.status(20,&x)) << '\n';
}
'''


def rust_capture():
    path = ROOT / "rust/src/performance.rs"
    source = path.read_text()
    # Extract the exact production accessor body, including its non-vocal behavior.
    method = block(source, "    pub fn vocal_status_at(&self, time: f64, menu_open: bool) -> VocalStatus {")
    return r'''#[derive(Clone, Copy, Debug, PartialEq, Eq)] enum VocalStatus { Normal, InstrumentalBreak, Finished }
#[derive(Clone)] struct Note { begin:f64, end:f64 }
struct Vocals { notes:Vec<Note> }
enum Chart { Vocals(Vocals), Other }
struct Track { notes:Vec<Note> }
struct Song { vocal_tracks:std::collections::BTreeMap<String,Track> }
struct Performance { chart:Chart, other_singers:Vec<Vocals>, song:Song, singing_duet:bool }
fn vocal_status(time:f64, notes:&[Note])->VocalStatus {
 let Some(note)=notes.iter().find(|note|note.end>=time) else{return VocalStatus::Finished;};
 if note.begin>time+4.0 {VocalStatus::InstrumentalBreak} else {VocalStatus::Normal}
}
impl Performance {
''' + method + r'''
}
fn name(s:VocalStatus)->&'static str { match s { VocalStatus::Normal=>"normal", VocalStatus::InstrumentalBreak=>"break", VocalStatus::Finished=>"finished" } }
fn main() {
 let together=|notes| Song{vocal_tracks:[("Together".to_string(),Track{notes})].into()};
 let mut p=Performance { chart:Chart::Vocals(Vocals{notes:vec![Note{begin:1.,end:5.}]}), other_singers:vec![Vocals{notes:vec![Note{begin:19.,end:22.}]}], song:together(vec![Note{begin:19.,end:22.}]), singing_duet:true };
 println!("lead_ended_p2_active={}",name(p.vocal_status_at(20.,false)));
 p=Performance { chart:Chart::Vocals(Vocals{notes:vec![Note{begin:30.,end:31.}]}), other_singers:vec![Vocals{notes:vec![Note{begin:19.,end:22.}]}], song:together(vec![Note{begin:19.,end:22.}]), singing_duet:true };
 println!("lead_break_p2_active={}",name(p.vocal_status_at(20.,false)));
 p.song=together(vec![Note{begin:30.,end:31.}]);
 println!("both_break={}",name(p.vocal_status_at(20.,false)));
 p=Performance { chart:Chart::Vocals(Vocals{notes:vec![Note{begin:19.,end:22.}]}), other_singers:vec![Vocals{notes:vec![Note{begin:30.,end:31.}]}], song:together(vec![Note{begin:30.,end:31.}]), singing_duet:false };
 println!("selected_track_path={}",name(p.vocal_status_at(20.,false)));
 // The accessor has no menu parameter: C++ explicitly returns NORMAL while open.
 p=Performance { chart:Chart::Vocals(Vocals{notes:vec![Note{begin:1.,end:5.}]}), other_singers:vec![], song:together(vec![]), singing_duet:false };
 println!("menu_open_status_accessor={}",name(p.vocal_status_at(20.,true)));
}
'''


def main():
    with tempfile.TemporaryDirectory(prefix="performous-duet-status-") as temp:
        tmp = pathlib.Path(temp)
        (tmp / "cpp.cc").write_text(cpp_capture())
        (tmp / "rust.rs").write_text(rust_capture())
        subprocess.run(["c++", "-std=c++17", "-O0", str(tmp / "cpp.cc"), "-o", str(tmp / "cpp")], check=True)
        subprocess.run(["rustc", "--edition=2024", "-Awarnings", str(tmp / "rust.rs"), "-o", str(tmp / "rust")], check=True)
        actual = "baseline=" + BASELINE + "\n"
        actual += subprocess.check_output([str(tmp / "cpp")], text=True)
        actual += "pre_port_rust_observations=preserved-in-duet-status.md\n"
        actual += subprocess.check_output([str(tmp / "rust")], text=True)
        expected = (ROOT / "testing/desktop-parity/playback/duet-status.expected.txt").read_text()
        if actual != expected:
            raise SystemExit("capture differs from duet-status.expected.txt\n" + actual)
        print(actual, end="")


if __name__ == "__main__":
    main()
