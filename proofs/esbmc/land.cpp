// The index of a land: every piece lies in the memory that is made for it.
#include "core/land.cpp"
#include "core/packed.cpp"

#include "any.h"

int main() {
    uint32_t size;
    const auto *f = any<LandHeader>(size, sizeof(LandHeader) + 4 * sizeof(LandPiece) + 3);
    if (land_check(f, size)) return 0;
    const uint64_t memory = land_memory(f);
    law(memory >= (f->most_memory ? f->most_memory : f->most_bytes) && memory % 2048 == 0 && memory <= 32 << 20, "the memory is what the index promises, and a console has it");
    const LandPiece &p = land_pieces(f)[below(f->across * f->down)];
    const uint64_t place = p.packed ? packed_place(packed_head(p)) : 0, read = p.packed ? p.packed : p.bytes;
    law((place + read + 2047) / 2048 * 2048 <= memory && p.bytes <= memory, "a piece fits, in whole sectors and unpacked");
    law(!p.packed || p.packed > sizeof(PackedHeader), "a packed piece is more than its head");
    reached();
}
