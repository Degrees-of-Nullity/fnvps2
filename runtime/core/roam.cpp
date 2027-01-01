#include "roam.h"

#include <math.h>
#include <stdlib.h>
#include <string.h>

namespace {

const ShapesUnit *units_of(const ShapesHeader *f) { return reinterpret_cast<const ShapesUnit *>(reinterpret_cast<const uint8_t *>(f) + f->unit_offset); }
const ShapesReplica *replicas_of(const ShapesHeader *f) { return reinterpret_cast<const ShapesReplica *>(reinterpret_cast<const uint8_t *>(f) + f->replica_offset); }

// `beside`: a sector. All that a place needs has a copy near its list, so what is needed together is read in one go.
void want(Roam &r, uint32_t unit, uint8_t rank, uint32_t beside) {
    uint8_t &now = r.pool->rank[unit];
    if (now == POOL_UNWANTED) {
        if (r.count == ROAM_WISHES) return;
        const ShapesUnit &u = units_of(r.file)[unit];
        const ShapesReplica *const c = replicas_of(r.file) + u.first_replica;
        uint32_t best = 0, way = ~0u;
        for (uint32_t k = 0; k < u.replica_count; ++k) {
            const uint32_t far = c[k].sector > beside ? c[k].sector - beside : beside - c[k].sector;
            if (far < way) way = far, best = k;
        }
        r.wished[r.count++] = u.replica_count ? Roam::Wish{unit, c[best].sector, c[best].disc_bytes} : Roam::Wish{unit, 0, 0};
    }
    if (rank < now) now = rank;
}

// The file has no list for it. A list holds a square of places, some of which can be missing: the index says which.
bool nowhere(const Roam &r, int32_t x, int32_t y) {
    const auto *b = reinterpret_cast<const ShapesListBlock *>(reinterpret_cast<const uint8_t *>(r.file) + r.file->list_offset);
    for (uint32_t i = 0; i < r.file->list_blocks; ++i)
        if (b[i].bx == x >> 2 && b[i].by == y >> 2) return !(b[i].present >> ((y & 3) * 4 + (x & 3)) & 1);
    return true;
}

// The list of a place, and all that it names when the list is there. What one walks into is not in this store yet.
void want_place(Roam &r, int32_t x, int32_t y, uint8_t rank) {
    if (nowhere(r, x, y)) return; // its list would come, not have it, be wanted by nobody, go, and be asked for again
    const uint32_t list = terrain_list(r.file, x, y);
    if (list == SHAPES_NONE) return;
    const uint8_t *const at = pool_find(*r.pool, list);
    LandPlace p;
    const uint32_t beside = replicas_of(r.file)[units_of(r.file)[list].first_replica].sector;
    if (!at) return want(r, list, rank, beside);
    if (!terrain_place(at, x, y, p)) return;
    want(r, list, rank, beside);
    const ShapesUnit *const units = units_of(r.file);
    for (uint32_t i = 0; i < p.unit_count; ++i) {
        const uint32_t unit = terrain_unit(p, i);
        if (units[unit].kind == SHAPES_SOLID) continue;
        const uint32_t stand = pool_find(*r.pool, unit) ? SHAPES_NONE : terrain_stand(r.file, *r.pool, unit);
        if (stand != SHAPES_NONE) want(r, stand, rank, beside); // it stays, and the right one comes after all for which there is nothing
        want(r, unit, stand == SHAPES_NONE ? rank : uint8_t(rank + ROAM_LATER), beside);
    }
}

void rank_all(Roam &r) {
    for (uint32_t i = 0; i < r.count; ++i) r.pool->rank[r.wished[i].unit] = POOL_UNWANTED;
    r.count = 0;
    r.full = POOL_UNWANTED;
    r.changed = false, r.make = true;
    if (r.showing) { // what is drawn stays whatever comes
        want_place(r, r.shown[0], r.shown[1], 0);
        for (uint32_t i = 0; i < r.table->stand_count; ++i) want(r, r.table->stands[i], 0, 0);
    }
    want_place(r, r.place[0], r.place[1], 1);
    // The eight around it: those first towards which one goes.
    static constexpr int8_t AROUND[8][2] = {{1, 0}, {1, 1}, {0, 1}, {-1, 1}, {-1, 0}, {-1, -1}, {0, -1}, {1, -1}}, TURN[8] = {0, 1, -1, 2, -2, 3, -3, 4};
    for (int i = 0; i < 8; ++i) {
        const int8_t *const a = AROUND[(r.way + TURN[i]) & 7];
        want_place(r, r.place[0] + a[0], r.place[1] + a[1], uint8_t(2 + i));
    }
}

} // namespace

