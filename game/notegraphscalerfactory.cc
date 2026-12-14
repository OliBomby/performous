#include "notegraphscalerfactory.hh"

#include "dynamicnotegraphscaler.hh"
#include "fixednotegraphscaler.hh"

NoteGraphScalerFactory::NoteGraphScalerFactory(Config& configuration)
: _configuration(configuration)
{
}

NoteGraphScalerPtr NoteGraphScalerFactory::create(VocalTrack const& vocal) const {
	auto mode = _configuration["game/notegraphscalingmode"].ui();
	if (notegraph::fixed(mode, vocal.high - vocal.low))
		return std::make_shared<FixedNoteGraphScaler>();
	return std::make_shared<DynamicNoteGraphScaler>();
}
