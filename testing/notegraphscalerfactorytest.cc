#include "game/notes.hh"
#include "game/configuration.hh"
#include "performous-core/src/graph.rs.h"

#include "common.hh"

namespace {
    ConfigItem makeConfigItem(int i) { return ConfigItem{ static_cast<unsigned short>(i) }; }
}

TEST(UnitTest_NoteGraphScalerFactory, dynamic) {
    auto vocal = charts::vocal_part("Songname", "Songname");
    auto config = Config{ {"game/notegraphscalingmode", makeConfigItem(0)} };
    const auto scaler = notegraph::graph(vocal, config["game/notegraphscalingmode"].ui());

    EXPECT_FALSE(scaler->is_fixed());
}

TEST(UnitTest_NoteGraphScalerFactory, fixed) {
    auto vocal = charts::vocal_part("Songname", "Songname");
    auto config = Config{ {"game/notegraphscalingmode", makeConfigItem(1)} };
    const auto scaler = notegraph::graph(vocal, config["game/notegraphscalingmode"].ui());

    EXPECT_TRUE(scaler->is_fixed());
}

TEST(UnitTest_NoteGraphScalerFactory, auto_1) {
    auto vocal = charts::vocal_part("Songname", "Songname");
    auto config = Config{ {"game/notegraphscalingmode", makeConfigItem(2)} };
    const auto scaler = notegraph::graph(vocal, config["game/notegraphscalingmode"].ui());

    EXPECT_TRUE(scaler->is_fixed());
}

TEST(UnitTest_NoteGraphScalerFactory, auto_2) {
    auto vocal = charts::vocal_part("Songname", "Songname");
    auto config = Config{ {"game/notegraphscalingmode", makeConfigItem(3)} };
    const auto scaler = notegraph::graph(vocal, config["game/notegraphscalingmode"].ui());

    EXPECT_TRUE(scaler->is_fixed());
}

TEST(UnitTest_NoteGraphScalerFactory, auto_3) {
    auto vocal = charts::vocal_part("Songname", "Songname");
    auto config = Config{ {"game/notegraphscalingmode", makeConfigItem(4)} };
    const auto scaler = notegraph::graph(vocal, config["game/notegraphscalingmode"].ui());

    EXPECT_TRUE(scaler->is_fixed());
}

TEST(UnitTest_NoteGraphScalerFactory, auto_4) {
    auto vocal = charts::vocal_part("Songname", "Songname");
    auto config = Config{ {"game/notegraphscalingmode", makeConfigItem(5)} };
    const auto scaler = notegraph::graph(vocal, config["game/notegraphscalingmode"].ui());

    EXPECT_TRUE(scaler->is_fixed());
}

