// Draws a room through VU1. Its batches lie in the file as VIF packets, which are completed once, when it
// is loaded; a frame is then a DMA chain that refers to the packets of the visible batches. VU1 leaves
// out triangles that cross the near plane; those are cut here and added to the chain. Parts of models
// go the same way with their own matrix and light.

#include "gsmem.h"
#include "region.h"
#include "renderer.h"
#include "report.h"
#include "system.h"
#include "turns.h"
#include "writer.h"

#include <dma.h>
#include <dma_tags.h>
#include <draw.h>
#include <gif_tags.h>
#include <graph.h>
#include <gs_gp.h>
#include <gs_privileged.h>
#include <gs_psm.h>
#include <kernel.h>
#include <malloc.h>
#include <string.h>

extern "C" uint32_t World_CodeStart[] __attribute__((section(".vudata")));
extern "C" uint32_t World_CodeEnd[] __attribute__((section(".vudata")));

namespace {

constexpr u32 MAX_TEXTURES = 640;

const RoomHeader *room;
const ModelHeader *models;
Stage stage{};
Run *runs;
uint32_t *run_memory;
// The room's, then the engine's own models', then the room's things' and the actors'.
uint64_t tex0[MAX_TEXTURES];
Body bodies[MAX_BODIES];
u32 body_count;
u32 mine_only_last; // RoomSet::mine_last
// The menus' textures (style.h). Each load lays the graphics memory out again and gives their sheet the same place.
uint64_t sheet_tex0[SHEETS];
// Memory in the processor, not in the memory bus: ACTOR_POINTS fit, and nothing else uses it.
auto *const scratchpad = reinterpret_cast<float (*)[4]>(0x70000000);
static_assert(ACTOR_POINTS * 16 <= 16 * 1024);
u32 frame_address[2], film_frame[2], depth_address;
int into; // which of the two the next picture is drawn into; it is free once the last one is seen
int room_address; // where the room's textures begin: after all others, so that a piece of the land can take another's place
int land_address; // of the new land's pictures, between the two
u32 land_blocks;
uint64_t land_tex0[LAND_TEXTURES + 1];
int map_vram_addr = -1; // >= 0 only while SHEET_MAP holds spare VRAM past room textures (law 30.2)
int title_bg_pix_addr = -1, title_bg_pal_addr = -1; // reusable 512x256 slot for SHEET_TITLE (law 47.1)

Turns turns;

// The last picture that was sent. While it is DRAWN from its chain, nothing may change that the chain refers to.
enum : u32 { SEEN, DRAWN, READY };
volatile u32 last = SEEN;
volatile u32 drawn_us, took_us; // of the last one that is drawn: how long the graphics chip took, and both together
u32 sent_at, begun_at, made_us, sum;
Pace pace;

bool pal;
int field_semaphore;
volatile u32 fields, shown_at, passed = 2;

// Always at the start of a field, however late the EE is with the next picture.
s32 on_field(s32) {
    fields = fields + 1;
    if (last == READY && fields - shown_at >= 2) {
        graph_set_framebuffer_filtered(frame_address[1 - into], SCREEN_WIDTH, GS_PSM_16, 0, 0);
        passed = fields - shown_at;
        shown_at = fields;
        last = SEEN;
    }
    iSignalSema(field_semaphore);
    ExitHandler();
    return 0;
}

constexpr u64 FINISHED = 2, ONLY_FINISHED = 0x7d00; // in the chip's status, and in the mask of what interrupts
s32 on_drawn(s32) {
    if (*GS_REG_CSR & FINISHED) {
        *GS_REG_CSR = FINISHED;
        drawn_us = (cycles() - sent_at) / EE_MHZ;
        took_us = made_us + drawn_us;
        if (last == DRAWN) last = READY;
    }
    ExitHandler();
    return 0;
}

uint32_t sum_of(const uint32_t *chain) { return chain_sum(chain, [](uint32_t at) { return reinterpret_cast<const uint32_t *>(at); }); }
const uint32_t *sent;


u32 log2_of(u32 v) { return 31 - __builtin_clz(v); }

void send(void *start, int channel) {
    dma_channel_send_chain(channel, start, 0, 0, 0);
    dma_channel_wait(channel, 0);
}

void upload_program() {
    const u32 pairs = static_cast<u32>(World_CodeEnd - World_CodeStart) / 2;
    auto *memory = static_cast<uint32_t *>(memalign(64, program_words(pairs) * 4));
    program_build(memory, World_CodeStart, pairs);
    FlushCache(0);
    send(memory, DMA_CHANNEL_VIF1);
    free(memory);
}

// Finds places for a texture and its palette. False when the memory is full. In blocks, because the library counts
// width times height, and a low, wide texture reaches farther than that: the next one would lie on it.
bool place_texture(u32 width, u32 height, int &pixels, int &palette) {
    const auto blocks = [](u32 n) { return graph_vram_allocate(64, n, GS_PSM_32, GRAPH_ALIGN_BLOCK); }; // 64 words each
    pixels = blocks(gs_blocks(width, height));
    palette = blocks(GS_PALETTE_BLOCKS);
    return pixels >= 0 && palette >= 0;
}

bool upload_one(qword_t *memory, const u8 *pixels, u32 width, u32 height, const u8 *pal, uint64_t &out) {
    const int row = width < 128 ? 128 : static_cast<int>(width);
    int pix_addr, pal_addr;
    if (!place_texture(width, height, pix_addr, pal_addr)) return false;
    qword_t *q = memory;
    q = draw_texture_transfer(q, const_cast<u8 *>(pixels), static_cast<int>(width), static_cast<int>(height), GS_PSM_8, pix_addr, row);
    q = draw_texture_transfer(q, const_cast<u8 *>(pal), 16, 16, GS_PSM_32, pal_addr, 64);
    q = draw_texture_flush(q);
    SyncDCache(memory, q);
    send(memory, DMA_CHANNEL_GIF);
    out = u64(pix_addr / 64) | u64(row / 64) << 14 | u64{GS_PSM_8} << 20 | u64{log2_of(width)} << 26 |
          u64{log2_of(height)} << 30 | u64{1} << 34 | u64(pal_addr / 64) << 37 | u64{1} << 61;
    return true;
}

bool upload_textures(const void *file, const RoomTexture *t, u32 count, uint64_t *out) {
    auto *memory = static_cast<qword_t *>(memalign(64, 1024));
    auto *bytes = const_cast<u8 *>(static_cast<const u8 *>(file));
    FlushCache(0); // the textures; their packets are too short to do it again for each
    for (u32 i = 0; i < count; ++i, ++t) {
        if (!upload_one(memory, bytes + t->index_offset, t->width, t->height, bytes + t->palette_offset, out[i])) {
            free(memory);
            return false;
        }
    }
    free(memory);
    return true;
}

// One transfer of a chain: a picture of so many bytes that lie on 16.
qword_t *transfer(qword_t *q, const void *from, u32 width, u32 height, u32 psm, u32 block, u32 row, u32 bytes) {
    DMATAG_CNT(q, 6, 0, 0, 0);
    ++q;
    PACK_GIFTAG(q, GIF_SET_TAG(4, 0, 0, 0, 0, 1), GIF_REG_AD);
    ++q;
    PACK_GIFTAG(q, GS_SET_BITBLTBUF(0, 0, 0, block, row / 64, psm), GS_REG_BITBLTBUF);
    ++q;
    PACK_GIFTAG(q, GS_SET_TRXPOS(0, 0, 0, 0, 0), GS_REG_TRXPOS);
    ++q;
    PACK_GIFTAG(q, GS_SET_TRXREG(width, height), GS_REG_TRXREG);
    ++q;
    PACK_GIFTAG(q, GS_SET_TRXDIR(0), GS_REG_TRXDIR);
    ++q;
    PACK_GIFTAG(q, GIF_SET_TAG(bytes / 16, 1, 0, 0, 2, 0), 0);
    ++q;
    DMATAG_REF(q, bytes / 16, reinterpret_cast<u32>(from) & 0x0fffffffu, 0, 0, 0);
    return q + 1;
}
constexpr u32 TRANSFER_QWORDS = 8;

constexpr u32 SHADOW_SIZE = 32;
// What stays from room to room, always at the same places: the two pictures, the depth, the menus' textures, and soft shadow tex.
void lay_out() {
    graph_vram_clear();
    for (u32 &a : frame_address) a = graph_vram_allocate(SCREEN_WIDTH, SCREEN_HEIGHT, GS_PSM_16, GRAPH_ALIGN_PAGE);
    depth_address = graph_vram_allocate(SCREEN_WIDTH, SCREEN_HEIGHT, GS_PSMZ_16, GRAPH_ALIGN_PAGE);
    int pixels, palette;
    if (sheet_tex0[SHEET]) place_texture(SHEET_WIDTH, SHEET_HEIGHT, pixels, palette);
    if (sheet_tex0[SHEET_SHADOW]) place_texture(SHADOW_SIZE, SHADOW_SIZE, pixels, palette);
    title_bg_pix_addr = -1;
    title_bg_pal_addr = -1;
    sheet_tex0[SHEET_TITLE] = 0;
    sheet_tex0[SHEET_LOGO] = 0;
}

bool upload_shadow() {
    auto *memory = static_cast<qword_t *>(memalign(64, 1024));
    auto *pixels = static_cast<u8 *>(memalign(64, SHADOW_SIZE * SHADOW_SIZE));
    auto *pal = static_cast<u8 *>(memalign(64, 256 * 4));
    if (!memory || !pixels || !pal) {
        free(memory);
        free(pixels);
        free(pal);
        return false;
    }
    memset(pal, 0, 256 * 4);
    for (u32 i = 0; i < 256; ++i) {
        const u32 sw = ((i & 8u) ^ ((i >> 1) & 8u)) ? (i ^ 0x18u) : i; // PS2 CSM1 256-colour CLUT swizzle
        pal[sw * 4 + 3] = static_cast<u8>((i * 128u + 127u) / 255u);
    }
    const float half = float(SHADOW_SIZE) * 0.5f;
    for (u32 y = 0; y < SHADOW_SIZE; ++y) {
        const float dy = (float(y) + 0.5f - half) / half;
        for (u32 x = 0; x < SHADOW_SIZE; ++x) {
            const float dx = (float(x) + 0.5f - half) / half;
            const float r2 = dx * dx + dy * dy;
            const float t = r2 >= 0.81f ? 0.0f : (1.0f - r2 / 0.81f); // 0 on border texels so repeat wrap stays clean
            pixels[y * SHADOW_SIZE + x] = static_cast<u8>(t * t * 255.0f + 0.5f);
        }
    }
    FlushCache(0);
    const bool ok = upload_one(memory, pixels, SHADOW_SIZE, SHADOW_SIZE, pal, sheet_tex0[SHEET_SHADOW]);
    free(memory);
    free(pixels);
    free(pal);
    return ok;
}

void stand_on(const Ground &g) {
    room = stage.room = g.room;
    stage.first_add = chain_first_add(room);
    stage.outdoors = true;
    stage.sky = day_find_sky(room);
    for (int i = 0; i < 3; ++i) stage.origin[i] = g.origin[i];
}

} // namespace

