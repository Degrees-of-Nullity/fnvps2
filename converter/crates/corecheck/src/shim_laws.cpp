// For tests/laws.rs. Builds the engine's chains and draws them with a small model of VIF1 and of
// runtime/vu1/world.vsm (which tools/test_world_vsm.py checks), and gives names to what laws are about.
#include "writer.h"
#include "haze.h"
#include "turns.h"
#include "chain.h"
#include "glow.h"
#include "gsmem.h"
#include "loose.h"
#include "ray.h"
#include "ball.h"
extern thread_local uint32_t ray_room_tri_tests;

#include <algorithm>
#include <cstddef>
#include <math.h>
#include <string.h>
#include <xmmintrin.h>

#include <map>
#include <type_traits>
#include <vector>

namespace {

// Sums as the console does them: rounded towards zero, denormals are zero. Infinities and the
// console's last-bit errors in products are not modelled.
struct Rounding {
    unsigned before = _mm_getcsr();
    explicit Rounding(bool console) { if (console) _mm_setcsr(before | 0x6000 | 0x8040); }
    ~Rounding() { _mm_setcsr(before); }
    Rounding(const Rounding &) = delete;
    Rounding &operator=(const Rounding &) = delete;
};

struct Drawn {
    float at[3][3]; // pixels from the middle, right and down; depth 0 to 65535
    uint8_t color[3][4];
    float uv[3][2];
    int32_t cut;    // 1: its vertices are in the chain, 0: a packet that was made before
    uint32_t texture; // what TEX0 held: its number and 1
};
// A quad of the menus as the GS gets it: dots from the picture's upper left corner, texels times 16.
struct Flat {
    int32_t box[4], texels[4];
    uint32_t color, texture; // texture 0: only the colour
};
struct Use {
    uint32_t words, bound, cut_batches, skipped, drawn, called;
    FrameStats stats;
    uint32_t haze_programs[5]; // white, blended, people, packed, packed blended
    uint32_t fogcol_count, fogcol[4];
    uint32_t haze_splits, haze_constants;
    uint32_t haze_q4w, haze_q5w, haze_q6[4], haze_tag[8];
};

struct Machine {
    union Quad { float f[4]; uint32_t u[4]; } memory[1024];
    uint32_t base = VU_BASE, offset = VU_OFFSET, tops = VU_BASE, second = 0;
    Drawn *out;
    int count = 0, most, cut = 0;
    std::vector<Flat> flats;
    uint32_t changes = 0; // of texture, after the last triangle
    uint32_t texture = 0;
    uint32_t picture = 0, page = 0; // quadwords of texels that are still to come, and where they go
    bool sent = false, flushed = false;
    int32_t row[4] = {};
    bool adds = false; // the row, to what is unpacked
    bool row_used = false; // whole numbers have come for the next program
    uint32_t pend_num = 0, pend_imm = 0, pend_have = 0, pend_need = 0, pend_data[8] = {};
    Use &use;
    const char *problem = nullptr;

    Machine(Drawn *o, int m, Use &s) : out(o), most(m), use(s) { memset(memory, 0, sizeof memory); }

    void fail(const char *what) { if (!problem) problem = what; }

    // What the GS adds to a dot before it cuts the colour to 5 bits: each number from -4 to 3 twice in 4 x 4 dots, so that nothing is lost on average.
    static bool even(uint64_t matrix) {
        int of[8] = {};
        for (int i = 0; i < 16; ++i) ++of[matrix >> (4 * i) & 7];
        return std::all_of(of, of + 8, [](int n) { return n == 2; });
    }
    uint64_t matrix = 0;
    bool dithers = false;

    // What is the light on people is of no interest to other programs.
    void program(uint32_t start) {
        const Quad *const cc = memory;
        use.haze_q4w = cc[4].u[3], use.haze_q5w = cc[5].u[3];
        for (int k = 0; k < 4; ++k) use.haze_q6[k] = cc[6].u[k];
        for (int k = 0; k < 4; ++k) use.haze_tag[k] = cc[500].u[k], use.haze_tag[4 + k] = cc[501].u[k];
        const bool people = start == PEOPLE_PROGRAM || start == PEOPLE_HAZE_PROGRAM;
        const bool packed = start == PACKED_PROGRAM || start == PACKED_HAZE_PROGRAM || start == PACKED_BLEND_HAZE_PROGRAM;
        const uint32_t top = tops, in = top + packed;
        if (!dithers || !even(matrix)) fail("weak light is cut to stripes of colours");
        if (packed != row_used) return fail("numbers for another program");
        row_used = false;
        if (!flats.empty()) fail("a triangle over the menus");
        changes = 0;
        second ^= 1;
        tops = base + (second ? offset : 0);
        const Quad *c = memory;
        const uint32_t n = memory[top].u[0] & 0x7fff;
        if (n == 0 || n % 3 != 0 || n > BATCH_VERTICES) return fail("vertices in a batch");
        if (top + 219 + n * 3 > 1024) return fail("VU memory");
        const float step = packed ? memory[top + 1].f[3] : 1.0f, whole = packed ? memory[top + 1].f[2] : 1.0f;
        if (adds) fail("the VIF still adds");
        bool skip[3] = {};
        Drawn d{};
        for (uint32_t i = 0; i < n; ++i) {
            Quad p = memory[in + 1 + i], t = memory[in + 73 + i];
            const Quad &k = memory[in + 145 + i];
            if (packed) for (int j = 0; j < 3; ++j) p.f[j] = float(int32_t(p.u[j])) * step, t.f[j] = float(int32_t(t.u[j]));
            float v[4];
            for (int j = 0; j < 4; ++j) v[j] = c[0].f[j] * p.f[0] + c[1].f[j] * p.f[1] + c[2].f[j] * p.f[2] + c[3].f[j];
            const float w = fabsf(v[3]), q = 1.0f / v[3];
            const uint32_t corner = i % 3;
            skip[corner] = false;
            for (int j = 0; j < 3; ++j) skip[corner] = skip[corner] || v[j] > w || v[j] < -w;
            for (int j = 0; j < 2; ++j) d.uv[corner][j] = t.f[j] / whole;
            for (int j = 0; j < 4; ++j) {
                const float shade = float(int(k.u[j])) * (people && j < 3 ? c[7].f[j] * p.f[3] : c[7].f[j]);
                if (!(shade >= 0.0f && shade < 256.0f)) fail("a colour does not fit in a byte");
                d.color[corner][j] = uint8_t(int(shade));
            }
            if (corner == 2 && (skip[0] || skip[1] || skip[2])) {
                ++use.skipped;
                continue;
            }
            if (skip[corner]) continue;
            for (int j = 0; j < 3; ++j) {
                const float s = c[5].f[j] + v[j] * q * c[4].f[j];
                const int fixed = s > -0.0625f && s < 4096.0f ? int(s * 16.0f) : -1; // also for what is no number
                if (fixed < 0 || fixed > 65535) fail("a coordinate does not fit in 16 bits");
                d.at[corner][j] = j < 2 ? float(fixed) / 16.0f - 2048.0f : float(fixed);
            }
            if (corner != 2) continue;
            ++use.drawn;
            d.cut = cut;
            d.texture = texture;
            if (count < most) out[count++] = d;
            else fail("more triangles than the test has room for");
        }
    }

