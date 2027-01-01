// Walks around the rooms on the disc. Left stick or d-pad: move. Right stick: look. SELECT: next
// room. START: time bars. With figures on the disc: R1 or R2 fires, SQUARE reloads.
// CROSS: go through the door ahead.

#include "disc.h"
#include "door.h"
#include "flow.h"
#include "game.h"
#include "pad.h"
#include "pieces.h"
#include "shapeland.h"
#include "region.h"
#include "renderer.h"
#include "report.h"
#include "show.h"
#include "sound.h"
#include "system.h"
#include "style.h"
#include "trial.h"

#include <debug.h>
#include <kernel.h>
#include <malloc.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

volatile Report report{};

namespace {

[[noreturn]] void stop(const char *why) {
    report.magic = 0x4c494146; // FAIL
    printf("stopped: %s\n", why);
    renderer_seen(); // or it would take the place of this
    init_scr();
    scr_printf("\n\n   Cannot go on: %s\n", why);
    SleepThread();
    __builtin_unreachable();
}

const RoomHeader *load_rest(u32 number, RoomSet &set) {
    if (const char *problem = trial_load(set)) stop(problem);
    if (const char *problem = renderer_load(set)) stop(problem);
    report.people = trial_people();
    report.page = trial_people() > 0;
    report.room = number;
    report.texture_kib = renderer_texture_kib();
    report.free_kib = region_left() / 1024;
    report.worst_us = 0;
    report.late = 0;
    report.longest = 0;
    return set.room;
}

u32 land_number;        // the land comes after the rooms; the same as `report.rooms` when there is none
float outdoors[3];      // where the player was last on it

const RoomHeader *load(u32 number) {
    renderer_wait();
    sound_silence(); // before the long read
    shapeland_leave();
    pieces_leave();
    region_reset();
    RoomSet set{};
    if (number == land_number) {
        if (const char *problem = pieces_enter(outdoors, set)) stop(problem);
        if (const char *problem = shapeland_enter(outdoors, 0.0f, set)) stop(problem);
        const RoomHeader *const room = load_rest(number, set);
        shapeland_turn(outdoors, 0.0f);
        return room;
    }
    char name[24];
    snprintf(name, sizeof name, "ROOM%02u.DAT", static_cast<unsigned>(number));
    u32 size = 0;
    auto *room = static_cast<RoomHeader *>(disc_read_room(name, &size));
    if (!room) stop("a room could not be read from the disc");
    if (const char *problem = room_check(room, size)) stop(problem);
    set.room = room;
    return load_rest(number, set);
}

struct Walk {
    Combat combat;
    Nav nav;
    Glow glow;
    Scene scene;
    Seen seen;
};
Walk *walk;

Orders orders_of(const PadState &pad, const RoomHeader *room) {
    if (report.bot) return combat_bot(walk->combat, room, walk->nav);
    if (report.drive) return {{report.ahead, report.right, report.turn, report.up}, false, false};
    return {{pad.move_y, pad.move_x, pad.look_x, pad.look_y}, pad.fire, pad.reload};
}

void enter(const RoomHeader *room, u32 number, u32 fighters) {
    sound_silence(); // the fight begins anew
    if (number == land_number) {
        fighters = 0;
        glow_even(walk->glow, pieces_index()->light);
    } else {
        glow_open(walk->glow, room);
    }
    seen_reset(walk->seen);
    walk->scene.seen = &walk->seen;
    if (fighters > 0) nav_build(walk->nav, room);
    combat_start(walk->combat, room, walk->nav, static_cast<int>(fighters));
    if (number == land_number)
        for (int i = 0; i < 3; ++i) walk->combat.me.feet[i] = outdoors[i];
}

} // namespace