void renderer_start(u32 video) {
    dma_channel_initialize(DMA_CHANNEL_GIF, nullptr, 0);
    dma_channel_initialize(DMA_CHANNEL_VIF1, nullptr, 0);
    pal = video == GRAPH_MODE_PAL || (video == GRAPH_MODE_AUTO && graph_get_region() == GRAPH_MODE_PAL);
    lay_out();
    graph_set_mode(GRAPH_MODE_INTERLACED, pal ? GRAPH_MODE_PAL : GRAPH_MODE_NTSC, GRAPH_MODE_FIELD, GRAPH_ENABLE);
    graph_set_screen(0, pal ? 32 : 0, SCREEN_WIDTH, SCREEN_HEIGHT);
    graph_set_bgcolor(0, 0, 0);
    graph_set_framebuffer_filtered(frame_address[1 - into], SCREEN_WIDTH, GS_PSM_16, 0, 0); // the first is drawn into the other
    graph_enable_output();
    ee_sema_t s{};
    s.max_count = 1;
    field_semaphore = CreateSema(&s);
    AddIntcHandler(INTC_VBLANK_S, on_field, 0);
    EnableIntc(INTC_VBLANK_S);
    *GS_REG_CSR = FINISHED;
    AddIntcHandler(INTC_GS, on_drawn, 0);
    EnableIntc(INTC_GS);
    GsPutIMR(ONLY_FINISHED);
    upload_program();
}

