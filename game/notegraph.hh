#pragma once

#include "animvalue.hh"
#include "texture.hh"
#include "notes.hh"
#include "dynamicnotegraphscaler.hh"

class Song;
class Database;
class Window;

/// handles drawing of notes and waves
class NoteGraph {
  public:
	/// constructor
	NoteGraph(VocalTrack const& vocal, NoteGraphScalerPtr const&);
	rust::Slice<notegraph::Note const> chart() const {
		return {m_scaler->notes.data(), m_scaler->notes.size()};
	}
	void draw(Window&, double time, Database const& database, notegraph::SingerPosition position);

  private:
	/// draw notebars
	void drawNotes(Window&, notegraph::Placement const&);
	/// draw waves (what players are singing)
	void drawWaves(Window&, Database const& database);
	float barHeight();
	float waveThickness();

	VocalTrack const& m_vocal;
	Texture m_notelines;
	Texture m_wave;
	Texture m_star;
	Texture m_star_hl;
	Texture m_notebar;
	Texture m_notebar_hl;
	Texture m_notebarfs;
	Texture m_notebarfs_hl;
	Texture m_notebargold;
	Texture m_notebargold_hl;
	notegraph::Staff m_staff{};
	AnimValue m_nlTop, m_nlBottom;
	notegraph::View m_view{};
	rust::Vec<notegraph::Vertex> m_waveVertices;
	const NoteGraphScalerPtr m_scaler;
};

