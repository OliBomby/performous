#include "3dobject.hh"

#include "assets.hh"
#include "texture.hh"
#include "graphic/transform.hh"

void Object3d::load(fs::path const& filepath, fs::path const& texturepath, float scale) {
	if (!texturepath.empty()) m_texture = std::make_unique<Texture>(texturepath);
	textures::load_obj(assets::bytes(filepath.u8string()), scale, m_vertices);
}

void Object3d::draw(Window& window) {
	UseShader us(getShader(window, "3dobject"));
	if (m_texture) {
		UseTexture tex(window, *m_texture);
		glutil::VertexArray::drawVertices(GL_TRIANGLES, m_vertices.data(), static_cast<GLsizei>(m_vertices.size()));
	} else {
		glutil::VertexArray::drawVertices(GL_TRIANGLES, m_vertices.data(), static_cast<GLsizei>(m_vertices.size()));
	}
}

void Object3d::draw(Window& window, float x, float y, float z, float s) {
	using namespace glmath;
	Transform trans(window, translate(vec3(x, y, z)) * scale(s));  // Move to position and scale
	draw(window);
}