void renderer_wait() {
    while (last == DRAWN) {}
    if (sent && report.watch && sum_of(sent) != sum) report.torn = report.torn + 1;
    sent = nullptr;
}

void renderer_seen() {
    renderer_wait();
    while (last != SEEN) WaitSema(field_semaphore);
}

void renderer_begin() {
    if (!pace.ahead) renderer_seen(); // so what is pressed now is seen in the next picture
    const u32 picture_us = pal ? 40000 : 33367;
    pace_step(pace, report.ahead_always ? picture_us : took_us, picture_us);
    begun_at = cycles();
}

bool renderer_pal() { return pal; }

RoomPicture renderer_shows() {
    renderer_wait();
    return {stage.room};
}

const char *renderer_models(ModelHeader *m) {
    models = m;
    packets_ready(m);
    runs = static_cast<Run *>(memalign(64, (m->parts + 1) * sizeof(Run)));
    run_memory = static_cast<uint32_t *>(memalign(64, runs_words(m) * 4 + 64));
    return runs && run_memory ? nullptr : "out of memory";
}

bool renderer_style(const StyleHeader *s) {
    lay_out();
    const FontHeader *font = style_font(s);
    if (!upload_textures(font, &font->texture, 1, sheet_tex0)) return false;
    // The two other palettes lie beside the picture of a thing, in the sheet's last page.
    const u64 sheet = sheet_tex0[SHEET], block = sheet & 0x3fff;
    auto *palettes = const_cast<u8 *>(reinterpret_cast<const u8 *>(s) + s->palette_offset);
    auto *memory = static_cast<qword_t *>(memalign(64, 1024));
    qword_t *q = draw_texture_transfer(memory, palettes, 16, 16, GS_PSM_32, static_cast<int>(block + FLAT_PALETTE) * 64, 64);
    q = draw_texture_transfer(q, palettes + 1024, 8, 2, GS_PSM_32, static_cast<int>(block + PICTURE_PALETTE) * 64, 64);
    q = draw_texture_flush(q);
    FlushCache(0);
    send(memory, DMA_CHANNEL_GIF);
    free(memory);
    constexpr u64 LOAD = u64{1} << 61, ALPHA = u64{1} << 34;
    sheet_tex0[SHEET_FLAT] = (sheet & ~(u64{0x3fff} << 37)) | (block + FLAT_PALETTE) << 37;
    sheet_tex0[SHEET_PICTURE] = (block + PICTURE_PAGE) | u64{2} << 14 | u64{GS_PSM_4} << 20 | u64{7} << 26 | u64{7} << 30 | ALPHA | (block + PICTURE_PALETTE) << 37 | LOAD;
    return upload_shadow();
}

