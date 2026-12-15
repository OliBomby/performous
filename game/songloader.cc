#include "assets.hh"
#include "songitems.hh"
#include "unicode.hh"

#include <algorithm>
#include <memory>
#include <vector>

namespace {
	struct FolderVisitor final : library::Visitor {
		std::unique_ptr<icu::Collator> collator;

#ifdef _WIN32
		rust::Vec<std::uint8_t> native_folder(rust::Slice<std::uint8_t const> folder) const override {
			auto path = fs::path(std::string(folder.begin(), folder.end())).u8string();
			rust::Vec<std::uint8_t> bytes;
			bytes.reserve(path.size());
			for (auto c: path) bytes.push_back(static_cast<std::uint8_t>(c));
			return bytes;
		}
#endif

		rust::Vec<std::uint8_t> display_path(rust::Slice<std::uint8_t const> path) const override {
			auto name = formatPath(assets::path(path));
			rust::Vec<std::uint8_t> bytes;
			bytes.reserve(name.size());
			for (auto c: name) bytes.push_back(static_cast<std::uint8_t>(c));
			return bytes;
		}

		bool unchanged(rust::Slice<std::uint8_t const> path, std::int64_t mtime) const override {
			// Preserve the platform-specific file clock used in existing caches.
			return fs::last_write_time(assets::path(path)).time_since_epoch().count() == mtime;
		}

		library::ChartText const& chart_text() const noexcept override { return chartLocale(); }

		void link_song(catalog::SongIndex const& index, SongPtr const& song) const override {
			catalog::linkSong(index, song);
		}

		void copy_collator() override {
			collator.reset(UnicodeUtil::m_sortCollator->clone());
			if (!collator) throw std::runtime_error("unicode/error: Cannot copy song list collator");
		}

		// Native ordering of equivalent ICU keys determines cover numbers.
		rust::Vec<std::size_t> export_order(rust::Slice<library::ExportSong const> metadata) const override {
			std::vector<icu::UnicodeString> keys;
			keys.reserve(metadata.size());
			for (auto const& row: metadata) {
				auto artist = icu::StringPiece(row.artist_key.data(), static_cast<std::int32_t>(row.artist_key.size()));
				keys.push_back(icu::UnicodeString::fromUTF8(artist));
			}
			rust::Vec<std::size_t> order;
			order.reserve(metadata.size());
			for (std::size_t i = 0; i < metadata.size(); ++i) order.push_back(i);
			std::sort(order.begin(), order.end(), [&](std::size_t a, std::size_t b) {
				icu::ErrorCode error;
				auto result = collator->compare(keys[a], keys[b], error);
				if (!error.isSuccess()) throw std::runtime_error("unicode/error: Sorting comparison error in CmpByField<std::string> ");
				return result == UCOL_LESS;
			});
			return order;
		}
	};
}

std::unique_ptr<library::Visitor> library::make_visitor() {
	return std::make_unique<FolderVisitor>();
}
