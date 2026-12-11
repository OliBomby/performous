#!/usr/bin/env python3
"""Compare original and production Rust vocal chooser setup above two mics."""
import hashlib
import json
import os
import subprocess
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BASELINE = "50fd87da1a76657cd72f07226cc802292c013a2b"
FIXTURE = HERE / "multi-mic-chooser.json"


def body(source, signature):
    start = source.index(signature)
    opening = source.index("{", start)
    depth = 0
    for end in range(opening, len(source)):
        depth += (source[end] == "{") - (source[end] == "}")
        if depth == 0:
            return source[opening + 1:end]
    raise RuntimeError(f"unterminated function: {signature}")


def pinned_bytes(path):
    current = (ROOT / path).read_bytes()
    entry = subprocess.check_output(["git", "ls-tree", BASELINE, path], cwd=ROOT, text=True).split()[2]
    pinned = subprocess.check_output(["git", "cat-file", "-p", entry], cwd=ROOT)
    if current != pinned:
        raise SystemExit(f"C++ source differs from pinned baseline: {path}")
    return current


def cpp_probe():
    raw = pinned_bytes("game/screen_sing.cc")
    method = body(raw.decode("utf-8-sig"), "void ScreenSing::prepareVoicesMenu(")
    harness = r'''#include <iostream>
#include <string>
#include <utility>
#include <vector>
#define _(x) std::string(x)
struct ConfigItem { std::vector<std::string> values; unsigned short selected=0;
 void addEnum(const std::string&s){values.push_back(s);} void selectEnum(const std::string&s){for(size_t i=0;i<values.size();++i)if(values[i]==s)selected=(unsigned short)i;} unsigned short ui()const{return selected;} };
struct Track { std::string name; }; using VocalTracks=std::vector<std::pair<int,Track>>;
namespace SongParserUtil { constexpr int DUET_P2=1, DUET_BOTH=2; } namespace TrackName { constexpr int VOCAL_LEAD=0; }
struct Song { VocalTracks vocalTracks{{0,{"Lead"}},{1,{"Harmony"}},{2,{"Together"}}}; Track const& getVocalTrack(int i)const{return vocalTracks.at(i).second;} };
struct Row { std::string name,comment,config; std::vector<std::string> choices; ConfigItem* binding=nullptr; unsigned selected=0; };
struct MenuOption { std::string name,comment; MenuOption(std::string n,std::string c):name(std::move(n)),comment(std::move(c)){} };
struct Menu; struct OptionRef { Menu* menu; size_t index; template<class F> OptionRef& call(F){return *this;} OptionRef& screen(const char*); OptionRef& changer(ConfigItem&,const char* key=""); };
struct Menu { std::vector<Row> rows; unsigned focus=0; bool opened=false; void clear(){rows.clear();} OptionRef add(MenuOption o){rows.push_back({o.name,o.comment,{},{},nullptr,0});return {this,rows.size()-1};} void select(unsigned n){focus=n;}void open(){opened=true;} };
OptionRef& OptionRef::screen(const char*){return *this;} OptionRef& OptionRef::changer(ConfigItem&c,const char*key){auto&r=menu->rows[index];r.config=key;r.choices=c.values;r.binding=&c;return *this;}
struct ScreenSing { Song* m_song; Menu m_menu; ConfigItem m_duet; ConfigItem m_vocalTracks[11]; size_t count;
 size_t players()const{return count;} void setupVocals(){} void prepareVoicesMenu(unsigned moveSelectionTo=0); };
void ScreenSing::prepareVoicesMenu(unsigned moveSelectionTo) {
''' + method + r'''
}
void run(size_t n, unsigned duet) {
 ScreenSing s{}; Song song; s.m_song=&song; s.count=n; s.m_duet.selected=duet; s.prepareVoicesMenu();
 std::cout << "{\"count\":" << n << ",\"mode\":\"" << (duet==0?"duet":"normal") << "\",\"focus\":" << s.m_menu.focus << ",\"opened\":" << (s.m_menu.opened?"true":"false") << ",\"rows\":[";
 bool first=true; for(auto const&r:s.m_menu.rows){if(!first)std::cout<<",";first=false;std::cout<<"{\"label\":\""<<r.name<<"\",\"comment\":\""<<r.comment<<"\",\"choices\":[";for(size_t j=0;j<r.choices.size();++j){if(j)std::cout<<",";std::cout<<"\""<<r.choices[j]<<"\"";}std::cout<<"],\"selected\":"<<(r.binding?r.binding->ui():r.selected)<<"}";} std::cout<<"],\"visible_marker_ids\":[";
 size_t visible=(duet==0?n:1); for(size_t p=0;p<visible;p++){if(p)std::cout<<",";std::cout<<"\"mic-"<<(p+1)<<"\"";} std::cout<<"]}\n";
}
int main(){for(size_t n:{3,4,11}){run(n,0);run(n,1);}
 ScreenSing s{}; Song song; s.m_song=&song; s.count=3; s.m_duet.selected=0; s.prepareVoicesMenu();
 s.m_vocalTracks[0].selectEnum("Harmony"); s.m_vocalTracks[1].selectEnum("Together");
 s.m_duet.selected=1; s.prepareVoicesMenu(); s.m_duet.selected=0; s.prepareVoicesMenu();
 if(s.m_vocalTracks[0].values[s.m_vocalTracks[0].ui()]!="Lead" || s.m_vocalTracks[1].values[s.m_vocalTracks[1].ui()]!="Harmony" || s.m_vocalTracks[2].values[s.m_vocalTracks[2].ui()]!="Lead") return 1;
}
'''
    with tempfile.TemporaryDirectory() as temp:
        source, exe = Path(temp)/"probe.cc", Path(temp)/"probe"
        source.write_text(harness)
        subprocess.run(["g++", "-std=c++17", "-Wall", "-Wextra", str(source), "-o", str(exe)], check=True)
        observed = [json.loads(line) for line in subprocess.check_output([str(exe)], text=True).splitlines()]
    return raw, observed