bool renderer_title(const StyleHeader *style) {
    if (!style_title(style)) return false;
    renderer_wait();
    return upload_textures(style, style_title(style)->texture, 2, sheet_tex0 + SHEET_TITLE);
}

bool renderer_title_logo(const StyleHeader *style) {
    if (sheet_tex0[SHEET_LOGO]) return true;
    if (!style_title(style)) return false;
    const RoomTexture &t = style_title(style)->texture[1];
    if (t.width != 256 || t.height != 64) return false;
    renderer_wait();
    return upload_textures(style, &t, 1, sheet_tex0 + SHEET_LOGO);
}

bool renderer_title_bg_alloc() {
    if (title_bg_pix_addr >= 0 && title_bg_pal_addr >= 0) return true;
    int pix = -1, pal_addr = -1;
    if (!place_texture(512, 256, pix, pal_addr)) {
        if (pix >= 0) graph_vram_free(pix);
        else if (pal_addr >= 0) graph_vram_free(pal_addr);
        return false;
    }
    title_bg_pix_addr = pix;
    title_bg_pal_addr = pal_addr;
    return true;
}

bool renderer_title_bg_upload(const uint8_t *pixels, u32 width, u32 height, const uint8_t *palette) {
    if (!pixels || !palette) return false;
    if (!((width == 512 && height == 256) || (width == 256 && height == 256))) return false;
    if (!renderer_title_bg_alloc()) return false;
    renderer_wait();
    auto *memory = static_cast<qword_t *>(memalign(64, 1024));
    if (!memory) return false;
    const int row = static_cast<int>(width);
    FlushCache(0);
    qword_t *q = memory;
    q = draw_texture_transfer(q, const_cast<u8 *>(pixels), static_cast<int>(width), static_cast<int>(height), GS_PSM_8, title_bg_pix_addr, row);
    q = draw_texture_transfer(q, const_cast<u8 *>(palette), 16, 16, GS_PSM_32, title_bg_pal_addr, 64);
    q = draw_texture_flush(q);
    SyncDCache(memory, q);
    send(memory, DMA_CHANNEL_GIF);
    free(memory);
    sheet_tex0[SHEET_TITLE] = u64(title_bg_pix_addr / 64) | u64(row / 64) << 14 | u64{GS_PSM_8} << 20 |
                              u64{log2_of(width)} << 26 | u64{log2_of(height)} << 30 | u64{1} << 34 |
                              u64(title_bg_pal_addr / 64) << 37 | u64{1} << 61;
    return true;
}

void renderer_title_bg_clear() {
    sheet_tex0[SHEET_TITLE] = 0;
}

