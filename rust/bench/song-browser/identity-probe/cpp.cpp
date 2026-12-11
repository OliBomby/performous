#include <iostream>
#include <map>
#include <string>
#include <vector>

using MusicFiles = std::map<std::string, std::string>;
struct Song { MusicFiles music; double preview_start; };

// Typed recorder for the source decisions in ScreenSongs::update.
struct CppRecorder {
    MusicFiles playing;
    bool jukebox = false;
    int play_calls = 0;
    std::string last_tracks;
    double last_start = -1;

    bool update(const Song* song, bool ended, double idle) {
        if (idle < 0.3) return false;
        bool song_change = false;
        if (idle > 1.0 && ended) song_change = true;
        MusicFiles music;
        if (song) music = song->music;
        if (playing != music) song_change = true;
        if (!song_change) return false;
        playing = music;
        ++play_calls;
        last_start = (!jukebox && song) ? song->preview_start : 0.0;
        last_tracks.clear();
        for (auto const& [label, path] : music) {
            if (!last_tracks.empty()) last_tracks += ',';
            last_tracks += label + '=' + path;
        }
        return true;
    }
};

int main() {
    const Song a{{{"Guitar", "g.ogg"}, {"Vocals", "v.ogg"}}, 12};
    const Song a_alias = a;
    const Song relabeled{{{"Lead", "g.ogg"}, {"Vocals", "v.ogg"}}, 12};
    const Song ordinary{{{"Guitar", "full.ogg"}, {"Preview", "short.ogg"}}, 27};
    const Song another{{{"Guitar", "next.ogg"}}, 8};
    CppRecorder r;
    r.update(&a, false, 2.0);
    int same_map_calls = r.play_calls;
    bool same_map_update = r.update(&a_alias, false, 2.0);
    int same_map_delta = r.play_calls - same_map_calls;
    bool relabel_update = r.update(&relabeled, false, 2.0);
    bool new_music_update = r.update(&another, false, 2.0);
    std::cout << "new_music_normal update=" << new_music_update << " start=" << r.last_start
              << " tracks=" << r.last_tracks << "\n";
    r.jukebox = true;
    r.update(&ordinary, false, 2.0);
    std::cout << "same_map_different_song update=" << same_map_update
              << " calls_delta=" << same_map_delta << "\n";
    std::cout << "same_paths_different_stem_label update=" << relabel_update << "\n";
    std::cout << "jukebox_override start=" << r.last_start << " tracks=" << r.last_tracks << "\n";
    CppRecorder ended;
    ended.update(&a, false, 2.0);
    bool forced = ended.update(&a, true, 2.0);
    std::cout << "ended_identical_music update=" << forced << " calls=" << ended.play_calls << "\n";
}
