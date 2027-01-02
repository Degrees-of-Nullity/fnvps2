#include "under.h"

#include <string.h>

const char *under_check(const UnderHeader *f, uint32_t size) {
    if (size < sizeof(UnderHeader) || memcmp(f->magic, "UNDR", 4) != 0) return "under: no such file";
    if (f->version != 1) return "under: another version";
    if (f->bytes != size || f->count > UNDER_MOST || size < sizeof(UnderHeader) + f->count * sizeof(UnderBody)) return "under: cut short";
    const auto *e = reinterpret_cast<const UnderBody *>(f + 1);
    for (uint32_t i = 0; i < f->count; ++i) {
        if (!e[i].without[0] && !e[i].without[1] && !e[i].without[2]) return "under: a body that lacks nothing";
        if (e[i].bytes < sizeof(ActorHeader) || e[i].sector < UNDER_HEAD / UNDER_SECTOR || e[i].sector > size / UNDER_SECTOR ||
            e[i].bytes > size - e[i].sector * UNDER_SECTOR)
            return "under: a body outside";
    }
    return nullptr;
}

bool under_alike(const ActorHeader *a, const ActorHeader *b) {
    if (a->bones != b->bones || a->animations != b->animations) return false;
    const auto *p = actor_table<ActorBone>(a, a->bone_offset), *q = actor_table<ActorBone>(b, b->bone_offset);
    for (uint32_t i = 0; i < a->bones; ++i)
        if (p[i].parent != q[i].parent || p[i].role != q[i].role || memcmp(p[i].at, q[i].at, sizeof p[i].at) != 0) return false;
    const auto *m = actor_table<ActorAnimation>(a, a->animation_offset), *n = actor_table<ActorAnimation>(b, b->animation_offset);
    for (uint32_t i = 0; i < a->animations; ++i)
        if (m[i].role != n[i].role || m[i].poses != n[i].poses || m[i].rate != n[i].rate) return false;
    return true;
}

namespace play {
using story::Form;

namespace {
const UnderBody *entries(const Under &u) { return reinterpret_cast<const UnderBody *>(u.file + 1); }

bool listed(const uint16_t *list, uint32_t n, uint16_t entry) {
    for (uint32_t i = 0; i < n; ++i)
        if (list[i] == entry) return true;
    return false;
}
} // namespace

uint16_t under_of(const Game &g, const Under &u, Form who) {
    const story::Story &s = g.story;
    if (!u.file || !who) return NO_UNDER;
    const Form base = s.base_of(who);
    if (!s.is(base, story::Kind::PERSON)) return NO_UNDER;
    const uint16_t body = story::table<story::Person>(s.file, story::PERSONS)[s.index(base)].body;
    uint16_t best = NO_UNDER;
    int most = 0;
    for (uint32_t i = 0; i < u.file->count; ++i) {
        const UnderBody &e = entries(u)[i];
        if (e.body != body || int(e.place) != g.number) continue;
        int lacks = 0;
        bool all = true;
        for (const Form f : e.without)
            if (f) all = all && s.count_of(who, f) <= 0, ++lacks;
        if (all && lacks > most) best = uint16_t(i), most = lacks;
    }
    return best;
}

uint32_t under_wants(const Game &g, const Under &u, uint16_t out[UNDER_AT_ONCE]) {
    if (!u.file) return 0;
    struct Need {
        uint16_t entry;
        float far;
    } need[UNDER_AT_ONCE + PEOPLE];
    uint32_t n = 0;
    const auto needs = [&](Form who, const float *at) {
        const uint16_t entry = under_of(g, u, who);
        if (entry == NO_UNDER) return;
        float far = 0;
        for (int k = 0; k < 3; ++k) far += (at[k] - g.me.feet[k]) * (at[k] - g.me.feet[k]);
        for (uint32_t i = 0; i < u.count; ++i)
            if (u.read[i].entry == entry) far = u.read[i].body ? -1.0f : 1e30f; // what fits stays; what did not sits last
        uint32_t k = 0;
        while (k < n && need[k].entry != entry) ++k;
        if (k < n && need[k].far <= far) return;
        if (k == n && n < UNDER_AT_ONCE + PEOPLE) ++n;
        else if (k == n && need[--k].far <= far) return;
        for (; k > 0 && far < need[k - 1].far; --k) need[k] = need[k - 1];
        need[k] = {entry, far};
    };
    for (const Walker &w : g.people.list) // those of the place are there before the first picture (play_arrive)
        if (w.who) needs(w.who, w.body.feet);
    if (n > UNDER_AT_ONCE) n = UNDER_AT_ONCE;
    for (uint32_t i = 0; i < n; ++i) out[i] = need[i].entry;
    // Room that nobody needs goes to those that were there: who walks away from somebody and comes back does not wait for the disc again.
    for (uint32_t i = 0; i < u.count && n < UNDER_AT_ONCE; ++i)
        if (u.read[i].body && !listed(out, n, u.read[i].entry) && int(entries(u)[u.read[i].entry].place) == g.number) out[n++] = u.read[i].entry;
    return n;
}

bool under_turn(const Game &g, Under &u) {
    constexpr uint32_t EACH = 8, REST = 20 * 30; // pictures
    if (!u.file) return false;
    if (u.rest) --u.rest;
    bool look = u.turn++ % EACH == 0;
    for (uint32_t i = 0; i < PEOPLE; ++i) look = look || g.people.list[i].who != u.who[i];
    if (!look) return false;
    bool lost = false;
    for (uint32_t i = 0; i < PEOPLE; ++i) {
        const Form who = g.people.list[i].who;
        const uint16_t wears = under_of(g, u, who);
        lost = lost || (who && who == u.who[i] && wears != u.wears[i]);
        u.who[i] = who, u.wears[i] = wears;
    }
    if (u.rest && !lost && u.count == UNDER_AT_ONCE) return false;
    uint16_t wants[UNDER_AT_ONCE], has[UNDER_AT_ONCE];
    for (uint32_t i = 0; i < u.count; ++i) has[i] = u.read[i].entry;
    const uint32_t n = under_wants(g, u, wants);
    for (uint32_t i = 0; i < n; ++i)
        if (!listed(has, u.count, wants[i])) return u.rest = REST, true;
    return false;
}

void under_left(Under &u) {
    for (uint32_t i = 0; i < PEOPLE; ++i) u.who[i] = 0, u.wears[i] = NO_UNDER;
    u.count = u.turn = u.rest = 0;
}

const ActorHeader *under_body(const Game &g, const Under &u, uint32_t i) {
    if (!u.file || i >= PEOPLE || !u.who[i] || u.who[i] != g.people.list[i].who || u.wears[i] == NO_UNDER) return nullptr;
    for (uint32_t k = 0; k < u.count; ++k)
        if (u.read[k].entry == u.wears[i]) return u.read[k].body;
    return nullptr;
}
} // namespace play
