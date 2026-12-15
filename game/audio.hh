#pragma once

#include "configuration.hh"
#include "fs.hh"
#include "performous-core/src/playback.rs.h"
#include "notes.hh"
#include "libda/portaudio.hpp"
#include "performous-core/src/library.rs.h"
#include <cstddef>
#include <cstdint>
#include <optional>
#include <string>

const unsigned AUDIO_MAX_ANALYZERS = 11;

rust::Box<devices::Session> openAudio();
void restartAudio(devices::Session& audio);
void playTheme(devices::Session const& audio, fs::path const& path, bool preview);
void fadeMusic(devices::Session const& audio, double seconds = 1.0);