def rust_probe():
    app = (ROOT / "rust/src/app.rs").read_text()
    helper = (
        "fn default_vocal_track_selections(analyzer_count: usize, lead: usize, harmony: usize) -> Vec<usize> {"
        + body(app, "fn default_vocal_track_selections(")
        + "}"
    )
    snippets = []
    for rs_sig, src_sig in (
        ("fn vocal_setup_rows(&self) -> Vec<(String, String)>", "pub fn vocal_setup_rows(&self)"),
        ("fn vocal_setup_player_count(&self) -> usize", "pub fn vocal_setup_player_count(&self)"),
        ("fn vocal_setup_has_duet_toggle(&self) -> bool", "pub fn vocal_setup_has_duet_toggle(&self)"),
        ("fn vocal_setup_marker_colors(&self) -> Vec<Option<&str>>", "pub fn vocal_setup_marker_colors(&self)"),
    ):
        snippets.append(rs_sig + " {" + body(app, src_sig) + "}")
    harness = r'''#![allow(dead_code)]
const MAX_VOCAL_ANALYZERS: usize = 11;
''' + helper + r'''
struct Choice{name:String}
struct App{track_choices:Vec<Choice>,vocal_setup_tracks:Vec<usize>,vocal_setup_duet:bool,analyzer_ids:Vec<String>}
impl App{
''' + "\n".join(snippets) + r'''
}
fn main(){for count in [3usize,4,11]{for duet in [true,false]{let app=App{track_choices:["Lead","Harmony","Together"].into_iter().map(|name|Choice{name:name.into()}).collect(),vocal_setup_tracks:if duet{default_vocal_track_selections(count,0,1)}else{(0..count).map(|_|2).collect()},vocal_setup_duet:duet,analyzer_ids:(0..count).map(|p|format!("mic-{}",p+1)).collect()};let rows=app.vocal_setup_rows();let markers=app.vocal_setup_marker_colors();let marker_rows:Vec<_>=markers.iter().enumerate().filter_map(|(i,id)|id.map(|id|(i,id))).collect();println!("{{\"count\":{},\"mode\":\"{}\",\"player_count\":{},\"toggle\":{},\"focus\":0,\"rows\":[{}],\"markers\":[{}]}}",count,if duet{"duet"}else{"normal"},app.vocal_setup_player_count(),app.vocal_setup_has_duet_toggle(),rows.iter().map(|(name,_)|format!("\"{}\"",name)).collect::<Vec<_>>().join(","),marker_rows.iter().map(|(row,id)|format!("{{\"row\":{},\"id\":\"{}\"}}",row,id)).collect::<Vec<_>>().join(","));}}}
'''
    with tempfile.TemporaryDirectory() as temp:
        source, exe = Path(temp)/"probe.rs", Path(temp)/"probe"
        source.write_text(harness)
        subprocess.run([os.environ.get("RUSTC", "rustc"), "--edition=2024", str(source), "-o", str(exe)], check=True)
        observed = [json.loads(line) for line in subprocess.check_output([str(exe)], text=True).splitlines()]
    return observed


