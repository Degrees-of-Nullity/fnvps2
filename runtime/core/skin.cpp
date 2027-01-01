#include "acts.h"
#include "packet.h"

#include <math.h>
#include <memory>
#include <string.h>

static bool finite(float v) { return v - v == 0.0f; }
static bool side_ok(uint32_t side) { return side >= 8 && side <= 256 && (side & (side - 1)) == 0; }

// Two directions at right angles, or none.
static bool faces_ok(const ActorBone &b) {
    if (b.name > ACT_BONES) return false;
    int a = 0, u = 0, both = 0;
    for (int k = 0; k < 3; k++) a += b.ahead[k] * b.ahead[k], u += b.up[k] * b.up[k], both += b.ahead[k] * b.up[k];
    if (a == 0 && u == 0) return true;
    return a > 124 * 124 && a < 130 * 130 && u > 124 * 124 && u < 130 * 130 && both > -600 && both < 600;
}

static uint32_t head_of(const ActorHeader *a) {
    const ActorBone *bone = actor_table<ActorBone>(a, a->bone_offset);
    for (uint32_t i = 0; i < a->bones; i++)
        if (bone[i].role == BONE_HEAD) return i;
    return NO_PARENT;
}

const ActorHeader *actor_hands(const void *entry, uint32_t &size, uint32_t &hands_size) {
    HandsNote note;
    if (size < sizeof(ActorHeader) + sizeof note || size % 16) return nullptr;
    memcpy(&note, static_cast<const uint8_t *>(entry) + size - sizeof note, sizeof note);
    if (memcmp(note.magic, "HAND", 4) != 0 || note.version != HANDS_VERSION || note.offset % 16 || note.offset < sizeof(ActorHeader)) return nullptr;
    if (note.offset > size - sizeof note || note.bytes != size - sizeof note - note.offset) return nullptr;
    size = note.offset;
    hands_size = note.bytes;
    return reinterpret_cast<const ActorHeader *>(static_cast<const uint8_t *>(entry) + note.offset);
}