namespace { constexpr int32_t NO_PLACE = 1 << 20, FARTHEST = 16; }

void roam_start(Roam &r, const ShapesHeader *file, Pool &pool, Roam::Wish *wished, const LandTable &table) {
    r = {};
    r.file = file, r.pool = &pool, r.wished = wished, r.full = POOL_UNWANTED;
    r.place[0] = r.place[1] = NO_PLACE;
    r.changed = true;
    r.table = &table;
    // The list of what is drawn and that of the place where one is: with a place for each nothing that stays can keep the next one out.
    uint32_t most = 0;
    for (uint32_t i = 0; i < file->unit_count; ++i)
        if (const ShapesUnit &u = units_of(file)[i]; u.kind == SHAPES_LIST && u.ram_bytes > most) most = u.ram_bytes;
    pool_keep(pool, most);
    for (int k = 0; k < 3; ++k) r.origin[k] = table.origin[k];
    r.span = ROAM_SPAN, r.gap = ROAM_GAP;
    static constexpr uint8_t TURNS[10] = {0, 0, 1, 1, 1, 2, 2, 2, 2, 2};
    memcpy(r.turns, TURNS, sizeof TURNS);
}

void roam_at(Roam &r, const float feet[3], float yaw) {
    const int32_t x = int32_t(floorf(feet[0] / r.file->place_side)), y = int32_t(floorf(feet[1] / r.file->place_side));
    const uint8_t way = uint8_t(int32_t(floorf(yaw / 0.78539816f + 0.5f)) & 7);
    // Where there is no list one stays with what there was.
    if ((x != r.place[0] || y != r.place[1]) && !nowhere(r, x, y)) r.place[0] = x, r.place[1] = y, r.ready = 0, r.changed = true;
    // Whoever comes to stand on such a place, as from a save, has the nearest that has one.
    for (int32_t far = 1; r.place[0] == NO_PLACE && far <= FARTHEST; ++far)
        for (int32_t j = -far; j <= far; ++j)
            for (int32_t i = -far; i <= far; ++i)
                if ((abs(i) == far || abs(j) == far) && !nowhere(r, x + i, y + j)) r.place[0] = x + i, r.place[1] = y + j, r.ready = 0, r.changed = true;
    if (way != r.way) r.way = way, r.changed = true;
    if (r.changed) rank_all(r);
    if (r.pool->picture % 8 == 0) r.full = POOL_UNWANTED; // something may have gone out of use
}

uint32_t roam_off(const Roam &r, const float feet[3]) {
    const int32_t x = int32_t(floorf(feet[0] / r.file->place_side)), y = int32_t(floorf(feet[1] / r.file->place_side));
    if (!nowhere(r, x, y)) return 0;
    const int32_t across = abs(x - r.place[0]), along = abs(y - r.place[1]);
    return uint32_t(across > along ? across : along);
}

void roam_came(Roam &r, uint32_t unit) {
    pool_there(*r.pool, unit);
    if (units_of(r.file)[unit].kind == SHAPES_LIST) r.changed = true;
    r.make = true;
    uint8_t &rank = r.pool->rank[unit];
    if (rank == ROAM_LATER || rank == ROAM_LATER + 1) r.better = true;
    if (rank >= ROAM_LATER && rank != POOL_UNWANTED) rank = uint8_t(rank - ROAM_LATER); // it is there now: nothing of a place farther away may take its room
}

bool roam_make(Roam &r, uint32_t drawn) {
    if (!r.make) return false;
    const ShapesUnit *const units = units_of(r.file);
    Pool &pool = *r.pool;
    const uint8_t *from = nullptr;
    uint32_t unit = SHAPES_NONE;
    uint8_t rank = r.full;
    for (uint32_t i = 0; i < r.count; ++i) {
        const Roam::Wish &w = r.wished[i];
        if (w.bytes || pool.rank[w.unit] >= rank || pool_has(pool, w.unit)) continue;
        const uint32_t base = units[w.unit].fallback_unit;
        const uint8_t *const p = base == SHAPES_NONE ? nullptr : pool_find(pool, base);
        if (base != SHAPES_NONE && !p) continue;
        unit = w.unit, rank = pool.rank[unit], from = p;
    }
    if (unit == SHAPES_NONE) return r.make = false;
    uint8_t *const to = pool_take(pool, unit, terrain_bytes(units[unit]), drawn);
    if (!to) {
        r.full = rank;
        return r.make = false;
    }
    if (units[unit].fallback_unit != SHAPES_NONE) from = pool_find(pool, units[unit].fallback_unit); // it may not have gone, but it is asked again
    if (!terrain_make(r.file, units[unit], from, to)) {
        pool_drop(pool, unit);
        return r.make = false;
    }
    terrain_ready(r.file, pool.memory, uint32_t(to - pool.memory), unit, r.origin);
    pool_there(pool, unit);
    return true;
}

