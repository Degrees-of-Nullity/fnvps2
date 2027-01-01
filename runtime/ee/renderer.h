#pragma once
#include "chain.h"
#include "land.h"
#include "loose.h"
#include "style.h"
#include <tamtypes.h>

// video: 0 as the console, 1 NTSC, 2 PAL.
void renderer_start(u32 video);
bool renderer_pal();
// Must stay in memory. Before the first room.
const char *renderer_models(ModelHeader *models);
// The sheet of the menus' letters and its palettes: loaded once, before the first room, and there ever after. The file's own sheet is not
// needed afterwards. False: there is no space.
bool renderer_style(const StyleHeader *style);
// The title's two pictures, into what the room leaves of the graphics memory. They are gone with the next room. False: there is no space, or
// the style has none.
bool renderer_title(const StyleHeader *style);
// Only the title's name picture (256x64) into SHEET_LOGO. Idempotent until the next lay_out().
bool renderer_title_logo(const StyleHeader *style);
// One reusable 512x256 8-bit + 256-colour palette slot for SHEET_TITLE (shared by TITLES.DAT and save pictures).
bool renderer_title_bg_alloc();
bool renderer_title_bg_upload(const uint8_t *pixels, u32 width, u32 height, const uint8_t *palette);
void renderer_title_bg_clear();
constexpr u32 MAX_BODIES = 48; // forty of a cast, six of UNDER.DAT; the last two: the player, and the player's arms before the own eyes
// A piece of the land, its packets ready, counted from `origin`.
struct Ground {
    const RoomHeader *room;
    const float *origin;
};
// What is loaded together. All of it stays in memory until the next load.
struct RoomSet {
    RoomHeader *room;    // its packets are made ready here, but for a piece of the land
    ModelHeader *things; // models that come with the room, the same; null: none
    ModelHeader *head = nullptr; // optional player headgear (1 or 2 parts, 1 shared 32x32 texture)
    const ActorHeader *bodies[MAX_BODIES]; // the files of everybody who may come
    u32 body_count;
    u32 actors; // how many of them are seen at once, up to MAX_ACTORS
    u32 mine_last = 0; // so many bodies at the end are only ever dressed into slot actors - 1
    const LandHeader *land = nullptr; // outdoors: the room is `ground`, and any piece of this land may take its place
    Ground ground = {};
    LandTable *terrain = nullptr; // the new land, and where its units are; then the room is only its frame
    const Pool *store = nullptr;
    bool title_only = false; // title screen: upload room textures only, skip models/things/head/bodies (law 47.1)
};
// Returns a message when it cannot be used.
const char *renderer_load(const RoomSet &set);
// Between two pictures: draws another piece from now on. Its textures take the place of the last one's; everything else stays.
void renderer_exchange(const Ground &ground);
// Puts the pictures of the place that the table was made for where those of the last one were. Not while a picture is being drawn. Returns how many
// KiB they take; those that do not fit are white.
u32 renderer_land(const LandTable &t, const Pool &store);
u32 renderer_land_room(); // blocks for all of them
// Whether the textures of a piece fit beside everything else that is loaded.
bool renderer_fits(const RoomHeader *room);
// From now on actor `who` of a scene is drawn from this file, one of the set's. Not while a picture is being drawn.
void renderer_dress(u32 who, const ActorHeader *file);
// The room or piece that is drawn from now on, to take loose things out of it. Not while a picture is being drawn.
RoomPicture renderer_shows();
u32 renderer_texture_kib();
// Before anything changes that a picture is drawn from: waits until the graphics chip is done with the last one.
void renderer_wait();
// Waits until the last picture is seen.
void renderer_seen();
// Before the controller is read for the next step. Waits until the last picture is seen, or goes ahead at once when there would be too little
// time otherwise (Pace, turns.h).
void renderer_begin();
// Makes a picture and sends it off once the one before is seen; it is drawn while this returns. Every picture is seen for at least two
// fields: 30 a second, 25 on PAL. Returns how many the one before the last was. `draw_us` in `stats` is of the one before this.
u32 renderer_draw(const Scene &scene, FrameStats &stats);
// Opening film video path: temporarily borrows room VRAM (cleared by the next renderer_load).
int renderer_film_vram(u32 width, u32 height);
void renderer_film_show(const void *xfer_chain, const void *draw_pkt, u32 draw_qwc, const Quads &overlay, uint32_t *scratch);
void renderer_film_done();
// Flat-piece path for the loading page during load(): never waits for a field or touches Stage.
bool renderer_page_free();
u32 renderer_next_frame();
void renderer_reset_vram();
uint64_t renderer_sheet_tex0();
bool renderer_upload_page(const uint8_t *pixels, u32 width, u32 height, const uint8_t *palette, uint64_t *out_tex0);
void renderer_send_flat(const uint32_t *chain);
// On-demand world map texture (SHEET_MAP) placed strictly after room VRAM without evicting room textures (law 30.2).
// `pal16_rgba` holds 16 linear RGBA entries (alpha <= 0x80). `strip` needs width * 8 bytes (64-aligned).
bool renderer_map_upload(const uint8_t *texels_4bit, u32 width, u32 height, const uint8_t *pal16_rgba, uint8_t *strip);
void renderer_map_free();
