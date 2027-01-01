// The head of a packed file.
#include "core/packed.cpp"

#include "any.h"

int main() {
    const PackedHeader h{{'P', 'A', 'C', 'K'}, nondet_uint(), nondet_uint(), nondet_uint()};
    if (packed_check(h, nondet_uint())) return 0;
    law(uint64_t(packed_place(h)) + h.packed < uint64_t(h.room) + 64 && h.size <= h.room, "the file and what becomes of it lie in the room and 63 bytes");
    law(h.packed > sizeof h, "it is more than its head");
    reached();
}