const char *actor_check(const ActorHeader *a, uint32_t size) {
    auto inside = [size](uint32_t offset, uint64_t count, uint32_t each, uint32_t align) {
        return offset % align == 0 && count <= size && offset + count * each <= size;
    };
    if (size < sizeof(ActorHeader) || memcmp(a->magic, "ACTR", 4) != 0) return "actor: not an actor file";
    if (a->version != 3) return "actor: unknown version";
    if (a->bones == 0 || a->bones > ACTOR_BONES || a->points == 0 || a->points > ACTOR_POINTS || a->textures > ACTOR_TEXTURES) return "actor: too large or empty";
    if (!inside(a->texture_offset, a->textures, sizeof(RoomTexture), 4) || !inside(a->batch_offset, a->batches, sizeof(ActorBatch), 4) ||
        !inside(a->corner_offset, a->corners, sizeof(ActorCorner), 4) || !inside(a->index_offset, a->corners, 2, 2) ||
        !inside(a->weight_offset, a->weights, 16, 16) || !inside(a->run_offset, a->runs, sizeof(ActorRun), 4) || !inside(a->normal_offset, a->points, 4, 4) ||
        !inside(a->bone_offset, a->bones, sizeof(ActorBone), 4) || !inside(a->animation_offset, a->animations, sizeof(ActorAnimation), 4))
        return "actor: table out of range";
    if (!(a->reach > 0.0f) || !finite(a->reach) || !finite(a->height)) return "actor: bad size";

    const RoomTexture *t = actor_table<RoomTexture>(a, a->texture_offset);
    for (uint32_t i = 0; i < a->textures; i++)
        if (!side_ok(t[i].width) || !side_ok(t[i].height) || t[i].kind > CUTOUT || !inside(t[i].palette_offset, 1024, 1, 16) ||
            !inside(t[i].index_offset, uint32_t(t[i].width) * t[i].height, 1, 16))
            return "actor: bad texture";
    const ActorBatch *b = actor_table<ActorBatch>(a, a->batch_offset);
    uint32_t next = 0;
    for (uint32_t i = 0; i < a->batches; i++) {
        if (b[i].count == 0 || b[i].count > BATCH_VERTICES || b[i].count % 3 != 0 || b[i].texture >= a->textures || b[i].first != next) return "actor: bad batch";
        if ((b[i].zero & ~ACTOR_BATCH_VALID_MASK) != 0 || (b[i].zero & ACTOR_BATCH_PART_MASK) > ACTOR_BATCH_MAX_PART) return "actor: bad batch";
        next += b[i].count;
        if (next > a->corners) return "actor: batch out of range";
    }
    if (next != a->corners) return "actor: corners without a batch";
    const uint16_t *index = actor_table<uint16_t>(a, a->index_offset);
    const ActorCorner *c = actor_table<ActorCorner>(a, a->corner_offset);
    for (uint32_t i = 0; i < a->corners; i++) {
        if (index[i] >= a->points) return "actor: no such point";
        if (!finite(c[i].uv[0]) || !finite(c[i].uv[1])) return "actor: bad texture coordinate";
        for (int k = 0; k < 3; k++)
            if (c[i].color[k] > ACTOR_BRIGHTEST) return "actor: too bright";
    }

    const ActorBone *bone = actor_table<ActorBone>(a, a->bone_offset);
    for (uint32_t i = 0; i < a->bones; i++)
        if ((bone[i].parent != NO_PARENT && bone[i].parent >= i) || bone[i].role >= BONE_ROLES || !faces_ok(bone[i]) || !finite(bone[i].at[0]) || !finite(bone[i].at[1]) || !finite(bone[i].at[2]))
            return "actor: bad bone";
    const ActorRun *r = actor_table<ActorRun>(a, a->run_offset);
    uint64_t points = 0, weights = 0;
    for (uint32_t i = 0; i < a->runs; i++) {
        if (r[i].bone >= a->bones || (r[i].second != NO_BONE && r[i].second >= a->bones)) return "actor: a point on no bone";
        points += r[i].points;
        weights += uint64_t(r[i].points) * (r[i].second == NO_BONE ? 1 : 2);
    }
    if (points != a->points || weights != a->weights) return "actor: points and weights disagree";
    const float(*w)[4] = actor_table<float[4]>(a, a->weight_offset);
    for (uint32_t i = 0, at = 0; i < a->runs; i++) {
        const uint32_t each = r[i].second == NO_BONE ? 1 : 2;
        for (uint32_t n = 0; n < r[i].points; n++, at += each) {
            float sum = 0.0f;
            for (uint32_t k = 0; k < each; k++) {
                sum += w[at + k][3];
                for (int j = 0; j < 4; j++)
                    if (!(fabsf(w[at + k][j]) <= a->reach * 4.0f + 1.0f)) return "actor: bad weight";
            }
            if (!(fabsf(sum - 1.0f) < 1e-3f)) return "actor: weights do not add up";
        }
    }

    if (!inside(a->face_offset, uint32_t(a->opens) + a->shuts, sizeof(ActorShift), 4)) return "actor: table out of range";
    const ActorShift *f = actor_table<ActorShift>(a, a->face_offset);
    for (uint32_t i = 0; i < uint32_t(a->opens) + a->shuts; i++)
        if (f[i].point >= a->points || (i != 0 && i != a->opens && f[i].point <= f[i - 1].point)) return "actor: bad face";
    if (a->opens + a->shuts > 0 && head_of(a) == NO_PARENT) return "actor: a face without a head";

    const ActorAnimation *m = actor_table<ActorAnimation>(a, a->animation_offset);
    for (uint32_t i = 0; i < a->animations; i++) {
        if (m[i].role >= ANIMATION_ROLES || m[i].poses == 0 || !(m[i].rate > 0.0f) || !finite(m[i].rate) || !finite(m[i].travel[0]) || !finite(m[i].travel[1]) ||
            !(m[i].unit >= 0.0f) || !finite(m[i].unit) || m[i].movers > a->bones)
            return "actor: bad animation";
        const uint64_t turns = uint64_t(m[i].poses) * a->bones;
        if (!inside(m[i].turn_offset, turns, 8, 2) || !inside(m[i].move_offset, uint64_t(m[i].poses) * m[i].movers, 6, 2) || !inside(m[i].mover_offset, m[i].movers, 1, 1) ||
            !inside(m[i].box_offset, m[i].poses, 12, 2))
            return "actor: animation out of range";
        const int16_t(*q)[4] = actor_table<int16_t[4]>(a, m[i].turn_offset);
        for (uint64_t k = 0; k < turns; k++) {
            float length = 0.0f;
            for (int16_t v : q[k]) length += float(v) * float(v);
            // Halfway between two of these is never near zero, once the shorter way is taken.
            if (!(length > 1.0e9f && length < 1.15e9f)) return "actor: bad turn";
        }
        const uint8_t *mover = actor_table<uint8_t>(a, m[i].mover_offset);
        for (uint32_t k = 0; k < m[i].movers; k++)
            if (mover[k] >= a->bones) return "actor: no such moving bone";
    }
    return nullptr;
}