const char *renderer_load(const RoomSet &set) {
    renderer_wait();
    room = set.room;
    u32 first[MAX_BODIES]; // of the textures of each body
    const bool with_cast = !set.title_only;
    const u32 own = set.land ? set.land->most_textures : room->textures;
    const u32 things = own + (with_cast ? models->textures : 0);
    const u32 head_tex = things + (with_cast && set.things ? set.things->textures : 0);
    u32 textures = head_tex + (with_cast && set.head ? set.head->textures : 0);
    const u32 n_bodies = with_cast ? set.body_count : 0;
    for (u32 i = 0; i < n_bodies; ++i) {
        first[i] = textures;
        textures += set.bodies[i]->textures;
    }
    if (textures > MAX_TEXTURES) return "too many textures";
    lay_out();
    auto upload = [](const void *file, u32 offset, u32 count, u32 to) {
        return upload_textures(file, reinterpret_cast<const RoomTexture *>(static_cast<const u8 *>(file) + offset), count, tex0 + to);
    };
    bool fit = true;
    if (with_cast) {
        fit = upload(models, models->texture_offset, models->textures, own);
        if (set.things) fit = fit && upload(set.things, set.things->texture_offset, set.things->textures, things);
        if (set.head) fit = fit && upload(set.head, set.head->texture_offset, set.head->textures, head_tex);
        for (u32 i = 0; i < n_bodies; ++i) fit = fit && upload(set.bodies[i], set.bodies[i]->texture_offset, set.bodies[i]->textures, first[i]);
    }
    if (set.terrain) { // all that the sky and the map of the pages leave, and at the title its picture and the name of the game
        constexpr u32 MAP = gs_blocks(256, 128) + GS_PALETTE_BLOCKS, TITLE = gs_blocks(512, 256) + gs_blocks(256, 64) + 2 * GS_PALETTE_BLOCKS;
        const auto *t = room_table<RoomTexture>(room, room->texture_offset);
        u32 sky = 0;
        for (u32 i = 0; i < room->textures; ++i) sky += gs_blocks(t[i].width, t[i].height) + GS_PALETTE_BLOCKS;
        // Another piece of the land may have more of them, and its pictures come into the same room.
        if (set.land && sky < set.land->most_textures * MAP) sky = set.land->most_textures * MAP;
        land_address = graph_vram_allocate(64, 1, GS_PSM_32, GRAPH_ALIGN_BLOCK);
        const int left = land_address < 0 ? 0 : (GRAPH_VRAM_MAX_WORDS - land_address) / 64 - int(sky + MAP + (set.title_only ? TITLE : 0));
        if (left < 64) return "no space is left in video memory for the new land";
        land_blocks = u32(left);
        graph_vram_free(land_address);
        land_address = graph_vram_allocate(64, left, GS_PSM_32, GRAPH_ALIGN_BLOCK);
    }
    room_address = graph_vram_allocate(64, 1, GS_PSM_32, GRAPH_ALIGN_BLOCK);
    if (room_address >= 0) graph_vram_free(room_address); // sets the place of the next one
    map_vram_addr = -1;
    sheet_tex0[SHEET_MAP] = 0;
    fit = fit && room_address >= 0 && upload(room, room->texture_offset, room->textures, 0);
    if (!fit) return "textures do not fit in video memory";

    static const char *const FULL = "the room does not fit in memory";
    if (!set.land) packets_ready(set.room, 0, room->batches);
    stage = {room, chain_first_add(room), tex0, depth_address, {}};
    if (with_cast) {
        runs_build(run_memory, runs, models, tex0 + own);
        stage.models = {models, runs, own};
    }
    if (set.land) stand_on(set.ground);
    if (set.terrain) {
        stage.land = set.terrain, stage.land_tex0 = land_tex0, stage.with_land = true;
        if (set.terrain->batch_count) renderer_land(*set.terrain, *set.store);
    }
    if (with_cast && set.things) {
        ModelHeader *m = set.things;
        auto *list = static_cast<Run *>(region_take((m->parts + 1) * sizeof(Run)));
        auto *memory = static_cast<uint32_t *>(region_take(runs_words(m) * 4));
        if (!list || !memory) return FULL;
        packets_ready(m);
        runs_build(memory, list, m, tex0 + things);
        stage.things = {m, list, things};
    }
    if (with_cast && set.head) {
        ModelHeader *m = set.head;
        auto *list = static_cast<Run *>(region_take((m->parts + 1) * sizeof(Run)));
        auto *memory = static_cast<uint32_t *>(region_take(runs_words(m) * 4));
        if (!list || !memory) return FULL;
        packets_ready(m);
        runs_build(memory, list, m, tex0 + head_tex);
        stage.head = {m, list, head_tex};
    }
    body_count = n_bodies;
    for (u32 i = 0; i < body_count; ++i) {
        const ActorHeader *file = set.bodies[i];
        auto *memory = static_cast<uint32_t *>(region_take(body_words(file) * 4));
        if (!memory) return FULL;
        bodies[i] = body_build(memory, file, first[i]);
    }
    stage.points = scratchpad;
    stage.pictures = sheet_tex0;
    stage.picture_count = SHEETS;
    const RoomLoad most = set.land ? RoomLoad{set.land->most_batches, set.land->most_changes} : room_load(room);
    mine_only_last = body_count > set.mine_last && set.actors > 1 ? set.mine_last : 0;
    if (!turns_make(turns, stage, bodies, body_count, with_cast ? set.actors : 0, most, [](uint32_t bytes) { return region_take(bytes); }, mine_only_last)) return FULL;
    begun_at = cycles();
    shown_at = fields;
    return nullptr;
}

void renderer_exchange(const Ground &g) {
    renderer_wait();
    stand_on(g);
    graph_vram_free(room_address);
    map_vram_addr = -1;
    sheet_tex0[SHEET_MAP] = 0;
    upload_textures(room, room_table<RoomTexture>(room, room->texture_offset), room->textures, tex0); // renderer_fits said that they fit
}

