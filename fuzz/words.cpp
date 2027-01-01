// FILM v3 words table (format/film.md, law 40.4): what the checker lets through is safe to ask at any time,
// and what it refuses never reaches the words. Works on made-up tables only, never on the game's narration.
#include "fuzz.h"
#include "crc.h"
#include "film.h"
#include "style.h"

#include <algorithm>
#include <string.h>
#include <vector>

namespace {

struct TestFont {
    alignas(16) uint8_t bytes[4096];
    FontHeader *head;
    TestFont() {
        memset(bytes, 0, sizeof bytes);
        head = reinterpret_cast<FontHeader *>(bytes);
        memcpy(head->magic, "FONT", 4);
        head->version = 1;
        head->sizes = FONT_SIZES;
        head->size_offset = sizeof(FontHeader);
        const uint32_t glyph_at = (sizeof(FontHeader) + FONT_SIZES * sizeof(FontSize) + 7u) & ~7u;
        auto *sizes = reinterpret_cast<FontSize *>(bytes + head->size_offset);
        for (uint32_t s = 0; s < FONT_SIZES; ++s) {
            sizes[s].line = 12 + s * 4;
            sizes[s].base = 9 + s * 3;
            sizes[s].glyph_offset = glyph_at + s * FONT_CHARACTERS * sizeof(FontGlyph);
            sizes[s].zero = 0;
            auto *g = reinterpret_cast<FontGlyph *>(bytes + sizes[s].glyph_offset);
            for (uint32_t k = 0; k < FONT_CHARACTERS; ++k) {
                g[k].x = 0; g[k].y = 0; g[k].width = 0; g[k].height = 0;
                g[k].left = 0; g[k].top = 0;
                g[k].advance = uint8_t(4 + ((k + s) % 5));
            }
        }
    }
    Letters letters() const { return {head, FONT_SMALL, 0}; }
};

const TestFont &font() {
    static const TestFont f;
    return f;
}

void put32(std::vector<uint8_t> &b, size_t at, uint32_t v) {
    if (at + 4 <= b.size()) memcpy(b.data() + at, &v, 4);
}

std::vector<uint8_t> sealed(std::vector<uint8_t> &b, uint32_t count) {
    if (count >= 1 && count <= FILM_MAX_WORDS && b.size() >= 32 + count * 264) {
        const uint32_t crc = crc32(b.data() + 32, count * 264);
        put32(b, 16, crc);
    }
    return b;
}

} // namespace

extern "C" int LLVMFuzzerTestOneInput(const uint8_t *data, size_t bytes) {
    if (bytes == 0) return 0;
    Bytes in{data, bytes};
    const uint8_t mode = in.take<uint8_t>();
    std::vector<uint8_t> block;
    uint32_t count = 4, duration = 10000;
    if (mode & 1) {
        // Structured: always a well-formed FWRD header and checksum, with arbitrary times and letters.
        count = 1 + (in.take<uint8_t>() % FILM_MAX_WORDS);
        const uint32_t used = 32 + count * 264;
        block.assign(used, 0);
        memcpy(block.data(), "FWRD", 4);
        put32(block, 4, 1);
        put32(block, 8, count);
        put32(block, 12, used);
        uint32_t t = in.take<uint16_t>() % 1000;
        duration = t + 1 + (in.take<uint32_t>() % 200000);
        for (uint32_t i = 0; i < count; ++i) {
            uint32_t from = t;
            uint32_t to = from + 1 + (in.take<uint16_t>() % 3000);
            if (in.take<uint8_t>() & 1) from = t + (in.take<uint8_t>() % 500);
            t = to;
            put32(block, 32 + i * 264, from);
            put32(block, 32 + i * 264 + 4, to);
            uint8_t *text = block.data() + 32 + i * 264 + 8;
            const uint32_t n = in.take<uint8_t>() % 256;
            for (uint32_t k = 0; k < n && in.left > 0; ++k) text[k] = uint8_t(32 + (in.take<uint8_t>() % 95));
            if (n < 255) text[n] = 0;
            else if (in.take<uint8_t>() & 1) text[255] = 0;
        }
        block = sealed(block, count);
    } else {
        // Raw: mutate a valid table, sometimes with a fresh checksum so entries are reached.
        static std::vector<uint8_t> base = [] {
            std::vector<uint8_t> b(32 + 4 * 264, 0);
            memcpy(b.data(), "FWRD", 4);
            put32(b, 4, 1);
            put32(b, 8, 4);
            put32(b, 12, 32 + 4 * 264);
            for (uint32_t i = 0; i < 4; ++i) {
                put32(b, 32 + i * 264, i * 2000);
                put32(b, 32 + i * 264 + 4, i * 2000 + 1800);
                const char *s = "alpha beta gamma delta omega";
                memcpy(b.data() + 32 + i * 264 + 8, s, strlen(s));
            }
            return sealed(b, 4);
        }();
        block = base;
        while (in.left >= 5) {
            const uint32_t pos = in.take<uint32_t>() % block.size();
            const uint8_t val = in.take<uint8_t>();
            block[pos] ^= val;
        }
        if (mode & 2) block = sealed(block, 4);
    }
    const uint32_t check_count = (mode & 1) ? count : (1 + (in.take<uint8_t>() % FILM_MAX_WORDS));
    const uint32_t check_duration = (mode & 1) ? duration : (in.take<uint32_t>() % 30000);
    uint32_t check_bytes = uint32_t(block.size());
    if (!(mode & 1) && in.left >= 2) check_bytes = std::min<uint32_t>(check_bytes, in.take<uint16_t>() % (check_bytes + 1));
    if (film_check_words(block.data(), check_bytes, check_count, check_duration) != nullptr) return 0;
    const uint8_t *table = block.data();
    for (uint32_t k = 0; k < 32; ++k) {
        const uint32_t now = (k == 0) ? 0 : (in.take<uint16_t>() * 97u + k * 113u) % (check_duration + 1);
        FilmWordShown shown{};
        if (!film_words_at_ms(table, check_count, check_duration, now, font().letters(), &shown)) continue;
        LAW(shown.line_count >= 1 && shown.line_count <= FILM_WORD_LINES, "a subtitle with %u lines", shown.line_count);
        LAW(shown.part < shown.parts && shown.part_from_ms <= now && now < shown.part_to_ms, "part %u at %u not in [%u..%u)", shown.part, now, shown.part_from_ms, shown.part_to_ms);
        const size_t text_len = strnlen(shown.text, FILM_WORD_TEXT);
        LAW(text_len > 0 && text_len < FILM_WORD_TEXT, "a subtitle text of %zu bytes", text_len);
        for (uint32_t l = 0; l < shown.line_count; ++l) {
            const Line &line = shown.lines[l];
            LAW(line.length > 0 && line.start + line.length <= text_len, "a line outside its text");
            LAW(text_width(font().letters(), shown.text + line.start, line.length) <= int(FILM_WORD_WIDTH), "a line wider than %u dots", FILM_WORD_WIDTH);
        }
    }
    return 0;
}
