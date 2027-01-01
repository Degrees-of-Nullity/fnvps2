#include "pool.h"

#include <stdlib.h>

// The store by itself: what it is asked, and all that it holds.
struct PoolTest {
    Pool pool;
    uint16_t *block;
    uint8_t *rank, *memory;
};
extern "C" {
PoolTest *pool_new(uint32_t bytes, uint32_t units) {
    auto *t = static_cast<PoolTest *>(malloc(sizeof(PoolTest)));
    t->block = static_cast<uint16_t *>(malloc(units * 2));
    t->rank = static_cast<uint8_t *>(malloc(units));
    t->memory = static_cast<uint8_t *>(malloc(bytes));
    pool_make(t->pool, t->memory, bytes, t->block, t->rank, units);
    return t;
}
void pool_free(PoolTest *t) { free(t->block), free(t->rank), free(t->memory), free(t); }
// Where it goes, or -1.
int64_t pool_test_take(PoolTest *t, uint32_t unit, uint32_t bytes, uint32_t drawn, bool first) {
    const uint8_t *at = pool_take(t->pool, unit, bytes, drawn, first);
    return at ? at - t->memory : -1;
}
// Where the first of the two places begins.
uint32_t pool_test_keep(PoolTest *t, uint32_t bytes) { return pool_keep(t->pool, bytes), t->pool.kept; }
void pool_test_there(PoolTest *t, uint32_t unit) { pool_there(t->pool, unit); }
void pool_test_drop(PoolTest *t, uint32_t unit) { pool_drop(t->pool, unit); }
void pool_test_rank(PoolTest *t, uint32_t unit, uint8_t rank) { t->rank[unit] = rank; }
void pool_test_picture(PoolTest *t, uint32_t picture) { t->pool.picture = picture; }
void pool_test_drawn(PoolTest *t, uint32_t unit) { pool_drawn(t->pool, unit); }
int64_t pool_test_find(const PoolTest *t, uint32_t unit) {
    const uint8_t *at = pool_find(t->pool, unit);
    return at ? at - t->memory : -1;
}
uint32_t pool_test_used(const PoolTest *t) { return t->pool.used; }
// The units in the order of their places: `out` has four numbers for each. How many.
uint32_t pool_test_all(const PoolTest *t, uint32_t *out) {
    uint32_t n = 0;
    for (uint16_t b = t->pool.blocks[0].after; b != POOL_NONE; b = t->pool.blocks[b].after, ++n) {
        const PoolBlock &x = t->pool.blocks[b];
        out[4 * n] = x.unit, out[4 * n + 1] = x.at, out[4 * n + 2] = x.bytes, out[4 * n + 3] = x.there;
    }
    return n;
}
}