u32 renderer_land_room() { return land_blocks; }

u32 renderer_land(const LandTable &t, const Pool &store) {
    constexpr u32 AT_ONCE = 32; // pictures with their palettes
    alignas(64) static qword_t chain[AT_ONCE * 2 * TRANSFER_QWORDS + 8];
    alignas(64) static u32 white[8 + 16]; // 8 x 8 of 4 bits, all of colour 0; and its palette
    for (u32 i = 0; i < 8; ++i) white[i] = 0;
    for (u32 i = 8; i < 24; ++i) white[i] = 0x80808080u;
    FlushCache(0);
    const u32 begin = u32(land_address) / 64;
    u32 at = begin, n = 0;
    qword_t *q = chain;
    const auto go = [&] {
        q = draw_texture_flush(q);
        SyncDCache(chain, q);
        send(chain, DMA_CHANNEL_GIF);
        q = chain, n = 0;
    };
    const auto put = [&](const void *palette, const void *pixels, u32 width, u32 height, bool four) {
        const u32 blocks = four ? gs_blocks4(width, height) : gs_blocks(width, height), row = width < 128 ? 128 : width, pal = at + blocks;
        q = transfer(q, pixels, width, height, four ? GS_PSM_4 : GS_PSM_8, at, row, four ? width * height / 2 : width * height);
        q = four ? transfer(q, palette, 8, 2, GS_PSM_32, pal, 64, 64) : transfer(q, palette, 16, 16, GS_PSM_32, pal, 64, 1024);
        const uint64_t tex = u64(at) | u64(row / 64) << 14 | u64(four ? GS_PSM_4 : GS_PSM_8) << 20 | u64{log2_of(width)} << 26 | u64{log2_of(height)} << 30 |
                             u64{1} << 34 | u64(pal) << 37 | u64{1} << 61;
        at = pal + (four ? 1 : GS_PALETTE_BLOCKS);
        if (++n == AT_ONCE) go();
        return tex;
    };
    land_tex0[LAND_TEXTURES] = put(white + 8, white, 8, 8, true);
    for (u32 i = 0; i < t.texture_count; ++i) {
        const u8 *const p = pool_find(store, t.textures[i]);
        const bool card = p && p[0] == 'C';
        u16 side[2] = {};
        if (p) memcpy(side, p + 8, 4);
        const bool four = card || (p && p[12] == 4);
        if (!p || at + terrain_blocks(p) > begin + land_blocks) {
            land_tex0[i] = land_tex0[LAND_TEXTURES];
            continue;
        }
        const u8 *const palette = p + (card ? 32 : 16); // a card's was moved to where a chip can read it (terrain_ready)
        land_tex0[i] = put(palette, palette + (four ? 64 : 1024), side[0], side[1], four);
    }
    if (n) go();
    return (at - begin) / 4;
}

bool renderer_fits(const RoomHeader *r) {
    const auto *t = room_table<RoomTexture>(r, r->texture_offset);
    u32 blocks = 0;
    for (u32 i = 0; i < r->textures; ++i) blocks += gs_blocks(t[i].width, t[i].height) + GS_PALETTE_BLOCKS;
    return static_cast<u32>(room_address) + blocks * (GS_BLOCK / 4) <= GRAPH_VRAM_MAX_WORDS;
}

void renderer_dress(u32 who, const ActorHeader *file) {
    if (who >= stage.cast_count || turns.wears[who]->file == file) return;
    const u32 most = who + 1 < stage.cast_count ? body_count - mine_only_last : body_count;
    for (u32 i = 0; i < most; ++i)
        if (bodies[i].file == file) turns.wears[who] = bodies + i;
}

u32 renderer_texture_kib() {
    u32 bytes = 0;
    const auto *t = room_table<RoomTexture>(room, room->texture_offset);
    for (u32 i = 0; i < room->textures; ++i) bytes += (gs_blocks(t[i].width, t[i].height) + GS_PALETTE_BLOCKS) * GS_BLOCK;
    return bytes / 1024;
}

u32 renderer_draw(const Scene &scene, FrameStats &stats) {
    stats = {};
    const u32 start = cycles();
    const uint32_t *chain = turns_build(turns, stage, scene, frame_address[into], stats);
    FlushCache(0);
    const u32 built = cycles();
    stats.build_us = (built - start) / EE_MHZ;

    renderer_seen();
    made_us = (built - begun_at) / EE_MHZ; // until here it was that of the last one
    stats.draw_us = drawn_us;
    if (pace.ahead) report.ahead_count = report.ahead_count + 1;
    if (report.watch) sum = sum_of(chain);
    sent = chain;
    into ^= 1;
    last = DRAWN;
    sent_at = cycles();
    dma_channel_wait(DMA_CHANNEL_VIF1, 0); // the end of the last chain comes a moment after its picture
    dma_channel_send_chain(DMA_CHANNEL_VIF1, const_cast<uint32_t *>(chain), 0, 0, 0);
    return passed;
}

