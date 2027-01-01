// Saves on memory cards for Rust, which plays the card.
#include "keeper.h"

#include <new>
#include <stdlib.h>
#include <string.h>

struct KeeperAsks { // as in keeping.rs
    int32_t what, card, file;
    uint32_t bytes;
    void *at;
    uint16_t pages[play::PAGES];
};
struct KeeperSees { // as in keeping.rs
    int32_t card, slot, count, need;
    struct { int32_t what, card, slot; uint32_t serial, seconds; int32_t level; char name[32]; } found[4];
};

extern "C" {
play::Keeper *kept_new(uint32_t story, uint32_t state, uint32_t most, const void *icon, uint32_t icon_bytes, const void *icon_sys, uint32_t icon_sys_bytes) {
    auto *k = new play::Keeper();
    play::keeper_start(*k, {story, state, calloc(most, 1), most, icon, icon_sys, icon_bytes, icon_sys_bytes});
    return k;
}
void kept_free(play::Keeper *k) {
    free(k->files.room);
    delete k;
}
void kept_save(play::Keeper *k, void *save, uint32_t bytes, bool shows) { play::keeper_save(*k, save, bytes, shows); }
void kept_load(play::Keeper *k) { play::keeper_load(*k); }
void kept_pick(play::Keeper *k, int32_t which) { play::keeper_load(*k, which); }
void kept_list(play::Keeper *k) { play::keeper_list(*k); }
void kept_agree(play::Keeper *k) { play::keeper_agree(*k); }
void kept_format(play::Keeper *k) { play::keeper_format(*k); }
void kept_sees(const play::Keeper *k, KeeperSees *s) {
    const play::CardView &v = k->view;
    *s = {v.card, v.slot, v.count, int32_t(v.need), {}};
    for (int i = 0; i < v.count && i < 4; ++i) {
        const play::Found &f = v.found[i];
        s->found[i] = {f.what, f.card, f.slot, f.serial, f.title.seconds, f.title.level, {}};
        memcpy(s->found[i].name, f.title.name, sizeof f.title.name);
    }
}
bool kept_next(play::Keeper *k, KeeperAsks *a) {
    play::CardDo d;
    if (!play::keeper_next(*k, d)) return false;
    *a = {d.what, d.card, int32_t(d.file), d.bytes, d.at, {}};
    if (d.pages) memcpy(a->pages, d.pages, sizeof a->pages);
    return true;
}
void kept_told(play::Keeper *k, int32_t result) { play::keeper_told(*k, result); }
int32_t kept_news(const play::Keeper *k) { return int32_t(k->news); }
bool kept_works(const play::Keeper *k) { return play::keeper_works(*k); }
const void *kept_room(const play::Keeper *k) { return k->files.room; }
}
