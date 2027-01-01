#include "notice.h"
#include <math.h>

namespace play {
using namespace story;

namespace {

float when(bool yes, float x) { return yes ? x : 0; }

float nearness(const float *set, const Noticing &n) {
    const float reach = notice_reach(set, n.outdoors);
    if (n.far >= reach) return 0;
    const float left = (reach - fmaxf(n.far, 0)) / reach, falls = set[NOTICE_FALLS];
    return falls == 2 ? left * left : powf(left, falls); // powf is slow, and 2 is nearly always the answer
}

float sound_of(const float *set, const Noticing &n) {
    float steps = when(n.moves || n.runs, (set[NOTICE_STEPS] + set[NOTICE_PER_WEIGHT] * n.weight) * n.loud);
    if (n.runs) steps *= set[NOTICE_RUNNING];
    const float heard = set[NOTICE_SOUND] * (steps + n.act * set[NOTICE_ACTION]);
    return n.clear ? heard : heard * set[NOTICE_NO_LINE];
}

float sight_of(const float *set, const Noticing &n) {
    if (!n.clear || !n.ahead) return 0;
    const float light = n.sees_in_dark ? fminf(n.light * set[NOTICE_IN_DARK], 100) : n.light;
    const float motion = 1 + when(n.moves || n.runs, set[NOTICE_SEEN_MOVING]) + when(n.runs, set[NOTICE_SEEN_RUNNING]);
    const float seen = (set[NOTICE_LIGHT_PLUS] + light) * set[NOTICE_LIGHT] * motion;
    return n.unseen ? seen * set[NOTICE_UNSEEN] : seen;
}

float senses_of(const float *set, const Noticing &n) {
    const float least = set[NOTICE_SENSES_LEAST], most = set[NOTICE_SENSES_MOST];
    const float state = 1 + when(n.alert, set[NOTICE_ALERT]) + when(n.asleep, set[NOTICE_ASLEEP]) + when(n.busy, set[NOTICE_BUSY]);
    return (least + (most - least) * n.perception / 10) * state;
}

float hiding_of(const float *set, const Noticing &n) {
    if (!n.sneaks) return 0;
    const float beginner = fmaxf(set[NOTICE_BEGINNER] - set[NOTICE_BEGINNER_LESS] * n.its_level, 0);
    const float clumsy = when(n.armour == BODY_HEAVY, set[NOTICE_HEAVY]) + when(n.armour == BODY_MEDIUM, set[NOTICE_MEDIUM]);
    return n.sneak + set[NOTICE_PER_LEVEL] * (n.its_level - n.level) + beginner - clumsy;
}

} // namespace

float notice(const float *set, const Noticing &n) {
    const float near = nearness(set, n);
    return set[NOTICE_BASE] + near * (sound_of(set, n) + sight_of(set, n)) + set[NOTICE_SKILL] * (near * senses_of(set, n) - hiding_of(set, n));
}

bool turns_to(float value, float far, float other, float other_far, float since) {
    constexpr float MORE = 50, KEEPS_TO = 5, NEARER = 0.5f;
    return other > value + MORE && !(since < KEEPS_TO && other_far >= far * NEARER);
}

} // namespace play
