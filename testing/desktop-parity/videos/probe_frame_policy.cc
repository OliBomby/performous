// Isolated recorder of Video::tryPop/prepare/render frame policy from the
// pinned source at 50fd87da. Decode arrival times are fixture input.
#include <algorithm>
#include <chrono>
#include <cmath>
#include <deque>
#include <iomanip>
#include <iostream>
#include <vector>

#include "animvalue.hh"

static double fake_seconds;
static Time fake_now() {
    return Time() + std::chrono::duration_cast<Clock::duration>(Seconds(fake_seconds));
}
static void at(double seconds) { fake_seconds = seconds; }
static float rendered_alpha;
struct Window {};
struct Texture { void draw(Window&) {} };
struct Color { static Color alpha(float value) { rendered_alpha = value; return {}; } };
struct ColorTrans { ColorTrans(Window&, Color) {} };

class Video {
public:
    explicit Video(double gap): m_videoGap(gap), m_textureTime(), m_alpha(-0.5f, 1.5f) {}
    void render(Window&, double time);
    double m_videoGap;
    double m_textureTime;
    AnimValue m_alpha;
    Texture m_texture;
};

struct Frame { double timestamp; };
struct CppVideo {
    static constexpr std::size_t max_frames = 20;
    std::deque<Frame> queue;
    bool has_texture = false;
    double texture_time = 0.0;
    double gap;
    Video video;
    double read_position = 0.0;
    bool seek_asked = false;

    bool try_pop(Frame& out, double timestamp) {
        seek_asked = seek_asked || timestamp > read_position + 4.0 || timestamp < read_position;
        read_position = timestamp;
        if (seek_asked) return false;
        while (queue.size() > 1 && queue[1].timestamp < timestamp) queue.pop_front();
        if (queue.empty() || queue.front().timestamp > timestamp) return false;
        out = queue.front();
        queue.pop_front();
        return true;
    }
    explicit CppVideo(double video_gap): gap(video_gap), video(video_gap) {}
    void sample(double timestamp, Window& window) {
        Frame frame{};
        if (try_pop(frame, timestamp + gap)) { texture_time = frame.timestamp; has_texture = true; }
        video.m_textureTime = texture_time;
        rendered_alpha = 0.0f;
        at(timestamp);
        video.render(window, timestamp);
        std::cout << "t=" << timestamp << " cpp_frame=";
        if (has_texture) std::cout << texture_time; else std::cout << "none";
        std::cout << " cpp_alpha=" << rendered_alpha << '\n';
    }
};

int main() {
    const std::vector<std::pair<double, double>> arrivals = {
        {0.0, 0.0}, {0.1, 0.1}, {0.2, 0.2}, {0.6, 0.5}, {0.7, 0.6}
    };
    const double samples[] = {0.0, 0.1, 0.25, 0.45, 0.55, 0.6, 0.7, 0.8};
    constexpr double gap = 0.1;
    animclock::now = &fake_now;
    at(0.0);
    Window window;
    std::size_t next = 0;
    CppVideo video(gap);
    for (double now : samples) {
        while (next < arrivals.size() && arrivals[next].first <= now) {
            if (video.queue.size() < CppVideo::max_frames)
                video.queue.push_back({arrivals[next].second});
            ++next;
        }
        video.sample(now, window);
    }
}
