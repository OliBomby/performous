#pragma once

#include "texture.hh"
#include "notes.hh"
#include "performous-core/src/graph.rs.h"

class Song;
class Database;
class Window;

/// handles drawing of notes and waves
class NoteGraph {
  public:
	/// constructor
	explicit NoteGraph(VocalTrack& vocal);
	rust::Slice<charts::SungNote const> chart() const {
		return {m_vocal.line.notes.data(), m_vocal.line.notes.size()};
	}
	void draw(Window&, double time, Database const& database, notegraph::SingerPosition position);

  private:
	/// draw notebars
	void drawNotes(Window&, notegraph::StaffFrame const&);
	/// draw waves (what players are singing)
	void drawWaves(Window&, Database const& database, notegraph::StaffFrame const&);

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
	rust::Box<notegraph::Graph> m_graph;
	rust::Vec<notegraph::Vertex> m_waveVertices;
};

