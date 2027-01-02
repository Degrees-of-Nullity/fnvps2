#include "game.h"
#include "bot.h"
#include "card.h"
#include "disc.h"
#include "intro.h"
#include "flow.h"
#include "map.h"
#include "page.h"
#include "pad.h"
#include "pages.h"
#include "pieces.h"
#include "shapeland.h"
#include "hands.h"
#include "play.h"
#include "region.h"
#include "renderer.h"
#include "report.h"
#include "saves.h"
#include "sound.h"
#include "speech.h"
#include "system.h"
#include "title_view.h"
#include "under.h"

#include <malloc.h>
#include <math.h>
#include <stdio.h>
#include <string.h>

namespace {

play::Game game;
play::Bot bot;
play::Saves saves;
Scene scene;
const story::Header *file;
void *memory;
int land_number = -1; // of the room that is the land outdoors in pieces; -1: this disc has none
u32 land_world_form;  // form ID of the exterior worldspace for loading-page selection
int settling; // pictures whose time does not count: the first in a room took as long as it was read
int fade_in;  // pictures to fade the new place in from dark after the 2 settle frames
bool begun; // the player has left the title for this game
bool has_errands; // law 24.13: no opening film when ERRANDS.DAT is on the disc
bool want_film;
bool want_pages; // what the disc says before the film (48.2): once New game is chosen, before anything of the game is shown
bool title_loaded; // current renderer_load holds room textures only for Page::TITLE (law 47.1)
bool title_vram_only; // Pause -> Leave: dropped cast/models from VRAM for Page::TITLE while keeping room/pack in region (law 47.1)
const StyleHeader *game_style;
RoomSet set; // what is loaded, without the player's body
u32 below;   // where the region was before that body came
int worn;          // whose body it is (play_look)
u32 worn_suit;     // form id of body armour currently loaded, 0 for bare
play::Under under; // those who lie here without their clothes
u32 under_sector;
constexpr u32 UNDER_LEAVES = 1024 * 1024; // so much is free behind them, or they stay dressed
constexpr u32 LAND_KEEPS = 700 * 4;         // and so many blocks of graphics memory are left to the land: the heaviest place of the trial needs 635 KiB
struct WornHead {
    u32 hat, face, hat_sector, hat_bytes, face_sector, face_bytes;
    u8 hat_flags;
    bool operator==(const WornHead &o) const { return hat == o.hat && face == o.face; }
    bool operator!=(const WornHead &o) const { return !(*this == o); }
};
WornHead worn_head = {};
alignas(64) u8 hats_dir[SECTOR];
u32 hats_count, hats_file_sector, hats_file_size;
int hats_of_look = -1;
int wants, stands; // the look that is chosen, and for how many pictures already

// The first room stands behind the title.
// A new game over one that was begun keeps exactly the options that the title showed, the view among them (49.1).
void begin() {
    if (begun) play::play_again(game, game.menus, file, memory);
    else {
        play::play_begin(game, file, memory);
        menus_open(game.menus, Page::TITLE);
    }
}

void chosen(Choice c) {
    switch (c) {
    case Choice::NEW_GAME: {
        const bool again = begun;
        begun = true;
        if (again) begin();
        want_pages = true; // with a film or without
        if (!has_errands && film_available()) want_film = true;
        break;
    }
    case Choice::LEAVE: game.menus.can_go_on = true; break;
    default: break;
    }
}

// Null, or why there is no saving on this disc.
const char *open_saves() {
    constexpr u32 FIGURE = 1024, SYS = 964; // as in roomtool's icon.rs
    u32 size = 0;
    const u8 *icon = static_cast<const u8 *>(disc_read("ICON.DAT", &size));
    if (!icon || size <= FIGURE) return "ICON.DAT could not be read from the disc";
    const u32 each = play::saves_needs(file);
    void *made = memalign(64, each), *there = memalign(64, each);
    if (!made || !there) return "saves do not fit in memory";
    play::saves_start(saves, file, memory, made, there, {icon + FIGURE, icon, size - FIGURE, SYS});
    card_start(saves.story);
    return nullptr;
}

// Saves and loads, a step in each picture. True: another game is there.
bool keep_saves(Choice c, bool pic_busy = false) {
    const u32 since = cycles();
    const bool another = play::saves_step(saves, game, c, pic_busy);
    if (!pic_busy && c == Choice::SEE_CARD && play::keeper_works(saves.keeper)) {
        report.save_us = (cycles() - since) / EE_MHZ;
        report.save_bytes = saves.keeper.bytes;
    }
    card_turn(saves.keeper);
    const u32 card = static_cast<u32>(game.menus.card);
    if (card != report.card && game.menus.card == play::CardNews::SAVED) report.saves = report.saves + 1;
    if (another) report.loads = report.loads + 1;
    if (card) report.card = card;
    return another;
}

// The controller, or what a test wants instead of it.
Input steering(const Input &pad, float dt) {
    if (report.bot) {
        Input in = play::bot_step(bot, game, dt);
        if (report.bot == 2 && !game.story.state->player.behind) in.pressed |= BUTTON_R2;
        return in;
    }
    if (!report.drive) return pad;
    Input in{report.right, report.ahead, report.turn, report.up, 0, 0};
    return in;
}

void tell(const FrameStats &stats) {
    for (int i = 0; i < 3; ++i) report.feet[i] = game.me.feet[i];
    report.yaw = game.me.yaw;
    report.pitch = game.me.pitch;
    report.grounded = game.me.grounded;
    report.triangles = stats.triangles;
    report.batches = stats.batches;
    report.clipped = stats.clipped;
    report.clip_lost = stats.clip_lost;
    report.build_us = stats.build_us;
    report.draw_us = stats.draw_us;
    if (stats.words > report.chain_words) report.chain_words = stats.words;
    if (stats.cut_words > report.cut_words) report.cut_words = stats.cut_words;
    report.actors = stats.actors;
    report.quads = stats.quads;
    report.errand = static_cast<u32>(bot.at);
    report.stopped = bot.failed;
    report.shows = static_cast<u32>(game.menus.page);
    report.aim = game.aim ? game.story.forms[game.aim].id : 0;
    report.place_id = game.story.state->place ? game.story.forms[game.story.state->place].id : 0;
    u32 here = 0;
    for (const play::Walker &w : game.people.list) here += w.who != 0;
    report.here = here;
    report.missing = game.people.missing;
    report.lost = game.lost;
    report.ways = game.ways.looked;
    if (report.ways > report.ways_most) report.ways_most = report.ways;
    report.faults = game.story.faults;
    pieces.kept = game.taken_back;
    report.quests_at = reinterpret_cast<u32>(game.story.quests);
    report.goals_at = reinterpret_cast<u32>(game.story.goals);
    report.placed_at = reinterpret_cast<u32>(game.story.placed);
    report.title_logo = game.menus.title_logo ? 1 : 0;
    // What the story came to when the last errand was done; it may go on afterwards.
    static bool done;
    if (!done && (game.steps % 16 == 0 || bot.at >= bot.count)) report.digest = play::play_digest(game);
    done = report.bot && bot.at >= bot.count;
}

u32 suit_now() {
    const story::Item *it = game.story.on_body(play::player(game));
    return it ? game.story.forms[it->form].id : 0;
}

WornHead head_now() {
    WornHead out{};
    if (!hats_count || !game.story.state) return out;
    const story::Form me = play::player(game);
    const story::State &st = *game.story.state;
    constexpr u32 HATS_HEAD = 16, HATS_ENTRY = 16;
    for (int i = 0; i < st.held; ++i) {
        const auto &h = st.item[i];
        if (h.who != me || h.count <= 0 || !h.worn) continue;
        const story::Item *it = game.story.item(h.item);
        if (!it || it->form >= story::count(game.story.file, story::FORMS)) continue;
        const u32 fid = game.story.forms[it->form].id;
        for (u32 k = 0; k < hats_count; ++k) {
            const u8 *e = hats_dir + HATS_HEAD + k * HATS_ENTRY;
            u32 id = 0, sec = 0, bytes = 0;
            memcpy(&id, e, 4);
            if (id != fid) continue;
            memcpy(&sec, e + 4, 4);
            memcpy(&bytes, e + 8, 4);
            const u8 group = e[12], flags = e[13];
            if (group == 0 && !out.hat) {
                out.hat = id, out.hat_sector = sec, out.hat_bytes = bytes, out.hat_flags = flags;
            } else if (group == 1 && !out.face) {
                out.face = id, out.face_sector = sec, out.face_bytes = bytes;
            }
            break;
        }
    }
    if (out.hat && (out.hat_flags & 2u)) out.face = out.face_sector = out.face_bytes = 0;
    return out;
}

void cache_hats_dir(int look, u32 sector, u32 size) {
    if (hats_of_look == look && hats_file_sector == sector && hats_file_size == size) return;
    hats_of_look = look;
    hats_file_sector = sector;
    hats_file_size = size;
    hats_count = 0;
    const u32 total_sec = (size + SECTOR - 1) / SECTOR;
    if (total_sec < 2 || !disc_read_sectors(sector + total_sec - 1, 1, hats_dir)) return;
    const u8 *tail = hats_dir + SECTOR - 16;
    u32 ver = 0, dsec = 0, cnt = 0, hver = 0, hcnt = 0, hres = 0;
    memcpy(&ver, tail + 4, 4);
    memcpy(&dsec, tail + 8, 4);
    memcpy(&cnt, tail + 12, 4);
    memcpy(&hver, hats_dir + 4, 4);
    memcpy(&hcnt, hats_dir + 8, 4);
    memcpy(&hres, hats_dir + 12, 4);
    if (memcmp(tail, "HATS", 4) == 0 && memcmp(hats_dir, "HATS", 4) == 0 && ver == 1 && hver == 1 &&
        dsec + 1 == total_sec && cnt > 0 && cnt <= (SECTOR - 32) / 16 && cnt == hcnt && hres == 0) {
        hats_count = cnt;
    }
}

ModelHeader *read_hat_modl(u32 file_sector, u32 file_size, u32 rel_sec, u32 bytes) {
    if (!bytes || !rel_sec) return nullptr;
    const u64 secs64 = (u64(bytes) + SECTOR - 1) / SECTOR;
    if (u64(rel_sec) + secs64 > (u64(file_size) + SECTOR - 1) / SECTOR || secs64 > 0xFFFFFFFFULL / SECTOR) return nullptr;
    const u32 secs = u32(secs64);
    void *buf = region_take(secs * SECTOR);
    if (!buf || !disc_read_sectors(file_sector + rel_sec, secs, buf)) return nullptr;
    auto *m = static_cast<ModelHeader *>(buf);
    return things_check(m, bytes) ? nullptr : m;
}

// Reads only the matching entry of a WARD v1 container into the region, or falls back to reading a plain ACTR file.
const ActorHeader *read_me(const char *name, u32 suit, u32 *out_size, const char **error) {
    constexpr u32 WARD_HEAD = 16, WARD_ENTRY = 12;
    alignas(64) static u8 head[SECTOR];
    u32 sector = 0, size = 0;
    *error = nullptr;
    if (!disc_find(name, &sector, &size) || size < sizeof(ActorHeader)) return nullptr;
    cache_hats_dir(worn, sector, size);
    if (!disc_read_sectors(sector, 1, head)) {
        *error = "ME header could not be read from the disc";
        return nullptr;
    }
    if (memcmp(head, "WARD", 4) != 0) return static_cast<const ActorHeader *>(disc_read_room(name, out_size));
    u32 version = 0, count = 0, reserved = 0;
    memcpy(&version, head + 4, 4);
    memcpy(&count, head + 8, 4);
    memcpy(&reserved, head + 12, 4);
    if (version != 1 || reserved != 0 || count == 0 || count > (SECTOR - WARD_HEAD) / WARD_ENTRY || size < SECTOR) {
        *error = "ward: bad container header";
        return nullptr;
    }
    u32 pick_sector = 0, pick_bytes = 0, zero_sector = 0, zero_bytes = 0;
    for (u32 i = 0; i < count; ++i) {
        u32 id = 0, off = 0, bytes = 0;
        memcpy(&id, head + WARD_HEAD + i * WARD_ENTRY, 4);
        memcpy(&off, head + WARD_HEAD + i * WARD_ENTRY + 4, 4);
        memcpy(&bytes, head + WARD_HEAD + i * WARD_ENTRY + 8, 4);
        if (id == suit && suit != 0) {
            pick_sector = off;
            pick_bytes = bytes;
            break;
        }
        if (id == 0) {
            zero_sector = off;
            zero_bytes = bytes;
        }
    }
    if (!pick_bytes) {
        pick_sector = zero_sector;
        pick_bytes = zero_bytes;
    }
    if (pick_bytes < sizeof(ActorHeader) || pick_bytes > size || pick_sector == 0) {
        *error = "ward: entry out of range";
        return nullptr;
    }
    const u64 sectors64 = (u64(pick_bytes) + SECTOR - 1) / SECTOR;
    if (u64(pick_sector) + sectors64 > (u64(size) + SECTOR - 1) / SECTOR || sectors64 > 0xFFFFFFFFULL / SECTOR) {
        *error = "ward: entry out of range";
        return nullptr;
    }
    const u32 sectors = u32(sectors64);
    void *buf = region_take(sectors * SECTOR);
    if (!buf) {
        *error = "player body does not fit in memory";
        return nullptr;
    }
    if (!disc_read_sectors(sector + pick_sector, sectors, buf)) {
        *error = "player body could not be read from the disc";
        return nullptr;
    }
    *out_size = pick_bytes;
    return static_cast<const ActorHeader *>(buf);
}

// The table of the bodies without clothes stays where it is: once for the disc.
const char *under_open() {
    alignas(64) static u8 head[UNDER_HEAD];
    u32 size = 0;
    if (!disc_find("UNDER.DAT", &under_sector, &size)) return nullptr;
    if (size < UNDER_HEAD || !disc_read_sectors(under_sector, UNDER_HEAD / SECTOR, head)) return "the bodies without clothes could not be read from the disc";
    const auto *table = reinterpret_cast<const UnderHeader *>(head);
    if (const char *problem = under_check(table, size)) return problem;
    under.file = table;
    return nullptr;
}

// Reads the first `n` of `wants` behind the bodies of the cast. One that does not fit its own dressed body is left out.
bool under_read(const u16 *wants, u32 n, RoomSet &all) {
    under.count = n;
    for (u32 i = 0; i < n; ++i) {
        const UnderBody &e = reinterpret_cast<const UnderBody *>(under.file + 1)[wants[i]];
        under.read[i] = {wants[i], nullptr};
        const u32 sectors = (e.bytes + SECTOR - 1) / SECTOR;
        void *buf = region_take(sectors * SECTOR);
        if (!buf || !disc_read_sectors(under_sector + e.sector, sectors, buf)) return false;
        const auto *body = static_cast<const ActorHeader *>(buf);
        const ActorHeader *own = pack_body(game.pack, e.body);
        if (!own || actor_check(body, e.bytes) || !under_alike(own, body)) continue;
        under.read[i].body = body;
        all.bodies[all.body_count++] = body;
    }
    return true;
}

// The player's body, and with it all that is made of the files: again when the player has chosen another look or outfit, and when somebody dead
// has lost what they wore.
const char *dress() {
    map_close(game); // its picture lies in the graphics memory that is given out again; an open page opens it again
    renderer_wait();
    region_back(below);
    const u32 since = cycles();
    worn = play::play_look(game);
    worn_suit = suit_now();
    char name[24];
    u32 size = 0;
    const char *read_error = nullptr;
    snprintf(name, sizeof name, "ME%02d.DAT", worn);
    const auto *mine = read_me(name, worn_suit, &size, &read_error);
    if (read_error) return read_error;
    pieces_show(set); // it may be another piece than when the land was entered
    RoomSet all = set;
    worn_head = head_now();
    game.behind.head_parts = 0;
    game.behind.hides_hair = worn_head.hat && (worn_head.hat_flags & 1u) ? 1 : 0;
    if (hats_count && (worn_head.hat || worn_head.face)) {
        ModelHeader *hm = worn_head.hat ? read_hat_modl(hats_file_sector, hats_file_size, worn_head.hat_sector, worn_head.hat_bytes) : nullptr;
        ModelHeader *fm = worn_head.face ? read_hat_modl(hats_file_sector, hats_file_size, worn_head.face_sector, worn_head.face_bytes) : nullptr;
        if (hm && fm) {
            const u32 cap = hats_combined_bytes(worn_head.hat_bytes, worn_head.face_bytes);
            void *buf = region_take(cap);
            all.head = buf ? hats_combine(hm, worn_head.hat_bytes, fm, worn_head.face_bytes, buf, cap) : hm;
            game.behind.head_parts = all.head ? (all.head->parts <= 2 ? u8(all.head->parts) : 2) : 0;
        } else if (hm) {
            all.head = hm;
            game.behind.head_parts = 1;
        } else if (fm) {
            all.head = fm;
            game.behind.head_parts = 1;
        }
    }
    const ActorHeader *hands = nullptr;
    if (mine) {
        uint32_t body_size = size, hands_size = 0;
        hands = actor_hands(mine, body_size, hands_size);
        if (const char *problem = actor_check(mine, body_size)) return problem;
        if (const char *problem = hands ? play::hands_check(hands, hands_size) : nullptr) return problem;
        all.actors = MAX_ACTORS;
        all.mine_last = hands ? 2 : 1;
    }
    play::play_dress(game, mine, hands);
    page_finish(); // law 25.2: finish last loading page frame before uploading the new place's textures
    u16 wants[UNDER_AT_ONCE];
    const u32 most = play::under_wants(game, under, wants), before = region_mark();
    const char *problem = nullptr;
    for (u32 n = most;; --n) { // with fewer of them when not all fit
        region_back(before);
        RoomSet full = all;
        const bool there = under_read(wants, n, full);
        if (mine) full.bodies[full.body_count++] = mine;
        if (hands) full.bodies[full.body_count++] = hands;
        problem = there ? renderer_load(full) : "a body without clothes does not fit in memory";
        if (n == 0 || (!problem && region_left() >= UNDER_LEAVES && (!set.terrain || renderer_land_room() >= LAND_KEEPS))) break;
    }
    for (u32 i = under.count; i < most; ++i) under.read[i] = {wants[i], nullptr}; // not asked for again
    under.count = most;
    u32 bare = 0;
    for (u32 i = 0; i < under.count; ++i) bare += under.read[i].body != nullptr;
    report.stripped = under.count;
    report.bare = bare;
    report.land_kib = set.terrain ? renderer_land_room() / 4 : 0;
    game.loose = true;
    report.free_kib = region_left() / 1024;
    report.dress_us = (cycles() - since) / EE_MHZ;
    settling = 2; // renderer_draw tells of a picture when the next one is made
    return problem;
}

// Whether another body has to be read. While somebody runs through the list, none is: only where they stay.
bool looks_new() {
    constexpr int STAYS = 8;
    const int look = play::play_look(game);
    stands = look == wants ? stands + 1 : 0;
    wants = look;
    return (look != worn && stands >= STAYS) || suit_now() != worn_suit || head_now() != worn_head;
}

void destination_forms(u32 room_no, u32 &interior_form, u32 &world_form, int32_t &gx, int32_t &gy) {
    interior_form = world_form = 0;
    gx = gy = 0;
    if (int(room_no) == land_number) {
        world_form = land_world_form;
        gx = static_cast<int32_t>(floorf(game.arrival[0] / 4096.0f));
        gy = static_cast<int32_t>(floorf(game.arrival[1] / 4096.0f));
        return;
    }
    const auto *places = story::table<story::Place>(file, story::PLACES);
    const auto *forms = story::table<story::FormEntry>(file, story::FORMS);
    for (u32 i = 0; i < story::count(file, story::PLACES); ++i) {
        if (places[i].room == room_no && places[i].form < story::count(file, story::FORMS)) {
            interior_form = forms[places[i].form].id;
            return;
        }
    }
}

const char *load(const StyleHeader &style, bool show_page, bool title_only = false) {
    title_loaded = title_only;
    title_vram_only = false;
    map_close(game); // law 30.2: release DMA/VRAM/region_top before resetting region
    pad_shake(0, 0); // never leave a motor running across a disc load (24.5)
    struct FinishGuard {
        ~FinishGuard() { page_finish(); }
    } finish_guard;
    renderer_wait();
    sound_silence(); // before the long read
    shapeland_leave();
    pieces_leave();
    region_reset();
    play::under_left(under); // the bodies that were read lay there
    bool page_shown = false;
    if (show_page && page_ready()) {
        u32 interior = 0, world = 0;
        int32_t gx = 0, gy = 0;
        destination_forms(static_cast<u32>(game.to_room), interior, world, gx, gy);
        page_shown = page_prepare(style, interior, world, gx, gy);
        if (page_shown) page_draw_now();
    }
    set = {};
    char name[24];
    u32 size = 0;
    snprintf(name, sizeof name, "ROOM%02u.DAT", static_cast<unsigned>(game.to_room));
    if (game.to_room == land_number) {
        if (const char *problem = pieces_enter(game.arrival, set)) return problem;
        if (const char *problem = shapeland_enter(game.arrival, game.me.yaw, set)) return problem;
    } else {
        set.room = static_cast<RoomHeader *>(disc_read_room(name, &size));
        if (!set.room) return "a room could not be read from the disc";
        disc_meanwhile_tick();
        if (const char *problem = room_check(set.room, size)) return problem;
    }
    if (title_only) {
        set.title_only = true;
        sound_room(game.to_room);
        below = region_mark();
        play::play_arrive(game, set.room, nullptr, nullptr, pieces_land());
        if (const char *problem = renderer_load(set)) return problem;
        game.loose = false;
        report.free_kib = region_left() / 1024;
        report.room = game.number;
        report.texture_kib = renderer_texture_kib();
        report.worst_us = 0;
        report.chain_words = 0;
        report.cut_words = 0;
        report.late = 0;
        report.longest = 0;
        report.ways_most = 0;
        settling = 2;
        return nullptr;
    }
    snprintf(name, sizeof name, "CAST%02u.DAT", static_cast<unsigned>(game.to_room));
    const auto *pack = static_cast<const PackHeader *>(disc_read_room(name, &size));
    disc_meanwhile_tick();
    if (pack)
        if (const char *problem = pack_check(pack, size, disc_meanwhile_tick)) return problem;
    disc_meanwhile_tick();
    void *searching = region_take(ways_needs(pack_ways(pack)));
    if (!searching) return "the ways of a room do not fit in memory";
    if (pack) {
        set.things = const_cast<ModelHeader *>(pack_models(pack));
        if (pack->bodies > MAX_BODIES - 2 - UNDER_AT_ONCE) return "too many kinds of people in a room";
        const auto *b = reinterpret_cast<const PackBody *>(reinterpret_cast<const u8 *>(pack) + pack->body_offset);
        for (u32 i = 0; i < pack->bodies; ++i) set.bodies[set.body_count++] = pack_body(pack, static_cast<u16>(b[i].body));
        set.actors = MAX_ACTORS;
    }
    sound_room(game.to_room);
    below = region_mark();
    play::play_arrive(game, set.room, pack, searching, pieces_land());
    if (const char *problem = dress()) return problem;
    if (page_shown) fade_in = 8;
    report.room = game.number;
    report.texture_kib = renderer_texture_kib();
    report.worst_us = 0;
    report.chain_words = 0;
    report.cut_words = 0;
    report.late = 0;
    report.longest = 0;
    report.ways_most = 0;
    return nullptr;
}

// The pictures of the title, once each time that it is shown; a style without them, or a room that leaves no space, has none.
void show_title(const StyleHeader &style) {
    static bool tried;
    if (game.menus.page != Page::TITLE) {
        tried = false;
        title_view_leave(game.menus);
        game.menus.title_logo = false;
        return;
    }
    if (tried) return;
    tried = true;
    game.menus.title_logo = renderer_title_logo(&style);
    title_view_enter(game.menus, report.bot != 0);
}

// Going out: 4 pictures darkening without prompt (play stands still); fallback when LOADS.DAT is absent or bad.
void draw_waiting(const StyleHeader &style) {
    pad_shake(0, 0); // never leave a motor running across the darkening frames before load (24.5)
    if (!page_ready()) {
        quad_plain(scene.quads, 0, 0, UI_WIDTH, UI_HEIGHT, 0x50000000);
        FrameStats stats;
        renderer_draw(scene, stats);
        return;
    }
    if (game.room) {
        const char *const saved_name = game.hud.name;
        const char *const saved_verb = game.hud.verb;
        game.hud.name = nullptr;
        game.hud.verb = nullptr;
        play::play_show(game, scene, style);
        game.hud.name = saved_name;
        game.hud.verb = saved_verb;
    } else scene.seen = nullptr; // a save was just loaded into `game`: what was seen of the old room went with it, so all of it is drawn
    const u32 base = scene.quads.count;
    for (u32 step = 1; step <= 4; ++step) {
        scene.quads.count = base;
        const u32 alpha = (step * 0x80u) / 4u;
        quad_plain(scene.quads, 0, 0, UI_WIDTH, UI_HEIGHT, alpha << 24);
        FrameStats stats;
        renderer_draw(scene, stats);
        renderer_begin();
    }
}

void hear(const Listener &ear) {
    for (int i = 0; i < game.heard_count; ++i) {
        const play::Heard &h = game.heard[i];
        if (h.kind == play::Heard::LINE) {
            if (!speech_ask(h.clip, h.who ? h.at : nullptr, 1.0f)) speech_stop(); // there is only the text
        } else speech_stop();
    }
    sound_loud(static_cast<float>(game.menus.options.effects) / LOUDNESS);
    sound_here(play::music_here(game, !speech_done()));
    sound_play(game.happens, game.happen_count, ear, play::things_there(game));
}

} // namespace

