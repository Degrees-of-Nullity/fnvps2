#include "fight.h"
#include <math.h>

namespace play {
using namespace story;

static float limited(float x, float least, float most) { return x < least ? least : x > most ? most : x; }
static float changed(float x, const Change &c) { return x * c.times + c.plus; }

float critical_chance(const float *set, const Weapon &w, float luck, float more) { return (set[CRITICAL_BASE] + set[CRITICAL_PER_LUCK] * luck + more) * w.chance; }

// The reference engine's rows (difficulty.rs), and a guess there: the game's files name neither.
float level_deals(uint8_t level) {
    static constexpr float TIMES[5] = {2, 1.5f, 1, 0.75f, 0.5f};
    return level < 5 ? TIMES[level] : 1;
}
float level_bears(uint8_t level) {
    static constexpr float TIMES[5] = {0.5f, 0.75f, 1, 1.5f, 2};
    return level < 5 ? TIMES[level] : 1;
}

namespace {

constexpr float WEAR_STARTS = 0.75f, WEAR_COSTS = 0.67f; // in a worse condition a weapon does less: this share of what is missing
constexpr float ARM_LOSES = 0.5f * 0.8f;                 // of the whole damage of a blow, with an arm that cannot be used
constexpr float ALWAYS_PAST = 0.2f;                      // of what arrives, whatever the armour

struct Armour {
    float threshold, lets; // lets: the share that the resistance leaves
};
Armour armour_of(const float *set, const Odds &odds, float threshold, float resistance) {
    const float left = changed(threshold, odds.threshold) - fmaxf(odds.cut, 0);
    return {fmaxf(left, 0), 1 - limited(resistance, 0, set[RESISTANCE_MOST]) / 100};
}
Armour armour_against(const float *set, const Hit &h, const Target &t) {
    if (h.weapon->flags & WEAPON_IGNORES_ARMOUR) return {0, 1};
    if (!h.rounds) return armour_of(set, h.odds, t.threshold, t.resistance);
    return armour_of(set, h.odds, changed(t.threshold, h.rounds->threshold), changed(t.resistance, h.rounds->resistance));
}

// Before perks, luck and armour.
float dealt(const float *set, const Hit &h, const Attacker &a) {
    const float whole = h.damage * set[DAMAGE_TIMES];
    const float good = whole * (1 - WEAR_COSTS * fmaxf(WEAR_STARTS - limited(h.condition, 0, 1), 0));
    const float arm = -ARM_LOSES * whole * (1 - limited(a.arm, 0, 1)); // of the whole: a worn weapon does not make the arm better
    if (h.weapon->kind == WEAPON_HANDS) return good + arm + (a.creature ? 0 : set[HANDS_BASE] + set[HANDS_PER_SKILL] * a.hands);
    const float skilled = good * (set[DAMAGE_BASE] + set[DAMAGE_PER_SKILL] * limited(a.skill, 0, 100) / 100);
    if (is_blow(*h.weapon)) return skilled + arm + floorf(set[BLOW_PER_STRENGTH] * (set[BLOW_STRENGTH] + a.strength));
    return h.pellets > 1 ? skilled / float(h.pellets) : skilled;
}

bool is_critical(const float *set, const Hit &h, const Attacker &a, const Target &t, float roll) {
    if (h.weapon->chance <= 0) return false;
    if (a.sneaks || (h.head && t.unaware)) return true;
    return roll * 100 < critical_chance(set, *h.weapon, a.luck, h.odds.chance) + h.aimed;
}

} // namespace

Hurt hurt_by(const float *set, const Hit &h, const Attacker &a, const Target &t, float roll) {
    const float raw = dealt(set, h, a) * h.times;
    if (!(raw > 0) || t.safe) return {};
    const bool critical = is_critical(set, h, a, t, roll);
    const float sneaks = a.sneaks ? set[is_blow(*h.weapon) ? SNEAK_BLOW : SNEAK_SHOT] : 1, extra = critical ? changed(float(h.weapon->critical), h.odds.critical) : 0;
    const float arrives = fmaxf(fmaxf(changed(raw, h.odds.damage), 0) * sneaks + extra, 0);
    const float least = ALWAYS_PAST * arrives; // before the rounds, so that weak rounds cannot lower it
    const Armour armour = armour_against(set, h, t);
    const float meets = h.rounds ? fmaxf(changed(arrives, h.rounds->damage), 0) : arrives, past = (meets - armour.threshold) * armour.lets;
    const float resist = h.weapon->resist ? limited(t.resist, 0, 100) : 0;
    return {fmaxf(past, least) * (1 - resist / 100) * h.part, critical, past > least && resist < 100};
}

float blocked(const float *set, float health) { return health * (1 - limited(set[GUARD_STOPS], 0, 1)); }

bool from_front(const float facing[2], const float dir[2]) {
    constexpr float ROUNDING = 1e-6f; // exactly from the side is not from behind
    const float long_facing = sqrtf(facing[0] * facing[0] + facing[1] * facing[1]), long_dir = sqrtf(dir[0] * dir[0] + dir[1] * dir[1]);
    if (!(long_facing > 0 && long_dir > 0)) return true;
    // A blow from behind moves the way the other one looks.
    return (facing[0] / long_facing) * (dir[0] / long_dir) + (facing[1] / long_facing) * (dir[1] / long_dir) <= ROUNDING;
}

float blast_hurt(const float *set, float damage, float radius, float far, const Odds &odds, float threshold, float resistance) {
    if (radius <= 0 || far > radius) return 0;
    const float there = damage * (1 - (1 - set[BLAST_EDGE]) * fmaxf(far, 0) / radius);
    if (there <= 0) return 0;
    const float arrives = fmaxf(changed(there, odds.damage), 0);
    const Armour armour = armour_of(set, odds, threshold, resistance);
    return fmaxf(arrives - armour.threshold, ALWAYS_PAST * arrives) * armour.lets; // the resistance works on the least part too
}

float fall_hurts(const float *of, float deep) { return deep > of[0] ? of[2] * powf(deep - of[0], of[1]) : 0; }

float fuse_of(const float *set, float fuse, float skill, bool mine, bool creature) {
    const float able = creature ? 0 : limited(skill, 0, 100) / 100, least = set[MINE_LEAST];
    if (!mine) return least + (fuse > 0 ? fuse : 0) * able;
    const float left = fuse * (set[MINE_FUSE] + (1 - set[MINE_FUSE]) * able);
    return left > least ? left : least;
}

namespace {

constexpr float WIDER = 1.15f, CLOSER = 0.85f; // the one in use is kept so much beyond its distances, and all keep so far from their own blast

float nearest_use(const Grown &g) { return fmaxf(g.least, WIDER * g.blast); }
bool too_far(const Grown &g, float far, float times) { return g.most > 0 && far > g.most * times; }
bool good(const Grown &g, float far, bool wide) {
    if (wide) return far >= fmaxf(g.least * CLOSER, g.blast) && !too_far(g, far, WIDER);
    return far >= nearest_use(g) && !too_far(g, far, 1);
}

// The good one with the most damage in a second, leaving out `but`; -1 when there is none.
int strongest(const Grown *all, int n, float far, bool wide, int but) {
    int best = -1;
    for (int i = 0; i < n; ++i)
        if (i != but && good(all[i], far, wide) && (best < 0 || all[i].a_second >= all[best].a_second)) best = i;
    return best;
}

// Nothing is good: the longest reach if the enemy is out of everybody's, else the one that works closest.
int least_bad(const Grown *all, int n, float far) {
    int longest = 0, closest = 0;
    bool beyond_all = true;
    for (int i = 0; i < n; ++i) {
        beyond_all = beyond_all && too_far(all[i], far, 1);
        if (all[i].most >= all[longest].most) longest = i;
        if (nearest_use(all[i]) <= nearest_use(all[closest])) closest = i;
    }
    return beyond_all ? longest : closest;
}

} // namespace

int grown_for(const Grown *all, int n, float far, int now, bool spent) {
    const bool has = now >= 0 && now < n;
    if (has && spent) {
        const int other = strongest(all, n, far, true, now);
        return other >= 0 ? other : now;
    }
    if (has && good(all[now], far, true)) return now; // the wider sense keeps it from changing to and fro at a border
    const int best = strongest(all, n, far, false, -1);
    return best >= 0 ? best : least_bad(all, n, far);
}

float cone_of(const float *set, const Weapon &w, const Ammo *rounds, const Stance &s) {
    const auto lacks = [](float needs, float has) { return needs > has ? needs - has : 0; };
    float wide = (s.aims ? 0 : set[SPREAD_UNAIMED]) + (!s.moves ? 0 : s.runs ? set[SPREAD_RUNNING] : set[SPREAD_WALKING]) + (s.sneaks ? 0 : set[SPREAD_STANDING]) + s.broken;
    wide += lacks(w.strength, s.strength < 10 ? s.strength : 10) * set[SPREAD_STRENGTH] + lacks(w.skill, s.skill < 100 ? s.skill : 100) * set[SPREAD_ASKED];
    if (s.flies) wide += 0.3f;
    wide *= 1 - set[SPREAD_SKILL] * limited(s.skill, 0, 100) / 100;
    if (wide < set[SPREAD_LEAST]) wide = set[SPREAD_LEAST];
    wide = changed(wide, s.odds);
    if (wide < 0) wide = 0;
    // The whole angle in degrees, as measured in the original.
    const float times = rounds ? changed(1, rounds->spread) : 1;
    const float degrees = (wide + 0.0125f * w.spread * w.spread + 0.125f * w.spread) * 5.955f * (times > 0 ? times : 0);
    return degrees / 2 * 0.0174532925f;
}

void scatter(const float f[3], float cone, float a, float b, float out[3]) {
    // Two directions across, whichever they are.
    const float flat = f[0] * f[0] + f[1] * f[1];
    float right[3] = {1, 0, 0};
    if (flat > 1e-4f) {
        const float n = 1 / sqrtf(flat);
        right[0] = f[1] * n, right[1] = -f[0] * n;
    } else {
        const float n = 1 / sqrtf(f[2] * f[2] + f[0] * f[0]);
        right[0] = f[2] * n, right[2] = -f[0] * n;
    }
    const float up[3] = {right[1] * f[2] - right[2] * f[1], right[2] * f[0] - right[0] * f[2], right[0] * f[1] - right[1] * f[0]};
    const float angle = cone * sqrtf(a), round = 6.2831853f * b, s = sinf(angle), c = cosf(angle), x = s * cosf(round), y = s * sinf(round);
    float n = 0;
    for (int i = 0; i < 3; ++i) out[i] = f[i] * c + right[i] * x + up[i] * y, n += out[i] * out[i];
    n = 1 / sqrtf(n);
    for (int i = 0; i < 3; ++i) out[i] *= n;
}

} // namespace play
