// Picking a lock: the rules alone, angles in degrees. 0: the pin points left, 90 up, 180 right.
#pragma once
#include <stdint.h>

namespace story {

constexpr int LOCK_CLASSES = 5; // very easy to very hard
constexpr int LOCK_NEEDS_KEY = 255;
constexpr float LOCK_OPENS = 90, PIN_TURNS = 180, NEW_PIN_AFTER = 1.45f;

int lock_class(int level);   // LOCK_CLASSES: only the key opens it
float lock_needs(int level); // of the skill

struct LockWork {
    enum Phase : uint8_t { PICKS, WAITS, NO_PINS, OPENED }; // WAITS: a pin broke, the next one is not in yet
    enum News : uint8_t { NOTHING, STOPS, BREAKS, NEW_PIN, OPENS };
    Phase phase;
    int level, pins;
    float skill;
    float pin;                // where it points
    float turn;               // how far the lock is turned, 0 to LOCK_OPENS
    float health;             // of the pin: 1 new, 0 broken
    bool stopped;             // the button is held and the lock does not turn any further
    bool pressed;             // the last step turned the lock: the pin is held fast
    float span_from, span_to; // the pin places at which the lock opens
    float waited;             // seconds since the last break

    void move(float by);
    News step(float seconds, bool held);
};
LockWork lock_work(int level, float skill, int pins, float where); // where: 0 to 1, by chance

} // namespace story
