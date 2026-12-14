#pragma once

#include <chrono>
#include <limits>
#include <string>
#include <type_traits>

/** Limit val to range [min, max] **/
template <typename T> constexpr T clamp(T val, T min = 0, T max = 1) {
	return (val < min) ? min : (val > max) ? max : val;
}

/** A convenient way for getting NaNs **/
static inline constexpr double getNaN() { return std::numeric_limits<double>::quiet_NaN(); }

/** A convenient way for getting infs **/
static inline constexpr double getInf() { return std::numeric_limits<double>::infinity(); }

std::string timeFormat(std::chrono::seconds const& unixtime, std::string const& format, bool utc = false);

/** Templated conversion from strongly typed enums to the underlying type. **/
template <typename E>
constexpr auto to_underlying(E e) noexcept -> std::enable_if_t<std::is_enum<E>::value, std::underlying_type_t<E>> {
	return static_cast<std::underlying_type_t<E>>(e);
}
