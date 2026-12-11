// Isolated recorder for ScreenSongs::update's preview and automatic advance
// branch at 50fd87da. Tracks Audio as a synthetic state; no codecs/device.
#include <iostream>
#include <string>
#include <vector>

struct State {
  double idle;
  bool paused;
  bool jukebox;
  bool playing;
  bool ended;
  std::string active;
  std::string selected;
};

void observe(const char* label, State s) {
  int advances = 0, plays = 0;
  if (s.idle < .3) { std::cout << label << " gate-return\n"; return; }
  bool change = false;
  if (!s.paused && s.idle > 1.0) {
    if (!s.playing || s.ended) change = true;
    if (change || (!s.jukebox && s.idle > 35.0)) {
      ++advances;
      s.selected += "+next";
      s.idle = 0;
    }
  }
  if (s.active != s.selected) change = true;
  if (change) { ++plays; s.active = s.selected; }
  std::cout << label << " advances=" << advances << " plays=" << plays
            << " active=" << s.active << " preview=true fade=1 loop=false\n";
}

int main() {
  observe("idle_299ms", {.299,false,false,true,false,"A","B"});
  observe("idle_300ms", {.300,false,false,true,false,"A","B"});
  observe("idle_1s_exact", {1.0,false,false,true,false,"A","A"});
  observe("idle_1001ms_playing", {1.001,false,false,true,false,"A","A"});
  observe("idle_1001ms_launching", {1.001,false,false,false,false,"A","A"});
  observe("idle_1001ms_ended", {1.001,false,false,true,true,"A","A"});
  observe("idle_35s_exact", {35.0,false,false,true,false,"A","A"});
  observe("idle_35001ms_regular", {35.001,false,false,true,false,"A","A"});
  observe("idle_35001ms_jukebox", {35.001,false,true,true,false,"A","A"});
  observe("paused_35001ms_ended", {35.001,true,false,true,true,"A","A"});
  observe("wrap_ended", {1.001,false,false,true,true,"last","last"});
}
