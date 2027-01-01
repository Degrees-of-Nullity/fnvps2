#include "shapes.h"

#include "crc.h"
#include "packet.h"
#include <math.h>
#include <string.h>

namespace {

bool finite(float v) { return v - v == 0.0f; }
bool power(uint32_t v) { return v != 0 && (v & (v - 1)) == 0; }
bool side_ok(uint32_t side) { return side >= 8 && side <= 256 && power(side); }
// A power of two that the VU can count with, as in room.cpp.
bool step_power(float v) {
    uint32_t bits;
    memcpy(&bits, &v, 4);
    return (bits & 0x807fffff) == 0 && v >= 1.0f / 65536.0f && v <= 65536.0f * 16.0f;
}
uint32_t bits_set(uint32_t v) {
    uint32_t n = 0;
    for (; v; v &= v - 1) n++;
    return n;
}
// The four numbers at the beginning of a place in a list (format/shapes.md, kind 6).
struct Square {
    int16_t x, y;
    uint16_t uses, refs;
};
// The numbers of a list, read where they lie: a use is 7 to 14 bytes long, so a place does not lie on a word.
Square square_at(const uint8_t *at) {
    Square s;
    memcpy(&s, at, sizeof s);
    return s;
}
uint32_t word_at(const uint8_t *at) {
    uint32_t v;
    memcpy(&v, at, 4);
    return v;
}
// Whether a unit has coarser ones that stand for it when it is late. For ground that is the table of the whole cells, which is always there.
bool layered(uint8_t kind) { return kind == SHAPES_SHAPE || kind == SHAPES_TEXTURE || kind == SHAPES_FAR; }

// What the key of a ground unit says: its cell, the patch, the step as a power of two, and whether it is distant.
struct GroundKey {
    int32_t cell[2];
    uint32_t patch, step, distant;
};
GroundKey ground_key(uint32_t key) { return {{int32_t(key >> 16 & 255) - 128, int32_t(key >> 24) - 128}, key >> 8 & 255, key >> 1 & 127, key & 1}; }
// Patches are made by the engine; what they are made from lies on the disc.
bool made(const ShapesUnit &u) { return u.kind == SHAPES_GROUND && ground_key(u.key).patch <= SHAPES_WHOLE; }

template <class T> const T *table(const void *file, uint64_t offset) { return reinterpret_cast<const T *>(static_cast<const uint8_t *>(file) + offset); }

// A table of `count` entries of `each` bytes at `offset`: not before `from`, whole up to `end`, and as far apart as
// it must be. The size is not made, since `count` may be too large for 64 bits once it has `each` bytes: what is
// left is shared out instead.
bool inside(uint64_t offset, uint64_t count, uint64_t each, uint32_t apart, uint64_t from, uint64_t end) {
    return offset % apart == 0 && offset >= from && offset <= end && count <= (end - offset) / each;
}
// A table of the index: behind the header and whole in the index.
bool in_index(uint64_t offset, uint64_t count, uint64_t each, uint32_t apart, uint64_t index) {
    return inside(offset, count, each, apart, sizeof(ShapesHeader), index);
}

// The units are in order of kind, key and level, so one is found by halves.
const ShapesUnit *find_unit(const ShapesHeader *file, uint8_t kind, uint32_t key) {
    const ShapesUnit *const units = table<ShapesUnit>(file, file->unit_offset);
    uint64_t low = 0, high = file->unit_count; // every unit before `low` comes before (kind, key), none from `high` on does
    while (low < high) {
        const uint64_t mid = (low + high) / 2;
        if (units[mid].kind < kind || (units[mid].kind == kind && units[mid].key < key)) low = mid + 1;
        else high = mid;
    }
    return low < file->unit_count && units[low].kind == kind && units[low].key == key ? units + low : nullptr;
}

// Places in a cell: the header says that a cell is a whole number of places.
double places_per_cell(const ShapesHeader &h) { return double(h.cell_side) / double(h.place_side); }
// The row of the cell grid that the place square `q` lies in, counted from the first.
int64_t cell_row(double places, int64_t q) { return int64_t(floor(double(q) / places)); }

// The blocks of four by four places that the place grid touches, by their coordinates: the grid may begin in the
// middle of a block.
struct BlocksSpan {
    int32_t first[2];
    uint32_t count[2];
};
BlocksSpan blocks_span(const ShapesHeader &h) {
    const int64_t low[2] = {h.place_low[0], h.place_low[1]}, sides[2] = {h.place_across, h.place_down};
    BlocksSpan s;
    for (int k = 0; k < 2; k++) s.first[k] = int32_t(low[k] >> 2), s.count[k] = uint32_t(((low[k] + sides[k] - 1) >> 2) - s.first[k] + 1);
    return s;
}

// ---- The payloads, each one after its checksum was found right. --------------------------------===========

const char *packet_controls(const uint8_t *p, uint32_t batch_at, uint32_t batches, bool own) {
    for (uint32_t i = 0; i < batches; i++) {
        RoomBatch b;
        memcpy(&b, p + uint64_t(batch_at) + uint64_t(i) * sizeof(RoomBatch), sizeof b);
        uint32_t zero;
        memcpy(&zero, &b.zero, 4);
        if (!own && zero != 0) return "shapes: a GRND batch has a reserved word set";
        const uint32_t n = b.count;
        const uint32_t places = (3u * n + 1u) / 2u;
        const uint32_t qwords = packet_qwords(n);
        for (uint32_t w = 0; w < qwords; w++) {
            const bool data = w >= PACKET_PLACES && w < PACKET_PLACES + places;
            if (data) continue;
            uint32_t word;
            memcpy(&word, p + uint64_t(b.packet) + uint64_t(w) * 4, 4);
            if (word != 0) return own ? "shapes: a SHPL packet control word is not zero" : "shapes: a GRND packet control word is not zero";
        }
        if (n & 1u) {
            uint16_t pad;
            memcpy(&pad, p + uint64_t(b.packet) + uint64_t(PACKET_PLACES + places - 1u) * 4u + 2u, 2);
            if (pad != 0) return own ? "shapes: a SHPL packet padding byte is not zero" : "shapes: a GRND packet padding byte is not zero";
        }
    }
    return nullptr;
}

const char *shape_check(const ShapesHeader *file, const ShapesUnit &u, const uint8_t *payload) {
    const ShapesShape &s = *reinterpret_cast<const ShapesShape *>(payload);
    if (s.groups == 0 || s.groups > 64) return "shapes: a shape without 1 to 64 groups";
    if (s.zero != 0) return "shapes: a shape with bits that are not known";
    if (!finite(s.error) || !(s.error >= 0.0f)) return "shapes: the error of a shape is damaged";
    const uint64_t groups = sizeof s, batches = groups + uint64_t(s.groups) * sizeof(ShapesGroup), end = batches + uint64_t(s.batches) * sizeof(RoomBatch);
    if (end > u.ram_bytes) return "shapes: the tables of a shape do not fit in it";
    if (s.packet_offset % 16 != 0) return "shapes: the packets of a shape do not begin every 16 bytes";
    if (s.packet_offset < end) return "shapes: the packets of a shape lie in its tables";
    const ShapesGroup *g = reinterpret_cast<const ShapesGroup *>(payload + groups);
    uint64_t next = 0;
    for (uint32_t i = 0; i < s.groups; i++, g++) {
        if (g->batches == 0 || g->first_batch != next) return "shapes: the groups of a shape do not divide its batches";
        next += g->batches;
        for (int k = 0; k < 3; k++)
            if (!finite(g->min[k]) || !finite(g->max[k]) || !(g->min[k] <= g->max[k])) return "shapes: the box of a group is damaged";
    }
    if (next != s.batches) return "shapes: the groups of a shape do not divide its batches";
    const RoomBatch *b = reinterpret_cast<const RoomBatch *>(payload + batches);
    for (uint32_t i = 0; i < s.batches; i++, b++) {
        uint32_t own; // the word that is zero in a room holds what a batch of a shape has of its own: bit 0 is unlit, two bits say on how many surfaces it lies, two bytes are its hue
        memcpy(&own, &b->zero, 4);
        if (own & 0xff0000f8u) return "shapes: a batch with flags that are not known";
        // Red and green times 64; the three together are 3, and blue is what these leave.
        if ((own >> 8 & 255) + (own >> 16 & 255) > 192) return "shapes: a batch with more red and green than a hue has";
        if (!find_unit(file, SHAPES_TEXTURE, b->texture)) return "shapes: a batch names a texture that is not in the file";
    }
    // The texture of a batch is a key here, not a place in a table: nothing is below every key.
    if (!batches_right(payload, u.ram_bytes, uint32_t(batches), s.batches, SHAPES_NONE, s.packet_offset, s.corners)) return "shapes: a batch of a shape is damaged";
    if (const char *why = packet_controls(payload, uint32_t(batches), s.batches, true)) return why;
    return nullptr;
}

const char *card_check(const ShapesUnit &u, const uint8_t *payload) {
    const ShapesCard &c = *reinterpret_cast<const ShapesCard *>(payload);
    if (!side_ok(c.width) || !side_ok(c.height)) return "shapes: the sides of a card are not a power of two from 8 to 256";
    if (!finite(c.half_width) || !(c.half_width > 0.0f) || !finite(c.height_z) || !(c.height_z > 0.0f)) return "shapes: the measures of a card are damaged";
    if (c.zero != 0) return "shapes: a card with bits that are not known";
    const uint64_t raw = sizeof c + 64 + uint64_t(c.width) * c.height / 2;
    if (((raw + 15) & ~uint64_t(15)) != u.ram_bytes) return "shapes: a card is not as long as its sides say";
    return nullptr;
}

const char *texture_check(const ShapesUnit &u, const uint8_t *payload) {
    const ShapesTexture &t = *reinterpret_cast<const ShapesTexture *>(payload);
    if (!side_ok(t.width) || !side_ok(t.height)) return "shapes: the sides of a texture are not a power of two from 8 to 256";
    if (t.bpp != 4 && t.bpp != 8) return "shapes: unknown bpp of a texture";
    if (t.kind > ADD) return "shapes: unknown kind of texture";
    if (t.zero != 0) return "shapes: a texture with bits that are not known";
    const uint64_t need = sizeof t + (t.bpp == 4 ? 64u : 1024u) + (uint64_t(t.width) * t.height * t.bpp / 8 + 15) / 16 * 16;
    if (u.ram_bytes != need) return "shapes: a texture is not as long as its sides say";
    return nullptr;
}

// batches_right (room.cpp) for batches that have no texture and say so with SHAPES_NONE, which it takes for one too many.
bool bare_batches_right(const uint8_t *payload, uint32_t size, uint32_t batch_offset, uint32_t batches, uint32_t packet_offset, uint32_t corners) {
    const RoomBatch *b = reinterpret_cast<const RoomBatch *>(payload + batch_offset);
    uint64_t end = packet_offset, sum = 0;
    if (packet_offset % 16 != 0 || packet_offset > size) return false;
    for (uint32_t i = 0; i < batches; i++, b++) {
        if (b->count == 0 || b->count > BATCH_VERTICES || b->count % 3 != 0 || b->texture != SHAPES_NONE) return false;
        if (b->packet % 16 != 0 || b->packet < end) return false;
        end = uint64_t(b->packet) + packet_qwords(b->count) * 16;
        if (end > size || !step_power(b->step) || !step_power(b->whole)) return false;
        for (int k = 0; k < 3; k++) {
            const float most = b->step * 8388608.0f; // up to here a float knows every step
            if (!(b->min[k] >= -most && b->max[k] <= most && b->max[k] - b->min[k] >= 0.0f && b->max[k] - b->min[k] <= b->step * float(MOST_STEPS))) return false;
        }
        sum += b->count;
    }
    return sum == corners;
}

// What patches near by are made from: how high each of the 33 x 33 points of its cell is, its colour, and which of the textures each square shows.
const char *near_check(const ShapesHeader *file, const ShapesUnit &u, const uint8_t *payload) {
    const ShapesNear &n = *reinterpret_cast<const ShapesNear *>(payload);
    const GroundKey k = ground_key(u.key);
    if (n.cell[0] != k.cell[0] || n.cell[1] != k.cell[1]) return "shapes: a ground that is not what its key says";
    if (n.textures == 0 || n.textures > 16) return "shapes: a ground without 1 to 16 textures";
    for (uint8_t z : n.zero)
        if (z) return "shapes: a ground with bits that are not known";
    constexpr uint32_t POINTS = 33 * 33, SQUARES = (32 * 32 + 16 * 16 + 8 * 8 + 4 * 4) / 2;
    const uint32_t squares = uint32_t(sizeof n + n.textures * sizeof(ShapesNearTexture)) + 5 * POINTS, end = squares + SQUARES;
    if (u.ram_bytes != (end + 15) / 16 * 16) return "shapes: a ground is not as long as its textures say";
    const ShapesNearTexture *t = reinterpret_cast<const ShapesNearTexture *>(payload + sizeof n);
    for (uint32_t i = 0; i < n.textures; i++) {
        if (t[i].zero != 0) return "shapes: a ground with bits that are not known";
        if (i > 0 && t[i].key <= t[i - 1].key) return "shapes: the textures of a ground are out of order";
        if (!find_unit(file, SHAPES_TEXTURE, t[i].key)) return "shapes: a ground names a texture that is not in the file";
    }
    for (uint32_t i = squares; i < end; i++)
        if ((payload[i] & 15) >= n.textures || payload[i] >> 4 >= n.textures) return "shapes: a square of a ground shows a texture that it has not";
    for (uint32_t i = end; i < u.ram_bytes; i++)
        if (payload[i]) return "shapes: a ground with bits that are not known";
    return nullptr;
}

// What distant patches are made from: 17 x 17 heights and colours.
const char *distant_check(const ShapesUnit &u, const uint8_t *payload) {
    const ShapesDistant &d = *reinterpret_cast<const ShapesDistant *>(payload);
    const GroundKey k = ground_key(u.key);
    if (d.cell[0] != k.cell[0] || d.cell[1] != k.cell[1]) return "shapes: a ground that is not what its key says";
    constexpr uint32_t END = sizeof d + 5 * 17 * 17;
    if (u.ram_bytes != (END + 15) / 16 * 16) return "shapes: a distant ground of another length";
    if (d.zero[0] || d.zero[1]) return "shapes: a ground with bits that are not known";
    for (uint32_t i = END; i < u.ram_bytes; i++)
        if (payload[i]) return "shapes: a ground with bits that are not known";
    return nullptr;
}

const char *ground_check(const ShapesHeader *file, const ShapesUnit &u, const uint8_t *payload) {
    const ShapesGround &g = *reinterpret_cast<const ShapesGround *>(payload);
    if (g.patch > 16) return "shapes: unknown patch of a ground";
    if (g.step > 32 || !power(g.step)) return "shapes: unknown step of a ground";
    if (g.distant > 1) return "shapes: unknown distant flag of a ground";
    if (g.zero != 0 || g.rest != 0) return "shapes: a ground with bits that are not known";
    const GroundKey k = ground_key(u.key);
    if (g.cell[0] != k.cell[0] || g.cell[1] != k.cell[1] || g.patch != k.patch || g.step != 1u << k.step || g.distant != k.distant) return "shapes: a ground that is not what its key says";
    const uint64_t end = sizeof g + uint64_t(g.batches) * sizeof(RoomBatch);
    if (end > u.ram_bytes) return "shapes: the batches of a ground do not fit in it";
    if (g.packet_offset % 16 != 0) return "shapes: the packets of a ground do not begin every 16 bytes";
    if (g.packet_offset < end) return "shapes: the packets of a ground lie in its batches";
    const RoomBatch *b = reinterpret_cast<const RoomBatch *>(payload + sizeof g);
    // Distant ground has no texture, and only that.
    for (uint32_t i = 0; i < g.batches; i++, b++) {
        if (g.distant == 1 && b->texture != SHAPES_NONE) return "shapes: a batch of distant ground names a texture";
        if (g.distant == 0 && !find_unit(file, SHAPES_TEXTURE, b->texture)) return "shapes: a batch of a ground names a texture that is not in the file";
    }
    if (g.distant == 1 ? !bare_batches_right(payload, u.ram_bytes, sizeof g, g.batches, g.packet_offset, g.corners)
                       : !batches_right(payload, u.ram_bytes, sizeof g, g.batches, SHAPES_NONE, g.packet_offset, g.corners)) return "shapes: a batch of a ground is damaged";
    if (const char *why = packet_controls(payload, sizeof g, g.batches, false)) return why;
    return nullptr;
}

// The collision grid of a solid, as room_check looks at the one of a room.
const char *solid_check(const ShapesUnit &u, const uint8_t *payload) {
    const ShapesSolid &s = *reinterpret_cast<const ShapesSolid *>(payload);
    if (s.zero != 0) return "shapes: a solid with bits that are not known";
    if (sizeof s + uint64_t(s.grid_bytes) != u.ram_bytes) return "shapes: a solid is not as long as its grid says";
    const RoomGrid &g = *reinterpret_cast<const RoomGrid *>(payload + sizeof s);
    if (g.zero != 0) return "shapes: a solid with bits that are not known";
    if (!(g.cell > 0.0f) || !finite(g.cell) || !finite(g.origin[0]) || !finite(g.origin[1])) return "shapes: bad collision cell of a solid";
    if (!finite(g.low) || !step_power(g.step)) return "shapes: bad steps of a solid";
    if (g.across == 0 || g.down == 0) return "shapes: an empty collision grid of a solid";
    const uint64_t cells = uint64_t(g.across) * g.down;
    // The tables of a grid come behind its head and its 48 bytes, as in a room.
    if (!inside(g.start_offset, cells + 1, 4, 4, sizeof(ShapesSolid) + sizeof(RoomGrid), u.ram_bytes)) return "shapes: the cells of a solid's grid are out of range";
    if (!inside(g.triangle_offset, g.triangles, sizeof(RoomSolid), 4, sizeof(ShapesSolid) + sizeof(RoomGrid), u.ram_bytes)) return "shapes: the triangles of a solid's grid are out of range";
    const uint32_t *const starts = reinterpret_cast<const uint32_t *>(payload + g.start_offset);
    for (uint64_t i = 0; i < cells; i++)
        if (starts[i] > starts[i + 1]) return "shapes: the cells of a solid's grid are out of order";
    if (!inside(g.index_offset, starts[cells], 2, 4, sizeof(ShapesSolid) + sizeof(RoomGrid), u.ram_bytes)) return "shapes: the indices of a solid's grid are out of range";
    const uint16_t *const indices = reinterpret_cast<const uint16_t *>(payload + g.index_offset);
    for (uint64_t i = 0; i < starts[cells]; i++)
        if (indices[i] >= g.triangles) return "shapes: no such collision triangle in a solid";
    return nullptr;
}

const char *cell_check(const ShapesHeader *file, const ShapesUnit &u, const uint8_t *payload) {
    const ShapesCell &c = *reinterpret_cast<const ShapesCell *>(payload);
    if (c.has_heights > 1) return "shapes: unknown heights flag of a cell";
    if (c.zero[0] | c.zero[1] | c.zero[2]) return "shapes: a cell with bits that are not known";
    const uint64_t end = sizeof c + uint64_t(c.things) * sizeof(ShapesThing);
    if (end > u.ram_bytes) return "shapes: the things of a cell do not fit in it";
    if (c.has_heights == 0 && c.heights_offset != 0) return "shapes: a cell without heights says where they are";
    if (c.has_heights == 1 && (c.heights_offset % 4 != 0 || c.heights_offset < end || uint64_t(c.heights_offset) + SHAPES_HEIGHTS > u.ram_bytes))
        return "shapes: the heights of a cell do not lie whole after its things";
    const ShapesThing *t = reinterpret_cast<const ShapesThing *>(payload + sizeof c);
    for (uint32_t i = 0; i < c.things; i++, t++) {
        if (t->model >= file->model_count) return "shapes: a thing of a model that is not";
        if (!finite(t->scale) || !(t->scale > 0.0f)) return "shapes: the scale of a thing is damaged";
        if (!finite(t->at[0]) || !finite(t->at[1]) || !finite(t->at[2])) return "shapes: a thing that is nowhere";
    }
    return nullptr;
}

const char *list_uses_alone(const ShapesHeader *file, const ShapesUnit &u, const uint8_t *payload, const ShapesListBlock &block,
                            const ShapesGroups *groups) {
    const ShapesList &l = *reinterpret_cast<const ShapesList *>(payload);
    const uint32_t *const offsets = reinterpret_cast<const uint32_t *>(payload + sizeof l);
    for (uint32_t i = 0; i < l.count; i++) {
        const uint64_t start = offsets[i], end = offsets[i + 1];
        if (end - start < sizeof(Square)) continue;
        const Square square = square_at(payload + start);
        const uint64_t refs_bytes = uint64_t(square.refs) * 4;
        if (end - start < sizeof(Square) + refs_bytes) continue;
        const uint64_t uses_end = end - refs_bytes;
        uint64_t at = start + sizeof(Square);
        for (uint32_t j = 0; j < square.uses; j++) {
            if (at + 6 > uses_end) return "shapes: the uses of a place in a list do not fit";
            const uint32_t thing = word_at(payload + at);
            const uint32_t shape = payload[at + 4], level = payload[at + 5] & 15, mask_bytes = payload[at + 5] >> 4;
            at += 6;
            if (level != SHAPES_CARD_LEVEL && level > 6) return "shapes: a use names a level that is not";
            if (mask_bytes == 0 || mask_bytes > 8 || at + mask_bytes > uses_end) return "shapes: the uses of a place in a list do not fit";
            if (level == SHAPES_CARD_LEVEL) {
                if (mask_bytes != 1 || payload[at] != 1) return "shapes: the card of a use has a mask other than 1";
                at++;
                continue;
            }
            if (!groups || !groups->thing_models || thing >= groups->things)
                return "shapes: a use names a thing that is not around its place";
            const uint32_t model = groups->thing_models[thing];
            uint32_t count = 0;
            bool found = false;
            if (groups->shapes)
                for (uint32_t k = 0; k < groups->shape_count; k++) {
                    const ShapesShapeGroup &sg = groups->shapes[k];
                    if (sg.model == model && sg.shape == shape && sg.level == level) {
                        count = sg.groups;
                        found = true;
                        break;
                    }
                }
            if (!found || count < 1 || count > 64) return "shapes: a use names a shape that is not in the file";
            if (mask_bytes != (count + 7u) / 8u) return "shapes: a use has a mask of another length than its shape has groups";
            uint64_t mask = 0;
            for (uint32_t k = 0; k < mask_bytes; k++) mask |= uint64_t(payload[at + k]) << (8u * k);
            if (count < 64 && (mask >> count) != 0) return "shapes: a use draws groups that its shape has not";
            at += mask_bytes;
        }
        if (at != uses_end) return "shapes: the uses of a place in a list are too long";
    }
    (void)file; (void)u; (void)block;
    return nullptr;
}

const char *list_check(const ShapesHeader *file, const ShapesUnit &u, const uint8_t *payload, const ShapesListBlock &block,
                       const ShapesGroups *groups) {
    const ShapesList &l = *reinterpret_cast<const ShapesList *>(payload);
    if (l.count == 0 || l.count > 16) return "shapes: a list without 1 to 16 places";
    if (l.zero != 0) return "shapes: a list with bits that are not known";
    const uint64_t table = sizeof l + (uint64_t(l.count) + 1) * 4;
    if (l.offsets_end != table) return "shapes: the offsets of a list do not end where it says";
    if (table > u.ram_bytes) return "shapes: the offsets of a list do not fit in it";
    if (l.count != bits_set(block.present)) return "shapes: a list is not as long as its place block says";
    const uint32_t *const offsets = reinterpret_cast<const uint32_t *>(payload + sizeof l);
    if (offsets[0] != l.offsets_end) return "shapes: the offsets of a list do not begin where they say";
    uint32_t seen = 0, last = 0;
    for (uint32_t i = 0; i < l.count; i++) {
        const uint64_t a = offsets[i], b = offsets[i + 1];
        if (a > b || b > u.ram_bytes) return "shapes: the offsets of a list are out of order";
        if (b - a < 8) return "shapes: a place in a list without its four numbers";
        const Square square = square_at(payload + a);
        const uint32_t bit = uint32_t(square.y & 3) * 4 + uint32_t(square.x & 3);
        if ((square.x >> 2) != block.bx || (square.y >> 2) != block.by) return "shapes: a place in the list of another block";
        if (!(block.present >> bit & 1)) return "shapes: a place in a list that its block does not name";
        if (seen >> bit & 1) return "shapes: a place twice in a list";
        seen |= 1u << bit;
        // The reader finds a place by counting the bits below its own, so they come in that order.
        if (bit < last) return "shapes: the places of a list are not in the order of its block";
        last = bit;
        const int64_t across = int64_t(square.x) - file->place_low[0], down = int64_t(square.y) - file->place_low[1];
        if (across < 0 || uint64_t(across) >= file->place_across || down < 0 || uint64_t(down) >= file->place_down) return "shapes: a place outside of the grid";
        // Whether the mask of a use goes with the groups of its shape is known only with that unit: here only that the uses fit.
        if (uint64_t(square.refs) * 4 + 8 > b - a) return "shapes: the units of a place in a list do not fit";
        const uint64_t how_long = b - uint64_t(square.refs) * 4 - a - 8;
        if (how_long < uint64_t(square.uses) * 7) return "shapes: the uses of a place in a list do not fit";
        if (how_long > uint64_t(square.uses) * 14) return "shapes: the uses of a place in a list are too long";
        // The uses are 7 to 14 bytes each, so the numbers of the units do not lie on a word.
        const uint8_t *const units = payload + b - uint64_t(square.refs) * 4;
        for (uint32_t r = 0; r < square.refs; r++) {
            const uint32_t unit_id = word_at(units + r * 4);
            if (unit_id >= file->unit_count) return "shapes: a place names a unit that is not";
            if (r > 0 && word_at(units + r * 4 - 4) >= unit_id) return "shapes: a place names its units out of order";
        }
    }
    if (groups)
        if (const char *why = list_uses_alone(file, u, payload, block, groups)) return why;
    return nullptr;
}

const char *unit_check(const ShapesHeader *file, const ShapesUnit &u, const uint8_t *payload, uint64_t size, const ShapesListBlock *block,
                       const ShapesGroups *groups) {
    if (size < u.ram_bytes) return "shapes: a payload shorter than its unit says";
    if (crc32(payload, u.ram_bytes) != u.crc) return "shapes: checksum of a unit";
    static const char *const MAGIC[8] = {"SHPL", "CARD", "STEX", "GRND", "SOLI", "CELL", "LIST", "SHPL"};
    // The head of a solid is its 16 bytes and the 48 of the collision grid that follows them at once.
    static const uint64_t HEAD[8] = {32, 24, 16, 32, sizeof(ShapesSolid) + sizeof(RoomGrid), 24, 16, 32};
    if (u.ram_bytes < 16) return "shapes: a payload shorter than its head";
    if (u.kind == SHAPES_GROUND && !made(u)) { // these have a cell where others have a version
        const bool near = ground_key(u.key).patch == SHAPES_NEAR;
        if (memcmp(payload, near ? "GNEA" : "GFAR", 4) != 0) return "shapes: a payload of another kind";
        return near ? near_check(file, u, payload) : distant_check(u, payload);
    }
    if (memcmp(payload, MAGIC[u.kind], 4) != 0) return "shapes: a payload of another kind";
    uint32_t version;
    memcpy(&version, payload + 4, 4);
    if (version != 1) return "shapes: unknown version of a payload";
    if (u.ram_bytes < HEAD[u.kind]) return "shapes: a payload shorter than its head";
    switch (u.kind) {
    case SHAPES_SHAPE:
    case SHAPES_FAR: return shape_check(file, u, payload);
    case SHAPES_CARD: return card_check(u, payload);
    case SHAPES_TEXTURE: return texture_check(u, payload);
    case SHAPES_GROUND: return ground_check(file, u, payload);
    case SHAPES_SOLID: return solid_check(u, payload);
    case SHAPES_CELL: return cell_check(file, u, payload);
    default: return block ? list_check(file, u, payload, *block, groups) : "shapes: a list of a place without its entry in the index";
    }
}

// ---- The whole file, as the converter has it. ------------------------------------------------------------

// What the work is: `unit` and `look` have max_unit_memory bytes each, the rest is counted in units, in place
// blocks and in the things of a cell.
// A unit buffer, and the packed unit that lies unpacked in it since it was asked for through kept().
struct Kept {
    uint8_t *bytes;
    uint32_t at;
};

// The things of one cell by their number, for the uses of the places beside it. Open addressing: a slot of two
// words, for the number of a thing and for its model and 1, so that 0 says a free slot. Twice as many slots as
// things, and two more: no table is full, so every search ends at a free slot.
struct Crowd {
    uint32_t cell;      // the unit of the cell; SHAPES_NONE in a table that holds none
    uint32_t *slot;
    uint64_t slots;
};

// How many things at most stand in a cell unit: 32 bytes each, behind the head of the cell.
uint64_t things_most(uint32_t max_unit_memory) { return max_unit_memory / sizeof(ShapesThing); }
// Slots for the things of a cell unit that has `things` things.
uint64_t slots_for(uint64_t things) { return 2 * things + 2; }

struct Work {
    Kept unit;          // where a unit is unpacked for a moment, and the list whose places are looked at
    uint8_t *look;      // where a cell is unpacked while its things go into a table; the list stays where it is
    uint32_t *facts;    // of a cell unit: the place in the cell table that names it, and 1.
                        // At the end: the units that have bits
    uint16_t *bits;     // of a list unit: whether a place block names it. While the uses of a place are looked at:
                        // whether the place names the unit. At the end: which places around one place name a unit
    uint32_t *blocks;   // the place blocks by their place in the grid: the block in the table, and 1
    uint8_t *groups;    // of a shape unit: how many groups it has
    uint32_t *things;   // of a cell unit: how many things stand in it
    Crowd held[9];      // the things of the last cells that the uses of a place were looked for in
    uint32_t beside[9]; // of each cell around the place whose uses are looked at: which of `held` has it; SHAPES_NONE: none
};

Work lay(const ShapesHeader &h, uint8_t *work) {
    uint8_t *const look = work + h.max_unit_memory;
    Work w;
    w.unit = {work, SHAPES_NONE};
    w.look = look;
    w.facts = reinterpret_cast<uint32_t *>(look + h.max_unit_memory);
    const BlocksSpan span = blocks_span(h);
    w.bits = reinterpret_cast<uint16_t *>(w.facts + h.unit_count);
    w.blocks = w.facts + uint64_t(h.unit_count) + (uint64_t(h.unit_count) + 1) / 2;
    w.groups = reinterpret_cast<uint8_t *>(w.blocks + uint64_t(span.count[0]) * span.count[1]);
    w.things = reinterpret_cast<uint32_t *>(w.groups + 4 * ((uint64_t(h.unit_count) + 3) / 4));
    const uint64_t slots = slots_for(things_most(h.max_unit_memory)); // room for the fullest cell unit of any file with this unit buffer
    for (uint32_t k = 0; k < 9; k++) {
        w.held[k] = {SHAPES_NONE, w.things + h.unit_count + 2 * slots * k, 0};
        w.beside[k] = SHAPES_NONE;
    }
    return w;
}

// Where copy `replica` of a unit begins on the disc.
const uint8_t *disc_place(const uint8_t *file, const ShapesHeader &h, uint32_t replica) {
    return file + uint64_t(table<ShapesReplica>(&h, h.replica_offset)[replica].sector) * SHAPES_SECTOR;
}

// Whether copy `replica` of a unit can be unpacked where the engine does it: its head says what its entry says, and
// the block is whole. A packed unit is unpacked into `memory`, which has max_unit_memory bytes.
const char *copy_check(const uint8_t *file, const ShapesHeader &h, uint32_t at, uint32_t replica, uint8_t *memory) {
    const ShapesUnit &u = table<ShapesUnit>(&h, h.unit_offset)[at];
    const uint8_t *const disc = disc_place(file, h, replica);
    if (!(u.flags & SHAPES_PACKED)) return nullptr;
    PackedHeader head;
    memcpy(&head, disc, sizeof head);
    if (const char *why = shapes_head_check(&h, at, replica, head)) return why;
    Lz4 z = packed_start(head, disc, memory);
    packed_go(z, head, head.packed, head.room);
    return lz4_done(z) ? nullptr : "shapes: a packed unit is damaged";
}

// The bytes of copy `replica` after copy_check: in the file, or in `memory` when they are packed.
const uint8_t *unpacked(const uint8_t *file, const ShapesHeader &h, uint32_t at, uint32_t replica, uint8_t *memory) {
    const uint8_t *const disc = disc_place(file, h, replica);
    if (!(table<ShapesUnit>(&h, h.unit_offset)[at].flags & SHAPES_PACKED)) return disc;
    PackedHeader head;
    memcpy(&head, disc, sizeof head);
    Lz4 z = packed_start(head, disc, memory);
    packed_go(z, head, head.packed, head.room);
    return memory;
}

// The coarsest level of a unit; the chains were looked at in shapes_check.
uint32_t root(const ShapesUnit *units, uint32_t at) {
    while (units[at].fallback_unit != at) at = units[at].fallback_unit;
    return at;
}
uint32_t bytes_of(const ShapesUnit &u) { return u.flags & SHAPES_PACKED ? u.room_bytes : u.ram_bytes; }

// The bytes of the first copy of unit `at`: in the file, or in the buffer `k` when they are packed. They stay there
// until another unit is asked for in `k`.
const uint8_t *kept(const uint8_t *file, const ShapesHeader &h, uint32_t at, Kept &k) {
    const ShapesUnit &u = table<ShapesUnit>(&h, h.unit_offset)[at];
    if (!(u.flags & SHAPES_PACKED)) return disc_place(file, h, u.first_replica);
    if (k.at != at) {
        unpacked(file, h, at, u.first_replica, k.bytes);
        k.at = at;
    }
    return k.bytes;
}

// Whether the place square (x, y) lies in the place grid.
bool inside_grid(const ShapesHeader &h, int32_t x, int32_t y) {
    const int64_t across = int64_t(x) - h.place_low[0], down = int64_t(y) - h.place_low[1];
    return across >= 0 && uint64_t(across) < h.place_across && down >= 0 && uint64_t(down) < h.place_down;
}

// The unit of the cell that the place square (x, y) lies in: SHAPES_NONE outside of the place grid, and when the
// cell is empty.
uint32_t cell_of(const ShapesHeader &h, int32_t x, int32_t y) {
    if (!inside_grid(h, x, y)) return SHAPES_NONE;
    const double places = places_per_cell(h);
    // A cell begins where its number says in the world, as a block does; the cells cover the places.
    const uint64_t cell = uint64_t(cell_row(places, y) - h.cell_low[1]) * h.cell_across + uint64_t(cell_row(places, x) - h.cell_low[0]);
    return table<uint32_t>(&h, h.cell_offset)[cell];
}

// What there is for a place square: its entry in the lists (nothing: the square has none), the unit of its cell
// (SHAPES_NONE: the cell is empty) and of the block it lies in (SHAPES_NONE: the block has no lists).
struct Place { bool inside; const uint8_t *entry; uint32_t length, cell, list; };

Place place(const uint8_t *file, const ShapesHeader &h, Work &w, int32_t x, int32_t y) {
    // Outside of the place grid there is nothing, though its last block and its last cell may reach on.
    if (!inside_grid(h, x, y)) return {false, nullptr, 0, SHAPES_NONE, SHAPES_NONE};
    const uint32_t own_cell = cell_of(h, x, y);
    const BlocksSpan span = blocks_span(h);
    const uint32_t row = uint32_t((y >> 2) - span.first[1]), column = uint32_t((x >> 2) - span.first[0]);
    const uint32_t b = w.blocks[row * span.count[0] + column];
    if (!b) return {true, nullptr, 0, own_cell, SHAPES_NONE};
    const ShapesListBlock &block = table<ShapesListBlock>(&h, h.list_offset)[b - 1];
    const uint32_t bit = uint32_t(y & 3) * 4 + uint32_t(x & 3);
    if (!(block.present >> bit & 1)) return {true, nullptr, 0, own_cell, block.unit};
    const uint8_t *const list = kept(file, h, block.unit, w.unit);
    const uint32_t which = bits_set(block.present & ((1u << bit) - 1));
    const uint32_t *const offsets = reinterpret_cast<const uint32_t *>(list + sizeof(ShapesList));
    return {true, list + offsets[which], offsets[which + 1] - offsets[which], own_cell, block.unit};
}

// The nine places around one: itself, then its neighbours in rows.
constexpr int8_t AROUND[9][2] = {{0, 0}, {-1, -1}, {0, -1}, {1, -1}, {-1, 0}, {1, 0}, {-1, 1}, {0, 1}, {1, 1}};

// A use names a thing by its number, and the engine has the nine cells around the place when it draws: rule 10
// makes them fit all at once. So a thing is looked for in those cells, and only there. Each cell's things are put
// in a table by their number once, and the tables of the last nine cells are kept.

// The first slot to look in for a thing of number `id`: its number times an odd constant, shared out among the
// slots by the upper word. The next slot is the one behind it, and the first again after the last.
uint32_t first_slot(uint32_t id, uint64_t slots) { return uint32_t(uint64_t(id * 0x9e3779b1u) * slots >> 32); }
uint32_t next_slot(uint32_t slot, uint64_t slots) { return slot + 1 < slots ? slot + 1 : 0; }

// The things of the cell unit `cell` in table `k`.
void hold(const uint8_t *file, const ShapesHeader &h, Work &w, uint32_t k, uint32_t cell) {
    Crowd &into = w.held[k];
    const ShapesCell &head = *reinterpret_cast<const ShapesCell *>(unpacked(file, h, cell, table<ShapesUnit>(&h, h.unit_offset)[cell].first_replica, w.look));
    into.cell = cell;
    into.slots = slots_for(w.things[cell]);
    memset(into.slot, 0, sizeof(uint32_t[2]) * into.slots);
    const ShapesThing *thing = reinterpret_cast<const ShapesThing *>(reinterpret_cast<const uint8_t *>(&head) + sizeof head);
    for (uint32_t i = 0; i < head.things; i++, thing++) {
        // A table is at most half full. A number that stands twice in a cell is kept once, the last that stands
        // there: which of them a use means is not said.
        uint32_t s = first_slot(thing->id, into.slots);
        while (into.slot[2 * s + 1] != 0 && into.slot[2 * s] != thing->id) s = next_slot(s, into.slots);
        into.slot[2 * s] = thing->id;
        into.slot[2 * s + 1] = thing->model + 1;
    }
}

// Makes the things of the nine cells around the place (x, y) ready for model_around. A cell that is not empty lies
// in one of the nine tables, and a table whose cell is not around this place is taken for a cell that is in none.
// Nine cells at most are around a place, so there is always one to take. The places are looked at in the order of
// the grid, so the cells around the place before were around this one mostly: a cell is put in a table again for
// a row of blocks, not for every place beside it.
void around(const uint8_t *file, const ShapesHeader &h, Work &w, int32_t x, int32_t y) {
    uint32_t cells[9];
    bool has[9] = {}; // whether a table holds a cell that is around this place
    for (uint32_t k = 0; k < 9; k++) {
        cells[k] = cell_of(h, x + AROUND[k][0], y + AROUND[k][1]);
        for (uint32_t t = 0; t < 9; t++) has[t] = has[t] || (cells[k] != SHAPES_NONE && w.held[t].cell == cells[k]);
    }
    for (uint32_t k = 0; k < 9; k++) {
        w.beside[k] = SHAPES_NONE;
        if (cells[k] == SHAPES_NONE) continue;
        uint32_t t = 0;
        while (t < 9 && w.held[t].cell != cells[k]) t++;
        if (t == 9) {
            for (t = 0; has[t]; t++) {}
            hold(file, h, w, t, cells[k]);
            has[t] = true;
        }
        w.beside[k] = t;
    }
}

// The model of the thing of number `id` when it stands in one of the cells around the place that around() was
// called for last; SHAPES_NONE when it does not. The place's own cell is asked first.
uint32_t model_around(const Work &w, uint32_t id) {
    for (uint32_t k = 0; k < 9; k++) {
        if (w.beside[k] == SHAPES_NONE) continue;
        const Crowd &held = w.held[w.beside[k]];
        uint32_t s = first_slot(id, held.slots);
        while (held.slot[2 * s + 1] != 0) {
            if (held.slot[2 * s] == id) return held.slot[2 * s + 1] - 1;
            s = next_slot(s, held.slots);
        }
    }
    return SHAPES_NONE;
}

// The unit of a kind, a key and a level among those of that kind and key; SHAPES_NONE when the file has none.
uint32_t unit_of(const ShapesHeader *file, uint8_t kind, uint32_t key, uint32_t level) {
    const ShapesUnit *const units = table<ShapesUnit>(file, file->unit_offset);
    const ShapesUnit *const first = find_unit(file, kind, key);
    for (uint32_t i = first ? uint32_t(first - units) : file->unit_count; i < file->unit_count && units[i].kind == kind && units[i].key == key; i++)
        if (units[i].level == level) return i;
    return SHAPES_NONE;
}

// Entry `i` of the list unit `list_at`, and how long it is.
struct InList {
    const uint8_t *at;
    uint32_t length;
};
InList list_entry(const uint8_t *file, const ShapesHeader &h, Work &w, uint32_t list_at, uint32_t i) {
    const uint8_t *const list = kept(file, h, list_at, w.unit);
    const uint32_t *const offsets = reinterpret_cast<const uint32_t *>(list + sizeof(ShapesList));
    return {list + offsets[i], offsets[i + 1] - offsets[i]};
}

// In `bits`: the place names the unit. Over the nine places of rule 10, which are 0 when a place's uses are looked
// at and are 0 again when the next comes.
constexpr uint16_t NAMED = 0x8000;

// What the uses of one place of a list say (format/shapes.md, kind 6). Each names a thing that stands in one of the
// nine cells around its place, by its number; a shape of the thing's model, or its card, which its place names; and
// by its mask as many groups as that shape has, and no more.
// A use is 7 to 14 bytes long and says itself how long: the six bytes that every use has are looked at only when they are
// in the entry, and the rest when it is too. Its length has to be that of a mask for the groups of its shape.
const char *uses_check(const uint8_t *file, const ShapesHeader &h, Work &w, uint32_t list_at, uint32_t i) {
    const InList place = list_entry(file, h, w, list_at, i);
    const uint8_t *const e = place.at; // it stays where it is while cells are unpacked: they go into another buffer
    const Square own = square_at(e);
    const uint64_t length = place.length, numbers = uint64_t(own.refs) * 4; // the units that the place names lie at the end of its entry
    const uint8_t *const named = e + length - numbers;
    for (uint32_t r = 0; r < own.refs; r++) w.bits[word_at(named + 4 * r)] |= NAMED;
    bool whole = true;
    for (uint32_t r = 0; r < own.refs; r++) {
        const ShapesUnit &u = table<ShapesUnit>(&h, h.unit_offset)[word_at(named + 4 * r)];
        if (made(u) && u.fallback_unit != SHAPES_NONE && !(w.bits[u.fallback_unit] & NAMED)) whole = false;
    }
    const auto leave = [&](const char *why) { // the marks go, whatever was found
        for (uint32_t r = 0; r < own.refs; r++) w.bits[word_at(named + 4 * r)] &= uint16_t(~NAMED);
        return why;
    };
    if (!whole) return leave("shapes: a place names a patch of the ground, and not what it is made from");
    // The table of a place is compared with the one before it in one walk through both: first the ground by its units, then the things by their ids.
    uint32_t least = 0; // the next id may not be smaller
    for (uint32_t r = 0; r < own.refs; r++) {
        const uint32_t unit = word_at(named + 4 * r); // they rise: `shapes_unit` has seen to it
        if (table<ShapesUnit>(&h, h.unit_offset)[unit].kind == SHAPES_GROUND) least = unit + 1;
    }
    if (own.uses) around(file, h, w, own.x, own.y);
    uint64_t at = 8; // from the beginning of the entry
    for (uint32_t u = 0; u < own.uses; u++) {
        if (at + 6 + numbers > length) return leave("shapes: the uses of a place in a list do not fit");
        const uint32_t id = word_at(e + at);
        const uint8_t shape = e[at + 4], level = e[at + 5] & 15;
        const uint32_t bytes = e[at + 5] >> 4;
        at += 6;
        if (id < least) return leave(u ? "shapes: the things of the uses of a place fall" : "shapes: a use names a thing whose id is not larger than the units of the ground");
        least = id;
        // A use draws a shape at one of its levels 0 to 6, or the card of its model: 15. Of a card, its shape is not looked at.
        const bool card = level == SHAPES_CARD_LEVEL;
        if (!card && level > 6) return leave("shapes: a use names a level that is not");
        if (bytes == 0 || bytes > 8 || at + bytes + numbers > length) return leave("shapes: the uses of a place in a list do not fit");
        const uint32_t model = model_around(w, id);
        if (model == SHAPES_NONE) return leave("shapes: a use names a thing that is not around its place");
        // A card has no level, and one group; a shape has both. A model is a number below 2^17: as many as fit in the index.
        const uint32_t key = card ? model : model << 8 | shape;
        const uint32_t unit = unit_of(&h, card ? SHAPES_CARD : SHAPES_SHAPE, key, card ? 0 : level);
        if (unit == SHAPES_NONE) return leave("shapes: a use names a shape that is not in the file");
        const uint32_t groups = card ? 1 : w.groups[unit];
        if (bytes != (groups + 7) / 8) return leave("shapes: a use has a mask of another length than its shape has groups");
        uint64_t mask = 0;
        for (uint32_t b = 0; b < bytes; b++) mask |= uint64_t(e[at + b]) << 8 * b;
        // A shape may have all 64 groups: then every bit of the mask is one of them, and a shift by 64 is no shift.
        if (groups < 64 && mask >> groups) return leave("shapes: a use draws groups that its shape has not");
        if (card && mask != 1) return leave("shapes: the card of a use has a mask other than 1");
        at += bytes;
        // The place names the units that its uses need: that one, not only its kind and key.
        if (!(w.bits[unit] & NAMED)) return leave("shapes: a use names a shape that its place does not have");
    }
    return at + numbers == length ? leave(nullptr) : leave("shapes: the uses of a place in a list are too long");
}

} // namespace

