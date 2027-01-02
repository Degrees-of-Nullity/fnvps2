// The whole game but for the console, for Rust: rooms come from memory at once, pieces of the land when they are told to, and each step is
// one picture as `ee/game.cpp` makes it.
#include "hands.h"
#include "haze.h"
#include "gait.h"
#include "limbs.h"
#include "playing.h"
#include "loose.h"
#include "notice.h"
#include "ray.h"
#include "save.h"

#include <math.h>
#include <new>
#include <stdlib.h>
#include <string.h>
#include <vector>

using story::Form;

struct PlayingState { // as in playing.rs
    float feet[3], yaw, pitch;
    int32_t room, place, aim, page, loads, people, missing, helped, lost, faults, errand, failed, seat, things, actors, quads, heard, solids, triggers, hour;
    float open;
    float eye[3], look[3]; // yaw, pitch, roll
    int32_t led, behind; // behind: seen from there
    float far, head[3];
    int32_t role; // of the player's body; -1: there is none
    float body_yaw;
    int32_t exchanges, late, kept, waiting;
    int32_t map, waits;
};

static const RoomHeader *piece(const Playing *p) {
    return reinterpret_cast<const RoomHeader *>(reinterpret_cast<const uint8_t *>(p->land_file) + uint64_t(land_pieces(p->land_file)[p->land.now].sector) * 2048);
}

// Every room and piece as it comes from the disc: nothing that was hidden in it before is hidden now.
static const RoomHeader *fetch(Playing *p, const RoomHeader *from, uint32_t bytes) {
    if (!p->room_bytes) return from;
    PlayingPicture &c = p->picture;
    c.room.assign(bytes / 8 + 3, 0);
    auto *room = reinterpret_cast<RoomHeader *>((reinterpret_cast<uintptr_t>(c.room.data()) + 15) & ~uintptr_t{15});
    memcpy(room, from, bytes);
    packets_ready(room, 0, room->batches);
    c.shows = {room};
    return room;
}
static const RoomHeader *fetch_piece(Playing *p) { return fetch(p, piece(p), land_pieces(p->land_file)[p->land.now].bytes); }

void playing_load(Playing *p) {
    if (p->loads > 0) {
        if (p->game.shake.small > p->load_shake_max[0]) p->load_shake_max[0] = p->game.shake.small;
        if (p->game.shake.large > p->load_shake_max[1]) p->load_shake_max[1] = p->game.shake.large;
    }
    const uint16_t n = p->game.to_room;
    const bool outside = p->land_file && int(n) == p->land_room;
    if (outside) {
        const int at = land_home(p->land_file, p->game.arrival);
        if (at < 0) return void(p->wrong = "nobody can stand there outdoors");
        land_start(p->land, p->land_file, at, p->game.arrival);
    } else if (int(n) >= p->files) return void(p->wrong = "a room that is not there");
    const auto *pack = static_cast<const PackHeader *>(p->casts[n]);
    free(p->ways_memory);
    p->ways_memory = calloc(ways_needs(pack_ways(pack)) / 16 + 1, 16);
    play::play_arrive(p->game, outside ? fetch_piece(p) : fetch(p, static_cast<const RoomHeader *>(p->rooms[n]), p->room_bytes ? p->room_bytes[n] : 0), pack, p->ways_memory, outside ? &p->land : nullptr);
    ++p->loads;
    p->worn = -1;
}

static int32_t card_does(PlayingCard &c, const play::CardDo &d) {
    if (!c.there) return d.what == play::CardDo::LOOK ? play::CARD_NONE : play::CARD_FAILED;
    if (c.raw && d.what != play::CardDo::RAW && d.what != play::CardDo::FORMAT) return d.what == play::CardDo::LOOK ? play::CARD_RAW : d.what == play::CardDo::STILL ? 0 : play::CARD_FAILED;
    std::vector<uint8_t> &file = c.files[int(d.file)];
    bool &has = c.has[int(d.file)];
    switch (d.what) {
    case play::CardDo::LOOK: return 8000;
    case play::CardDo::RAW: memset(d.at, 0xff, play::PAGES * play::PAGE_BYTES); return c.raw ? 0 : play::CARD_FAILED;
    case play::CardDo::FORMAT: c.raw = false; return 0;
    case play::CardDo::READ: {
        if (!has) return play::CARD_NOTHING;
        const size_t n = file.size() < d.bytes ? file.size() : d.bytes;
        memcpy(d.at, file.data(), n);
        return int32_t(n);
    }
    case play::CardDo::WRITE:
        file.assign(static_cast<const uint8_t *>(d.at), static_cast<const uint8_t *>(d.at) + d.bytes), has = true;
        return int32_t(d.bytes);
    default: return 0;
    }
}

bool playing_stand(Playing *p, const float *at) {
    if (!p->game.land) return true;
    const int there = land_square(p->land_file, at);
    if (there < 0) return false;
    if (there != p->land.now) land_start(p->land, p->land_file, there, at), play::play_ground(p->game, fetch_piece(p));
    return true;
}

// As runtime/ee/pieces.cpp does it with a disc.
static void turn(Playing *p, float dt) {
    if (p->land.beside == Beside::LEAVING) land_told(p->land, LandNews::FAILED);
    else if (p->land.beside == Beside::READING && p->left-- <= 0) land_told(p->land, LandNews::READ);
    else if (p->land.beside == Beside::BUILDING) land_told(p->land, LandNews::BUILT);
    const float *feet = p->game.me.feet;
    const LandDo now = land_step(p->land, feet, p->game.me.yaw, dt);
    if (now == LandDo::READ) p->left = p->slow;
    if (now == LandDo::EXCHANGE) play::play_ground(p->game, fetch_piece(p)), ++p->exchanges;
    if (land_beyond(p->land_file, p->land.now, feet) > 96.0f) ++p->late;
    p->waiting = 0;
    for (const play::Walker &w : p->game.people.list) p->waiting += w.who && w.waits;
}