const ActorAnimation *actor_animation(const ActorHeader *a, AnimationRole role) {
    const ActorAnimation *m = actor_table<ActorAnimation>(a, a->animation_offset);
    for (uint32_t i = 0; i < a->animations; i++)
        if (m[i].role == role) return m + i;
    return nullptr;
}

// Between two turns, the shorter way, made one long again. Written out for the console's compiler, as in actor_points.
template <class T> static void between(const T *a, const T *b, float k, float *out) {
    const float a0 = float(a[0]), a1 = float(a[1]), a2 = float(a[2]), a3 = float(a[3]);
    const float b0 = float(b[0]), b1 = float(b[1]), b2 = float(b[2]), b3 = float(b[3]);
    const float kb = a0 * b0 + a1 * b1 + a2 * b2 + a3 * b3 < 0.0f ? -k : k, ka = 1.0f - k;
    const float x = a0 * ka + b0 * kb, y = a1 * ka + b1 * kb, z = a2 * ka + b2 * kb, w = a3 * ka + b3 * kb;
    const float scale = 1.0f / sqrtf(x * x + y * y + z * z + w * w);
    out[0] = x * scale, out[1] = y * scale, out[2] = z * scale, out[3] = w * scale;
}

// The two poses around a moment, and how far it is from the first to the second.
struct Moment {
    uint32_t first, second;
    float k;
};
static Moment moment_of(const ActorAnimation *m, float seconds) {
    float at = seconds * m->rate;
    const float count = float(m->poses);
    if (m->loops) {
        at -= floorf(at / count) * count;
    } else {
        at = fminf(at, count - 1.0f);
    }
    if (!(at >= 0.0f)) at = 0.0f;
    uint32_t first = uint32_t(at);
    if (first >= m->poses) first = m->poses - 1; // rounding
    return {first, first + 1 < m->poses ? first + 1 : (m->loops ? 0 : first), fminf(at - float(first), 1.0f)};
}