const char *shapes_check(const ShapesHeader *file, uint64_t size, uint64_t file_size) {
    if (size < sizeof(ShapesHeader)) return "shapes: shorter than its header";
    if (memcmp(file->magic, "SHAP", 4) != 0) return "shapes: not a shapes file";
    if (file->version != 1) return "shapes: unknown version";
    const uint64_t index = file->index_bytes;
    if (index % SHAPES_SECTOR != 0) return "shapes: the index is not whole sectors";
    if (index < sizeof(ShapesHeader)) return "shapes: the index is shorter than its header";
    if (index > 4u << 20) return "shapes: the index is too large";
    if (index > size) return "shapes: the index is not all in what was given";
    if (file->light.zero != 0 || file->zero[0] != 0 || file->zero[1] != 0) return "shapes: a header reserved byte is not zero";
    float length = 0.0f;
    for (int k = 0; k < 3; k++) {
        if (!(file->ambient[k] >= 0.0f && file->ambient[k] <= 8.0f && file->sun[k] >= 0.0f && file->sun[k] <= 8.0f)) return "shapes: the light of the day is damaged";
        if (!finite(file->towards[k])) return "shapes: the way to the sun is damaged";
        length += file->towards[k] * file->towards[k];
    }
    if (!(length >= 0.99f * 0.99f && length <= 1.01f * 1.01f)) return "shapes: the way to the sun is damaged";

    if (!finite(file->place_side)) return "shapes: the place side is not finite";
    if (!finite(file->cell_side)) return "shapes: the cell side is not finite";
    if (!finite(file->reach)) return "shapes: the reach is not finite";
    if (!finite(file->start[0]) || !finite(file->start[1]) || !finite(file->start[2])) return "shapes: the start is not finite";
    if (!finite(file->yaw)) return "shapes: the yaw is not finite";
    if (!(file->place_side >= 256.0f)) return "shapes: the place side is too small";
    if (!(file->cell_side >= 256.0f)) return "shapes: the cell side is too small";
    if (!(file->reach >= 256.0f)) return "shapes: the reach is too small";
    if (!(fabsf(file->yaw) < 100.0f)) return "shapes: the yaw is too large";
    if (file->place_across == 0 || file->place_across > 4096 || file->place_down == 0 || file->place_down > 4096) return "shapes: the place grid has the wrong size";
    if (file->cell_across == 0 || file->cell_across > 256 || file->cell_down == 0 || file->cell_down > 256) return "shapes: the cell grid has the wrong size";
    // A cell is a whole number of places, and the cells cover every place.
    const double places = places_per_cell(*file);
    if (!(places >= 1.0 && places == floor(places))) return "shapes: a cell is not a whole number of places";
    const int64_t sides[2] = {int64_t(file->place_across), int64_t(file->place_down)}, cells[2] = {int64_t(file->cell_across), int64_t(file->cell_down)};
    for (int k = 0; k < 2; k++) {
        const int64_t first = cell_row(places, file->place_low[k]), last = cell_row(places, int64_t(file->place_low[k]) + sides[k] - 1);
        if (first < file->cell_low[k] || last >= int64_t(file->cell_low[k]) + cells[k]) return "shapes: the cells do not cover the places";
    }

    if (file->store_bytes > 32u << 20) return "shapes: the store is too large";
    if (file->max_unit_memory == 0) return "shapes: the unit buffer is empty";
    if (file->max_unit_memory % SHAPES_SECTOR != 0) return "shapes: the unit buffer is not whole sectors";
    if (file->max_unit_memory > file->store_bytes / 2) return "shapes: the unit buffer is more than half of the store";

    if (!in_index(file->unit_offset, file->unit_count, sizeof(ShapesUnit), 16, index)) return "shapes: the unit table is out of range";
    if (!in_index(file->replica_offset, file->replica_count, sizeof(ShapesReplica), 16, index)) return "shapes: the replica table is out of range";
    if (!in_index(file->model_offset, file->model_count, sizeof(ShapesModel), 4, index)) return "shapes: the model table is out of range";
    if (!in_index(file->list_offset, file->list_blocks, sizeof(ShapesListBlock), 4, index)) return "shapes: the block table is out of range";
    if (!in_index(file->cell_offset, uint64_t(file->cell_across) * file->cell_down, 4, 4, index)) return "shapes: the cell table is out of range";

    // The whole cells: always there, so it is all looked at here.
    const ShapesCoarse *const coarse = file->coarse_offset ? table<ShapesCoarse>(file, file->coarse_offset) : nullptr;
    const ShapesCoarseCell *const wholes = coarse ? reinterpret_cast<const ShapesCoarseCell *>(coarse + 1) : nullptr;
    if (coarse) {
        if (!in_index(file->coarse_offset, 1, sizeof *coarse, 16, index)) return "shapes: the table of the ground is out of range";
        if (coarse->across == 0 || coarse->across > 256 || coarse->down == 0 || coarse->down > 256) return "shapes: the table of the ground has the wrong size";
        for (int k = 0; k < 2; k++)
            if (coarse->low[k] < -128 || int64_t(coarse->low[k]) + (k ? coarse->down : coarse->across) > 128) return "shapes: the table of the ground has the wrong size";
        const uint64_t many = uint64_t(coarse->across) * coarse->down;
        if (!in_index(uint64_t(file->coarse_offset) + sizeof *coarse, many, sizeof *wholes, 16, index)) return "shapes: the table of the ground is out of range";
        for (uint64_t i = 0; i < many; i++) {
            const uint8_t *const c = reinterpret_cast<const uint8_t *>(wholes + i);
            if (wholes[i].there > 1 || wholes[i].zero[0] || wholes[i].zero[1]) return "shapes: a cell of the ground with bits that are not known";
            for (uint32_t k = 0; !wholes[i].there && k < sizeof *wholes; k++)
                if (c[k]) return "shapes: a cell of the ground that is not there says something";
        }
    }

    const ShapesUnit *const units = table<ShapesUnit>(file, file->unit_offset);
    const ShapesReplica *const replicas = table<ShapesReplica>(file, file->replica_offset);
    const auto order = [](const ShapesUnit &v) { return uint64_t(v.kind) << 56 | uint64_t(v.key) << 24 | v.level; };
    for (uint32_t i = 0; i < file->unit_count; i++) {
        const ShapesUnit &u = units[i];
        if (u.kind > SHAPES_FAR) return "shapes: unknown kind of unit";
        // A texture's level names its side, 16 to 128; a shape's or a far unit's only says which is coarser, and goes up.
        if (u.level > (u.kind == SHAPES_TEXTURE ? 3u : u.kind == SHAPES_SHAPE || u.kind == SHAPES_FAR ? 255u : 0u)) return "shapes: unknown level of a unit";
        if (u.flags & ~(SHAPES_PACKED | SHAPES_RESIDENT_BASE | SHAPES_MADE)) return "shapes: unknown flags of a unit";
    }
    for (uint32_t i = 1; i < file->unit_count; i++)
        if (order(units[i - 1]) >= order(units[i])) return "shapes: units out of order";
    for (uint32_t i = 0; i < file->unit_count; i++) {
        const ShapesUnit &u = units[i];
        if (u.ram_bytes == 0) return "shapes: an empty unit";
        if (u.ram_bytes > file->max_unit_memory) return "shapes: a unit too large for the unit buffer";
        if (u.kind == SHAPES_GROUND) {
            const GroundKey k = ground_key(u.key);
            if (made(u)) {
                // A patch is made from a unit of its cell, a whole cell from the table.
                if (u.flags != SHAPES_MADE || u.room_bytes != 0 || u.first_replica != 0 || u.replica_count != 0) return "shapes: a patch of the ground is made, and lies on the disc";
                if (k.patch == SHAPES_WHOLE) {
                    if (!k.distant || k.step < 4 || k.step > 5) return "shapes: unknown step of a ground";
                    const int64_t column = coarse ? int64_t(k.cell[0]) - coarse->low[0] : -1, row = coarse ? int64_t(k.cell[1]) - coarse->low[1] : -1;
                    if (column < 0 || column >= coarse->across || row < 0 || row >= coarse->down || !wholes[row * coarse->across + column].there) return "shapes: a cell of the ground that is not in its table";
                    if (u.fallback_unit != SHAPES_NONE) return "shapes: a whole cell of the ground that is made from a unit";
                } else {
                    if (k.step < k.distant || k.step > 3) return "shapes: unknown step of a ground";
                    if (u.fallback_unit >= file->unit_count || units[u.fallback_unit].kind != SHAPES_GROUND) return "shapes: a patch of the ground that is made from nothing";
                    const uint32_t from = (k.distant ? SHAPES_DISTANT : SHAPES_NEAR) << 8 | k.distant;
                    if (units[u.fallback_unit].key != ((u.key & 0xffff0000) | from)) return "shapes: a patch of the ground that is made from another ground";
                }
                continue;
            }
            if (k.patch > SHAPES_DISTANT || k.step != 0 || (k.distant == 1) != (k.patch == SHAPES_DISTANT)) return "shapes: unknown patch of a ground";
        }
        if (u.flags & SHAPES_MADE) return "shapes: only ground is made";
        if (u.replica_count == 0 || uint64_t(u.first_replica) + u.replica_count > file->replica_count) return "shapes: copies of a unit beyond the replica table";
        const uint64_t disc = replicas[u.first_replica].disc_bytes;
        for (uint32_t r = u.first_replica; r < u.first_replica + u.replica_count; r++) {
            if (replicas[r].disc_bytes != disc) return "shapes: copies of a unit of different lengths";
            if (replicas[r].sector < index / SHAPES_SECTOR) return "shapes: a copy of a unit in the index";
            if (uint64_t(replicas[r].sector) * SHAPES_SECTOR + disc > file_size) return "shapes: a copy of a unit beyond the file";
        }
        if (u.flags & SHAPES_PACKED) {
            // What packed_check says of the sizes, with what the entry says; the head itself is looked at when it comes.
            if (disc <= sizeof(PackedHeader) || u.room_bytes < disc || u.room_bytes > u.ram_bytes + disc + 128) return "shapes: a packed unit with sizes that do not go together";
            if (u.room_bytes % 64 != 0) return "shapes: the room of a packed unit is not a multiple of 64";
            if (u.ram_bytes > u.room_bytes || u.room_bytes > file->max_unit_memory) return "shapes: the room of a packed unit is not between its size and the unit buffer";
            // The drive writes whole sectors, from a multiple of 64, behind what it makes: they must end in the unit buffer.
            const uint64_t written = (disc + SHAPES_SECTOR - 1) / SHAPES_SECTOR * SHAPES_SECTOR;
            if (((u.room_bytes - disc + 63) & ~uint64_t(63)) + written > file->max_unit_memory) return "shapes: a packed unit does not fit where it is unpacked";
        } else {
            if (u.room_bytes != 0) return "shapes: an unpacked unit asks for room";
            if (disc != u.ram_bytes) return "shapes: an unpacked unit is not as long on the disc as in memory";
        }
        const bool has_levels = layered(u.kind);
        if (u.fallback_unit == SHAPES_NONE) {
            if (has_levels) return "shapes: a shape, texture or far unit without a fallback";
        } else if (!has_levels) {
            return "shapes: a card, solid, cell, list, or what ground is made from, with a fallback";
        } else if (u.fallback_unit >= file->unit_count) {
            return "shapes: a fallback to a unit that is not";
        } else {
            const ShapesUnit &f = units[u.fallback_unit];
            if (f.kind != u.kind) return "shapes: a fallback to another kind";
            if (f.key != u.key) return "shapes: a fallback to another shape";
        }
    }
    // The end of a chain falls back on itself; any other step goes to a coarser level. A texture's level 0 is 16
    // dots, the coarsest, and a shape's or a far unit's level rises with coarseness.
    for (uint32_t i = 0; i < file->unit_count; i++) {
        const ShapesUnit &u = units[i];
        if (u.fallback_unit == SHAPES_NONE || !layered(u.kind) || u.fallback_unit >= file->unit_count) continue;
        if (u.fallback_unit != i) {
            const ShapesUnit &f = units[u.fallback_unit];
            bool coarser;
            if (u.kind == SHAPES_TEXTURE) coarser = f.level < u.level;
            else coarser = f.level > u.level;
            if (!coarser) return "shapes: a fallback that is not coarser";
        } else {
            bool coarsest = true;
            if (u.kind == SHAPES_TEXTURE)
                coarsest = i == 0 || units[i - 1].kind != u.kind || units[i - 1].key != u.key;
            else if (u.kind == SHAPES_SHAPE || u.kind == SHAPES_FAR)
                coarsest = i + 1 >= file->unit_count || units[i + 1].kind != u.kind || units[i + 1].key != u.key;
            if (!coarsest) return "shapes: a fallback that is not coarser";
        }
    }

    // Every chain ends at itself in at most 8 steps; each of its units was looked at above. A unit without levels
    // has no chain.
    for (uint32_t i = 0; i < file->unit_count; i++)
        for (uint32_t at = i, steps = 0; layered(units[at].kind) && units[at].fallback_unit != at; at = units[at].fallback_unit)
            if (++steps > 8) return "shapes: a fallback chain that is too long or a ring";
    const ShapesModel *const models = table<ShapesModel>(file, file->model_offset);
    for (uint32_t i = 0; i < file->model_count; i++) {
        if (models[i].has_solid > 1) return "shapes: has_solid of a model is more than one";
        if (models[i].flags > 15) return "shapes: unknown flags of a model";
        if (models[i].has_solid == 0 && models[i].solid_unit != SHAPES_NONE) return "shapes: a model without a solid names one";
        if (models[i].has_solid == 1 && (models[i].solid_unit >= file->unit_count || units[models[i].solid_unit].kind != SHAPES_SOLID))
            return "shapes: the solid of a model is not a solid unit";
        for (int k = 0; k < 3; k++)
            if (!finite(models[i].low[k]) || !finite(models[i].high[k]) || !(models[i].low[k] <= models[i].high[k])) return "shapes: the box of a model is damaged";
    }
    const uint32_t *const grid = table<uint32_t>(file, file->cell_offset);
    for (uint64_t i = 0; i < uint64_t(file->cell_across) * file->cell_down; i++) {
        if (grid[i] == SHAPES_NONE) continue;
        if (grid[i] >= file->unit_count) return "shapes: a cell of the grid that is not a unit";
        if (units[grid[i]].kind != SHAPES_CELL) return "shapes: a cell of the grid that is not a cell unit";
    }
    const ShapesListBlock *const blocks = table<ShapesListBlock>(file, file->list_offset);
    const BlocksSpan span = blocks_span(*file);
    for (uint32_t i = 0; i < file->list_blocks; i++) {
        const ShapesListBlock &b = blocks[i];
        if (b.present == 0) return "shapes: a place block without places";
        if (b.zero != 0 || b.rest != 0) return "shapes: a place block with bits that are not known";
        if (uint32_t(b.bx - span.first[0]) >= span.count[0] || uint32_t(b.by - span.first[1]) >= span.count[1]) return "shapes: a place block outside of the grid";
        if (b.unit >= file->unit_count) return "shapes: a place block that names a unit that is not";
        if (units[b.unit].kind != SHAPES_LIST) return "shapes: a place block that names a unit of another kind";
    }
    return nullptr;
}

