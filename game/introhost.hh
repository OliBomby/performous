#pragma once

#include "rust/cxx.h"
#include <array>
#include <memory>
#include <cstddef>
#include <cstdint>

namespace notegraph { struct Painter; }
namespace browser { struct PickerHost; }
namespace assets { struct Backgrounds; }
namespace playlist { struct ScreenHost; }
namespace devices { struct Panel; struct Session; }
namespace desktop { struct Banners; }
namespace profiles { struct EntryHost; }
namespace settings { struct Item; struct Labels; struct LocaleHost; }

namespace menus {
	struct PracticeAccess;
	struct PanelSetup;
	struct PanelFrame;
	struct Preferences;

	struct PanelHost {
		virtual ~PanelHost() = default;
		virtual notegraph::Painter const& painter() const noexcept = 0;
		virtual PanelSetup panel_setup() noexcept = 0;
		virtual PanelFrame panel_frame() noexcept = 0;
		virtual browser::PickerHost& picker_host() noexcept = 0;
		virtual playlist::ScreenHost& playlist_host() noexcept = 0;
		virtual Preferences& options() noexcept = 0;
		virtual devices::Panel& devices_panel() noexcept = 0;
		virtual profiles::EntryHost& entry_host() noexcept = 0;
		virtual PracticeAccess practice_access() noexcept = 0;
		virtual void rescan() = 0;
		virtual desktop::Banners& banners() noexcept = 0;
		virtual devices::Session const& audio() const noexcept = 0;
		virtual std::uint32_t ticks() const noexcept = 0;
		virtual rust::Vec<std::uint8_t> status_text() = 0;
	};

	struct Preferences {
		virtual ~Preferences() = default;
		virtual settings::Item& item(rust::Str binding) = 0;
		virtual settings::Labels const& labels() const noexcept = 0;
		virtual std::unique_ptr<settings::LocaleHost> catalog() = 0;
		virtual void reset_shaders() = 0;
		virtual void save_config(bool system) = 0;
		virtual void flash(rust::Str key) = 0;
		virtual void pause() = 0;
		virtual void activate(rust::Str name) = 0;
		virtual void finish() = 0;
	};
}