    // Registers for the GS, each behind its tag: one by one with their numbers, or a list of quads.
    void gif(const uint32_t *p, const uint32_t *end) {
        for (bool last = false; !last && !problem;) {
            if (p + 4 > end) return fail("GS registers and their count differ");
            const uint32_t loops = p[0] & 0x7fff, kind = p[1] >> 26 & 3, each = p[1] >> 28;
            const uint32_t names[2] = {p[2], p[3]};
            last = p[0] >> 15 & 1;
            p += 4;
            if (kind == 0 && each == 1 && names[0] == 0xe) {
                if (p + loops * 4 > end) return fail("GS registers run past their tag");
                for (uint32_t i = 0; i < loops; ++i, p += 4) {
                    if (p[2] == 0x44) matrix = p[0] | uint64_t(p[1]) << 32;
                    if (p[2] == 0x45) dithers = p[0];
                    if (p[2] == 0x3d) {
                        if (use.fogcol_count < 4) use.fogcol[use.fogcol_count] = p[0] & 0xffffff;
                        ++use.fogcol_count;
                    }
                    if (p[2] == BITBLTBUF && (p[0] || p[1] >> 16 != (0x1400 | 2))) return fail("a picture in another form");
                    if (p[2] == BITBLTBUF) page = p[1] & 0x3fff;
                    if (p[2] == TRXPOS && (p[0] || p[1])) return fail("a picture beside its place");
                    if (p[2] == TRXREG && (p[0] != PICTURE_WIDTH || p[1] != PICTURE_HEIGHT)) return fail("a picture of another size");
                    if (p[2] == TEXFLUSH) flushed = true;
                    if (p[2] != 6 || p[3] != 0) continue;
                    if ((p[0] >> 20 & 63) == 2) return fail("unexpected stale overlay picture");
                    else texture = p[0], ++changes;
                }
            } else if (kind == 1 && each == 6 && names[0] == 0x535310) {
                if (p + loops * 12 > end) return fail("GS registers run past their tag");
                for (uint32_t i = 0; i < loops; ++i, p += 12) {
                    const bool textured = p[0] >> 4 & 1;
                    if ((p[0] & ~0x110u) != (6 | 1 << 6) || bool(p[0] >> 8 & 1) != textured) return fail("not a blended quad");
                    const int x = 2048 - SCREEN_WIDTH / 2, y = 2048 - SCREEN_HEIGHT / 2;
                    auto low = [](uint32_t v) { return int(v & 0xffff); };
                    auto high = [](uint32_t v) { return int(v >> 16); };
                    for (int k : {6, 10}) if (p[k] & 0x000f000f) return fail("a quad between two dots");
                    flats.push_back({{low(p[6]) / 16 - x, high(p[6]) / 16 - y, low(p[10]) / 16 - x, high(p[10]) / 16 - y},
                                     {low(p[4]), high(p[4]), low(p[8]), high(p[8])}, p[2], textured ? texture : 0});
                }
            } else if (kind == 2 && loops == PICTURE_BYTES / 16 && page && last && p == end) {
                if (sent || !flats.empty()) return fail("a picture over one that is in use");
                picture = loops;
            } else {
                return fail("unknown GIF tag");
            }
        }
        if (p != end) fail("GS registers and their count differ");
    }

