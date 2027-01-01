// What the player has put down (docs/invariants.md, 27; proofs/tla/Drop.tla): a few piles, the oldest first, each of one kind of thing.
// They lie for as long as the player is near, and for some hours of the story after that.
#include <math.h>
#include <string.h>

#include "story.h"

namespace story {

namespace {
constexpr float LIES_FOR = 5.0f / 24; // days: ten minutes of play at the usual speed of the clock
constexpr float PER_DAY = 2048, BESIDE = 60; // units: so near it is one pile
constexpr float GRID = 4;             // the map is wider than 16 bits
int16_t on_grid(float v) { return int16_t(to_whole((v < 0 ? v - GRID / 2 : v + GRID / 2) / GRID)); }
uint16_t part(float left) { return left >= 1 ? 0xffff : left <= 0 ? 0 : uint16_t(1 + left * 65533); } // only the new one is 1, only the broken one 0
float left_of(const LaidNow &l) { return l.left == 0xffff ? 1.0f : l.left ? float(l.left) / 65534 : 0.0f; }
} // namespace

void laid_at(const LaidNow &l, float at[3]) {
    for (int k = 0; k < 3; ++k) at[k] = float(l.at[k]) * GRID;
}

static uint16_t today(const Story &s) {
    const Form days = table<Form>(s.file, KNOWN)[DAYS];
    return s.is(days, Kind::GLOBAL) ? uint16_t(to_whole(fmodf(s.globals[s.index(days)], 65536 / PER_DAY) * PER_DAY)) : 0; // a script may have set any day
}

void Story::laid_away(int i) {
    LaidNow *l = state->laid_now;
    memmove(l + i, l + i + 1, size_t(--state->laid - i) * sizeof *l);
}

// The player leaves `from`: what was near there waits from now on. What nobody has come near for so long is gone.
void Story::laid_wait(Form from) {
    const uint16_t now = today(*this);
    for (int i = state->laid - 1; i >= 0; --i) {
        LaidNow &l = state->laid_now[i];
        if (near(l.place, from)) l.when = now;
        else if (uint16_t(now - l.when) >= uint16_t(LIES_FOR * PER_DAY)) laid_away(i);
    }
}

int Story::lay(Form item, int n) {
    const Form me = table<Form>(file, KNOWN)[PLAYER];
    if (!stands || needed(item) || n <= 0 || !is(state->place, Kind::PLACE)) return 0;
    const PlacedNow &here = placed_now(me);
    const float left = condition(me, item);
    LaidNow l{item, 0, state->place, 0xffff, {on_grid(here.at[0]), on_grid(here.at[1]), on_grid(here.at[2])}, today(*this)};
    State &s = *state;
    int at = -1;
    for (int i = 0; i < s.laid && at < 0; ++i) {
        float there[3];
        laid_at(s.laid_now[i], there);
        const float x = there[0] - here.at[0], y = there[1] - here.at[1], z = there[2] - here.at[2];
        if (s.laid_now[i].item == item && near(s.laid_now[i].place) && x * x + y * y + z * z < BESIDE * BESIDE) at = i;
    }
    if (at >= 0 && n > 0xffff - s.laid_now[at].count) n = 0xffff - s.laid_now[at].count;
    if ((n = -give(me, item, -n)) <= 0) return 0;
    if (!count_of(me, item)) l.left = part(left); // the used one goes last
    if (at >= 0) {
        LaidNow &pile = s.laid_now[at];
        pile.count = uint16_t(pile.count + n);
        if (l.left < pile.left) pile.left = l.left;
        return n;
    }
    if (s.laid == LAID_MOST) {
        const int goes = laid_goes();
        if (near(s.laid_now[goes].place)) want(Do::FULL, me, FULL_GROUND);
        laid_away(goes);
    }
    l.count = uint16_t(n);
    s.laid_now[s.laid++] = l;
    return n;
}

// For the next one: the oldest that nobody could see, or else the cheapest, and of those the oldest.
int Story::laid_goes() const {
    int cheap = 0;
    const auto worth = [&](int i) { return float(table<Item>(file, ITEMS)[index(state->laid_now[i].item)].value) * float(state->laid_now[i].count); };
    for (int i = 0; i < state->laid; ++i) {
        if (!near(state->laid_now[i].place)) return i;
        if (worth(i) < worth(cheap)) cheap = i;
    }
    return cheap;
}

bool Story::take_laid(int i) {
    if (i < 0 || i >= state->laid) return false;
    const Form me = table<Form>(file, KNOWN)[PLAYER];
    LaidNow &l = state->laid_now[i];
    const Form item = l.item;
    const float left = left_of(l);
    const int n = give(me, item, l.count);
    if (n <= 0) return false;
    if (!(l.count = uint16_t(l.count - n))) laid_away(i), worn_goes(me, item, left); // otherwise no more fits into the bag
    came(me, item), hear();
    return true;
}

} // namespace story
