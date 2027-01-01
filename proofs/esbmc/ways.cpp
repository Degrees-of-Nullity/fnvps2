// The map of the ways.
#include "core/ways.cpp"

#include "any.h"

int main() {
    uint32_t size;
    const auto *f = any<WaysHeader>(size, sizeof(WaysHeader) + 3 * 12 + 2 * sizeof(WaysTile) + 12);
    only(size < sizeof *f || (f->points <= 3 && f->tiles <= 2 && f->across <= 2 && f->down == 1 && f->point_offset == sizeof *f && f->tile_offset == sizeof *f + 36));
    if (ways_check(f, size)) return 0;
    const uint32_t i = below(f->tiles), e = below(3);
    const WaysTile &t = table<WaysTile>(f, f->tile_offset)[i];
    law(t.corner[e] < f->points && (t.beside[e] == WAYS_NONE || (t.beside[e] < f->tiles && t.beside[e] != i)), "its corners and neighbours are there");
    const uint32_t *start = table<uint32_t>(f, f->start_offset), square = below(f->across * f->down);
    law(start[square] <= start[square + 1] && f->index_offset + start[square + 1] * 2 <= size, "what lies in a square is in the file");
    reached();
}