#ifndef _EE
uint32_t actor_sample_calls = 0;
#endif
void actor_sample(const ActorHeader *a, const ActorAnimation *m, float seconds, Joint *out) {
#ifndef _EE
    ++actor_sample_calls;
#endif
    const auto [first, second, k] = moment_of(m, seconds);
    const ActorBone *bone = actor_table<ActorBone>(a, a->bone_offset);
    const int16_t(*turns)[4] = actor_table<int16_t[4]>(a, m->turn_offset);
    const int16_t(*p)[4] = turns + first * a->bones, (*q)[4] = turns + second * a->bones;
    for (uint32_t i = 0; i < a->bones; i++) {
        between(p[i], q[i], k, out[i].turn);
        for (int j = 0; j < 3; j++) out[i].at[j] = bone[i].at[j];
        out[i].at[3] = 1.0f;
    }
    const uint8_t *mover = actor_table<uint8_t>(a, m->mover_offset);
    const int16_t(*moves)[3] = actor_table<int16_t[3]>(a, m->move_offset);
    const int16_t(*s)[3] = moves + first * m->movers, (*e)[3] = moves + second * m->movers;
    for (uint32_t i = 0; i < m->movers; i++)
        for (int j = 0; j < 3; j++) out[mover[i]].at[j] = (float(s[i][j]) * (1.0f - k) + float(e[i][j]) * k) * m->unit;
}

bool actor_box(const ActorHeader *a, const ActorAnimation *m, float seconds, float low[3], float high[3]) {
    if (!m->box_offset) return false;
    const Moment at = moment_of(m, seconds);
    const int16_t(*box)[2][3] = actor_table<int16_t[2][3]>(a, m->box_offset);
    for (uint32_t pose : {at.first, at.second})
        for (int i = 0; i < 3; i++) low[i] = fminf(low[i], float(box[pose][0][i])), high[i] = fmaxf(high[i], float(box[pose][1][i]));
    return true;
}

void actor_blend(const ActorHeader *a, Joint *pose, const Joint *other, float weight) {
    for (uint32_t i = 0; i < a->bones; i++) {
        between(pose[i].turn, other[i].turn, weight, pose[i].turn);
        for (int j = 0; j < 3; j++) pose[i].at[j] += (other[i].at[j] - pose[i].at[j]) * weight;
    }
}

static float length(const float *v) { return sqrtf(v[0] * v[0] + v[1] * v[1] + v[2] * v[2]); }

float actor_extent(const ActorHeader *a) {
    const ActorBone *bone = actor_table<ActorBone>(a, a->bone_offset);
    const ActorAnimation *m = actor_table<ActorAnimation>(a, a->animation_offset);
    float arm[ACTOR_BONES]; // the farthest that a bone's origin gets
    for (uint32_t i = 0; i < a->bones; i++) arm[i] = length(bone[i].at);
    for (uint32_t i = 0; i < a->animations; i++) {
        const uint8_t *mover = actor_table<uint8_t>(a, m[i].mover_offset);
        const int16_t(*move)[3] = actor_table<int16_t[3]>(a, m[i].move_offset);
        for (uint32_t k = 0; k < m[i].poses * m[i].movers; k++) {
            const float at[3] = {float(move[k][0]), float(move[k][1]), float(move[k][2])};
            float &most = arm[mover[k % m[i].movers]];
            most = fmaxf(most, length(at) * m[i].unit);
        }
    }
    for (uint32_t i = 0; i < a->bones; i++)
        if (bone[i].parent != NO_PARENT) arm[i] += arm[bone[i].parent];
    const ActorRun *run = actor_table<ActorRun>(a, a->run_offset);
    const float(*w)[4] = actor_table<float[4]>(a, a->weight_offset);
    float most = 0.0f;
    for (uint32_t i = 0; i < a->runs; i++)
        for (uint32_t n = 0; n < run[i].points; n++) {
            float far = length(*w) + fabsf((*w)[3]) * arm[run[i].bone];
            w++;
            if (run[i].second != NO_BONE) {
                far += length(*w) + fabsf((*w)[3]) * arm[run[i].second];
                w++;
            }
            most = fmaxf(most, far);
        }
    const ActorShift *f = actor_table<ActorShift>(a, a->face_offset);
    float opens = 0.0f, shuts = 0.0f;
    for (uint32_t i = 0; i < uint32_t(a->opens) + a->shuts; i++) {
        const float by[3] = {float(f[i].by[0]), float(f[i].by[1]), float(f[i].by[2])};
        float &longest = i < a->opens ? opens : shuts;
        longest = fmaxf(longest, length(by) * FACE_UNIT);
    }
    return (most + opens + shuts) * 1.001f; // rounding
}