    // One run of VIF codes: what one DMA tag transfers.
    void codes(const uint32_t *p, uint32_t words) {
        const uint32_t *end = p + words;
        while ((p < end || pend_have < pend_need) && !problem) {
            if (pend_have < pend_need) {
                while (p < end && pend_have < pend_need) pend_data[pend_have++] = *p++;
                if (pend_have < pend_need) return;
                uint32_t at = (pend_imm & 0x3ff) + (pend_imm & 0x8000 ? tops : 0);
                if (pend_num == 0 || pend_need != pend_num * 4 || at + pend_num > 1024) return fail("a batch runs past its end");
                for (uint32_t i = 0; i < pend_num; ++i, ++at) {
                    uint32_t w[4] = {};
                    for (uint32_t k = 0; k < 4; ++k) w[k] = pend_data[i * 4 + k];
                    for (uint32_t k = 0; k < 4; ++k) memory[at].u[k] = w[k];
                }
                pend_need = pend_have = 0;
                continue;
            }
            if (p == end) break;
            const uint32_t code = *p++, command = code >> 24 & 0x7f, num = code >> 16 & 0xff, immediate = code & 0xffff;
            if (command == 0x00 || command == 0x01 || command == 0x10 || command == 0x11 || command == 0x13) continue;
            if (command == 0x14) {
                if (immediate && immediate != PEOPLE_PROGRAM && immediate != PACKED_PROGRAM && immediate != HAZE_PROGRAM && immediate != HAZE_BLEND_PROGRAM &&
                    immediate != PEOPLE_HAZE_PROGRAM && immediate != PACKED_HAZE_PROGRAM && immediate != PACKED_BLEND_HAZE_PROGRAM)
                    return fail("no program begins there");
                if (immediate == HAZE_PROGRAM) ++use.haze_programs[0];
                else if (immediate == HAZE_BLEND_PROGRAM) ++use.haze_programs[1];
                else if (immediate == PEOPLE_HAZE_PROGRAM) ++use.haze_programs[2];
                else if (immediate == PACKED_HAZE_PROGRAM) ++use.haze_programs[3];
                else if (immediate == PACKED_BLEND_HAZE_PROGRAM) ++use.haze_programs[4];
                program(immediate);
                continue;
            }
            if (command == 0x50) {
                if (immediate > PICTURE_BYTES / 16 && (end - p) % 4 == 0 && p + (immediate - PICTURE_BYTES / 16) * 4 == end) {
                    gif(p, end);
                    if (!picture) fail("GS registers run past their tag");
                    return;
                }
                if (immediate == 0 || (end - p) % 4 != 0 || p + immediate * 4 > end) return fail("GS registers run past their tag");
                gif(p, p + immediate * 4);
                p += immediate * 4;
                continue;
            }
            if (command == 0x05) {
                if (immediate > 1) return fail("a mode that nobody uses");
                adds = immediate;
                continue;
            }
            if (command == 0x30) {
                if (p + 4 > end) return fail("a batch runs past its end");
                memcpy(row, p, 16);
                p += 4;
                continue;
            }
            if (command == V3_16 || command == V2_16) {
                const uint32_t each = command == V3_16 ? 3 : 2, length = (num * each + 1) / 2;
                const auto *from = reinterpret_cast<const int16_t *>(p);
                if (num == 0 || immediate & UNSIGNED || !(immediate & FROM_TOP) || p + length > end) return fail("a batch runs past its end");
                if (adds != (each == 3)) return fail("the row is added to the wrong numbers");
                for (uint32_t i = 0, at = tops + (immediate & 0x3ff); i < num; ++i, ++at) {
                    if (at >= 1024) return fail("a batch runs past its end");
                    for (uint32_t k = 0; k < 4; ++k) memory[at].u[k] = k < each ? uint32_t(int32_t(*from++)) + (adds ? uint32_t(row[k]) : 0) : 0x7f7fffff;
                }
                row_used = true;
                p += length;
                continue;
            }
            const uint32_t fields = command == 0x6c || command == 0x6e ? 4 : command == 0x68 ? 3 : command == 0x64 ? 2 : 0;
            if (fields == 0 || num == 0 || adds) return fail("unknown VIF code");
            if (command == 0x6c && num == 2 && immediate == HAZE_TAG_QWORD) ++use.haze_constants;
            const bool bytes = command == 0x6e;
            const uint32_t need = num * (bytes ? 1u : fields);
            if (!bytes && need > uint32_t(end - p)) {
                pend_num = num, pend_imm = immediate, pend_need = need, pend_have = 0;
                while (p < end) pend_data[pend_have++] = *p++;
                continue;
            }
            uint32_t at = (immediate & 0x3ff) + (immediate & 0x8000 ? tops : 0);
            for (uint32_t i = 0; i < num; ++i, ++at) {
                if (at >= 1024 || p + (bytes ? 1 : fields) > end) return fail("a batch runs past its end");
                for (uint32_t k = 0; k < 4; ++k) memory[at].u[k] = bytes ? p[0] >> 8 * k & 0xff : k < fields ? p[k] : 0x7f7fffff;
                p += bytes ? 1 : fields;
            }
        }
    }
};

struct Memory {
    uint32_t *at;
    explicit Memory(size_t words) : at(static_cast<uint32_t *>(_mm_malloc(words * 4 + 64, 64))) {}
    ~Memory() { _mm_free(at); }
    Memory(const Memory &) = delete;
    Memory &operator=(const Memory &) = delete;
};

// Memory set aside for something that must not write a word more: known ones follow it.
struct Exact : Memory {
    uint32_t words;
    explicit Exact(uint32_t n) : Memory(n + 16), words(n) { for (uint32_t i = 0; i < 16; ++i) at[n + i] = 0xabadcafe; }
    bool kept() const { for (uint32_t i = 0; i < 16; ++i) if (at[words + i] != 0xabadcafe) return false; return true; }
};

// How long a file is that has passed its check: its packets are the last in it.
template <class Header> uint32_t file_bytes(const Header *file) {
    const auto *b = reinterpret_cast<const RoomBatch *>(reinterpret_cast<const uint8_t *>(file) + file->batch_offset);
    return file->batches ? b[file->batches - 1].packet + packet_qwords(b[file->batches - 1].count) * 16 : file->packet_offset;
}

// Chains hold the lower halves of addresses only. ASan's heap has places whose lower halves are the same: such memory is given back.
Exact *apart(uint32_t words, const std::vector<Exact *> &others) {
    std::vector<Exact *> wrong;
    const auto low = [](const Exact *e) { return uint32_t(reinterpret_cast<uintptr_t>(e->at)); };
    const auto meets = [&](const Exact *a) {
        for (const Exact *b : others) if (low(a) - low(b) < b->words * 4 + 64 || low(b) - low(a) < a->words * 4 + 64) return true;
        return false;
    };
    Exact *e = new Exact(words);
    for (; meets(e); e = new Exact(words)) wrong.push_back(e);
    for (Exact *w : wrong) delete w;
    return e;
}

} // namespace

struct LawFiles {
    const RoomHeader *room;
    const ModelHeader *models, *things; // things: may be null
    const ActorHeader *cast[MAX_ACTORS];
    uint32_t cast_count;
    float origin[3];
    const uint32_t *hidden; // loose things that are taken out of the room's picture
    uint32_t hidden_count;
};

