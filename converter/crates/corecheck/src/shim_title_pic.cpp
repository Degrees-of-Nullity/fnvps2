#include "title_pic.h"
#include "crc.h"

extern "C" {

const char *core_title_pic_check_header(const uint8_t *sector0, uint32_t sector0_bytes, uint32_t file_bytes, TitlePicHeader *out) {
    return title_pic_check_header(sector0, sector0_bytes, file_bytes, *out);
}

bool core_title_pic_check_data(const uint8_t *data, uint32_t bytes, uint32_t expected_crc) {
    return title_pic_check_data(data, bytes, expected_crc);
}

int32_t core_title_pic_for_place(const TitlePicHeader *header, uint16_t place) {
    return title_pic_for_place(*header, place);
}

uint32_t core_title_pic_pick(uint32_t title_count, uint32_t clock, int32_t last_shown, bool deterministic) {
    return title_pic_pick(title_count, clock, last_shown, deterministic);
}

void core_title_pic_pick_save_place(
    bool on_title, bool ask_load_listed, uint32_t cursor,
    bool has_waiting, uint16_t waiting_place,
    bool has_newest, uint16_t newest_place,
    bool pick_good, uint16_t pick_place,
    bool *out_has, uint16_t *out_place) {
    const TitleSaveTarget t = title_pic_pick_save_place(on_title, ask_load_listed, cursor, has_waiting, waiting_place, has_newest, newest_place, pick_good, pick_place);
    *out_has = t.has_place;
    *out_place = t.place;
}

uint8_t core_title_pic_fade_alpha(uint32_t frame) {
    return title_pic_fade_alpha(frame);
}

uint32_t core_title_pic_crc32(const uint8_t *data, uint32_t bytes) {
    return crc32(data, bytes);
}

void core_title_pic_fade_start(TitlePicFade *fade) {
    title_pic_fade_start(*fade);
}

uint8_t core_title_pic_fade_step(TitlePicFade *fade) {
    return title_pic_fade_step(*fade);
}

} // extern "C"