Bone actor_place(const float feet[3], float yaw) {
    const float c = cosf(yaw), s = sinf(yaw);
    return {{{c, s, 0, 0}, {-s, c, 0, 0}, {0, 0, 1, 0}, {feet[0], feet[1], feet[2], 1}}};
}

void actor_bones(const ActorHeader *a, const Joint *pose, const Bone &place, Bone *out) {
    const ActorBone *bone = actor_table<ActorBone>(a, a->bone_offset);
    for (uint32_t i = 0; i < a->bones; i++) {
        const auto &p = (bone[i].parent == NO_PARENT ? place : out[bone[i].parent]).column;
        const float x = pose[i].turn[0], y = pose[i].turn[1], z = pose[i].turn[2], w = pose[i].turn[3];
        const float x2 = x + x, y2 = y + y, z2 = z + z;
        const float own[4][3] = {
            {1.0f - y * y2 - z * z2, x * y2 + w * z2, x * z2 - w * y2},
            {x * y2 - w * z2, 1.0f - x * x2 - z * z2, y * z2 + w * x2},
            {x * z2 + w * y2, y * z2 - w * x2, 1.0f - x * x2 - y * y2},
            {pose[i].at[0], pose[i].at[1], pose[i].at[2]},
        };
        for (int c = 0; c < 4; c++) {
            const float last = c == 3 ? 1.0f : 0.0f;
            for (int r = 0; r < 3; r++) out[i].column[c][r] = p[0][r] * own[c][0] + p[1][r] * own[c][1] + p[2][r] * own[c][2] + p[3][r] * last;
            out[i].column[c][3] = last;
        }
    }
}

// Adds what the second bone of `n` points says; `w` steps over the first bone's.
static void add_bone(const Bone &bone, const float (*w)[4], uint32_t n, float (*out)[4]) {
    const float(*m)[4] = bone.column;
    const float ax = m[0][0], ay = m[0][1], az = m[0][2], bx = m[1][0], by = m[1][1], bz = m[1][2];
    const float cx = m[2][0], cy = m[2][1], cz = m[2][2], dx = m[3][0], dy = m[3][1], dz = m[3][2];
    for (uint32_t k = 0; k < n; k++) {
        const float x = w[2 * k][0], y = w[2 * k][1], z = w[2 * k][2], one = w[2 * k][3];
        out[k][0] += ax * x + bx * y + cx * z + dx * one;
        out[k][1] += ay * x + by * y + cy * z + dy * one;
        out[k][2] += az * x + bz * y + cz * z + dz * one;
    }
}

void actor_points(const ActorHeader *a, const Bone *bones, float (*out)[4]) {
    const ActorRun *run = actor_table<ActorRun>(a, a->run_offset);
    const float(*w)[4] = actor_table<float[4]>(a, a->weight_offset);
    for (uint32_t i = 0; i < a->runs; i++) {
        // Written out with a name for each number: the compiler for the console keeps them in
        // registers only this way, and it is the difference between 60 and 30 instructions a point.
        const float(*m)[4] = bones[run[i].bone].column;
        const float ax = m[0][0], ay = m[0][1], az = m[0][2], bx = m[1][0], by = m[1][1], bz = m[1][2];
        const float cx = m[2][0], cy = m[2][1], cz = m[2][2], dx = m[3][0], dy = m[3][1], dz = m[3][2];
        const uint32_t n = run[i].points;
        if (run[i].second == NO_BONE) {
            for (uint32_t k = 0; k < n; k++) {
                const float x = w[k][0], y = w[k][1], z = w[k][2];
                out[k][0] = ax * x + bx * y + cx * z + dx;
                out[k][1] = ay * x + by * y + cy * z + dy;
                out[k][2] = az * x + bz * y + cz * z + dz;
                out[k][3] = 1.0f;
            }
            w += n;
        } else {
            // One bone after the other, as the numbers of two do not fit. The places are stored
            // times their weight.
            for (uint32_t k = 0; k < n; k++) {
                const float x = w[2 * k][0], y = w[2 * k][1], z = w[2 * k][2], one = w[2 * k][3];
                out[k][0] = ax * x + bx * y + cx * z + dx * one;
                out[k][1] = ay * x + by * y + cy * z + dy * one;
                out[k][2] = az * x + bz * y + cz * z + dz * one;
                out[k][3] = 1.0f;
            }
            add_bone(bones[run[i].second], w + 1, n, out);
            w += 2 * n;
        }
        out += n;
    }
}

