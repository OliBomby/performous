#include "game/notes.hh"
#include "game/configuration.hh"
#include "performous-core/src/graph.rs.h"

#include "common.hh"

namespace {
    settings::Item mode(unsigned short value) {
        auto setting = settings::blank_item("uint");
        setting.set_count(value);
        return setting;
    }
}

TEST(UnitTest_NoteGraphScalerFactory, dynamic) {
    auto vocal = charts::vocal_part("Songname", "Songname");
    Config config;
    config.live->setup_item("game/notegraphscalingmode") = mode(0);
    const auto scaler = notegraph::graph(vocal, config["game/notegraphscalingmode"].ui());

    EXPECT_FALSE(scaler->is_fixed());
}

TEST(UnitTest_NoteGraphScalerFactory, fixed) {
    auto vocal = charts::vocal_part("Songname", "Songname");
    Config config;
    config.live->setup_item("game/notegraphscalingmode") = mode(1);
    const auto scaler = notegraph::graph(vocal, config["game/notegraphscalingmode"].ui());

    EXPECT_TRUE(scaler->is_fixed());
}

TEST(UnitTest_NoteGraphScalerFactory, auto_1) {
    auto vocal = charts::vocal_part("Songname", "Songname");
    Config config;
    config.live->setup_item("game/notegraphscalingmode") = mode(2);
    const auto scaler = notegraph::graph(vocal, config["game/notegraphscalingmode"].ui());

    EXPECT_TRUE(scaler->is_fixed());
}

TEST(UnitTest_NoteGraphScalerFactory, auto_2) {
    auto vocal = charts::vocal_part("Songname", "Songname");
    Config config;
    config.live->setup_item("game/notegraphscalingmode") = mode(3);
    const auto scaler = notegraph::graph(vocal, config["game/notegraphscalingmode"].ui());

    EXPECT_TRUE(scaler->is_fixed());
}

TEST(UnitTest_NoteGraphScalerFactory, auto_3) {
    auto vocal = charts::vocal_part("Songname", "Songname");
    Config config;
    config.live->setup_item("game/notegraphscalingmode") = mode(4);
    const auto scaler = notegraph::graph(vocal, config["game/notegraphscalingmode"].ui());

    EXPECT_TRUE(scaler->is_fixed());
}

TEST(UnitTest_NoteGraphScalerFactory, auto_4) {
    auto vocal = charts::vocal_part("Songname", "Songname");
    Config config;
    config.live->setup_item("game/notegraphscalingmode") = mode(5);
    const auto scaler = notegraph::graph(vocal, config["game/notegraphscalingmode"].ui());

    EXPECT_TRUE(scaler->is_fixed());
}