const char *game_run(const void *story, u32 size, const StyleHeader &style) {
    file = static_cast<const story::Header *>(story);
    uint32_t own = size; // without the table for aimed fire that may lie behind it
    game.aims = play::aim_behind(story, own);
    if (const char *problem = story::check(file, own)) return problem;
    if (const char *problem = game.aims ? play::aim_check(game.aims, size - own) : nullptr) return problem;
    memory = memalign(64, play::play_needs(file));
    if (!memory) return "the story does not fit in memory";
    u32 bytes = 0;
    const void *errands = disc_read("ERRANDS.DAT", &bytes); // usually null
    has_errands = errands != nullptr;
    game_style = &style;
    report.errands = errands ? bytes / sizeof(play::Errand) : 0;
    play::bot_start(bot, static_cast<const play::Errand *>(errands), static_cast<int>(report.errands));
    const char *problem = nullptr;
    if (pieces_open("LAND00.DAT", &problem)) {
        // The place of the land has no room file of its own.
        const auto *places = story::table<story::Place>(file, story::PLACES);
        const auto *forms = story::table<story::FormEntry>(file, story::FORMS);
        for (u32 i = 0; i < story::count(file, story::PLACES); ++i)
            if (places[i].world && places[i].room != story::NO_ROOM) {
                land_number = places[i].room;
                if (places[i].form < story::count(file, story::FORMS)) land_world_form = forms[places[i].form].id;
            }
        shapeland_open("TERRAIN.DAT", &problem);
    }
    if (problem) return problem;
    page_open(); // missing or invalid LOADS.DAT falls back silently (law 25.3)
    if (const void *acts = speech_acts(&bytes)) { // null: people keep their hands still
        game.life.acts = static_cast<const ActsHeader *>(acts);
        if (const char *problem = acts_check(game.life.acts, bytes)) return problem;
    }
    begin();
    if (const char *problem = open_saves()) return problem;
    region_start();
    if (const char *problem = under_open()) return problem;
    if (const char *problem = load(style, false, game.menus.own == Page::TITLE)) return problem;
    const float field = renderer_pal() ? 1.0f / 50.0f : 1.0f / 59.94f;
    float dt = 2 * field;
    report.magic = 0x4e4c494b; // KILN
    for (;;) {
        renderer_begin();
        const PadState pad = pad_read();
        if (game.travels) {
            draw_waiting(style);
            const u32 since = cycles();
            if (const char *problem = load(style, true)) return problem;
            report.load_us = (cycles() - since) / EE_MHZ;
        } else if (!title_loaded && !title_vram_only) {
            const bool looked = looks_new();
            if (play::under_turn(game, under) || looked)
                if (const char *problem = dress()) return problem;
        }
        if (report.place) {
            for (int i = 0; i < 3; ++i) game.me.feet[i] = report.at[i];
            game.me.yaw = report.at_yaw;
            game.me.pitch = report.at_pitch;
            game.me.fall = 0;
            report.place = 0;
        }
        const u32 start = cycles();
        game.voice_left = speech_left(); // what the story is told of its line before its step (39.3)
        play::play_step(game, steering(pad.input, dt), dt);
        if (!title_loaded && !title_vram_only && game.menus.page == Page::TITLE && set.room) {
            renderer_wait();
            region_back(below);
            pieces_show(set);
            RoomSet title_set = set;
            title_set.title_only = true;
            if (const char *problem = renderer_load(title_set)) return problem;
            title_vram_only = true;
        }
        show_title(style);
        const Choice choice = menus_choice(game.menus);
        chosen(choice);
        if (want_pages) sound_silence(); // nobody tells the sound anything while the pages are shown
        if (want_pages) {
            // What the disc says before the film (48): only after New game. A disc without pages draws nothing here and loses no time.
            // Each page stands its own time by the clock, not by pictures; CROSS or START goes on once it has stood a second.
            want_pages = false;
            Pages pages;
            pages_start(pages, &style);
            u32 since = cycles(); // read before each picture is made and waited for, never after: so a step counts a whole picture
            while (pages_on(pages)) {
                const PadState pad = pad_read();
                const u32 now = cycles();
                pages_step(pages, (pad.input.held & (BUTTON_CROSS | BUTTON_START)) != 0, static_cast<float>(now - since) / (EE_MHZ * 1e6f));
                since = now;
                if (!pages_on(pages)) break;
                // Black over the picture of the title that is still in the scene, and the words of the page.
                scene.quads.count = 0;
                scene.quads.picture = nullptr;
                pages_draw(pages, style, scene.quads);
                disc_turn();
                FrameStats stats;
                dt = static_cast<float>(renderer_draw(scene, stats)) * field;
                renderer_begin();
            }
        }
        const bool pic_busy = !want_film && title_view_tick(game, saves.keeper, !report.bot && choice == Choice::NOTHING && saves.pending == Choice::NOTHING);
        if (want_film) {
            want_film = false;
            map_close(game);
            renderer_wait();
            sound_silence();
            shapeland_leave();
            pieces_leave();
            const u32 before_region = region_size();
            region_release();
            film_play(*game_style, game.menus.options.subtitles);
            region_start();
            if (region_size() != before_region) printf("film: region changed from %u to %u bytes\n", static_cast<unsigned>(before_region), static_cast<unsigned>(region_size()));
            if (const char *problem = load(style, false)) return problem;
            dt = 2 * field;
            continue;
        }
        if (keep_saves(choice, pic_busy)) {
            pad_shake(0, 0);
            begun = true;
            if (title_loaded && !game.travels) {
                if (const char *problem = load(style, false)) return problem;
            } else if (title_vram_only && !game.travels) {
                title_vram_only = false;
                if (const char *problem = dress()) return problem;
            }
            dt = 2 * field;
            continue; // nothing of it can be shown before its room is there
        }
        if (title_loaded && game.menus.page != Page::TITLE && !want_film && !game.travels) {
            if (const char *problem = load(style, false)) return problem;
            dt = 2 * field;
            continue;
        }
        if (title_vram_only && game.menus.page != Page::TITLE && !want_film && !game.travels) {
            title_vram_only = false;
            if (const char *problem = dress()) return problem;
            dt = 2 * field;
            continue;
        }
        pad_shake(pad.connected && !game.travels ? game.shake.small : 0, pad.connected && !game.travels ? game.shake.large : 0);
        if (!game.travels && pieces_land() && shapeland_turn(game.me.feet, game.me.yaw)) game.loose = true;
        if (!title_loaded && !title_vram_only && !game.travels && pieces_land())
            if (const RoomHeader *piece = pieces_turn(game.me.feet, game.me.yaw, dt); piece != game.room) play::play_ground(game, piece), game.menus.titled = false, game.menus.title_logo = false; // it lies where the title's pictures did
        Listener ear{{}, game.me.yaw};
        play::head_of(game, ear.at);
        flow_turn();
        hear(ear);
        game.mouth = speech_mouth();
        const u32 move_us = (cycles() - start) / EE_MHZ;

        FrameStats stats;
        const u32 showing = cycles();
        if (!title_loaded && !title_vram_only) {
            for (u32 i = 0; i < play::PEOPLE; ++i)
                if (game.people.list[i].who) {
                    const ActorHeader *without = play::under_body(game, under, i);
                    renderer_dress(i, without ? without : game.people.list[i].file);
                }
            if (game.behind.on || play::behind_front(game) || (game.story.state->talk.who != 0 && game.behind.body.file != nullptr)) renderer_dress(play::PEOPLE, game.behind.body.file);
            else if (game.hands) renderer_dress(play::PEOPLE, game.hands);
        }
        if (game.loose) {
            const u32 since = cycles();
            play::play_loose(game, renderer_shows(), shapeland_table());
            const u32 us = (cycles() - since) / EE_MHZ;
            if (us > report.loose_us) report.loose_us = us;
        }
        map_sync(game);
        play::play_show(game, scene, style);
        if (fade_in > 0) {
            const u32 alpha = settling ? 0x80u : (static_cast<u32>(fade_in) * 0x80u) / 9u;
            quad_plain(scene.quads, 0, 0, UI_WIDTH, UI_HEIGHT, alpha << 24);
            if (!settling) --fade_in;
        }
        const u32 show_us = (cycles() - showing) / EE_MHZ;
        disc_turn();
        const u32 passed = renderer_draw(scene, stats);
        stats.build_us += show_us;
        dt = static_cast<float>(passed) * field;

        tell(stats);
        report.move_us = move_us;
        report.show_us = show_us;
        const u32 work = move_us + stats.build_us + stats.draw_us;
        if (work > report.worst_us) report.worst_us = work;
        if (work > 30000 && !settling) report.heavy = report.heavy + 1;
        if (settling) --settling;
        else {
            if (passed > 2) report.late = report.late + 1;
            if (passed > report.longest) report.longest = passed;
        }
        report.fields = report.fields + passed;
        report.frames = report.frames + 1;
    }
}
