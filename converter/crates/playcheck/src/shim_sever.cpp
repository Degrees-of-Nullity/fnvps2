// FFI bridge for testing runtime/play/sever.*, runtime/core/skin.cpp actor_check, and chain.cpp sever DMA path (laws 21.30–21.37).
#include "playing.h"
#include "save.h"
#include "sever.h"
#include "turns.h"

#include <math.h>
#include <stdlib.h>
#include <string.h>
#include <vector>

namespace {

static uint16_t find_first_npc(Playing *p) {
    for (const play::Walker &w : p->game.people.list)
        if (w.who) return w.who;
    return 0;
}

static uint32_t g_on_death_seen_mask = 0;
static int32_t g_on_death_limb_gone_1 = -1;
static int32_t g_on_death_kbl = -99;
static int32_t g_before_death_calls = 0;
static play::SeverPart g_before_death_part = play::SEVER_HEAD;
static play::SeverWay g_before_death_way = play::SEVER_CUT;

struct BeforeCtx {
    play::Game *g;
};

static void on_before_death(void *ctx, story::Form who, story::Form, story::Form) {
    ++g_before_death_calls;
    auto *c = static_cast<BeforeCtx *>(ctx);
    const float dir[3] = {1.0f, 0.0f, 0.0f};
    play::sever_record_killing_limb(*c->g, who, play::sever_part_location(g_before_death_part));
    play::sever_hit(*c->g, who, g_before_death_part, g_before_death_way, dir, false);
}

static void on_story_trace(void *ctx, const char *what, int a, int b, float) {
    if (!what || strcmp(what, "died") != 0) return;
    auto *g = static_cast<play::Game *>(ctx);
    const story::Form who = story::Form(a);
    (void)b;
    g_on_death_seen_mask = play::sever_mask(*g, who);
    g_on_death_limb_gone_1 = play::sever_gone(*g, who, 1) ? 1 : 0;
    const story::PersonNow *pn = g->story.person(who);
    const int enc = pn ? int(pn->zero[1] & story::LIMB_KILL_LOC_MASK) : 0;
    g_on_death_kbl = enc ? enc - 1 : -1;
}

} // namespace

