// Pure rules implementation for encounter zones, XLCM modifiers, leveled lists,
// cell respawn, merchant restock schedules, and save/load snapshots (laws 66.1 to 66.4).
#include "wider_respawn.h"

#include <algorithm>
#include <cmath>

namespace play {
namespace {

uint64_t next_rand(uint64_t &state) {
    uint64_t z = (state += 0x9e3779b97f4a7c15ULL);
    z = (z ^ (z >> 30)) * 0xbf58476d1ce4e5b9ULL;
    z = (z ^ (z >> 27)) * 0x94d049bb133111ebULL;
    return z ^ (z >> 31);
}

int32_t clamp_i32(int32_t v, int32_t lo, int32_t hi) {
    return std::clamp(v, lo, hi);
}

uint8_t clamp_level(uint32_t v) {
    if (v < 1u) return 1u;
    if (v > 255u) return 255u;
    return static_cast<uint8_t>(v);
}

uint16_t clamp_u16(uint32_t v) {
    return v > 0xffffu ? uint16_t(0xffffu) : static_cast<uint16_t>(v);
}

struct LeveledCtx {
    const LeveledList *lists;
    uint32_t list_count;
    const LeveledEntry *entries;
    uint32_t entry_count;
    const int32_t *globals;
    uint32_t global_count;
    uint64_t rng;
    uint32_t active_mask;
    uint8_t overflow;
    uint8_t cycle_or_depth_hit;
};

void push_pick(LeveledResult &out, LeveledCtx &ctx, uint16_t item_id, uint32_t qty) {
    if (qty == 0u) return;
    if (out.count < MAX_LEVELED_PICKS) {
        out.picks[out.count++] = {item_id, clamp_u16(qty)};
    } else {
        ctx.overflow = 1u;
    }
}

// Law 66.2: recursive leveled list resolver with fixed stack buffers, cycle guard, and depth limit.
void resolve_list_rec(LeveledCtx &ctx, uint32_t list_idx, uint8_t level, uint32_t count,
                      uint8_t force_all, uint32_t depth, LeveledResult &out) {
    if (count == 0u || list_idx >= ctx.list_count) return;
    const uint32_t bit = list_idx < 32u ? (1u << list_idx) : 0u;
    if (depth >= MAX_LEVELED_DEPTH || (bit != 0u && (ctx.active_mask & bit) != 0u)) {
        ctx.cycle_or_depth_hit = 1u;
        return;
    }
    ctx.active_mask |= bit;

    const LeveledList &list = ctx.lists[list_idx];
    const uint32_t start = std::min<uint32_t>(list.first_entry, ctx.entry_count);
    const uint32_t avail = ctx.entry_count - start;
    const uint32_t len = std::min<uint32_t>(list.entry_count, avail);

    const bool each = (list.flags & LVLF_EACH_ITEM) != 0u;
    const bool use_all = (list.flags & LVLF_USE_ALL) != 0u;
    const bool all_levels = force_all != 0u || (list.flags & LVLF_ALL_LEVELS) != 0u;

    int32_t chance = list.chance_none;
    if (list.global_id != NO_GLOBAL && list.global_id < ctx.global_count && ctx.globals != nullptr) {
        chance = ctx.globals[list.global_id];
    }
    const uint64_t chance_none = static_cast<uint64_t>(clamp_i32(chance, 0, 100));

    const uint32_t iters = each ? count : 1u;
    const uint32_t mult = each ? 1u : count;

    for (uint32_t it = 0; it < iters; ++it) {
        const uint64_t roll = next_rand(ctx.rng) % 100u;
        if (roll < chance_none) continue;

        uint32_t elig_count = 0u;
        uint16_t max_lv = 0u;
        for (uint32_t i = 0; i < len; ++i) {
            const LeveledEntry &e = ctx.entries[start + i];
            if (e.level <= level && e.count > 0u) {
                ++elig_count;
                if (e.level > max_lv) max_lv = e.level;
            }
        }
        if (elig_count == 0u) continue;

        auto emit_entry = [&](const LeveledEntry &e) {
            if (e.is_list != 0u) {
                LeveledResult sub{};
                resolve_list_rec(ctx, e.item_or_list, level, e.count, 0u, depth + 1u, sub);
                for (uint32_t k = 0; k < sub.count; ++k) {
                    const uint64_t scaled = static_cast<uint64_t>(sub.picks[k].count) * static_cast<uint64_t>(mult);
                    push_pick(out, ctx, sub.picks[k].item_id, scaled > 0xffffu ? 0xffffu : static_cast<uint32_t>(scaled));
                }
            } else {
                const uint64_t scaled = static_cast<uint64_t>(e.count) * static_cast<uint64_t>(mult);
                push_pick(out, ctx, e.item_or_list, scaled > 0xffffu ? 0xffffu : static_cast<uint32_t>(scaled));
            }
        };

        if (use_all) {
            for (uint32_t i = 0; i < len; ++i) {
                const LeveledEntry &e = ctx.entries[start + i];
                if (e.level <= level && e.count > 0u) {
                    emit_entry(e);
                }
            }
        } else if (all_levels) {
            const uint32_t target = static_cast<uint32_t>(next_rand(ctx.rng) % elig_count);
            uint32_t seen = 0u;
            for (uint32_t i = 0; i < len; ++i) {
                const LeveledEntry &e = ctx.entries[start + i];
                if (e.level <= level && e.count > 0u) {
                    if (seen == target) {
                        emit_entry(e);
                        break;
                    }
                    ++seen;
                }
            }
        } else {
            uint32_t top_count = 0u;
            for (uint32_t i = 0; i < len; ++i) {
                const LeveledEntry &e = ctx.entries[start + i];
                if (e.level == max_lv && e.count > 0u) ++top_count;
            }
            const uint32_t target = static_cast<uint32_t>(next_rand(ctx.rng) % top_count);
            uint32_t seen = 0u;
            for (uint32_t i = 0; i < len; ++i) {
                const LeveledEntry &e = ctx.entries[start + i];
                if (e.level == max_lv && e.count > 0u) {
                    if (seen == target) {
                        emit_entry(e);
                        break;
                    }
                    ++seen;
                }
            }
        }
    }

    ctx.active_mask &= ~bit;
}

uint8_t fix_ref_level(const RespawnWorld &w, uint16_t own_zone_idx, uint16_t cell_idx, uint8_t xlcm) {
    const uint16_t z = respawn_resolve_zone(w, own_zone_idx, cell_idx);
    const uint8_t base = z != NO_ZONE ? respawn_zone_effective_level(w, z) : clamp_level(w.player_level);
    uint8_t force_all = 0u;
    return respawn_apply_xlcm(base, xlcm, &force_all);
}

} // namespace

// Law 66.1: reference XEZN -> authored cell zone -> worldspace zone -> NO_ZONE.
uint16_t respawn_resolve_zone(const RespawnWorld &w, uint16_t ref_zone_idx, uint16_t cell_idx) {
    if (ref_zone_idx != NO_ZONE && ref_zone_idx < w.zone_count) return ref_zone_idx;
    if (cell_idx < w.cell_count) {
        const uint16_t cz = w.cells[cell_idx].zone_idx;
        if (cz != NO_ZONE && cz < w.zone_count) return cz;
    }
    if (w.worldspace_zone_idx != NO_ZONE && w.worldspace_zone_idx < w.zone_count) {
        return w.worldspace_zone_idx;
    }
    return NO_ZONE;
}

// Law 66.1: first-visit zone level respects min_level unless ZONE_MATCH_PC_BELOW_MIN is set.
uint8_t respawn_zone_level_on_entry(const ZoneDef &def, uint8_t player_level) {
    const uint8_t pc = clamp_level(player_level);
    if (def.min_level > 0 && (def.flags & ZONE_MATCH_PC_BELOW_MIN) == 0u) {
        const uint8_t min_lv = static_cast<uint8_t>(def.min_level);
        return pc >= min_lv ? pc : min_lv;
    }
    return pc;
}

// Law 66.1: locked zone level persists unless no_lock_zone_levels is enabled.
uint8_t respawn_zone_effective_level(const RespawnWorld &w, uint16_t zone_idx) {
    if (zone_idx >= w.zone_count) return clamp_level(w.player_level);
    if (w.no_lock_zone_levels != 0u || w.zone_states[zone_idx].locked == 0u) {
        return respawn_zone_level_on_entry(w.zone_defs[zone_idx], w.player_level);
    }
    return clamp_level(w.zone_states[zone_idx].level);
}

// Law 66.3: effective ZONE_NEVER_RESETS flag with optional runtime override.
bool respawn_zone_never_resets(const RespawnWorld &w, uint16_t zone_idx) {
    if (zone_idx >= w.zone_count) return false;
    const uint8_t ov = w.zone_states[zone_idx].never_resets_override;
    if (ov == 1u) return false;
    if (ov == 2u) return true;
    return (w.zone_defs[zone_idx].flags & ZONE_NEVER_RESETS) != 0u;
}

// Law 66.2: XLCM scaling (None 100%, Easy 50% forcing all-levels, Medium 75%, Hard 125%, Boss 200%).
uint8_t respawn_apply_xlcm(uint8_t base_level, uint8_t xlcm, uint8_t *force_all_levels) {
    if (force_all_levels != nullptr) *force_all_levels = 0u;
    const uint32_t lv = base_level < 1u ? 1u : base_level;
    uint32_t scaled = lv;
    switch (xlcm) {
    case XLCM_EASY:
        scaled = (lv * 50u) / 100u;
        if (force_all_levels != nullptr) *force_all_levels = 1u;
        break;
    case XLCM_MEDIUM:
        scaled = (lv * 75u) / 100u;
        break;
    case XLCM_HARD:
        scaled = (lv * 125u) / 100u;
        break;
    case XLCM_BOSS:
        scaled = (lv * 200u) / 100u;
        break;
    default:
        break;
    }
    return clamp_level(scaled);
}

LeveledResult respawn_resolve_leveled(const LeveledList *lists, uint32_t list_count,
                                      const LeveledEntry *entries, uint32_t entry_count,
                                      const int32_t *globals, uint32_t global_count,
                                      uint16_t root_idx, uint8_t level, uint32_t count,
                                      uint8_t force_all_levels, uint64_t seed) {
    LeveledResult out{};
    if (lists == nullptr || entries == nullptr || root_idx >= list_count || count == 0u) return out;
    LeveledCtx ctx{};
    ctx.lists = lists;
    ctx.list_count = list_count;
    ctx.entries = entries;
    ctx.entry_count = entry_count;
    ctx.globals = globals;
    ctx.global_count = global_count;
    ctx.rng = seed;
    resolve_list_rec(ctx, root_idx, level, count, force_all_levels, 0u, out);
    out.overflow = ctx.overflow;
    out.cycle_or_depth_hit = ctx.cycle_or_depth_hit;
    return out;
}

void respawn_init_world(RespawnWorld &w) {
    w = RespawnWorld{};
    w.worldspace_zone_idx = NO_ZONE;
    w.respawn_hours = DEFAULT_RESPAWN_HOURS;
    w.restock_day_1 = DEFAULT_MERCHANT_DAY_1;
    w.restock_day_2 = DEFAULT_MERCHANT_DAY_2;
    w.player_level = 1u;
}

// Law 66.1 & 66.3: enter a cell, lock its zone on first visit, and reset eligible actors/containers
// only when unloaded, previously left, not Never Resets, and elapsed hours >= respawn_hours.
bool respawn_enter_cell(RespawnWorld &w, uint16_t cell_idx, float now_hour, uint8_t player_level,
                        uint16_t *reset_actors_out, uint16_t *reset_conts_out) {
    if (reset_actors_out != nullptr) *reset_actors_out = 0u;
    if (reset_conts_out != nullptr) *reset_conts_out = 0u;
    if (cell_idx >= w.cell_count || !std::isfinite(now_hour)) return false;

    CellRespawn &cell = w.cells[cell_idx];
    if ((cell.flags & CELL_PLAYER_INSIDE) != 0u) return false;

    w.player_level = clamp_level(player_level);
    w.current_hour = now_hour;

    // Lock cell's zone (and any actor/container own zones inside this cell) on first visit.
    auto ensure_zone_locked = [&](uint16_t z) {
        if (z == NO_ZONE || z >= w.zone_count) return;
        ZoneState &zs = w.zone_states[z];
        if (zs.locked == 0u || w.no_lock_zone_levels != 0u) {
            zs.level = respawn_zone_level_on_entry(w.zone_defs[z], w.player_level);
            zs.locked = 1u;
        }
    };

    const uint16_t cell_zone = respawn_resolve_zone(w, NO_ZONE, cell_idx);
    ensure_zone_locked(cell_zone);
    for (uint32_t i = 0; i < w.actor_count; ++i) {
        if (w.actors[i].cell_idx == cell_idx) ensure_zone_locked(w.actors[i].own_zone_idx);
    }
    for (uint32_t i = 0; i < w.container_count; ++i) {
        if (w.containers[i].cell_idx == cell_idx) ensure_zone_locked(w.containers[i].own_zone_idx);
    }

    const bool first_visit = (cell.flags & CELL_VISITED) == 0u;
    const bool left_once = (cell.flags & CELL_LEFT_ONCE) != 0u;
    const bool never_resets = cell_zone != NO_ZONE && respawn_zone_never_resets(w, cell_zone);
    const float delay = w.respawn_hours > 0.0f ? w.respawn_hours : DEFAULT_RESPAWN_HOURS;
    const bool due = !first_visit && left_once && !never_resets && (now_hour >= cell.last_left_hour + delay);

    cell.flags |= static_cast<uint8_t>(CELL_VISITED | CELL_PLAYER_INSIDE);

    if (first_visit) {
        for (uint32_t i = 0; i < w.actor_count; ++i) {
            RespawnActor &a = w.actors[i];
            if (a.cell_idx == cell_idx) a.fixed_level = fix_ref_level(w, a.own_zone_idx, cell_idx, a.xlcm);
        }
        for (uint32_t i = 0; i < w.container_count; ++i) {
            RespawnContainer &c = w.containers[i];
            if (c.cell_idx == cell_idx) c.fixed_level = fix_ref_level(w, c.own_zone_idx, cell_idx, XLCM_NONE);
        }
        return false;
    }

    if (!due) return false;

    cell.last_reset_hour = now_hour;
    uint16_t reset_actors = 0u;
    uint16_t reset_conts = 0u;
    for (uint32_t i = 0; i < w.actor_count; ++i) {
        RespawnActor &a = w.actors[i];
        if (a.cell_idx == cell_idx && respawn_actor_can_reset(a)) {
            a.alive = 1u;
            a.corpse_quest_items = 0u;
            a.fixed_level = fix_ref_level(w, a.own_zone_idx, cell_idx, a.xlcm);
            if (a.reset_count < 255u) ++a.reset_count;
            ++reset_actors;
        }
    }
    for (uint32_t i = 0; i < w.container_count; ++i) {
        RespawnContainer &c = w.containers[i];
        if (c.cell_idx == cell_idx && respawn_container_can_reset(c)) {
            c.fixed_level = fix_ref_level(w, c.own_zone_idx, cell_idx, XLCM_NONE);
            ++reset_conts;
        }
    }
    if (reset_actors_out != nullptr) *reset_actors_out = reset_actors;
    if (reset_conts_out != nullptr) *reset_conts_out = reset_conts;
    return true;
}

// Law 66.3: leaving a cell records last_left_hour, resetting the absence clock.
bool respawn_leave_cell(RespawnWorld &w, uint16_t cell_idx, float now_hour) {
    if (cell_idx >= w.cell_count || !std::isfinite(now_hour)) return false;
    CellRespawn &cell = w.cells[cell_idx];
    if ((cell.flags & CELL_PLAYER_INSIDE) == 0u) return false;
    cell.flags &= static_cast<uint8_t>(~CELL_PLAYER_INSIDE);
    cell.flags |= CELL_LEFT_ONCE;
    cell.last_left_hour = now_hour;
    w.current_hour = now_hour;
    return true;
}

// Law 66.3: advancing hours while inside never triggers a cell reset.
void respawn_advance_hour(RespawnWorld &w, float now_hour) {
    if (!std::isfinite(now_hour) || now_hour < w.current_hour) return;
    w.current_hour = now_hour;
}

// Law 66.3: only respawning, non-essential, non-quest-important actors (and corpses with no quest items) reset.
bool respawn_actor_can_reset(const RespawnActor &a) {
    if ((a.flags & ACTOR_RESPAWN) == 0u) return false;
    if ((a.flags & (ACTOR_ESSENTIAL | ACTOR_QUEST_IMPORTANT)) != 0u) return false;
    if (a.alive == 0u && a.corpse_quest_items != 0u) return false;
    return true;
}

// Law 66.3: only respawning, non-player-safe containers reset.
bool respawn_container_can_reset(const RespawnContainer &c) {
    return (c.flags & CONT_RESPAWNS) != 0u && (c.flags & CONT_PLAYER_SAFE) == 0u;
}

// Law 66.3: merchant restock triggers on days d with (d mod 7) matching day_1 or day_2 (0..6 only).
bool respawn_is_merchant_restock_day(int32_t day, int32_t day_1, int32_t day_2) {
    if (day < 0) return false;
    const int32_t dow = day % 7;
    const bool m1 = (day_1 >= 0 && day_1 <= 6 && dow == day_1);
    const bool m2 = (day_2 >= 0 && day_2 <= 6 && dow == day_2);
    return m1 || m2;
}

uint32_t respawn_restock_merchants(RespawnWorld &w, int32_t prev_day, int32_t new_day, uint16_t default_item_count) {
    if (new_day <= prev_day) return 0u;
    int32_t hit_day = -1;
    for (int32_t d = prev_day + 1; d <= new_day; ++d) {
        if (respawn_is_merchant_restock_day(d, w.restock_day_1, w.restock_day_2)) {
            hit_day = d;
        }
    }
    if (hit_day < 0) return 0u;
    uint32_t restocked = 0u;
    for (uint32_t i = 0; i < w.container_count; ++i) {
        RespawnContainer &c = w.containers[i];
        if ((c.flags & CONT_MERCHANT) != 0u && respawn_container_can_reset(c) && c.last_restock_day < hit_day) {
            c.item_count = default_item_count;
            c.last_restock_day = static_cast<int16_t>(std::min<int32_t>(hit_day, 32767));
            ++restocked;
        }
    }
    return restocked;
}

// Law 66.4: exact snapshot copy with no heap allocation or pointers.
void respawn_save(const RespawnWorld &w, RespawnSnapshot &snap) {
    snap = RespawnSnapshot{};
    snap.zone_count = std::min<uint32_t>(w.zone_count, MAX_RESPAWN_ZONES);
    snap.cell_count = std::min<uint32_t>(w.cell_count, MAX_RESPAWN_CELLS);
    snap.actor_count = std::min<uint32_t>(w.actor_count, MAX_RESPAWN_ACTORS);
    snap.container_count = std::min<uint32_t>(w.container_count, MAX_RESPAWN_CONTAINERS);
    for (uint32_t i = 0; i < snap.zone_count; ++i) snap.zone_states[i] = w.zone_states[i];
    for (uint32_t i = 0; i < snap.cell_count; ++i) snap.cells[i] = w.cells[i];
    for (uint32_t i = 0; i < snap.actor_count; ++i) snap.actors[i] = w.actors[i];
    for (uint32_t i = 0; i < snap.container_count; ++i) snap.containers[i] = w.containers[i];
    snap.current_hour = w.current_hour;
    snap.player_level = w.player_level;
    snap.no_lock_zone_levels = w.no_lock_zone_levels;
}

void respawn_load(RespawnWorld &w, const RespawnSnapshot &snap) {
    w.zone_count = std::min<uint32_t>(snap.zone_count, MAX_RESPAWN_ZONES);
    w.cell_count = std::min<uint32_t>(snap.cell_count, MAX_RESPAWN_CELLS);
    w.actor_count = std::min<uint32_t>(snap.actor_count, MAX_RESPAWN_ACTORS);
    w.container_count = std::min<uint32_t>(snap.container_count, MAX_RESPAWN_CONTAINERS);
    for (uint32_t i = 0; i < w.zone_count; ++i) w.zone_states[i] = snap.zone_states[i];
    for (uint32_t i = 0; i < w.cell_count; ++i) w.cells[i] = snap.cells[i];
    for (uint32_t i = 0; i < w.actor_count; ++i) w.actors[i] = snap.actors[i];
    for (uint32_t i = 0; i < w.container_count; ++i) w.containers[i] = snap.containers[i];
    w.current_hour = snap.current_hour;
    w.player_level = clamp_level(snap.player_level);
    w.no_lock_zone_levels = snap.no_lock_zone_levels;
}

} // namespace play
