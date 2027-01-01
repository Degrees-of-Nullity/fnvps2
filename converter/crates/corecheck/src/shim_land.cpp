#include "glow.h"
#include "land.h"

extern "C" {
void law_land_light(const LandHeader *f, const float *at, Lit *lit) {
    Glow g;
    glow_even(g, f->light);
    light(g, at, *lit);
}
uint32_t law_land_size() { return sizeof(Land); }
const char *law_land_check(const LandHeader *f, uint32_t size) { return land_check(f, size); }
void law_land_start(Land *l, const LandHeader *f, int piece, const float *feet) { land_start(*l, f, piece, feet); }
LandDo law_land_step(Land *l, const float *feet, float yaw, float dt) { return land_step(*l, feet, yaw, dt); }
void law_land_told(Land *l, LandNews news) { land_told(*l, news); }
bool law_land_keep(const Land *l, float *feet, const float *before) { return land_keep(*l, feet, before); }
int law_land_square(const LandHeader *f, const float *at) { return land_square(f, at); }
float law_land_beyond(const LandHeader *f, int piece, const float *at) { return land_beyond(f, piece, at); }
}
// The first piece of a file of land, `bytes` of it at `disc`, comes `part` bytes at a time and is unpacked `most` at a time.
// 1: it is there whole; -1: damaged; 0: it never ends. Read and written is only `memory`, land_memory(f) bytes.
#include <string.h>
extern "C" uint32_t law_land_memory(const LandHeader *f) { return land_memory(f); }
extern "C" int law_coming(const LandHeader *f, const uint8_t *disc, uint8_t *memory, uint32_t part, uint32_t most) {
    const LandPiece &p = *land_pieces(f);
    Coming c = coming_start(p, memory);
    const uint32_t bytes = p.packed ? p.packed : p.bytes;
    const uint32_t all = (bytes + 2047) & ~2047u; // the drive writes whole sectors into c.to
    for (uint32_t read = 0, turns = 0; turns < 100000; ++turns) {
        const uint32_t n = part < all - read ? part : all - read;
        if (n) memcpy(const_cast<uint8_t *>(c.to) + read, disc + read, n);
        read += n;
        if (const int r = coming_go(c, p, read < bytes ? read : bytes, most); r < 0 || (r > 0 && read >= all)) return r;
    }
    return 0;
}
