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

rust::Box<devices::Session> openAudio();
void restartAudio(devices::Session& audio);
