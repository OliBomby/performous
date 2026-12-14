#pragma once

#include "animvalue.hh"
#include "texture.hh"
#include "performous-core/src/playback.rs.h"
#include <string>

/// class for playing videos
class Video {
  public:
	/// opens given video file
	Video(fs::path const& videoFile, double videoGap = 0.0);
	void prepare(double time);  ///< Load the current video frame into a texture
	void render(Window&, double time);  ///< Render the prepared video frame
	/// returns Dimensions of video clip
	Dimensions const& dimensions() const { return m_texture.dimensions; }

  private:
	rust::Box<playback::VideoReader> m_reader;
	Texture m_texture;
	double m_textureTime = 0.0;
	AnimValue m_alpha;
};
