#include "region.h"

#include <malloc.h>

namespace {
constexpr u32 STEP = 1024, RESERVE = 1024 * 1024, WHOLE = 32 * 1024 * 1024;
u8 *memory;
u32 size, used, top_used;
} // namespace

void region_start() {
    for (size = WHOLE; size > RESERVE; size -= STEP) {
        memory = static_cast<u8 *>(memalign(64, size));
        if (!memory) continue;
        free(memory);
        size -= RESERVE;
        memory = static_cast<u8 *>(memalign(64, size));
        if (memory) break;
    }
    if (!memory) size = 0;
    used = top_used = 0;
}

void region_release() {
    free(memory);
    memory = nullptr;
    size = used = top_used = 0;
}

void region_reset() { used = 0; }

void *region_take(u32 bytes) {
    const u32 avail = size - top_used - used;
    if (bytes > avail) return nullptr;
    void *p = memory + used;
    const u32 whole = (bytes + 63) & ~63u;
    used = whole > avail ? size - top_used : used + whole;
    return p;
}

u32 region_mark() { return used; }
void region_back(u32 mark) { used = mark; }
u32 region_size() { return size; }
u32 region_left() { return size - top_used - used; }
void *region_spare() { return memory + used; }

void *region_top_take(u32 bytes) {
    const u32 whole = (bytes + 63) & ~63u;
    if (top_used || whole > size - used) return nullptr;
    top_used = whole;
    return memory + size - top_used;
}

void region_top_free() { top_used = 0; }
