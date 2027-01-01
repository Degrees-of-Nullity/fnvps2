// What the fuzz targets share. libFuzzer calls LLVMFuzzerTestOneInput with bytes that it makes up; whatever the engine does with them must
// neither touch memory that is not its own nor break a law. The files to begin from are written by converter/crates/playcheck/examples/seeds.rs.
#pragma once
#include "playing.h"

#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include <string>
#include <vector>

#include <sanitizer/asan_interface.h>

struct PlayingState { // as in shim_play.cpp
    float feet[3], yaw, pitch;
    int32_t room, place, aim, page, loads, people, missing, helped, lost, faults, errand, failed, seat, things, actors, quads, heard, solids, triggers, hour;
    float open;
    float eye[3], look[3];
    int32_t led, behind;
    float far, head[3];
    int32_t role;
    float body_yaw;
    int32_t exchanges, late, kept, waiting;
    int32_t map, waits;
};
extern "C" {
Playing *playing_new(const void *story, const void *const *rooms, const void *const *casts, int files, const void *const *looks, const uint32_t *look_sizes, int looks_count, const void *errands, int count, uint32_t size);
void playing_free(Playing *p);
void playing_land(Playing *p, const void *file, int room, int slow);
void playing_acts(Playing *p, const void *acts);
void playing_mouth(Playing *p, float loud);
const char *playing_step(Playing *p, const Input *in, const void *font, float seconds);
void playing_state(const Playing *p, PlayingState *s);
void playing_take(Playing *p, const void *from);
void playing_card_put(Playing *p, int card, int file, const uint8_t *from, uint32_t bytes);
const char *cast_check(const void *file, uint32_t size);
const char *land_wrong(const void *file, uint32_t size);
}

constexpr float PICTURE = 1.0f / 29.97f;

#define LAW(holds, ...) \
    do { \
        if (!(holds)) { \
            fprintf(stderr, "BROKEN LAW: " __VA_ARGS__); \
            fprintf(stderr, " (%s:%d)\n", __FILE__, __LINE__); \
            abort(); \
        } \
    } while (0)

// Memory as a file lies in: on 64 bytes, and not a byte behind it may be touched.
class Block {
    uint8_t *all, *start;

public:
    uint32_t size;
    explicit Block(uint32_t bytes) : all(static_cast<uint8_t *>(calloc(bytes + 192, 1))), start(all + (64 - reinterpret_cast<uintptr_t>(all) % 64)), size(bytes) {
        ASAN_POISON_MEMORY_REGION(start + size, 64);
    }
    Block(const uint8_t *from, uint32_t bytes) : Block(bytes) {
        if (bytes) memcpy(start, from, bytes);
    }
    ~Block() {
        ASAN_UNPOISON_MEMORY_REGION(start + size, 64);
        free(all);
    }
    Block(const Block &) = delete;
    Block &operator=(const Block &) = delete;
    uint8_t *at() const { return start; }
    template <class T> const T *as() const { return reinterpret_cast<const T *>(start); }
};

// The input, from the front; zeros when it is used up.
struct Bytes {
    const uint8_t *at;
    size_t left;
    template <class T> T take() {
        T v{};
        const size_t n = left < sizeof v ? left : sizeof v;
        if (n) memcpy(&v, at, n);
        at += n, left -= n;
        return v;
    }
};

inline std::vector<uint8_t> file_of(const char *name) {
    const char *folder = getenv("FUZZ_FILES");
    const std::string path = std::string(folder ? folder : "build/fuzz/files") + "/" + name;
    FILE *f = fopen(path.c_str(), "rb");
    if (!f) {
        fprintf(stderr, "%s is not there: use fuzz/run.py\n", path.c_str());
        exit(3);
    }
    std::vector<uint8_t> out;
    uint8_t part[4096];
    while (const size_t n = fread(part, 1, sizeof part, f)) out.insert(out.end(), part, part + n);
    fclose(f);
    return out;
}

// Damages a file as the rest of the input says: 8 bytes for each place, so that inputs stay small and hold nothing of the file.
inline std::vector<uint8_t> damaged(std::vector<uint8_t> file, Bytes &in) {
    while (in.left >= 8 && !file.empty()) {
        const uint32_t word = in.take<uint32_t>(), value = in.take<uint32_t>(), what = word >> 24;
        const uint32_t size = uint32_t(file.size()), at = (word & 0xffffff) % (what & 0x80 && size > 512 ? 512 : size); // heads matter most
        const auto put = [&](uint32_t to, uint32_t v, uint32_t bytes) {
            if (to + bytes <= size) memcpy(file.data() + to, &v, bytes);
        };
        uint32_t old = 0;
        switch (what & 7) {
        case 0: put(at, value, 1); break;
        case 1: put(at & ~1u, value, 2); break;
        case 2: case 3: put(at & ~3u, value, 4); break;
        case 4: // a little more or less
            if ((at & ~3u) + 4 <= size) memcpy(&old, file.data() + (at & ~3u), 4);
            put(at & ~3u, old + uint32_t(int32_t(int8_t(value))), 4);
            break;
        case 5: file[at] ^= uint8_t(1u << (value & 7)); break;
        case 6: // a piece from elsewhere
            for (uint32_t i = 0, n = 1 + (value >> 24) % 64, from = (value & 0xffffff) % size; i < n && at + i < size && from + i < size; ++i) file[at + i] = file[from + i];
            break;
        case 7: file.resize(at); break;
        }
    }
    return file;
}

inline Block *block_of(const char *name) {
    const auto f = file_of(name);
    return new Block(f.data(), uint32_t(f.size()));
}

// Which files a game is played with.
struct Set {
    const void *story, *rooms[2], *casts[2], *looks[1], *font, *land = nullptr, *acts = nullptr;
    uint32_t look_sizes[1]{};
    uint32_t bytes = 0; // of the story, and of what lies behind it
    Playing *game(const play::Errand *list, int count) const {
        Playing *p = playing_new(story, rooms, casts, land ? 1 : 2, looks, look_sizes, 1, list, count, bytes);
        if (land) playing_land(p, land, 1, 1);
        if (acts) playing_acts(p, acts);
        return p;
    }
};
inline Set kilnlight() {
    static Block *const files[] = {block_of("STORY.DAT"), block_of("ROOM00.DAT"), block_of("ROOM01.DAT"), block_of("CAST00.DAT"), block_of("CAST01.DAT"), block_of("ME00.DAT"), block_of("STYLE.DAT")};
    return {files[0]->at(), {files[1]->at(), files[2]->at()}, {files[3]->at(), files[4]->at()}, {files[5]->at()}, files[6]->at(), nullptr, nullptr, {files[5]->size}, files[0]->size};
}
