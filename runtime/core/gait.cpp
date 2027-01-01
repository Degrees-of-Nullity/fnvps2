#include "gait.h"

#include <math.h>
#include <string.h>

#ifndef _EE
uint32_t gait_air_bones = 0;
#endif

namespace {

#ifndef _EE
static void air_bones(const ActorHeader *a, const Joint *pose, const Bone &place, Bone *out) {
    ++gait_air_bones;
    actor_bones(a, pose, place, out);
}
#else
static void air_bones(const ActorHeader *a, const Joint *pose, const Bone &place, Bone *out) {
    actor_bones(a, pose, place, out);
}
#endif

struct WQ {
    float q[4], p[3];
};

// The same interpolation as actor_sample, for one private evaluation of RUN: finding the feet-apart moment
// is a calculation on the file, not a sampled movement of a person.
inline void between_raw(const int16_t *a, const int16_t *b, float k, float *out) {
    const float a0 = float(a[0]), a1 = float(a[1]), a2 = float(a[2]), a3 = float(a[3]);
    const float b0 = float(b[0]), b1 = float(b[1]), b2 = float(b[2]), b3 = float(b[3]);
    const float kb = a0 * b0 + a1 * b1 + a2 * b2 + a3 * b3 < 0.0f ? -k : k, ka = 1.0f - k;
    const float x = a0 * ka + b0 * kb, y = a1 * ka + b1 * kb, z = a2 * ka + b2 * kb, w = a3 * ka + b3 * kb;
    const float scale = 1.0f / sqrtf(x * x + y * y + z * z + w * w);
    out[0] = x * scale, out[1] = y * scale, out[2] = z * scale, out[3] = w * scale;
}
void sample_raw(const ActorHeader *a, const ActorAnimation *m, float seconds, Joint *out) {
#ifndef _EE
    ++actor_sample_calls; // the poses worked out here count as the others do (#164)
#endif
    float at = seconds * m->rate;
    const float count = float(m->poses);
    if (m->loops) at -= floorf(at / count) * count;
    else at = fminf(at, count - 1.0f);
    if (!(at >= 0.0f)) at = 0.0f;
    uint32_t first = uint32_t(at);
    if (first >= m->poses) first = m->poses - 1;
    const uint32_t second = first + 1 < m->poses ? first + 1 : (m->loops ? 0 : first);
    const float k = fminf(at - float(first), 1.0f);
    const ActorBone *bone = actor_table<ActorBone>(a, a->bone_offset);
    const int16_t(*turns)[4] = actor_table<int16_t[4]>(a, m->turn_offset);
    const int16_t(*p)[4] = turns + first * a->bones, (*q)[4] = turns + second * a->bones;
    for (uint32_t i = 0; i < a->bones; ++i) {
        between_raw(p[i], q[i], k, out[i].turn);
        for (int j = 0; j < 3; ++j) out[i].at[j] = bone[i].at[j];
        out[i].at[3] = 1.0f;
    }
    const uint8_t *mover = actor_table<uint8_t>(a, m->mover_offset);
    const int16_t(*moves)[3] = actor_table<int16_t[3]>(a, m->move_offset);
    const int16_t(*s)[3] = moves + first * m->movers, (*e)[3] = moves + second * m->movers;
    for (uint32_t i = 0; i < m->movers; ++i)
        for (int j = 0; j < 3; ++j) out[mover[i]].at[j] = (float(s[i][j]) * (1.0f - k) + float(e[i][j]) * k) * m->unit;
}

inline float qdot(const float *a, const float *b) { return a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3]; }
inline void qnorm(float q[4]) {
    const float l = sqrtf(qdot(q, q));
    if (l > 1e-8f) {
        const float k = 1.0f / l;
        for (int i = 0; i < 4; ++i) q[i] *= k;
    } else {
        q[0] = q[1] = q[2] = 0.0f, q[3] = 1.0f;
    }
}
inline void qmul(const float *a, const float *b, float *o) {
    const float r[4] = {
        a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
        a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
        a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
    };
    memcpy(o, r, sizeof r);
}
inline void qconj(const float *q, float *o) { o[0] = -q[0], o[1] = -q[1], o[2] = -q[2], o[3] = q[3]; }
inline void qrot(const float *q, const float *v, float *o) {
    const float tx = 2.0f * (q[1] * v[2] - q[2] * v[1]);
    const float ty = 2.0f * (q[2] * v[0] - q[0] * v[2]);
    const float tz = 2.0f * (q[0] * v[1] - q[1] * v[0]);
    o[0] = v[0] + q[3] * tx + (q[1] * tz - q[2] * ty);
    o[1] = v[1] + q[3] * ty + (q[2] * tx - q[0] * tz);
    o[2] = v[2] + q[3] * tz + (q[0] * ty - q[1] * tx);
}
void qslerp(const float *a, const float *b, float w, float *o) {
    if (w <= 0.0f) {
        memcpy(o, a, 4 * sizeof *o);
        return;
    }
    if (w >= 1.0f) {
        memcpy(o, b, 4 * sizeof *o);
        return;
    }
    const float d = qdot(a, b), s = d < 0.0f ? -w : w, k = 1.0f - w;
    for (int i = 0; i < 4; ++i) o[i] = a[i] * k + b[i] * s;
    qnorm(o);
}
void qz(float angle, float q[4]) { q[0] = q[1] = 0.0f, q[2] = sinf(angle * 0.5f), q[3] = cosf(angle * 0.5f); }

