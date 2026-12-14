#include "transform.hh"

#include "window.hh"

Transform::Transform(Window& window, glmath::mat4 const& m)
 : m_window(window) {
	window.multiply(display::Layer::Model, m);
	window.updateTransforms();
}

Transform::~Transform() {
	m_window.m_transforms.pop(display::Layer::Model);
	m_window.updateTransforms();
}
