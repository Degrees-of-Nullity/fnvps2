#include "title_pic.h"
#include "crc.h"

#include <string.h>

namespace {

uint16_t u16_le(const uint8_t *p) {
    return uint16_t(uint16_t(p[0]) | uint16_t(p[1]) << 8);
}

uint32_t u32_le(const uint8_t *p) {
    return uint32_t(p[0]) | uint32_t(p[1]) << 8 | uint32_t(p[2]) << 16 | uint32_t(p[3]) << 24;
}

bool all_zero(const uint8_t *p, uint32_t len) {
    for (uint32_t i = 0; i < len; ++i)
        if (p[i] != 0) return false;
    return true;
}

} // namespace

const char *title_pic_check_header(const uint8_t *sector0, uint32_t sector0_bytes, uint32_t file_bytes, TitlePicHeader &out) {
    memset(&out, 0, sizeof out);
    if (!sector0 || sector0_bytes < TITLE_PIC_SECTOR || file_bytes < TITLE_PIC_SECTOR) return "title_pic: truncated header";
    if (memcmp(sector0, "TITL", 4) != 0) return "title_pic: bad magic";
    if (u32_le(sector0 + 4) != TITLE_PIC_VERSION) return "title_pic: bad version";
    const uint32_t count = u32_le(sector0 + 8);
    const uint32_t title_count = u32_le(sector0 + 12);
    if (count > TITLE_PIC_MAX_COUNT) return "title_pic: too many pictures";
    if (title_count > count) return "title_pic: title_count exceeds count";
    if (uint64_t(file_bytes) != (1ull + uint64_t(count) * TITLE_PIC_SECTORS) * TITLE_PIC_SECTOR) return "title_pic: bad file size";

    const uint64_t file_sectors = uint64_t(file_bytes) / TITLE_PIC_SECTOR;
    for (uint32_t i = 0; i < count; ++i) {
        const uint8_t *e = sector0 + TITLE_PIC_ENTRIES_OFFSET + i * 8;
        const uint32_t first = u32_le(e);
        const uint32_t crc = u32_le(e + 4);
        if (first < 1 || uint64_t(first) + TITLE_PIC_SECTORS > file_sectors) return "title_pic: entry out of range";
        for (uint32_t j = 0; j < i; ++j) {
            const uint32_t prev = out.entries[j].first_sector;
            if (uint64_t(first) < uint64_t(prev) + TITLE_PIC_SECTORS && uint64_t(prev) < uint64_t(first) + TITLE_PIC_SECTORS)
                return "title_pic: overlapping entries";
        }
        out.entries[i] = {first, crc};
    }
    const uint32_t unused_entries_off = TITLE_PIC_ENTRIES_OFFSET + count * 8;
    if (!all_zero(sector0 + unused_entries_off, TITLE_PIC_PLACES_OFFSET - unused_entries_off))
        return "title_pic: non-zero entry padding";

    const uint16_t place_count = u16_le(sector0 + TITLE_PIC_PLACES_OFFSET);
    if (place_count > TITLE_PIC_MAX_PLACES) return "title_pic: too many places";
    if (u16_le(sector0 + TITLE_PIC_PLACES_OFFSET + 2) != 0) return "title_pic: non-zero place reserved";
    for (uint32_t i = 0; i < place_count; ++i) {
        const uint8_t *e = sector0 + TITLE_PIC_PLACE_TABLE_OFFSET + i * 4;
        const uint16_t place = u16_le(e);
        const uint8_t picture = e[2];
        const uint8_t pad = e[3];
        if (pad != 0) return "title_pic: non-zero place pad";
        if (place == 0) return "title_pic: zero place";
        if (picture >= count) return "title_pic: place picture out of range";
        if (i > 0 && place <= out.places[i - 1].place) return "title_pic: places not strictly rising";
        out.places[i] = {place, picture, 0};
    }
    const uint32_t tail_off = TITLE_PIC_PLACE_TABLE_OFFSET + uint32_t(place_count) * 4;
    if (!all_zero(sector0 + tail_off, TITLE_PIC_SECTOR - tail_off))
        return "title_pic: non-zero tail padding";

    out.count = count;
    out.title_count = title_count;
    out.place_count = place_count;
    out.zero = 0;
    return nullptr;
}

bool title_pic_check_data(const uint8_t *data, uint32_t bytes, uint32_t expected_crc) {
    if (!data || bytes != TITLE_PIC_DATA_BYTES) return false;
    return crc32(data, bytes) == expected_crc;
}

int32_t title_pic_for_place(const TitlePicHeader &header, uint16_t place) {
    if (place == 0) return -1;
    uint32_t lo = 0, hi = header.place_count;
    while (lo < hi) {
        const uint32_t mid = lo + (hi - lo) / 2;
        const uint16_t cur = header.places[mid].place;
        if (cur == place) return int32_t(header.places[mid].picture);
        if (cur < place) lo = mid + 1;
        else hi = mid;
    }
    return -1;
}

uint32_t title_pic_pick(uint32_t title_count, uint32_t clock, int32_t last_shown, bool deterministic) {
    if (title_count == 0 || title_count == 1 || deterministic) return 0;
    if (last_shown < 0 || uint32_t(last_shown) >= title_count) return clock % title_count;
    return (uint32_t(last_shown) + 1u + (clock % (title_count - 1u))) % title_count;
}

TitleSaveTarget title_pic_pick_save_place(
    bool on_title, bool ask_load_listed, uint32_t cursor,
    bool has_waiting, uint16_t waiting_place,
    bool has_newest, uint16_t newest_place,
    bool pick_good, uint16_t pick_place) {
    if (!on_title) return {false, 0};
    if (ask_load_listed) return pick_good ? TitleSaveTarget{true, pick_place} : TitleSaveTarget{false, 0};
    if (cursor == 1u) {
        if (has_waiting) return {true, waiting_place};
        if (has_newest) return {true, newest_place};
        return {false, 0};
    }
    if (cursor == 2u && has_newest) return {true, newest_place};
    return {false, 0};
}

uint8_t title_pic_fade_alpha(uint32_t frame) {
    if (frame == 0) return 1;
    if (frame >= TITLE_PIC_FADE_FRAMES) return 0x80;
    const uint32_t a = (frame * 0x80u + TITLE_PIC_FADE_FRAMES - 1u) / TITLE_PIC_FADE_FRAMES;
    return uint8_t(a < 1u ? 1u : (a > 0x80u ? 0x80u : a));
}

void title_pic_fade_start(TitlePicFade &fade) {
    fade.active = true;
    fade.frame = 0;
}

uint8_t title_pic_fade_step(TitlePicFade &fade) {
    if (!fade.active) return 0x80;
    if (fade.frame < TITLE_PIC_FADE_FRAMES) ++fade.frame;
    if (fade.frame >= TITLE_PIC_FADE_FRAMES) fade.active = false;
    return title_pic_fade_alpha(fade.frame);
}