bool roam_ready(Roam &r, LandPlace &p) {
    const bool again = r.showing && r.place[0] == r.shown[0] && r.place[1] == r.shown[1];
    if (again && (!r.better || r.pool->picture - r.since < ROAM_AGAIN)) return false;
    if (again) r.ready = 0;
    const uint32_t list = terrain_list(r.file, r.place[0], r.place[1]);
    const uint8_t *const at = list == SHAPES_NONE ? nullptr : pool_find(*r.pool, list);
    if (!at || !terrain_place(at, r.place[0], r.place[1], p)) return false;
    const ShapesUnit *const units = units_of(r.file);
    // One after the other: with a rank before all others none of them goes away again.
    for (; r.ready < p.unit_count; ++r.ready) {
        const uint32_t unit = terrain_unit(p, r.ready);
        if (units[unit].kind != SHAPES_SOLID && !pool_find(*r.pool, unit) && terrain_stand(r.file, *r.pool, unit) == SHAPES_NONE) return false;
    }
    return true;
}

void roam_shown(Roam &r) {
    r.shown[0] = r.place[0], r.shown[1] = r.place[1], r.showing = true, r.changed = true, r.since = r.pool->picture;
}

namespace {

// The units of the place before that this one does not have; both lists rise. When there are too many nothing fades.
void going(LandTable &t, const LandTable &was, const LandPlace &now, const LandPlace &before, const Pool &pool) {
    uint32_t k = 0;
    t.going_count = 0;
    const auto add = [&](uint32_t unit) {
        if (!pool_find(pool, unit)) return; // something else was drawn for it
        if (t.going_count < LAND_STANDS) t.going[t.going_count++] = unit;
        else t.fading = false;
    };
    for (uint32_t i = 0; i < before.unit_count; ++i) {
        const uint32_t unit = terrain_unit(before, i);
        while (k < now.unit_count && terrain_unit(now, k) < unit) ++k;
        if (k == now.unit_count || terrain_unit(now, k) != unit) add(unit);
    }
    for (uint32_t i = 0; i < was.stand_count; ++i) add(was.stands[i]);
}

// What stands in for something in a table that is being made: when the right one has come nobody else wants it, and the store throws it out
// first. The table draws from it all the same.
void stay(const LandTable &made, Pool &pool) {
    for (uint32_t i = 0; i < made.stand_count; ++i)
        if (pool_has(pool, made.stands[i])) pool_drawn(pool, made.stands[i]);
}

} // namespace

RoamMakes roam_table(Roam &r, RoamTables &t, uint32_t most, const char *&problem) {
    problem = nullptr;
    if (t.making) { // for the same place, all of it stays there: it is wanted before all others
        const uint32_t list = terrain_list(r.file, r.place[0], r.place[1]);
        LandPlace p;
        const uint8_t *const at = pool_find(*r.pool, list);
        t.making = t.made.place[0] == r.place[0] && t.made.place[1] == r.place[1] && at && terrain_place(at, r.place[0], r.place[1], p) && p.uses == t.coming.uses;
        if (!t.making) r.better = true; // what had come for it is still not drawn
    }
    if (!t.making) {
        if (!roam_ready(r, t.coming)) return RoamMakes::NOTHING;
        t.made.place[0] = r.place[0], t.made.place[1] = r.place[1];
        problem = terrain_begin_table(t.building, t.made, r.file, *r.pool, t.coming, r.showing ? &t.drawn : nullptr);
        t.making = !problem;
        r.better = false; // what comes from now on may be missing in it
    }
    const bool done = !problem && terrain_go(t.building, most, problem);
    if (problem) {
        t.making = false, r.ready = 0, r.better = true;
        return RoamMakes::NOTHING;
    }
    stay(t.made, *r.pool);
    if (!done) return RoamMakes::GOES_ON;
    t.hurry = t.drawn.fading;
    return t.hurry ? RoamMakes::NOTHING : RoamMakes::DONE;
}

