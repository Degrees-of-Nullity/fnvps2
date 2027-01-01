// Test shim for runtime/core/daylight.{h,cpp} and chain_build() outdoor day/night paths (laws 34.1-34.3).
#include "chain.h"
#include "daylight.h"
#include "writer.h"

#include <string.h>
#include <vector>

extern "C" {

float day_test_wrap(float h) { return day_wrap_hour(h); }
float day_test_delta(float a, float b) { return day_hour_delta(a, b); }
float day_test_night(float h) { return day_night_factor(h); }

void day_test_eval(float hour, int enabled, int outdoors, const uint8_t default_bg[3], int *active, float land[3], float sky[3], float actor[3], uint8_t bg[3], uint8_t band[4], float *night) {
    const DayLight d = day_eval(hour, enabled != 0, outdoors != 0, default_bg);
    *active = d.active ? 1 : 0;
    memcpy(land, d.land, sizeof(float) * 3);
    memcpy(sky, d.sky, sizeof(float) * 3);
    memcpy(actor, d.actor, sizeof(float) * 3);
    memcpy(bg, d.bg, 3);
    memcpy(band, d.band, 4);
    *night = d.night;
}

uint32_t day_test_find_sky(const RoomHeader *room, uint32_t out_tex[DAY_MAX_SKY_TEX]) {
    const DaySky s = day_find_sky(room);
    for (uint32_t i = 0; i < s.count; ++i) out_tex[i] = s.textures[i];
    return s.count;
}

void day_test_fade_reset(DayFade *f) { day_fade_reset(*f); }
void day_test_fade_step(DayFade *f, float hour, int active, float dt) { day_fade_step(*f, hour, active != 0, dt); }
float day_test_fade_alpha(const DayFade *f) { return day_fade_alpha(*f); }

// Builds a DMA chain for a room with optional DayLight and compares exact word stream + chain_words() bound.
// Returns words written; sets *out_limit to chain_words(), *out_band_tags to count of untextured band_tag packets,
// *out_constants to count of constants() uploads, *out_bg to the RGBAQ clear colour written in begin().
uint32_t day_test_build_chain(RoomHeader *room, const uint64_t *tex0, int outdoors, int with_sprite, int day_enabled, float hour, uint32_t *out_buf, uint32_t buf_words, uint32_t *out_limit, uint32_t *out_band_tags, uint32_t *out_constants, uint32_t *out_bg) {
    packets_ready(room, 0, room->batches);
    Stage stage{};
    stage.room = room;
    stage.first_add = chain_first_add(room);
    stage.tex0 = tex0;
    stage.depth_address = 0x10000;
    stage.outdoors = outdoors != 0;
    stage.sky = outdoors ? day_find_sky(room) : DaySky{};

    Scene scene{};
    scene.camera.eye[0] = 0.0f;
    scene.camera.eye[1] = 0.0f;
    scene.camera.eye[2] = 100.0f;
    scene.camera.yaw = 0.0f;
    scene.camera.pitch = 0.0f;
    if (with_sprite) {
        scene.sprite_count = 1;
        scene.sprites[0] = {{200.0f, 0.0f, 100.0f}, 16.0f, 0.0f, 0, {128, 128, 128, 128}, true};
    }

    const DayLight dl = day_eval(hour, day_enabled != 0, outdoors != 0, room->background);
    if (dl.active) {
        scene.day_active = true;
        memcpy(scene.day_land, dl.land, sizeof scene.day_land);
        memcpy(scene.day_sky, dl.sky, sizeof scene.day_sky);
        memcpy(scene.day_bg, dl.bg, sizeof scene.day_bg);
        memcpy(scene.day_band, dl.band, sizeof scene.day_band);
    }

    const uint32_t limit = chain_words(stage);
    *out_limit = limit;
    if (limit > buf_words) return 0;

    FrameStats stats{};
    uint32_t *end = chain_build(out_buf, stage, scene, 0x0, stats);
    const uint32_t written = uint32_t(end - out_buf);

    uint32_t bands = 0, consts = 0, bg = 0;
    // Scan CNT blocks written by Writer::open()/close() to inspect clear colour, constants, and band_tag packets.
    const uint32_t *p = out_buf;
    while (p < end) {
        const uint32_t tag = p[0] >> 28;
        const uint32_t qwc = p[0] & 0xffffu;
        if (tag == 7u) break;
        if (tag == 1u) {
            const uint32_t *d = p + 4, *dend = d + qwc * 4;
            for (const uint32_t *q = d; q + 3 < dend; ++q) {
                if (q[0] == VIF_FLUSHE && q[1] == vif(V4_32, 8, 0)) ++consts;
                if (q[2] == RGBAQ && q[3] == 0 && (q[0] & 0xff000000u) == 0x80000000u && !bg) bg = q[0];
                if (q[0] == vif(V4_32, 1, FROM_TOP) && (q[3] == BATCH_REGISTERS)) {
                    const uint64_t prim = (uint64_t(q[2]) >> 15) & 0x7ffu;
                    if (prim == (3u | (1u << 3) | (1u << 6))) ++bands;
                }
            }
            p = dend;
        } else {
            p += 4;
        }
    }
    *out_band_tags = bands;
    *out_constants = consts;
    *out_bg = bg;
    return written;
}

} // extern "C"
