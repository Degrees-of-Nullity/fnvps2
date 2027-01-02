// What only the tests ask of the reader of the shapes land file, beside src/shim.cpp.
#include "shapes.h"
#include "terrain.h"

#include <string.h>

extern "C" {
const char *reader_head(const uint8_t *file, uint32_t at, uint32_t copy, const uint8_t *head) {
    PackedHeader h;
    memcpy(&h, head, sizeof h);
    return shapes_head_check(reinterpret_cast<const ShapesHeader *>(file), at, copy, h);
}
// The payload of a unit, with what a list is compared with when there is no whole file: the model of each thing, and how many groups the shapes have.
const char *reader_uses(const uint8_t *file, uint32_t at, const uint8_t *payload, uint64_t size, const uint32_t *models, uint32_t things, const ShapesShapeGroup *shapes, uint32_t count) {
    const ShapesGroups groups{models, things, shapes, count};
    return shapes_unit_check(reinterpret_cast<const ShapesHeader *>(file), at, payload, size, &groups);
}
// A patch of the ground with this key, as if its entry said that it has so many bytes.
bool reader_make(const uint8_t *file, uint32_t key, uint32_t bytes, const uint8_t *from, uint8_t *to) {
    ShapesUnit u = {};
    u.kind = SHAPES_GROUND, u.key = key, u.ram_bytes = bytes;
    return terrain_make(reinterpret_cast<const ShapesHeader *>(file), u, from, to);
}
void reader_grain(uint8_t *pixels, uint32_t *palette) { terrain_grain(pixels, palette); }
}
