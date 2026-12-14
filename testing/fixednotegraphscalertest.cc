#include "game/fixednotegraphscaler.hh"

#include "game/notes.hh"
#include "game/dynamicnotegraphscaler.hh"
#include "game/fixednotegraphscaler.hh"

#include "common.hh"

namespace {
    charts::Syllable make(float note, std::string const& text, double begin = 0., double end = 1., Note::Type type = Note::Type::NORMAL) {
        charts::Syllable result{};

        result.pitch = note;
        result.text = text;
        result.begin = begin;
        result.end = end;
        result.kind = static_cast<std::uint8_t>(type);

        return result;
    }
}

TEST(UnitTest_FixedNoteGraphScaler, calculate_1_time_0) {
    auto vocal = charts::vocal_part("Songname", "Songname");

    vocal.low = 0.f;
    vocal.high = 0.f;
    vocal.line.append(make(0.f, "A"));

    auto scaler = FixedNoteGraphScaler();

    scaler.initialize(vocal);

    const auto dimension = scaler.calculate(vocal, 0, 0);

    EXPECT_EQ(0.f, dimension.min1);
    EXPECT_EQ(0.f, dimension.max1);
    EXPECT_EQ(0.f, dimension.min2);
    EXPECT_EQ(0.f, dimension.max2);
}

TEST(UnitTest_FixedNoteGraphScaler, calculate_1_time_1) {
    auto vocal = charts::vocal_part("Songname", "Songname");

    vocal.low = 0.f;
    vocal.high = 0.f;
    vocal.line.append(make(0.f, "A"));

    auto scaler = FixedNoteGraphScaler();

    scaler.initialize(vocal);

    const auto dimension = scaler.calculate(vocal, 0, 1);

    EXPECT_EQ(0.f, dimension.min1);
    EXPECT_EQ(0.f, dimension.max1);
    EXPECT_EQ(0.f, dimension.min2);
    EXPECT_EQ(0.f, dimension.max2);
}

TEST(UnitTest_FixedNoteGraphScaler, calculate_3_time_0) {
    auto vocal = charts::vocal_part("Songname", "Songname");

    vocal.low = 0.f;
    vocal.high = 0.f;
    vocal.line.append(make(0.f, "A"));
    vocal.line.append(make(1.f, "A", 1., 2.));
    vocal.line.append(make(3.f, "A", 2., 3.));

    auto scaler = FixedNoteGraphScaler();

    scaler.initialize(vocal);

    const auto dimension = scaler.calculate(vocal, 0, 0);

    EXPECT_EQ(0.f, dimension.min1);
    EXPECT_EQ(3.f, dimension.max1);
    EXPECT_EQ(0.f, dimension.min2);
    EXPECT_EQ(3.f, dimension.max2);
}

TEST(UnitTest_FixedNoteGraphScaler, calculate_3_time_1) {
    auto vocal = charts::vocal_part("Songname", "Songname");

    vocal.low = 0.f;
    vocal.high = 0.f;
    vocal.line.append(make(0.f, "A"));
    vocal.line.append(make(1.f, "A", 1., 2.));
    vocal.line.append(make(3.f, "A", 2., 3.));

    auto scaler = FixedNoteGraphScaler();

    scaler.initialize(vocal);

    const auto dimension = scaler.calculate(vocal, 0, 1);

    EXPECT_EQ(0.f, dimension.min1);
    EXPECT_EQ(3.f, dimension.max1);
    EXPECT_EQ(0.f, dimension.min2);
    EXPECT_EQ(3.f, dimension.max2);
}

TEST(UnitTest_FixedNoteGraphScaler, calculate_vocal_min) {
    auto vocal = charts::vocal_part("Songname", "Songname");

    vocal.low = 0.f;
    vocal.high = 2.f;
    vocal.line.append(make(1.f, "A"));
    vocal.line.append(make(2.f, "A", 1., 2.));
    vocal.line.append(make(3.f, "A", 2., 3.));

    auto scaler = FixedNoteGraphScaler();

    scaler.initialize(vocal);

    const auto dimension = scaler.calculate(vocal, 0, 1);

    EXPECT_EQ(1.f, dimension.min1);
    EXPECT_EQ(3.f, dimension.max1);
    EXPECT_EQ(1.f, dimension.min2);
    EXPECT_EQ(3.f, dimension.max2);
}

TEST(UnitTest_FixedNoteGraphScaler, calculate_vocal_max) {
    auto vocal = charts::vocal_part("Songname", "Songname");

    vocal.low = 2.f;
    vocal.high = 5.f;
    vocal.line.append(make(0.f, "A"));
    vocal.line.append(make(2.f, "A", 1., 2.));
    vocal.line.append(make(3.f, "A", 2., 3.));

    auto scaler = FixedNoteGraphScaler();

    scaler.initialize(vocal);

    const auto dimension = scaler.calculate(vocal, 0, 1);

    EXPECT_EQ(0.f, dimension.min1);
    EXPECT_EQ(3.f, dimension.max1);
    EXPECT_EQ(0.f, dimension.min2);
    EXPECT_EQ(3.f, dimension.max2);
}

TEST(UnitTest_FixedNoteGraphScaler, calculate_ignore_SLEEP) {
    auto vocal = charts::vocal_part("Songname", "Songname");

    vocal.low = 0.f;
    vocal.high = 3.f;
    vocal.line.append(make(0.f, "A", 0., 1.));
    vocal.line.append(make(3.f, "A", 1., 2., Note::Type::SLEEP));
    vocal.line.append(make(1.f, "A", 2., 3.));

    auto scaler = FixedNoteGraphScaler();

    scaler.initialize(vocal);

    const auto dimension = scaler.calculate(vocal, 0, 0);

    EXPECT_EQ(0.f, dimension.min1);
    EXPECT_EQ(1.f, dimension.max1);
    EXPECT_EQ(0.f, dimension.min2);
    EXPECT_EQ(1.f, dimension.max2);
}


