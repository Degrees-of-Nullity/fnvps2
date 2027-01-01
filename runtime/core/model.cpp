#include "model.h"

#include <string.h>

static bool side_ok(uint32_t side) { return side >= 8 && side <= 256 && (side & (side - 1)) == 0; }

const char *things_check(const ModelHeader *m, uint32_t size) {
    if (size < sizeof(ModelHeader) || memcmp(m->magic, "MODL", 4) != 0 || m->version != 2) return "models: not a version 2 file";
    const uint32_t tables = m->packet_offset; // the engine writes behind them
    if (tables < sizeof(ModelHeader) || tables > size) return "models: packets out of range";
    auto inside = [tables](uint32_t offset, uint64_t count, uint32_t each, uint32_t align) {
        return offset % align == 0 && count <= tables && offset + count * each <= tables;
    };
    if (!inside(m->texture_offset, m->textures, sizeof(RoomTexture), 4) || !inside(m->part_offset, m->parts, sizeof(ModelPart), 4) ||
        !inside(m->batch_offset, m->batches, sizeof(RoomBatch), 4))
        return "models: table out of range";
    const RoomTexture *t = model_table<RoomTexture>(m, m->texture_offset);
    for (uint32_t i = 0; i < m->textures; i++)
        if (!side_ok(t[i].width) || !side_ok(t[i].height) || !inside(t[i].palette_offset, 1024, 1, 16) ||
            !inside(t[i].index_offset, uint32_t(t[i].width) * t[i].height, 1, 16))
            return "models: bad texture";
    const ModelPart *p = model_table<ModelPart>(m, m->part_offset);
    for (uint32_t i = 0; i < m->parts; i++)
        if (uint64_t(p[i].first) + p[i].count > m->batches || !(p[i].reach >= 0.0f) || p[i].coarse >= m->parts || (p[i].coarse && (p[p[i].coarse].coarse || !(p[p[i].coarse].reach <= p[i].reach))))
            return "models: part out of range";
    for (const auto &w : m->worn)
        if (w.right && (w.part >= m->parts || w.right >= m->parts || w.left >= m->parts)) return "models: a glove is out of range";
    // Whether every corner is within its part's reach and no colour too bright is not looked at here, because it takes long: parts would
    // be left out too early, or a colour be wrong, and nothing else.
    return batches_right(m, size, m->batch_offset, m->batches, m->textures, m->packet_offset, m->corners) ? nullptr : "models: a batch is damaged";
}

const char *model_check(const ModelHeader *m, uint32_t size) {
    if (const char *problem = things_check(m, size)) return problem;
    return m->parts == PARTS && m->textures == MODEL_TEXTURES ? nullptr : "models: made for another engine";
}
