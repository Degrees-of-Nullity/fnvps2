#include "challenges.h"
#include <math.h>
#include <stdint.h>

namespace play {
namespace {

constexpr uint16_t CASCADE_MAX = 512u;

struct EventCascade {
    uint8_t done_bits[CASCADE_MAX / 8u];
    uint32_t pending_stat27;

    bool is_done(uint16_t idx) const {
        return idx < CASCADE_MAX && (done_bits[idx >> 3u] & uint8_t(1u << (idx & 7u))) != 0;
    }
    void mark_done(uint16_t idx) {
        if (idx < CASCADE_MAX) done_bits[idx >> 3u] |= uint8_t(1u << (idx & 7u));
    }
};

bool list_contains(const ChallengeTracker &tr, story::Form list, story::Form member) {
    return tr.list_has && list && member && tr.list_has(tr.list_ctx, list, member);
}

bool weapon_matches(const ChallengeTracker &tr, const ChallengeDef &def, story::Form weapon_form, uint16_t weapon_skill, uint8_t weapon_anim, bool check_skill) {
    if (def.value3 != 0 && (weapon_anim == CHALLENGE_NO_ANIM || def.value3 != uint16_t(weapon_anim) + 1u)) return false;
    if (def.form2 != 0 && !list_contains(tr, def.form2, weapon_form)) return false;
    if (check_skill && def.value2 != 0 && def.value2 != weapon_skill) return false;
    return true;
}

bool valid_pair(const ChallengeTable &table, const ChallengeTracker &tr) {
    return challenge_table_valid(table) && tr.states && tr.count == table.count;
}

bool is_recurring(const ChallengeDef &def, const ChallengeState &st) {
    return (def.flags & CHAL_RECURRING) != 0 && (st.state_flags & CHAL_STATE_NO_RECURRING) == 0;
}

// 63.3: queue notice, keeping at most one notice per challenge; a completion notice is never replaced by progress.
void enqueue_notice(ChallengeTracker &tr, story::Form form, uint8_t kind, uint32_t progress, uint32_t threshold) {
    for (uint8_t i = 0; i < tr.notice_count; ++i) {
        if (tr.notices[i].form == form) {
            if (tr.notices[i].kind == CHAL_NOTICE_COMPLETED && kind == CHAL_NOTICE_PROGRESS) return;
            tr.notices[i] = ChallengeNotice{form, kind, 0, progress, threshold};
            return;
        }
    }
    if (tr.notice_count >= CHALLENGE_NOTICE_MAX) {
        if (kind == CHAL_NOTICE_COMPLETED) {
            // Evict the oldest progress notice so completion notices are kept.
            for (uint8_t i = 0; i < tr.notice_count; ++i) {
                if (tr.notices[i].kind == CHAL_NOTICE_PROGRESS) {
                    for (uint8_t j = uint8_t(i + 1u); j < tr.notice_count; ++j) tr.notices[j - 1] = tr.notices[j];
                    --tr.notice_count;
                    break;
                }
            }
        }
        if (tr.notice_count >= CHALLENGE_NOTICE_MAX) return;
    }
    tr.notices[tr.notice_count++] = ChallengeNotice{form, kind, 0, progress, threshold};
}

// 63.2, 63.4, 63.5: advance one challenge; each challenge completes at most once per external event.
bool advance_one(const ChallengeTable &table, ChallengeTracker &tr, uint16_t idx, uint64_t add_whole, uint16_t add_milli, EventCascade &cas) {
    if (cas.is_done(idx)) return false;
    const ChallengeDef &def = table.defs[idx];
    ChallengeState &st = tr.states[idx];
    if (challenge_is_locked(def, st)) return false;
    const bool recur = is_recurring(def, st);
    if ((st.state_flags & CHAL_STATE_COMPLETED) != 0 && !recur) return false;
    if (add_whole == 0 && add_milli == 0) return false;

    const uint64_t milli_sum = uint64_t(st.frac_milli) + uint64_t(add_milli);
    const uint64_t whole_sum = add_whole + (milli_sum / 1000ULL);
    const uint16_t new_frac = uint16_t(milli_sum % 1000ULL);
    if (whole_sum == 0) {
        st.frac_milli = new_frac;
        return true;
    }

    const uint32_t eff_threshold = def.threshold == 0 ? 1u : def.threshold;
    const uint32_t old_progress = st.progress;
    const uint64_t next64 = uint64_t(old_progress) + whole_sum;
    const uint32_t next_progress = next64 > UINT32_MAX ? UINT32_MAX : uint32_t(next64);

    if (next_progress >= eff_threshold) {
        if (st.times_completed < UINT16_MAX) ++st.times_completed;
        if (st.pending_rewards < UINT8_MAX) ++st.pending_rewards;
        st.state_flags |= CHAL_STATE_COMPLETED;
        st.progress = recur ? 0u : eff_threshold;
        st.frac_milli = 0u; // excess progress in one step is dropped
        enqueue_notice(tr, def.form, CHAL_NOTICE_COMPLETED, eff_threshold, eff_threshold);
        cas.mark_done(idx);
        ++cas.pending_stat27;
    } else {
        st.progress = next_progress;
        st.frac_milli = new_frac;
        if (def.interval > 0 && (next_progress / def.interval) > (old_progress / def.interval)) {
            enqueue_notice(tr, def.form, CHAL_NOTICE_PROGRESS, next_progress, eff_threshold);
        }
    }
    return true;
}

// 63.2: iterative stat-27 cascade (no recursion). Bounded by table.count because each challenge completes at most once per event.
void run_stat27_cascade(const ChallengeTable &table, ChallengeTracker &tr, EventCascade &cas) {
    const uint16_t lo = table.bucket_start[CHAL_MISC_STAT];
    const uint16_t hi = table.bucket_start[CHAL_MISC_STAT + 1];
    while (cas.pending_stat27 > 0) {
        --cas.pending_stat27;
        for (uint16_t i = lo; i < hi; ++i) {
            if (table.defs[i].value1 != CHALLENGE_STAT_COMPLETED) continue;
            if (cas.is_done(i)) continue;
            ++tr.inspected;
            advance_one(table, tr, i, 1u, 0u, cas);
        }
    }
}

void remove_notice_at(ChallengeTracker &tr, uint8_t idx) {
    for (uint8_t j = uint8_t(idx + 1u); j < tr.notice_count; ++j) tr.notices[j - 1] = tr.notices[j];
    --tr.notice_count;
}

int find_form(const ChallengeTable &table, story::Form form) {
    if (!form) return -1;
    for (int i = 0; i < int(table.count); ++i) {
        if (table.defs[i].form == form) return i;
    }
    return -1;
}

} // namespace

// 63.6: validate sorted defs and bucket_start[0..14].
bool challenge_table_valid(const ChallengeTable &table) {
    if (table.count > 0 && !table.defs) return false;
    if (table.bucket_start[0] != 0 || table.bucket_start[CHALLENGE_TYPES] != table.count) return false;
    for (int t = 0; t < CHALLENGE_TYPES; ++t) {
        const uint16_t lo = table.bucket_start[t];
        const uint16_t hi = table.bucket_start[t + 1];
        if (lo > hi || hi > table.count) return false;
        for (uint16_t i = lo; i < hi; ++i) {
            if (table.defs[i].type != uint8_t(t)) return false;
        }
    }
    return true;
}

// 63.2: ChallengeLocked returns true iff START_DISABLED && !unlocked.
bool challenge_is_locked(const ChallengeDef &def, const ChallengeState &state) {
    return (def.flags & CHAL_START_DISABLED) != 0 && (state.state_flags & CHAL_STATE_UNLOCKED) == 0;
}

bool challenge_unlock(const ChallengeTable &table, ChallengeTracker &tr, story::Form form) {
    if (!valid_pair(table, tr)) return false;
    const int idx = find_form(table, form);
    if (idx < 0) return false;
    tr.states[idx].state_flags |= CHAL_STATE_UNLOCKED;
    return true;
}

bool challenge_remove_recurring(const ChallengeTable &table, ChallengeTracker &tr, story::Form form) {
    if (!valid_pair(table, tr)) return false;
    const int idx = find_form(table, form);
    if (idx < 0) return false;
    tr.states[idx].state_flags |= CHAL_STATE_NO_RECURRING;
    return true;
}

// 63.1, 63.6: kills inspect only buckets 0..2.
void challenge_on_kill(const ChallengeTable &table, ChallengeTracker &tr, const ChallengeKillEvent &ev) {
    if (!ev.by_player || ev.victim_is_player || !valid_pair(table, tr)) return;
    EventCascade cas{};

    for (uint16_t i = table.bucket_start[CHAL_KILL_LIST]; i < table.bucket_start[CHAL_KILL_LIST + 1]; ++i) {
        ++tr.inspected;
        const ChallengeDef &d = table.defs[i];
        const bool victim_ok = d.form1 != 0 && (list_contains(tr, d.form1, ev.victim_ref) || list_contains(tr, d.form1, ev.victim_base));
        if (victim_ok && weapon_matches(tr, d, ev.weapon_form, ev.weapon_skill, ev.weapon_anim, true)) {
            advance_one(table, tr, i, 1u, 0u, cas);
        }
    }
    for (uint16_t i = table.bucket_start[CHAL_KILL_FORM]; i < table.bucket_start[CHAL_KILL_FORM + 1]; ++i) {
        ++tr.inspected;
        const ChallengeDef &d = table.defs[i];
        const bool victim_ok = d.form1 != 0 && (ev.victim_ref == d.form1 || ev.victim_base == d.form1);
        if (victim_ok && weapon_matches(tr, d, ev.weapon_form, ev.weapon_skill, ev.weapon_anim, true)) {
            advance_one(table, tr, i, 1u, 0u, cas);
        }
    }
    for (uint16_t i = table.bucket_start[CHAL_KILL_CATEGORY]; i < table.bucket_start[CHAL_KILL_CATEGORY + 1]; ++i) {
        ++tr.inspected;
        const ChallengeDef &d = table.defs[i];
        const bool cat_ok = ev.creature_type != CHALLENGE_NO_CREATURE && d.value2 == uint16_t(ev.creature_type) + 1u;
        if (cat_ok && weapon_matches(tr, d, ev.weapon_form, ev.weapon_skill, ev.weapon_anim, false)) {
            advance_one(table, tr, i, 1u, 0u, cas);
        }
    }
    run_stat27_cascade(table, tr, cas);
}

// 63.1, 63.5, 63.6: hits inspect only buckets 3 and 8.
void challenge_on_hit(const ChallengeTable &table, ChallengeTracker &tr, const ChallengeHitEvent &ev) {
    if (!ev.by_player || ev.victim_is_player || !valid_pair(table, tr)) return;
    EventCascade cas{};

    for (uint16_t i = table.bucket_start[CHAL_HIT_ENEMY]; i < table.bucket_start[CHAL_HIT_ENEMY + 1]; ++i) {
        ++tr.inspected;
        const ChallengeDef &d = table.defs[i];
        if (d.value2 != ev.hit_kind) continue;
        if (d.value1 != 0 && d.value1 != ev.body_part) continue;
        if (d.form1 != 0 && ev.victim_ref != d.form1 && ev.victim_base != d.form1) continue;
        if (weapon_matches(tr, d, ev.weapon_form, ev.weapon_skill, ev.weapon_anim, false)) {
            advance_one(table, tr, i, 1u, 0u, cas);
        }
    }

    if (isfinite(ev.damage) && ev.damage > 0.0f) {
        const double scaled = double(ev.damage) * 1000.0;
        const double max_scaled = double(UINT32_MAX) * 1000.0;
        const uint64_t total_milli = scaled >= max_scaled ? uint64_t(UINT32_MAX) * 1000ULL : uint64_t(scaled + 0.5);
        const uint64_t add_whole = total_milli / 1000ULL;
        const uint16_t add_milli = uint16_t(total_milli % 1000ULL);

        for (uint16_t i = table.bucket_start[CHAL_DO_DAMAGE]; i < table.bucket_start[CHAL_DO_DAMAGE + 1]; ++i) {
            ++tr.inspected;
            const ChallengeDef &d = table.defs[i];
            if (d.value1 != 0 && d.value1 != ev.body_part) continue;
            if (weapon_matches(tr, d, ev.weapon_form, ev.weapon_skill, ev.weapon_anim, true)) {
                advance_one(table, tr, i, add_whole, add_milli, cas);
            }
        }
    }
    run_stat27_cascade(table, tr, cas);
}

void challenge_on_discover(const ChallengeTable &table, ChallengeTracker &tr, story::Form marker) {
    if (!marker || !valid_pair(table, tr)) return;
    EventCascade cas{};
    for (uint16_t i = table.bucket_start[CHAL_DISCOVER_MARKER]; i < table.bucket_start[CHAL_DISCOVER_MARKER + 1]; ++i) {
        ++tr.inspected;
        const ChallengeDef &d = table.defs[i];
        const bool ok = (d.form1 != 0 && d.form1 == marker) || (d.form2 != 0 && list_contains(tr, d.form2, marker));
        if (ok) advance_one(table, tr, i, 1u, 0u, cas);
    }
    run_stat27_cascade(table, tr, cas);
}

void challenge_on_use_item(const ChallengeTable &table, ChallengeTracker &tr, story::Form item, bool by_player) {
    if (!by_player || !item || !valid_pair(table, tr)) return;
    EventCascade cas{};
    for (uint16_t i = table.bucket_start[CHAL_USE_ITEM]; i < table.bucket_start[CHAL_USE_ITEM + 1]; ++i) {
        ++tr.inspected;
        if (table.defs[i].form1 == item) advance_one(table, tr, i, 1u, 0u, cas);
    }
    for (uint16_t i = table.bucket_start[CHAL_USE_ITEM_LIST]; i < table.bucket_start[CHAL_USE_ITEM_LIST + 1]; ++i) {
        ++tr.inspected;
        if (list_contains(tr, table.defs[i].form1, item)) advance_one(table, tr, i, 1u, 0u, cas);
    }
    run_stat27_cascade(table, tr, cas);
}

void challenge_on_acquire_item(const ChallengeTable &table, ChallengeTracker &tr, story::Form item, uint32_t amount, bool by_player) {
    if (!by_player || amount == 0 || !valid_pair(table, tr)) return;
    EventCascade cas{};
    for (uint16_t i = table.bucket_start[CHAL_ACQUIRE_ITEM]; i < table.bucket_start[CHAL_ACQUIRE_ITEM + 1]; ++i) {
        ++tr.inspected;
        const ChallengeDef &d = table.defs[i];
        if (d.form1 == 0 || d.form1 == item) advance_one(table, tr, i, amount, 0u, cas);
    }
    for (uint16_t i = table.bucket_start[CHAL_ACQUIRE_ITEM_LIST]; i < table.bucket_start[CHAL_ACQUIRE_ITEM_LIST + 1]; ++i) {
        ++tr.inspected;
        if (list_contains(tr, table.defs[i].form1, item)) advance_one(table, tr, i, amount, 0u, cas);
    }
    run_stat27_cascade(table, tr, cas);
}

void challenge_on_misc_stat(const ChallengeTable &table, ChallengeTracker &tr, uint16_t stat_code, uint32_t amount) {
    if (amount == 0 || !valid_pair(table, tr)) return;
    EventCascade cas{};
    const uint16_t lo = table.bucket_start[CHAL_MISC_STAT];
    const uint16_t hi = table.bucket_start[CHAL_MISC_STAT + 1];
    for (uint16_t i = lo; i < hi; ++i) {
        ++tr.inspected;
        if (table.defs[i].value1 == stat_code) advance_one(table, tr, i, amount, 0u, cas);
    }
    run_stat27_cascade(table, tr, cas);
}

void challenge_on_craft(const ChallengeTable &table, ChallengeTracker &tr, story::Form ingredient, uint32_t amount) {
    if (amount == 0 || !ingredient || !valid_pair(table, tr)) return;
    EventCascade cas{};
    for (uint16_t i = table.bucket_start[CHAL_CRAFT_INGREDIENT]; i < table.bucket_start[CHAL_CRAFT_INGREDIENT + 1]; ++i) {
        ++tr.inspected;
        if (table.defs[i].form1 == ingredient) advance_one(table, tr, i, amount, 0u, cas);
    }
    run_stat27_cascade(table, tr, cas);
}

bool challenge_on_scripted(const ChallengeTable &table, ChallengeTracker &tr, story::Form form) {
    if (!form || !valid_pair(table, tr)) return false;
    EventCascade cas{};
    bool changed = false;
    for (uint16_t i = table.bucket_start[CHAL_SCRIPTED]; i < table.bucket_start[CHAL_SCRIPTED + 1]; ++i) {
        ++tr.inspected;
        if (table.defs[i].form == form) {
            changed = advance_one(table, tr, i, 1u, 0u, cas);
            break;
        }
    }
    run_stat27_cascade(table, tr, cas);
    return changed;
}

// 63.3: suppress progress notices in combat and throttle completions to 2,500 ms.
bool challenge_pop_notice(ChallengeTracker &tr, bool in_combat, uint32_t now_ms, ChallengeNotice *out) {
    if (!out || tr.notice_count == 0) return false;
    if (!in_combat) {
        *out = tr.notices[0];
        remove_notice_at(tr, 0);
        return true;
    }

    // In combat, drop all pending progress notices.
    uint8_t keep = 0;
    for (uint8_t i = 0; i < tr.notice_count; ++i) {
        if (tr.notices[i].kind != CHAL_NOTICE_PROGRESS) tr.notices[keep++] = tr.notices[i];
    }
    tr.notice_count = keep;
    if (tr.notice_count == 0) return false;
    if (tr.has_last_combat_notice && uint32_t(now_ms - tr.last_combat_notice_ms) < CHALLENGE_COMBAT_COOLDOWN_MS) return false;

    *out = tr.notices[0];
    remove_notice_at(tr, 0);
    tr.has_last_combat_notice = 1;
    tr.last_combat_notice_ms = now_ms;
    return true;
}

// 63.4: drain one pending deferred reward only while the player is alive, numbered sequentially (times_completed - pending + 1).
ChallengeReward challenge_pop_reward(const ChallengeTable &table, ChallengeTracker &tr, bool player_alive) {
    ChallengeReward none{};
    if (!player_alive || !valid_pair(table, tr)) return none;
    for (uint16_t i = 0; i < table.count; ++i) {
        if (tr.states[i].pending_rewards > 0) {
            const uint16_t reward_num = uint16_t(tr.states[i].times_completed - uint16_t(tr.states[i].pending_rewards) + 1u);
            --tr.states[i].pending_rewards;
            return ChallengeReward{table.defs[i].form, table.defs[i].reward_script, reward_num, 1, 0};
        }
    }
    return none;
}

} // namespace play
