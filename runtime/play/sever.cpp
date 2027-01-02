// Severed and exploded body parts (laws 21.30 to 21.37).
// Platform-free: sweeps detached pieces with ball_room and ball_box.
#include "sever.h"
#include "ball.h"
#include "play.h"

#include <math.h>
#include <string.h>

namespace play {

namespace {

constexpr float GRAVITY = 686.7f;
constexpr float SUBSTEP = 1.0f / 60.0f;
constexpr float MAX_DT = 0.25f;
constexpr float SLIDE_BACKOFF = 0.10f;
constexpr float HEAD_RADIUS = 8.5f;
constexpr float LIMB_RADIUS = 5.5f;
constexpr float CALM_WINDOW = 0.25f;
constexpr float CALM_MOVE = 1.5f;
constexpr float CALM_HOLD = 0.75f;
constexpr float SEVER_MAX_TIME = 5.0f;
constexpr float PIECE_DAMP = 0.992f;
constexpr float PIECE_BOUNCE_KEEP = 0.35f;
constexpr float PIECE_TAN_KEEP = 0.78f;
constexpr float HEAD_LAUNCH_SPEED = 200.0f;
constexpr float LIMB_LAUNCH_SPEED = 180.0f;
constexpr int LIMB_STICK_ROUNDS = 4;

constexpr int8_t PART_LOC[SEVER_PARTS] = {0, 1, 3, 5, 7, 10};

bool finite1(float v) { return (v - v == 0.0f) && fabsf(v) <= 1e7f; }
bool finite3(const float v[3]) { return finite1(v[0]) && finite1(v[1]) && finite1(v[2]); }
float dot3(const float a[3], const float b[3]) { return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]; }
float len3(const float a[3]) { return sqrtf(dot3(a, a)); }
void sub3(const float a[3], const float b[3], float out[3]) {
    for (int k = 0; k < 3; ++k) out[k] = a[k] - b[k];
}
void cross3(const float a[3], const float b[3], float out[3]) {
    out[0] = a[1] * b[2] - a[2] * b[1];
    out[1] = a[2] * b[0] - a[0] * b[2];
    out[2] = a[0] * b[1] - a[1] * b[0];
}
bool norm3(const float v[3], float out[3]) {
    const float l = len3(v);
    if (!(l > 1e-5f)) return false;
    const float inv = 1.0f / l;
    for (int k = 0; k < 3; ++k) out[k] = v[k] * inv;
    return true;
}

// Limb AVs matching story/src/aim.rs (25=Head, 26=Torso, 27=L_Arm, 28=R_Arm, 29=L_Leg, 30=R_Leg).
int limb_av_to_sever_part(uint8_t av) { return (av >= 25 && av <= 30) ? (av == 25 ? SEVER_HEAD : av == 26 ? SEVER_TORSO : av - 25) : -1; }

void q_norm(float q[4]) {
    const float l = sqrtf(dot3(q, q) + q[3] * q[3]);
    if (l > 1e-6f) {
        const float inv = 1.0f / l;
        for (int k = 0; k < 4; ++k) q[k] *= inv;
    } else {
        q[0] = q[1] = q[2] = 0.0f, q[3] = 1.0f;
    }
}

void copy3(float out[3], const float in[3]) {
    for (int k = 0; k < 3; ++k) out[k] = in[k];
}
void q_mul(const float a[4], const float b[4], float out[4]) {
    const float r[4] = {
        a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
        a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
        a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
    };
    for (int k = 0; k < 4; ++k) out[k] = r[k];
}

void q_between(const float from[3], const float to[3], float out[4]) {
    float a[3], b[3];
    if (!norm3(from, a) || !norm3(to, b)) {
        out[0] = out[1] = out[2] = 0.0f, out[3] = 1.0f;
        return;
    }
    const float d = dot3(a, b);
    if (d < -0.9999f) {
        const bool flip = fabsf(a[0]) > 0.9f;
        const float axis[3] = {flip ? 0.0f : 1.0f, flip ? 1.0f : 0.0f, 0.0f};
        cross3(a, axis, out);
        norm3(out, out);
        out[3] = 0.0f;
        return;
    }
    cross3(a, b, out);
    out[3] = 1.0f + d;
    q_norm(out);
}

uint32_t find_root_bone(const ActorHeader *file) {
    const ActorBone *ab = actor_table<ActorBone>(file, file->bone_offset);
    for (uint32_t i = 0; i < file->bones; ++i)
        if (ab[i].parent == NO_PARENT) return i;
    return file->bones;
}

void solve_stick(float a[3], float b[3], float rest_len) {
    float d[3];
    sub3(b, a, d);
    const float len = len3(d);
    if (len < 1e-4f) return;
    const float diff = 0.5f * (len - rest_len) / len;
    for (int k = 0; k < 3; ++k) {
        const float off = d[k] * diff;
        a[k] += off;
        b[k] -= off;
    }
}

bool sweep_point(const Game &g, const float from[3], const float to[3], float radius, float out[3]) {
    float delta[3], dir[3];
    sub3(to, from, delta);
    const float dist = len3(delta);
    copy3(out, to);
    if (!(dist > 1e-5f)) return false;
    const float inv = 1.0f / dist;
    dir[0] = delta[0] * inv, dir[1] = delta[1] * inv, dir[2] = delta[2] * inv;
    const float r = radius + SLIDE_BACKOFF;
    float best = dist;
    if (g.room && g.room->grid_offset) {
        const float d = ball_room(g.room, from, dir, best, r);
        if (d < best) best = d;
    }
    for (int i = 0; i < g.solid_count; ++i) {
        const Solid &s = g.solids[i];
        if (!s.shuts || s.open >= 1.0f) continue;
        const float d = ball_box(frame_of(g, s), s.low, s.high, from, dir, best, r);
        if (d < best) best = d;
    }
    if (best >= dist) return false;
    const float keep = best > SLIDE_BACKOFF ? best - SLIDE_BACKOFF : 0.0f;
    out[0] = from[0] + dir[0] * keep;
    out[1] = from[1] + dir[1] * keep;
    out[2] = from[2] + dir[2] * keep;
    return true;
}

void q_rot(const float q[4], const float v[3], float out[3]) {
    float t[3], u[3];
    cross3(q, v, t);
    for (int k = 0; k < 3; ++k) t[k] *= 2.0f;
    cross3(q, t, u);
    for (int k = 0; k < 3; ++k) out[k] = v[k] + q[3] * t[k] + u[k];
}

bool sample_idle(const ActorHeader *file, Joint *pose) {
    const ActorAnimation *idle = actor_animation(file, ANIMATION_IDLE);
    if (!idle && file->animations > 0) idle = actor_table<ActorAnimation>(file, file->animation_offset);
    if (!idle) return false;
    actor_sample(file, idle, 0.0f, pose);
    return true;
}

uint8_t find_part_bone(const ActorHeader *file, SeverPart part, const Bone *bones) {
    static constexpr uint8_t WANT[SEVER_PARTS] = {0, 6, 8, 12, 0, 0};
    const ActorBone *ab = actor_table<ActorBone>(file, file->bone_offset);
    if (WANT[part]) {
        for (uint32_t i = 0; i < file->bones; ++i)
            if ((part == SEVER_HEAD && ab[i].role == BONE_HEAD) || ab[i].name == WANT[part]) return uint8_t(i);
        return NO_BONE;
    }
    const float sgn = (part == SEVER_L_LEG) ? 1.0f : -1.0f;
    for (uint32_t p = 0; p < file->bones; ++p) {
        if (ab[p].name != 0) continue;
        uint8_t pick = NO_BONE;
        float best_y = -1e9f;
        int kids = 0;
        for (uint32_t k = 0; k < file->bones; ++k) {
            if (ab[k].parent != p || ab[k].name != 0) continue;
            ++kids;
            const float y = bones[k].column[3][1] * sgn;
            if (y > best_y) best_y = y, pick = uint8_t(k);
        }
        if (kids >= 2) return pick;
    }
    return NO_BONE;
}

void spawn_piece(Game &g, const Walker &w, SeverPart part, const float dir_in[3]) {
    SeverPiece &sp = g.sever.piece;
    sp = {};
    sp.who = w.who;
    sp.part = part;
    sp.bone_id[0] = sp.bone_id[1] = sp.bone_id[2] = NO_BONE;

    float d[3] = {cosf(w.body.yaw), sinf(w.body.yaw), 0.35f};
    if (dir_in && finite3(dir_in)) {
        float tmp[3];
        if (norm3(dir_in, tmp)) copy3(d, tmp);
    }
    const float speed = (part == SEVER_HEAD) ? HEAD_LAUNCH_SPEED : LIMB_LAUNCH_SPEED;
    const float vel[3] = {d[0] * speed, d[1] * speed, d[2] * speed + 90.0f};
    const float dt = SUBSTEP;

    const float base_h = w.file ? w.file->height : 120.0f;
    static constexpr float H_MUL[SEVER_PARTS] = {0.5f, 0.88f, 0.72f, 0.72f, 0.48f, 0.48f};
    const float start[3] = {w.body.feet[0], w.body.feet[1], w.body.feet[2] + base_h * H_MUL[part]};
    Joint *pose = people_scratch_pose();
    if (w.file && sample_idle(w.file, pose)) {
        Bone bones[ACTOR_BONES], id{};
        id.column[0][0] = id.column[1][1] = id.column[2][2] = 1.0f;
        actor_bones(w.file, pose, id, bones);
        const uint8_t bid = find_part_bone(w.file, part, bones);
        sp.bone_id[0] = bid;
        if (bid != NO_BONE) {
            const uint32_t root = find_root_bone(w.file);
            if (root < w.file->bones) {
                float diff[3];
                sub3(bones[bid].column[3], bones[root].column[3], diff);
                const float rinv[4] = {-pose[root].turn[0], -pose[root].turn[1], -pose[root].turn[2], pose[root].turn[3]};
                q_rot(rinv, diff, sp.local_off);
            }
        }
    }

    sp.count = (part == SEVER_HEAD) ? 1 : 3;
    sp.radius = (part == SEVER_HEAD) ? HEAD_RADIUS : LIMB_RADIUS;
    sp.q[3] = 1.0f;
    for (int i = 0; i < sp.count; ++i) {
        for (int k = 0; k < 3; ++k) {
            sp.pos[i][k] = start[k] - ((k == 2) ? float(i) * 16.0f : 0.0f);
            sp.prev[i][k] = sp.pos[i][k] - vel[k] * dt;
        }
    }
    if (sp.count == 1) {
        sp.omega[0] = 6.0f, sp.omega[1] = -4.0f, sp.omega[2] = 3.0f;
    } else {
        sp.len[0] = sp.len[1] = 16.0f;
    }
    sp.active = 1;
    sp.resting = 0;
}

// What a blow does to a part of a body: laws 21.30 to 21.37. Whether the part goes at all is asked first, then how.

bool can_cut(const SeverBlow &b) { return (b.part_flags & SEVER_PART_SEVERABLE) != 0; }
bool can_burst(const SeverBlow &b) { return (b.part_flags & SEVER_PART_EXPLODABLE) != 0; }

// The one part that can only burst and still goes without the perk.
bool is_whole_torso(SeverPart part, const SeverBlow &b) {
    return part == SEVER_TORSO && can_burst(b) && !can_cut(b) && (b.part_flags & SEVER_PART_ABSOLUTE) != 0 && (b.flags & SEVER_BLOW_SOLE_PART) != 0;
}

// How much of the chance is a cut, in percent; the rest is a burst.
float cut_share(const SeverBlow &b) {
    if (!can_cut(b)) return 0.0f;
    if (!can_burst(b)) return 100.0f;
    if (b.on_hit == ON_HIT_NORMAL) return 30.0f;
    return b.on_hit == ON_HIT_DISMEMBER ? 100.0f : 0.0f;
}

// Is the weapon made for the only way that is left? ON_HIT_NEITHER never is: its share is always 0 or 100.
bool weapon_fits(uint8_t on_hit, float share) {
    if (share <= 0.0f) return on_hit == ON_HIT_NORMAL || on_hit == ON_HIT_EXPLODE;
    if (share >= 100.0f) return on_hit == ON_HIT_NORMAL || on_hit == ON_HIT_DISMEMBER;
    return true;
}

float chance_without_perk(SeverPart part, const SeverBlow &b, float share) {
    if (!weapon_fits(b.on_hit, share)) return 0.0f;
    if (can_cut(b)) return 75.0f;
    return is_whole_torso(part, b) ? float(b.explode_pct) : 0.0f;
}

float chance_with_perk(SeverPart part, const SeverBlow &b) {
    float chance = 100.0f;
    if (!can_cut(b)) {
        chance = (b.flags & (SEVER_BLOW_CRIPPLED | SEVER_BLOW_CORPSE)) != 0 ? 80.0f : 20.0f;
        if (is_whole_torso(part, b)) chance = fmaxf(chance, float(b.explode_pct));
    }
    return b.on_hit == ON_HIT_NEITHER ? chance * 0.5f : chance;
}

// Does the part go at all, in percent. explode_pct may be up to 255, so the top needs a limit; nothing here is negative.
float chance_to_go(SeverPart part, const SeverBlow &b, float share) {
    if (!can_cut(b) && !can_burst(b)) return 0.0f;
    const bool perk = (b.flags & SEVER_BLOW_BLOODY_MESS) != 0;
    return fminf(perk ? chance_with_perk(part, b) : chance_without_perk(part, b, share), 100.0f);
}

} // namespace

