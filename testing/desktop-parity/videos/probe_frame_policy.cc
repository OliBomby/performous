// Isolated recorder of Video::tryPop/prepare/render frame-selection policy
// from game/video.cc at baseline 50fd87da. Decode arrival times are fixture input.
#include <algorithm>
#include <cmath>
#include <deque>
#include <iomanip>
#include <iostream>
#include <vector>

struct Frame { double timestamp; };
struct CppVideo {
    static constexpr std::size_t max_frames = 20;
    std::deque<Frame> queue;
    bool has_texture = false;
    double texture_time = 0.0;
    double alpha = -0.5;
    double last_sample = 0.0;
    bool first_sample = true;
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
    void sample(double timestamp, double gap) {
        Frame frame{};
        if (try_pop(frame, timestamp + gap)) { texture_time = frame.timestamp; has_texture = true; }
        double distance = has_texture ? std::abs(texture_time - timestamp - gap) : INFINITY;
        double dt = first_sample ? 0.0 : timestamp - last_sample;
        first_sample = false;
        last_sample = timestamp;
        double target = distance < 0.4 ? 1.2 : -0.5;
        double diff = alpha - target;
        double adjustment = std::min(std::max(dt, 0.0), std::abs(diff));
        alpha += diff > 0.0 ? -adjustment : adjustment; // AnimValue::get(), rate 1
        double opacity = std::min(1.0, std::max(0.0, alpha));
        std::cout << "t=" << timestamp << " cpp_frame=";
        if (has_texture) std::cout << texture_time; else std::cout << "none";
        std::cout << " cpp_alpha=" << opacity << '\n';
    }
};

int main() {
    const std::vector<std::pair<double, double>> arrivals = {
        {0.0, 0.0}, {0.1, 0.1}, {0.2, 0.2}, {0.6, 0.5}, {0.7, 0.6}
    };
    const double samples[] = {0.0, 0.1, 0.25, 0.45, 0.55, 0.6, 0.7, 0.8};
    constexpr double gap = 0.1;
    std::size_t next = 0;
    CppVideo video;
    for (double now : samples) {
        while (next < arrivals.size() && arrivals[next].first <= now) {
            if (video.queue.size() < CppVideo::max_frames)
                video.queue.push_back({arrivals[next].second});
            ++next;
        }
        video.sample(now, gap);
    }
}
