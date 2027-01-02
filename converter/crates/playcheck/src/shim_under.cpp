// The bodies of those whose clothes were taken (runtime/play/under.h), driven as `ee/game.cpp` drives them: for under.rs.
#include "playing.h"
#include "under.h"

#include <stdlib.h>
#include <string.h>

using story::Form;

namespace {
struct Wardrobe {
    play::Under under;
    const uint8_t *file;
};
const UnderBody &entry(const UnderHeader *f, uint32_t i) { return reinterpret_cast<const UnderBody *>(f + 1)[i]; }
const ActorHeader *body_at(const uint8_t *file, const UnderBody &e) { return reinterpret_cast<const ActorHeader *>(file + e.sector * UNDER_SECTOR); }
} // namespace

extern "C" {
// Null when the engine takes the whole file beside these casts; `wrong`: the entry it does not take.
const char *under_ffi_check(const void *file, uint32_t size, const void *const *casts, uint32_t count, uint32_t *wrong) {
    const auto *f = static_cast<const UnderHeader *>(file);
    *wrong = ~0u;
    if (size < UNDER_HEAD) return "under: no table";
    if (const char *problem = under_check(f, size)) return problem;
    for (uint32_t i = 0; i < f->count; ++i) {
        const UnderBody &e = entry(f, i);
        *wrong = i;
        if (e.place >= count) return "under: a place that is not there";
        const ActorHeader *own = pack_body(static_cast<const PackHeader *>(casts[e.place]), e.body);
        if (!own) return "under: a body that is not in its cast";
        const ActorHeader *body = body_at(static_cast<const uint8_t *>(file), e);
        if (const char *problem = actor_check(body, e.bytes)) return problem;
        if (!under_alike(own, body)) return "under: other bones or movements than those of the dressed body";
    }
    return nullptr;
}

void *under_ffi_open(const void *file, uint32_t size) {
    if (size < UNDER_HEAD || under_check(static_cast<const UnderHeader *>(file), size)) return nullptr;
    auto *w = static_cast<Wardrobe *>(calloc(1, sizeof(Wardrobe)));
    w->under.file = static_cast<const UnderHeader *>(file), w->file = static_cast<const uint8_t *>(file);
    return w;
}
void under_ffi_close(void *w) { free(w); }

// As `dress` does, where only `fit` bodies have room. Returns how many are asked for.
uint32_t under_ffi_dress(void *wardrobe, const Playing *p, uint32_t fit) {
    auto *w = static_cast<Wardrobe *>(wardrobe);
    uint16_t wants[UNDER_AT_ONCE];
    const uint32_t n = play::under_wants(p->game, w->under, wants);
    for (uint32_t i = 0; i < n; ++i) w->under.read[i] = {wants[i], i < fit ? body_at(w->file, entry(w->under.file, wants[i])) : nullptr};
    return w->under.count = n;
}
// A place is entered: what `load` does before it.
void under_ffi_left(void *w) { play::under_left(static_cast<Wardrobe *>(w)->under); }
int under_ffi_turn(void *wardrobe, const Playing *p) { return play::under_turn(p->game, static_cast<Wardrobe *>(wardrobe)->under); }
// The entry that somebody in the list of people is drawn from; -1: their own body; -2: nobody draws them.
int under_ffi_drawn(const void *wardrobe, const Playing *p, Form who) {
    const auto *w = static_cast<const Wardrobe *>(wardrobe);
    for (uint32_t i = 0; i < play::PEOPLE; ++i) {
        if (p->game.people.list[i].who != who) continue;
        const ActorHeader *body = play::under_body(p->game, w->under, i);
        for (uint32_t k = 0; body && k < w->under.file->count; ++k)
            if (body == body_at(w->file, entry(w->under.file, k))) return int(k);
        return -1;
    }
    return -2;
}
int under_ffi_of(const void *wardrobe, const Playing *p, Form who) {
    const uint16_t e = play::under_of(p->game, static_cast<const Wardrobe *>(wardrobe)->under, who);
    return e == NO_UNDER ? -1 : int(e);
}
uint32_t under_ffi_wants(const void *wardrobe, const Playing *p, uint16_t *out) {
    return play::under_wants(p->game, static_cast<const Wardrobe *>(wardrobe)->under, out);
}
// Somebody comes by a thing (`n` > 0) or loses it, as a menu gives and takes.
// The place that somebody travels to is entered, and no picture of it was made yet.
void under_ffi_arrive(Playing *p) {
    if (p->game.travels) playing_load(p);
}
void under_ffi_give(Playing *p, Form who, Form item, int n) { p->game.story.give(who, item, n); }
} // extern "C"