void actor_face(const ActorHeader *a, const Bone *bones, float open, float shut, float (*points)[4]) {
    const ActorShift *f = actor_table<ActorShift>(a, a->face_offset);
    const uint32_t head = a->opens + a->shuts > 0 ? head_of(a) : NO_PARENT;
    if (head == NO_PARENT) return;
    const float(*m)[4] = bones[head].column;
    const float how[2] = {open, shut};
    for (uint32_t part = 0; part < 2; f += a->opens, part++) {
        if (!(how[part] > 0.0f)) continue;
        const float k = fminf(how[part], 1.0f) * FACE_UNIT;
        const float ax = m[0][0] * k, ay = m[0][1] * k, az = m[0][2] * k, bx = m[1][0] * k, by = m[1][1] * k, bz = m[1][2] * k;
        const float cx = m[2][0] * k, cy = m[2][1] * k, cz = m[2][2] * k;
        const uint32_t count = part == 0 ? a->opens : a->shuts;
        for (uint32_t i = 0; i < count; i++) {
            const float x = f[i].by[0], y = f[i].by[1], z = f[i].by[2];
            float *p = points[f[i].point];
            p[0] += ax * x + bx * y + cx * z;
            p[1] += ay * x + by * y + cy * z;
            p[2] += az * x + bz * y + cz * z;
        }
    }
}

namespace {

// The console has an instruction for each, which its compiler does not use: ten instructions a point less.
inline float larger(float a, float b) {
#ifdef _EE
    asm("max.s %0, %1, %2" : "=f"(a) : "f"(a), "f"(b));
    return a;
#else
    return a > b ? a : b;
#endif
}
inline float smaller(float a, float b) {
#ifdef _EE
    asm("min.s %0, %1, %2" : "=f"(a) : "f"(a), "f"(b));
    return a;
#else
    return a < b ? a : b;
#endif
}

} // namespace

void actor_light(const ActorHeader *a, const Bone *bones, const Lit &lit, float (*points)[4]) {
    const ActorRun *run = actor_table<ActorRun>(a, a->run_offset);
    const int8_t(*n)[4] = actor_table<int8_t[4]>(a, a->normal_offset);
    const float flat = lit.flat, tx = lit.towards[0] / 127.0f, ty = lit.towards[1] / 127.0f, tz = lit.towards[2] / 127.0f;
    for (uint32_t i = 0; i < a->runs; i++) {
        // The light in the bone's own directions, once for all of its points.
        const float(*m)[4] = bones[run[i].bone].column;
        const float x = m[0][0] * tx + m[0][1] * ty + m[0][2] * tz;
        const float y = m[1][0] * tx + m[1][1] * ty + m[1][2] * tz;
        const float z = m[2][0] * tx + m[2][1] * ty + m[2][2] * tz;
        const uint32_t count = run[i].points;
        for (uint32_t k = 0; k < count; k++) {
            const float strong = float(n[k][0]) * x + float(n[k][1]) * y + float(n[k][2]) * z;
            points[k][3] = n[k][3] ? 1.0f : smaller(flat + larger(strong, 0.0f), 1.0f); // all at most: rounding, and files that say anything
        }
        n += count;
        points += count;
    }
}

