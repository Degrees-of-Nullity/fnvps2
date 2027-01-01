#include "cast.h"
#include "writer.h"

static const ActorBatch *batches_of(const ActorHeader *file) { return actor_table<ActorBatch>(file, file->batch_offset); }
static bool new_texture(const ActorBatch *b, uint32_t i) { return i == 0 || b[i].texture != b[i - 1].texture; }

uint32_t body_words(const ActorHeader *file) {
    const ActorBatch *b = batches_of(file);
    uint32_t qwords = 0;
    for (uint32_t i = 0; i < file->batches; ++i) qwords += actor_still_qwords(b[i].count);
    return qwords * 4;
}

Body body_build(uint32_t *at, const ActorHeader *file, uint32_t texture) {
    const ActorBatch *b = batches_of(file);
    const Body body{file, at, texture, actor_extent(file)};
    for (uint32_t i = 0; i < file->batches; ++i) {
        actor_still(file, b[i], at);
        at += actor_still_qwords(b[i].count) * 4;
    }
    return body;
}

uint32_t cast_listed_words(const ActorHeader *file) {
    const ActorBatch *b = batches_of(file);
    uint32_t words = 0;
    for (uint32_t i = 0; i < file->batches; ++i) words += 2 * REF_WORDS + (new_texture(b, i) ? registers_words(1) : 0);
    return words;
}

uint32_t cast_words(const ActorHeader *file) {
    const ActorBatch *b = batches_of(file);
    uint32_t qwords = 0;
    for (uint32_t i = 0; i < file->batches; ++i) qwords += actor_moving_qwords(b[i].count);
    return qwords * 4 + cast_listed_words(file) + RET_WORDS;
}

Cast cast_build(uint32_t *at, const Body &body, const uint64_t *tex0) {
    const ActorBatch *b = batches_of(body.file);
    const uint32_t *still = body.still;
    uint32_t *moving = at;
    for (uint32_t i = 0; i < body.file->batches; ++i) at += actor_moving_qwords(b[i].count) * 4;
    const Cast cast{&body, moving, actor_has_unlit(body.file) ? nullptr : at};
    Writer w(at);
    uint32_t last_tex = ~0u;
    for (uint32_t i = 0; i < body.file->batches; ++i) {
        const uint32_t s = actor_still_qwords(b[i].count), m = actor_moving_qwords(b[i].count);
        if ((b[i].zero & (ACTOR_BATCH_TORSO_CAP | ACTOR_BATCH_PIECE_CAP)) == 0) {
            if (b[i].texture != last_tex) {
                use_texture(w, tex0[body.texture + b[i].texture]);
                last_tex = b[i].texture;
            }
            w.ref({still, s});
            w.ref({moving, m});
        }
        still += s * 4;
        moving += m * 4;
    }
    w.ret();
    return cast;
}