int sever_part_location(SeverPart part) { return (part < SEVER_PARTS) ? PART_LOC[part] : -1; }

bool sever_location_to_part(int location, SeverPart &out_part) {
    for (int i = 0; i < SEVER_PARTS; ++i)
        if (PART_LOC[i] == location) {
            out_part = SeverPart(i);
            return true;
        }
    return false;
}

void sever_chances(SeverPart part, const SeverBlow &b, float &out_explode, float &out_sever) {
    const float share = cut_share(b), chance = chance_to_go(part, b, share);
    out_sever = chance * share / 100.0f;
    out_explode = chance - out_sever;
}

bool sever_decide(SeverPart part, const SeverBlow &b, float roll, SeverWay &out_way) {
    float explode, sever;
    sever_chances(part, b, explode, sever);
    const float pct = roll * 100.0f;
    if (pct >= explode + sever) return false;
    out_way = pct < explode ? SEVER_BURST : SEVER_CUT;
    return true;
}

void sever_record_killing_limb(Game &g, story::Form who, int location) {
    story::PersonNow *pn = g.story.person(who);
    if (!pn) return;
    const uint8_t enc = (location >= 0 && location <= 14) ? uint8_t(location + 1) : uint8_t(0);
    pn->zero[1] = uint8_t((pn->zero[1] & ~story::LIMB_KILL_LOC_MASK) | enc);
}

