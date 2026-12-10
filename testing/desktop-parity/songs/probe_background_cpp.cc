// Isolated executable extraction of the decision logic in
// game/screen_songs.cc::ScreenSongs::update. This intentionally does not build
// ScreenSongs or model decoding/rendering; it records calls to the media switch.
#include <iostream>
#include <string>
#include <vector>

struct Timer {
	double elapsed = 0.0;
	double get() const { return elapsed; }
	void setValue(double value) { elapsed = value; }
};

struct Song {
	std::string id;
	std::string music;
	std::string background;
};

struct AudioState {
	bool paused = false;
	bool playing = true;
	double position = 0.0;
	double length = 100.0;
};

struct DecisionProbe {
	Timer idle;
	AudioState audio;
	Song selected;
	std::string playingMusic;
	std::string activeSong;
	std::string activeBackground;
	std::vector<std::string> calls;

	void update() {
		// Extracted from ScreenSongs::update: the 300ms user-idle debounce.
		if (idle.get() < 0.3) return;
		bool songChange = false;
		// Extracted ended-preview override; it forces a reload despite equal music.
		if (!audio.paused && idle.get() > 1.0) {
			if (!audio.playing || audio.position > audio.length) {
				songChange = true;
			}
		}
		// Extracted current music identity comparison.
		if (playingMusic != selected.music) songChange = true;
		if (!songChange) return;
		// Record the externally observable switch request from the source branch.
		playingMusic = selected.music;
		activeSong = selected.id;
		activeBackground = selected.background;
		calls.push_back(activeSong + ":" + activeBackground + ":" + playingMusic);
	}
};

int main() {
	DecisionProbe p;
	p.selected = {"A", "music-A", "art-A"};
	p.playingMusic = "music-A";
	p.activeSong = "A";
	p.activeBackground = "art-A";
	const double samples[] = {0.0, 0.1, 0.2, 0.499, 0.501, 0.51, 0.799, 0.801, 0.9};
	const Song songs[] = {{"A", "music-A", "art-A"}, {"B", "music-B", "art-B"}, {"C", "music-C", "art-C"}};
	size_t next = 0;
	for (double t : samples) {
		if (t >= 0.1 && next == 0) { p.selected = songs[1]; p.idle.setValue(0.0); ++next; }
		if (t >= 0.2 && next == 1) { p.selected = songs[2]; p.idle.setValue(0.0); ++next; }
		// The fixture's selected-song events reset the idle clock at 0.1 and 0.2;
		// samples are relative to the most recent event after those boundaries.
		p.idle.elapsed = t < 0.1 ? t : t < 0.2 ? t - 0.1 : t - 0.2;
		p.update();
		std::cout << "t=" << t << " selected=" << p.selected.id
		          << " active=" << p.activeSong << " bg=" << p.activeBackground << '\n';
	}
	std::cout << "switch_calls=";
	for (size_t i = 0; i < p.calls.size(); ++i) std::cout << (i ? "," : "") << p.calls[i];
	std::cout << '\n';

	DecisionProbe same;
	same.selected = {"D", "music-C", "art-D"};
	same.playingMusic = "music-C";
	same.activeSong = "C";
	same.activeBackground = "art-C";
	same.idle.setValue(0.5);
	same.update();
	std::cout << "same_music_active=" << same.activeSong << ':' << same.activeBackground
	          << " switch_calls=" << same.calls.size() << '\n';

	DecisionProbe ended;
	ended.selected = {"D", "music-C", "art-D"};
	ended.playingMusic = "music-C";
	ended.activeSong = "C";
	ended.activeBackground = "art-C";
	ended.audio.playing = false;
	ended.idle.setValue(1.1);
	ended.update();
	std::cout << "ended_same_music_active=" << ended.activeSong << ':' << ended.activeBackground
	          << " switch_calls=" << ended.calls.size() << '\n';
}
