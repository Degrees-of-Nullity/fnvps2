#include "turns.h"

bool turns_make(Turns &t, Stage &s, const Body *bodies, uint32_t count, uint32_t actors, const RoomLoad &most, void *(*take)(uint32_t), uint32_t mine_last) {
    const bool split = mine_last && count > mine_last && actors > 1;
    const uint32_t npc_count = split ? count - mine_last : count;
    uint32_t npc_words = 0, npc_listed = 0;
    bool any_unlit = false;
    for (uint32_t i = 0; i < count; ++i) any_unlit |= actor_has_unlit(bodies[i].file);
    s.cast_unlit = any_unlit;
    for (uint32_t i = 0; i < npc_count; ++i) {
        const uint32_t own = cast_words(bodies[i].file);
        if (own > npc_words) npc_words = own;
        if (cast_listed_words(bodies[i].file) > cast_listed_words(bodies[npc_listed].file)) npc_listed = i;
    }
    uint32_t all_words = npc_words, all_listed = npc_listed;
    for (uint32_t i = npc_count; i < count; ++i) {
        const uint32_t own = cast_words(bodies[i].file);
        if (own > all_words) all_words = own;
        if (cast_listed_words(bodies[i].file) > cast_listed_words(bodies[all_listed].file)) all_listed = i;
    }
    t.next = 0;
    s.cast_count = count ? actors : 0;
    for (Turns::Turn &turn : t.turn) {
        for (uint32_t i = 0; i < s.cast_count; ++i) {
            const bool last = split && i + 1 == s.cast_count;
            const uint32_t w = last ? all_words : npc_words, l = last ? all_listed : npc_listed;
            turn.packets[i] = static_cast<uint32_t *>(take(w * 4));
            if (!turn.packets[i]) return false;
            t.wears[i] = bodies + l; // so chain_words counts the most there can be
            turn.cast[i] = cast_build(turn.packets[i], bodies[l], s.tex0);
        }
        if (s.cast_count > 0) {
            turn.sever_moving = static_cast<uint32_t *>(take(SEVER_MOVING_WORDS * 4u));
            if (!turn.sever_moving) return false;
        } else {
            turn.sever_moving = nullptr;
        }
    }
    s.cast = t.turn[0].cast;
    const uint32_t length = chain_words(s, most);
    for (Turns::Turn &turn : t.turn) {
        turn.chain = static_cast<uint32_t *>(take(length * 4));
        if (!turn.chain) return false;
    }
    return true;
}

const uint32_t *turns_build(Turns &t, Stage &s, const Scene &scene, uint32_t frame_address, FrameStats &stats) {
    Turns::Turn &own = t.turn[t.next];
    t.next ^= 1;
    for (uint32_t i = 0; i < s.cast_count; ++i)
        if (own.cast[i].body != t.wears[i]) own.cast[i] = cast_build(own.packets[i], *t.wears[i], s.tex0);
    s.cast = own.cast;
    s.sever_moving = own.sever_moving;
    chain_build(own.chain, s, scene, frame_address, stats);
    return own.chain;
}

bool pace_step(Pace &p, uint32_t us, uint32_t picture_us) {
    constexpr uint32_t LONG = 60; // pictures: two seconds
    if (us * 10 > picture_us * 9) p = {0, true};
    else if (us * 10 > picture_us * 8) p.calm = 0;
    else if (p.ahead && ++p.calm > LONG) p = {0, false};
    return p.ahead;
}