void actor_pick(const ActorHeader *a, const uint8_t *numbers, uint8_t number, float (*points)[4]) {
    const ActorRun *run = actor_table<ActorRun>(a, a->run_offset);
    for (uint32_t i = 0; i < a->runs; points += run[i++].points)
        for (uint32_t k = 0; k < run[i].points; ++k) points[k][3] = numbers[run[i].bone] == number ? 1.0f : 0.5f * points[k][3];
}

// VIF codes; the addresses are those of runtime/vu1/world.vsm, from the start of the buffer in turn.
static constexpr uint32_t unpack(uint32_t format, uint32_t count, uint32_t address) { return format << 24 | count << 16 | 1 << 15 | address; }
static constexpr uint32_t V4_32 = 0x6c, V2_32 = 0x64, V4_8 = 0x6e, UNSIGNED = 1 << 14, MSCAL = 0x14000000;

void actor_still(const ActorHeader *a, const ActorBatch &b, uint32_t *out) {
    const ActorCorner *c = actor_table<ActorCorner>(a, a->corner_offset) + b.first;
    const uint32_t n = b.count, *start = out;
    *out++ = 0;
    *out++ = 0;
    *out++ = 0;
    *out++ = unpack(V4_32, 1, 0);
    // PRIM: Gouraud, textured triangles; registers ST, RGBAQ, XYZ2.
    *out++ = n | 1 << 15;
    *out++ = 1 << 14 | (3u | 1 << 3 | 1 << 4) << 15 | 3u << 28;
    *out++ = 0x512;
    *out++ = 0;
    *out++ = unpack(V2_32, n, 1 + BATCH_VERTICES);
    for (uint32_t i = 0; i < n; i++, out += 2) memcpy(out, c[i].uv, 8);
    *out++ = unpack(V4_8, n, 1 + 2 * BATCH_VERTICES) | UNSIGNED;
    for (uint32_t i = 0; i < n; i++, out++) memcpy(out, c[i].color, 4);
    while ((out - start) % 4 != 0) *out++ = 0;
}

void actor_moving(const ActorHeader *a, const ActorBatch &b, const float (*points)[4], uint32_t *out) {
    const uint16_t *index = actor_table<uint16_t>(a, a->index_offset) + b.first;
    out[0] = out[1] = out[2] = 0;
    out[3] = unpack(V4_32, b.count, 1);
    out += 4;
    // Both ends lie on 16 bytes; said so, a copy is 4 instructions and not 8.
    const uint32_t n = b.count;
    for (uint32_t i = 0; i < n; i++, out += 4) memcpy(std::assume_aligned<16>(out), std::assume_aligned<16>(points[index[i]]), 16);
    out[0] = MSCAL | PEOPLE_PROGRAM;
    out[1] = out[2] = out[3] = 0;
}

static uint32_t gs_clut_index(uint32_t i) {
    if ((i & 0x18u) == 0x08u) return i + 8u;
    if ((i & 0x18u) == 0x10u) return i - 8u;
    return i;
}