uint8_t sever_mask(const Game &g, story::Form who) {
    const story::PersonNow *pn = g.story.person(who);
    return pn ? uint8_t(pn->zero[0] & 0x3fu) : uint8_t(0);
}

bool sever_gone(const Game &g, story::Form who, int location) {
    const story::PersonNow *pn = g.story.person(who);
    if (!pn) return false;
    return (pn->zero[0] & story::limb_loc_bit(location)) != 0;
}

void sever_apply_aim_mask(Game &g, story::Form who) {
    if (!g.aims || !who) return;
    const uint8_t mask = sever_mask(g, who);
    if (!mask) return;
    const AimPart *parts = aim_parts(g.aims);
    for (uint8_t k = 0; k < g.aiming.count; ++k) {
        AimEnemy &e = g.aiming.enemies[k];
        if (e.who != who || !e.body) continue;
        bool any = false;
        for (int i = 0; i < e.body->parts && i < int(AIM_PARTS); ++i) {
            const uint32_t pi = uint32_t(e.body->first) + uint32_t(i);
            if (pi >= g.aims->parts) continue;
            const int sp = limb_av_to_sever_part(parts[pi].limb);
            if (sp >= 0 && (mask & (1u << sp))) {
                e.skin &= uint8_t(~(1u << i));
                e.chance[i] = 0.0f;
            }
            if (e.chance[i] > 0.0f) any = true;
        }
        if (!any && e.is == AimEnemy::FREE) e.is = AimEnemy::HIDDEN;
    }
}

