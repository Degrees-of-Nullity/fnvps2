#include "fight.h"
#include "limbs.h"
#include "notice.h"

using namespace play;

extern "C" {
struct RawHit { float damage, condition; int pellets; float part; int head; story::Change damage_odds, critical, threshold; float chance, cut, aimed, times; };
struct RawAttacker { float skill, strength, luck, hands, arm; int sneaks, creature; };
struct RawTarget { float threshold, resistance, resist; int safe, unaware; };
struct RawHurt { float health; int critical, through; };
struct RawStance { int aims, moves, runs, sneaks, flies; float skill, strength; story::Change odds; float broken; };

void fight_hurt(const float *set, const story::Weapon *w, const story::Ammo *rounds, const RawHit *h, const RawAttacker *a, const RawTarget *t, float roll, RawHurt *out) {
    const Hurt x = hurt_by(set, {w, rounds, h->damage, h->condition, h->pellets, h->part, h->head != 0, {h->damage_odds, h->critical, h->threshold, h->chance, h->cut}, h->aimed, h->times},
                           {a->skill, a->strength, a->luck, a->hands, a->arm, a->sneaks != 0, a->creature != 0},
                           {t->threshold, t->resistance, t->resist, t->safe != 0, t->unaware != 0}, roll);
    *out = {x.health, x.critical, x.through};
}
float fight_chance(const float *set, const story::Weapon *w, float luck, float more) { return critical_chance(set, *w, luck, more); }
float fight_cone(const float *set, const story::Weapon *w, const story::Ammo *rounds, const RawStance *s) {
    return cone_of(set, *w, rounds, {s->aims != 0, s->moves != 0, s->runs != 0, s->sneaks != 0, s->flies != 0, s->skill, s->strength, s->odds, s->broken});
}
void fight_broken(const AimLimbs *l, int broken, const story::Weapon *w, float *spread, float *arm) { *spread = broken_spread(*l, uint8_t(broken), *w), *arm = broken_arm(uint8_t(broken), *w); }
float fight_limb(float harm, int limbs, float mine, float times, float plus, float most, int share) { return limb_loses(harm, limbs, mine, {times, plus}, most, share); }
float fight_fall(const float *set, float deep) { return fall_hurts(set + story::FALL_FROM, deep); }
float fight_blocked(const float *set, float health) { return blocked(set, health); }
float fight_blast(const float *set, float damage, float radius, float far, const RawHit *h, float threshold, float resistance) {
    return blast_hurt(set, damage, radius, far, {h->damage_odds, h->critical, h->threshold, h->chance, h->cut}, threshold, resistance);
}
float fight_fuse(const float *set, float fuse, float skill, int mine, int creature) { return fuse_of(set, fuse, skill, mine != 0, creature != 0); }
bool fight_turns(float value, float far, float other, float other_far, float since) { return turns_to(value, far, other, other_far, since); }
int fight_grown(const Grown *all, int n, float far, int now, int spent) { return grown_for(all, n, far, now, spent != 0); }
bool fight_front(const float *facing, const float *dir) { return from_front(facing, dir); }
void fight_scatter(const float *ahead, float cone, float a, float b, float *out) { scatter(ahead, cone, a, b, out); }
}
#include "notice.h"
extern "C" {
struct RawNoticing {
    float perception, level, sneak, its_level, weight, loud, act, far, light;
    int sees_in_dark, alert, asleep, busy, armour, unseen, moves, runs, sneaks, outdoors, clear, ahead;
};
float fight_notice(const float *set, const RawNoticing *n) {
    return notice(set, {n->perception, n->level, n->sees_in_dark != 0, n->alert != 0, n->asleep != 0, n->busy != 0, n->sneak, n->its_level, n->weight, uint8_t(n->armour), n->loud,
                        n->unseen != 0, n->moves != 0, n->runs != 0, n->sneaks != 0, n->act, n->far, n->outdoors != 0, n->clear != 0, n->ahead != 0, n->light});
}
int fight_aware(const float *set, float value) { return int(aware(set, value)); }
}
