#include "challenges.h"
#include <string.h>

extern "C" {

static bool rust_list_has(const void *ctx, uint16_t list, uint16_t member) {
    // Simple deterministic mock list membership for tests:
    // list & 0xF000 == 0x8000 -> matches when (member & 0x00FF) == (list & 0x00FF)
    // or list is explicitly paired with a 3-entry table passed as ctx.
    if (!ctx || !list || !member) return false;
    const uint16_t *pairs = static_cast<const uint16_t *>(ctx);
    const uint16_t n = pairs[0];
    for (uint16_t i = 0; i < n; ++i) {
        if (pairs[1 + i * 2] == list && pairs[2 + i * 2] == member) return true;
    }
    return false;
}

static play::ChallengeTable make_table(const play::ChallengeDef *defs, uint16_t count, const uint16_t *bucket_start) {
    play::ChallengeTable t{};
    t.defs = defs;
    t.count = count;
    memcpy(t.bucket_start, bucket_start, sizeof t.bucket_start);
    return t;
}

static play::ChallengeTracker make_tracker(play::ChallengeState *states, uint16_t count, uint8_t *notice_count, uint8_t *has_last, uint32_t *last_ms, play::ChallengeNotice *notices, const uint16_t *pairs, uint32_t *inspected) {
    play::ChallengeTracker tr{};
    tr.states = states;
    tr.count = count;
    tr.notice_count = *notice_count;
    tr.has_last_combat_notice = *has_last;
    tr.last_combat_notice_ms = *last_ms;
    memcpy(tr.notices, notices, sizeof tr.notices);
    tr.list_has = rust_list_has;
    tr.list_ctx = pairs;
    tr.inspected = *inspected;
    return tr;
}

static void save_tracker(const play::ChallengeTracker &tr, uint8_t *notice_count, uint8_t *has_last, uint32_t *last_ms, play::ChallengeNotice *notices, uint32_t *inspected) {
    *notice_count = tr.notice_count;
    *has_last = tr.has_last_combat_notice;
    *last_ms = tr.last_combat_notice_ms;
    memcpy(notices, tr.notices, sizeof tr.notices);
    *inspected = tr.inspected;
}

int ch_table_valid(const play::ChallengeDef *defs, uint16_t count, const uint16_t *bucket_start) {
    return play::challenge_table_valid(make_table(defs, count, bucket_start)) ? 1 : 0;
}

int ch_is_locked(const play::ChallengeDef *def, const play::ChallengeState *state) {
    return play::challenge_is_locked(*def, *state) ? 1 : 0;
}

int ch_unlock(const play::ChallengeDef *defs, uint16_t count, const uint16_t *bucket_start, play::ChallengeState *states, uint8_t *notice_count, uint8_t *has_last, uint32_t *last_ms, play::ChallengeNotice *notices, const uint16_t *pairs, uint32_t *inspected, uint16_t form) {
    play::ChallengeTracker tr = make_tracker(states, count, notice_count, has_last, last_ms, notices, pairs, inspected);
    const bool ok = play::challenge_unlock(make_table(defs, count, bucket_start), tr, form);
    save_tracker(tr, notice_count, has_last, last_ms, notices, inspected);
    return ok ? 1 : 0;
}

int ch_remove_recurring(const play::ChallengeDef *defs, uint16_t count, const uint16_t *bucket_start, play::ChallengeState *states, uint8_t *notice_count, uint8_t *has_last, uint32_t *last_ms, play::ChallengeNotice *notices, const uint16_t *pairs, uint32_t *inspected, uint16_t form) {
    play::ChallengeTracker tr = make_tracker(states, count, notice_count, has_last, last_ms, notices, pairs, inspected);
    const bool ok = play::challenge_remove_recurring(make_table(defs, count, bucket_start), tr, form);
    save_tracker(tr, notice_count, has_last, last_ms, notices, inspected);
    return ok ? 1 : 0;
}

void ch_on_kill(const play::ChallengeDef *defs, uint16_t count, const uint16_t *bucket_start, play::ChallengeState *states, uint8_t *notice_count, uint8_t *has_last, uint32_t *last_ms, play::ChallengeNotice *notices, const uint16_t *pairs, uint32_t *inspected, const play::ChallengeKillEvent *ev) {
    play::ChallengeTracker tr = make_tracker(states, count, notice_count, has_last, last_ms, notices, pairs, inspected);
    play::challenge_on_kill(make_table(defs, count, bucket_start), tr, *ev);
    save_tracker(tr, notice_count, has_last, last_ms, notices, inspected);
}

void ch_on_hit(const play::ChallengeDef *defs, uint16_t count, const uint16_t *bucket_start, play::ChallengeState *states, uint8_t *notice_count, uint8_t *has_last, uint32_t *last_ms, play::ChallengeNotice *notices, const uint16_t *pairs, uint32_t *inspected, const play::ChallengeHitEvent *ev) {
    play::ChallengeTracker tr = make_tracker(states, count, notice_count, has_last, last_ms, notices, pairs, inspected);
    play::challenge_on_hit(make_table(defs, count, bucket_start), tr, *ev);
    save_tracker(tr, notice_count, has_last, last_ms, notices, inspected);
}

void ch_on_discover(const play::ChallengeDef *defs, uint16_t count, const uint16_t *bucket_start, play::ChallengeState *states, uint8_t *notice_count, uint8_t *has_last, uint32_t *last_ms, play::ChallengeNotice *notices, const uint16_t *pairs, uint32_t *inspected, uint16_t marker) {
    play::ChallengeTracker tr = make_tracker(states, count, notice_count, has_last, last_ms, notices, pairs, inspected);
    play::challenge_on_discover(make_table(defs, count, bucket_start), tr, marker);
    save_tracker(tr, notice_count, has_last, last_ms, notices, inspected);
}

void ch_on_use_item(const play::ChallengeDef *defs, uint16_t count, const uint16_t *bucket_start, play::ChallengeState *states, uint8_t *notice_count, uint8_t *has_last, uint32_t *last_ms, play::ChallengeNotice *notices, const uint16_t *pairs, uint32_t *inspected, uint16_t item, int by_player) {
    play::ChallengeTracker tr = make_tracker(states, count, notice_count, has_last, last_ms, notices, pairs, inspected);
    play::challenge_on_use_item(make_table(defs, count, bucket_start), tr, item, by_player != 0);
    save_tracker(tr, notice_count, has_last, last_ms, notices, inspected);
}

void ch_on_acquire_item(const play::ChallengeDef *defs, uint16_t count, const uint16_t *bucket_start, play::ChallengeState *states, uint8_t *notice_count, uint8_t *has_last, uint32_t *last_ms, play::ChallengeNotice *notices, const uint16_t *pairs, uint32_t *inspected, uint16_t item, uint32_t amount, int by_player) {
    play::ChallengeTracker tr = make_tracker(states, count, notice_count, has_last, last_ms, notices, pairs, inspected);
    play::challenge_on_acquire_item(make_table(defs, count, bucket_start), tr, item, amount, by_player != 0);
    save_tracker(tr, notice_count, has_last, last_ms, notices, inspected);
}

void ch_on_misc_stat(const play::ChallengeDef *defs, uint16_t count, const uint16_t *bucket_start, play::ChallengeState *states, uint8_t *notice_count, uint8_t *has_last, uint32_t *last_ms, play::ChallengeNotice *notices, const uint16_t *pairs, uint32_t *inspected, uint16_t stat_code, uint32_t amount) {
    play::ChallengeTracker tr = make_tracker(states, count, notice_count, has_last, last_ms, notices, pairs, inspected);
    play::challenge_on_misc_stat(make_table(defs, count, bucket_start), tr, stat_code, amount);
    save_tracker(tr, notice_count, has_last, last_ms, notices, inspected);
}

void ch_on_craft(const play::ChallengeDef *defs, uint16_t count, const uint16_t *bucket_start, play::ChallengeState *states, uint8_t *notice_count, uint8_t *has_last, uint32_t *last_ms, play::ChallengeNotice *notices, const uint16_t *pairs, uint32_t *inspected, uint16_t ingredient, uint32_t amount) {
    play::ChallengeTracker tr = make_tracker(states, count, notice_count, has_last, last_ms, notices, pairs, inspected);
    play::challenge_on_craft(make_table(defs, count, bucket_start), tr, ingredient, amount);
    save_tracker(tr, notice_count, has_last, last_ms, notices, inspected);
}

int ch_on_scripted(const play::ChallengeDef *defs, uint16_t count, const uint16_t *bucket_start, play::ChallengeState *states, uint8_t *notice_count, uint8_t *has_last, uint32_t *last_ms, play::ChallengeNotice *notices, const uint16_t *pairs, uint32_t *inspected, uint16_t form) {
    play::ChallengeTracker tr = make_tracker(states, count, notice_count, has_last, last_ms, notices, pairs, inspected);
    const bool ok = play::challenge_on_scripted(make_table(defs, count, bucket_start), tr, form);
    save_tracker(tr, notice_count, has_last, last_ms, notices, inspected);
    return ok ? 1 : 0;
}

int ch_pop_notice(play::ChallengeState *states, uint16_t count, uint8_t *notice_count, uint8_t *has_last, uint32_t *last_ms, play::ChallengeNotice *notices, const uint16_t *pairs, uint32_t *inspected, int in_combat, uint32_t now_ms, play::ChallengeNotice *out) {
    play::ChallengeTracker tr = make_tracker(states, count, notice_count, has_last, last_ms, notices, pairs, inspected);
    const bool ok = play::challenge_pop_notice(tr, in_combat != 0, now_ms, out);
    save_tracker(tr, notice_count, has_last, last_ms, notices, inspected);
    return ok ? 1 : 0;
}

void ch_pop_reward(const play::ChallengeDef *defs, uint16_t count, const uint16_t *bucket_start, play::ChallengeState *states, uint8_t *notice_count, uint8_t *has_last, uint32_t *last_ms, play::ChallengeNotice *notices, const uint16_t *pairs, uint32_t *inspected, int player_alive, play::ChallengeReward *out) {
    play::ChallengeTracker tr = make_tracker(states, count, notice_count, has_last, last_ms, notices, pairs, inspected);
    *out = play::challenge_pop_reward(make_table(defs, count, bucket_start), tr, player_alive != 0);
    save_tracker(tr, notice_count, has_last, last_ms, notices, inspected);
}

} // extern "C"
