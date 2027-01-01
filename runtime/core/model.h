// The models file, version 2, as it lies in memory. See format/model.md.
#pragma once
#include "room.h"

struct ModelHeader {
    char magic[4]; // MODL
    uint32_t version, textures, parts, batches, corners;
    uint32_t texture_offset, part_offset, batch_offset, packet_offset; // the packets are the last in the file, as in a room's
    struct Worn { uint8_t part, right, left, zero; } worn[6]; // see model_worn()
};
struct ModelPart {
    uint32_t first, count; // batches
    float reach;           // no vertex is farther from the part's origin
    uint32_t coarse;       // the part with fewer triangles that is shown in its place from far away; 0: none
};
static_assert(sizeof(ModelHeader) == 64 && sizeof(ModelPart) == 16);

// Parts, in file order. x is ahead and z is up; limbs hang down from their joint.
enum Part { HIPS, TORSO, HEAD, UPPER_ARM, FOREARM, THIGH, SHIN, GUN, PARTS };
// Textures that are not on a part.
enum { TEXTURE_PUFF = 4, TEXTURE_GLOW = 5, MODEL_TEXTURES = 6 };

constexpr uint32_t MODEL_BRIGHTEST = 145; // most in a vertex colour, which is multiplied by the light

template <class T> const T *model_table(const ModelHeader *m, uint32_t offset) {
    return reinterpret_cast<const T *>(reinterpret_cast<const uint8_t *>(m) + offset);
}
// Gloves: what sits on the bones of the two hands in place of a part, which then only is how the pair lies on the ground. `left` 0: only the right hand
// has one; `right` 0: no entry. Null: the part is held as it is, where weapons hang.
inline const ModelHeader::Worn *model_worn(const ModelHeader *m, uint32_t part) {
    for (const auto &w : m->worn)
        if (w.right && w.part == part) return &w;
    return nullptr;
}
constexpr uint8_t BONE_LEFT_HAND = 10, BONE_RIGHT_HAND = 14; // `ActorBone::name`

// The engine's own models, with the parts and textures above.
const char *model_check(const ModelHeader *model, uint32_t size);
// Models that come with a room: any number of either.
const char *things_check(const ModelHeader *model, uint32_t size);
