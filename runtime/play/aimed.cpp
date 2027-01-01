#include "aimed.h"
#include "story.h"

#include <math.h>
#include <string.h>

namespace play {

constexpr float DEGREE = 0.0174532925f;
static float limited(float x, float least, float most) { return fminf(fmaxf(x, least), most); }

const AimHeader *aim_behind(const void *file, uint32_t &size) {
    const auto *h = static_cast<const story::Header *>(file);
    if (size < sizeof *h || h->bytes < sizeof *h || h->bytes >= size || h->bytes % 16) return nullptr;
    const auto *found = reinterpret_cast<const AimHeader *>(static_cast<const uint8_t *>(file) + h->bytes);
    size = h->bytes;
    return found;
}

const char *aim_check(const AimHeader *f, uint32_t size) {
    if (size < sizeof *f || memcmp(f->magic, "AIMD", 4) != 0) return "aim: not a table for aimed fire";
    if (f->version != AIM_VERSION) return "aim: a table of another version";
    if (f->view > AIM_BEHIND) return "aim: a view that there is not";
    if (f->weapons > 4096 || f->parts > 4096 || f->bodies > 4096) return "aim: too much in it";
    if (f->bytes != sizeof *f + f->weapons * sizeof(AimWeapon) + f->parts * sizeof(AimPart) + f->bodies * sizeof(AimBody) || f->bytes > size) return "aim: its parts do not fit into it";
    // What is no number fails these, too.
    const auto within = [](float v, float least, float most) { return v >= least && v <= most; };
    const AimRules &r = f->rules;
    if (!within(r.far, 1, 100000) || !within(r.most, 0, 100) || !within(r.chance, 0, 100) || !within(r.spread, 0, 100) || !within(r.critical, 0, 100) || !within(r.borne, 0, 1) ||
        !within(r.back, 0, 10) || !within(r.blow_times, 0, 100) || !within(r.blow_most, 0, 100000)) return "aim: a rule that cannot be";
    const AimLimbs &l = f->limbs;
    if (!within(l.arm_short, 0, 100) || !within(l.arm_long, 0, 100) || !within(l.arms_short, 0, 100) || !within(l.arms_long, 0, 100) || !within(l.head, 0, 100) || !within(l.leg, 0, 1) ||
        !within(l.legs, 0, 1) || !within(l.mine, 0, 100) || !within(l.falls, 0, 100) || !within(l.rests, 0, 1000)) return "aim: a broken limb that does what cannot be";
    for (uint32_t i = 0; i < f->weapons; ++i) {
        const AimWeapon &w = aim_weapons(f)[i];
        if (!within(w.cost, 0, 10000)) return "aim: a weapon that costs what cannot be";
        if (i && w.id <= aim_weapons(f)[i - 1].id) return "aim: weapons out of order";
    }
    for (uint32_t i = 0; i < f->parts; ++i) {
        const AimPart &p = aim_parts(f)[i];
        if (!p.name[0] || !memchr(p.name, 0, sizeof p.name)) return "aim: a part without a name, or without its end";
        if (p.base > 100 || !p.size || !p.share || p.share > 100 || p.sever_flags > 7 || p.explode_pct > 100 || (p.limb && (p.limb < story::LIMB_FIRST || p.limb > story::LIMB_LAST))) return "aim: a part that cannot be";
    }
    for (uint32_t i = 0; i < f->bodies; ++i) {
        const AimBody &b = aim_bodies(f)[i];
        if (i && b.id <= aim_bodies(f)[i - 1].id) return "aim: bodies out of order";
        if (!b.parts || b.parts > AIM_PARTS || uint32_t(b.first) + b.parts > f->parts || !b.bones || b.bones > ACTOR_BONES) return "aim: a body that cannot be";
        for (uint32_t k = 0; k < ACTOR_BONES; ++k)
            if (b.of[k] != NO_PART && (k >= b.bones || b.of[k] >= b.parts)) return "aim: a bone of a part that is not there";
    }
    return nullptr;
}

template <class T> static const T *with_id(const T *all, uint32_t count, uint32_t id) {
    uint32_t low = 0, high = count;
    while (low < high) {
        const uint32_t middle = (low + high) / 2;
        if (all[middle].id < id) low = middle + 1;
        else high = middle;
    }
    return low < count && all[low].id == id ? all + low : nullptr;
}
const AimWeapon *aim_weapon(const AimHeader *f, uint32_t id) { return with_id(aim_weapons(f), f->weapons, id); }
const AimBody *aim_body(const AimHeader *f, uint32_t id, uint32_t bones) {
    const AimBody *b = with_id(aim_bodies(f), f->bodies, id);
    return b && b->bones == bones ? b : nullptr;
}

float aim_cone(const float *set, const story::Weapon &w, const story::Ammo *rounds, float skill, float strength, const story::Change &odds, float broken) {
    story::Weapon plain = w;
    plain.skill = 0; // who knows too little of it is no worse here than their skill says
    return cone_of(set, plain, rounds, {false, false, false, false, false, skill, strength, odds, broken});
}

// What the part's own chance is multiplied with. The numbers come from NVForever, which fitted them to 276 chances that the original showed.
static float blow_factor(float skill) {
    constexpr float UNSKILLED = 0.5f, SKILLED = 2;
    return UNSKILLED + (SKILLED - UNSKILLED) * limited(skill, 0, 100) / 100;
}
static float shot_factor(float cone, float far, float size) {
    constexpr float BEST = 7.58f, HALF_WIDTH = 3.3f, FALLS = 1.29f, WIDEST = 89 * DEGREE, SMALLEST = 0.01f; // the tangent has no end at 90
    const float width = fmaxf(far, 0) * tanf(limited(cone, 0, WIDEST));
    return BEST / (1 + powf(width / (HALF_WIDTH * fmaxf(size, SMALLEST)), FALLS));
}
float aim_chance(const AimRules &r, const Aimed &a, const story::Change &odds) {
    const float f = a.cone < 0 ? blow_factor(a.skill) : shot_factor(a.cone * r.spread, a.far, a.size);
    return limited(fmaxf(a.base, 0) * f * r.chance * odds.times + odds.plus, 0, r.most);
}

int aim_burst(const story::Weapon &w, float seconds) {
    constexpr float LASTS = 0.4f;
    constexpr int LEAST = 3, MOST = 8;
    if (!(w.flags & story::WEAPON_AUTOMATIC) || is_blow(w)) return 1;
    if (!(seconds > 0)) return LEAST;
    const float n = floorf(LASTS / seconds + 0.5f);
    return n < LEAST ? LEAST : n > MOST ? MOST : int(n);
}

void aim_miss(const float eye[3], const float at[3], float a, float b, float out[3]) {
    constexpr float LEAST = 45, MOST = 80;                    // units: wide of a trunk
    constexpr float FROM = -30 * DEGREE, ARC = 240 * DEGREE;  // over the top to as far below the other side: the legs are below, and it would be no miss
    constexpr float UPRIGHT = 1e-3f;                          // so little of the sight is level that it has no side
    const float dx = at[0] - eye[0], dy = at[1] - eye[1], dz = at[2] - eye[2];
    const float level = sqrtf(dx * dx + dy * dy), length = sqrtf(level * level + dz * dz);
    float right[3] = {1, 0, 0}, up[3] = {0, 1, 0};
    if (level > UPRIGHT * length) {
        const float ahead_x = dx / level, ahead_y = dy / level, climb = dz / length;
        right[0] = ahead_y, right[1] = -ahead_x;
        up[0] = -ahead_x * climb, up[1] = -ahead_y * climb, up[2] = level / length;
    }
    const float away = LEAST + (MOST - LEAST) * a, angle = FROM + ARC * b, aside = away * cosf(angle), above = away * sinf(angle);
    for (int i = 0; i < 3; ++i) out[i] = at[i] + aside * right[i] + above * up[i];
}

void aim_beside(const float at[3], float a, float b, float out[3]) {
    constexpr float LEAST = 120, MORE = 120; // units, as the reference engine's
    const float off = LEAST + MORE * a, round = 360 * DEGREE * b;
    out[0] = at[0] + off * cosf(round), out[1] = at[1] + off * sinf(round), out[2] = at[2];
}

float aim_reach(const float *set, const AimRules &r, const story::Weapon &w) { return fminf(reach_of(set, w) * r.blow_times, r.blow_most); }

static int left_of(const AimQueue &q, int loaded, int uses) {
    for (int i = 0; i < q.count; ++i) loaded -= q.shot[i].rounds * uses;
    return loaded > 0 ? loaded : 0;
}
int aim_rounds(const AimQueue &q, int loaded, int uses, int burst) {
    if (uses < 1) uses = 1;
    const int fit = left_of(q, loaded, uses) / uses;
    return fit < burst ? fit : burst;
}
float aim_reserved(const AimQueue &q) {
    float sum = 0;
    for (int i = 0; i < q.count; ++i) sum += q.shot[i].cost;
    return sum;
}
AimNo aim_add(AimQueue &q, AimShot shot, float points, int loaded, int uses, int burst) {
    constexpr float ROUNDING = 1e-3f;
    if (aim_reserved(q) + shot.cost > points + ROUNDING) return AimNo::POINTS;
    const int rounds = aim_rounds(q, loaded, uses, burst);
    if (rounds < 1) return AimNo::ROUNDS;
    if (q.count >= AIM_QUEUE) return AimNo::FULL;
    shot.rounds = uint8_t(rounds);
    q.shot[q.count++] = shot;
    return AimNo::NOTHING;
}

} // namespace play
