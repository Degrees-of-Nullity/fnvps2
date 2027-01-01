// Plain C names for the tests.
#include "clip.h"
#include "combat.h"
#include "door.h"
#include "glow.h"
#include "player.h"
#include "ray.h"
#include "visible.h"
#include <string.h>

struct Fight {
    const RoomHeader *room;
    Nav nav;
    Combat c;
};
// What the tests look at.
struct FightState {
    float me[3], health, down;
    int rounds, wave, broken, shots, hits, standing, reached, puffs, pellets;
    struct { float feet[3], health; int doing; float limbs[LIMBS][3]; } fighters[FIGHTERS];
};

extern "C" {
const char *core_room_check(const RoomHeader *room, uint32_t size) { return room_check(room, size); }
int core_clip(const RoomVertex *in, const Plane *planes, int count, RoomVertex *out) { return clip_triangle(in, planes, count, out); }
void core_place(Player *p, const RoomHeader *room) { player_place(*p, room); }
void core_move(Player *p, const RoomHeader *room, const Wish *wish, float dt) { player_move(*p, room, *wish, dt); }
void core_jump(Player *p) { player_jump(*p); }
bool core_crouch(Player *p, const RoomHeader *room, bool low) { return player_crouch(*p, room, low); }
void core_eye(const Player *p, float *eye) { player_eye(*p, eye); }
// Writes the batches seen from each place in turn, going from one to the next as in the game.
void core_seen(const RoomHeader *room, const float (*feet)[3], int count, uint8_t *bits, uint32_t bytes) {
    static Seen s;
    seen_reset(s);
    for (int i = 0; i < count; i++) {
        const uint32_t had = s.set;
        seen_from(s, room, feet[i]);
        if (s.set != had && !seen_known(room, feet[i])) s.bits[0] = 0xee; // it read a set that is not there, whatever it found
        for (uint32_t b = 0; b < bytes; b++) bits[uint32_t(i) * bytes + b] = s.bits[b];
    }
}
bool core_seen_known(const RoomHeader *room, const float *feet) { return seen_known(room, feet); }
// All the bits as a new room shows them from one place, with what lies behind them; without a room only how many bytes they are.
uint32_t core_seen_whole(const RoomHeader *room, const float *feet, uint8_t *bits) {
    if (!room) return sizeof Seen::bits;
    struct { Seen s; uint8_t behind[64]; } all;
    memset(&all, bits[sizeof all.s.bits], sizeof all);
    seen_reset(all.s);
    seen_from(all.s, room, feet);
    memcpy(bits, all.s.bits, sizeof all.s.bits);
    memcpy(bits + sizeof all.s.bits, all.behind, sizeof all.behind);
    return sizeof all.s.bits;
}
int core_door_ahead(const RoomHeader *room, const Player *p) {
    const RoomDoor *d = door_ahead(room, *p);
    return d ? int(d - room_table<RoomDoor>(room, room->door_offset)) : -1;
}
void core_door_enter(Player *p, const RoomHeader *room, const RoomDoor *door) { door_enter(*p, room, *door); }
const char *core_model_check(const ModelHeader *m, uint32_t size) { return model_check(m, size); }
const char *core_things_check(const ModelHeader *m, uint32_t size) { return things_check(m, size); }
bool core_ray(const RoomHeader *room, const float *from, const float *dir, float reach, RayHit *hit) { return ray_room(room, from, dir, reach, *hit); }
void core_glow(const RoomHeader *room, const float *at, float *color) {
    Glow g;
    glow_open(g, room);
    light(g, at, color);
}
Fight *core_fight(const RoomHeader *room, int count, uint32_t random, bool safe) {
    Fight *f = new Fight{};
    f->room = room;
    f->c.random = random;
    f->c.safe = safe;
    nav_build(f->nav, room);
    combat_start(f->c, room, f->nav, count);
    return f;
}
void core_fight_end(Fight *f) { delete f; }
void core_fight_step(Fight *f, bool bot, float dt) { combat_step(f->c, f->room, f->nav, bot ? combat_bot(f->c, f->room, f->nav) : Orders{}, dt); }
void core_fight_state(const Fight *f, FightState *s) {
    const Combat &c = f->c;
    *s = {};
    for (int i = 0; i < 3; i++) s->me[i] = c.me.feet[i];
    s->health = c.health, s->down = c.down, s->rounds = c.rounds, s->wave = c.wave, s->broken = c.broken, s->shots = c.shots, s->hits = c.hits;
    s->standing = combat_standing(c), s->reached = f->nav.reached;
    for (const Puff &p : c.puffs) s->puffs += p.life > 0.0f;
    for (const Pellet &p : c.pellets) s->pellets += p.life > 0.0f;
    for (int i = 0; i < c.count; i++) {
        const Fighter &g = c.fighters[i];
        auto &out = s->fighters[i];
        for (int k = 0; k < 3; k++) out.feet[k] = g.body.feet[k];
        out.health = g.health;
        out.doing = int(g.doing);
        Frame limbs[LIMBS];
        pose_fighter(g, limbs);
        for (int l = 0; l < LIMBS; l++) for (int k = 0; k < 3; k++) out.limbs[l][k] = limbs[l].at[k];
    }
}
}