void roam_change(Roam &r, RoamTables &t) {
    if (r.showing) terrain_drawn(t.drawn, t.place, *r.pool);
    terrain_end(t.building);
    const LandTable was = t.drawn;
    t.drawn = t.made, t.made = was;
    if (t.drawn.fading) going(t.drawn, was, t.coming, t.place, *r.pool);
    terrain_fade(t.drawn);
    t.place = t.coming, t.making = t.hurry = false;
    if (roam_edges_due(t)) roam_edges(r, t);
    roam_shown(r);
}

bool roam_edges_due(const RoamTables &t) { return t.drawn.edges_wait && (!t.drawn.fading || t.drawn.clock >= FADE_TURNS * FADE_PART); }
void roam_edges(const Roam &r, RoamTables &t) { terrain_edges(t.drawn, r.file, *r.pool, nullptr); }

void roam_fade(RoamTables &t, Pool &pool, uint32_t pictures) {
    if (t.making) stay(t.made, pool); // also in a picture that has no time left to go on with it
    if (!t.drawn.fading) return;
    for (uint32_t i = 0; i < t.drawn.going_count; ++i) pool_drawn(pool, t.drawn.going[i]);
    t.drawn.clock += t.hurry ? pictures * ROAM_HURRY : pictures;
    terrain_fade(t.drawn);
}

bool roam_next(Roam &r, uint32_t head, uint32_t most, uint32_t drawn, RoamRead &out) {
    const ShapesUnit *const units = units_of(r.file);
    Pool &pool = *r.pool;
    // First the place where one is, then the three towards which one goes, then the others; and of those the next one on the disc, always
    // forward and then from the beginning again, because what costs is the way of the drive.
    const auto turn = [&r](uint8_t rank) { return rank < ROAM_LATER ? uint32_t(r.turns[rank]) : 10u + r.turns[rank - ROAM_LATER]; };
    const Roam::Wish *best = nullptr;
    uint32_t of = 255, way = 0;
    for (uint32_t i = 0; i < r.count; ++i) {
        const Roam::Wish &w = r.wished[i];
        const uint8_t rank = pool.rank[w.unit];
        if (rank >= r.full || pool_has(pool, w.unit) || !w.bytes) continue;
        const uint32_t t = turn(rank), far = w.sector - head; // behind the head: very far, since it has no sign
        if (t > of || (t == of && far >= way)) continue;
        best = &w, of = t, way = far;
    }
    if (!best) return false;
    const auto sectors = [](uint32_t bytes) { return (bytes + SHAPES_SECTOR - 1) / SHAPES_SECTOR; };
    // What else is missing and lies there. More than there are places for: those that lie next.
    const uint32_t at = best->sector;
    Roam::Wish found[ROAM_AT_ONCE];
    uint32_t n = 0;
    for (uint32_t i = 0; i < r.count; ++i) {
        const Roam::Wish &w = r.wished[i];
        if (!w.bytes || w.sector < at || w.sector + sectors(w.bytes) > at + (&w == best ? most : r.span) || pool.rank[w.unit] >= r.full || pool_has(pool, w.unit)) continue;
        uint32_t j = n < ROAM_AT_ONCE ? n++ : found[n - 1].sector > w.sector ? n - 1 : n;
        if (j == n) continue;
        for (; j > 0 && found[j - 1].sector > w.sector; --j) found[j] = found[j - 1];
        found[j] = w;
    }
    out.sector = at, out.count = 0, out.sectors = 0;
    for (uint32_t i = 0; i < n; ++i) {
        if (found[i].sector > at + out.sectors + r.gap) break;
        const uint32_t unit = found[i].unit;
        if (!pool_take(pool, unit, terrain_bytes(units[unit]), drawn, units[unit].kind == SHAPES_LIST)) {
            if (pool.rank[unit] < r.full) r.full = pool.rank[unit]; // nor for what is wanted later
            if (unit == best->unit) break;
            continue;
        }
        out.of[out.count++] = {unit, (found[i].sector - at) * SHAPES_SECTOR, found[i].bytes};
        out.sectors = found[i].sector + sectors(found[i].bytes) - at;
    }
    return out.count > 0;
}