int renderer_film_vram(u32 width, u32 height) {
    renderer_wait();
    lay_out();
    // 640x448 PSM_32 takes 4,480 blocks (< 5,376 blocks where sheet_tex0 begins), keeping font sheets intact.
    film_frame[0] = 0;
    const int f1 = graph_vram_allocate(UI_WIDTH, SCREEN_HEIGHT, GS_PSM_32, GRAPH_ALIGN_PAGE);
    if (f1 < 0) return -1;
    film_frame[1] = static_cast<u32>(f1);
    const int tex = graph_vram_allocate(static_cast<int>(width), static_cast<int>(height), GS_PSM_32, GRAPH_ALIGN_PAGE);
    if (tex < 0) return -1;
    into = 0;
    graph_set_screen(0, pal ? 32 : 0, UI_WIDTH, SCREEN_HEIGHT);
    return tex;
}

void renderer_film_show(const void *xfer_chain, const void *draw_pkt, u32 draw_qwc, const Quads &overlay, uint32_t *scratch) {
    renderer_seen();
    Writer w(scratch);
    w.open();
    w.registers(15, VIF_FLUSHA);
    w.reg(PRMODECONT, 1);
    w.reg(FRAME_1, film_frame[into] / 2048 | u64{UI_WIDTH / 64} << 16 | u64{GS_PSM_32} << 24);
    w.reg(ZBUF_1, depth_address / 2048 | u64{GS_PSMZ_16} << 24 | u64{1} << 32);
    w.reg(XYOFFSET_1, u64{(2048 - SCREEN_WIDTH / 2) << 4} | u64{(2048 - SCREEN_HEIGHT / 2) << 4} << 32);
    w.reg(SCISSOR_1, u64{UI_WIDTH - 1} << 16 | u64{SCREEN_HEIGHT - 1} << 48);
    w.reg(COLCLAMP, 1);
    w.reg(DTHE, 0);
    w.reg(CLAMP_1, 1 | 1 << 2);
    w.reg(TEX1_1, 0);
    w.reg(TEST_1, TEST_ALWAYS);
    w.reg(ALPHA_1, ALPHA_OVER);
    w.reg(PRIM, 6);
    w.reg(RGBAQ, 0x80000000u);
    w.reg(XYZ2, screen_at(0, 0));
    w.reg(XYZ2, screen_at(UI_WIDTH, SCREEN_HEIGHT));
    w.close();
    w.end();
    FlushCache(0);
    dma_channel_send_chain(DMA_CHANNEL_VIF1, scratch, 0, 0, 0);
    dma_channel_wait(DMA_CHANNEL_VIF1, 0);
    if (xfer_chain) {
        dma_channel_send_chain(DMA_CHANNEL_GIF, const_cast<void *>(xfer_chain), 0, 0, 0);
        dma_channel_wait(DMA_CHANNEL_GIF, 0);
    }
    if (draw_pkt && draw_qwc) {
        dma_channel_send_normal(DMA_CHANNEL_GIF, const_cast<void *>(draw_pkt), draw_qwc, 0, 0);
        dma_channel_wait(DMA_CHANNEL_GIF, 0);
    }
    if (overlay.count > 0) {
        Writer ow(scratch);
        FrameStats dummy{};
        quads_write(ow, overlay, sheet_tex0, SHEETS, dummy, true);
        ow.end();
        FlushCache(0);
        dma_channel_send_chain(DMA_CHANNEL_VIF1, scratch, 0, 0, 0);
        dma_channel_wait(DMA_CHANNEL_VIF1, 0);
    }
    const u32 min_fields = (fields - shown_at >= 3) ? 1u : 2u;
    while (fields - shown_at < min_fields) WaitSema(field_semaphore);
    const bool catch_up = (fields - shown_at == 3);
    graph_set_framebuffer_filtered(film_frame[into], UI_WIDTH, GS_PSM_32, 0, 0);
    shown_at = catch_up ? shown_at + 2 : fields;
    into ^= 1;
}

void renderer_film_done() {
    renderer_wait();
    lay_out();
    into = 0;
    graph_set_screen(0, pal ? 32 : 0, SCREEN_WIDTH, SCREEN_HEIGHT);
    graph_set_framebuffer_filtered(frame_address[1 - into], SCREEN_WIDTH, GS_PSM_16, 0, 0);
    last = SEEN;
    shown_at = fields;
}

