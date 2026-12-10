#!/usr/bin/env python3
"""Compile pinned ScreenSing::prepareVoicesMenu against recording facades.

This captures menu construction semantics, not rendered UI or the full game.
"""
import argparse
import hashlib
import json
import subprocess
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
BASELINE = "50fd87da1a76657cd72f07226cc802292c013a2b"
FIXTURE = HERE / "duet-component.json"


def method_body(source):
    marker = "void ScreenSing::prepareVoicesMenu("
    start = source.index(marker)
    opening = source.index("{", start)
    depth = 0
    for end in range(opening, len(source)):
        depth += (source[end] == "{") - (source[end] == "}")
        if depth == 0:
            return source[opening + 1:end]
    raise RuntimeError("unterminated prepareVoicesMenu")


HARNESS = r'''#include <iostream>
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
'''


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--record", action="store_true")
    args = parser.parse_args()
    source_path = HERE.parents[2] / "game/screen_sing.cc"
    expected = json.loads((HERE.parent / "source-provenance.json").read_text())["files"]["game/screen_sing.cc"]
    raw = source_path.read_bytes()
    digest = hashlib.sha256(raw).hexdigest()
    if digest != expected:
        raise SystemExit(f"pinned source hash mismatch: {digest} != {expected}")
    method = method_body(raw.decode("utf-8-sig"))
    harness = HARNESS + r'''
struct ScreenSing { Song* m_song; Menu m_menu; ConfigItem m_duet; ConfigItem m_vocalTracks[2]; size_t count;
 size_t players()const{return count;} void setupVocals(){} void prepareVoicesMenu(unsigned moveSelectionTo=0); };
'''
    harness += "void ScreenSing::prepareVoicesMenu(unsigned moveSelectionTo) {\n" + method + "\n}\n"
    harness += r'''
void dump(size_t n,unsigned duet){ScreenSing s{};Song song;s.m_song=&song;s.count=n;s.m_duet.selected=duet;s.prepareVoicesMenu();
 std::cout<<"{\"players\":"<<n<<",\"duet_selection\":"<<duet<<",\"focus\":"<<s.m_menu.focus<<",\"opened\":"<<(s.m_menu.opened?"true":"false")<<",\"rows\":[";
 for(size_t i=0;i<s.m_menu.rows.size();++i){auto const&r=s.m_menu.rows[i];if(i)std::cout<<",";std::cout<<"{\"label\":\""<<r.name<<"\",\"comment\":\""<<r.comment<<"\",\"config\":\""<<r.config<<"\",\"choices\":[";for(size_t j=0;j<r.choices.size();++j){if(j)std::cout<<",";std::cout<<"\""<<r.choices[j]<<"\"";}std::cout<<"],\"selected\":"<<(r.binding?r.binding->ui():r.selected)<<"}";}std::cout<<"]}\n";}
int main(){dump(1,0);dump(2,0);dump(2,1);}
'''
    with tempfile.TemporaryDirectory() as tmp:
        cpp, exe = Path(tmp)/"probe.cc", Path(tmp)/"probe"
        cpp.write_text(harness)
        subprocess.run(["g++", "-std=c++17", "-Wall", "-Wextra", str(cpp), "-o", str(exe)], check=True)
        observed = [json.loads(line) for line in subprocess.check_output([str(exe)], text=True).splitlines()]
    result = {"evidence": "executed pinned C++ method with recording Menu/Config/Song facades; component-level, not rendered desktop capture", "baseline": BASELINE, "source": "game/screen_sing.cc::ScreenSing::prepareVoicesMenu", "observed": observed}
    if args.record:
        FIXTURE.write_text(json.dumps(result, indent=2) + "\n")
        print(f"recorded {FIXTURE}")
    elif json.loads(FIXTURE.read_text()) != result:
        raise SystemExit("component output differs from fixture")
    else:
        print("ScreenSing duet menu component probe matches fixture")


if __name__ == "__main__":
    main()