void world_of(const ActorHeader *a, const Joint *pose, WQ *out) {
    const ActorBone *bone = actor_table<ActorBone>(a, a->bone_offset);
    for (uint32_t i = 0; i < a->bones; ++i) {
        const uint32_t par = bone[i].parent;
        const WQ parent = par == NO_PARENT ? WQ{{0, 0, 0, 1}, {0, 0, 0}} : out[par];
        qmul(parent.q, pose[i].turn, out[i].q);
        qnorm(out[i].q);
        float off[3];
        qrot(parent.q, pose[i].at, off);
        for (int k = 0; k < 3; ++k) out[i].p[k] = parent.p[k] + off[k];
    }
}

bool descends_from(const ActorBone *b, uint32_t i, uint32_t top) {
    while (i != NO_PARENT) {
        if (i == top) return true;
        i = b[i].parent;
    }
    return false;
}

} // namespace

bool gait_join(const ActorHeader *a, const Joint *lower, const Joint *upper, float hip, Joint *out) {
    if (!a || !lower || !upper || !out || a->bones == 0 || a->bones > ACTOR_BONES) return false;
    const ActorBone *b = actor_table<ActorBone>(a, a->bone_offset);
    uint32_t head = NO_PARENT, root = NO_PARENT;
    for (uint32_t i = 0; i < a->bones; ++i) {
        if (b[i].parent == NO_PARENT && root == NO_PARENT) root = i;
        if (head == NO_PARENT && (b[i].role == BONE_HEAD || b[i].name == 6)) head = i;
    }
    uint32_t chain[ACTOR_BONES];
    uint32_t nchain = 0;
    // The spine bones are those named 1..3 that lie on the way from the root to the head.
    if (head != NO_PARENT) {
        uint32_t path[ACTOR_BONES];
        uint32_t n = 0;
        for (uint32_t i = head; i != NO_PARENT && n < ACTOR_BONES; i = b[i].parent) path[n++] = i;
        for (uint32_t k = n; k > 0; --k) {
            const uint32_t i = path[k - 1];
            if (b[i].name >= 1 && b[i].name <= 3) chain[nchain++] = i;
        }
    }
    if (nchain == 0) {
        // No head or no names: take any named spine bones in order.
        for (uint32_t name = 1; name <= 3; ++name)
            for (uint32_t i = 0; i < a->bones; ++i)
                if (b[i].name == name) chain[nchain++] = i;
    }
    if (nchain == 0) return false;
    if (nchain > 3) nchain = 3;
    uint32_t hip_bone = b[chain[0]].parent;
    if (hip_bone == NO_PARENT) hip_bone = chain[0];

    WQ lw[ACTOR_BONES], uw[ACTOR_BONES], target[ACTOR_BONES];
    world_of(a, lower, lw);
    world_of(a, upper, uw);
    const float pivot[3] = {lw[hip_bone].p[0], lw[hip_bone].p[1], lw[hip_bone].p[2]};
    float rz[4], rzc[4];
    qz(hip, rz);
    qconj(rz, rzc);
    const float dz = root == NO_PARENT ? 0.0f : lw[root].p[2] - uw[root].p[2];

    bool is_spine[ACTOR_BONES] = {};
    for (uint32_t j = 0; j < nchain; ++j) is_spine[chain[j]] = true;

    for (uint32_t i = 0; i < a->bones; ++i) {
        const bool in_upper_tree = descends_from(b, i, chain[0]);
        if (i == chain[0]) continue; // spine handled below
        if (!in_upper_tree) {
            if (hip != 0.0f && descends_from(b, i, hip_bone)) {
                qmul(rz, lw[i].q, target[i].q);
                qnorm(target[i].q);
                float rel[3] = {lw[i].p[0] - pivot[0], lw[i].p[1] - pivot[1], lw[i].p[2] - pivot[2]}, rot[3];
                qrot(rz, rel, rot);
                for (int k = 0; k < 3; ++k) target[i].p[k] = pivot[k] + rot[k];
            } else {
                target[i] = lw[i];
            }
        } else {
            if (is_spine[i]) continue; // spine handled below
            memcpy(target[i].q, uw[i].q, sizeof target[i].q);
            for (int k = 0; k < 3; ++k) target[i].p[k] = uw[i].p[k] + (k == 2 ? dz : 0.0f);
        }
    }
    for (uint32_t j = 0; j < nchain; ++j) {
        const uint32_t i = chain[j];
        float from_q[4], to_q[4], from_p[3], to_p[3];
        if (hip != 0.0f) {
            qmul(rz, lw[i].q, from_q);
            qnorm(from_q);
            float rel[3] = {lw[i].p[0] - pivot[0], lw[i].p[1] - pivot[1], lw[i].p[2] - pivot[2]}, rot[3];
            qrot(rz, rel, rot);
            for (int k = 0; k < 3; ++k) from_p[k] = pivot[k] + rot[k];
        } else {
            memcpy(from_q, lw[i].q, sizeof from_q);
            memcpy(from_p, lw[i].p, sizeof from_p);
        }
        memcpy(to_q, uw[i].q, sizeof to_q);
        for (int k = 0; k < 3; ++k) to_p[k] = uw[i].p[k] + (k == 2 ? dz : 0.0f);
        const float w = float(j + 1) / float(nchain);
        qslerp(from_q, to_q, w, target[i].q);
        for (int k = 0; k < 3; ++k) target[i].p[k] = from_p[k] + (to_p[k] - from_p[k]) * w;
    }

    // Local poses: lower bones unchanged but the hip bone whose own turn is the extra rotation; upper
    // descendants copy their target animation; spine bones get the turns and places that hit their worlds.
    for (uint32_t i = 0; i < a->bones; ++i) {
        const bool in_upper_tree = descends_from(b, i, chain[0]);
        if (!in_upper_tree) {
            out[i] = lower[i];
            continue;
        }
        if (!is_spine[i]) {
            out[i] = upper[i];
            continue;
        }
        const uint32_t par = b[i].parent;
        const float *pq = par == NO_PARENT ? nullptr : target[par].q;
        const float *pp = par == NO_PARENT ? nullptr : target[par].p;
        const float idq[4] = {0, 0, 0, 1}, idp[3] = {0, 0, 0};
        const float *parent_q = pq ? pq : idq, *parent_p = pp ? pp : idp;
        float pqi[4], rel[3];
        qconj(parent_q, pqi);
        qmul(pqi, target[i].q, out[i].turn);
        qnorm(out[i].turn);
        for (int k = 0; k < 3; ++k) rel[k] = target[i].p[k] - parent_p[k];
        qrot(pqi, rel, out[i].at);
        out[i].at[3] = 1.0f;
    }
    // The hip bone's own local turn, when it has a parent that was not rotated.
    if (hip != 0.0f && !descends_from(b, hip_bone, chain[0])) {
        const uint32_t par = b[hip_bone].parent;
        const float idq[4] = {0, 0, 0, 1};
        const float *pq = par == NO_PARENT ? idq : lw[par].q;
        float pqi[4], own[4];
        qconj(pq, pqi);
        qmul(rz, lw[hip_bone].q, own);
        qmul(pqi, own, out[hip_bone].turn);
        qnorm(out[hip_bone].turn);
        for (int k = 0; k < 3; ++k) out[hip_bone].at[k] = lower[hip_bone].at[k];
        out[hip_bone].at[3] = lower[hip_bone].at[3];
    }
    return true;
}

