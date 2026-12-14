#pragma once

#include "assets.hh"

class Backgrounds {
public:
	fs::path getRandom();

private:
	rust::Box<assets::Backgrounds> m_images = assets::backgrounds(*assets::searchPath());
};
