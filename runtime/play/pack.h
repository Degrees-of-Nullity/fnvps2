// Who and what can be in a room besides the room itself, as it lies in memory: CASTnn.DAT, read together with ROOMnn.DAT.
// See format/cast.md.
#pragma once
#include "model.h"
#include "skin.h"
#include "ways.h"

struct PackHeader {
    char magic[4]; // CAST
    uint32_t version, bytes, bodies, body_offset;
    uint32_t models_offset, models_bytes; // a models file; its parts are what story::Placed::model counts. 0: none
    uint32_t ways_offset;                 // a ways file: where one can walk in the room; 0: none
};
struct PackBody {
    uint32_t body;          // story::Person::body
    uint32_t offset, bytes; // an actor file
    uint32_t zero;
};
static_assert(sizeof(PackHeader) == 32 && sizeof(PackBody) == 16);

// A message when a pack of `size` bytes is damaged, otherwise null. It checks the files inside too.
const char *pack_check(const PackHeader *pack, uint32_t size, void (*tick)() = nullptr);
const ModelHeader *pack_models(const PackHeader *pack); // null: none
const WaysHeader *pack_ways(const PackHeader *pack);     // null: none
// The actor file of a body, or null when nobody with it can be here.
const ActorHeader *pack_body(const PackHeader *pack, uint16_t body);
uint32_t pack_body_count(const PackHeader *pack);
const ActorHeader *pack_body_file(const PackHeader *pack, uint32_t index);
int pack_body_index(const PackHeader *pack, const ActorHeader *file);