uint16_t gait_air_code(const ActorHeader *actor) {
    if (!actor || actor->bones == 0 || actor->bones > ACTOR_BONES) return 0xffffu;
    const ActorAnimation *m = actor_animation(actor, ANIMATION_RUN);
    if (!m || !m->poses || !(m->rate > 0.0f)) return 0xffffu;
    static constexpr float ZERO[3] = {0, 0, 0};
    const Bone place = actor_place(ZERO, 0.0f);
    const ActorBone *b = actor_table<ActorBone>(actor, actor->bone_offset);
    Joint pose[ACTOR_BONES];
    Bone bones[ACTOR_BONES];
    const ActorAnimation *ref = actor_animation(actor, ANIMATION_IDLE);
    if (!ref) ref = m;
    sample_raw(actor, ref, 0.0f, pose);
    air_bones(actor, pose, place, bones);
    uint32_t root = NO_PARENT;
    for (uint32_t i = 0; i < actor->bones; ++i)
        if (b[i].parent == NO_PARENT) {
            root = i;
            break;
        }
    if (root == NO_PARENT) return 0xffffu;
    const float root_y = bones[root].column[3][1];
    uint32_t left = NO_BONE, right = NO_BONE;
    float lz = 1e30f, rz = 1e30f;
    for (uint32_t i = 0; i < actor->bones; ++i) {
        if (i == root || b[i].role == BONE_WEAPON || b[i].role == BONE_HEAD || b[i].role == BONE_NECK) continue;
        const float z = bones[i].column[3][2], y = bones[i].column[3][1] - root_y;
        if (y > 0.5f && z < lz) left = i, lz = z;
        if (y < -0.5f && z < rz) right = i, rz = z;
    }
    if (left == NO_BONE || right == NO_BONE || left == right) {
        // A body without named sides: take the two lowest bones that are not the root.
        uint32_t first = NO_BONE, second = NO_BONE;
        float fz = 1e30f, sz = 1e30f;
        for (uint32_t i = 0; i < actor->bones; ++i) {
            if (i == root || b[i].role == BONE_WEAPON) continue;
            const float z = bones[i].column[3][2];
            if (z < fz) second = first, sz = fz, first = i, fz = z;
            else if (z < sz) second = i, sz = z;
        }
        if (first == NO_BONE || second == NO_BONE) return 0xffffu;
        left = first, right = second;
    }
    const float period = (m->loops ? float(m->poses) : float(m->poses > 1 ? m->poses - 1 : 1)) / m->rate;
    constexpr int SAMPLES = 64;
    float best = -1.0f;
    int best_i = 0;
    for (int s = 0; s < SAMPLES; ++s) {
        const float t = period * float(s) / float(SAMPLES);
        sample_raw(actor, m, t, pose);
        air_bones(actor, pose, place, bones);
        const float *p = bones[left].column[3], *q = bones[right].column[3];
        const float dx = p[0] - q[0], dy = p[1] - q[1], dz = p[2] - q[2], d = dx * dx + dy * dy + dz * dz;
        if (d > best) best = d, best_i = s;
    }
    // Look closer around the best sample.
    const float step = period / float(SAMPLES);
    const float center = period * float(best_i) / float(SAMPLES);
    bool refined = false;
    int best_k = 0;
    for (int k = -8; k <= 8; ++k) {
        const float t = center + step * float(k) / 8.0f;
        const float at = m->loops ? fmodf(fmodf(t, period) + period, period) : fminf(fmaxf(t, 0.0f), period);
        sample_raw(actor, m, at, pose);
        air_bones(actor, pose, place, bones);
        const float *p = bones[left].column[3], *q = bones[right].column[3];
        const float dx = p[0] - q[0], dy = p[1] - q[1], dz = p[2] - q[2], d = dx * dx + dy * dy + dz * dz;
        if (d > best) best = d, best_k = k, refined = true;
    }
    return refined ? uint16_t((uint16_t(best_i) << 5) | uint16_t(best_k + 8)) : uint16_t((uint16_t(best_i) << 5) | 31u);
}

float gait_air_decode(const ActorHeader *actor, uint16_t code) {
    if (code == 0xffffu || !actor || actor->bones == 0 || actor->bones > ACTOR_BONES) return -1.0f;
    const ActorAnimation *m = actor_animation(actor, ANIMATION_RUN);
    if (!m || !m->poses || !(m->rate > 0.0f)) return -1.0f;
    const float period = (m->loops ? float(m->poses) : float(m->poses > 1 ? m->poses - 1 : 1)) / m->rate;
    constexpr int SAMPLES = 64;
    const float step = period / float(SAMPLES);
    const float center = period * float(code >> 5) / float(SAMPLES);
    const uint32_t fine = code & 31u;
    if (fine == 31u) return center;
    const float t = center + step * float(int(fine) - 8) / 8.0f;
    return m->loops ? fmodf(fmodf(t, period) + period, period) : fminf(fmaxf(t, 0.0f), period);
}

bool gait_air_moment(const ActorHeader *actor, float &seconds) {
    const uint16_t code = gait_air_code(actor);
    if (code == 0xffffu) return false;
    seconds = gait_air_decode(actor, code);
    return true;
}