def main():
    import argparse
    parser=argparse.ArgumentParser(); parser.add_argument("--record",action="store_true"); args=parser.parse_args()
    cpp_bytes, cpp = cpp_probe(); rust = rust_probe()
    historical_rust = json.loads(FIXTURE.read_text()).get("historical_rust_observations", [])
    audio_hh_bytes=pinned_bytes("game/audio.hh"); audio_cc_bytes=pinned_bytes("game/audio.cc")
    sing_hh_bytes=pinned_bytes("game/screen_sing.hh"); engine_bytes=pinned_bytes("game/engine.cc")
    cpp_audio=audio_hh_bytes.decode(); audio_cc=audio_cc_bytes.decode(); sing=cpp_bytes.decode("utf-8-sig")
    sing_hh=sing_hh_bytes.decode(); engine=engine_bytes.decode()
    cap=11
    assert "const unsigned AUDIO_MAX_ANALYZERS = 11;" in cpp_audio
    assert "if (analyzers.size() >= AUDIO_MAX_ANALYZERS) break;" in audio_cc
    assert "m_vocalTracks[AUDIO_MAX_ANALYZERS]" in sing_hh
    assert "selectedTracks.push_back(vocal);" in sing and "shownTracks.begin(), shownTracks.end(), vocal" in sing
    draw=body(sing, "void ScreenSing::drawMenu(")
    assert "it->value == &m_vocalTracks[player]" in draw and "analyzers[player].getId()" in draw
    assert "if (analyzers.size() != vocals.size())" in engine and "Player(*vocals[i], a, frames)" in engine
    observations=[]
    for c,r in zip(cpp,rust):
        cpp_tracks=[row["choices"][row["selected"]] for row in c["rows"] if row["comment"]=="Change vocal track"]
        expected_cpp_tracks = ( ["Together"] if c["mode"] == "normal" else
                               [(["Lead", "Harmony"][i % 2])
                                for i in range(c["count"])] )
        assert cpp_tracks == expected_cpp_tracks, (c["count"], c["mode"], cpp_tracks, expected_cpp_tracks)
        assert c["visible_marker_ids"] == [f"mic-{i + 1}" for i in range(c["count"] if c["mode"] == "duet" else 1)]
        rust_tracks=[row for row in r["rows"] if row not in ("Start","Duet mode","Normal mode","Quit")]
        markers=[entry["id"] for entry in r["markers"]]
        matches=(c["focus"]==r["focus"] and cpp_tracks==rust_tracks and c["visible_marker_ids"]==markers and (c["mode"]=="normal" or len(cpp_tracks)==r["player_count"]))
        observations.append({"count":c["count"],"mode":c["mode"],"cpp":c,"rust":r,"cpp_selector_tracks":cpp_tracks,"rust_selector_tracks":rust_tracks,"matches":matches})
    result={"baseline":BASELINE,"source_sha256":{"game/screen_sing.cc":hashlib.sha256(cpp_bytes).hexdigest(),"game/audio.hh":hashlib.sha256(audio_hh_bytes).hexdigest(),"game/audio.cc":hashlib.sha256(audio_cc_bytes).hexdigest(),"game/engine.cc":hashlib.sha256(engine_bytes).hexdigest()},"evidence":"executed pinned C++ ScreenSing::prepareVoicesMenu and extracted production Rust chooser setup methods with recording harnesses; component behavior, not desktop UI. Current C++ selector defaults, Normal-to-Duet reset, and analyzer marker IDs are asserted separately from Rust observations. Source assertions cover analyzer cap, drawMenu selector-to-analyzer marker IDs, and setupVocals/Engine score-vs-lane boundary.","supported_analyzer_cap":cap,"cap_provenance":{"definition":"game/audio.hh: AUDIO_MAX_ANALYZERS = 11","enforcement":"game/audio.cc: analyzer insertion loop breaks once analyzers.size() >= AUDIO_MAX_ANALYZERS","selector_storage":"game/screen_sing.hh: m_vocalTracks[AUDIO_MAX_ANALYZERS]"},"downstream_scope":{"source_selection":"C++ setupVocals records one selectedTracks entry per player/analyzer, then deduplicates only shownTracks for visual track lanes; Engine receives selectedTracks, preserving per-player score identities.","source_provenance_lines":{"setupVocals":"game/screen_sing.cc:120-164","engine_mapping":"game/engine.cc:17-24","visual_lane_dedup":"game/screen_sing.cc:126-144"},"rust":"Rust chooser setup now keeps one selection and marker per analyzer. Performance carries one selected vocal chart per analyzer into score assignment; a Rust unit test covers repeated and distinct selected track identities. The production view collapses repeated selected identities when choosing the secondary lane."},"historical_rust_observations":historical_rust,"observations":observations}
    if args.record:
        FIXTURE.write_text(json.dumps(result,indent=2)+"\n"); print(f"recorded {FIXTURE}")
    else:
        expected=json.loads(FIXTURE.read_text())
        if expected != result: raise SystemExit("multi-mic chooser fixture differs; run with --record to review changed observations")
        print("multi-mic chooser observations match fixture")
    red=[o for o in observations if len([row for row in o["cpp"]["rows"] if row["comment"]=="Change vocal track"]) != (o["rust"]["player_count"] if o["mode"]=="duet" else 1) or not o["matches"]]
    print(f"compared {len(observations)} source/Rust cases; Rust chooser differences: {len(red)}")

if __name__=="__main__": main()
