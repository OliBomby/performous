#include "animvalue.hh"
#include <iostream>
#include <limits>

static Time fakeTime{};
static Time fakeNow() { return fakeTime; }
int main() {
  animclock::now = &fakeNow;
  AnimValue clock;
  clock.setTarget(std::numeric_limits<double>::infinity());
  auto read = [&](double t) {
    fakeTime = Time{} + std::chrono::duration_cast<Clock::duration>(Seconds(t));
    std::cout << "read_at=" << t << " clock=" << clock.get() << '\n';
  };
  read(0.1);    // +0.1
  read(0.2);    // +0.1: samples are per-read intervals
  read(5.2);    // +1.0: long gap capped to one second
  read(35.2);   // +1.0: another long gap capped
}