const char *shapes_head_check(const ShapesHeader *file, uint32_t at, uint32_t replica, const PackedHeader &head) {
    if (at >= file->unit_count) return "shapes: no such unit or copy";
    const ShapesUnit &u = table<ShapesUnit>(file, file->unit_offset)[at];
    if (replica < u.first_replica || replica - u.first_replica >= u.replica_count) return "shapes: no such unit or copy";
    if (const char *why = packed_check(head, table<ShapesReplica>(file, file->replica_offset)[replica].disc_bytes)) return why;
    if (head.size != u.ram_bytes || head.room != u.room_bytes) return "shapes: a packed unit is not as its entry says";
    return nullptr;
}

const char *shapes_unit_check(const ShapesHeader *file, uint32_t at, const uint8_t *payload, uint64_t size,
                              const ShapesGroups *groups) {
    if (at >= file->unit_count) return "shapes: no such unit or copy";
    const ShapesUnit &u = table<ShapesUnit>(file, file->unit_offset)[at];
    if (!payload && u.ram_bytes != 0) return "shapes: a payload shorter than its unit says";
    const ShapesListBlock *block = nullptr;
    if (u.kind == SHAPES_LIST) {
        const ShapesListBlock *const blocks = table<ShapesListBlock>(file, file->list_offset);
        for (uint32_t i = 0; i < file->list_blocks; i++)
            if (blocks[i].unit == at) {
                if (block) return "shapes: a list that two place blocks name";
                block = &blocks[i];
            }
        if (!block) return "shapes: a list that no place block names";
    }
    return unit_check(file, u, payload, size, block, groups);
}