bool renderer_page_free() { return last == SEEN; }
u32 renderer_next_frame() { return frame_address[into]; }
void renderer_reset_vram() { lay_out(); }
uint64_t renderer_sheet_tex0() { return sheet_tex0[SHEET]; }

bool renderer_upload_page(const uint8_t *pixels, u32 width, u32 height, const uint8_t *palette, uint64_t *out_tex0) {
    auto *memory = static_cast<qword_t *>(memalign(64, 1024));
    if (!memory) return false;
    FlushCache(0);
    const bool ok = upload_one(memory, pixels, width, height, palette, *out_tex0);
    free(memory);
    return ok;
}

void renderer_send_flat(const uint32_t *chain) {
    sent = nullptr;
    into ^= 1;
    last = DRAWN;
    sent_at = cycles();
    dma_channel_wait(DMA_CHANNEL_VIF1, 0);
    dma_channel_send_chain(DMA_CHANNEL_VIF1, const_cast<uint32_t *>(chain), 0, 0, 0);
}

bool renderer_map_upload(const uint8_t *texels_4bit, u32 width, u32 height, const uint8_t *pal16_rgba, uint8_t *strip) {
    renderer_map_free();
    if (!texels_4bit || !pal16_rgba || !strip) return false;
    if (width < 16 || width > 256 || height < 16 || height > 128 || (width & (width - 1)) || (height & (height - 1))) return false;
    const int row = width < 128 ? 128 : static_cast<int>(width);
    int pix_addr = -1, pal_addr = -1;
    if (!place_texture(width, height, pix_addr, pal_addr)) {
        if (pix_addr >= 0) graph_vram_free(pix_addr);
        else if (pal_addr >= 0) graph_vram_free(pal_addr);
        return false;
    }
    renderer_wait();
    alignas(64) u8 pal[1024];
    memset(pal, 0, sizeof pal);
    for (u32 i = 0; i < 16; ++i) {
        const u32 slot = (i & 8) ? (i ^ 0x18u) : i; // linear 0..15 -> GS CSM1 0..7, 16..23
        memcpy(pal + slot * 4, pal16_rgba + i * 4, 4);
    }
    alignas(64) qword_t pkt[32];
    qword_t *pq = draw_texture_transfer(pkt, pal, 16, 16, GS_PSM_32, pal_addr, 64);
    (void)draw_texture_flush(pq);
    FlushCache(0);
    send(pkt, DMA_CHANNEL_GIF);

    const u32 qwc = (width * 8u) / 16u;
    for (u32 y = 0; y < height; y += 8) {
        const u32 base = (y * width) >> 1;
        for (u32 i = 0; i < width * 8u; ++i) {
            const u8 b = texels_4bit[base + (i >> 1)];
            strip[i] = (i & 1) ? (b >> 4) : (b & 15);
        }
        qword_t *q = pkt;
        DMATAG_CNT(q, 6, 0, 0, 0);
        ++q;
        PACK_GIFTAG(q, GIF_SET_TAG(4, 0, 0, 0, 0, 1), GIF_REG_AD);
        ++q;
        PACK_GIFTAG(q, GS_SET_BITBLTBUF(0, 0, 0, pix_addr / 64, row / 64, GS_PSM_8), GS_REG_BITBLTBUF);
        ++q;
        PACK_GIFTAG(q, GS_SET_TRXPOS(0, 0, 0, y, 0), GS_REG_TRXPOS);
        ++q;
        PACK_GIFTAG(q, GS_SET_TRXREG(width, 8), GS_REG_TRXREG);
        ++q;
        PACK_GIFTAG(q, GS_SET_TRXDIR(0), GS_REG_TRXDIR);
        ++q;
        PACK_GIFTAG(q, GIF_SET_TAG(qwc, 1, 0, 0, 2, 0), 0);
        ++q;
        DMATAG_REF(q, qwc, reinterpret_cast<u32>(strip) & 0x0fffffffu, 0, 0, 0);
        ++q;
        DMATAG_END(q, 0, 0, 0, 0);
        ++q;
        FlushCache(0);
        send(pkt, DMA_CHANNEL_GIF);
    }
    qword_t *fq = draw_texture_flush(pkt);
    SyncDCache(pkt, fq);
    send(pkt, DMA_CHANNEL_GIF);

    map_vram_addr = pix_addr;
    sheet_tex0[SHEET_MAP] = u64(pix_addr / 64) | u64(row / 64) << 14 | u64{GS_PSM_8} << 20 | u64{log2_of(width)} << 26 |
                            u64{log2_of(height)} << 30 | u64{1} << 34 | u64(pal_addr / 64) << 37 | u64{1} << 61;
    return true;
}

void renderer_map_free() {
    if (map_vram_addr < 0) return;
    renderer_wait();
    graph_vram_free(map_vram_addr);
    map_vram_addr = -1;
    sheet_tex0[SHEET_MAP] = 0;
}
