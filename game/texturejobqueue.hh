#pragma once

#include "assets.hh"
#include "image.hh"

#include <cstdint>
#include <memory>
#include <utility>

class TextureJobQueue {
public:
	using Ticket = std::uint64_t;
	using ApplyFunc = textures::Upload::Apply;

	rust::Box<textures::Prefetch> prefetch(rust::Slice<std::uint8_t const> path) const {
		return m_loader->prefetch(path);
	}

	Ticket push(fs::path const& name, ApplyFunc apply) {
		return m_loader->push(assets::bytes(name.u8string()), std::make_unique<textures::Upload>(std::move(apply)));
	}

	void remove(Ticket ticket) { m_loader->remove(ticket); }
	void apply() { if (auto failure = m_loader->apply()) failure->rethrow(); }

private:
	rust::Box<textures::Loader> m_loader = textures::loader();
};
