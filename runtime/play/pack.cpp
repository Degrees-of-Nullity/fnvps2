#include "pack.h"

#include <string.h>

namespace {
const PackBody *bodies(const PackHeader *p) { return reinterpret_cast<const PackBody *>(reinterpret_cast<const uint8_t *>(p) + p->body_offset); }
} // namespace

const char *pack_check(const PackHeader *p, uint32_t size, void (*tick)()) {
    const auto inside = [size](uint32_t offset, uint32_t bytes) { return offset % 16 == 0 && offset >= sizeof(PackHeader) && offset <= size && bytes <= size - offset; };
    if (size < sizeof(PackHeader) || memcmp(p->magic, "CAST", 4) != 0) return "no cast file";
    if (p->version != 1) return "a cast file of another version";
    if (p->bytes != size) return "a cast file cut short";
    if (p->bodies > 256 || !inside(p->body_offset, p->bodies * sizeof(PackBody))) return "a cast file with bodies outside";
    if (p->models_offset) {
        if (!inside(p->models_offset, p->models_bytes)) return "a cast file with models outside";
        if (const char *wrong = things_check(pack_models(p), p->models_bytes)) return wrong;
        if (tick) tick();
    }
    // The renderer writes into the models, so nothing else that was found good may lie there.
    const auto apart = [p](uint32_t offset, uint32_t bytes) { return !p->models_offset || offset + bytes <= p->models_offset || offset >= p->models_offset + p->models_bytes; };
    if (!apart(0, sizeof(PackHeader)) || !apart(p->body_offset, p->bodies * sizeof(PackBody))) return "a cast file with models over something else";
    if (p->ways_offset) {
        if (!inside(p->ways_offset, sizeof(WaysHeader))) return "a cast file with ways outside";
        const WaysHeader *ways = pack_ways(p);
        if (!inside(p->ways_offset, ways->bytes) || !apart(p->ways_offset, ways->bytes)) return "a cast file with ways outside";
        if (const char *wrong = ways_check(ways, ways->bytes)) return wrong;
        if (tick) tick();
    }
    for (uint32_t i = 0; i < p->bodies; ++i) {
        const PackBody &b = bodies(p)[i];
        if (!inside(b.offset, b.bytes) || !apart(b.offset, b.bytes)) return "a cast file with bodies outside";
        if (const char *wrong = actor_check(reinterpret_cast<const ActorHeader *>(reinterpret_cast<const uint8_t *>(p) + b.offset), b.bytes)) return wrong;
        if (tick) tick();
    }
    return nullptr;
}

const ModelHeader *pack_models(const PackHeader *p) {
    return p && p->models_offset ? reinterpret_cast<const ModelHeader *>(reinterpret_cast<const uint8_t *>(p) + p->models_offset) : nullptr;
}

const WaysHeader *pack_ways(const PackHeader *p) {
    return p && p->ways_offset ? reinterpret_cast<const WaysHeader *>(reinterpret_cast<const uint8_t *>(p) + p->ways_offset) : nullptr;
}

const ActorHeader *pack_body(const PackHeader *p, uint16_t body) {
    for (uint32_t i = 0; p && i < p->bodies; ++i)
        if (bodies(p)[i].body == body) return reinterpret_cast<const ActorHeader *>(reinterpret_cast<const uint8_t *>(p) + bodies(p)[i].offset);
    return nullptr;
}

uint32_t pack_body_count(const PackHeader *p) { return p ? p->bodies : 0; }

const ActorHeader *pack_body_file(const PackHeader *p, uint32_t index) {
    return (p && index < p->bodies) ? reinterpret_cast<const ActorHeader *>(reinterpret_cast<const uint8_t *>(p) + bodies(p)[index].offset) : nullptr;
}

int pack_body_index(const PackHeader *p, const ActorHeader *file) {
    if (!p || !file) return -1;
    const PackBody *b = bodies(p);
    for (uint32_t i = 0; i < p->bodies; ++i)
        if (reinterpret_cast<const ActorHeader *>(reinterpret_cast<const uint8_t *>(p) + b[i].offset) == file) return int(i);
    return -1;
}