uint64_t shapes_work_bytes(const ShapesHeader *file) {
    const uint64_t units = file->unit_count;
    const BlocksSpan span = blocks_span(*file);
    // Nine tables for the things of the cells around a place, each with room for the fullest cell unit that fits in the unit buffer.
    return 2 * file->max_unit_memory + 4 * (units + (units + 1) / 2) + 4 * (uint64_t(span.count[0]) * span.count[1]) + 4 * ((units + 3) / 4) + 4 * units
         + 9 * sizeof(uint32_t[2]) * slots_for(things_most(file->max_unit_memory));
}

const char *shapes_whole_check(const uint8_t *file, uint64_t file_size, uint8_t *work) {
    if (file_size < sizeof(ShapesHeader)) return "shapes: shorter than its header";
    const ShapesHeader &h = *reinterpret_cast<const ShapesHeader *>(file);
    if (const char *why = shapes_check(&h, file_size, file_size)) return why;
    memset(work, 0, shapes_work_bytes(&h)); // what was found is counted in the work, so it begins empty
    const ShapesUnit *const units = table<ShapesUnit>(&h, h.unit_offset);
    const uint32_t *const grid = table<uint32_t>(&h, h.cell_offset);
    const ShapesListBlock *const blocks = table<ShapesListBlock>(&h, h.list_offset);
    const uint64_t cells = uint64_t(h.cell_across) * h.cell_down;
    Work w = lay(h, work);

    // The place blocks by their place in the grid, and the cells by what names them.
    const BlocksSpan span = blocks_span(h);
    for (uint32_t i = 0; i < h.list_blocks; i++) {
        const uint32_t at = uint32_t(blocks[i].by - span.first[1]) * span.count[0] + uint32_t(blocks[i].bx - span.first[0]);
        if (w.blocks[at]) return "shapes: two place blocks on one place";
        w.blocks[at] = i + 1;
    }
    for (uint64_t i = 0; i < cells; i++) {
        if (grid[i] == SHAPES_NONE) continue;
        if (w.facts[grid[i]]) return "shapes: a cell unit that the cell table names twice";
        w.facts[grid[i]] = uint32_t(i) + 1;
    }

    // Every copy of every unit, as the disc has it; and one payload of each that is not a list.
    for (uint32_t at = 0; at < h.unit_count; at++) {
        const ShapesUnit &u = units[at];
        for (uint32_t r = u.first_replica; r < u.first_replica + u.replica_count; r++) {
            if (const char *why = copy_check(file, h, at, r, w.unit.bytes)) return why;
            if (crc32(unpacked(file, h, at, r, w.unit.bytes), u.ram_bytes) != u.crc) return "shapes: checksum of a unit";
        }
        if (u.kind == SHAPES_LIST || made(u)) continue; // whether a patch comes out as its entry says is for whoever makes it
        const uint8_t *const payload = unpacked(file, h, at, u.first_replica, w.unit.bytes);
        if (const char *why = unit_check(&h, u, payload, u.ram_bytes, nullptr, nullptr)) return why;
        if (u.kind == SHAPES_CELL) {
            const ShapesCell &c = *reinterpret_cast<const ShapesCell *>(payload);
            if (!w.facts[at]) return "shapes: a cell unit that the cell table does not name";
            const uint64_t i = w.facts[at] - 1;
            const int64_t column = int64_t(i % h.cell_across), row = int64_t(i / h.cell_across);
            if (int64_t(c.cell[0]) != int64_t(h.cell_low[0]) + column || int64_t(c.cell[1]) != int64_t(h.cell_low[1]) + row)
                return "shapes: a cell unit in another cell than its table says";
            w.things[at] = c.things;
        }
        if (u.kind == SHAPES_SHAPE) w.groups[at] = uint8_t(reinterpret_cast<const ShapesShape *>(payload)->groups);
    }
    // The header says how many things stand in all cells together.
    uint64_t placed = 0;
    for (uint32_t at = 0; at < h.unit_count; at++)
        if (units[at].kind == SHAPES_CELL) placed += w.things[at];
    if (placed != h.thing_count) return "shapes: the header thing_count does not match the cells";
    // The lists, each with the block that names it.
    for (uint32_t i = 0; i < h.list_blocks; i++) {
        const uint32_t at = blocks[i].unit;
        if (w.bits[at]) return "shapes: a list that two place blocks name";
        w.bits[at] = 1;
        if (const char *why = unit_check(&h, units[at], unpacked(file, h, at, units[at].first_replica, w.unit.bytes), units[at].ram_bytes, blocks + i, nullptr)) return why;
    }
    for (uint32_t at = 0; at < h.unit_count; at++) {
        if (units[at].kind == SHAPES_LIST && !w.bits[at]) return "shapes: a list that no place block names";
        w.bits[at] = 0;
    }
    // What the uses of each place with a list say, and rule 10: what it needs beside each of its neighbours at a
    // time. The places come in the order of the grid, row by row, so that the cells around a place were put in their
    // tables for the place before, mostly. Bits say which of the nine places name a unit; a unit without levels is
    // named by all of them.
    for (uint64_t square = 0; square < uint64_t(span.count[0]) * span.count[1]; square++) {
        const uint32_t b = w.blocks[square]; // the blocks lie in `blocks` row by row
        if (!b) continue;
        const uint32_t list_at = blocks[b - 1].unit;
        const uint32_t count = reinterpret_cast<const ShapesList *>(kept(file, h, list_at, w.unit))->count;
        for (uint32_t i = 0; i < count; i++) {
            if (const char *why = uses_check(file, h, w, list_at, i)) return why;
            const Square own_place = square_at(list_entry(file, h, w, list_at, i).at);
            const int32_t x = own_place.x, y = own_place.y;
            uint32_t named = 0;
            bool there[9] = {};
            const auto name = [&](uint32_t at, uint32_t k) {
                if (!w.bits[at]) w.facts[named++] = at;
                w.bits[at] |= uint16_t(1u << k) | (layered(units[at].kind) ? 0 : 0x1ff);
            };
            for (uint32_t k = 0; k < 9; k++) {
                const Place p = place(file, h, w, x + AROUND[k][0], y + AROUND[k][1]);
                if (!p.inside) continue;
                there[k] = p.entry != nullptr;
                if (p.list != SHAPES_NONE) name(p.list, k);
                if (p.cell != SHAPES_NONE) name(p.cell, k);
                if (!p.entry) continue;
                const Square own = square_at(p.entry);
                const uint8_t *const units_named = p.entry + p.length - uint64_t(own.refs) * 4;
                for (uint32_t r = 0; r < own.refs; r++) {
                    const uint32_t ref = word_at(units_named + r * 4); // what a unit with levels needs is its coarsest level
                    if (units[ref].kind == SHAPES_GROUND) continue; // the table of the whole cells stands for it, and takes nothing of the store
                    name(layered(units[ref].kind) ? root(units, ref) : ref, k);
                }
            }
            for (uint32_t k = 0; k < 9; k++) {
                if (!there[k]) continue;
                uint64_t sum = 0;
                for (uint32_t t = 0; t < named; t++)
                    if (w.bits[w.facts[t]] & (1u | 1u << k)) sum += bytes_of(units[w.facts[t]]);
                if (sum + h.max_unit_memory > h.store_bytes) return "shapes: a place with its neighbours does not fit in the store";
            }
            for (uint32_t t = 0; t < named; t++) w.bits[w.facts[t]] = 0;
        }
    }
    return nullptr;
}
