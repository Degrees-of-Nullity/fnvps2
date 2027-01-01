#include "pool.h"

namespace {

uint32_t round_up(uint32_t bytes) { return (bytes + POOL_ALIGN - 1) & ~(POOL_ALIGN - 1); }

void unlink(Pool &p, uint16_t b) {
    PoolBlock &x = p.blocks[b];
    p.block[x.unit] = POOL_NONE;
    p.used -= x.bytes;
    p.blocks[x.before].after = x.after;
    if (x.after != POOL_NONE) p.blocks[x.after].before = x.before;
    if (p.hand == b) p.hand = x.before;
    x.after = p.empty;
    p.empty = b;
}

// The blocks between `a` and `b` can go, and there is enough room at `at` when they have. False: no such place after `from` that lies between `low`
// and `high`.
struct Gap { uint16_t a, b; uint32_t at; };
template <class May> bool gap(const Pool &p, uint16_t from, uint32_t need, May may, Gap &out, uint32_t low, uint32_t high) {
    uint16_t a = from, b = p.blocks[from].after;
    const auto begins = [&](uint16_t k) { const uint32_t at = p.blocks[k].at + p.blocks[k].bytes; return at > low ? at : low; };
    const auto ends = [&](uint16_t k) { return k == POOL_NONE || p.blocks[k].at > high ? high : p.blocks[k].at; };
    const auto fits = [&](uint16_t k, uint16_t l) { const uint32_t begin = begins(k), end = ends(l); return end > begin && end - begin >= need; };
    for (;;) {
        if (fits(a, b)) break;
        if (b == POOL_NONE || p.blocks[b].at >= high) return false;
        if (!may(p.blocks[b])) a = b;
        b = p.blocks[b].after;
    }
    for (;;) { // no more than have to
        const uint16_t c = p.blocks[a].after;
        if (c == b) break;
        if (!fits(c, b)) break;
        a = c;
    }
    out = {a, b, begins(a)};
    return true;
}

} // namespace

void pool_make(Pool &p, uint8_t *memory, uint32_t bytes, uint16_t *block, uint8_t *rank, uint32_t units) {
    p.memory = memory, p.bytes = bytes & ~(POOL_ALIGN - 1), p.units = units, p.block = block, p.rank = rank;
    for (uint32_t i = 0; i < units; ++i) block[i] = POOL_NONE, rank[i] = POOL_UNWANTED;
    p.blocks[0] = {0, 0, 0, 0, POOL_NONE, POOL_NONE, false};
    for (uint32_t i = 1; i < POOL_BLOCKS; ++i) p.blocks[i].after = i + 1 < POOL_BLOCKS ? uint16_t(i + 1) : POOL_NONE;
    p.empty = 1, p.hand = 0, p.picture = 1, p.used = p.thrown = 0, p.kept = p.bytes;
    p.large = p.bytes / 5 * 2; // of 40, 45, 50 and 60 in a hundred the one with which whoever runs waits least (57.9)
}

void pool_keep(Pool &p, uint32_t bytes) { p.kept = p.bytes - 2 * round_up(bytes < p.bytes / 4 ? bytes : p.bytes / 4 - POOL_ALIGN); }

uint8_t *pool_take(Pool &p, uint32_t unit, uint32_t bytes, uint32_t drawn, bool first) {
    const uint32_t need = round_up(bytes);
    if (need == 0 || need > p.bytes || pool_has(p, unit)) return nullptr;
    const auto free = [&](const PoolBlock &b) { return b.there && b.drawn <= drawn; };
    const auto unwanted = [&](const PoolBlock &b) { return free(b) && p.rank[b.unit] == POOL_UNWANTED; };
    const auto later = [&](const PoolBlock &b) { return free(b) && p.rank[b.unit] > p.rank[unit]; };
    Gap g;
    // What is large lies towards the end, and what is small comes among it only when there is no room elsewhere: it stays, and breaks up the room.
    // Of the small ones each goes behind the last one: so what lies long goes first, and what comes together lies together.
    const bool large = need >= POOL_LARGE;
    uint16_t from = p.hand;
    if (large) for (from = 0; p.blocks[from].after != POOL_NONE && p.blocks[from].at + p.blocks[from].bytes < p.large;) from = p.blocks[from].after;
    else if (p.blocks[from].at >= p.large) from = 0;
    const auto look = [&](auto may) {
        const uint32_t half = p.kept + (p.bytes - p.kept) / 2;
        if (first && (gap(p, 0, need, may, g, p.kept, half) || gap(p, 0, need, may, g, half, p.bytes))) return true;
        const uint32_t end = large ? p.kept : p.large;
        return gap(p, from, need, may, g, 0, end) || gap(p, 0, need, may, g, 0, end) || (!large && gap(p, 0, need, may, g, 0, p.kept));
    };
    const auto found = [&] { return look(unwanted) || look(later); };
    if (!found()) return nullptr;
    if (p.empty == POOL_NONE && p.blocks[g.a].after == g.b) { // as many blocks as there may be, and none would go: another one does
        uint16_t goes = POOL_NONE;
        for (uint16_t b = p.blocks[0].after; b != POOL_NONE; b = p.blocks[b].after) {
            if (unwanted(p.blocks[b])) goes = b;
            if (goes == b) break;
            if (goes == POOL_NONE && later(p.blocks[b])) goes = b;
        }
        if (goes == POOL_NONE) return nullptr;
        if (from == goes) from = 0;
        unlink(p, goes), ++p.thrown;
        found();
    }
    while (p.blocks[g.a].after != g.b) unlink(p, p.blocks[g.a].after), ++p.thrown;
    const uint16_t b = p.empty;
    p.empty = p.blocks[b].after;
    p.blocks[b] = {g.at, need, unit, 0, g.a, g.b, false};
    p.blocks[g.a].after = b;
    if (g.b != POOL_NONE) p.blocks[g.b].before = b;
    p.block[unit] = b;
    if (!large && !first) p.hand = b;
    p.used += need;
    return p.memory + p.blocks[b].at;
}

void pool_drop(Pool &p, uint32_t unit) {
    if (pool_has(p, unit)) unlink(p, p.block[unit]);
}
