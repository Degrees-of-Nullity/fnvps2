// The table of UNDER.DAT: every body lies inside the file with no 32-bit overflow.
#include "play/under.h"

#include <string.h>

// Only under_check is linked here (avoids pulling the rest of play into ESBMC).
#include "play/under.cpp"

#include "any.h"

int main() {
    uint32_t size;
    const auto *f = any<UnderHeader>(size, UNDER_HEAD + 2 * sizeof(ActorHeader));
    only(size < sizeof *f || f->count <= 4);
    if (under_check(f, size)) return 0;
    if (f->count == 0) return 0;
    const uint32_t i = below(f->count);
    const UnderBody &e = reinterpret_cast<const UnderBody *>(f + 1)[i];
    law(e.sector >= UNDER_HEAD / UNDER_SECTOR, "a body starts after the table");
    law(uint64_t(e.sector) * UNDER_SECTOR + uint64_t(e.bytes) <= size, "a body lies wholly inside the file");
    law(e.bytes >= sizeof(ActorHeader), "a body holds its header");
    const uint32_t padded = (e.bytes + (UNDER_SECTOR - 1)) / UNDER_SECTOR * UNDER_SECTOR;
    law(padded >= e.bytes, "sector-rounded read size does not wrap 32 bits");
    reached();
}
