#include "transform.hh"

#include "window.hh"

Transform::Transform(Window& window, display::Matrix const& m)
 : m_window(window) {
	if (window.m_transforms.push(display::Layer::Model, m)) window.updateTransforms();
}

Transform::~Transform() {
	if (m_window.m_transforms.pop(display::Layer::Model)) m_window.updateTransforms();
}