bool sever_hit(Game &g, story::Form who, SeverPart part, SeverWay way, const float dir[3], bool transferred_on_death) {
    if (g.sever.off || !who || part >= SEVER_PARTS) return false;
    story::PersonNow *pn = g.story.person(who);
    if (!pn) return false;
    // Law 21.30: living actors never lose a part except by the killing hit (health <= 0).
    const story::PlacedNow &placed = g.story.placed_now(who);
    if (!(placed.flags & story::DEAD) && g.story.value(who, story::HEALTH) > 0.0f) return false;
    const uint8_t bit = uint8_t(1u << part);
    if (pn->zero[0] & bit) return false;

    g.sever.dropped_weapons = 0;
    g.sever.dropped_head_gear = 0;

    // Law 21.32: torso burst marks {0,1,3,5,7,10} gone and sets whole_from_torso (bit 6).
    const bool torso_burst = (part == SEVER_TORSO && way == SEVER_BURST);
    if (torso_burst) pn->zero[0] |= uint8_t(0x3fu | story::LIMB_WHOLE_FROM_TORSO);
    else pn->zero[0] |= bit;

    sever_apply_aim_mask(g, who);

    story::State &st = *g.story.state;
    const bool drop_w = (torso_burst || part == SEVER_L_ARM || part == SEVER_R_ARM) && !transferred_on_death;
    const bool lose_head = torso_burst || part == SEVER_HEAD;
    const bool had_own = (g.story.placed_now(who).flags & story::HAS_OWN) != 0;
    if ((drop_w || lose_head) && g.story.own(who)) {
        const auto *items = story::table<story::Item>(g.story.file, story::ITEMS);
        for (int i = 0; i < st.held; ++i) {
            story::Held &h = st.item[i];
            if (h.who != who || !h.count || !g.story.is(h.item, story::Kind::ITEM)) continue;
            const story::Item &it = items[g.story.index(h.item)];
            if (drop_w && it.type == story::ITEM_WEAPON && (h.worn || !had_own)) {
                h.worn = 0;
                ++g.sever.dropped_weapons;
            } else if (lose_head && h.worn && it.type == story::ITEM_WORN && story::off_with_the_head(it.slots)) {
                h.worn = 0;
                ++g.sever.dropped_head_gear;
            }
        }
    }

    if (way == SEVER_CUT && part != SEVER_TORSO) {
        if (const Walker *w = people_find(g, who)) spawn_piece(g, *w, part, dir);
    }
    return true;
}

