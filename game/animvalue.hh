#pragma once

#include "chrono.hh"
#include "util.hh"
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <stdexcept>

#include "performous-core/src/animation.rs.h"

/// class for simple/linear animation/transition of values
class AnimValue {
  public:
	/// constructor
	AnimValue(double value = 0.0, double rate = 1.0): m_value(value), m_target(value), m_rate(rate), m_time(animclock::now()) {}
	/// move animation forward by diff
	void move(double diff) { m_value += diff; }
	/// gets animition target
	double getTarget() const { return m_target; }
	/// sets animation target (end point)
	void setTarget(double target, bool step = false) { m_target = target; if (step) m_value = target; }
	/// sets animation range
	void setRange(double tmin, double tmax) {
		if (tmin > tmax) throw std::logic_error("AnimValue range is reversed");
		m_target = clamp(m_target, tmin, tmax);
	}
	/// hard-sets anim value
	void setValue(double value) { m_value = value; }
	/// set the adjustment rate
	void setRate(double value) { m_rate = value; }
	/// get current anim value
	double get() const {
		m_value = animation::advance(m_value, m_target, m_rate, duration());
		return m_value;
	}

  private:
	double duration() const {
		auto newtime = animclock::now();
		Seconds t = newtime - m_time;
		m_time = newtime;
		return clamp(t.count());
	}
	mutable double m_value;
	double m_target;
	double m_rate;
	mutable Time m_time;
};
