#pragma once

#include "texture.hh"
#include "performous-core/src/playback.rs.h"

/// class for playing videos
class Video {
  public:
	/// opens given video file
	explicit Video(library::Chart const& chart);
	void prepare(double time);  ///< Load the current video frame into a texture
	void render(Window&, double time);  ///< Render the prepared video frame
	/// returns textures::Layout of video clip
	textures::Layout const& dimensions() const { return m_texture.dimensions; }

  private:
	rust::Box<playback::VideoReader> m_reader;
	Texture m_texture;
};