void sever_clear(SeverState &s) {
    const uint8_t off = s.off;
    s = {};
    s.off = off;
    s.random = 0x9e3779b9u;
}

static float sever_roll(SeverState &s) {
    uint32_t x = s.random ? s.random : 0x9e3779b9u;
    x ^= x << 13, x ^= x >> 17, x ^= x << 5;
    s.random = x;
    return float(x >> 8) / 16777216.0f;
}

void sever_from_limb_hit(Game &g, const LimbHit &h) {
    if (g.sever.off || !g.aims || !h.who || h.who == player(g) || (!h.dead && !h.dies)) return;
    const Walker *w = people_find(g, h.who);
    const AimBody *b = w && w->file ? aim_body(g.aims, w->file->id, w->file->bones) : nullptr;
    if (!b) return;
    const AimPart *ap = nullptr;
    SeverPart sp = SEVER_TORSO;
    if (h.blast) {
        for (int i = 0; i < b->parts; ++i)
            if (const AimPart &p = aim_parts(g.aims)[b->first + i]; p.limb == 26) {
                ap = &p;
                break;
            }
    } else if (h.part < b->parts) {
        ap = &aim_parts(g.aims)[b->first + h.part];
        const int mapped = limb_av_to_sever_part(ap->limb);
        if (mapped < 0) return;
        sp = SeverPart(mapped);
    }
    if (!ap) return;
    if (h.dies) sever_record_killing_limb(g, h.who, sever_part_location(sp));
    const story::Weapon *wp = h.weapon ? g.story.weapon(h.weapon) : nullptr;
    const bool crippled = h.dead || h.broken || (ap->limb && g.story.value(h.who, ap->limb) <= 0.0f);
    SeverBlow blow{};
    blow.on_hit = SeverOnHit(wp ? ((wp->flags & story::WEAPON_ON_HIT_MASK) >> story::WEAPON_ON_HIT_SHIFT) : 0u);
    blow.flags = uint8_t((h.dead ? SEVER_BLOW_CORPSE : 0) | (crippled ? SEVER_BLOW_CRIPPLED : 0) | (b->parts == 1 ? SEVER_BLOW_SOLE_PART : 0));
    blow.part_flags = ap->sever_flags;
    blow.explode_pct = ap->explode_pct;
    SeverWay way = SEVER_CUT;
    if (sever_decide(sp, blow, sever_roll(g.sever), way))
        sever_hit(g, h.who, sp, way, h.way, /*transferred_on_death=*/true);
}