int main() {
    system_start();
    u32 size = 0;
    auto *index = static_cast<DiscIndex *>(disc_read("DISC.DAT", &size));
    if (!index) stop("DISC.DAT could not be read from the disc");
    if (size < sizeof(DiscIndex) || memcmp(index->magic, "DISC", 4) != 0 || index->version != 3 || index->rooms == 0) stop("DISC.DAT is damaged");
    const u32 size_of_index = size;
    auto *models = static_cast<ModelHeader *>(disc_read("MODELS.DAT", &size));
    if (!models) stop("MODELS.DAT could not be read from the disc");
    if (const char *problem = model_check(models, size)) stop(problem);
    if (size_of_index < sizeof(DiscIndex) + index->rooms * sizeof(u32)) stop("DISC.DAT is damaged");
    pad_open();
    renderer_start(index->video);
    report.pal = renderer_pal();
    report.rooms = index->rooms;
    if (const char *problem = renderer_models(models)) stop(problem);
    auto *style = static_cast<StyleHeader *>(disc_read("STYLE.DAT", &size)); // letters, frame and pictures of the menus
    if (!style) stop("STYLE.DAT could not be read from the disc");
    if (const char *problem = style_check(style, size)) stop(problem);
    if (!renderer_style(style)) stop("the letters do not fit in video memory");
    report.style_kib = (style->font_offset + style_font(style)->texture.palette_offset) / 1024;
    style = static_cast<StyleHeader *>(realloc(style, report.style_kib * 1024 + 1024)); // the rest was the sheet
    sound_start(); // without its file the game is silent
    if (const void *story = disc_read("STORY.DAT", &size)) stop(game_run(story, size, *style));
    walk = static_cast<Walk *>(memalign(64, sizeof(Walk)));
    if (!walk) stop("walk does not fit in memory");
    memset(static_cast<void *>(walk), 0, sizeof(Walk));
    const char *problem;
    const bool land = pieces_open("LAND00.DAT", &problem);
    if (problem) stop(problem);
    if (land && !shapeland_open("TERRAIN.DAT", &problem) && problem) stop(problem);
    land_number = index->rooms;
    if (land) {
        for (int i = 0; i < 3; ++i) outdoors[i] = pieces_index()->start[i];
        report.rooms = index->rooms + 1;
    }
    u32 number = land ? land_number : 0; // with a land one begins on it
    region_start();
    const RoomHeader *room = load(number);
    enter(room, number, index->fighters);
    if (land) walk->combat.me.yaw = pieces_index()->yaw;

    const float field = renderer_pal() ? 1.0f / 50.0f : 1.0f / 59.94f;
    float dt = 2 * field;
    bool bars = false;
    FrameStats last{};
    report.magic = 0x4e4c494b; // KILN
    for (;;) {
        renderer_begin();
        const PadState pad = pad_read();
        bars ^= pad.bars;
        if (number == land_number)
            for (int i = 0; i < 3; ++i) outdoors[i] = walk->combat.me.feet[i];
        if ((pad.next_room && report.rooms > 1) || report.next_room) {
            number = (number + 1) % report.rooms;
            const u32 since = cycles();
            room = load(number);
            enter(room, number, index->fighters);
            report.load_us = (cycles() - since) / EE_MHZ;
            report.next_room = 0;
        }
        const RoomDoor *door = door_ahead(room, walk->combat.me);
        if (report.open > 0 && report.open <= room->doors) door = room_table<RoomDoor>(room, room->door_offset) + report.open - 1;
        const char *prompt = nullptr;
        if (door) {
            u32 to = 0;
            while (to < index->rooms && (index->ids[to] != door->target || door->target == 0)) ++to;
            prompt = to < index->rooms ? "X OPEN" : "NOT ON THIS DISC";
            if (to < index->rooms && (pad.open || report.open)) {
                const RoomDoor through = *door; // the room it is in goes away
                if (to != number) room = load(number = to);
                enter(room, number, index->fighters);
                door_enter(walk->combat.me, room, through);
                prompt = nullptr;
            }
        }
        report.open = 0;
        const u32 start = cycles();
        Player &player = walk->combat.me;
        walk->combat.safe = report.safe;
        const float before[3] = {player.feet[0], player.feet[1], player.feet[2]};
        if (report.place) {
            for (int i = 0; i < 3; ++i) player.feet[i] = report.at[i];
            player.yaw = report.at_yaw;
            player.pitch = report.at_pitch;
            player.fall = player.eye_lag = 0;
            report.place = 0;
        } else {
            combat_step(walk->combat, room, walk->nav, orders_of(pad, room), dt);
            pieces_keep(player.feet, before);
        }
        if (number == land_number) room = pieces_turn(player.feet, player.yaw, dt), shapeland_turn(player.feet, player.yaw);
        Listener ear{{}, player.yaw};
        player_eye(player, ear.at);
        flow_turn();
        sound_update(walk->combat, ear);
        const u32 move_us = (cycles() - start) / EE_MHZ;

        FrameStats stats;
        const u32 showing = cycles();
        seen_from(walk->seen, room, walk->combat.me.feet);
        show(walk->scene, walk->combat, walk->glow, bars, last, prompt);
        trial_show(walk->scene, walk->glow, style_small(style), report.people, report.page, dt);
        const u32 show_us = (cycles() - showing) / EE_MHZ;
        disc_turn();
        const u32 passed = renderer_draw(walk->scene, stats);
        stats.build_us += show_us;
        last = stats;
        dt = static_cast<float>(passed) * field;

        for (int i = 0; i < 3; ++i) report.feet[i] = player.feet[i];
        report.yaw = player.yaw;
        report.pitch = player.pitch;
        report.grounded = player.grounded;
        report.triangles = stats.triangles;
        report.batches = stats.batches;
        report.clipped = stats.clipped;
        report.clip_lost = stats.clip_lost;
        report.move_us = move_us;
        report.build_us = stats.build_us;
        report.draw_us = stats.draw_us;
        report.health = walk->combat.health;
        report.rounds = walk->combat.rounds;
        report.standing = combat_standing(walk->combat);
        report.broken = walk->combat.broken;
        report.wave = walk->combat.wave;
        report.shots = walk->combat.shots;
        report.hits = walk->combat.hits;
        report.sprites = walk->scene.sprite_count;
        report.actors = stats.actors;
        report.quads = stats.quads;
        const u32 work = move_us + stats.build_us + stats.draw_us;
        if (work > report.worst_us) report.worst_us = work;
        if (work > 30000) report.heavy = report.heavy + 1;
        if (passed > 2) report.late = report.late + 1;
        if (passed > report.longest && report.frames > 0) report.longest = passed;
        report.fields = report.fields + passed;
        report.frames = report.frames + 1;
    }
}