extern "C" {
const char *playing_check(const void *story, uint32_t size) { // as ee/game.cpp does it
    const uint32_t whole = size;
    const play::AimHeader *aims = play::aim_behind(story, size);
    const char *wrong = story::check(static_cast<const story::Header *>(story), size);
    return wrong || !aims ? wrong : play::aim_check(aims, whole - size);
}
const char *playing_check_room(const void *room, uint32_t size) { return room_check(static_cast<const RoomHeader *>(room), size); }
const char *playing_check_look(const void *look, uint32_t size) {
    uint32_t arms = 0;
    const ActorHeader *hands = actor_hands(look, size, arms);
    const char *wrong = actor_check(static_cast<const ActorHeader *>(look), size);
    return wrong || !hands ? wrong : play::hands_check(hands, arms);
}
Playing *playing_new(const void *story, const void *const *rooms, const void *const *casts, int files, const void *const *looks, const uint32_t *look_sizes, int looks_count, const void *errands, int count, uint32_t size) {
    Playing *p = new Playing();
    const auto *file = static_cast<const story::Header *>(story);
    p->rooms = rooms, p->casts = casts, p->files = files;
    p->looks = looks, p->look_sizes = look_sizes, p->looks_count = looks_count;
    p->memory = calloc(play::play_needs(file) / 16 + 1, 16);
    p->game.aims = play::aim_behind(story, size);
    play::play_begin(p->game, file, p->memory);
    play::bot_start(p->bot, static_cast<const play::Errand *>(errands), count);
    static const char ICON[] = "a picture", SYS[] = "its name";
    p->made.resize(play::saves_needs(file) / 8 + 1), p->read.resize(p->made.size());
    play::saves_start(p->saves, file, p->memory, p->made.data(), p->read.data(), {ICON, SYS, sizeof ICON, sizeof SYS});
    p->cards[0].there = true;
    return p;
}
// Outdoors is the room `room`, in pieces, each of which takes `slow` pictures to read.
void playing_land(Playing *p, const void *file, int room, int slow) { p->land_file = static_cast<const LandHeader *>(file), p->land_room = room, p->slow = slow; }
// From the next room on this game has rooms and packets of its own. `bytes`: of each room.
void playing_pictures(Playing *p, const uint32_t *bytes) { p->room_bytes = bytes; }
// Things of a table of the new land, by the numbers of that table: which of them play_loose calls gone. Only `with_pictures`.
void playing_gone(Playing *p, const uint32_t *ids, uint32_t count, uint8_t *gone) {
    std::vector<LandThing> things(count);
    for (uint32_t i = 0; i < count; ++i) things[i].id = ids[i], things[i].kind = ids[i] >> 31 ? LandKind::SHAPE : LandKind::GROUND, things[i].gone = gone[i];
    LandTable land{};
    land.things = things.data(), land.thing_count = count;
    play::play_loose(p->game, p->picture.shows, &land);
    for (uint32_t i = 0; i < count; ++i) gone[i] = things[i].gone;
}
// The corner `i` of the room as its packet has it, for VU1 and for the cutter. False: there are no more.
int playing_corner(const Playing *p, uint32_t i, RoomVertex *corner) {
    const RoomPicture &c = p->picture.shows;
    const auto *b = room_table<RoomBatch>(c.room, c.room->batch_offset);
    for (uint32_t k = 0; k < c.room->batches; i -= b[k++].count) {
        if (i >= b[k].count) continue;
        const PacketReader read(c.room, b[k]);
        read.place(i, *corner);
        read.rest(i, *corner);
        return 1;
    }
    return 0;
}
const char *playing_check_acts(const void *acts, uint32_t size) { return acts_check(static_cast<const ActsHeader *>(acts), size); }
// What the last picture has before the eyes, three corners after three: ahead, left and up of the eye. First the arms (`arms` corners), then the
// weapon. Then where a unit at a distance of one lies on the screen, in dots.
int playing_before(const Playing *p, float (*out)[3], int most, int *arms, float scale[2]) {
    const Scene &s = p->scene;
    const View v = view_of(s.camera);
    scale[0] = v.scale_x, scale[1] = v.scale_y;
    int n = 0;
    if (s.has_hands) {
        const ActorHeader *f = p->game.hands;
        Bone bones[ACTOR_BONES];
        static thread_local float at[ACTOR_POINTS][4];
        actor_bones(f, s.hands.pose, s.hands_at, bones);
        actor_points(f, bones, at);
        const auto *index = actor_table<uint16_t>(f, f->index_offset);
        for (uint32_t i = 0; i < f->corners && n < most; ++i) memcpy(out[n++], at[index[i]], 12);
    }
    *arms = n;
    for (const ::Placed *held : {&s.held, &s.other}) {
        if (!(held == &s.held ? s.has_held : s.has_held && s.has_other) || !p->game.models || held->part >= p->game.models->parts) continue;
        const ModelPart &m = model_table<ModelPart>(p->game.models, p->game.models->part_offset)[held->part];
        const auto *b = model_table<RoomBatch>(p->game.models, p->game.models->batch_offset);
        for (uint32_t i = m.first; i < m.first + m.count; ++i) {
            const PacketReader read(p->game.models, b[i]);
            for (uint32_t k = 0; k < b[i].count && n < most; ++k) {
                RoomVertex c;
                read.place(k, c);
                for (int r = 0; r < 3; ++r) out[n][r] = held->frame.at[r] + held->frame.axis[0][r] * c.position[0] + held->frame.axis[1][r] * c.position[1] + held->frame.axis[2][r] * c.position[2];
                ++n;
            }
        }
    }
    return n;
}
// What people do with their hands while they talk.
void playing_acts(Playing *p, const void *acts) { p->game.life.acts = static_cast<const ActsHeader *>(acts); }
void playing_behind(Playing *p) { p->behind = true; }
int32_t playing_gait(Playing *p, int32_t set, int32_t val) {
    (void)p;
    if (set) GAIT_ON = val != 0;
    return GAIT_ON ? 1 : 0;
}
static const play::Walker *gait_walker(const Playing *p, Form who) {
    if (who == play::player(p->game)) return &p->game.behind.body;
    for (const play::Walker &w : p->game.people.list)
        if (w.who == who) return &w;
    return nullptr;
}
int playing_pose(const Playing *p, Form who, float (*out)[8]) {
    const play::Walker *w = gait_walker(p, who);
    if (!w || !w->file || w->file->bones > ACTOR_BONES) return 0;
    Joint pose[ACTOR_BONES];
    if (!play::people_pose(*w, pose)) return 0;
    memcpy(out, pose, w->file->bones * sizeof(Joint));
    return int(w->file->bones);
}
int playing_find_bone(const Playing *p, Form who, int32_t role, int32_t name) {
    const play::Walker *w = gait_walker(p, who);
    if (!w || !w->file) return -1;
    const ActorBone *b = actor_table<ActorBone>(w->file, w->file->bone_offset);
    for (uint32_t i = 0; i < w->file->bones; ++i)
        if (b[i].role == uint32_t(role) && b[i].name == uint8_t(name)) return int(i);
    for (uint32_t i = 0; i < w->file->bones; ++i)
        if (b[i].role == uint32_t(role)) return int(i);
    for (uint32_t i = 0; i < w->file->bones; ++i)
        if (b[i].name == uint8_t(name)) return int(i);
    return -1;
}
int playing_bone(const Playing *p, Form who, int32_t at, float out[16]) {
    const play::Walker *w = gait_walker(p, who);
    if (!w || !w->file || at < 0 || uint32_t(at) >= w->file->bones) return 0;
    Bone bones[ACTOR_BONES];
    if (!play::people_bones_visual(*w, bones)) return 0;
    memcpy(out, bones[at].column, 16 * sizeof(float));
    return 1;
}
int playing_box(const Playing *p, Form who, float low[3], float high[3]) {
    const play::Walker *w = gait_walker(p, who);
    if (!w) return 0;
    return play::people_box_visual(*w, low, high) ? 1 : 0;
}
float playing_seen_yaw(const Playing *p, Form who) {
    const play::Walker *w = gait_walker(p, who);
    if (!w) return 0.0f;
    float seen[4];
    play::people_seen_visual(*w, seen);
    return seen[3];
}
void playing_gait_probe(const Playing *p, Form who, float *out, int32_t *flags) {
    const play::Walker *w = gait_walker(p, who);
    if (!w) { for (int i = 0; i < 9; ++i) out[i] = 0.0f; *flags = 0; return; }
    out[0] = w->gait_mix; out[1] = play::people_hip(*w); out[2] = w->gait_way; out[3] = w->gait_view;
    out[4] = w->time; out[5] = w->gait_air; out[6] = w->gait_air_time; out[7] = w->time; out[8] = w->mix;
    *flags = w->gait_flags;
}

// --- law 36.1 fight-decision probes: read only, no game code changes ---
// Body of the player or of a walker: feet, yaw/pitch and the whole Player struct.
int playing_body_probe(const Playing *p, Form who, float *out, int32_t *flags) {
    const Player *body = nullptr;
    int sits = 0;
    float down = 0.0f;
    int waits = 0;
    if (who == play::player(p->game)) {
        body = &p->game.me;
    } else {
        for (const play::Walker &w : p->game.people.list)
            if (w.who == who && who) {
                body = &w.body;
                sits = w.sits;
                down = w.down;
                waits = w.waits ? 1 : 0;
                break;
            }
    }
    if (!body) return 0;
    out[0] = body->feet[0], out[1] = body->feet[1], out[2] = body->feet[2];
    out[3] = body->yaw, out[4] = body->pitch, out[5] = body->fall, out[6] = body->eye_lag;
    out[7] = body->sinks, out[8] = body->drop, out[9] = body->landed;
    out[10] = down;
    flags[0] = body->grounded ? 1 : 0;
    flags[1] = body->low ? 1 : 0;
    flags[2] = body->spared ? 1 : 0;
    flags[3] = sits;
    flags[4] = waits;
    return 1;
}
// What the story and the body think of one placed person: health, limbs, enemy, flags, package.
int playing_person_probe(const Playing *p, Form who, float *out, int32_t *info) {
    const story::Story &s = p->game.story;
    if (!s.is(who, story::Kind::PLACED)) return 0;
    const story::PersonNow *n = s.person(who);
    const story::PlacedNow &pn = s.placed_now(who);
    out[0] = s.value(who, story::HEALTH);
    out[1] = s.health_most(who);
    out[2] = n ? n->damage : 0.0f;
    out[3] = pn.at[0], out[4] = pn.at[1], out[5] = pn.at[2];
    out[6] = pn.yaw;
    info[0] = n ? n->enemy : 0;
    info[1] = n ? n->package : 0;
    info[2] = n ? n->ordered : 0;
    info[3] = n ? n->seat : 0;
    info[4] = n ? n->done : 0;
    info[5] = n ? n->struck : 0;
    info[6] = n ? n->knows : 0;
    info[7] = n ? n->zero[0] : 0;
    info[8] = n ? n->zero[1] : 0;
    info[9] = pn.flags;
    info[10] = pn.place;
    return 1;
}
// Every field of Foe for who, if there is one: out = floats, info = ints.
int playing_foe_probe(const Playing *p, Form who, float *out, int32_t *info) {
    const play::Foe *f = play::minds_of(p->game, who);
    if (!f) return 0;
    info[0] = f->who, info[1] = f->enemy, info[2] = f->weapon;
    info[3] = int32_t(f->doing), info[4] = f->sees ? 1 : 0, info[5] = f->burst, info[6] = f->loaded;
    info[7] = int32_t(f->post), info[8] = int32_t(f->wants), info[9] = f->tries, info[10] = f->hides;
    info[11] = f->there ? 1 : 0, info[12] = f->back ? 1 : 0, info[13] = f->left ? 1 : 0;
    info[14] = f->saw ? 1 : 0, info[15] = f->wary_me ? 1 : 0;
    info[16] = f->hits[0], info[17] = f->hits[1];
    out[0] = f->changed, out[1] = f->wary, out[2] = f->unseen, out[3] = f->turned;
    out[4] = f->wait, out[5] = f->lands, out[6] = f->reload, out[7] = f->steady;
    out[8] = f->hurt, out[9] = f->flinch, out[10] = f->strike;
    out[11] = f->last[0], out[12] = f->last[1], out[13] = f->last[2];
    out[14] = f->harmed, out[15] = f->rests, out[16] = f->guard, out[17] = f->reacts;
    out[18] = f->spot[0], out[19] = f->spot[1], out[20] = f->spot[2];
    out[21] = f->peek[0], out[22] = f->peek[1], out[23] = f->peek[2];
    out[24] = f->stays, out[25] = f->seen, out[26] = f->none, out[27] = f->nears;
    out[28] = f->runs, out[29] = f->halts, out[30] = f->asks, out[31] = f->aims;
    out[32] = f->stood, out[33] = f->turn;
    for (int a = 0; a < 2; ++a)
        for (int k = 0; k < play::FRIEND_HITS_MOST; ++k) out[34 + a * play::FRIEND_HITS_MOST + k] = f->hit[a][k];
    return 1;
}
// Every row of chance numbers in the game: story dice, battle, noisy, sever.
void playing_chance_state(const Playing *p, uint32_t *out) {
    out[0] = p->game.story.state->dice;
    out[1] = p->game.battle.random;
    out[2] = p->game.noisy.random;
    out[3] = p->game.sever.random;
}
// The location and normal of happening i (as playing_happens numbers them).
void playing_happening_at(const Playing *p, int i, uint32_t *what, float *at, float *normal) {
    const Happening &h = p->game.happens[i];
    what[0] = h.cue, what[1] = h.what, what[2] = h.on, what[3] = h.mine ? 1u : 0u;
    memcpy(at, h.at, 3 * sizeof *at);
    memcpy(normal, h.normal, 3 * sizeof *normal);
}
// Another sort of test-only setup: one walker fights another, not only the player.
void playing_fight_between(Playing *p, Form who, Form with) { p->game.story.fight(who, with); }
// The geometry the game decides with: where somebody is taken to be, the space and bones a shot meets,
// and the head a face is found at. Not the visual pose: the two must not differ with the switch.
int playing_decision_probe(const Playing *p, Form who, float *out, uint64_t *digest) {
    const play::Walker *w = gait_walker(p, who);
    if (!w || !w->file) return 0;
    for (int i = 0; i < 14; ++i) out[i] = 0.0f;
    float seen[4], face[3], low[3], high[3];
    play::people_seen(*w, seen);
    play::people_face(*w, face);
    const bool box = play::people_box(*w, low, high);
    memcpy(out, seen, sizeof seen);
    memcpy(out + 4, face, sizeof face);
    if (box) memcpy(out + 7, low, sizeof low), memcpy(out + 10, high, sizeof high);
    out[13] = box ? 1.0f : 0.0f;
    Bone bones[ACTOR_BONES];
    const bool posed = play::people_bones(*w, bones);
    digest[0] = posed ? 1u : 0u;
    uint64_t a = 1469598103934665603ull, b = 1099511628211ull ^ uint64_t(w->file->bones);
    if (posed)
        for (uint32_t i = 0; i < w->file->bones; ++i)
            for (int k = 0; k < 16; ++k) {
                uint32_t bits;
                memcpy(&bits, &bones[i].column[k / 4][k % 4], sizeof bits);
                a = (a ^ bits) * 1099511628211ull;
                b = ((b + bits) ^ (b << 13)) * 0x9e3779b97f4a7c15ull;
            }
    digest[1] = a, digest[2] = b;
    return 1;
}

int playing_air_pose(const Playing *p, Form who, float (*out)[8]) {
    const play::Walker *w = gait_walker(p, who);
    if (!w || !w->file || w->gait_air_time < 0.0f) return 0;
    const ActorAnimation *run = actor_animation(w->file, ANIMATION_RUN);
    if (!run) return 0;
    Joint pose[ACTOR_BONES];
    actor_sample(w->file, run, w->gait_air_time, pose);
    memcpy(out, pose, w->file->bones * sizeof(Joint));
    return int(w->file->bones);
}
// Where a bone is in the movement with this role, at the walker's time.
int playing_role_bone(const Playing *p, Form who, uint32_t role, int32_t at, float out[16]) {
    const play::Walker *w = gait_walker(p, who);
    const ActorAnimation *moves = w && w->file ? actor_animation(w->file, AnimationRole(role)) : nullptr;
    if (!moves || at < 0 || uint32_t(at) >= w->file->bones) return 0;
    Joint pose[ACTOR_BONES];
    actor_sample(w->file, moves, w->time, pose);
    float seen[4];
    play::people_seen_visual(*w, seen);
    Bone bones[ACTOR_BONES];
    actor_bones(w->file, pose, actor_place(seen, seen[3]), bones);
    memcpy(out, bones[at].column, 16 * sizeof(float));
    return 1;
}
int playing_aim_bone(const Playing *p, Form who, int32_t at, float out[16]) {
    const play::Walker *w = gait_walker(p, who);
    if (!w || !w->file || at < 0 || uint32_t(at) >= w->file->bones) return 0;
    const ActorAnimation *aim = play::people_movement(*w, ANIMATION_AIM);
    if (!aim) return 0;
    Joint pose[ACTOR_BONES];
    actor_sample(w->file, aim, w->time, pose);
    float seen[4];
    play::people_seen_visual(*w, seen);
    Bone bones[ACTOR_BONES];
    actor_bones(w->file, pose, actor_place(seen, seen[3]), bones);
    memcpy(out, bones[at].column, 16 * sizeof(float));
    return 1;
}
void playing_gait_sizes(uint32_t out[4]) {
    out[0] = uint32_t(sizeof(play::Walker)); out[1] = uint32_t(sizeof(play::People));
    out[2] = uint32_t(sizeof(play::Game)); out[3] = uint32_t(sizeof(play::Behind));
}
int32_t playing_role(const Playing *p, Form who) {
    const play::Walker *w = gait_walker(p, who);
    return w ? w->role : -1;
}
uint32_t playing_samples(int32_t reset) {
#ifdef _EE
    (void)reset;
    return 0;
#else
    const uint32_t n = actor_sample_calls;
    if (reset) actor_sample_calls = 0;
    return n;
#endif
}
uint32_t playing_gait_bones(int32_t reset) {
#ifdef _EE
    (void)reset;
    return 0;
#else
    const uint32_t n = gait_air_bones;
    if (reset) gait_air_bones = 0;
    return n;
#endif
}
int playing_bone_low(const Playing *p, Form who, int32_t bone, float out[3]) {
    const play::Walker *w = gait_walker(p, who);
    if (!w || !w->file || bone < 0 || uint32_t(bone) >= w->file->bones) return 0;
    Bone bones[ACTOR_BONES];
    if (!play::people_bones_visual(*w, bones)) return 0;
    alignas(16) static thread_local float pts[ACTOR_POINTS][4];
    actor_points(w->file, bones, pts);
    const ActorRun *run = actor_table<ActorRun>(w->file, w->file->run_offset);
    bool found = false;
    float best = 1e30f;
    for (uint32_t r = 0, i = 0; r < w->file->runs; i += run[r].points, ++r) {
        if (run[r].bone != uint32_t(bone) && run[r].second != uint32_t(bone)) continue;
        for (uint32_t k = i; k < i + run[r].points; ++k)
            if (pts[k][2] < best) {
                best = pts[k][2];
                out[0] = pts[k][0], out[1] = pts[k][1], out[2] = pts[k][2];
                found = true;
            }
    }
    return found ? 1 : 0;
}
void playing_free(Playing *p) {
    free(p->memory);
    free(p->ways_memory);
    delete p;
}
// `in` null: the bot plays. `font` null: nothing is drawn.
const char *playing_step(Playing *p, const Input *in, const void *font, float seconds) {
    if (p->game.travels) playing_load(p);
    if (p->wrong) return p->wrong;
    if (const int look = play::play_look(p->game); look != p->worn) {
        p->worn = look;
        const bool there = look < p->looks_count;
        uint32_t size = there ? p->look_sizes[look] : 0, arms = 0;
        const ActorHeader *hands = there ? actor_hands(p->looks[look], size, arms) : nullptr;
        play::play_dress(p->game, there ? static_cast<const ActorHeader *>(p->looks[look]) : nullptr, hands);
    }
    // As ee/pad.cpp tells what the pad read, field by field (what Rust writes is 20 bytes, no more): the right stick as it is pushed, and
    // over it the look. A test's axes of the right stick are the push; while `by_pad` the look begins slowly over them (37.1).
    Input by = in ? Input{in->move_x, in->move_y, in->look_x, in->look_y, in->held, in->pressed} : play::bot_step(p->bot, p->game, seconds);
    by.from_pad = in != nullptr && !p->not_pad; // an input a test gives is a pad's; the errands' bot writes none (37.2)
    if (in) by.push_x = in->look_x, by.push_y = in->look_y;
    if (p->behind && !p->game.story.state->player.behind) by.pressed |= BUTTON_R2; // as ee/game.cpp does for a report.bot of 2
    if (in && p->by_pad) { // as ee/pad.cpp reads the right stick: runtime/core/stick.h (37.1)
        by.look_x = core::stick_look(p->stick[0], in->look_x, seconds);
        by.look_y = -core::stick_look(p->stick[1], in->look_y, seconds);
    }
    play::play_step(p->game, by, seconds);
    const Choice chosen = menus_choice(p->game.menus);
    if (play::saves_step(p->saves, p->game, chosen)) { // another game: there is no picture before its room is there
        const Input none{};
        p->worn = -1;
        return playing_step(p, in ? &none : nullptr, font, seconds);
    }
    if (play::CardDo d; play::keeper_next(p->saves.keeper, d)) play::keeper_told(p->saves.keeper, card_does(p->cards[d.card], d));
    if (p->game.land && p->land_file && !p->game.travels) turn(p, seconds);
    if (p->room_bytes && p->game.loose && !p->game.travels) play::play_loose(p->game, p->picture.shows); // as ee/game.cpp does before the picture
    if (font) {
        play::play_show(p->game, p->scene, *static_cast<const StyleHeader *>(font));
    }
    return nullptr;
}
void playing_state(const Playing *p, PlayingState *s) {
    const play::Game &g = p->game;
    *s = {};
    memcpy(s->feet, g.me.feet, sizeof s->feet);
    s->yaw = g.me.yaw, s->pitch = g.me.pitch;
    const Camera c = play::camera_of(g);
    memcpy(s->eye, c.eye, sizeof s->eye);
    s->look[0] = c.yaw, s->look[1] = c.pitch, s->look[2] = c.roll;
    s->led = g.eyes.sight ? int(g.eyes.sight - story::table<story::Sight>(g.story.file, story::SIGHTS)) + 1 : 0;
    s->behind = g.behind.on, s->far = g.behind.far;
    play::head_of(g, s->head);
    s->role = g.behind.body.file ? g.behind.body.role : -1, s->body_yaw = g.behind.body.body.yaw;
    s->room = g.number, s->place = g.story.state->place, s->aim = g.aim, s->page = int(g.menus.page), s->loads = p->loads;
    for (const play::Walker &w : g.people.list) s->people += w.who != 0;
    s->missing = int(g.people.missing), s->helped = int(g.people.helped), s->lost = int(g.lost), s->faults = int(g.story.faults);
    s->errand = p->bot.at, s->failed = p->bot.failed, s->seat = g.story.persons[0].seat;
    s->things = int(p->scene.thing_count), s->actors = int(p->scene.actor_count), s->quads = int(p->scene.quads.count);
    s->heard = g.heard_count, s->solids = g.solid_count, s->triggers = g.trigger_count;
    s->exchanges = p->exchanges, s->late = p->late, s->kept = int(g.taken_back), s->waiting = g.land ? p->waiting : 0, s->map = int(g.ways.number), s->waits = p->bot.waits || g.battle.arms.reload > 0;
    for (int i = 0; i < g.solid_count; ++i)
        if (g.solids[i].open > s->open) s->open = g.solids[i].open;
}
// The part that a thing in the picture is drawn with, and how far it is from the eye.
int playing_thing(const Playing *p, int i, float *far) {
    const ::Placed &t = p->scene.things[i];
    const float *e = p->scene.camera.eye;
    *far = hypotf(hypotf(t.frame.at[0] - e[0], t.frame.at[1] - e[1]), t.frame.at[2] - e[2]);
    return t.part;
}
// The same thing's three axes and where it is.
void playing_thing_frame(const Playing *p, int i, float out[12]) { memcpy(out, &p->scene.things[i].frame, 12 * sizeof(float)); }
int playing_stage(const Playing *p, Form quest) { return p->game.story.stage_of(quest); }
const char *playing_verb(const Playing *p) { return p->game.hud.verb; }
int playing_count(const Playing *p, Form who, Form item) { return p->game.story.count_of(who, item); }
int32_t playing_worn(const Playing *p, Form who, Form item) { return p->game.story.has_on(who, item) ? 1 : 0; }
int playing_dead(const Playing *p) {
    const story::Story &s = p->game.story;
    int n = 0;
    for (uint32_t i = 0; i < story::count(s.file, story::PLACED); ++i) n += (s.placed[i].flags & story::DEAD) != 0;
    return n;
}
uint32_t playing_digest(const Playing *p) { return play::play_digest(p->game); }
// What the digest counts, as it lies in memory: 0 quests, 1 goals, 2 what is placed. Bytes of one of them and how many there are.
const uint8_t *playing_whole(const Playing *p, int part, uint32_t *each, uint32_t *count) {
    const story::Story &s = p->game.story;
    const void *const at[] = {s.quests, s.goals, s.placed};
    constexpr uint32_t EACH[] = {sizeof *s.quests, sizeof *s.goals, sizeof *s.placed};
    constexpr story::Table TABLE[] = {story::QUESTS, story::GOALS, story::PLACED};
    *each = EACH[part], *count = story::count(s.file, TABLE[part]);
    return static_cast<const uint8_t *>(at[part]);
}
// The number of the quest, of a goal's quest, of the thing.
uint32_t playing_of(const Playing *p, int part, uint32_t i) {
    const story::Story &s = p->game.story;
    if (part == 1) {
        const story::Quest *q = story::table<story::Quest>(s.file, story::QUESTS);
        for (uint32_t k = 0; k < story::count(s.file, story::QUESTS); ++k)
            if (i >= q[k].first_goal && i < uint32_t(q[k].first_goal + q[k].goals)) return s.forms[q[k].form].id;
        return 0;
    }
    return s.forms[part ? story::table<story::Placed>(s.file, story::PLACED)[i].form : story::table<story::Quest>(s.file, story::QUESTS)[i].form].id;
}
// The number that the files give a form; 0: there is no such form.
uint32_t playing_id(const Playing *p, Form f) { return f && f < story::count(p->game.story.file, story::FORMS) ? p->game.story.forms[f].id : 0; }
// The goal `i` of the file: its quest, its number, its state; false: there are no more.
int playing_goal(const Playing *p, uint32_t i, uint32_t *what) {
    const story::Story &s = p->game.story;
    if (i >= story::count(s.file, story::GOALS)) return 0;
    what[0] = playing_of(p, 1, i), what[1] = story::table<story::Goal>(s.file, story::GOALS)[i].number, what[2] = s.goals[i];
    return 1;
}
// The variables of the script of a quest or of a placed thing, `most` of them; how many.
int playing_variables(const Playing *p, Form owner, float *to, int most) {
    const story::Story &s = p->game.story;
    for (uint32_t i = 0; i < story::count(s.file, story::INSTANCES); ++i) {
        const story::Instance &n = story::table<story::Instance>(s.file, story::INSTANCES)[i];
        if (n.owner != owner) continue;
        const int count = story::table<story::Script>(s.file, story::SCRIPTS)[n.script].variables;
        for (int k = 0; k < count && k < most; ++k) to[k] = s.variables[n.first_variable + uint32_t(k)];
        return count < most ? count : most;
    }
    return 0;
}
// The quest `i` of the file; false: there are no more.
int playing_quest(const Playing *p, int i, uint32_t *what) {
    const story::Story &s = p->game.story;
    if (uint32_t(i) >= story::count(s.file, story::QUESTS)) return 0;
    what[0] = s.forms[story::table<story::Quest>(s.file, story::QUESTS)[i].form].id, what[1] = s.quests[i].stage, what[2] = s.quests[i].flags;
    return 1;
}
Form playing_player(const void *story) { return story::table<Form>(static_cast<const story::Header *>(story), story::KNOWN)[story::PLAYER]; }
// So many rooms and lands the story knows of on its disc.
int playing_rooms(const void *file) {
    const auto *h = static_cast<const story::Header *>(file);
    const story::Place *p = story::table<story::Place>(h, story::PLACES);
    int n = 0;
    for (uint32_t i = 0; i < h->table[story::PLACES].count; ++i)
        if (p[i].room != story::NO_ROOM && p[i].room >= n) n = p[i].room + 1;
    return n;
}
int playing_opened(const Playing *p, Form placed) { return (p->game.story.placed_now(placed).flags & story::OPEN) != 0; }
int playing_visible(const Playing *p, Form placed) { return p->game.story.visible(placed); }
// Whether the player is in this trigger, as the game believes; -1: it is not here.
int playing_inside(const Playing *p, Form trigger) {
    for (int i = 0; i < p->game.trigger_count; ++i)
        if (p->game.triggers[i].form == trigger) return p->game.triggers[i].inside & 1;
    return -1;
}
// 0: not in the list of those who are here; 1 stands, 2 sits, 3 lies.
int playing_walker(const Playing *p, Form who, float *feet, float *yaw) {
    for (const play::Walker &w : p->game.people.list)
        if (w.who == who && who) {
            memcpy(feet, w.body.feet, sizeof w.body.feet);
            *yaw = w.body.yaw;
            return 1 + w.sits;
        }
    return 0;
}
// How many there are; `i` below 0: only that.
// Whether what stands there is still heard by itself.
bool playing_there(const Playing *p, Form placed) {
    const There t = play::things_there(p->game);
    return t.is(t.who, placed);
}
int playing_happens(const Playing *p, int i, uint32_t *what) {
    if (i >= 0) what[0] = p->game.happens[i].cue, what[1] = p->game.happens[i].what, what[2] = p->game.happens[i].mine;
    return p->game.happen_count;
}
void playing_heard(const Playing *p, int i, uint32_t *what) {
    const play::Heard &h = p->game.heard[i];
    what[0] = h.kind, what[1] = h.who, what[2] = h.clip;
}
struct PlayingFight { // as in playing.rs
    int32_t weapon, loaded, spare, out, shots, hits, rays, foes, met, sparks, held;
    float health, most;
    int32_t hidden, known, low;
    float guard;
    int32_t strikes, borne;
    int32_t helped; // 37.4: shots whose middle the little help without the lock moved
};
void playing_fight(const Playing *p, PlayingFight *f) {
    const play::Game &g = p->game;
    const play::Battle &b = g.battle;
    const Form me = play::player(g);
    *f = {b.arms.item, b.arms.loaded, g.hud.spare, b.arms.out, int(b.shots), int(b.hits), int(b.rays), 0, b.met, 0, p->scene.has_held, g.story.value(me, story::HEALTH), g.story.health_most(me), int(b.hidden), g.hud.known, g.me.low, b.arms.guard, b.arms.lands > 0 || b.arms.swing > 0, int(b.borne), int(b.helped)};
    for (const play::Foe &e : b.foes) f->foes += e.enemy != 0;
    for (const play::Spark &s : b.sparks) f->sparks += s.life > 0;
}
// --- what is thrown ---
int playing_throw(Playing *p, Form item, Form by, const float *from, const float *dir, float speed) { return play::blast_throw(p->game, item, by, from, dir, speed); }
void playing_burst(Playing *p, Form item, Form by, const float *at) { play::blast_at(p->game, item, by, at, nullptr); }
// Only what flies goes on; in another room as long as `room` is not null.
void playing_fly(Playing *p, const void *room, float seconds) {
    play::Game &g = p->game;
    const RoomHeader *was = g.room;
    if (room) g.room = static_cast<const RoomHeader *>(room);
    g.happen_count = 0;
    play::blast_step(g, seconds);
    g.room = was;
}
// Where it is, how fast, FLIES ROLLS or LIES, and the seconds of its fuse, below 0 when it does not burn. Its item; 0: there is none in this place.
int playing_flying(const Playing *p, int i, float *out) {
    if (i >= play::FLYING) return -1;
    const play::Flying &f = p->game.battle.flying[i];
    memcpy(out, f.at, sizeof f.at), memcpy(out + 3, f.speed, sizeof f.speed);
    out[8] = float(i), out[6] = f.state, out[7] = f.lit ? f.left : -1;
    return f.item;
}
play::Quick *playing_quick(Playing *p) { return &p->game.menus.quick; }
// As a player does it in the bag: this one, then what else works, as long as there are places; and for up what heals best.
void playing_choose(Playing *p, Form first) {
    play::Game &g = p->game;
    play::Quick &q = g.menus.quick;
    const Form me = play::player(g);
    q = {{}, menus_cure(g.story), 0, q.told};
    int n = 0;
    if (first) q.weapon[n++] = first;
    for (int i = 0; i < g.story.state->held && n < play::QUICK; ++i) {
        const Form f = g.story.state->item[i].item;
        if (g.story.state->item[i].who == me && f != first && play::quick_usable(g.story, f)) q.weapon[n++] = f;
    }
}
void playing_give(Playing *p, Form item, int n) { p->game.story.give(play::player(p->game), item, n); }
int playing_notes(const Playing *p) { return p->game.menus.notes; }
int playing_note_told(const Playing *p) {
    for (int i = 0; i < p->game.menus.notes; ++i)
        if (p->game.menus.note[i].kind == 14) return int(p->game.menus.note[i].number);
    return -1;
}
struct PlayingRest { // as in playing.rs
    float hour, days;
    int32_t sleeps, goes, asked, left, refused[2];
};
static float &global(const Playing *p, story::Known which) {
    const story::Story &s = p->game.story;
    return s.globals[s.index(story::table<Form>(s.file, story::KNOWN)[which])];
}
void playing_rest(const Playing *p, PlayingRest *r) {
    const Menus::Hours &h = p->game.menus.hours;
    *r = {global(p, story::HOUR), global(p, story::DAYS), h.sleeps, h.goes, h.asked, h.left, {play::rest_refused(p->game, false), play::seat_of(p->game) ? play::rest_refused(p->game, true) : 0}};
}
void playing_clock(Playing *p, float hour, float days) { global(p, story::HOUR) = hour, global(p, story::DAYS) = days; }
void playing_controls(Playing *p, int held) { p->game.story.state->player.held_controls = uint16_t(held); }
void playing_look_at(Playing *p, Form placed) { p->game.story.activate(placed, play::player(p->game)); }
void playing_carried(const Playing *p, float out[3]) {
    const story::Form me = play::player(p->game);
    out[0] = p->game.story.carried(me), out[1] = p->game.story.value(me, story::CARRY_WEIGHT);
    out[2] = float(p->game.menus.notes ? p->game.menus.note[0].kind : 255);
}
void playing_enemies(Playing *p, Form who) { p->game.story.fight(who, play::player(p->game)); }
void playing_peace(Playing *p, Form who) { p->game.story.peace(who); }
void playing_wait(Playing *p, Form who, int waits) {
    if (play::Walker *w = play::people_find(p->game, who)) w->waits = waits != 0;
}
int playing_hud_rounds(const Playing *p) { return p->game.hud.rounds; }
void playing_mate(Playing *p, Form who) { p->game.story.placed_now(who).flags |= story::MATE; }
void playing_hold(Playing *p, Form who, const float *feet) {
    if (play::Walker *w = play::people_find(p->game, who)) memcpy(w->body.feet, feet, sizeof w->body.feet);
}
void playing_moves(Playing *p, Form who, const float *feet) {
    memcpy(p->game.story.placed_now(who).at, feet, 3 * sizeof *feet);
    playing_hold(p, who, feet);
}
// Lets them fall from there.
void playing_drop(Playing *p, Form who, const float *feet) {
    if (play::Walker *w = play::people_find(p->game, who)) memcpy(w->body.feet, feet, sizeof w->body.feet), w->body.grounded = false;
}
void playing_hold_yaw(Playing *p, Form who, const float *feet, float yaw) {
    if (play::Walker *w = play::people_find(p->game, who)) {
        memcpy(w->body.feet, feet, sizeof w->body.feet);
        w->body.yaw = yaw;
    }
}
int playing_arrive(Playing *p, Form place, const float *at) { return play::play_go(p->game, place, at, 0); }
int playing_go(Playing *p, Form place) {
    const float at[3] = {};
    return play::play_go(p->game, place, at, 0);
}
void playing_forget(Playing *p) {
    for (play::Flying &f : p->game.battle.flying) f.item = 0;
}
uint32_t playing_blasts(const Playing *p) { return p->game.battle.blasts; }
// `count` blasts, each half a second after the one before, and `age` seconds after the last what is seen of them from `eye`: ten numbers for
// each picture (where, half its width, colour and strength, whether it adds light). `covers`: how often they fill the whole picture. Returns
// how many there are, and more than 0xffff when anything else in the fight was changed.
uint32_t playing_fireballs(uint32_t which, uint32_t count, float damage, float age, float step, const float *at, const float *eye, float yaw, float pitch, float *covers, float *out) {
    play::Battle *b = new play::Battle(), *was = new play::Battle();
    Scene *scene = new Scene();
    Glow glow;
    glow_even(glow, RoomSpot{{100, 90, 80}, 255, {}, 0});
    b->blasts = was->blasts = which;
    for (uint32_t i = 0; i < count; ++i) {
        const float where[3] = {at[0] + 100 * float(i), at[1], at[2]};
        for (float left = i ? 0.5f : 0; left > 0; left -= step) play::fireballs_step(*b, fminf(step, left));
        play::fireball_at(*b, where, damage);
    }
    for (float left = age; left > 0; left -= step) play::fireballs_step(*b, fminf(step, left));
    scene->camera.eye[0] = eye[0], scene->camera.eye[1] = eye[1], scene->camera.eye[2] = eye[2], scene->camera.yaw = yaw, scene->camera.pitch = pitch;
    play::fireballs_show(*b, glow, *scene);
    const View v = view_of(scene->camera);
    uint32_t n = scene->sprite_count;
    *covers = 0;
    for (uint32_t i = 0; i < n; ++i) {
        const Sprite &s = scene->sprites[i];
        const float to[3] = {s.at[0] - eye[0], s.at[1] - eye[1], s.at[2] - eye[2]}, far = fmaxf(v.ahead[0] * to[0] + v.ahead[1] * to[1] + v.ahead[2] * to[2], VIEW_NEAR);
        const float *c = &out[i * 10];
        *covers += fminf(2 * s.size * v.scale_x / far / SCREEN_WIDTH, 1.0f) * fminf(2 * s.size * v.scale_y / far / SCREEN_HEIGHT, 1.0f);
        memcpy(&out[i * 10], s.at, 12), out[i * 10 + 3] = s.size;
        for (int k = 0; k < 4; ++k) out[i * 10 + 4 + k] = s.color[k];
        out[i * 10 + 8] = s.add, out[i * 10 + 9] = c[0] == c[0] ? float(s.texture) : -1;
    }
    memcpy(b->fireballs, was->fireballs, sizeof b->fireballs);
    if (memcmp(b, was, sizeof *b)) n |= 0x10000;
    delete b, delete was, delete scene;
    return n;
}
// What a line meets: 0 nothing, 1 the room, 2 a thing, 3 somebody. `by` is left out. The distance.
int playing_strike(Playing *p, const float *from, const float *dir, float reach, Form by, float spare, float *distance, int *form) {
    const play::Struck s = play::strike(p->game, from, dir, reach, by, spare);
    *distance = s.distance, *form = s.form;
    return s.what;
}
int playing_head(Playing *p, const float *from, const float *dir, Form by) { return play::strike(p->game, from, dir, 4000, by).head; }
// How somebody fights (play::Foe): what they do, rounds in the weapon.
int playing_foe(const Playing *p, Form who, int *loaded) {
    const play::Foe *f = play::minds_of(p->game, who);
    *loaded = f ? f->loaded : 0;
    return f ? f->doing : 0;
}
// The pellets of one shot, straight down in front of the player.
void playing_shoot(Playing *p, Form item, int pellets) {
    play::Game &g = p->game;
    const float from[3] = {g.me.feet[0], g.me.feet[1], g.me.feet[2] + 60}, down[3] = {0, 0, -1};
    for (int i = 0; i < pellets; ++i) play::strike_hits(g, play::strike(g, from, down, 500, play::player(g), 0), play::player(g), *g.story.weapon(item), nullptr);
}
// It hits somebody's body.
void playing_hits(Playing *p, Form who, Form by, Form item) {
    play::Game &g = p->game;
    play::Struck s = {play::Struck::PERSON, false, who, 50, {g.me.feet[0], g.me.feet[1], g.me.feet[2]}, {0, 0, 1}};
    play::strike_hits(g, s, by, *g.story.weapon(item), nullptr);
}
void playing_line(Playing *p, float reach, float *from, float *dir) { play::weapon_line(p->game, reach, from, dir); }
// 37.4: from now the input a test gives is taken as what a bot writes (`Input::from_pad` false), as the errands' is.
void playing_not_pad(Playing *p, int32_t on) { p->not_pad = on != 0; }
// 37.4: where the middle of the player's shot of the reach `reach` goes (`weapon_helped`): 1 and `to`, or 0: it stays where the crosshair is.
int32_t playing_helped(Playing *p, int32_t from_pad, float reach, float *to) {
    play::Game &g = p->game;
    float from[3], dir[3];
    play::weapon_line(g, reach, from, dir);
    const play::Arms &a = g.battle.arms;
    const story::Weapon &w = *g.story.weapon(a.item);
    const story::Ammo *rounds = g.story.rounds(a.rounds);
    const int pellets = rounds && rounds->pellets ? rounds->pellets : w.pellets;
    return play::weapon_helped(g, from_pad != 0, from, dir, reach, pellets > 1 ? 0.0f : 3.0f, to) ? 1 : 0;
}
// --- saves (runtime/play/save.h, keeper.h) ---
uint32_t playing_story_size(const Playing *p) { return story::Story::needs(p->game.story.file); }
// The state itself, for comparing.
const void *playing_story_at(const Playing *p) { return p->game.story.state; }
// 0: not now. `to` has room for save_most.
uint32_t playing_save(const Playing *p, uint32_t story, void *to) {
    static thread_local uint32_t table[LZ4_TABLE];
    if (!play::save_can(p->game)) return 0;
    void *work = calloc(playing_story_size(p) / 16 + 1, 16);
    const uint32_t bytes = play::save_make(p->game, story, to, work, table);
    free(work);
    return bytes;
}
uint32_t playing_save_most(uint32_t state) { return play::save_most(state); }
bool playing_save_good(const void *from, uint32_t bytes, uint32_t story, uint32_t state) { return play::save_good(from, bytes, story, state); }
void playing_save_number(void *save, uint32_t serial) { play::save_number(*static_cast<play::SaveHeader *>(save), serial); }
// As after a new start of the console: only the player of code still knows what it has done.
void playing_take(Playing *p, const void *from) {
    const story::Header *file = p->game.story.file;
    void *work = calloc(playing_story_size(p) / 16 + 1, 16);
    memset(p->memory, 0xa5, play::play_needs(file));
    const auto used = p->game.used, met = p->game.battle.met;
    play::save_take(p->game, file, p->memory, from, work);
    p->game.used = used, p->game.battle.met = met;
    free(work);
    p->worn = -1;
}
// The title over what is there, as the console begins.
void playing_title(Playing *p) { menus_open(p->game.menus, Page::TITLE); }
// 49.1: a new game over one that was begun, as ee/game.cpp does it after Leave to the title.
void playing_again(Playing *p) {
    const story::Header *file = p->game.story.file;
    memset(p->memory, 0xa5, play::play_needs(file));
    const auto used = p->game.used, met = p->game.battle.met;
    play::play_again(p->game, p->game.menus, file, p->memory);
    p->game.used = used, p->game.battle.met = met;
    p->worn = -1;
}
// A file of a card: its bytes, or -1: there is none.
int playing_card_file(const Playing *p, int card, int file, const uint8_t **at) {
    const PlayingCard &c = p->cards[card];
    *at = c.files[file].data();
    return c.has[file] ? int(c.files[file].size()) : -1;
}
void playing_card_put(Playing *p, int card, int file, const uint8_t *from, uint32_t bytes) {
    PlayingCard &c = p->cards[card];
    c.there = c.has[file] = true;
    c.files[file].assign(from, from + bytes);
}
// The first slot has a card as it comes from the shop: not formatted.
void playing_card_new(Playing *p) { p->cards[0] = {true, {}, true, {}}; }
void playing_card_clear(Playing *p, int card) { p->cards[card] = {}; }
bool playing_card_raw(const Playing *p) { return p->cards[0].raw; }
// Test helpers driving the real play::saves_step state machine and keeper ops.
bool playing_title_saves_step(Playing *p, int choice, int pick, int ask, bool pic_busy) {
    p->game.menus.ask = uint8_t(ask);
    p->game.menus.pick = uint8_t(pick);
    const bool loaded = play::saves_step(p->saves, p->game, Choice(choice), pic_busy);
    if (play::CardDo d; play::keeper_next(p->saves.keeper, d)) play::keeper_told(p->saves.keeper, card_does(p->cards[d.card], d));
    return loaded;
}
void playing_title_list_start(Playing *p) { play::keeper_list(p->saves.keeper); }
void playing_title_prefetch_finish(Playing *p, bool was_list) {
    if (was_list && !play::keeper_works(p->saves.keeper)) {
        p->saves.keeper.news = play::CardNews::NOTHING;
        p->saves.keeper.stands = play::CardNews::NOTHING;
    }
}
bool playing_keeper_works(const Playing *p) { return play::keeper_works(p->saves.keeper); }
int32_t playing_menu_card(const Playing *p) { return int32_t(p->game.menus.card); }
int32_t playing_menu_listed(const Playing *p) { return p->game.menus.cards.count; }
void playing_menu_card_set(Playing *p, int32_t news) { p->game.menus.card = play::CardNews(news); }
uint32_t playing_title_last_serial(const Playing *p) { return p->saves.keeper.last; }
void playing_options(Playing *p, uint8_t *five, int32_t set) {
    Options &o = p->game.menus.options;
    if (set) o = {five[0], five[1] != 0, five[2] != 0, five[3], five[4], o.shake, o.hints, o.lock, o.level, o.day_night};
    five[0] = o.turning, five[1] = o.swapped, five[2] = o.subtitles, five[3] = o.effects, five[4] = o.music;
}
// After death: 0 nothing is said, 1 that one is back at the last calm moment, 2 at what one saved.
int playing_said_dead(const Playing *p) { return menus_says_died(p->game.menus) ? 1 + p->game.by_hand : 0; }
// The next calm moment is kept (runtime/play/keep.cpp).
void playing_keep(Playing *p) { p->game.save = true; }
void playing_hurt_limb(Playing *p, int limb, float points) { p->game.story.aims = true, p->game.story.hurt_limb(play::player(p->game), limb, points); }
void playing_hurt(Playing *p, float amount) { p->game.story.hurt(play::player(p->game), amount, 0); }
void playing_award(Playing *p, float experience) { p->game.story.award(experience); }
// A variable of the script of what is placed.
float playing_own(const Playing *p, Form placed, int which) {
    const story::Story &s = p->game.story;
    const uint16_t i = story::table<story::Placed>(s.file, story::PLACED)[s.index(placed)].instance;
    return s.variables[story::table<story::Instance>(s.file, story::INSTANCES)[i].first_variable + which];
}
// Where something is now.
void playing_place(const Playing *p, Form placed, float *at) { memcpy(at, p->game.story.placed_now(placed).at, 3 * sizeof *at); }
Form playing_square(const Playing *p, Form placed) { return p->game.story.placed_now(placed).place; }
void playing_put(Playing *p, const float *feet) { memcpy(p->game.me.feet, feet, sizeof p->game.me.feet); }
// 37.4: the view looks this way from now on, as exactly as a crosshair can be put beside somebody.
void playing_turn_to(Playing *p, float yaw, float pitch) { p->game.me.yaw = yaw, p->game.me.pitch = pitch; }
// 37.4: how fast the player went in the last picture (`Game::pace`): standing, walking or running.
float playing_pace(const Playing *p) { return p->game.pace; }
void playing_plans(Playing *p, Form who) { p->game.story.choose_package(who); }
// As AddScriptPackage does it.
void playing_order(Playing *p, Form who, Form package) {
    story::PersonNow &n = *p->game.story.person(who);
    n.ordered = package, n.done = 0;
    p->game.story.choose_package(who);
}
uint32_t playing_deaths(const Playing *p) { return p->game.deaths; }
float playing_learned(const Playing *p, int what) { const story::Player &me = p->game.story.state->player; return what ? me.experience : float(me.level); }
// Who the player has become: a value as it is now, which skills are marked, whether a perk or a trait is there (its number, else 0), and the name.
float playing_is(const Playing *p, int value) { return p->game.story.value(play::player(p->game), value); }
int playing_mark(const Playing *p, int i) { return p->game.story.state->player.tags[i]; }
uint32_t playing_has(const Playing *p, uint32_t i) {
    const story::Story &s = p->game.story;
    if (i >= story::count(s.file, story::PERKS)) return ~0u;
    return s.perks[i] ? s.forms[story::table<story::Perk>(s.file, story::PERKS)[i].form].id : 0;
}
const char *playing_name(const Playing *p) { return p->game.story.state->player.name; }
// Whom somebody fights, and what is left of their health.
int playing_enemy(const Playing *p, Form who, float *health) {
    const story::PersonNow *n = p->game.story.person(who);
    *health = p->game.story.value(who, story::HEALTH);
    return n ? n->enemy : 0;
}
// How somebody else fights: seconds of its guard, until its blow lands, and until the next.
void playing_beats(const Playing *p, Form who, float *how) {
    if (const play::Foe *f = play::minds_of(p->game, who)) how[0] = f->guard, how[1] = f->lands, how[2] = f->wait;
}
void playing_value(Playing *p, int value, float to) { p->game.story.set_value(play::player(p->game), value, to); }
void playing_spend(Playing *p, float points) { p->game.story.change_damage(play::player(p->game), story::ACTION_POINTS, points); }
void playing_perk(Playing *p, Form perk) { p->game.story.set_perk(perk, true); }
// Somebody is hurt by nobody; the story switches somebody on or off.
void playing_wound(Playing *p, Form who, float amount) { p->game.story.hurt(who, amount, 0); }
void playing_show(Playing *p, Form who, int on) { p->game.story.show(who, on != 0); }
void playing_kill(Playing *p, Form who) { p->game.story.hurt(who, 100000.0f, play::player(p->game)); }
// The points of the body of somebody who is here, x y z 1 each. How many.
int playing_points(const Playing *p, Form who, float (*out)[4]) {
    const play::Walker *found = gait_walker(p, who);
    if (!found || !found->who) return 0;
    Bone bones[ACTOR_BONES];
    if (!play::people_bones_visual(*found, bones)) return 0;
    actor_points(found->file, bones, out);
    return int(found->file->points);
}
// How far along a line the skin of anybody but `by` is, found the slow way: everybody's every triangle. -1: nowhere.
float playing_skins(const Playing *p, const float *from, const float *dir, Form by) {
    float least = -1;
    for (const play::Walker &w : p->game.people.list) {
        Bone bones[ACTOR_BONES];
        alignas(16) float points[ACTOR_POINTS][4];
        if (!w.who || w.who == by || !p->game.story.visible(w.who) || !play::people_bones(w, bones)) continue;
        actor_points(w.file, bones, points);
        const uint16_t *index = actor_table<uint16_t>(w.file, w.file->index_offset);
        for (uint32_t c = 0; c + 2 < w.file->corners; c += 3) {
            const float *a = points[index[c]], *b = points[index[c + 1]], *d = points[index[c + 2]];
            // The line goes round all three edges the same way (its volume with each edge).
            double e[3][3], v[3];
            const float *at[3] = {a, b, d};
            for (int i = 0; i < 3; ++i)
                for (int k = 0; k < 3; ++k) e[i][k] = double(at[i][k]) - double(from[k]);
            for (int i = 0; i < 3; ++i) {
                const double *x = e[(i + 1) % 3], *y = e[(i + 2) % 3];
                v[i] = dir[0] * (x[1] * y[2] - x[2] * y[1]) + dir[1] * (x[2] * y[0] - x[0] * y[2]) + dir[2] * (x[0] * y[1] - x[1] * y[0]);
            }
            const double all = v[0] + v[1] + v[2];
            if (fabs(all) < 1e-3 || v[0] / all < 0 || v[1] / all < 0 || v[2] / all < 0) continue;
            double far = 0;
            for (int i = 0; i < 3; ++i)
                for (int k = 0; k < 3; ++k) far += v[i] / all * e[i][k] * double(dir[k]);
            if (far >= 0 && (least < 0 || far < double(least))) least = float(far);
        }
    }
    return least;
}
// How loud the line is, as the outside tells it. And what the last picture showed of somebody: mouth and eyes, and the turn of the head.
void playing_mouth(Playing *p, float loud) { p->game.mouth = loud; }
// What the console tells of the line: how many seconds of its recording are still to be heard.
void playing_voice(Playing *p, float left) { p->game.voice_left = left; }
bool playing_life(const Playing *p, Form who, float *out) {
    for (uint32_t i = 0; i < p->scene.actor_count; ++i) {
        const Actor &a = p->scene.actors[i];
        if (a.who >= play::PEOPLE || p->game.people.list[a.who].who != who) continue;
        const Gaze &g = p->game.life.list[a.who].gaze;
        const play::Gesture &h = p->game.life.list[a.who].gesture;
        out[0] = a.open, out[1] = a.shut, out[2] = g.yaw, out[3] = g.pitch, out[4] = h.act, out[5] = h.weight;
        return true;
    }
    return false;
}
// The pose that the last picture shows of somebody: for each bone x y z w and its place. How many bones.
int playing_shown(const Playing *p, Form who, float (*out)[8]) {
    for (uint32_t i = 0; i < p->scene.actor_count; ++i) {
        const Actor &a = p->scene.actors[i];
        const bool player = a.who == play::PEOPLE;
        if (player ? who != play::player(p->game) : (a.who >= play::PEOPLE || p->game.people.list[a.who].who != who)) continue;
        const uint32_t n = (player ? p->game.behind.body.file : p->game.people.list[a.who].file)->bones;
        memcpy(out, a.pose, n * sizeof *out);
        return int(n);
    }
    return 0;
}
// The player's own body as the last picture shows it: its feet and its head on the screen, from the middle, x y each; 1 when it faces the camera; and which it is.
bool playing_mirror(const Playing *p, float *out) {
    const View v = view_of(p->scene.camera);
    for (uint32_t i = 0; i < p->scene.actor_count; ++i) {
        const Actor &a = p->scene.actors[i];
        if (a.who != play::PEOPLE) continue;
        for (int k = 0; k < 2; ++k) {
            const float *eye = p->scene.camera.eye, d[3] = {a.feet[0] - eye[0], a.feet[1] - eye[1], a.feet[2] - eye[2] + float(k) * p->game.behind.body.file->height};
            out[2 * k] = dot(d, v.right) / dot(d, v.ahead) * v.scale_x, out[2 * k + 1] = dot(d, v.up) / dot(d, v.ahead) * v.scale_y;
        }
        out[4] = -(cosf(a.yaw) * v.ahead[0] + sinf(a.yaw) * v.ahead[1]);
        out[5] = float(p->worn);
        return true;
    }
    return false;
}
float playing_blink(uint32_t clock, uint32_t number) { return play::life_blink(clock, number); }
void playing_standing(const float *at, const float *turn, float *axis) {
    const Frame f = play::standing(at, turn);
    memcpy(axis, f.axis, sizeof f.axis);
}
// --- read-only inspection for camera, talk, dead, and held-weapon tests ---
void playing_scene_camera(const Playing *p, float *out) {
    const Camera &c = p->scene.camera;
    memcpy(out, c.eye, sizeof c.eye);
    out[3] = c.yaw, out[4] = c.pitch, out[5] = c.roll, out[6] = c.closer;
}
int playing_panel_top(const Playing *p) {
    int top = SCREEN_HEIGHT;
    const bool talks = p->game.story.state->talk.who != 0;
    for (uint32_t i = 0; i < p->scene.quads.count; ++i) {
        const Quad &q = p->scene.quads.list[i];
        if (talks && (q.x != 0 || q.y <= 0 || q.width != UI_WIDTH || q.height <= 2 || q.height >= UI_HEIGHT)) continue;
        if (q.y < top) top = q.y;
    }
    return top;
}
int playing_talker(const Playing *p) { return p->game.story.state->talk.who; }
int playing_face(const Playing *p, Form who, float *out) {
    for (const play::Walker &w : p->game.people.list) {
        if (!w.who || w.who != who) continue;
        play::people_face(w, out);
        return 1;
    }
    return 0;
}
int playing_walkers(const Playing *p, int32_t *ids, float *geom, int most) {
    int n = 0;
    for (const play::Walker &w : p->game.people.list) {
        if (!w.who || n >= most) continue;
        ids[n] = w.who;
        geom[n * 7 + 0] = w.body.feet[0];
        geom[n * 7 + 1] = w.body.feet[1];
        geom[n * 7 + 2] = w.body.feet[2];
        geom[n * 7 + 3] = w.body.yaw;
        geom[n * 7 + 4] = w.file ? w.file->height : 0.0f;
        geom[n * 7 + 5] = float(w.sits);
        geom[n * 7 + 6] = w.down;
        ++n;
    }
    return n;
}
int playing_held_check(const Playing *p, Form who, float *out) {
    // out: [0..3] R Hand pos, [3..6] Weapon bone pos, [6..9] drawn held thing pos (if any), [9] drawn flag
    for (uint32_t i = 0; i < play::PEOPLE; ++i) {
        const play::Walker &w = p->game.people.list[i];
        if (!w.who || w.who != who) continue;
        Bone bones[ACTOR_BONES];
        if (!play::people_bones_visual(w, bones)) return 0;
        const ActorBone *b = actor_table<ActorBone>(w.file, w.file->bone_offset);
        int rh = -1, wb = -1;
        for (uint32_t k = 0; k < w.file->bones; ++k) {
            if (b[k].name == 14) rh = int(k);
            if (b[k].role == BONE_WEAPON) wb = int(k);
        }
        if (rh < 0 || wb < 0) return 0;
        memcpy(out, bones[rh].column[3], 12);
        memcpy(out + 3, bones[wb].column[3], 12);
        out[9] = 0.0f;
        // Check if people_hold emitted a weapon thing for this walker's foe weapon
        const play::Foe &f = p->game.battle.foes[i];
        if (f.who == w.who && f.enemy && f.weapon && w.down <= 0) {
            const uint32_t part = p->game.story.weapon(f.weapon)->part;
            float best = 1e30f;
            for (uint32_t t = 0; t < p->scene.thing_count; ++t) {
                if (p->scene.things[t].part != part) continue;
                const float *at = p->scene.things[t].frame.at;
                const float dx = at[0] - out[0], dy = at[1] - out[1], dz = at[2] - out[2];
                const float d2 = dx * dx + dy * dy + dz * dz;
                if (d2 < best) best = d2, memcpy(out + 6, at, 12), out[9] = 1.0f;
            }
        }
        return 1;
    }
    return 0;
}
int playing_sprites(const Playing *p, float *out, int most) {
    const int n = int(p->scene.sprite_count) < most ? int(p->scene.sprite_count) : most;
    for (int i = 0; i < n; ++i) {
        const Sprite &s = p->scene.sprites[i];
        out[i * 6 + 0] = s.at[0];
        out[i * 6 + 1] = s.at[1];
        out[i * 6 + 2] = s.at[2];
        out[i * 6 + 3] = s.size;
        out[i * 6 + 4] = float(s.texture);
        out[i * 6 + 5] = float(s.color[3]) / 128.0f;
    }
    return n;
}
int playing_ray_room(const Playing *p, const float *from, const float *dir, float reach, float *dist, float *normal) {
    RayHit hit;
    if (!ray_room(p->game.room, from, dir, reach, hit)) return 0;
    *dist = hit.distance;
    memcpy(normal, hit.normal, 12);
    return 1;
}
int playing_solid_count(const Playing *p) { return p->game.solid_count; }
int playing_solid_box(const Playing *p, int i, float *at, float *axis, float *low, float *high) {
    if (i < 0 || i >= p->game.solid_count) return 0;
    const play::Solid &s = p->game.solids[i];
    if (!p->game.story.visible(s.form)) return 0;
    const Frame f = play::frame_of(p->game, s);
    memcpy(at, f.at, 12);
    memcpy(axis, f.axis, 36);
    memcpy(low, s.low, 12);
    memcpy(high, s.high, 12);
    return 1;
}
int playing_thing_boxes(const Playing *p, int32_t *ids, float *boxes, int most) {
    // All visible placed things in g.here with a model part (including non-solid rocks/props)
    const story::Placed *all = story::table<story::Placed>(p->game.story.file, story::PLACED);
    const uint32_t parts = p->game.models ? p->game.models->parts : 0;
    int n = 0;
    for (int i = 0; i < p->game.here_count && n < most; ++i) {
        const story::Placed &pl = all[p->game.here[i]];
        if (pl.model >= parts || !p->game.story.visible(pl.form)) continue;
        float low[3], high[3];
        if (!play::part_bounds(p->game.models, pl.model, low, high)) continue;
        const story::PlacedNow &now = p->game.story.placed[p->game.here[i]];
        const float turn[3] = {pl.turn[0], pl.turn[1], now.yaw};
        const Frame f = play::standing(now.at, turn);
        ids[n] = pl.form;
        boxes[n * 20 + 0] = float(pl.flags);
        boxes[n * 20 + 1] = float(pl.type);
        memcpy(boxes + n * 20 + 2, f.at, 12);
        memcpy(boxes + n * 20 + 5, f.axis, 36);
        memcpy(boxes + n * 20 + 14, low, 12);
        memcpy(boxes + n * 20 + 17, high, 12);
        ++n;
    }
    return n;
}
float playing_rest_probe(Playing *p, Form who, int null_room, int waits) {
    play::Walker *w = play::people_find(p->game, who);
    if (!w) return -1.0f;
    const RoomHeader *room = p->game.room;
    const bool was_waits = w->waits;
    if (null_room) p->game.room = nullptr;
    w->waits = waits != 0;
    play::people_rest(p->game, *w);
    p->game.room = room;
    w->waits = was_waits;
    return w->ground[2];
}
// 24.2: last hit target state for tests.
void playing_hit_info(const Playing *p, int32_t *who, float *health, float *left, int32_t *dead) {
    *who = int32_t(p->game.battle.target);
    *health = p->game.battle.target_health;
    *left = p->game.battle.target_left;
    *dead = p->game.battle.target_dead ? 1 : 0;
}
// 24.2 / 24.3: live HUD target bar + cross ray counter + battle rays probe.
void playing_hud_bar(const Playing *p, char *name_out, uint32_t name_cap, float *health, int32_t *dead, uint8_t *tag, uint8_t *limb, float *fade, int32_t *locked, uint32_t *cross_rays, uint32_t *battle_rays) {
    if (name_cap) {
        if (p->game.hud.hit_name) {
            size_t n = strlen(p->game.hud.hit_name);
            if (n >= name_cap) n = name_cap - 1;
            memcpy(name_out, p->game.hud.hit_name, n);
            name_out[n] = 0;
        } else name_out[0] = 0;
    }
    *health = p->game.hud.hit_health;
    *dead = p->game.hud.hit_dead ? 1 : 0;
    *tag = p->game.hud.hit_tag;
    *limb = p->game.hud.hit_limb;
    *fade = float(p->game.hud.hit_tag_fade) / 255.0f;
    *locked = p->game.hud.locked ? 1 : 0;
    *cross_rays = p->game.cross_enemy.rays;
    *battle_rays = p->game.battle.rays;
}
void playing_set_hit_tag(Playing *p, uint8_t tag, uint8_t limb, float left) {
    p->game.battle.hit_tag = tag;
    p->game.battle.hit_limb = limb;
    p->game.battle.hit_tag_left = left;
}
int32_t playing_limb_strike_as(Playing *p, Form by, Form victim, uint8_t limb, float harm) {
    play::hit_target(p->game, victim, false, false);
    return play::limb_hurt(p->game, victim, by, limb, harm, 0) ? 1 : 0;
}
void playing_aim_view(Playing *p, float yaw, float pitch, int32_t armed) {
    p->game.me.yaw = yaw;
    p->game.me.pitch = pitch;
    p->game.battle.arms.out = armed != 0;
    if (armed) p->game.battle.arms.raise = 1.0f;
}
void playing_strike_as(Playing *p, Form by, Form victim, Form weapon) {
    const story::Weapon *w = p->game.story.weapon(weapon);
    if (!w) return;
    play::Struck s{play::Struck::PERSON, false, victim, 10.0f, {}, {0.0f, 0.0f, 1.0f}};
    if (const play::Walker *v = play::people_find(p->game, victim)) memcpy(s.at, v->body.feet, sizeof s.at);
    play::strike_hits(p->game, s, by, *w, nullptr);
}
// 24.4 / 24.5: shake inspection and event probes.
void playing_shake(const Playing *p, uint8_t *small, uint8_t *large, float *left) {
    *small = p->game.shake.small;
    *large = p->game.shake.large;
    *left = p->game.shake.left;
}
void playing_load_shake(const Playing *p, uint8_t *small, uint8_t *large) {
    *small = p->load_shake_max[0];
    *large = p->load_shake_max[1];
}
int32_t playing_shake_option(Playing *p, int32_t set, int32_t val) {
    if (set) p->game.menus.options.shake = val != 0, p->game.shake.enabled = val != 0;
    return p->game.menus.options.shake ? 1 : 0;
}
void playing_shake_fire(Playing *p) { play::shake_fire(p->game.shake); }
void playing_shake_hit(Playing *p, float fraction) { play::shake_hit(p->game.shake, fraction); }
void playing_shake_blast(Playing *p, float nearness) { play::shake_blast(p->game.shake, nearness); }
void playing_shake_event(Playing *p, uint8_t small, uint8_t large, float seconds) { play::shake_event(p->game.shake, small, large, seconds); }
// 24.11: closing page state and quest flag probe for tests.
int32_t playing_ended(const Playing *p) { return p->game.menus.ended ? 1 : 0; }
void playing_set_quest_flags(Playing *p, Form quest, uint8_t flags) {
    if (p->game.story.is(quest, story::Kind::QUEST)) p->game.story.quests[p->game.story.index(quest)].flags = flags;
}
// 24.9: in-fight hint probes and standalone table stepper.
int32_t playing_hints_option(Playing *p, int32_t set, int32_t val) {
    if (set) p->game.menus.options.hints = val != 0, p->game.hints.enabled = val != 0;
    return p->game.menus.options.hints ? 1 : 0;
}
void playing_hints_state(const Playing *p, uint8_t *learned, uint8_t *shown, float *idle0) {
    *learned = p->game.hints.learned;
    *shown = p->game.hud.fight_hint;
    *idle0 = p->game.hints.idle[0];
}
void *hints_table_new() {
    auto *h = new play::FightHints();
    play::hints_reset(*h);
    return h;
}
void hints_table_free(void *ptr) { delete static_cast<play::FightHints *>(ptr); }
void hints_table_set_flags(void *ptr, int32_t enabled, int32_t lock_enabled, uint8_t learned) {
    auto *h = static_cast<play::FightHints *>(ptr);
    h->enabled = enabled != 0;
    h->lock_enabled = lock_enabled != 0;
    h->learned = learned;
}
uint8_t hints_table_step(void *ptr, float dt, int32_t fighting, int32_t blocked, uint8_t cond, uint8_t used, uint8_t done) {
    return play::hints_step(*static_cast<play::FightHints *>(ptr), {dt, fighting != 0, blocked != 0, cond, used, done});
}
void hints_table_get(const void *ptr, uint8_t *learned, uint8_t *counts, uint8_t *reminded, float *idle) {
    const auto *h = static_cast<const play::FightHints *>(ptr);
    *learned = h->learned;
    memcpy(counts, h->count, sizeof h->count);
    *reminded = h->reminded;
    memcpy(idle, h->idle, sizeof h->idle);
}
void hints_table_set_idle(void *ptr, int32_t row, float seconds) {
    if (row >= 0 && row < play::FIGHT_HINTS) static_cast<play::FightHints *>(ptr)->idle[row] = seconds;
}
void playing_ragdolls(Playing *p, int on) { play::people_ragdolls(p->game, on != 0); }
int playing_ragdoll_strength(int set, int on) {
    if (set) RAGDOLL_STRENGTH_ON = on != 0;
    return RAGDOLL_STRENGTH_ON ? 1 : 0;
}
int playing_ragdoll_state(const Playing *p, Form who, int *info, float *pts) {
    // info: [0]=state, [1]=slot, [2]=seen_last, [3]=active_slots; pts: 16x3 positions
    int active = 0;
    for (const play::RagdollSlot &s : p->game.people.ragdolls) active += s.who != 0;
    info[0] = 0, info[1] = -1, info[2] = 0, info[3] = active;
    const play::Corpse *c = play::people_corpse(p->game.people, who);
    if (!c) return 0;
    info[0] = int(c->state), info[1] = c->slot == 0xff ? -1 : int(c->slot), info[2] = int(c->seen_last);
    if (pts) {
        if (c->data_slot < play::CORPSE_DATA_SLOTS) {
            memcpy(pts, p->game.people.corpse_data[c->data_slot].pts, sizeof(float) * 3 * RAGDOLL_POINTS);
        } else {
            memset(pts, 0, sizeof(float) * 3 * RAGDOLL_POINTS);
            const play::Walker *w = play::people_find(const_cast<play::Game &>(p->game), who);
            if (w && w->file && c->rest_slot < play::REST_POSE_SLOTS) {
                Joint pose[ACTOR_BONES];
                Bone bones[ACTOR_BONES];
                for (uint32_t j = 0; j < w->file->bones; ++j)
                    play::unpack_packed_joint(p->game.people.rest_poses[c->rest_slot][j], pose[j]);
                float seen[4];
                play::people_seen_visual(*w, seen);
                actor_bones(w->file, pose, actor_place(seen, seen[3]), bones);
                const ActorBone *b = actor_table<ActorBone>(w->file, w->file->bone_offset);
                int leg_slot = RAGDOLL_L_HIP;
                for (uint32_t j = 0; j < w->file->bones; ++j) {
                    if (b[j].parent == NO_PARENT) memcpy(pts + RAGDOLL_HIPS * 3, bones[j].column[3], 12);
                    else if (b[j].role == BONE_HEAD || b[j].name == 6) memcpy(pts + RAGDOLL_HEAD * 3, bones[j].column[3], 12);
                    else if (b[j].name == 1) memcpy(pts + RAGDOLL_SPINE * 3, bones[j].column[3], 12);
                    else if (b[j].name == 3) memcpy(pts + RAGDOLL_CHEST * 3, bones[j].column[3], 12);
                    else if (b[j].name == 8) memcpy(pts + RAGDOLL_L_SHOULDER * 3, bones[j].column[3], 12);
                    else if (b[j].name == 9) memcpy(pts + RAGDOLL_L_ELBOW * 3, bones[j].column[3], 12);
                    else if (b[j].name == 10) memcpy(pts + RAGDOLL_L_HAND * 3, bones[j].column[3], 12);
                    else if (b[j].name == 12) memcpy(pts + RAGDOLL_R_SHOULDER * 3, bones[j].column[3], 12);
                    else if (b[j].name == 13) memcpy(pts + RAGDOLL_R_ELBOW * 3, bones[j].column[3], 12);
                    else if (b[j].name == 14) memcpy(pts + RAGDOLL_R_HAND * 3, bones[j].column[3], 12);
                    else if (b[j].name == 0 && b[j].role == BONE_PLAIN && leg_slot <= RAGDOLL_R_FOOT)
                        memcpy(pts + (leg_slot++) * 3, bones[j].column[3], 12);
                }
            }
        }
    }
    return 1;
}
int playing_ragdoll_slot_probe(const Playing *p, Form who, int *bits, float *metrics, float *pts, float *radii) {
    // Returns 1 if `who` currently occupies an active RagdollSlot (before finishing to D1/REST).
    // bits: [0]=resting, [1]=active, [2]=touching, [3]=hits, [4]=head_up, [5]=chest_up, [6]=hip_bad, [7]=knee_bad, [8]=elbow_bad, [9]=stick_bad, [10]=drop_bad, [11]=begin_in_solid, [12]=steps
    // metrics: [0]=age, [1]=max_stick_err, [2]=hip_deg, [3]=knee_deg, [4]=deepest_in_solid
    const play::Corpse *c = play::people_corpse(p->game.people, who);
    if (!c || c->slot >= play::RAGDOLL_SLOTS) return 0;
    const Ragdoll &r = p->game.people.ragdolls[c->slot].body;
    memset(bits, 0, sizeof(int) * 13);
    memset(metrics, 0, sizeof(float) * 5);
    bits[0] = int(r.resting), bits[1] = int(r.active), bits[12] = int(r.steps);
    metrics[0] = r.age;
    for (int i = 0; i < RAGDOLL_POINTS; ++i) {
        memcpy(pts + i * 3, r.points[i].at, 12);
        radii[i] = r.points[i].radius;
    }
    static const float dirs[6][3] = {{1, 0, 0}, {-1, 0, 0}, {0, 1, 0}, {0, -1, 0}, {0, 0, 1}, {0, 0, -1}};
    int touching = 0, in_solid = 0;
    float deepest = 0.0f;
    for (int i = 0; i < RAGDOLL_POINTS; ++i) {
        if (!(r.inv_mass[i] > 0.0f)) continue;
        // Zero-move sphere probe: if any direction stops at 0.0f, check exact distance by binary search down from radius.
        bool blocked = false;
        if (p->game.room) {
            for (const auto &d : dirs) {
                if (ball_room(p->game.room, r.points[i].at, d, 0.25f, r.points[i].radius) <= 0.0f) {
                    blocked = true;
                    break;
                }
            }
            if (!blocked) {
                for (int s = 0; s < p->game.solid_count && !blocked; ++s) {
                    const play::Solid &sd = p->game.solids[s];
                    if (sd.open > 0.4f || !p->game.story.visible(sd.form)) continue;
                    const Frame f = play::frame_of(p->game, sd);
                    for (const auto &d : dirs) {
                        if (ball_box(f, sd.low, sd.high, r.points[i].at, d, 0.25f, r.points[i].radius) <= 0.0f) {
                            blocked = true;
                            break;
                        }
                    }
                }
            }
            if (blocked) {
                ++in_solid;
                float lo = 0.0f, hi = r.points[i].radius;
                for (int it = 0; it < 12; ++it) {
                    const float mid = 0.5f * (lo + hi);
                    bool b = false;
                    for (const auto &d : dirs)
                        if (ball_room(p->game.room, r.points[i].at, d, 0.01f, mid) <= 0.0f) { b = true; break; }
                    if (b) hi = mid;
                    else lo = mid;
                }
                const float pen = r.points[i].radius - hi;
                if (pen > deepest) deepest = pen;
            }
            // Touching within 0.6 u along any axis (room or closed solid, matching ragdoll_valid_rest).
            bool tch = false;
            for (const auto &d : dirs)
                if (ball_room(p->game.room, r.points[i].at, d, 0.6f, r.points[i].radius) < 0.6f) { tch = true; break; }
            if (!tch) {
                for (int s = 0; s < p->game.solid_count && !tch; ++s) {
                    const play::Solid &sd = p->game.solids[s];
                    if (sd.open > 0.4f || !p->game.story.visible(sd.form)) continue;
                    const Frame f = play::frame_of(p->game, sd);
                    for (const auto &d : dirs)
                        if (ball_box(f, sd.low, sd.high, r.points[i].at, d, 0.6f, r.points[i].radius) < 0.6f) { tch = true; break; }
                }
            }
            if (tch) ++touching;
        }
    }
    bits[2] = touching, bits[3] = int(r.stick_hits), bits[11] = in_solid;
    metrics[4] = deepest;
    float max_err = 0.0f;
    for (int s = 0; s < r.stick_count; ++s) {
        if (!r.sticks[s].structural) continue;
        const float *a = r.points[r.sticks[s].a].at, *b = r.points[r.sticks[s].b].at;
        const float d = sqrtf((a[0] - b[0]) * (a[0] - b[0]) + (a[1] - b[1]) * (a[1] - b[1]) + (a[2] - b[2]) * (a[2] - b[2]));
        const float e = fabsf(d / r.sticks[s].length - 1.0f);
        if (e > max_err) max_err = e;
    }
    metrics[1] = max_err;
    bits[4] = fabsf(r.points[RAGDOLL_HEAD].at[2] - r.points[RAGDOLL_HIPS].at[2]) > 30.0f;
    bits[5] = fabsf(r.points[RAGDOLL_CHEST].at[2] - r.points[RAGDOLL_HIPS].at[2]) > 25.0f;
    bits[9] = max_err > 0.05f;
    bits[10] = r.points[RAGDOLL_HIPS].at[2] < r.anchor[2] - 128.0f;
    return 1;
}
void playing_ragdoll_radii(float out[RAGDOLL_POINTS]) {
    memcpy(out, play::PEOPLE_RAGDOLL_RADII, sizeof play::PEOPLE_RAGDOLL_RADII);
}
int playing_middle_clear(const Playing *p, const float mid[3], float radius) {
    if (!p->game.room) return 0;
    static const float dirs[6][3] = {{1, 0, 0}, {-1, 0, 0}, {0, 1, 0}, {0, -1, 0}, {0, 0, 1}, {0, 0, -1}};
    for (const auto &d : dirs)
        if (ball_room(p->game.room, mid, d, 0.25f, radius) <= 0.0f) return 0;
    for (int s = 0; s < p->game.solid_count; ++s) {
        const play::Solid &sd = p->game.solids[s];
        if (sd.open > 0.4f || !p->game.story.visible(sd.form)) continue;
        const Frame f = play::frame_of(p->game, sd);
        for (const auto &d : dirs)
            if (ball_box(f, sd.low, sd.high, mid, d, 0.25f, radius) <= 0.0f) return 0;
    }
    return 1;
}
int playing_corpse_offsets(const Playing *p, Form who, float out[15]) {
    const play::Corpse *c = play::people_corpse(p->game.people, who);
    if (!c || c->data_slot >= play::CORPSE_DATA_SLOTS) return 0;
    const play::CorpseData &d = p->game.people.corpse_data[c->data_slot];
    memcpy(out + 0, d.head_off, 12);
    memcpy(out + 3, d.l_hand_off, 12);
    memcpy(out + 6, d.r_hand_off, 12);
    memcpy(out + 9, d.l_foot_off, 12);
    memcpy(out + 12, d.r_foot_off, 12);
    return 1;
}
// Runs one read-only ragdoll trial in the currently loaded room + solids using `PEOPLE_RAGDOLL_RADII`.
// `bits`: [0]=started, [1]=good_rest, [2]=begin_in_solid, [3]=touching, [4]=hits, [5]=head_up, [6]=chest_up,
//         [7]=hip_bad, [8]=knee_bad, [9]=elbow_bad, [10]=stick_bad, [11]=drop_bad, [12]=timeout, [13]=bad_stick_a, [14]=bad_stick_b, [15]=bad_pt_start
// `metrics`: [0]=age, [1]=max_stick_err, [2]=deepest_start, [3]=hips_dz, [4]=head_dz, [5]=chest_dz
void playing_ragdoll_drop_trial(const Playing *p, const float middle[3], const float in_pts[RAGDOLL_POINTS * 3], const float in_vel[RAGDOLL_POINTS * 3], int bits[16], float metrics[6], float out_pts[RAGDOLL_POINTS * 3]) {
    memset(bits, 0, sizeof(int) * 16);
    memset(metrics, 0, sizeof(float) * 6);
    bits[13] = bits[14] = bits[15] = -1;
    if (!p->game.room) return;
    static constexpr float MASS[RAGDOLL_POINTS] = {
        4.0f, 3.0f, 4.0f, 2.0f, 1.5f, 1.0f, 0.7f, 1.5f, 1.0f, 0.7f, 2.0f, 1.5f, 1.0f, 2.0f, 1.5f, 1.0f,
    };
    RagdollInput in[RAGDOLL_POINTS];
    for (int i = 0; i < RAGDOLL_POINTS; ++i) {
        memcpy(in[i].at, in_pts + i * 3, 12);
        memcpy(in[i].speed, in_vel + i * 3, 12);
        in[i].radius = play::PEOPLE_RAGDOLL_RADII[i];
        in[i].mass = MASS[i];
    }
    RagdollBox boxes[play::SOLIDS];
    int sn = 0;
    for (int i = 0; i < p->game.solid_count && sn < play::SOLIDS; ++i) {
        const play::Solid &sd = p->game.solids[i];
        if (sd.open > 0.4f || !p->game.story.visible(sd.form)) continue;
        boxes[sn].frame = play::frame_of(p->game, sd);
        memcpy(boxes[sn].low, sd.low, 12);
        memcpy(boxes[sn].high, sd.high, 12);
        ++sn;
    }
    const RagdollSolids solids{boxes, sn};
    Ragdoll r;
    const RagdollPush push{{middle[0], middle[1], middle[2]}, {0.0f, 0.0f, 0.0f}};
    if (!ragdoll_start(r, p->game.room, solids, middle, in, push)) return;
    bits[0] = 1;
    static const float dirs[6][3] = {{1, 0, 0}, {-1, 0, 0}, {0, 1, 0}, {0, -1, 0}, {0, 0, 1}, {0, 0, -1}};
    for (int i = 0; i < RAGDOLL_POINTS; ++i) {
        if (!(r.inv_mass[i] > 0.0f)) continue;
        bool blocked = false;
        for (const auto &d : dirs)
            if (ball_room(p->game.room, r.points[i].at, d, 0.25f, r.points[i].radius) <= 0.0f) { blocked = true; break; }
        for (int s = 0; s < sn && !blocked; ++s)
            for (const auto &d : dirs)
                if (ball_box(boxes[s].frame, boxes[s].low, boxes[s].high, r.points[i].at, d, 0.25f, r.points[i].radius) <= 0.0f) { blocked = true; break; }
        if (blocked) {
            ++bits[2];
            if (bits[15] < 0) bits[15] = i;
            float lo = 0.0f, hi = r.points[i].radius;
            for (int it = 0; it < 12; ++it) {
                const float md = 0.5f * (lo + hi);
                bool b = false;
                for (const auto &d : dirs)
                    if (ball_room(p->game.room, r.points[i].at, d, 0.01f, md) <= 0.0f) { b = true; break; }
                for (int s = 0; s < sn && !b; ++s)
                    for (const auto &d : dirs)
                        if (ball_box(boxes[s].frame, boxes[s].low, boxes[s].high, r.points[i].at, d, 0.01f, md) <= 0.0f) { b = true; break; }
                if (b) hi = md; else lo = md;
            }
            const float pen = r.points[i].radius - hi;
            if (pen > metrics[2]) metrics[2] = pen;
        }
    }
    for (int step = 0; step < 520; ++step) {
        if (ragdoll_rests(r)) break;
        ragdoll_step(r, p->game.room, solids, 1.0f / 60.0f);
    }
    bits[1] = ragdoll_good(r) ? 1 : 0;
    bits[4] = int(r.stick_hits);
    bits[12] = r.age >= RAGDOLL_MAX_TIME - 1e-4f ? 1 : 0;
    int touching = 0;
    for (int i = 0; i < RAGDOLL_POINTS; ++i) {
        memcpy(out_pts + i * 3, r.points[i].at, 12);
        if (!(r.inv_mass[i] > 0.0f)) continue;
        bool tch = false;
        for (const auto &d : dirs)
            if (ball_room(p->game.room, r.points[i].at, d, 0.6f, r.points[i].radius) < 0.6f) { tch = true; break; }
        for (int s = 0; s < sn && !tch; ++s)
            for (const auto &d : dirs)
                if (ball_box(boxes[s].frame, boxes[s].low, boxes[s].high, r.points[i].at, d, 0.6f, r.points[i].radius) < 0.6f) { tch = true; break; }
        if (tch) ++touching;
    }
    bits[3] = touching;
    float max_err = 0.0f;
    for (int s = 0; s < r.stick_count; ++s) {
        if (!r.sticks[s].structural) continue;
        const float *a = r.points[r.sticks[s].a].at, *b = r.points[r.sticks[s].b].at;
        const float d = sqrtf((a[0] - b[0]) * (a[0] - b[0]) + (a[1] - b[1]) * (a[1] - b[1]) + (a[2] - b[2]) * (a[2] - b[2]));
        const float e = fabsf(d / r.sticks[s].length - 1.0f);
        if (e > max_err) max_err = e, bits[13] = int(r.sticks[s].a), bits[14] = int(r.sticks[s].b);
    }
    metrics[0] = r.age;
    metrics[1] = max_err;
    metrics[3] = r.points[RAGDOLL_HIPS].at[2] - r.anchor[2];
    metrics[4] = fabsf(r.points[RAGDOLL_HEAD].at[2] - r.points[RAGDOLL_HIPS].at[2]);
    metrics[5] = fabsf(r.points[RAGDOLL_CHEST].at[2] - r.points[RAGDOLL_HIPS].at[2]);
    bits[5] = metrics[4] > 30.0f;
    bits[6] = metrics[5] > 25.0f;
    bits[10] = max_err > 0.05f;
    bits[11] = metrics[3] < -128.0f;
}
int playing_drawn_points(const Playing *p, Form who, float (*out)[4]) {
    for (uint32_t i = 0; i < p->scene.actor_count; ++i) {
        const Actor &a = p->scene.actors[i];
        if (a.who >= play::PEOPLE || p->game.people.list[a.who].who != who) continue;
        const play::Walker &w = p->game.people.list[a.who];
        Bone bones[ACTOR_BONES];
        actor_bones(w.file, a.pose, actor_place(a.feet, a.yaw), bones);
        actor_points(w.file, bones, out);
        return int(w.file->points);
    }
    return 0;
}
// Of the thighs and shins of who falls, as the last picture shows them: the sides of the bones in the world. 0: they do not fall, or are not in the picture.
int playing_ragdoll_legs(const Playing *p, Form who, float (*out)[9]) {
    const play::Corpse *c = play::people_corpse(p->game.people, who);
    if (!c || c->state != play::Corpse::FALLING || c->data_slot >= play::CORPSE_DATA_SLOTS) return 0;
    for (uint32_t i = 0; i < p->scene.actor_count; ++i) {
        const Actor &a = p->scene.actors[i];
        if (a.who >= play::PEOPLE || p->game.people.list[a.who].who != who) continue;
        const auto *file = p->game.people.list[a.who].file;
        Bone bones[ACTOR_BONES];
        actor_bones(file, a.pose, actor_place(a.feet, a.yaw), bones);
        constexpr int LEGS[4] = {RAGDOLL_L_HIP, RAGDOLL_L_KNEE, RAGDOLL_R_HIP, RAGDOLL_R_KNEE};
        for (int k = 0; k < 4; ++k)
            for (int j = 0; j < 9; ++j) out[k][j] = bones[p->game.people.corpse_data[c->data_slot].map[LEGS[k]]].column[j / 3][j % 3];
        return 1;
    }
    return 0;
}
void playing_kill_push(Playing *p, Form who, const float *at, const float *vel) {
    play::people_push_death(p->game, who, at, vel);
    p->game.story.placed_now(who).flags |= story::DEAD;
}
void playing_push_death(Playing *p, Form who, const float *at, const float *vel) {
    play::people_push_death(p->game, who, at, vel);
}
void playing_step_no_show(Playing *p, float dt) {
    if (p->game.travels) playing_load(p);
    Input none{};
    play::play_step(p->game, none, dt);
}
void playing_room_load(Playing *p, int room, const float *at, float yaw) {
    p->game.to_room = uint16_t(room);
    memcpy(p->game.arrival, at, 12);
    p->game.arrival_yaw = yaw;
    p->game.arrival_pitch = 0.0f;
    p->game.to = 0;
    playing_load(p);
}
void playing_kill_no_ground(Playing *p, Form who, float dt) {
    const RoomHeader *saved = p->game.room;
    p->game.room = nullptr;
    p->game.story.placed_now(who).flags |= story::DEAD;
    play::people_step(p->game, dt);
    p->game.room = saved;
}
void playing_step_no_ground(Playing *p, Form who, int seen_last, float dt) {
    const RoomHeader *saved = p->game.room;
    p->game.room = nullptr;
    if (play::Corpse *c = const_cast<play::Corpse *>(play::people_corpse(p->game.people, who))) c->seen_last = uint8_t(seen_last != 0);
    play::people_step(p->game, dt);
    p->game.room = saved;
}
void playing_corpse_slots(const Playing *p, Form who, int *out) {
    // out: [0]=state, [1]=data_slot, [2]=rest_slot, [3]=rest_used_count, [4]=data_used_count
    int rest_used = 0, data_used = 0;
    for (uint8_t u : p->game.people.rest_used) rest_used += u != 0;
    for (uint8_t u : p->game.people.corpse_data_used) data_used += u != 0;
    out[0] = 0, out[1] = -1, out[2] = -1, out[3] = rest_used, out[4] = data_used;
    const play::Corpse *c = play::people_corpse(p->game.people, who);
    if (!c) return;
    out[0] = int(c->state);
    out[1] = c->data_slot == 0xff ? -1 : int(c->data_slot);
    out[2] = c->rest_slot == 0xff ? -1 : int(c->rest_slot);
}
// 24.6: target lock probes and standalone LockOn transition stepper.
int32_t playing_lock_option(Playing *p, int32_t set, int32_t val) {
    if (set) p->game.menus.options.lock = val != 0;
    return p->game.menus.options.lock ? 1 : 0;
}
// 34.1-34.3: day/night option, hour setter, and live state probe.
int32_t playing_day_night(Playing *p, int32_t set, int32_t val) {
    if (set) p->game.menus.options.day_night = val != 0;
    return p->game.menus.options.day_night ? 1 : 0;
}
int32_t playing_haze(Playing *p, int32_t set, int32_t val) {
    (void)p;
    if (set) HAZE_ON = val != 0;
    return HAZE_ON ? 1 : 0;
}
void playing_scene_haze(const Playing *p, int32_t *active, uint8_t color[3]) {
    *active = p->scene.haze_active ? 1 : 0;
    memcpy(color, p->scene.haze_color, 3);
}
void playing_scene_haze_page(Playing *p, const void *font, int32_t page, int32_t *active, uint8_t color[3]) {
    if (!font) return;
    const Page saved = p->game.menus.page;
    p->game.menus.page = Page(page);
    play::play_show(p->game, p->scene, *static_cast<const StyleHeader *>(font));
    *active = p->scene.haze_active ? 1 : 0;
    memcpy(color, p->scene.haze_color, 3);
    p->game.menus.page = saved;
}
float playing_fire_reach(const Playing *p) {
    const auto *w = story::table<story::Weapon>(p->game.story.file, story::WEAPONS);
    float reach = 0.0f;
    for (uint32_t i = 0; i < story::count(p->game.story.file, story::WEAPONS); ++i) {
        const float r = w[i].range > 0 ? float(w[i].range) : 10000.0f; // as `minds.cpp` has it
        if (r > reach) reach = r;
    }
    return fminf(reach, play::notice_reach(story::table<float>(p->game.story.file, story::SETTINGS), true)); // only who sees fires
}
float playing_haze_fraction(float w) { return haze_fraction(w); }
int32_t playing_day_night_now(const Playing *p) { return p->game.menus.options.day_night ? 1 : 0; }
void playing_set_hour(Playing *p, float hour) {
    const story::Form h = story::table<story::Form>(p->game.story.file, story::KNOWN)[story::HOUR];
    if (p->game.story.is(h, story::Kind::GLOBAL)) p->game.story.globals[p->game.story.index(h)] = hour;
}
void playing_day_scene(const Playing *p, int32_t *active, float land[3], float sky[3], uint8_t bg[3], uint8_t band[4], float *fade_alpha, uint8_t *fade_phase) {
    *active = p->scene.day_active ? 1 : 0;
    memcpy(land, p->scene.day_land, sizeof(float) * 3);
    memcpy(sky, p->scene.day_sky, sizeof(float) * 3);
    memcpy(bg, p->scene.day_bg, 3);
    memcpy(band, p->scene.day_band, 4);
    *fade_alpha = day_fade_alpha(p->game.day_fade);
    *fade_phase = p->game.day_fade.phase;
}
void playing_set_land_flag(Playing *p, int32_t on) {
    struct FakeLand {
        LandHeader head;
        LandPiece piece;
    };
    static const FakeLand fake = [] {
        FakeLand f{};
        memcpy(f.head.magic, "LAND", 4);
        f.head.version = 3;
        f.head.bytes = sizeof(FakeLand);
        f.head.across = f.head.down = 1;
        f.head.low[0] = f.head.low[1] = -2048.0f;
        f.head.side = 4096.0f;
        f.head.reach = 4096.0f;
        f.piece.bytes = 128;
        return f;
    }();
    static Land dummy{};
    dummy.file = &fake.head;
    dummy.now = 0;
    p->game.land = on ? &dummy : nullptr;
}
// 24.7: the level of difficulty; `set` below 0: only asked for. And all that the player has to eat, drink or heal with.
int32_t playing_level(Playing *p, int32_t set) {
    if (set >= 0) p->game.menus.options.level = uint8_t(set);
    return p->game.menus.options.level;
}
int32_t playing_asks_level(const Playing *p) { return p->game.story.level; } // what a script is told
int32_t playing_aids(const Playing *p) {
    const story::Story &s = p->game.story;
    int32_t sum = 0;
    for (int i = 0; i < s.state->held; ++i)
        if (const story::Held &h = s.state->item[i]; h.who == play::player(p->game) && s.item(h.item)->type == story::ITEM_AID) sum += h.count;
    return sum;
}
void playing_lock_state(const Playing *p, int32_t *who, int32_t *slot, uint8_t *after_drop, int32_t *vats_who, int32_t *prefer) {
    *who = int32_t(p->game.lock.who);
    *slot = int32_t(p->game.lock.slot);
    *after_drop = uint8_t(p->game.lock.after_drop);
    *vats_who = int32_t(p->game.lock.vats_who);
    *prefer = int32_t(p->game.aiming.prefer);
}
void playing_cursor(const Playing *p, int32_t *page, int32_t *tab, int32_t *at, float *aim_part) {
    *page = int32_t(p->game.menus.page), *tab = p->game.menus.tab, *at = p->game.menus.at[0], *aim_part = p->game.lock.aim_part;
}
void *lock_table_new() {
    auto *l = new play::Lock();
    play::lock_reset(*l);
    return l;
}
void lock_table_free(void *ptr) { delete static_cast<play::Lock *>(ptr); }
int32_t lock_table_update(void *ptr, float dt, uint32_t flags, float stick_x, const play::LockSlot *slots, int32_t count) {
    const play::LockIn in{dt, (flags & 1) != 0, (flags & 2) != 0, (flags & 512) != 0, (flags & 4) != 0, (flags & 8) != 0, (flags & 16) != 0, (flags & 32) != 0, (flags & 64) != 0, stick_x, (flags & 128) != 0, (flags & 256) != 0, slots, count};
    return play::lock_update(*static_cast<play::Lock *>(ptr), in) ? 1 : 0;
}
void lock_table_get(const void *ptr, int32_t *who, int32_t *slot, uint8_t *flags, uint8_t *after_drop, uint8_t *seen_stage, int32_t *vats_who) {
    const auto *l = static_cast<const play::Lock *>(ptr);
    *who = int32_t(l->who);
    *slot = int32_t(l->slot);
    *flags = uint8_t((l->l1 ? 1 : 0) | (l->flick_armed ? 2 : 0));
    *after_drop = uint8_t(l->after_drop);
    *seen_stage = l->seen_stage;
    *vats_who = int32_t(l->vats_who);
}
// 24.6 (#8): PC-only step wrapper that strips manual turning during gunfights so only L1, R1 and flick drive aim.
const char *playing_step_lock_only(Playing *p, float dt, uint32_t *locks, uint32_t *flicks, uint32_t *stripped) {
    if (p->game.travels) playing_load(p);
    if (p->wrong) return p->wrong;
    Input in = play::bot_step(p->bot, p->game, dt);
    const play::Game &g = p->game;
    const Form me = play::player(g);
    bool has_foe = false;
    for (uint32_t i = 0; i < play::PEOPLE; ++i) {
        const play::Walker &w = g.people.list[i];
        if (!w.who || !g.story.visible(w.who) || (g.story.placed_now(w.who).flags & story::DEAD)) continue;
        if (play::minds_me(g, w) && (g.battle.foes[i].enemy == me || g.story.person(w.who)->enemy == me)) has_foe = true;
    }
    const bool fighting_gun = has_foe && g.menus.options.lock && g.battle.arms.out && g.room && !g.travels && ((in.held & BUTTON_L1) || (in.pressed & BUTTON_R1));
    if (fighting_gun && g.lock.who) { // locked: strictly zero manual turning (lock tracks + R1 fires + discrete flick if stale)
        const play::Arms &a = g.battle.arms;
        if (g.lock.who != p->lock_last_who || g.battle.shots != p->lock_last_shots || a.reload > 0.0f) {
            p->lock_last_who = g.lock.who;
            p->lock_last_shots = g.battle.shots;
            p->lock_stale = 0;
            p->lock_flick_try = 0;
        } else {
            ++p->lock_stale;
        }
        in.look_x = 0.0f;
        in.look_y = 0.0f;
        in.held |= BUTTON_L1;
        // Pull R1 like a player locked on g.lock.who when bot.cpp is looking at a different threat(g).
        const story::Weapon &weap = *g.story.weapon(a.item);
        const int uses = weap.uses ? weap.uses : 1;
        if (!(in.pressed & BUTTON_R1) && g.aims && a.raise >= 1.0f && a.reload <= 0.0f && a.wait <= 0.0f && a.loaded >= uses && g.story.count_of(me, a.rounds) >= uses) {
            float from[3], dir[3];
            const float reach = play::aiming_reach(g, weap);
            play::weapon_line(p->game, reach, from, dir);
            const play::Struck hit = play::strike(p->game, from, dir, reach, me, 0.0f);
            if (hit.what == play::Struck::PERSON && hit.form == g.lock.who) {
                in.pressed |= BUTTON_R1;
                in.held |= BUTTON_R1;
            }
        }
        // If no shot left for 1.5 s (e.g. friend blocking or wrong target), flick right/left discretely, then release L1 once.
        if (p->lock_stale >= 45) {
            if (p->lock_flick_try < 2) {
                if (g.lock.flick_armed) {
                    in.look_x = (p->lock_flick_try & 1) ? -0.9f : 0.9f;
                    ++p->lock_flick_try;
                    p->lock_stale = 0;
                }
            } else {
                in.held &= ~BUTTON_L1;
                p->lock_stale = 0;
                p->lock_flick_try = 0;
            }
        }
        *stripped += 1;
        *locks += 1;
    } else if (fighting_gun && g.lock.after_drop == play::AfterDrop::WORLD) { // target dropped: flick only to switch
        in.look_x = g.lock.flick_armed ? 0.9f : 0.0f;
        in.look_y = 0.0f;
        in.held |= BUTTON_L1;
        in.pressed &= ~BUTTON_R1;
        p->lock_stale = 0;
        *stripped += 1;
    } else {
        if (fighting_gun && g.lock.l1) in.held &= ~BUTTON_L1; // release L1 briefly so a fresh press acquires once an enemy is in front
        p->lock_last_who = 0;
        p->lock_stale = 0;
        p->lock_flick_try = 0;
    }
    const char *err = playing_step(p, &in, nullptr, dt);
    if (p->game.lock.learn_pulse & 4u) *flicks += 1;
    return err;
}
// 30.1-30.4: whether the book is open on its exterior map tab.
int32_t playing_book_is_map(const Playing *p) {
    const play::Game &g = p->game;
    if (g.menus.page != ::Page::BOOK) return 0;
    const story::Place *places = story::table<story::Place>(g.story.file, story::PLACES);
    bool has_map = false;
    for (uint32_t i = 0; i < story::count(g.story.file, story::PLACES); ++i)
        if (places[i].world && places[i].room != story::NO_ROOM) has_map = true;
    return has_map && g.menus.tab == uint8_t(4 + (g.story.aims ? 1 : 0));
}
void playing_map_hud(const Playing *p, int *has_pos, float *px, float *py, int *has_goal, float *gx, float *gy) {
    *has_pos = p->game.hud.map_has_pos;
    *px = p->game.hud.map_px;
    *py = p->game.hud.map_py;
    *has_goal = p->game.hud.map_has_goal;
    *gx = p->game.hud.map_gx;
    *gy = p->game.hud.map_gy;
}
// 37.3: whether the player walks (R3), and what the short line says: 0 nothing, 1 walking, 2 running again, for a moment.
int32_t playing_walks(const Playing *p, int32_t *line) {
    *line = p->game.hud.walks;
    return p->game.walking ? 1 : 0;
}
// 24.10: crouch detection state probes.
int32_t playing_sneak(const Playing *p) { return p->game.hud.sneak; }
int32_t playing_minds_sneak(const Playing *p) { return 1 + int32_t(play::minds_sneak(p->game)); }
void playing_sneak_sync_hud(Playing *p, int32_t low, int32_t hints) {
    p->game.me.low = low != 0;
    p->game.menus.options.hints = hints != 0;
    p->game.hud.sneak = p->game.me.low && p->game.menus.options.hints ? uint8_t(1 + int(play::minds_sneak(p->game))) : 0;
}
void playing_sneak_probe(Playing *p, Form who, Form enemy, int32_t knows, int32_t doing, float wary, int32_t wary_me, int32_t waits, int32_t sees, int32_t flags_or, int32_t flags_clear, float hp) {
    play::Game &g = p->game;
    play::Walker *w = play::people_find(g, who);
    if (!w) return;
    const size_t i = size_t(w - g.people.list);
    play::Foe &f = g.battle.foes[i];
    story::PersonNow *pn = g.story.person(who);
    pn->enemy = enemy;
    pn->knows = uint8_t(knows);
    if (hp >= 0.0f) pn->damage = g.story.health_most(who) - hp;
    f.who = who;
    f.enemy = enemy;
    f.doing = play::Foe::Doing(doing);
    f.wary = wary;
    f.wary_me = wary_me != 0;
    f.sees = sees != 0;
    w->waits = waits != 0;
    uint16_t &fl = g.story.placed_now(who).flags;
    fl = uint16_t((fl | uint16_t(flags_or)) & ~uint16_t(flags_clear));
}
int32_t playing_term_probe(Playing *p, Form term, char *verb_out, uint32_t verb_len, int32_t *useless_out) {
    char tmp[64];
    const char *v = play::verb(p->game, term, tmp, sizeof tmp);
    if (!v) v = "";
    const size_t n = strlen(v) < verb_len - 1 ? strlen(v) : verb_len - 1;
    memcpy(verb_out, v, n);
    verb_out[n] = 0;
    *useless_out = play::useless(p->game, term) ? 1 : 0;
    return p->game.story.placed_now(term).flags;
}
void playing_set_flags(Playing *p, Form f, uint16_t flags) { p->game.story.placed_now(f).flags = flags; }
int32_t playing_activate_term(Playing *p, Form term) { return menus_activate(p->game.menus, p->game.story, term, play::player(p->game)) ? 1 : 0; }
int32_t playing_save_can(const Playing *p) { return play::save_can(p->game) ? 1 : 0; }
int32_t playing_menu_pending(const Playing *p) {
    const Menus &m = p->game.menus;
    return m.own != Page::NONE && m.own != Page::PAUSE && m.page != m.own;
}
void playing_open_page(Playing *p, int32_t page, Form of) { menus_open(p->game.menus, Page(page), of); }
// 31.1-31.3: soft ground shadow switch and read/restore probes.
void playing_shadows(Playing *p, int32_t on) { play::people_shadows(p->game, on != 0); }
int32_t playing_shadows_read(const Playing *p, int32_t max_out, float *at, float *radius, float *normal, int32_t *alpha) {
    const uint32_t n = p->scene.shadow_count < uint32_t(max_out) ? p->scene.shadow_count : uint32_t(max_out);
    for (uint32_t i = 0; i < n; ++i) {
        const Shadow &sh = p->scene.shadows[i];
        memcpy(at + i * 3, sh.at, 12);
        radius[i] = sh.radius;
        memcpy(normal + i * 3, sh.normal, 12);
        alpha[i] = sh.alpha;
    }
    return int32_t(p->scene.shadow_count);
}
int32_t playing_shadows_probe_first(Playing *p, float lift_z, int32_t sits, uint32_t gone_mask, int32_t bare, float *out_z, float *out_radius, int32_t *out_alpha) {
    if (p->scene.actor_count == 0) return -1;
    Actor &a = p->scene.actors[0];
    if (a.who > play::PEOPLE) return -1;
    play::Walker &w = a.who == play::PEOPLE ? p->game.behind.body : p->game.people.list[a.who];
    const uint32_t old_count = p->scene.shadow_count;
    const bool old_bare = p->scene.bare;
    const float old_z = a.feet[2];
    const uint8_t old_gone = a.gone_mask;
    const uint8_t old_sits = w.sits;
    const play::ShadowCache old_cache = p->game.people.shadow_cache[a.who];
    const uint32_t old_actors = p->scene.actor_count;
    p->scene.actor_count = 1;
    p->scene.bare = bare != 0;
    a.feet[2] += lift_z;
    a.gone_mask = uint8_t(gone_mask);
    if (sits >= 0) w.sits = uint8_t(sits);
    p->game.people.shadow_cache[a.who].valid = 0;
    play::people_shadows_show(p->game, p->scene);
    const int32_t count = int32_t(p->scene.shadow_count);
    if (count > 0) {
        *out_z = p->scene.shadows[0].at[2];
        *out_radius = p->scene.shadows[0].radius;
        *out_alpha = p->scene.shadows[0].alpha;
    } else {
        *out_z = 0.0f;
        *out_radius = 0.0f;
        *out_alpha = 0;
    }
    p->scene.actor_count = old_actors;
    p->scene.bare = old_bare;
    p->scene.shadow_count = old_count;
    a.feet[2] = old_z;
    a.gone_mask = old_gone;
    w.sits = old_sits;
    p->game.people.shadow_cache[a.who] = old_cache;
    return count;
}
} // extern "C"
