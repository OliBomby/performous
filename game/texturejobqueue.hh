#pragma once

#include "assets.hh"
#include "image.hh"

#include <cstdint>
#include <exception>
#include <functional>
#include <map>
#include <mutex>
#include <utility>

/// Rust owns the worker, queue and decoded pixels.
/// Only the calling thread invokes the upload callbacks.
class TextureJobQueue {
public:
	using Ticket = std::uint64_t;
	using ApplyFunc = std::function<void (textures::Raster& bitmap)>;

	TextureJobQueue() = default;
	TextureJobQueue(TextureJobQueue const&) = delete;
	TextureJobQueue& operator=(TextureJobQueue const&) = delete;

	rust::Box<textures::Prefetch> prefetch(rust::Slice<std::uint8_t const> path) const {
		return m_worker->prefetch(path);
	}

	Ticket push(fs::path const& name, ApplyFunc apply) {
		std::lock_guard<std::mutex> lock(m_mutex);
		auto ticket = m_worker->jobs().enqueue(assets::bytes(name.u8string()));
		m_callbacks.emplace(ticket, std::move(apply));
		return ticket;
	}

	void remove(Ticket ticket) {
		std::lock_guard<std::mutex> lock(m_mutex);
		m_worker->jobs().cancel(ticket);
		m_callbacks.erase(ticket);
	}

	void apply() {
		// Keep the target alive until the upload returns. The decoder uses
		// a separate lock and can continue loading throughout the upload.
		std::lock_guard<std::mutex> lock(m_mutex);
		std::exception_ptr failure;
		for (auto& frame: m_worker->jobs().take_ready()) {
			auto callback = m_callbacks.extract(frame.ticket);
			if (callback.empty()) continue;
			try {
				callback.mapped()(frame);
			} catch (...) {
				// Finish the batch before propagating the first upload failure.
				if (!failure) failure = std::current_exception();
			}
		}
		if (failure) std::rethrow_exception(failure);
	}

private:
	std::mutex m_mutex;
	std::map<Ticket, ApplyFunc> m_callbacks;
	// Join before destroying the callback map and its lock.
	rust::Box<textures::Worker> m_worker = textures::worker();
};
