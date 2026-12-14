#pragma once

#include "assets.hh"
#include "image.hh"

#include <cstdint>
#include <exception>
#include <functional>
#include <map>
#include <mutex>
#include <thread>
#include <utility>

/// Native decoder and OpenGL callbacks. Rust owns the queue and all pixels.
/// Only the calling thread invokes the upload callbacks.
class TextureJobQueue {
public:
	using Ticket = std::uint64_t;
	using LoadFunc = std::function<void (Bitmap& bitmap, fs::path const& name)>;
	using ApplyFunc = std::function<void (Bitmap& bitmap)>;

	explicit TextureJobQueue(LoadFunc load): m_load(std::move(load)), m_thread(&TextureJobQueue::run, this) {}
	~TextureJobQueue() {
		m_jobs->stop();
		m_thread.join();
	}
	TextureJobQueue(TextureJobQueue const&) = delete;
	TextureJobQueue& operator=(TextureJobQueue const&) = delete;

	Ticket push(fs::path const& name, ApplyFunc apply) {
		std::lock_guard<std::mutex> lock(m_mutex);
		auto ticket = m_jobs->enqueue(assets::bytes(name.u8string()));
		m_callbacks.emplace(ticket, std::move(apply));
		return ticket;
	}

	void remove(Ticket ticket) {
		std::lock_guard<std::mutex> lock(m_mutex);
		m_jobs->cancel(ticket);
		m_callbacks.erase(ticket);
	}

	void apply() {
		// Keep the target alive until the upload returns. The decoder uses
		// a separate lock and can continue loading throughout the upload.
		std::lock_guard<std::mutex> lock(m_mutex);
		std::exception_ptr failure;
		for (auto& frame: m_jobs->take_ready()) {
			auto callback = m_callbacks.extract(frame.ticket);
			if (callback.empty()) continue;
			Bitmap bitmap(std::move(frame));
			try {
				callback.mapped()(bitmap);
			} catch (...) {
				// Finish the batch before propagating the first upload failure.
				if (!failure) failure = std::current_exception();
			}
		}
		if (failure) std::rethrow_exception(failure);
	}

private:
	void run() {
		for (;;) {
			auto work = m_jobs->wait();
			if (!work.ticket) return;
			Bitmap bitmap;
			try {
				m_load(bitmap, assets::path({work.path.data(), work.path.size()}));
				m_jobs->finish(std::move(bitmap).release(work.ticket));
			} catch (std::exception const&) {
				m_jobs->finish(Bitmap().release(work.ticket));
			}
		}
	}

	LoadFunc const m_load;
	std::mutex m_mutex;
	std::map<Ticket, ApplyFunc> m_callbacks;
	rust::Box<textures::Jobs> m_jobs = textures::new_jobs();
	std::thread m_thread;
};
