#include "dialog.hh"

Dialog::Dialog(std::string const& text) :
	m_text(text),
	m_dialog(findFile("warning.svg")),
	m_svgText(findFile("dialog_txt.svg"), config["graphic/text_lod"].f())
{
	m_dialog.dimensions.screen_top(-0.1f);
}

void Dialog::draw(Window& window) {
	auto layout = m_motion->layout();
	m_dialog.dimensions.fixed_height(layout.height).right_at(layout.right).screen_top(layout.top);
	m_dialog.draw(window);
	m_svgText.dimensions.right_at(layout.text_right).screen_top(layout.text_top);
	m_svgText.draw(window, m_text);
}
