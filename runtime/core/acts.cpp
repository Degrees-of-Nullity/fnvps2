#include "acts.h"
#include <math.h>
#include <string.h>

template <class T> static const T *at(const ActsHeader *f, uint32_t offset) { return reinterpret_cast<const T *>(reinterpret_cast<const uint8_t *>(f) + offset); }
static constexpr uint32_t ROWS = sizeof(ActsHeader), TABLE = ROWS + 3 * ACT_MOODS * ACT_ROW, POSE = ACT_BONES * 3;

const char *acts_check(const ActsHeader *f, uint32_t size) {
    if (size < TABLE || memcmp(f->magic, "ACTS", 4) != 0) return "acts: not a file of acts";
    if (f->version != 1) return "acts: unknown version";
    if (f->bones != ACT_BONES || f->acts > 254) return "acts: other bones than ours, or too many";
    if (f->turn_offset != TABLE + f->acts * sizeof(Act) || f->line_offset < f->turn_offset || f->line_offset > size || f->line_offset % 2 || f->lines > (size - f->line_offset) / sizeof(ActLine))
        return "acts: table out of range";
    const uint32_t poses = (f->line_offset - f->turn_offset) / (POSE * 2);
    for (uint32_t i = 1; i <= f->acts; ++i) {
        const Act &a = acts_of(f, i);
        if (a.poses == 0 || a.first > poses || a.poses > poses - a.first || !(a.rate > 0.1f && a.rate < 100.0f)) return "acts: bad act";
    }
    const uint8_t *row = at<uint8_t>(f, ROWS);
    for (uint32_t i = 0; i < 3 * ACT_MOODS * ACT_ROW; ++i)
        if (row[i] > f->acts) return "acts: an act that is not there";
    for (uint32_t i = 0; i < f->lines; ++i)
        if (const ActLine &l = *acts_line(f, i); l.act > f->acts || l.mood >= ACT_MOODS) return "acts: an act that is not there";
    // No turn is longer than one.
    const int16_t *t = at<int16_t>(f, f->turn_offset);
    for (uint32_t i = 0; i < poses * ACT_BONES; ++i, t += 3)
        if (int64_t(t[0]) * t[0] + int64_t(t[1]) * t[1] + int64_t(t[2]) * t[2] > 32800LL * 32800LL) return "acts: bad turn";
    return nullptr;
}
const Act &acts_of(const ActsHeader *f, uint32_t act) { return at<Act>(f, TABLE)[act - 1]; }
const ActLine *acts_line(const ActsHeader *f, uint32_t clip) { return clip < f->lines ? at<ActLine>(f, f->line_offset) + clip : nullptr; }
uint32_t acts_choose(const ActsHeader *f, ActTo to, uint32_t mood, uint32_t chance) {
    return at<uint8_t>(f, ROWS)[(uint32_t(to) * ACT_MOODS + mood) * ACT_ROW + chance % ACT_ROW];
}

void turn_between(const float *a, const float *b, float part, float *out) {
    const float dot = a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3], v = dot < 0.0f ? -part : part, u = 1.0f - part;
    float q[4], sum = 0.0f;
    for (int k = 0; k < 4; ++k) q[k] = a[k] * u + b[k] * v, sum += q[k] * q[k];
    if (!(sum > 1e-6f)) return void(memmove(out, a, 4 * sizeof *a));
    const float one = 1.0f / sqrtf(sum);
    for (int k = 0; k < 4; ++k) out[k] = q[k] * one;
}

void acts_sample(const ActsHeader *f, const Act &a, float seconds, float out[ACT_BONES][4]) {
    float when = seconds * a.rate;
    const float last = float(a.poses - 1);
    when = when > 0.0f ? fminf(when, last) : 0.0f;
    const uint32_t i = uint32_t(when), next = i + 1 < a.poses ? i + 1 : i;
    const float part = when - float(i);
    const int16_t *from = at<int16_t>(f, f->turn_offset) + (a.first + i) * POSE, *to = from + (next - i) * POSE;
    for (uint32_t b = 0; b < ACT_BONES; ++b, from += 3, to += 3) {
        const auto whole = [](const int16_t *t, float *q) {
            float left = 1.0f;
            for (int k = 0; k < 3; ++k) q[k] = float(t[k]) * (1.0f / 32767.0f), left -= q[k] * q[k];
            q[3] = left > 0.0f ? sqrtf(left) : 0.0f;
        };
        float p[4], q[4];
        whole(from, p);
        whole(to, q);
        turn_between(p, q, part, out[b]);
    }
}

void acts_apply(const ActorHeader *a, const float turns[ACT_BONES][4], float weight, Joint *pose) {
    if (!(weight > 0.0f)) return;
    const ActorBone *bone = actor_table<ActorBone>(a, a->bone_offset);
    for (uint32_t i = 0; i < a->bones; ++i)
        if (bone[i].name) turn_between(pose[i].turn, turns[bone[i].name - 1], fminf(weight, 1.0f), pose[i].turn);
}
