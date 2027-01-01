// Plain C wrappers for testing runtime/core/loads.cpp directly on the PC (laws 25.2, 25.3, 25.5).
#include "loads.h"
#include "style.h"
#include <string.h>

extern "C" {
const char *core_loads_check_head(const uint8_t *head, uint32_t head_buf_bytes, uint32_t file_size) {
    return loads_check_head(head, head_buf_bytes, file_size);
}
const char *core_loads_check_block(const uint8_t *file, uint32_t file_size, uint32_t pic_index) {
    if (loads_check_head(file, file_size, file_size)) return "loads: bad head";
    const auto *head = reinterpret_cast<const LoadsHead *>(file);
    if (pic_index >= head->pic_count) return "loads: bad picture index";
    const LoadsPic &pic = loads_pics(head)[pic_index];
    const uint64_t off = uint64_t(pic.sector) * LOADS_SECTOR;
    if (off > file_size) return "loads: truncated block";
    return loads_check_block(head, file + off, file_size - uint32_t(off), pic_index);
}
const char *core_loads_check_emblem(const uint8_t *file, uint32_t file_size) {
    if (loads_check_head(file, file_size, file_size)) return "loads: bad head";
    const auto *head = reinterpret_cast<const LoadsHead *>(file);
    if (!head->emblem_sector) return nullptr;
    const uint64_t off = uint64_t(head->emblem_sector) * LOADS_SECTOR;
    if (off + head->emblem_bytes > file_size) return "loads: emblem truncated";
    return loads_check_emblem(file + off, head->emblem_bytes);
}
// The two checks as they are: with any head, block and size.
const char *core_loads_block(const uint8_t *head, const uint8_t *block, uint32_t bytes, uint32_t pic_index) {
    return loads_check_block(reinterpret_cast<const LoadsHead *>(head), block, bytes, pic_index);
}
const char *core_loads_emblem(const uint8_t *block, uint32_t bytes) { return loads_check_emblem(block, bytes); }
int32_t core_loads_choose(LoadsSelector *sel, const uint8_t *file, uint32_t file_size, uint32_t interior, uint32_t world, int32_t gx, int32_t gy) {
    if (loads_check_head(file, file_size, file_size)) return -2;
    return loads_choose(*sel, reinterpret_cast<const LoadsHead *>(file), interior, world, gx, gy);
}
uint32_t core_loads_chain(uint32_t *out, uint32_t max_words, const uint8_t *loads_file, const uint8_t *style_file, const char *tip, uint64_t emblem_tex0, float angle) {
    const auto *head = reinterpret_cast<const LoadsHead *>(loads_file);
    const auto *font = style_font(reinterpret_cast<const StyleHeader *>(style_file));
    const LoadsDraw d{head, font, tip, 1, 2, emblem_tex0, nullptr, 0, angle, 64, 64, 0, 0};
    uint32_t *end = loads_chain_build(out, max_words, d);
    return uint32_t(end - out);
}
uint32_t core_loads_chain_layered(uint32_t *out, uint32_t max_words, const uint8_t *loads_file, const uint8_t *style_file, const char *tip, float angle) {
    const auto *head = reinterpret_cast<const LoadsHead *>(loads_file);
    const auto *font = style_font(reinterpret_cast<const StyleHeader *>(style_file));
    const LoadsLayer layers[4] = {
        {10, 64, 64, {0, 0, 0, 228, 0, 0, 0, 266, 266}},
        {10, 64, 64, {0, 0, -32767, -229, 0, 0, 0, 266, 266}},
        {11, 64, 64, {1, 1, 0, 0, 0, 0, 0, 267, 267}},
        {12, 32, 64, {2, -2, 0, 0, -65, 0, 0, 14, 131}},
    };
    const LoadsDraw d{head, font, tip, 1, 2, 0, layers, 0, angle, 0, 0, 4, 0};
    uint32_t *end = loads_chain_build(out, max_words, d);
    return uint32_t(end - out);
}

enum EventKind : uint32_t { EV_PAGE_DRAW = 1, EV_READ_PLACE = 2, EV_PAGE_WAIT = 3, EV_UPLOAD_TEX = 4, EV_FIRST_FRAME = 5 };
struct OrderLog {
    uint32_t events[16];
    uint32_t count;
};
static void rec_event(OrderLog *log, uint32_t ev) {
    if (log->count < 16) log->events[log->count++] = ev;
}
void core_loads_run_record(bool page_ready, OrderLog *out) {
    *out = {};
    const LoadsHooks hooks{
        [](void *ctx, float) { rec_event(static_cast<OrderLog *>(ctx), EV_PAGE_DRAW); },
        [](void *ctx) { rec_event(static_cast<OrderLog *>(ctx), EV_PAGE_WAIT); },
        [](void *ctx, void (*tick)(float)) {
            rec_event(static_cast<OrderLog *>(ctx), EV_READ_PLACE);
            tick(0.25f);
            tick(0.50f);
        },
        [](void *ctx) { rec_event(static_cast<OrderLog *>(ctx), EV_UPLOAD_TEX); },
        [](void *ctx) { rec_event(static_cast<OrderLog *>(ctx), EV_FIRST_FRAME); },
    };
    loads_run(page_ready, hooks, out);
}

uint32_t core_loads_crc32_unmasked(const uint8_t *data, uint32_t len) {
    return loads_crc32(data, len, 0xffffffffu);
}

int32_t core_loads_choose_raw(LoadsSelector *sel, const uint8_t *head, uint32_t interior, uint32_t world, int32_t gx, int32_t gy) {
    return loads_choose(*sel, reinterpret_cast<const LoadsHead *>(head), interior, world, gx, gy);
}

static void (*saved_loads_tick)(float) = nullptr;
static void capture_tick(void *, void (*tick)(float)) {
    saved_loads_tick = tick;
    tick(0.1f);
}

bool core_loads_run_null_guards() {
    saved_loads_tick = nullptr;
    const LoadsHooks none{nullptr, nullptr, nullptr, nullptr, nullptr};
    loads_run(false, none, nullptr);
    loads_run(true, none, nullptr);
    const LoadsHooks cap{nullptr, nullptr, capture_tick, nullptr, nullptr};
    loads_run(true, cap, nullptr);
    if (saved_loads_tick) saved_loads_tick(0.2f);
    return saved_loads_tick != nullptr;
}

bool core_loads_chain_edge_guards(uint32_t *out, uint32_t max_words, const uint8_t *loads_file, const uint8_t *style_file) {
    const auto *head = reinterpret_cast<const LoadsHead *>(loads_file);
    const auto *font = style_font(reinterpret_cast<const StyleHeader *>(style_file));
    const LoadsDraw bad_head{nullptr, font, "", 1, 2, 0, nullptr, 0, 0.0f, 0, 0, 0, 0};
    const LoadsDraw bad_font{head, nullptr, "", 1, 2, 0, nullptr, 0, 0.0f, 0, 0, 0, 0};
    if (loads_chain_build(nullptr, max_words, bad_head) != nullptr) return false;
    if (loads_chain_build(out, max_words, bad_head) != out) return false;
    if (loads_chain_build(out, max_words, bad_font) != out) return false;

    const LoadsDraw null_layers{head, font, "", 1, 2, 0, nullptr, 0, 0.0f, 0, 0, 1, 0};
    if (loads_chain_build(out, max_words, null_layers) == out) return false;

    const LoadsLayer edge_layers[5] = {
        {0, 64, 64, {0, 0, 0, 0, 0, 0, 0, 256, 256}},
        {10, 0, 64, {0, 0, 0, 0, 0, 0, 0, 256, 256}},
        {10, 64, 0, {0, 0, 0, 0, 0, 0, 0, 256, 256}},
        {10, 64, 64, {0, 0, 0, 32767, 32767, 0, 0, 256, 256}},
        {10, 64, 64, {0, 0, 0, -32768, -32768, 0, 0, 256, 256}},
    };
    const LoadsDraw bad_and_clip{head, font, "", 1, 2, 0, edge_layers, 0, 0.0f, 0, 0, 5, 0};
    if (loads_chain_build(out, max_words, bad_and_clip) == out) return false;

    const LoadsDraw no_ew{head, font, "", 1, 2, 3, nullptr, 0, 0.0f, 0, 64, 0, 0};
    const LoadsDraw no_eh{head, font, "", 1, 2, 3, nullptr, 0, 0.0f, 64, 0, 0, 0};
    return loads_chain_build(out, max_words, no_ew) != out && loads_chain_build(out, max_words, no_eh) != out;
}
}