void sever_before_death(void *ctx, story::Form who, story::Form, story::Form) {
    Game &g = *static_cast<Game *>(ctx);
    if (!g.sever.death_pending || g.battle.limb.who != who) return;
    g.sever.death_pending = 0;
    LimbHit h = g.battle.limb;
    h.dies = true;
    h.dead = false;
    sever_from_limb_hit(g, h);
    g.sever.death_handled = 1;
}

void sever_step(Game &g, float dt) {
    SeverPiece &sp = g.sever.piece;
    if (g.sever.off || !sp.active || sp.resting || !g.room || !(dt > 0.0f)) return;
    if (dt > MAX_DT) dt = MAX_DT;
    const float h = SUBSTEP;
    const int nsteps = int(dt / h + 0.5f);
    const int steps = nsteps > 0 ? nsteps : 1;

    for (int s = 0; s < steps && !sp.resting; ++s) {
        float before[3][3]{};
        for (int i = 0; i < sp.count; ++i) {
            copy3(before[i], sp.pos[i]);
            for (int k = 0; k < 3; ++k) {
                const float v = (sp.pos[i][k] - sp.prev[i][k]) * PIECE_DAMP - (k == 2 ? GRAVITY * h * h : 0.0f);
                sp.prev[i][k] = sp.pos[i][k];
                sp.pos[i][k] += v;
            }
        }
        if (sp.count == 3)
            for (int r = 0; r < LIMB_STICK_ROUNDS; ++r)
                for (int j = 0; j < 2; ++j) solve_stick(sp.pos[j], sp.pos[j + 1], sp.len[j]);
        bool any_hit = false;
        for (int i = 0; i < sp.count; ++i) {
            float hit_p[3];
            if (sweep_point(g, before[i], sp.pos[i], sp.radius, hit_p)) {
                any_hit = true;
                copy3(sp.pos[i], hit_p);
                for (int k = 0; k < 3; ++k) {
                    const float keep = (k == 2) ? PIECE_BOUNCE_KEEP : PIECE_TAN_KEEP;
                    sp.prev[i][k] = sp.pos[i][k] - (sp.pos[i][k] - sp.prev[i][k]) * keep;
                }
            }
        }
        if (sp.count == 1) {
            const float dq[4] = {0.5f * sp.omega[0] * h, 0.5f * sp.omega[1] * h, 0.5f * sp.omega[2] * h, 1.0f};
            q_mul(dq, sp.q, sp.q);
            q_norm(sp.q);
            if (any_hit)
                for (float &w : sp.omega) w *= 0.85f;
        }
        float max_sq = 0.0f;
        for (int i = 0; i < sp.count; ++i) {
            float d[3];
            sub3(sp.pos[i], before[i], d);
            const float m = dot3(d, d);
            if (m > max_sq) max_sq = m;
        }
        sp.age += h;
        // Calm-window sleep: exempt from >= 3 contacts and 40 u tether (law 21.34).
        constexpr float CALM_STEP = CALM_MOVE * (SUBSTEP / CALM_WINDOW);
        if (max_sq < CALM_STEP * CALM_STEP) sp.calm_time += h;
        else sp.calm_time = 0.0f;
        if (sp.calm_time >= CALM_HOLD || sp.age >= SEVER_MAX_TIME) sp.resting = 1;
    }
}