extern "C" {

void sever_ffi_chances(uint8_t part, uint8_t on_hit, uint8_t flags, uint8_t part_flags, uint8_t explode_pct, float *out_explode, float *out_sever) {
    const play::SeverBlow b{play::SeverOnHit(on_hit), flags, part_flags, explode_pct};
    play::sever_chances(play::SeverPart(part), b, *out_explode, *out_sever);
}

// Returns 0 = none, 1 = cut (sever), 2 = burst (explode).
int sever_ffi_decide(uint8_t part, uint8_t on_hit, uint8_t flags, uint8_t part_flags, uint8_t explode_pct, float roll) {
    const play::SeverBlow b{play::SeverOnHit(on_hit), flags, part_flags, explode_pct};
    play::SeverWay way = play::SEVER_CUT;
    if (!play::sever_decide(play::SeverPart(part), b, roll, way)) return 0;
    return way == play::SEVER_BURST ? 2 : 1;
}

int sever_ffi_part_location(uint8_t part) { return play::sever_part_location(play::SeverPart(part)); }

int sever_ffi_location_to_part(int loc) {
    play::SeverPart p = play::SEVER_TORSO;
    return play::sever_location_to_part(loc, p) ? int(p) : -1;
}

uint16_t sever_ffi_first_npc(Playing *p) { return find_first_npc(p); }

int sever_ffi_hit(Playing *p, uint16_t who, uint8_t part, uint8_t way, const float dir[3], int transferred) {
    return play::sever_hit(p->game, who, play::SeverPart(part), play::SeverWay(way), dir, transferred != 0) ? 1 : 0;
}

void sever_ffi_record_killing_limb(Playing *p, uint16_t who, int loc) {
    play::sever_record_killing_limb(p->game, who, loc);
}

uint8_t sever_ffi_mask(Playing *p, uint16_t who) { return play::sever_mask(p->game, who); }
int sever_ffi_gone(Playing *p, uint16_t who, int loc) { return play::sever_gone(p->game, who, loc) ? 1 : 0; }

void sever_ffi_get_zero(Playing *p, uint16_t who, uint8_t out[2]) {
    const story::PersonNow *pn = p->game.story.person(who);
    if (!pn) {
        out[0] = out[1] = 0;
        return;
    }
    out[0] = pn->zero[0];
    out[1] = pn->zero[1];
}

void sever_ffi_set_zero(Playing *p, uint16_t who, uint8_t z0, uint8_t z1) {
    story::PersonNow *pn = p->game.story.person(who);
    if (!pn) return;
    pn->zero[0] = z0;
    pn->zero[1] = z1;
}

void sever_ffi_get_drop_counts(Playing *p, uint8_t out[2]) {
    out[0] = p->game.sever.dropped_weapons;
    out[1] = p->game.sever.dropped_head_gear;
}

void sever_ffi_set_off(Playing *p, int off) { p->game.sever.off = off ? 1 : 0; }

void sever_ffi_kill_actor(Playing *p, uint16_t who) { p->game.story.kill(who, p->game.story.persons[0].placed); }

float sever_ffi_script_is_limb_gone(Playing *p, uint16_t who, int first, int has_last, int last) {
    story::Story::Run r{who, who, 0, story::NO_INSTANCE, false};
    const float args[2] = {float(first), float(last)};
    // Look up IsLimbGone index from functions.def order.
    enum {
#define F(name, a, b) FN_##name,
#include "functions.def"
#undef F
        FN_COUNT
    };
    return p->game.story.call(FN_IsLimbGone, who, args, has_last ? 2 : 1, r);
}

float sever_ffi_script_killing_limb(Playing *p, uint16_t who) {
    story::Story::Run r{who, who, 0, story::NO_INSTANCE, false};
    enum {
#define F(name, a, b) FN_##name,
#include "functions.def"
#undef F
        FN_COUNT
    };
    return p->game.story.call(FN_GetKillingBlowLimb, who, nullptr, 0, r);
}

void sever_ffi_script_resurrect(Playing *p, uint16_t who) {
    story::Story::Run r{who, who, 0, story::NO_INSTANCE, false};
    enum {
#define F(name, a, b) FN_##name,
#include "functions.def"
#undef F
        FN_COUNT
    };
    p->game.story.call(FN_ResurrectActor, who, nullptr, 0, r);
}

// Tests exact ordering: killing hit via Story::hurt updates zero[0..1] BEFORE kill() emits DIED/ON_DEATH.
void sever_ffi_test_before_death_order(Playing *p, uint16_t who, uint8_t part, uint8_t way, int out[4]) {
    g_on_death_seen_mask = 0;
    g_on_death_limb_gone_1 = -1;
    g_on_death_kbl = -99;
    g_before_death_calls = 0;
    g_before_death_part = play::SeverPart(part);
    g_before_death_way = play::SeverWay(way);
    BeforeCtx bctx{&p->game};
    auto *old_bd = p->game.story.before_death;
    auto *old_bdt = p->game.story.before_death_to;
    auto *old_tr = p->game.story.trace;
    auto *old_trt = p->game.story.trace_to;
    p->game.story.before_death = on_before_death;
    p->game.story.before_death_to = &bctx;
    p->game.story.trace = on_story_trace;
    p->game.story.trace_to = &p->game;
    const float hp = p->game.story.value(who, story::HEALTH);
    p->game.story.hurt(who, hp + 50.0f, p->game.story.persons[0].placed, 0);
    p->game.story.before_death = old_bd;
    p->game.story.before_death_to = old_bdt;
    p->game.story.trace = old_tr;
    p->game.story.trace_to = old_trt;
    out[0] = g_before_death_calls;
    out[1] = int(g_on_death_seen_mask);
    out[2] = g_on_death_limb_gone_1;
    out[3] = g_on_death_kbl;
}

// Adds a fake inventory item (weapon or worn head/upper-body gear) to `who` with HAS_OWN set.
uint16_t sever_ffi_give_worn(Playing *p, uint16_t who, int want_weapon, uint32_t slots_mask, int worn) {
    story::Story &s = p->game.story;
    story::PlacedNow &pn = s.placed_now(who);
    pn.flags |= story::HAS_OWN;
    const uint32_t forms = story::count(s.file, story::FORMS);
    for (uint32_t f = 1; f < forms; ++f) {
        if (!s.is(story::Form(f), story::Kind::ITEM)) continue;
        const story::Item &it = story::table<story::Item>(s.file, story::ITEMS)[s.index(story::Form(f))];
        if (want_weapon) {
            if (it.type != story::ITEM_WEAPON) continue;
        } else {
            if (it.type != story::ITEM_WORN || it.slots != slots_mask) continue;
        }
        if (s.give(who, story::Form(f), 1) > 0) {
            story::Held *h = s.held_by(who, story::Form(f));
            if (h) h->worn = worn ? 1 : 0;
            return story::Form(f);
        }
    }
    return 0;
}

// The same for a thing that is known by its form, as a test's own: of more than one with the same places the first is not always the one meant.
uint16_t sever_ffi_give_form(Playing *p, uint16_t who, uint16_t form, int worn) {
    story::Story &s = p->game.story;
    s.placed_now(who).flags |= story::HAS_OWN;
    if (!s.is(story::Form(form), story::Kind::ITEM) || s.give(who, story::Form(form), 1) <= 0) return 0;
    if (story::Held *h = s.held_by(who, story::Form(form))) h->worn = worn ? 1 : 0;
    return form;
}

int sever_ffi_item_state(Playing *p, uint16_t who, uint16_t item, int *out_worn) {
    story::Held *h = p->game.story.held_by(who, item);
    if (!h) {
        *out_worn = 0;
        return 0;
    }
    *out_worn = h->worn;
    return h->count;
}

// Sets up a synthetic AimEnemy entry for `who` with limbs 25..30 (or fallback if no aims table) and tests masking.
void sever_ffi_setup_aim_enemy(Playing *p, uint16_t who, uint8_t skin_mask, const uint8_t limbs[6]) {
    static play::AimPart parts[6];
    static play::AimBody body;
    body = {};
    body.parts = 6;
    for (int i = 0; i < 6; ++i) {
        parts[i] = {};
        parts[i].limb = limbs[i];
    }
    // Note: store directly in enemies[0]; sever_apply_aim_mask needs AimHeader pointer if looking up parts.
    static uint8_t fake_aim[sizeof(play::AimHeader) + sizeof(play::AimPart) * 6];
    memset(fake_aim, 0, sizeof fake_aim);
    auto *hdr = reinterpret_cast<play::AimHeader *>(fake_aim);
    hdr->parts = 6;
    memcpy(hdr + 1, parts, sizeof parts);
    p->game.aims = hdr;
    play::Aiming &a = p->game.aiming;
    a.count = 1;
    a.enemies[0] = {};
    a.enemies[0].who = who;
    a.enemies[0].body = &body;
    a.enemies[0].skin = skin_mask;
    a.enemies[0].is = play::AimEnemy::FREE;
    for (int i = 0; i < 6; ++i) a.enemies[0].chance[i] = 50.0f;
}

void sever_ffi_read_aim_enemy(Playing *p, uint8_t *out_skin, uint8_t *out_is, float out_chance[6]) {
    const play::AimEnemy &e = p->game.aiming.enemies[0];
    *out_skin = e.skin;
    *out_is = uint8_t(e.is);
    for (int i = 0; i < 6; ++i) out_chance[i] = e.chance[i];
    p->game.aims = nullptr;
}

void sever_ffi_step(Playing *p, float dt) { play::sever_step(p->game, dt); }

void sever_ffi_piece_info(Playing *p, int out_flags[4], float out_pos[3], float out_q[4]) {
    const play::SeverPiece &sp = p->game.sever.piece;
    out_flags[0] = sp.who;
    out_flags[1] = sp.part;
    out_flags[2] = sp.active;
    out_flags[3] = sp.resting;
    memcpy(out_pos, sp.pos[0], 12);
    memcpy(out_q, sp.q, 16);
}

// Calls sever_show and runs actor_bones on Scene::sever to measure where the detached bone is actually drawn.
void sever_ffi_show_check(Playing *p, int out_flags[3], float out_piece_pos[3], float out_bone_world[3], float out_stand_dist[1]) {
    out_flags[0] = 0;
    out_flags[1] = -1;
    out_flags[2] = 0;
    memset(out_piece_pos, 0, 12);
    memset(out_bone_world, 0, 12);
    out_stand_dist[0] = 0.0f;
    static Scene sc;
    sc = {};
    play::sever_show(p->game, sc, nullptr);
    const play::SeverPiece &sp = p->game.sever.piece;
    memcpy(out_piece_pos, sp.pos[0], 12);
    out_flags[0] = sc.has_sever ? 1 : 0;
    out_flags[1] = int(sp.bone_id[0]);
    out_flags[2] = int(sc.sever.part);
    if (!sc.has_sever) return;
    const play::Walker *w = play::people_find(p->game, sp.who);
    if (!w || !w->file) return;
    uint32_t bid = sp.bone_id[0];
    if (bid == NO_BONE || bid >= w->file->bones) {
        const ActorBone *ab = actor_table<ActorBone>(w->file, w->file->bone_offset);
        for (uint32_t i = 0; i < w->file->bones; ++i)
            if (ab[i].role == BONE_HEAD || ab[i].name == 6) {
                bid = i;
                break;
            }
    }
    if (bid == NO_BONE || bid >= w->file->bones) return;
    Bone bones[ACTOR_BONES];
    actor_bones(w->file, sc.sever.pose, actor_place(sc.sever.feet, sc.sever.yaw), bones);
    memcpy(out_bone_world, bones[bid].column[3], 12);
    if (const ActorAnimation *idle = actor_animation(w->file, ANIMATION_IDLE)) {
        Joint j[ACTOR_BONES];
        const float zero[3] = {0.0f, 0.0f, 0.0f};
        actor_sample(w->file, idle, 0.0f, j);
        actor_bones(w->file, j, actor_place(zero, 0.0f), bones);
        out_stand_dist[0] = sqrtf(bones[bid].column[3][0] * bones[bid].column[3][0] + bones[bid].column[3][1] * bones[bid].column[3][1] + bones[bid].column[3][2] * bones[bid].column[3][2]);
    }
}

uint16_t sever_ffi_find_unowned_npc(Playing *p, int out_counts[2]) {
    story::Story &s = p->game.story;
    const auto *persons = story::table<story::Person>(s.file, story::PERSONS);
    const auto *links = story::table<uint16_t>(s.file, story::LINKS);
    const auto *items = story::table<story::Item>(s.file, story::ITEMS);
    out_counts[0] = out_counts[1] = 0;
    for (const play::Walker &w : p->game.people.list) {
        if (!w.who || (s.placed_now(w.who).flags & story::HAS_OWN)) continue;
        const story::Form base = s.base_of(w.who);
        if (!s.is(base, story::Kind::PERSON)) continue;
        const story::Person &pr = persons[s.index(base)];
        int wpns = 0, heads = 0;
        for (int i = 0; i < pr.items; ++i) {
            const story::Form f = links[2 * i + pr.first_item];
            if (!s.is(f, story::Kind::ITEM)) continue;
            const story::Item &it = items[s.index(f)];
            if (it.type == story::ITEM_WEAPON) ++wpns;
            if (it.type == story::ITEM_WORN && story::off_with_the_head(it.slots)) ++heads;
        }
        if (wpns > 0 || heads > 0) {
            out_counts[0] = wpns;
            out_counts[1] = heads;
            return w.who;
        }
    }
    return 0;
}

int sever_ffi_has_own(Playing *p, uint16_t who) {
    return (p->game.story.placed_now(who).flags & story::HAS_OWN) ? 1 : 0;
}

int sever_ffi_worn_count(Playing *p, uint16_t who, int want_weapon) {
    story::Story &s = p->game.story;
    if (!(s.placed_now(who).flags & story::HAS_OWN)) return -1;
    const auto *items = story::table<story::Item>(s.file, story::ITEMS);
    int worn = 0;
    for (int i = 0; i < s.state->held; ++i) {
        const story::Held &h = s.state->item[i];
        if (h.who != who || h.count == 0 || !h.worn || !s.is(h.item, story::Kind::ITEM)) continue;
        const story::Item &it = items[s.index(h.item)];
        if (want_weapon ? (it.type == story::ITEM_WEAPON) : (it.type == story::ITEM_WORN && story::off_with_the_head(it.slots)))
            ++worn;
    }
    return worn;
}

void sever_ffi_set_down(Playing *p, uint16_t who, float down) {
    if (play::Walker *w = play::people_find(p->game, who)) w->down = down;
}

static void (*g_old_trace)(void *, const char *, int, int, float) = nullptr;
static void *g_old_trace_to = nullptr;

void sever_ffi_watch_death(Playing *p, int on) {
    if (on) {
        g_on_death_seen_mask = 0;
        g_on_death_limb_gone_1 = -1;
        g_on_death_kbl = -99;
        g_old_trace = p->game.story.trace;
        g_old_trace_to = p->game.story.trace_to;
        p->game.story.trace = on_story_trace;
        p->game.story.trace_to = &p->game;
    } else {
        p->game.story.trace = g_old_trace;
        p->game.story.trace_to = g_old_trace_to;
    }
}

void sever_ffi_read_death_watch(Playing *p, int out[4]) {
    out[0] = int(g_on_death_seen_mask);
    out[1] = g_on_death_limb_gone_1;
    out[2] = g_on_death_kbl;
    out[3] = int(p->game.sever.piece.active);
}

// Exercises save_make -> save_take round trip and reports zero[0..1] after load.
int sever_ffi_save_roundtrip(Playing *p, uint16_t who, uint8_t out_zero[2], uint32_t *out_version) {
    *out_version = play::SAVE_VERSION;
    const uint32_t state_bytes = story::Story::needs(p->game.story.file);
    std::vector<uint8_t> buf(play::save_most(state_bytes) + 64, 0);
    std::vector<uint8_t> work(state_bytes + 64, 0);
    std::vector<uint32_t> table(LZ4_TABLE, 0);
    const uint32_t wrote = play::save_make(p->game, 0x12345678u, buf.data(), work.data(), table.data());
    if (!play::save_good(buf.data(), wrote, 0x12345678u, state_bytes)) return 0;
    // Wipe zero[0..1] in live state, then load back from `buf`.
    if (story::PersonNow *pn = p->game.story.person(who)) pn->zero[0] = pn->zero[1] = 0;
    play::save_take(p->game, p->game.story.file, p->memory, buf.data(), work.data());
    const story::PersonNow *after = p->game.story.person(who);
    if (!after) return 0;
    out_zero[0] = after->zero[0];
    out_zero[1] = after->zero[1];
    return 1;
}

const char *sever_ffi_actor_check(const void *data, uint32_t size) {
    return actor_check(static_cast<const ActorHeader *>(data), size);
}

// The light on the piece and on its owner, as the picture has them. Whether both are in it.
int sever_ffi_show_light(Playing *p, float out_piece[7], float out_owner[7]) {
    static Scene sc;
    sc = {};
    static const Plane everywhere[CLIP_PLANES] = {{{0, 0, 0}, 1e9f}, {{0, 0, 0}, 1e9f}, {{0, 0, 0}, 1e9f}, {{0, 0, 0}, 1e9f}, {{0, 0, 0}, 1e9f}};
    play::people_show(p->game, sc, everywhere);
    play::sever_show(p->game, sc, nullptr);
    if (!sc.has_sever) return 0;
    static_assert(sizeof(Lit) == 7 * sizeof(float));
    for (uint32_t i = 0; i < sc.actor_count; ++i) {
        if (sc.actors[i].who != sc.sever.who) continue;
        memcpy(out_piece, &sc.sever.lit, sizeof(Lit));
        memcpy(out_owner, &sc.actors[i].lit, sizeof(Lit));
        return 1;
    }
    return 0;
}

static uint8_t *g_chain_pool = nullptr;
static size_t g_chain_pool_size = 0;
static size_t g_chain_pool_at = 0;
static void *chain_pool_take(uint32_t bytes) {
    g_chain_pool_at = (g_chain_pool_at + 15u) & ~15u;
    if (g_chain_pool_at + bytes > g_chain_pool_size) return nullptr;
    void *p = g_chain_pool + g_chain_pool_at;
    g_chain_pool_at += bytes;
    return p;
}

// Builds a DMA chain for an actor with `gone_mask` and optional `has_sever` sharing the same cast slot `who = 0`.
// Counts REF packets emitted in the chain (distinguishing primary batches, torso caps, piece caps, and sever DMA path).
// `batch_zeros` specifies `ActorBatch::zero` and `batch_tris` specifies triangles per batch (max 8 batches).
int sever_ffi_chain_test(const uint32_t *batch_zeros, const uint32_t *batch_tris, int batch_count, uint8_t gone_mask,
                         int has_sever, uint8_t sever_part, int *out_ref_count, int *out_batches_stat,
                         int *out_triangles_stat, uint32_t *out_ref_order, int order_cap) {
    if (batch_count <= 0 || batch_count > 8) return 0;
    // Build a minimal valid ACTR v3 file in memory on 16-byte alignment.
    uint32_t total_corners = 0;
    for (int i = 0; i < batch_count; ++i) total_corners += batch_tris[i] * 3u;
    const uint32_t n_pts = 3;
    const uint32_t n_bones = 1;
    uint32_t off = sizeof(ActorHeader);
    const uint32_t tex_off = off; off += 0;
    const uint32_t batch_off = off; off += uint32_t(batch_count) * sizeof(ActorBatch);
    const uint32_t corner_off = off; off += total_corners * sizeof(ActorCorner);
    const uint32_t index_off = off; off += total_corners * 2u;
    off = (off + 15u) & ~15u;
    const uint32_t weight_off = off; off += n_pts * 16u;
    const uint32_t run_off = off; off += sizeof(ActorRun);
    const uint32_t normal_off = off; off += n_pts * 4u;
    const uint32_t bone_off = off; off += n_bones * sizeof(ActorBone);
    const uint32_t face_off = off;
    const uint32_t anim_off = off;
    std::vector<uint8_t> raw(off + 16, 0);
    auto *h = reinterpret_cast<ActorHeader *>(raw.data());
    memcpy(h->magic, "ACTR", 4);
    h->version = 3;
    h->textures = 0;
    h->batches = uint32_t(batch_count);
    h->corners = total_corners;
    h->points = n_pts;
    h->weights = n_pts;
    h->runs = 1;
    h->bones = n_bones;
    h->animations = 0;
    h->texture_offset = tex_off;
    h->batch_offset = batch_off;
    h->corner_offset = corner_off;
    h->index_offset = index_off;
    h->weight_offset = weight_off;
    h->run_offset = run_off;
    h->bone_offset = bone_off;
    h->animation_offset = anim_off;
    h->normal_offset = normal_off;
    h->face_offset = face_off;
    h->reach = 10.0f;
    h->height = 10.0f;
    auto *batches = reinterpret_cast<ActorBatch *>(raw.data() + batch_off);
    auto *indices = reinterpret_cast<uint16_t *>(raw.data() + index_off);
    uint32_t cursor = 0;
    for (int i = 0; i < batch_count; ++i) {
        batches[i] = {0, cursor, batch_tris[i] * 3u, batch_zeros[i]};
        for (uint32_t k = 0; k < batch_tris[i] * 3u; ++k) indices[cursor + k] = uint16_t(k % n_pts);
        cursor += batch_tris[i] * 3u;
    }
    auto *w = reinterpret_cast<float(*)[4]>(raw.data() + weight_off);
    w[0][0] = 0.0f; w[0][1] = 0.0f; w[0][2] = 0.0f; w[0][3] = 1.0f;
    w[1][0] = 5.0f; w[1][1] = 0.0f; w[1][2] = 0.0f; w[1][3] = 1.0f;
    w[2][0] = 0.0f; w[2][1] = 5.0f; w[2][2] = 0.0f; w[2][3] = 1.0f;
    auto *run = reinterpret_cast<ActorRun *>(raw.data() + run_off);
    run[0] = {0, NO_BONE, uint16_t(n_pts)};
    auto *bone = reinterpret_cast<ActorBone *>(raw.data() + bone_off);
    bone[0].parent = NO_PARENT;
    bone[0].role = BONE_PLAIN;
    bone[0].size = 10.0f;

    // Minimal room with 0 batches.
    std::vector<uint8_t> room_raw(sizeof(RoomHeader), 0);
    auto *room = reinterpret_cast<RoomHeader *>(room_raw.data());
    memcpy(room->magic, "ROOM", 4);

    // Allocate aligned storage for body, turns, points, and chain.
    std::vector<uint8_t> pool(2 * 1024 * 1024, 0);
    g_chain_pool = pool.data();
    g_chain_pool_size = pool.size();
    g_chain_pool_at = 0;
    const uint64_t tex0[4] = {1, 2, 3, 4};
    uint32_t *body_mem = static_cast<uint32_t *>(chain_pool_take(body_words(h) * 4u));
    Body body = body_build(body_mem, h, 0);
    // Record still-packet pointer -> batch index for inspection.
    std::vector<const void *> still_ptrs(batch_count);
    const uint32_t *sp = body.still;
    for (int i = 0; i < batch_count; ++i) {
        still_ptrs[i] = sp;
        sp += actor_still_qwords(batches[i].count) * 4u;
    }

    Stage stage{};
    stage.room = room;
    stage.tex0 = tex0;
    stage.points = static_cast<float(*)[4]>(chain_pool_take(ACTOR_POINTS * 16u));
    Turns turns{};
    if (!turns_make(turns, stage, &body, 1, 1, {0, 0}, chain_pool_take)) return -1;

    Joint pose[1] = {{{0, 0, 0, 1}, {0, 0, 0, 0}}};
    Scene scene{};
    scene.camera.eye[0] = -200.0f; scene.camera.eye[1] = 0.0f; scene.camera.eye[2] = 0.0f;
    scene.camera.yaw = 0.0f; scene.camera.pitch = 0.0f;
    scene.actor_count = 1;
    scene.actors[0] = {0, pose, {0, 0, 0}, 0.0f, {{1, 1, 1}, 1.0f, {0, 0, 0}}, 0.0f, 0.0f, nullptr, 0, gone_mask, {0, 0, 0}};
    if (has_sever) {
        scene.has_sever = true;
        scene.sever = {0, sever_part, {0, 0, 0}, pose, {10, 0, 0}, 0.0f, {{1, 1, 1}, 1.0f, {0, 0, 0}}};
    }

    FrameStats stats{};
    const uint32_t *chain = turns_build(turns, stage, scene, 0, stats);

    // Walk DMA chain (CNT / REF / CALL / RET / END) counting every REF targeting one of `still_ptrs`.
    int refs = 0;
    int ord = 0;
    const uint32_t *p = chain;
    const uint32_t *back = nullptr;
    for (int guard = 0; guard < 10000; ++guard) {
        const uint32_t id = p[0] >> 28 & 7u;
        const uint32_t words = (p[0] & 0xffffu) * 4u;
        if (id == 3u) {
            const uint32_t *target = reinterpret_cast<const uint32_t *>(uintptr_t(p[1]) | (uintptr_t(pool.data()) & ~uintptr_t(0xffffffffull)));
            // Also check exact pointer reconstructed via 64-bit safe lookup using offset stored in pool on 64-bit PC.
            (void)target;
            ++refs;
            for (int i = 0; i < batch_count; ++i) {
                if (uint32_t(uintptr_t(still_ptrs[i])) == p[1]) {
                    if (ord < order_cap) out_ref_order[ord++] = uint32_t(i);
                }
            }
            p += 4;
        } else if (id == 1u) {
            p += 4 + words;
        } else if (id == 5u) {
            back = p + 4 + words;
            p = reinterpret_cast<const uint32_t *>(uintptr_t(p[1]) | (uintptr_t(pool.data()) & ~uintptr_t(0xffffffffull)));
        } else if (id == 6u) {
            p = back;
        } else {
            break;
        }
    }
    *out_ref_count = refs;
    *out_batches_stat = int(stats.batches);
    *out_triangles_stat = int(stats.triangles);
    return ord;
}

} // extern "C"