extern "C" {

uint32_t law_scene_size() { return sizeof(Scene); }

// Draws a scene. Returns the number of triangles that reach the GS, or -1 with a message.
// `room_for` words are set aside for the chain, so that one that is too long does no harm. Every texture's TEX0 is its
// number and 1; those of the menus' textures begin at 1001.
int law_draw(const LawFiles *files, const Scene *scene, bool console, bool called, size_t room_for, Drawn *out, int most, Flat *flat, uint32_t *flat_count, uint32_t *flat_changes, Use *use, const char **problem) {
    const Rounding rounding(console);
    *use = {};
    std::map<uint32_t, uint32_t> packets; // where each lies, and how long it is
    std::map<uint32_t, const uint32_t *> chains;
    std::vector<Exact *> memory;
    auto take = [&](uint32_t words) { memory.push_back(apart(words, memory)); return memory.back()->at; };
    auto low = [](const void *p) { return uint32_t(reinterpret_cast<uintptr_t>(p)); };
    static uint64_t tex0[4096], pictures[32];
    for (uint32_t i = 0; i < 4096; ++i) tex0[i] = i + 1;
    for (uint32_t i = 0; i < 32; ++i) pictures[i] = i + 1001;

    // The engine writes into files, and tests share them: so each is a copy, in memory that ends where the file does.
    const auto copy = [&](const auto *file) {
        const uint32_t words = file_bytes(file) / 4;
        auto *own = reinterpret_cast<std::remove_const_t<std::remove_pointer_t<decltype(file)>> *>(take(words));
        memcpy(static_cast<void *>(own), file, words * 4);
        return own;
    };
    const auto known = [&](const void *file, const RoomBatch *b, uint32_t count) {
        for (uint32_t i = 0; i < count; ++i) packets[low(batch_packet(file, b[i]).data)] = batch_packet(file, b[i]).qwords;
    };
    RoomHeader *const room = copy(files->room);
    for (uint32_t i = 0; i < room->batches; i += 7) packets_ready(room, i, i + 7);
    known(room, room_table<RoomBatch>(room, room->batch_offset), room->batches);
    std::vector<Run> runs[2];
    uint32_t textures = room->textures;
    ModelSet sets[2];
    if (files->hidden_count) {
        const RoomPicture picture{room};
        const LooseList list = loose_list(room);
        for (uint32_t i = 0; i < list.count; ++i) {
            // Every one is hidden first, so that putting back is seen too.
            loose_show(picture, list.things[i], false);
            if (loose_shown(picture, list.things[i])) { *problem = "it is hidden and shown"; return -1; }
            bool hidden = false;
            for (uint32_t k = 0; k < files->hidden_count; ++k) hidden |= files->hidden[k] == list.things[i].id;
            loose_show(picture, list.things[i], !hidden);
        }
    }
    for (int i = 0; i < 2; ++i) {
        if (!(i ? files->things : files->models)) continue;
        ModelHeader *const m = copy(i ? files->things : files->models);
        packets_ready(m);
        known(m, model_table<RoomBatch>(m, m->batch_offset), m->batches);
        runs[i].resize(m->parts + 1);
        runs_build(take(runs_words(m)), runs[i].data(), m, tex0 + textures);
        for (uint32_t k = 0; k < m->parts; ++k) if (runs[i][k].chain) chains[low(runs[i][k].chain)] = runs[i][k].chain;
        sets[i] = {m, called ? runs[i].data() : nullptr, textures};
        textures += m->textures;
    }
    Body bodies[MAX_ACTORS];
    Cast cast[MAX_ACTORS];
    uint32_t file_count = 0;
    for (uint32_t i = 0; i < files->cast_count; ++i) {
        const ActorHeader *a = files->cast[i];
        const auto *b = actor_table<ActorBatch>(a, a->batch_offset);
        uint32_t k = 0;
        while (k < file_count && bodies[k].file != a) ++k;
        if (k == file_count) {
            bodies[file_count++] = body_build(take(body_words(a)), a, textures);
            const uint32_t *still = bodies[k].still;
            for (uint32_t n = 0; n < a->batches; ++n) {
                packets[low(still)] = actor_still_qwords(b[n].count);
                still += actor_still_qwords(b[n].count) * 4;
            }
            textures += a->textures;
        }
        cast[i] = cast_build(take(cast_words(a)), bodies[k], tex0);
        if (called && cast[i].chain) chains[low(cast[i].chain)] = cast[i].chain;
        else cast[i].chain = nullptr;
        const uint32_t *moving = cast[i].moving;
        for (uint32_t n = 0; n < a->batches; ++n) {
            packets[low(moving)] = actor_moving_qwords(b[n].count);
            moving += actor_moving_qwords(b[n].count) * 4;
        }
    }
    Memory points(ACTOR_POINTS * 4); // of this call: tests run side by side
    uint32_t *const sever_moving = take(SEVER_MOVING_WORDS);
    Stage stage{room, chain_first_add(room), tex0, 0, sets[0], sets[1]};
    stage.outdoors = scene->haze_active;
    stage.sky = day_find_sky(room);
    stage.cast = cast;
    stage.cast_count = files->cast_count;
    stage.points = reinterpret_cast<float (*)[4]>(points.at);
    stage.sever_moving = sever_moving;
    stage.pictures = pictures;
    stage.picture_count = 32;
    memcpy(stage.origin, files->origin, 12);
    if (scene->has_sever && scene->sever.who < files->cast_count && scene->sever.part >= 1u && scene->sever.part <= ACTOR_BATCH_MAX_PART) {
        const ActorHeader *a = files->cast[scene->sever.who];
        const auto *b = actor_table<ActorBatch>(a, a->batch_offset);
        uint32_t used_b = 0, used_c = 0, *dst = sever_moving;
        for (int pass = 0; pass < 2; ++pass) {
            for (uint32_t i = 0; i < a->batches; ++i) {
                const uint32_t part = b[i].zero & ACTOR_BATCH_PART_MASK;
                const bool is_tcap = (b[i].zero & ACTOR_BATCH_TORSO_CAP) != 0;
                const bool is_pcap = (b[i].zero & ACTOR_BATCH_PIECE_CAP) != 0;
                const bool match = part == scene->sever.part && (pass == 0 ? (!is_tcap && !is_pcap) : is_pcap);
                if (match && used_b < SEVER_BATCHES_MAX && used_c + b[i].count <= SEVER_CORNERS_MAX) {
                    packets[low(dst)] = actor_moving_qwords(b[i].count);
                    dst += actor_moving_qwords(b[i].count) * 4;
                    used_c += b[i].count;
                    ++used_b;
                }
            }
        }
    }

    Memory chain(room_for);
    const uint32_t *end = chain_build(chain.at, stage, *scene, 0, use->stats);
    use->words = uint32_t(end - chain.at);
    use->bound = chain_words(stage);

    Machine *m = new Machine(out, most, *use);
    for (const Exact *e : memory) if (!e->kept()) m->fail("something is longer than what is set aside");
    const uint32_t *back = nullptr;
    for (const uint32_t *p = chain.at; !m->problem;) {
        const uint32_t id = p[0] >> 28, count = p[0] & 0xffff;
        if (id == 7) {
            if (p + 4 != end) m->fail("words after the end");
            break;
        }
        if (id == 1) {
            m->cut = 1;
            const uint32_t before = m->second;
            m->codes(p + 4, count * 4);
            use->cut_batches += m->second != before;
            p += 4 + count * 4;
        } else if (id == 3) {
            const auto d = packets.find(p[1]);
            m->cut = 0;
            if (m->picture) {
                if (p[1] != low(scene->quads.picture) || p[1] % 16 || count != m->picture || m->page != (pictures[0] & 0x3fff) + PICTURE_PAGE) m->fail("other texels than those of the picture");
                m->picture = 0, m->sent = true, m->flushed = false;
            } else if (d == packets.end() || count == 0 || count > d->second) m->fail("a reference to nothing");
            else {
                if (count < d->second) ++use->haze_splits;
                const uint32_t *data = nullptr;
                for (const Exact *e : memory) if (p[1] - low(e->at) < e->words * 4) data = e->at + (p[1] - low(e->at)) / 4;
                if (data) m->codes(data, count * 4);
                else m->fail("a reference outside all packets");
            }
            p += 4;
        } else if (id == 5) {
            const auto to = chains.find(p[1]);
            if (to == chains.end() || back || count) m->fail("a call to nothing");
            else {
                back = p + 4;
                ++use->called;
                p = to->second;
            }
        } else if (id == 6) {
            if (!back || count) m->fail("a return without a call");
            p = back;
            back = nullptr;
        } else {
            m->fail("unknown DMA tag");
        }
    }
    if (m->pend_have != m->pend_need) m->fail("the VIF ends in the middle of an unpack");
    if (m->sent != (scene->quads.picture != nullptr) || (m->sent && !m->flushed)) m->fail("the picture of a thing was not sent");
    const int count = m->problem ? -1 : m->count;
    *problem = m->problem;
    *flat_count = uint32_t(m->flats.size());
    *flat_changes = m->changes;
    for (size_t i = 0; i < m->flats.size() && i < MAX_QUADS; ++i) flat[i] = m->flats[i];
    delete m;
    for (Exact *e : memory) delete e;
    return count;
}

// Pictures one after the other, each made while the last one may still be drawn. `wears`: for each of them, which of the cast's files everybody is drawn
// as. What the last one is drawn from must not change, and each must be as if it were the only one. How many orders were compared; 0 with a message.
uint32_t law_turns(const LawFiles *files, const Scene *scenes, const uint32_t (*wears)[MAX_ACTORS], uint32_t count, const char **problem) {
    struct Block { uint32_t low, words; const uint32_t *at; };
    static thread_local std::vector<Block> blocks;
    static thread_local std::vector<Exact *> memory;
    const auto take = [](uint32_t bytes) -> void * {
        memory.push_back(apart(bytes / 4, memory));
        blocks.push_back({uint32_t(reinterpret_cast<uintptr_t>(memory.back()->at)), bytes / 4, memory.back()->at});
        return memory.back()->at;
    };
    const auto find = [](uint32_t address) -> const uint32_t * {
        for (const Block &b : blocks) if (address - b.low < b.words * 4) return b.at + (address - b.low) / 4;
        return nullptr;
    };
    // The orders themselves: what is sent, without where it lies.
    const auto orders = [&](const uint32_t *p) {
        std::vector<uint32_t> all;
        for (const uint32_t *back = nullptr;;) {
            const uint32_t id = p[0] >> 28 & 7, words = (p[0] & 0xffff) * 4, *from = id == 3 ? find(p[1]) : p + 4;
            for (uint32_t i = 0; i < words; ++i) all.push_back(from[i]);
            if (id == 7) return all;
            if (id == 5) back = p + 4 + words, p = find(p[1]);
            else if (id == 6) p = back;
            else p += 4 + (id == 3 ? 0 : words);
        }
    };
    static uint64_t tex0[4096];
    for (uint32_t i = 0; i < 4096; ++i) tex0[i] = i + 1;
    const auto copy = [&](const auto *file) {
        auto *own = static_cast<std::remove_const_t<std::remove_pointer_t<decltype(file)>> *>(take(file_bytes(file)));
        memcpy(static_cast<void *>(own), file, file_bytes(file));
        return own;
    };
    RoomHeader *const room = copy(files->room);
    ModelHeader *const models = copy(files->models);
    packets_ready(room, 0, room->batches);
    packets_ready(models);
    Memory points(ACTOR_POINTS * 4);
    Stage stage{room, chain_first_add(room), tex0, 0, {models, nullptr, room->textures}};
    stage.points = reinterpret_cast<float (*)[4]>(points.at);
    Body bodies[MAX_ACTORS];
    uint32_t textures = room->textures + models->textures;
    for (uint32_t i = 0; i < files->cast_count; ++i) {
        bodies[i] = body_build(static_cast<uint32_t *>(take(body_words(files->cast[i]) * 4)), files->cast[i], textures);
        textures += files->cast[i]->textures;
    }
    Stage alone = stage;
    Turns turns;
    *problem = turns_make(turns, stage, bodies, files->cast_count, MAX_ACTORS, room_load(room), take) ? nullptr : "no memory";
    const uint32_t *last = nullptr;
    uint32_t sum = 0, compared = 0;
    for (uint32_t i = 0; i < count && !*problem; ++i) {
        FrameStats stats{}, same{};
        for (uint32_t k = 0; k < stage.cast_count; ++k) turns.wears[k] = bodies + wears[i][k];
        const uint32_t *chain = turns_build(turns, stage, scenes[i], i * 8192, stats);
        if (last && chain_sum(last, find) != sum) *problem = "what the last picture is drawn from has changed";
        last = chain, sum = chain_sum(chain, find);
        Cast cast[MAX_ACTORS];
        for (uint32_t k = 0; k < stage.cast_count; ++k) cast[k] = cast_build(static_cast<uint32_t *>(take(cast_words(bodies[wears[i][k]].file) * 4)), bodies[wears[i][k]], tex0);
        alone.cast = cast, alone.cast_count = stage.cast_count;
        auto *own_chain = static_cast<uint32_t *>(take(chain_words(alone) * 4));
        chain_build(own_chain, alone, scenes[i], i * 8192, same);
        const auto a = orders(chain), c = orders(own_chain);
        compared += uint32_t(a.size());
        if (a != c) *problem = "a picture is not as if it were the only one";
    }
    for (Exact *e : memory) {
        if (!e->kept()) *problem = "something is longer than what is set aside";
        delete e;
    }
    memory.clear(), blocks.clear();
    return *problem ? 0 : compared;
}

uint32_t law_turns_mine_last_bytes(const LawFiles *files, bool mine_last, uint32_t *out_npc_bytes, uint32_t *out_last_bytes) {
    static thread_local std::vector<Exact *> memory;
    static thread_local std::vector<uint32_t> sizes;
    const auto take = [](uint32_t bytes) -> void * {
        sizes.push_back(bytes);
        memory.push_back(new Exact(bytes / 4 + 4));
        return memory.back()->at;
    };
    const auto copy = [&](const auto *file) {
        auto *own = static_cast<std::remove_const_t<std::remove_pointer_t<decltype(file)>> *>(take(file_bytes(file)));
        memcpy(static_cast<void *>(own), file, file_bytes(file));
        return own;
    };
    RoomHeader *const room = copy(files->room);
    ModelHeader *const models = copy(files->models);
    packets_ready(room, 0, room->batches);
    packets_ready(models);
    static uint64_t tex0[4096];
    for (uint32_t i = 0; i < 4096; ++i) tex0[i] = i + 1;
    Stage stage{room, chain_first_add(room), tex0, 0, {models, nullptr, room->textures}};
    Body bodies[MAX_ACTORS];
    uint32_t textures = room->textures + models->textures;
    for (uint32_t i = 0; i < files->cast_count; ++i) {
        bodies[i] = body_build(static_cast<uint32_t *>(take(body_words(files->cast[i]) * 4)), files->cast[i], textures);
        textures += files->cast[i]->textures;
    }
    sizes.clear();
    Turns turns;
    const bool ok = turns_make(turns, stage, bodies, files->cast_count, MAX_ACTORS, room_load(room), take, mine_last);
    uint32_t total = 0;
    for (uint32_t s : sizes) total += s;
    if (out_npc_bytes) *out_npc_bytes = sizes.size() > 0 ? sizes[0] : 0;
    if (out_last_bytes) *out_last_bytes = sizes.size() >= MAX_ACTORS ? sizes[MAX_ACTORS - 1] : 0;
    for (Exact *e : memory) delete e;
    memory.clear(), sizes.clear();
    return ok ? total : 0;
}

bool law_turns_make_edge(const LawFiles *files, uint32_t actors, uint32_t mine_last, int fail_at) {
    static thread_local std::vector<Exact *> memory;
    static thread_local int call_index, fail_index;
    const auto take = [](uint32_t bytes) -> void * {
        if (fail_index >= 0 && call_index++ == fail_index) return nullptr;
        memory.push_back(new Exact(bytes / 4 + 4));
        return memory.back()->at;
    };
    const auto copy = [&](const auto *file) {
        auto *own = static_cast<std::remove_const_t<std::remove_pointer_t<decltype(file)>> *>(take(file_bytes(file)));
        memcpy(static_cast<void *>(own), file, file_bytes(file));
        return own;
    };
    fail_index = -1;
    RoomHeader *const room = copy(files->room);
    ModelHeader *const models = copy(files->models);
    packets_ready(room, 0, room->batches);
    packets_ready(models);
    static uint64_t tex0[4096];
    for (uint32_t i = 0; i < 4096; ++i) tex0[i] = i + 1;
    Stage stage{room, chain_first_add(room), tex0, 0, {models, nullptr, room->textures}};
    Body bodies[MAX_ACTORS];
    uint32_t textures = room->textures + models->textures;
    for (uint32_t i = 0; i < files->cast_count; ++i) {
        bodies[i] = body_build(static_cast<uint32_t *>(take(body_words(files->cast[i]) * 4)), files->cast[i], textures);
        textures += files->cast[i]->textures;
    }
    call_index = 0;
    fail_index = fail_at;
    Turns turns;
    const bool ok = turns_make(turns, stage, bodies, files->cast_count, actors, room_load(room), take, mine_last);
    for (Exact *e : memory) delete e;
    memory.clear();
    return ok;
}

// Makes pictures of which each takes so long to be made and to be drawn, as renderer.cpp does it, for a console with this many microseconds a field. Returns
// how many were late; `ahead`: how many were made while the last one was drawn; `delay`: the longest from reading the controller to the picture.
uint32_t law_pace(const uint32_t *make_us, const uint32_t *draw_us, uint32_t count, uint32_t field_us, uint32_t *ahead, uint32_t *delay) {
    Pace pace{};
    uint64_t now = 0, seen = 0, drawn = 0; // `seen`: when the last picture is; before that the next one cannot be sent
    uint32_t late = 0;
    *ahead = *delay = 0;
    for (uint32_t i = 0; i < count; ++i) {
        if (!pace.ahead && now < seen) now = seen;
        const uint32_t known = drawn <= now ? i : i - 1; // so many pictures are drawn
        *ahead += pace_step(pace, known ? make_us[known - 1] + draw_us[known - 1] : 0, 2 * field_us);
        const uint64_t begun = now;
        now += make_us[i];
        if (now < seen) now = seen;
        drawn = now + draw_us[i];
        const uint64_t field = (drawn + field_us - 1) / field_us * field_us, next = field > seen + 2 * field_us ? field : seen + 2 * field_us;
        if (i && next > seen + 2 * field_us) ++late;
        seen = next;
        if (seen - begun > *delay) *delay = uint32_t(seen - begun);
    }
    return late;
}

// 18.4: a file that has passed its check gets its orders, and nothing has changed that the check has looked at or that is a number of a corner.
bool law_ready(const void *file, uint32_t size, bool models) {
    Memory own((size + 3) / 4 + 4);
    auto *const d = reinterpret_cast<uint8_t *>(own.at);
    memcpy(d, file, size);
    memset(d + size, 0x5a, 8);
    RoomHeader *const r = reinterpret_cast<RoomHeader *>(d);
    ModelHeader *const m = reinterpret_cast<ModelHeader *>(d);
    if (models) packets_ready(m);
    else packets_ready(r, 0, r->batches);
    for (uint32_t i = 0; i < 8; ++i) if (d[size + i] != 0x5a) return false;
    if (memcmp(d, file, models ? m->packet_offset : r->packet_offset)) return false;
    const auto *b = reinterpret_cast<const RoomBatch *>(d + (models ? m->batch_offset : r->batch_offset));
    for (uint32_t i = 0; i < (models ? m->batches : r->batches); ++i) {
        const uint32_t *now = packet_of(d, b[i]), *was = packet_of(file, b[i]), n = b[i].count;
        if (memcmp(now + PACKET_PLACES, was + PACKET_PLACES, n * 6) || memcmp(now + packet_uv(n), was + packet_uv(n), n * 4) || memcmp(now + packet_colors(n), was + packet_colors(n), n * 4)) return false;
    }
    return !(models ? things_check(m, size) : room_check(r, size));
}

// Packets of every size: written within themselves only, whatever was there before, and their corners not touched.
bool law_packets_fit() {
    for (uint32_t n = 3; n <= BATCH_VERTICES; n += 3)
        for (const uint32_t before : {0u, 0xffffffffu, 0x14000000u, 0x50000100u}) {
            const uint32_t words = packet_qwords(n) * 4;
            Memory q(words + 8);
            for (uint32_t i = 0; i < words + 8; ++i) q.at[i] = before;
            RoomBatch b{0, 16, n, 256.0f, {-3, -2, -1}, 0.25f, {5, 6, 7}, 0};
            packet_ready(q.at, b, false);
            Use use{};
            Drawn drawn[BATCH_VERTICES / 3];
            Machine m(drawn, BATCH_VERTICES / 3, use);
            m.dithers = true, m.matrix = 0x7654321076543210; // what a picture begins with
            uint32_t kept = 0;
            for (uint32_t i = 0; i < words; ++i) kept += q.at[4 + i] == before;
            for (uint32_t i = 0; i < 4; ++i) if (q.at[i] != before || q.at[4 + words + i] != before) return false;
            if (kept < (3 * n + 1) / 2 + 2 * n) return false;
            for (uint32_t i = 0; i < n; ++i) q.at[4 + packet_colors(n) + i] = 0; // no colour that is too bright
            m.memory[3].f[3] = 1.0f; // a matrix that puts everything into the middle
            m.codes(q.at + 4, words);
            if (m.problem || m.count + int(use.skipped) != int(n / 3)) return false;
        }
    return true;
}

// How a point lies to the safe planes on the EE, and x, y, depth and distance on VU1.
void law_point(const Camera *c, const float *p, bool console, float *planes, float *vu) {
    const Rounding rounding(console);
    const View v = view_of(*c);
    Plane safe[CLIP_PLANES];
    view_safe(v, c->eye, safe);
    for (int i = 0; i < CLIP_PLANES; ++i) planes[i] = safe[i].d + safe[i].n[0] * p[0] + safe[i].n[1] * p[1] + safe[i].n[2] * p[2];
    float m[4][4];
    view_matrix(view_look(v, c->eye, nullptr), m);
    for (int j = 0; j < 4; ++j) vu[j] = m[0][j] * p[0] + m[1][j] * p[1] + m[2][j] * p[2] + m[3][j];
}
uint32_t law_camera_size() { return sizeof(Camera); }
uint32_t law_camera_closer_offset() { return static_cast<uint32_t>(offsetof(Camera, closer)); }
uint32_t law_frame_size() { return sizeof(Frame); }
uint32_t law_use_size() { return sizeof(Use); }
bool law_misses(const Camera *c, const Frame *f, float reach) {
    Plane screen[CLIP_PLANES];
    view_screen(view_of(*c), c->eye, screen);
    return view_misses(screen, *f, reach);
}
bool law_holds(const Camera *c, const Frame *f, float reach) {
    Plane safe[CLIP_PLANES];
    view_safe(view_of(*c), c->eye, safe);
    return view_holds(safe, *f, reach);
}
void law_held(float kick, float reloading, float down, Frame *out) {
    static Combat c{};
    c.kick = kick, c.reloading = reloading, c.down = down;
    pose_held(c, *out);
}
void law_place(Player *p, const RoomHeader *room) { player_place(*p, room); }
void law_move(Player *p, const RoomHeader *room, const Wish *wish, float dt, bool console) {
    const Rounding rounding(console);
    player_move(*p, room, *wish, dt);
}

// How many words the chain that brings a program to VU1 may take, and the chain.
uint32_t law_program(uint32_t *at, const uint32_t *code, uint32_t pairs) {
    if (at) program_build(at, code, pairs);
    return program_words(pairs);
}
Nav *law_nav(const RoomHeader *room) {
    Nav *n = new Nav{};
    nav_build(*n, room);
    return n;
}
void law_nav_end(Nav *n) { delete n; }
void law_nav_goal(Nav *n, const float *goal) { nav_goal(*n, goal); }
bool law_nav_way(const Nav *n, const float *at, float *dir) { return nav_way(*n, at, dir); }
int law_nav_cell(const Nav *n, const float *at) { return nav_cell(*n, at); }
void law_nav_centre(const Nav *n, int cell, float *out) { nav_centre(*n, cell, out); }
void law_nav_size(const Nav *n, int *size, float *cell) { size[0] = n->across, size[1] = n->down, size[2] = n->reached, *cell = n->cell; }
void law_nav_cells(const Nav *n, uint8_t *links, uint8_t *known, uint16_t *distance) {
    const size_t cells = size_t(n->across) * size_t(n->down);
    memcpy(links, n->links, cells);
    memcpy(known, n->known, cells);
    memcpy(distance, n->distance, cells * 2);
}

bool law_ray(const RoomHeader *room, const float *from, const float *dir, float reach, bool console, RayHit *hit) {
    const Rounding rounding(console);
    return ray_room(room, from, dir, reach, *hit);
}
uint32_t law_ray_counted(const RoomHeader *room, const float *from, const float *dir, float reach, bool console, RayHit *hit, bool *found) {
    const Rounding rounding(console);
    ray_room_tri_tests = 0;
    *found = ray_room(room, from, dir, reach, *hit);
    return ray_room_tri_tests;
}
float law_ball(const RoomHeader *room, const float *from, const float *dir, float reach, float radius, bool console) {
    const Rounding rounding(console);
    return ball_room(room, from, dir, reach, radius);
}
float law_ball_box(const Frame *f, const float *low, const float *high, const float *from, const float *dir, float reach, float radius, bool console) {
    const Rounding rounding(console);
    return ball_box(*f, low, high, from, dir, reach, radius);
}
// How far the corners of the near plane are from the eye, and how large the camera's ball is.
void law_near(float *out) {
    const View v = view_of({});
    const float x = SCREEN_WIDTH / 2 / v.scale_x, y = SCREEN_HEIGHT / 2 / v.scale_y;
    out[0] = VIEW_NEAR * sqrtf(1 + x * x + y * y), out[1] = BALL_NEAR;
}
// How bright each point of an actor is, as it goes to VU1.
void law_actor_light(const ActorHeader *a, const Joint *pose, const float *feet, float yaw, const Lit *lit, float (*points)[4], bool console) {
    const Rounding r(console);
    Bone bones[ACTOR_BONES];
    actor_bones(a, pose, actor_place(feet, yaw), bones);
    actor_points(a, bones, points);
    actor_light(a, bones, *lit, points);
}
// The same with one number of the bones picked out.
void law_actor_pick(const ActorHeader *a, const Joint *pose, const float *feet, float yaw, const Lit *lit, const uint8_t *numbers, uint8_t number, float (*points)[4], bool console) {
    law_actor_light(a, pose, feet, yaw, lit, points, console);
    const Rounding r(console);
    actor_pick(a, numbers, number, points);
}
void law_glow(const RoomHeader *room, const float *at, Lit *lit, bool console) {
    const Rounding r(console);
    Glow g;
    glow_open(g, room);
    light(g, at, *lit);
}

// A fight that a test steers, and what the laws about it look at.
struct LawFight {
    const RoomHeader *room;
    Nav nav;
    Combat c;
};
struct LawState {
    float health, down, between, lowest, highest; // of the figures that stand
    int32_t rounds, wave, standing, aiming, forming, broken, puffs, pellets, next_puff, finite;
};
LawFight *law_fight(const RoomHeader *room, int count, uint32_t random) {
    LawFight *f = new LawFight{};
    f->room = room;
    f->c.random = random;
    nav_build(f->nav, room);
    combat_start(f->c, room, f->nav, count);
    return f;
}
void law_fight_end(LawFight *f) { delete f; }
void law_fight_step(LawFight *f, const Wish *wish, bool fire, bool reload, bool bot, float dt, bool console) {
    const Rounding rounding(console);
    const Orders o = bot ? combat_bot(f->c, f->room, f->nav) : Orders{*wish, fire, reload};
    combat_step(f->c, f->room, f->nav, o, dt);
}
void law_fight_state(const LawFight *f, LawState *s) {
    const Combat &c = f->c;
    *s = {c.health, c.down, c.between, 1e30f, -1e30f, c.rounds, c.wave, combat_standing(c), 0, 0, c.broken, 0, 0, c.next_puff, 1};
    for (int i = 0; i < c.count; i++) {
        const Fighter &g = c.fighters[i];
        s->aiming += g.doing == Doing::AIMING;
        s->forming += g.doing == Doing::FORMING;
        if (g.doing == Doing::HUNTING || g.doing == Doing::AIMING || g.doing == Doing::FORMING) {
            s->lowest = fminf(s->lowest, g.health);
            s->highest = fmaxf(s->highest, g.health);
        }
        Frame pose[LIMBS];
        pose_fighter(g, pose);
        for (const Frame &p : pose) for (int k = 0; k < 3; k++) {
            // No axis is longer than one: view_misses and the depth of the view rely on it.
            const float *a = p.axis[k];
            if (!(a[0] * a[0] + a[1] * a[1] + a[2] * a[2] < 1.0001f && fabsf(p.at[k]) < 1e6f)) s->finite = 0;
        }
    }
    for (const Puff &p : c.puffs) s->puffs += p.life > 0.0f;
    for (const Pellet &p : c.pellets) s->pellets += p.life > 0.0f;
}
uint32_t core_gs_blocks(uint32_t width, uint32_t height) { return gs_blocks(width, height); }
uint32_t core_gs_palette_blocks() { return GS_PALETTE_BLOCKS; }
uint32_t core_gs_block_bytes() { return GS_BLOCK; }
}