void sever_show(Game &g, Scene &out, const Plane *screen) {
    SeverPiece &sp = g.sever.piece;
    out.has_sever = false;
    if (g.sever.off || !sp.active || !(sever_mask(g, sp.who) & 1u << sp.part)) return; // or they have it back
    const Walker *w = people_find(g, sp.who);
    if (!w || !w->file) return;
    const uint32_t slot = uint32_t(w - g.people.list);
    const Frame at{{{1, 0, 0}, {0, 1, 0}, {0, 0, 1}}, {sp.pos[0][0], sp.pos[0][1], sp.pos[0][2]}};
    if (screen && view_misses(screen, at, w->extent + 24.0f)) return;
    Joint *pose = people_scratch_pose();
    if (!sample_idle(w->file, pose)) return; // decoupled from owner's lying/ragdoll pose

    float rot[4] = {sp.q[0], sp.q[1], sp.q[2], sp.q[3]};
    if (sp.count == 3) {
        static constexpr float DOWN[3] = {0.0f, 0.0f, -1.0f};
        float cur[3];
        sub3(sp.pos[2], sp.pos[0], cur);
        q_between(DOWN, cur, rot);
    }
    float off_w[3] = {0.0f, 0.0f, 0.0f};
    if (sp.bone_id[0] != NO_BONE) q_rot(rot, sp.local_off, off_w);
    const uint32_t root = find_root_bone(w->file);
    if (root < w->file->bones) {
        for (int k = 0; k < 4; ++k) pose[root].turn[k] = rot[k];
        for (int k = 0; k < 3; ++k) pose[root].at[k] = -off_w[k];
        pose[root].at[3] = 0.0f;
    }
    ActorSever &sv = out.sever;
    sv = {};
    sv.who = slot;
    sv.part = uint8_t(sp.part) + 1u; // ActorBatch::zero part id (1..=6)
    sv.pose = pose;
    copy3(sv.feet, sp.pos[0]);
    for (float &t : sv.lit.tint) t = 1.0f;
    sv.lit.flat = 1.0f;
    for (uint32_t i = 0; i < out.actor_count; ++i)
        if (out.actors[i].who == slot) sv.lit = out.actors[i].lit;
    out.has_sever = true;
}

} // namespace play