ModelHeader *hats_combine(const ModelHeader *hat, uint32_t hat_bytes, const ModelHeader *face, uint32_t face_bytes, void *out, uint32_t cap, uint32_t *out_bytes) {
    if (!hat || !face || !out || things_check(hat, hat_bytes) || things_check(face, face_bytes)) return nullptr;
    if (hat->textures != 1 || hat->parts != 1 || face->textures != 1 || face->parts != 1) return nullptr;
    const RoomTexture *ht = model_table<RoomTexture>(hat, hat->texture_offset);
    const RoomTexture *ft = model_table<RoomTexture>(face, face->texture_offset);
    if (ht->width != 32 || ht->height != 32 || ft->width != 32 || ft->height != 32) return nullptr;
    const ModelPart *hp = model_table<ModelPart>(hat, hat->part_offset);
    const ModelPart *fp = model_table<ModelPart>(face, face->part_offset);
    const RoomBatch *hb = model_table<RoomBatch>(hat, hat->batch_offset);
    const RoomBatch *fb = model_table<RoomBatch>(face, face->batch_offset);
    const uint32_t batches = hat->batches + face->batches;
    const uint32_t tex_off = sizeof(ModelHeader);
    const uint32_t part_off = tex_off + sizeof(RoomTexture);
    const uint32_t batch_off = part_off + 2u * sizeof(ModelPart);
    const uint32_t pal_off = (batch_off + batches * sizeof(RoomBatch) + 15u) & ~15u;
    const uint32_t idx_off = pal_off + 1024u;
    const uint32_t pkt_off = idx_off + 1024u;
    uint32_t pkt_bytes = 0;
    for (uint32_t i = 0; i < hat->batches; ++i) pkt_bytes += packet_qwords(hb[i].count) * 16u;
    for (uint32_t i = 0; i < face->batches; ++i) pkt_bytes += packet_qwords(fb[i].count) * 16u;
    const uint32_t total = pkt_off + pkt_bytes;
    if (total > cap) return nullptr;

    uint8_t *dst = static_cast<uint8_t *>(out);
    memset(dst, 0, pkt_off);
    ModelHeader h{};
    memcpy(h.magic, "MODL", 4);
    h.version = 2;
    h.textures = 1;
    h.parts = 2;
    h.batches = batches;
    h.corners = hat->corners + face->corners;
    h.texture_offset = tex_off;
    h.part_offset = part_off;
    h.batch_offset = batch_off;
    h.packet_offset = pkt_off;
    memcpy(dst, &h, sizeof h);

    RoomTexture tex{32, 32, ht->kind > ft->kind ? ht->kind : ft->kind, pal_off, idx_off};
    memcpy(dst + tex_off, &tex, sizeof tex);

    ModelPart parts[2] = {
        {0, hat->batches, hp->reach, 0},
        {hat->batches, face->batches, fp->reach, 0},
    };
    memcpy(dst + part_off, parts, sizeof parts);

    const uint8_t *hpal = reinterpret_cast<const uint8_t *>(hat) + ht->palette_offset;
    const uint8_t *fpal = reinterpret_cast<const uint8_t *>(face) + ft->palette_offset;
    uint8_t *opal = dst + pal_off;
    for (uint32_t i = 0; i < 128; ++i) memcpy(opal + gs_clut_index(i) * 4u, hpal + gs_clut_index(i) * 4u, 4);
    for (uint32_t i = 128; i < 256; ++i) memcpy(opal + gs_clut_index(i) * 4u, fpal + gs_clut_index(i) * 4u, 4);

    const uint8_t *hidx = reinterpret_cast<const uint8_t *>(hat) + ht->index_offset;
    const uint8_t *fidx = reinterpret_cast<const uint8_t *>(face) + ft->index_offset;
    memcpy(dst + idx_off, hidx, 512);
    memcpy(dst + idx_off + 512, fidx + 512, 512);

    uint32_t cur_pkt = pkt_off;
    uint32_t cur_b = 0;
    const auto copy_batches = [&](const ModelHeader *src, const RoomBatch *sb, uint32_t n) {
        for (uint32_t i = 0; i < n; ++i) {
            RoomBatch b = sb[i];
            const uint32_t len = packet_qwords(b.count) * 16u;
            b.texture = 0;
            b.packet = cur_pkt;
            memcpy(dst + batch_off + cur_b * sizeof(RoomBatch), &b, sizeof b);
            memcpy(dst + cur_pkt, reinterpret_cast<const uint8_t *>(src) + sb[i].packet, len);
            cur_pkt += len;
            ++cur_b;
        }
    };
    copy_batches(hat, hb, hat->batches);
    copy_batches(face, fb, face->batches);

    auto *res = reinterpret_cast<ModelHeader *>(dst);
    if (things_check(res, total)) return nullptr;
    if (out_bytes) *out_bytes = total;
    return res;
}
