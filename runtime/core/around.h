// What is heard by itself: the air of a place, loops that stand somewhere, and what creaks or rustles now and then. The bank says what
// there is (format/sounds.md); here it is decided what of it has a voice. Nothing begins or ends at once, so nothing clicks.
// Knows nothing of the console.
#pragma once
#include "bank.h"

constexpr int BEDS = 2, GOING = BEDS + LOOPS; // voices from SHOTS on. The air has two, half a round apart, and so is wide
static_assert(SHOTS + GOING == VOICES);

struct Going {
    const BankSource *of; // null: the voice is free
    Source source;
    float sides[2], aim[2];
};
struct Around {
    Going going[GOING];
    float wait;             // seconds until the second voice of the air begins
    float look, roll, more; // seconds until it is seen who is near, what stands here has another chance, and what is far off
    float calm;             // 1; less while somebody speaks
    uint32_t random, start, stop;
};
// Whether something of the story is there.
struct There {
    bool (*is)(const void *who, uint32_t form); // null: all is
    const void *who;
};
// Before the first room, and whenever the bank has left one: what was heard is over.
void around_start(Around &);
// After mix_step.
void around_step(Around &, Bank &, Mixer &, const Listener &, float dt, bool spoken, const There &);
// After mix_order: the voices from SHOTS on.
void around_order(const Around &, const Mixer &, VoicesSet &);
void around_sent(Around &);
