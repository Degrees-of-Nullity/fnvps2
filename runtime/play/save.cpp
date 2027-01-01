#include "save.h"
#include "crc.h"
#include "lz4.h"
#include "play.h"
#include "scratch.h"

#include <stddef.h>
#include <string.h>

namespace play {

namespace {

// Most of a state is as in a new game: what is left of it after this is nearly all zeros.
void against_new(const story::Header *file, void *state, void *work) {
    story::Story fresh;
    fresh.open(file, work);
    fresh.begin();
    const uint32_t words = story::Story::needs(file) / 4;
    uint32_t *a = static_cast<uint32_t *>(state);
    for (const uint32_t *b = static_cast<const uint32_t *>(work), *const end = b + words; b != end;) *a++ ^= *b++;
}

} // namespace

bool save_can(const Game &g) {
    const story::State &s = *g.story.state;
    // The book and its pages for a new level are pages too (20.4): one who saves has left them, for a load closes them.
    if (!g.room || g.travels || g.aiming.state != Aiming::OFF || g.menus.page == Page::CONTAINER || g.menus.page == Page::BOOK || g.menus.page == Page::LEARN || g.menus.page == Page::PERKS || g.menus.page == Page::LOCK || g.menus.page == Page::HACK || g.menus.page == Page::REST || g.menus.own == Page::REST || s.menu || s.boxes || s.talk.who || g.eyes.sight || g.story.persons[0].seat || !g.me.grounded || g.dying > 0 || g.battle.arms.reload > 0 || g.battle.arms.lands > 0 || g.battle.arms.winds > 0 || blast_waits(g) || (g.sever.piece.active && !g.sever.piece.resting)) return false;
    for (const Knocked &k : g.battle.knocked)
        if (k.form) return false;
    // Match the reference engine's player_in_combat (awareness.rs:1673) / fight_reaches_player (awareness.rs:1811): only active loaded living walkers block saving.
    // A walker without loaded ground (w.waits) still blocks if it sees or actively attacks the player (land_sees reaches 48 units past land_ground).
    for (uint32_t i = 0; i < PEOPLE; ++i) {
        const Walker &w = g.people.list[i];
        if (!w.who || !g.story.visible(w.who)) continue;
        if (g.story.placed_now(w.who).flags & (story::DEAD | story::GHOST | story::ASLEEP)) continue;
        if (g.story.value(w.who, story::HEALTH) <= 0) continue;
        if (g.story.person(w.who)->enemy != player(g)) continue;
        const Foe &f = g.battle.foes[i];
        if (w.waits && !(f.who == w.who && f.enemy == player(g) && (f.sees || f.doing == Foe::SHOOTS || f.doing == Foe::STRIKES || f.doing == Foe::THROWS))) continue;
        if (f.who == w.who && f.enemy == player(g) && f.doing == Foe::FLEES && f.strike >= LETS_SAVE && f.turned >= LETS_SAVE) continue;
        return false;
    }
    return true;
}

void save_copy(const Game &g, void *to) {
    const story::State *s = g.story.state;
    memcpy(to, static_cast<const void *>(s), story::Story::needs(g.story.file));
    const auto in_copy = [&](story::PlacedNow &now) { return reinterpret_cast<story::PlacedNow *>(static_cast<uint8_t *>(to) + (reinterpret_cast<const uint8_t *>(&now) - reinterpret_cast<const uint8_t *>(s))); };
    for (int i = 0; i < g.solid_count; ++i)
        if (g.solids[i].shuts) in_copy(g.story.placed_now(g.solids[i].form))->flags &= uint16_t(~story::OPEN);
    blast_keep(g, *static_cast<story::State *>(to));
}

uint32_t save_make(const Game &g, uint32_t story, void *to, void *work, uint32_t *table) {
    const uint32_t state = story::Story::needs(g.story.file);
    // The packed bytes go behind the header; until then their place serves for the new game.
    uint8_t *const packed = static_cast<uint8_t *>(to) + sizeof(SaveHeader);
    save_copy(g, work);
    against_new(g.story.file, work, packed);
    SaveHeader &h = *static_cast<SaveHeader *>(to);
    h = {};
    memcpy(h.magic, "SAVE", 4);
    h.version = SAVE_VERSION;
    h.story = story, h.state = state;
    memcpy(h.feet, g.me.feet, sizeof h.feet);
    h.yaw = g.me.yaw, h.pitch = g.me.pitch;
    h.turning = g.menus.options.turning, h.swapped = g.menus.options.swapped, h.subtitles = g.menus.options.subtitles;
    h.effects = uint8_t(g.menus.options.effects + 1), h.music = uint8_t(g.menus.options.music + 1);
    h.zero[0] = g.menus.options.shake ? 1 : 2;
    h.zero[1] = g.menus.ended ? 1 : 0;
    h.zero[2] = g.menus.options.hints ? 1 : 2;
    h.zero[3] = g.hints.learned & 0x3Fu;
    h.zero[4] = g.menus.options.lock ? 1 : 2;
    h.zero[5] = uint8_t(g.menus.options.level + 1);
    h.zero[6] = g.menus.options.day_night ? 1 : 2;
    h.out = g.battle.arms.out;
    const story::State &now = *g.story.state;
    memcpy(h.title.name, now.player.name, sizeof h.title.name - 1);
    h.title.seconds = now.clock / 8192, h.title.level = now.player.level;
    h.title.place = g.story.placed_now(player(g)).place;
    const Quick &q = g.menus.quick;
    memcpy(h.title.quick, q.weapon, sizeof q.weapon);
    h.title.aid = q.aid, h.title.last = q.last, h.title.told = q.told;
    h.bytes = uint32_t(sizeof h) + lz4_pack(static_cast<const uint8_t *>(work), state, packed, table);
    save_number(h, 0);
    return h.bytes;
}

void save_number(SaveHeader &h, uint32_t serial) {
    h.serial = serial;
    h.sum = crc32(&h.bytes, h.bytes - uint32_t(offsetof(SaveHeader, bytes)));
}

bool save_whole(const void *from, uint32_t bytes) {
    const SaveHeader &h = *static_cast<const SaveHeader *>(from);
    return bytes >= sizeof h && memcmp(h.magic, "SAVE", 4) == 0 && h.bytes > sizeof h && h.bytes <= bytes && h.sum == crc32(&h.bytes, h.bytes - uint32_t(offsetof(SaveHeader, bytes)));
}

bool save_good(const void *from, uint32_t bytes, uint32_t story, uint32_t state) {
    const SaveHeader &h = *static_cast<const SaveHeader *>(from);
    return bytes >= sizeof h && h.version == SAVE_VERSION && h.story == story && h.state == state && save_whole(from, bytes);
}

void save_take(Game &g, const story::Header *file, void *memory, const void *from, void *work) {
    const SaveHeader &h = *static_cast<const SaveHeader *>(from);
    const bool l1_held = g.lock.l1;
    play_open(g, file, memory);
    const uint8_t *packed = static_cast<const uint8_t *>(from) + sizeof h;
    Lz4 z = lz4_start(packed, h.bytes - uint32_t(sizeof h), static_cast<uint8_t *>(memory), h.state);
    lz4_go(z, z.in_end, z.out_end);
    against_new(file, memory, work);
    // Who dies before the first calm moment comes back to this one (law 12.29).
    memcpy(g.kept, memory, h.state);
    g.keeps = 1;
    g.story.resume();
    const auto loud = [](uint8_t v) { return v ? uint8_t(v - 1) : LOUDNESS; };
    g.menus.options = {h.turning, h.swapped != 0, h.subtitles != 0, loud(h.effects), loud(h.music), h.zero[0] != 2, h.zero[2] != 2, h.zero[4] != 2, uint8_t(h.zero[5] - 1) < story::LEVELS ? uint8_t(h.zero[5] - 1) : story::USUAL_LEVEL, h.zero[6] != 2};
    g.menus.ended = h.zero[1] != 0;
    Quick &q = g.menus.quick;
    memcpy(q.weapon, h.title.quick, sizeof q.weapon);
    q.aid = h.title.aid, q.last = h.title.last, q.told = h.title.told;
    quick_right(q, g.story);
    hints_clear_fight(g.hints);
    g.hints.count[4] = 0; // wait hint may show once again after each load if not learned (24.9)
    g.hints.learned = h.zero[3] & 0x3Fu;
    g.hints.enabled = g.menus.options.hints;
    lock_drop_load(g.lock, l1_held);
    g.calm_since = 0.0f;
    g.ending_won = ending_check(g.story);
    weapon_resume(g, h.out != 0);
    play_resume(g, h.feet, h.yaw, h.pitch);
    g.by_hand = true;
}

} // namespace play
