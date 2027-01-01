// Runs the code of scripts and conditions, and does what their functions ask for.
#include "story.h"
#include <math.h>
#include <string.h>

namespace story {
namespace fn {
enum : uint16_t {
#define F(name, least, most) name,
#include "functions.def"
#undef F
    COUNT
};
} // namespace fn

static uint16_t instance_of(const Header *h, const FormEntry *forms, Form f) {
    if (!f) return NO_INSTANCE;
    switch (Kind(forms[f].kind)) {
    case Kind::QUEST: return table<Quest>(h, QUESTS)[forms[f].index].instance;
    case Kind::PLACED: return table<Placed>(h, PLACED)[forms[f].index].instance;
    case Kind::ITEM: return table<Item>(h, ITEMS)[forms[f].index].instance;
    default: return NO_INSTANCE;
    }
}

float Story::run(Code at, Run &r) {
    if (!at) return 0;
    if (depth == 24 || ++runs > RUNS_MOST) {
        ++faults;
        return 0;
    }
    ++depth;
    const uint32_t *code = t<uint32_t>(CODE);
    const float *numbers = t<float>(NUMBERS);
    const Instance *instances = t<Instance>(INSTANCES);
    const uint32_t own = r.instance == NO_INSTANCE ? 0 : instances[r.instance].first_variable;
    float s[STACK];
    int n = 0;
    // `check` has shown: jumps only go on, no stack is empty or full, all places are inside.
    // NOLINTBEGIN(clang-analyzer-core.*): clang-tidy does not know that, and takes the empty stack for garbage
    while (!r.stopped) {
        const uint32_t w = code[at++];
        const int32_t a = int32_t(w) >> 8;
        switch (Op(w & 255)) {
        case OP_END: --depth; return n ? s[n - 1] : 0;
        case OP_NUMBER: s[n++] = numbers[a]; break;
        case OP_INT: s[n++] = float(a); break;
        case OP_SELF: s[n++] = r.self; break;
        case OP_TARGET: s[n++] = r.other; break;
        case OP_GET: s[n++] = variables[a]; break;
        case OP_GET_OWN: s[n++] = variables[own + a]; break;
        case OP_GET_GLOBAL: s[n++] = globals[a]; break;
        case OP_SET: tell("var_set", a, 0, s[n - 1]); variables[a] = s[--n]; break;
        case OP_SET_OWN: tell("var_set", int(own) + a, 0, s[n - 1]); variables[own + a] = s[--n]; break;
        case OP_SET_GLOBAL: tell("global_set", a, 0, s[n - 1]); globals[a] = s[--n]; break;
        case OP_GET_OF:
        case OP_SET_OF: {
            const bool set = (w & 255) == OP_SET_OF;
            const uint16_t i = instance_of(file, forms, to_form(file, s[n - 1 - set]));
            if (i == NO_INSTANCE || a >= t<Script>(SCRIPTS)[instances[i].script].variables) {
                ++faults;
                r.stopped = true;
            } else if (set) {
                variables[instances[i].first_variable + a] = s[n - 1];
                n -= 2;
            } else {
                s[n - 1] = variables[instances[i].first_variable + a];
            }
            break;
        }
        case OP_WHOLE: s[n - 1] = float(to_whole(s[n - 1])); break;
        case OP_ADD: --n; s[n - 1] += s[n]; break;
        case OP_SUB: --n; s[n - 1] -= s[n]; break;
        case OP_MUL: --n; s[n - 1] *= s[n]; break;
        case OP_DIV: --n; if (s[n] != 0) s[n - 1] /= s[n]; break; // by nothing: stays as it was
        case OP_MOD: {
            const int32_t by = to_whole(s[--n]), x = to_whole(s[n - 1]);
            s[n - 1] = by == -1 ? 0 : float(by ? x % by : x); // by nothing: the whole of it; the least number divided by -1 is none
            break;
        }
        case OP_NEG: s[n - 1] = -s[n - 1]; break;
        case OP_NOT: s[n - 1] = s[n - 1] == 0; break;
        case OP_EQ: --n; s[n - 1] = s[n - 1] == s[n]; break;
        case OP_NE: --n; s[n - 1] = s[n - 1] != s[n]; break;
        case OP_LT: --n; s[n - 1] = s[n - 1] < s[n]; break;
        case OP_LE: --n; s[n - 1] = s[n - 1] <= s[n]; break;
        case OP_GT: --n; s[n - 1] = s[n - 1] > s[n]; break;
        case OP_GE: --n; s[n - 1] = s[n - 1] >= s[n]; break;
        case OP_AND: --n; s[n - 1] = s[n - 1] != 0 && s[n] != 0; break;
        case OP_OR: --n; s[n - 1] = s[n - 1] != 0 || s[n] != 0; break;
        case OP_JUMP: at = Code(a); break;
        case OP_JUMP_IF_NOT: if (s[--n] == 0) at = Code(a); break;
        case OP_CALL: {
            const int arguments = a >> 16 & 15;
            const bool on = a >> 23 & 1;
            n -= arguments;
            const float *first = s + n;
            const Form who = on ? to_form(file, s[--n]) : r.self;
            const float got = call(a & 0xffff, who, first, arguments, r);
            s[n++] = got;
            break;
        }
        case OP_POP: --n; break;
        case OPS: break;
        }
    }
    // NOLINTEND(clang-analyzer-core.*)
    --depth;
    return 0;
}

bool Story::holds(Code condition, Form self, Form other) {
    if (!condition) return true;
    Run r{self, other, 0, NO_INSTANCE, false};
    return run(condition, r) != 0;
}

// --- values of people ---

static int skill_attribute(int value) {
    static const uint8_t of[] = {CHARISMA, ENDURANCE, PERCEPTION, PERCEPTION, PERCEPTION, INTELLIGENCE, STRENGTH, INTELLIGENCE, INTELLIGENCE, AGILITY,
                                 AGILITY, CHARISMA, ENDURANCE, ENDURANCE};
    return of[value - BARTER];
}

float Story::natural(Form who, int v) const {
    const float *set = t<float>(SETTINGS);
    const PersonNow *p = person(who);
    if (p && v >= LIMB_FIRST && v <= LIMB_LAST) return 100;
    if (p != persons) {
        if (!is(base_of(who), Kind::PERSON)) return 0;
        const Person &b = t<Person>(PERSONS)[index(base_of(who))];
        if (v >= STRENGTH && v <= LUCK) return b.special[v - STRENGTH];
        if (v >= BARTER && v <= SKILL_LAST) return b.skills[v - BARTER];
        switch (v) {
        case AGGRESSION: return b.aggression;
        case CONFIDENCE: return b.confidence;
        case ASSISTANCE: return b.assistance;
        case HEALTH: return b.health;
        case SPEED: return 100;
        default: return 0;
        }
    }
    const Player &me = state->player;
    if (v >= BARTER && v <= SKILL_LAST) {
        float sum = set[SKILL_BASE] + value(who, skill_attribute(v)) * set[SKILL_PER_POINT] + ceilf(value(who, LUCK) * set[SKILL_PER_LUCK]);
        for (uint8_t tag : me.tags) sum += tag == v ? set[TAG_BONUS] : 0;
        return sum;
    }
    switch (v) {
    case HEALTH: return set[HEALTH_BASE] + lasting(ENDURANCE) * set[HEALTH_PER_ENDURANCE] + float(me.level - 1) * set[HEALTH_PER_LEVEL];
    case CARRY_WEIGHT: return set[CARRY_BASE] + value(who, STRENGTH) * set[CARRY_PER_STRENGTH];
    case ACTION_POINTS: return set[ACTION_BASE] + value(who, AGILITY) * set[ACTION_PER_AGILITY];
    case SPEED: return 100;
    default: return 0;
    }
}

float Story::lasting(int v) const { return natural(t<Form>(KNOWN)[PLAYER], v) + state->player.base[v] + state->player.change[v]; }

float Story::uncut(int v) const { return lasting(v) + lent(v) - state->player.damage[v]; }

float Story::health_most(Form who) const {
    const PersonNow *p = person(who);
    if (!p) return 0;
    if (p == persons) return lasting(HEALTH) + lent(HEALTH);
    float most = natural(who, HEALTH);
    for (int i = 0; i < state->values; ++i) {
        const ValueNow &v = state->value[i];
        if (v.who == who && v.value == HEALTH) most = (v.base > -9000 ? v.base : most) + v.change;
    }
    return most;
}

float Story::value(Form who, int v) const {
    const PersonNow *p = person(who);
    if (!p || v < 0 || v >= VALUES_COUNT) return 0;
    if (v == HEALTH) return health_most(who) - p->damage;
    if (p == persons) {
        const Player &me = state->player;
        if (v == KARMA) return me.karma;
        if (v == EXPERIENCE) return me.experience;
        float sum = uncut(v);
        if (v == PERCEPTION && aims && uncut(LIMB_FIRST) <= 0) sum -= BLINDED;
        if (v >= STRENGTH && v <= LUCK) return sum < 1 ? 1 : sum > 10 ? 10 : sum;
        if (v >= BARTER && v <= SKILL_LAST) return sum < 0 ? 0 : sum > 100 ? 100 : sum;
        if (v == ACTION_POINTS) return fmaxf(sum, 0); // agility may go after they were spent
        return sum;
    }
    float has = natural(who, v);
    bool blind = false;
    for (int i = 0; i < state->values; ++i) {
        const ValueNow &n = state->value[i];
        if (n.who != who) continue;
        if (n.value == v) has = (n.base > -9000 ? n.base : has) + n.change;
        blind |= v == PERCEPTION && n.value == LIMB_FIRST && (n.base > -9000 ? n.base : 100) + n.change <= 0;
    }
    return blind && aims ? fmaxf(has - BLINDED, 0) : has;
}

uint8_t Story::broken(Form who) const {
    const PersonNow *p = person(who);
    if (!p || !aims) return 0;
    uint8_t all = 0;
    if (p == persons) {
        for (int v = LIMB_FIRST; v <= LIMB_LAST; ++v) all |= uint8_t((uncut(v) <= 0) << (v - LIMB_FIRST));
        return all;
    }
    for (int i = 0; i < state->values; ++i) {
        const ValueNow &n = state->value[i];
        if (n.who == who && n.value >= LIMB_FIRST && n.value <= LIMB_LAST && (n.base > -9000 ? n.base : 100) + n.change <= 0) all |= uint8_t(1 << (n.value - LIMB_FIRST));
    }
    return all;
}

// So that there is room for one more: of the dead first, for they need none any more, then the one that is hurt least.
static void forget_limb(Story &all) {
    State &s = *all.state;
    int limbs = 0, best = -1;
    float least = 0;
    for (int i = 0; i < s.values; ++i) {
        const ValueNow &n = s.value[i];
        if (n.value < LIMB_FIRST || n.value > LIMB_LAST) continue;
        ++limbs;
        if (n.base > -9000) continue; // a script has said so
        const float lost = all.placed_now(n.who).flags & DEAD ? -1 : -n.change;
        if (best < 0 || lost < least) best = i, least = lost;
    }
    if (best >= 0 && (limbs >= LIMBS_CHANGED || s.values == CHANGES)) s.value[best] = s.value[--s.values];
}

bool Story::hurt_limb(Form who, int v, float points) {
    if (!aims || v < LIMB_FIRST || v > LIMB_LAST || !(points > 0) || !person(who) || placed_now(who).flags & (DEAD | GHOST)) return false;
    const float has = value(who, v);
    if (has <= 0) return false;
    if (person(who) != persons && has >= 100) forget_limb(*this);
    change_damage(who, v, fminf(points, has));
    if (points < has || value(who, v) >= has) return false; // the second: scripts have filled the table, and there was no place for it
    tell("broken", who, v);
    return true;
}

static ValueNow *changed(State &s, Form who, int v) {
    for (int i = 0; i < s.values; ++i)
        if (s.value[i].who == who && s.value[i].value == v) return &s.value[i];
    if (s.values == CHANGES) return nullptr;
    s.value[s.values] = {who, uint16_t(v), -9999.0f, 0};
    return &s.value[s.values++];
}

void Story::set_value(Form who, int v, float to) {
    PersonNow *p = person(who);
    if (!p || v < 0 || v >= VALUES_COUNT) return;
    if (p == persons) {
        if (v == KARMA) state->player.karma = to;
        else state->player.base[v] = to - natural(who, v);
    } else if (ValueNow *n = changed(*state, who, v)) {
        n->base = to;
    } else {
        full(who, FULL_CHANGES);
    }
}

void Story::change_value(Form who, int v, float by) {
    PersonNow *p = person(who);
    if (!p || v < 0 || v >= VALUES_COUNT) return;
    if (p == persons) (v == KARMA ? state->player.karma : state->player.change[v]) += by;
    else if (ValueNow *n = changed(*state, who, v)) n->change += by;
    else full(who, FULL_CHANGES);
}

void Story::change_damage(Form who, int v, float by) {
    PersonNow *p = person(who);
    if (!p || v < 0 || v >= VALUES_COUNT) return;
    if (v == HEALTH) {
        p->damage += by;
        if (p->damage < 0) p->damage = 0;
    } else if (p == persons) {
        float &d = state->player.damage[v];
        d = d + by < 0 ? 0 : d + by;
    } else if (by < 0) { // no more comes back than is missing
        for (int i = 0; i < state->values; ++i)
            if (float &c = state->value[i].change; state->value[i].who == who && state->value[i].value == v && c < 0) c = c - by < 0 ? c - by : 0;
    } else {
        change_value(who, v, -by);
    }
}

int Story::rank_in(Form who, Form faction) const {
    for (int i = 0; i < state->ranks; ++i)
        if (state->rank[i].who == who && state->rank[i].faction == faction) return state->rank[i].rank;
    if (!is(base_of(who), Kind::PERSON)) return -1;
    const Person &b = t<Person>(PERSONS)[index(base_of(who))];
    const Form *links = t<Form>(LINKS) + b.first_faction;
    for (int i = 0; i < b.factions; ++i)
        if (links[i] == faction) return 0;
    return -1;
}

// What people think of the player, in tenths: the bad (0) or the good (1). It lies among the ranks.
int Story::fame(Form reputation, int axis) const {
    for (int i = 0; i < state->ranks; ++i)
        if (state->rank[i].who == reputation && state->rank[i].faction == Form(1 + axis)) return state->rank[i].rank;
    return 0;
}

bool Story::in_region(Form region) const {
    if (!is(region, Kind::REGION) || !is(state->place, Kind::PLACE)) return false;
    const uint16_t *p = t<uint16_t>(LINKS) + index(region);
    if (!p[0] || p[0] != t<Place>(PLACES)[index(state->place)].world) return false;
    const float *at = placed_now(t<Form>(KNOWN)[PLAYER]).at;
    int rings = p[1];
    for (p += 2; rings; --rings) {
        const int n = *p++;
        const auto corner = [&](int i, float to[2]) { memcpy(to, p + 4 * i, 8); };
        bool in = false;
        float a[2], b[2];
        if (n) corner(n - 1, b);
        for (int i = 0; i < n; ++i, memcpy(b, a, sizeof b)) {
            corner(i, a);
            if ((a[1] > at[1]) != (b[1] > at[1]) && at[0] < (b[0] - a[0]) * (at[1] - a[1]) / (b[1] - a[1]) + a[0]) in = !in;
        }
        if (in) return true;
        p += 4 * n;
    }
    return false;
}

void Story::set_rank(Form who, Form faction, int rank) {
    State &s = *state;
    int i = 0;
    while (i < s.ranks && !(s.rank[i].who == who && s.rank[i].faction == faction)) ++i;
    if (i == s.ranks) {
        if (s.ranks == CHANGES) return full(who, FULL_CHANGES);
        ++s.ranks;
    }
    s.rank[i] = {who, faction, int16_t(rank), 0};
}

void Story::set_perk(Form f, bool on) {
    if (!is(f, Kind::PERK)) return;
    // Whichever rank is named, all of them are meant: they are counted from the first.
    const Perk *all = t<Perk>(PERKS);
    for (bool again = true; again;) {
        again = false;
        for (uint32_t i = 0; i < count(file, PERKS); ++i)
            if (all[i].next == f) f = all[i].form, again = true;
    }
    const auto changes = [&](Form perk, bool has) {
        const Perk &k = t<Perk>(PERKS)[index(perk)];
        for (int i = 0; i < k.effects; ++i) {
            const Effect &e = t<Effect>(EFFECTS)[k.first_effect + i];
            change_value(t<Form>(KNOWN)[PLAYER], e.value, float(has ? e.amount : -e.amount));
        }
    };
    Form had = 0, next = f; // the highest rank that one has, and the one after it
    for (; next && perks[index(next)]; next = t<Perk>(PERKS)[index(next)].next) had = next;
    if (on ? !next : !had) return;
    if (had) changes(had, false);
    if (!on) {
        for (Form r = f; r && perks[index(r)]; r = t<Perk>(PERKS)[index(r)].next) perks[index(r)] = 0;
        return tell("perk_removed", f);
    }
    perks[index(next)] = 1;
    changes(next, true);
    tell("perk_added", next);
    const Perk &k = t<Perk>(PERKS)[index(next)];
    if (k.quest) set_stage(k.quest, k.stage);
}

Form Story::offers(int perk) const {
    const Perk &k = t<Perk>(PERKS)[perk];
    const Form me = t<Form>(KNOWN)[PLAYER];
    if (!(k.flags & PERK_OFFERED) || k.level > state->player.level) return 0;
    Form next = k.form;
    while (next && perks[index(next)]) next = t<Perk>(PERKS)[index(next)].next;
    return next && const_cast<Story *>(this)->holds(k.condition, me, me) ? next : Form(0); // a condition only asks
}

// Whether somebody of one side has this attitude towards somebody of the other, through any two of their factions.
bool Story::likes(Form who, Form other, Attitude what) const {
    const auto between = [&](Form a, Form b) -> int {
        for (int i = state->relations - 1; i >= 0; --i) // the newest counts
            if (state->relation[i].a == a && state->relation[i].b == b) return state->relation[i].attitude;
        const Relation *r = t<Relation>(RELATIONS);
        for (uint32_t i = 0; i < count(file, RELATIONS); ++i)
            if (r[i].a == a && r[i].b == b) return r[i].attitude;
        return NEUTRAL;
    };
    Form mine[24], theirs[24];
    const auto all = [&](Form f, Form *to) {
        int n = 0;
        for (int i = 0; i < state->ranks && n < 24; ++i)
            if (state->rank[i].who == f && state->rank[i].rank >= 0) to[n++] = state->rank[i].faction;
        if (!is(base_of(f), Kind::PERSON)) return n;
        const Person &b = t<Person>(PERSONS)[index(base_of(f))];
        for (int i = 0; i < b.factions && n < 24; ++i) {
            const Form g = t<Form>(LINKS)[b.first_faction + i];
            if (rank_in(f, g) >= 0) to[n++] = g;
        }
        return n;
    };
    const int m = all(who, mine), o = all(other, theirs);
    for (int i = 0; i < m; ++i)
        for (int k = 0; k < o; ++k)
            if (between(mine[i], theirs[k]) == what) return true;
    return false;
}

// --- belongings ---

int Story::count_of(Form who, Form item) const {
    if (!is(who, Kind::PLACED)) return 0;
    int sum = 0;
    if (placed_now(who).flags & HAS_OWN) {
        for (int i = 0; i < state->held; ++i)
            if (state->item[i].who == who && state->item[i].item == item) sum += state->item[i].count;
        return sum;
    }
    each_had(who, [&](Form f, int n) { sum += f == item ? n : 0; });
    return sum;
}

void Story::full(Form who, Full what) {
    ++faults;
    const Wanted &last = wanted[(wanted_end - 1) % WANTED];
    if (wanted_end == wanted_first || last.what_to_do != Do::FULL || last.who != who || last.what != what) want(Do::FULL, who, what); // said once, it must not push out others
}

bool Story::own(Form who) {
    if (!is(who, Kind::PLACED)) return false;
    if (placed_now(who).flags & HAS_OWN) return true;
    State &s = *state;
    int needs = 0;
    each_had(who, [&](Form, int) { ++needs; });
    if (s.held + needs > HELD_MAX) { // half of it would be lost for good
        full(who, FULL_THINGS);
        return false;
    }
    // What covers no place is worn as before; what has places is worn one thing at each place, the best first, the first of equals.
    const bool wears = person(who);
    const auto worn_kind = [&](Form f) -> const Item * {
        if (!wears || !is(f, Kind::ITEM)) return nullptr;
        const Item *it = &t<Item>(ITEMS)[index(f)];
        return it->type == ITEM_WORN ? it : nullptr;
    };
    const int first = s.held;
    each_had(who, [&](Form item, int n) {
        const Item *it = worn_kind(item);
        s.item[s.held++] = {who, item, uint16_t(n), it && !it->slots, 0};
    });
    uint32_t used = 0;
    for (;;) {
        int best = -1;
        for (int i = first; i < s.held; ++i) {
            const Item *it = worn_kind(s.item[i].item);
            if (s.item[i].worn || !it || !it->slots || it->slots & used) continue;
            if (best < 0 || it->armour > worn_kind(s.item[best].item)->armour) best = i;
        }
        if (best < 0) break;
        s.item[best].worn = 1;
        used |= worn_kind(s.item[best].item)->slots;
    }
    placed_now(who).flags |= HAS_OWN;
    return true;
}

int Story::give(Form who, Form item, int n, bool used) {
    if (!is(who, Kind::PLACED) || !n) return 0;
    if (is(item, Kind::LIST)) { // each of the list
        const ListEntry &l = t<ListEntry>(LISTS)[index(item)];
        int sum = 0;
        for (int i = 0; i < l.count; ++i)
            if (const Form f = t<Form>(LINKS)[l.first + i]; is(f, Kind::ITEM)) sum += give(who, f, n);
        return sum;
    }
    if (!is(item, Kind::ITEM) || !own(who)) return 0;
    State &s = *state;
    int i = 0;
    while (i < s.held && !(s.item[i].who == who && s.item[i].item == item)) ++i;
    if (n > 0) {
        if (i == s.held) {
            if (s.held == HELD_MAX) {
                full(who, FULL_THINGS);
                return 0;
            }
            s.item[s.held++] = {who, item, 0, 0, 0};
        }
        const int room = 0xffff - s.item[i].count;
        if (n > room) n = room;
        s.item[i].count = uint16_t(s.item[i].count + n);
        tell("item_added", who, item, float(n));
    } else {
        if (i == s.held) return 0;
        if (-n > s.item[i].count) n = -s.item[i].count;
        s.item[i].count = uint16_t(s.item[i].count + n);
        if (!s.item[i].count) {
            s.item[i] = s.item[--s.held];
            if (!count_of(who, item)) set_worn(who, item, 1); // it is gone, or `worn_goes` with it
        }
        tell("item_removed", who, item, float(-n));
    }
    want(Do::BELONGINGS, who, item, float(n), used);
    return n;
}

Held *Story::held_by(Form who, Form item) {
    State &s = *state;
    for (int i = 0; i < s.held; ++i)
        if (s.item[i].who == who && s.item[i].item == item) return &s.item[i];
    return nullptr;
}

void Story::came(Form who, Form item) {
    if (t<Item>(ITEMS)[index(item)].instance == NO_INSTANCE) return;
    if (news_count == NEWS) tell_new({who, item}); // rather too early than never
    else news[news_count++] = {who, item};
}

void Story::hear() {
    while (news_count > news_first) tell_new(news[--news_count]);
}

// What such a script gives itself is heard of within it, and only that: a hundred of them must not run inside each other.
void Story::tell_new(New n) {
    const int first = news_first;
    news_first = news_count;
    events(t<Item>(ITEMS)[index(n.item)].instance, ON_ADD, n.who, n.who);
    news_first = first;
}

static void wear(Story &g, Form who, Form item, bool on) {
    g.count_of(who, item);
    State &s = *g.state;
    Held *h = g.held_by(who, item);
    if (!h || (h->worn != 0) == on) return;
    const Item *items = table<Item>(g.file, ITEMS);
    const Item &it = items[g.index(item)];
    if (on)
        for (int i = 0; i < s.held; ++i) { // one weapon, one thing at each place of the body
            Held &o = s.item[i];
            if (o.who != who || !o.worn) continue;
            const Item &other = items[g.index(o.item)];
            if (it.type == other.type && (it.type != ITEM_WORN || it.slots & other.slots)) o.worn = 0;
        }
    h->worn = on;
    const uint16_t script = it.instance;
    g.events(script, on ? ON_EQUIP : ON_UNEQUIP, who, who);
    g.want(Do::BELONGINGS, who, item, 0);
}

void Story::use(Form item, int limb) {
    const Form me = t<Form>(KNOWN)[PLAYER];
    if (!is(item, Kind::ITEM) || count_of(me, item) <= 0) return;
    own(me);
    const Item &it = t<Item>(ITEMS)[index(item)];
    if (it.type == ITEM_AID) {
        if (!has_room(item)) return;
        give(me, item, -1, true);
        take(item, limb);
        events(it.instance, ON_EQUIP, me, me);
    } else if (it.type == ITEM_WEAPON || it.type == ITEM_WORN) {
        const Held *h = held_by(me, item);
        if (it.type == ITEM_WEAPON && h && !h->worn && condition(me, item) <= 0) return; // broken
        wear(*this, me, item, h && !h->worn);
    }
}

bool Story::offered(int i) {
    const Recipe &r = t<Recipe>(RECIPES)[i];
    const Form me = t<Form>(KNOWN)[PLAYER], list = state->making;
    return list && (r.category == list || r.subcategory == list) && holds(r.condition, me, me);
}

bool Story::makeable(int i) const {
    const Recipe &r = t<Recipe>(RECIPES)[i];
    const Form me = t<Form>(KNOWN)[PLAYER];
    if (r.skill && value(me, r.skill) < float(r.level)) return false;
    const uint16_t *pair = t<uint16_t>(LINKS) + r.first;
    for (int k = 0; k < r.takes; ++k) {
        int asked = 0; // one thing may be named twice
        for (int j = 0; j < r.takes; ++j) asked += pair[2 * j] == pair[2 * k] ? pair[2 * j + 1] : 0;
        if (count_of(me, pair[2 * k]) < asked) return false;
    }
    return true;
}

bool Story::make(int i) {
    if (uint32_t(i) >= count(file, RECIPES) || !makeable(i)) return false;
    const Recipe &r = t<Recipe>(RECIPES)[i];
    const Form me = t<Form>(KNOWN)[PLAYER];
    if (!own(me)) return false;
    // All of it has room, or nothing is taken.
    const uint16_t *pair = t<uint16_t>(LINKS) + r.first;
    int fresh = 0;
    for (int k = r.takes; k < r.takes + r.gives; ++k) {
        int comes = count_of(me, pair[2 * k]);
        fresh += !comes;
        for (int j = r.takes; j < r.takes + r.gives; ++j) comes += pair[2 * j] == pair[2 * k] ? pair[2 * j + 1] : 0;
        if (comes > 0xffff) return false;
    }
    if (state->held + fresh > HELD_MAX) return false;
    for (int k = 0; k < r.takes + r.gives; ++k) give(me, pair[2 * k], k < r.takes ? -int(pair[2 * k + 1]) : pair[2 * k + 1]);
    for (int k = r.takes; k < r.takes + r.gives; ++k) {
        bool again = false;
        for (int j = r.takes; j < k; ++j) again |= pair[2 * j] == pair[2 * k];
        if (!again) came(me, pair[2 * k]);
    }
    count_stat(STAT_MADE, 1);
    tell("made", r.form);
    hear();
    return true;
}

// --- life and death ---

float Story::hurt(Form who, float amount, Form by, Form weapon) {
    PersonNow *p = person(who);
    if (!visible(who)) return 0;
    if (PersonNow *b = person(by)) b->struck = who;
    events_of(who, ON_HIT, by, by);
    if (weapon) events_of(who, ON_HIT_WITH, weapon, by);
    if (is(weapon, Kind::ITEM)) events(t<Item>(ITEMS)[index(weapon)].instance, ON_HIT, who, by);
    if (!p || placed_now(who).flags & (DEAD | GHOST)) return value(who, HEALTH);
    if (amount > 0) p->damage += amount;
    const float left = value(who, HEALTH);
    if (left > 0) return left;
    if (placed_now(who).flags & UNDYING) {
        placed_now(who).flags |= ASLEEP;
        want(Do::CHANGED, who);
        return 0;
    }
    if (before_death) before_death(before_death_to, who, by, weapon);
    kill(who, by);
    return 0;
}

bool Story::fight(Form who, Form with) {
    PersonNow *p = person(who);
    if (!p || p == persons || who == with || !is(with, Kind::PLACED) || p->enemy == with || (placed_now(who).flags | placed_now(with).flags) & DEAD) return false;
    p->enemy = with;
    tell("combat_started", who, with);
    want(Do::FIGHT, who, with);
    events_of(who, ON_START_COMBAT, with, with);
    return true;
}

void Story::peace(Form who) {
    PersonNow *p = person(who);
    if (!p || !p->enemy) return;
    const Form with = p->enemy;
    p->enemy = 0;
    placed_now(who).flags &= uint16_t(~ALERT);
    want(Do::PEACE, who, with);
    events_of(who, ON_COMBAT_END, with, with);
}

void Story::kill(Form who, Form by) {
    PersonNow *p = person(who);
    if (!p || placed_now(who).flags & DEAD) return;
    PlacedNow &n = placed_now(who);
    n.flags = uint16_t((n.flags | DEAD) & ~(ASLEEP | ALERT));
    p->damage = health_most(who);
    p->enemy = 0;
    if (n.flags & HAS_OWN) each_found(who, [&](Form item, int k) { give(who, item, k); });
    tell("died", who, by);
    want(Do::DIED, who, by);
    const Form last = t<Form>(KNOWN)[DEATH_LINE];
    for (int i = 0; i < state->speeches; ++i)
        if (state->speech[i].who == who) cut(i--);
    if (last) say(who, by, last, IN_PASSING);
    events_of(who, ON_DEATH, by, by);
}

void Story::award(float experience) {
    Player &me = state->player;
    const Change more = odds(POINT_EXPERIENCE, 0);
    experience = experience * more.times + more.plus;
    me.experience += experience;
    want(Do::GAINED, 0, 0, experience);
    const float *set = t<float>(SETTINGS);
    for (;;) { // the first step, and each one longer than the one before
        float needed = 0;
        for (int i = 0; i < me.level; ++i) needed += set[LEVEL_FIRST] + float(i) * set[LEVEL_STEP];
        if (set[LEVEL_FIRST] <= 0 || me.level >= 50 || me.experience < needed) return;
        ++me.level;
        const int wits = to_whole(lasting(INTELLIGENCE)), counts = wits < 0 ? 0 : wits < 9 ? wits : 9; // nobody learns more for good by what is only lent
        const Change skilled = odds(POINT_POINTS, 0);
        const float brings = float(POINTS_PER_LEVEL + counts / 2 + (counts % 2 && me.level % 2 == 0)) * skilled.times + skilled.plus;
        const int points = me.points + (brings > 0 ? to_whole(brings) : 0);
        me.points = uint8_t(points > 255 ? 255 : points);
        if (me.level % LEVELS_PER_PERK == 0) ++me.choices;
        want(Do::LEVEL, 0, 0, me.level);
        tell("level", me.level);
    }
}

static bool in_list(const Header *h, Form list, Form f) {
    const ListEntry &l = table<ListEntry>(h, LISTS)[table<FormEntry>(h, FORMS)[list].index];
    for (int i = 0; i < l.count; ++i)
        if (table<Form>(h, LINKS)[l.first + i] == f) return true;
    return false;
}

Change Story::odds(int point, Form weapon, Form whom) const {
    Change c = {1, 0};
    const Form me = t<Form>(KNOWN)[PLAYER];
    Story *asks = const_cast<Story *>(this); // a condition only asks
    const Item *w = item(weapon);
    for (uint32_t i = 0; i < count(file, ODDS); ++i) {
        const Odd &o = t<Odd>(ODDS)[i];
        if (o.point != point || !is(o.perk, Kind::PERK) || !perks[index(o.perk)]) continue;
        const Form better = t<Perk>(PERKS)[index(o.perk)].next;
        if (better && perks[index(better)]) continue;
        if (o.skills && !(w && w->skill >= BARTER && w->skill <= SKILL_LAST && o.skills >> (w->skill - BARTER) & 1)) continue;
        if (o.list && !in_list(file, o.list, weapon)) continue;
        if (o.whom && !(whom && asks->holds(o.whom, whom, me))) continue;
        if (o.mine && !asks->holds(o.mine, me, whom)) continue;
        // One change after another is one change again.
        if (o.doing == SETS) c = {0, o.number};
        else if (o.doing == ADDS) c.plus += o.number;
        else c = {c.times * o.number, c.plus * o.number};
    }
    return c;
}

Story::Use Story::use_of(Form perk) const {
    if (!is(perk, Kind::PERK)) return Use::NONE;
    const Perk &p = t<Perk>(PERKS)[index(perk)];
    int all = (p.asked != 0) + (p.quest != 0), used = all;
    for (int i = 0; i < p.effects; ++i) ++all, used += aims || t<Effect>(EFFECTS)[p.first_effect + i].value != ACTION_POINTS;
    for (uint32_t i = 0; i < count(file, ODDS); ++i) {
        const Odd &o = t<Odd>(ODDS)[i];
        if (o.perk != perk) continue;
        ++all;
        used += o.point == POINT_DAMAGE || o.point == POINT_CRITICAL || o.point == POINT_EXPERIENCE || o.point == POINT_POINTS || o.point == POINT_RELOAD || o.point == POINT_SPREAD || o.point == POINT_DRAW || o.point == POINT_RATE || o.point == POINT_SEE_HEALTH || o.point == POINT_LIGHT_ITEM || o.point == POINT_THRESHOLD || o.point == POINT_THRESHOLD_ATK || o.point == POINT_THROW || o.point == POINT_ITEM_DMG || (aims && (o.point == POINT_LIMB || o.point == POINT_AIMED || o.point == POINT_AIMED_COST));
    }
    return !used ? Use::NONE : used < all ? Use::PART : Use::ALL;
}

void Story::count_stat(int stat, float by) {
    if (stat >= 0 && stat < STATS_COUNT) state->player.stats[stat] += by;
}

// --- plans ---

Form Story::choose_package(Form who, bool by_the_clock) {
    PersonNow *p = person(who);
    if (!p || p == persons) return 0;
    const auto plan = [&](Form f) { return is(f, Kind::PACKAGE) ? &t<Package>(PACKAGES)[index(f)] : nullptr; };
    const Package *const had = plan(p->package);
    if (by_the_clock && (p->ordered || (had && had->type == PACKAGE_TALK))) return p->package; // comes to the player from wherever it is
    Form chosen = p->ordered;
    if (!chosen && is(base_of(who), Kind::PERSON)) {
        const Person &b = t<Person>(PERSONS)[index(base_of(who))];
        const Form *links = t<Form>(LINKS) + b.first_package;
        const Form hour = t<Form>(KNOWN)[HOUR];
        const int now = is(hour, Kind::GLOBAL) ? to_whole(globals[index(hour)]) : 12;
        for (int i = 0; i < b.packages && !chosen; ++i) {
            if (!is(links[i], Kind::PACKAGE)) continue;
            const Package &k = t<Package>(PACKAGES)[index(links[i])];
            if (k.hour < 24 && k.hours && (now + 24 - k.hour) % 24 >= k.hours) continue;
            if (by_the_clock && k.type == PACKAGE_TALK) continue;
            if (holds(k.condition, who, 0)) chosen = links[i];
        }
        if (!chosen) chosen = p->package;
    }
    if (chosen == p->package) return chosen;
    if (const Package *next = plan(chosen); by_the_clock && !(had && had->hour < 24) && !(next && next->hour < 24)) return p->package;
    const Form old = p->package;
    p->package = chosen, p->done = 0;
    tell("package_chosen", who, chosen);
    want(Do::PLAN, who, chosen);
    if (is(old, Kind::PACKAGE)) package_event(who, old, ON_PACKAGE_CHANGE);
    if (p->package == chosen && is(chosen, Kind::PACKAGE)) package_event(who, chosen, ON_PACKAGE_START);
    return chosen;
}

void Story::package_event(Form who, Form package, Event e) {
    if (is(package, Kind::PLACED)) { // a point on the way: what is done there is done by who has come
        const uint16_t i = t<Placed>(PLACED)[index(package)].instance;
        if (i == NO_INSTANCE) return;
        const Script &s = t<Script>(SCRIPTS)[t<Instance>(INSTANCES)[i].script];
        const Block *b = t<Block>(BLOCKS) + s.first_block;
        Run r{who, 0, 0, i, false};
        for (int k = 0; k < s.blocks && !r.stopped; ++k)
            if (b[k].event == e) run(b[k].code, r);
        return;
    }
    if (!is(package, Kind::PACKAGE)) return;
    const Package &k = t<Package>(PACKAGES)[index(package)];
    Run r{who, 0, 0, NO_INSTANCE, false};
    // What a script ordered is over once it is done, unless it is of a kind without an end.
    constexpr uint32_t ENDLESS = 1 << PACKAGE_FOLLOW | 1 << PACKAGE_EAT | 1 << PACKAGE_SLEEP | 1 << PACKAGE_WANDER | 1 << PACKAGE_ACCOMPANY |
                                 1 << PACKAGE_SANDBOX | 1 << PACKAGE_GUARD;
    PersonNow *p = person(who);
    if (e == ON_PACKAGE_DONE && p) {
        if (p->done == package) return;
        p->done = package;
        if (p->ordered == package && !(k.type < PACKAGE_TYPES && ENDLESS >> k.type & 1)) {
            p->ordered = 0;
            p->next_look = fmaxf(p->next_look, ORDER_HOLDS);
        }
    }
    run(e == ON_PACKAGE_START ? k.begin : e == ON_PACKAGE_CHANGE ? k.change : k.end, r);
    events_of(who, e, package, 0);
}

void Story::look_for_packages(float seconds) {
    if (look_every <= 0) return;
    for (int i = 1; i < persons_count; ++i) {
        PersonNow &p = persons[i];
        p.next_look -= seconds;
        if (p.next_look > 0) continue;
        p.next_look = look_every;
        look_at_plan(p);
    }
}

void Story::look_at_plan(const PersonNow &p) {
    const PlacedNow &n = placed_now(p.placed);
    if (near(n.place) && !(n.flags & (DEAD | GONE)) && visible(p.placed)) choose_package(p.placed);
}

// --- the functions ---

float Story::call(int function, Form on, const float *a, int n, Run &r) {
    using namespace fn;
    State &s = *state;
    Player &me = s.player;
    const Form player = t<Form>(KNOWN)[PLAYER];
    // What is no number is 0, and none is larger than 32 bits: nothing else gets into the state, and from there into a save.
    const auto bounded = [](float x) { return x > -2147483648.0f ? x < 2147483520.0f ? x + 0.0f : 2147483520.0f : x == x ? -2147483648.0f : 0.0f; };
    const auto number = [&](int i, float otherwise = 0) { return bounded(i < n ? a[i] : otherwise); };
    const auto yes = [&](int i, bool otherwise = false) { return i < n ? number(i) != 0 : otherwise; };
    const auto whole = [&](int i, int otherwise = 0) { return i < n ? to_whole(a[i]) : otherwise; };
    const auto within = [&](int i, int least, int most) { return whole(i) < least ? least : whole(i) > most ? most : whole(i); };
    const auto form = [&](int i) { return i < n ? to_form(file, a[i]) : Form(0); };
    const auto of = [&](Kind k, int i) { return is(form(i), k) ? form(i) : Form(0); };
    // A call on nobody ends this run of a script; in a condition it is 0.
    const auto somebody = [&] {
        if (is(on, Kind::PLACED)) return true;
        ++faults;
        tell("nobody", function, on);
        r.stopped = r.instance != NO_INSTANCE;
        return false;
    };
    const auto one_of_us = [&] { return somebody() && person(on); }; // what only people can do or suffer
    const auto flag = [&](int bit) { return is(on, Kind::PLACED) && placed_now(on).flags & bit ? 1.0f : 0.0f; };
    const auto set_flag = [&](int bit, bool to) {
        uint16_t &f = placed_now(on).flags;
        f = uint16_t(to ? f | bit : f & ~bit);
        want(Do::CHANGED, on);
    };
    const Form whoever = on ? on : player; // for those few that mean the player when nobody is named
    const auto starts = [&](int level) { // the experience with which it begins
        float sum = 0;
        for (int i = 0; i < level - 1; ++i) sum += t<float>(SETTINGS)[LEVEL_FIRST] + float(i) * t<float>(SETTINGS)[LEVEL_STEP];
        return sum;
    };
    const auto base = [&](int v) -> float { // before what changes it for a time
        if (!person(on) || v < 0 || v >= VALUES_COUNT) return 0;
        if (on == player) return natural(on, v) + me.base[v];
        for (int i = 0; i < s.values; ++i)
            if (s.value[i].who == on && s.value[i].value == v && s.value[i].base > -9000) return s.value[i].base;
        return natural(on, v);
    };
    const auto rise = [&] { // from death or sleep, whole again
        const bool dead = flag(DEAD) != 0;
        person(on)->damage = 0;
        placed_now(on).flags &= uint16_t(~ASLEEP);
        set_flag(DEAD, false);
        if (dead) {
            person(on)->zero[0] = 0;
            person(on)->zero[1] = 0;
            want(Do::ROSE, on);
        }
        return dead;
    };
    const auto apart = [&](Form x, Form y) -> float {
        if (!is(x, Kind::PLACED) || !is(y, Kind::PLACED)) return 1e6f;
        const PlacedNow &p = placed_now(x), &q = placed_now(y);
        const auto world = [&](Form f) { return is(f, Kind::PLACE) ? t<Place>(PLACES)[index(f)].world : Form(0); };
        if (p.place != q.place && (!world(p.place) || world(p.place) != world(q.place))) return 1e6f;
        const float dx = p.at[0] - q.at[0], dy = p.at[1] - q.at[1], dz = p.at[2] - q.at[2];
        return sqrtf(dx * dx + dy * dy + dz * dz);
    };

    switch (function) {
    case GetStage: return is(form(0), Kind::QUEST) ? float(quest_now(form(0)).stage) : 0;
    case GetStageDone: return stage_done(form(0), whole(1));
    case SetStage: set_stage(form(0), whole(1)); return 0;
    case StartQuest: start_quest(form(0)); return 0;
    case StopQuest: stop_quest(form(0)); return 0;
    case CompleteQuest:
    case FailQuest:
        if (is(form(0), Kind::QUEST)) {
            QuestNow &q = quest_now(form(0));
            q.flags |= function == FailQuest ? FAILED | COMPLETED : COMPLETED;
            tell("quest_completed", form(0));
            want(Do::QUEST, 0, form(0), q.flags);
        }
        return 0;
    case GetQuestRunning: return is(form(0), Kind::QUEST) && quest_now(form(0)).flags & RUNNING;
    case GetQuestCompleted: return is(form(0), Kind::QUEST) && quest_now(form(0)).flags & COMPLETED;
    case GetQuestFailed: return is(form(0), Kind::QUEST) && quest_now(form(0)).flags & FAILED;
    case SetObjectiveDisplayed:
    case SetObjectiveCompleted: // a quest that is over asks for nothing more
        if (is(form(0), Kind::QUEST) && !(quest_now(form(0)).flags & COMPLETED)) set_goal(form(0), whole(1), function == SetObjectiveDisplayed ? GOAL_SHOWN : GOAL_DONE, yes(2, true));
        return 0;
    case GetObjectiveDisplayed: return (goal(form(0), whole(1)) & GOAL_SHOWN) != 0;
    case GetObjectiveCompleted: return (goal(form(0), whole(1)) & GOAL_DONE) != 0;
    case CompleteAllObjectives:
        if (is(form(0), Kind::QUEST)) {
            const Quest &q = t<Quest>(QUESTS)[index(form(0))];
            for (int i = 0; i < q.goals; ++i) set_goal(form(0), t<Goal>(GOALS)[q.first_goal + i].number, GOAL_DONE, true);
        }
        return 0;
    case ForceActiveQuest: if (is(form(0), Kind::QUEST)) s.active_quest = form(0); return 0;

    case GetSecondsPassed: return r.instance == NO_INSTANCE ? 0 : passed[r.instance];
    case GetSelf: return r.self;
    case GetActionRef: return r.other;
    case IsActionRef: return r.other && r.other == form(0);
    case GetLinkedRef: {
        const Placed *p = is(on, Kind::PLACED) ? &t<Placed>(PLACED)[index(on)] : nullptr;
        return p && !(p->flags & PLACED_ONE_LOCK) ? float(p->link) : 0;
    }
    case GetParentRef: return is(on, Kind::PLACED) ? float(t<Placed>(PLACED)[index(on)].parent) : 0;
    case GetRandomPercent: return float(random(100));
    case GetGameDifficulty: return float(level);

    case GetIsID: return form(0) && is(on, Kind::PLACED) && (on == form(0) || same(base_of(on), form(0)));
    case GetIsReference: return is(on, Kind::PLACED) && on == form(0);
    case GetIsRace: return on == player ? me.race == form(0) : is(base_of(on), Kind::PERSON) && t<Person>(PERSONS)[index(base_of(on))].race == form(0);
    case GetIsSex:
        if (on == player) return me.female == whole(0);
        return is(base_of(on), Kind::PERSON) && (t<Person>(PERSONS)[index(base_of(on))].flags & PERSON_FEMALE) == whole(0);
    case GetIsCreatureType: {
        const int flags = is(base_of(on), Kind::PERSON) ? t<Person>(PERSONS)[index(base_of(on))].flags : 0;
        return flags & PERSON_CREATURE && flags / PERSON_KIND == whole(0);
    }
    case GetIsVoiceType: {
        const Form voice = is(base_of(on), Kind::PERSON) ? t<Person>(PERSONS)[index(base_of(on))].voice : Form(0);
        if (!is(form(0), Kind::LIST)) return voice && voice == form(0);
        const ListEntry &l = t<ListEntry>(LISTS)[index(form(0))];
        for (int i = 0; i < l.count; ++i)
            if (t<Form>(LINKS)[l.first + i] == voice) return 1;
        return 0;
    }
    case GetInFaction: return rank_in(on, form(0)) >= 0;
    case GetFactionRank: return float(rank_in(on, form(0)));
    case SetFactionRank:
    case AddToFaction: if (one_of_us() && is(form(0), Kind::FACTION)) set_rank(on, form(0), within(1, -128, 127)); return 0;
    case RemoveFromFaction: if (one_of_us() && is(form(0), Kind::FACTION)) set_rank(on, form(0), -1); return 0;
    case IsInList: {
        if (!is(form(0), Kind::LIST)) return 0;
        const ListEntry &l = t<ListEntry>(LISTS)[index(form(0))];
        for (int i = 0; i < l.count; ++i) {
            const Form f = t<Form>(LINKS)[l.first + i];
            if (f == on || same(f, base_of(on))) return 1;
        }
        return 0;
    }

    case GetActorValue: return value(on, whole(0));
    case GetBaseActorValue: return base(whole(0));
    case GetPermanentActorValue: { // without what wounds took, and what is lent
        const int v = whole(0);
        if (on == player && v >= 0 && v < VALUES_COUNT && v != KARMA && v != EXPERIENCE) return lasting(v);
        return v == HEALTH ? health_most(on) : value(on, v);
    }
    case SetActorValue: // of a skill of the player: the points, to which comes what the attributes give
        if (somebody()) set_value(on, whole(0), number(1) + (on == player && whole(0) >= BARTER && whole(0) <= SKILL_LAST ? natural(on, whole(0)) : 0));
        return 0;
    case ModActorValue: if (somebody()) change_value(on, whole(0), number(1)); return 0;
    case DamageActorValue:
        if (!somebody()) return 0;
        if (whole(0) == HEALTH) hurt(on, fabsf(number(1)), 0);
        else if (whole(0) >= LIMB_FIRST && whole(0) <= LIMB_LAST) change_damage(on, whole(0), fminf(fabsf(number(1)), value(on, whole(0)))); // down to 0, and up to it where a script has set less
        else change_damage(on, whole(0), fabsf(number(1)));
        return 0;
    case RestoreActorValue: if (somebody()) change_damage(on, whole(0), -fabsf(number(1))); return 0;
    case GetHealthPercentage: return !person(on) || flag(DEAD) != 0 ? 0 : base(HEALTH) != 0 ? fmaxf(value(on, HEALTH) / base(HEALTH), 0) : 1;
    case ResetHealth:
        if (!person(on)) return 0;
        person(on)->damage = 0;
        for (int v = LIMB_FIRST; v <= LIMB_LAST; ++v) change_damage(on, v, -2147483648.0f);
        return 0;
    case GetLevel: return float(whoever == player ? me.level : is(base_of(on), Kind::PERSON) ? t<Person>(PERSONS)[index(base_of(on))].level : 0);
    case SetLevel: if (whoever == player && whole(0) > 0) me.level = uint8_t(within(0, 1, 255)), me.experience = starts(me.level); return 0; // of others it is the file's
    case RewardXP: award(float(whole(0))); return 0;
    case ResetXP: me.experience = 0; return 0;
    case RewardKarma: me.karma += number(0); return 0;
    case IsPlayerTagSkill:
        for (uint8_t tag : me.tags)
            if (tag && tag == whole(0)) return 1;
        return 0;
    case SetPlayerTagSkill: { // which skill, in which of the places
        const int place = whole(1, -1);
        if (place >= 0 && place < 4 && whole(0) >= BARTER && whole(0) <= SKILL_LAST) me.tags[place] = uint8_t(whole(0));
        return 0;
    }
    case SetTagSkills: open_menu(SKILL_MENU, within(0, 0, 0xffff)); return 0;
    case ShowNameMenu:
    case GetPlayerName: open_menu(NAME_MENU); return 0;
    case ShowRaceMenu: open_menu(RACE_MENU); return 0;
    case ShowLoveTesterMenuParams: s.attribute_points = uint16_t(within(0, 0, 0xffff)); open_menu(SPECIAL_MENU); return 0;
    case AddSPECIALPoints: { // so many more, and none is taken back
        const int more = within(0, 0, 0xff);
        float has = 0;
        for (int i = 0; i < SPECIALS; ++i) has += me.base[STRENGTH + i];
        open_menu(SPECIAL_MENU, more);
        s.attribute_points = uint16_t(fmaxf(0, fminf(has + float(more), 65535)));
        return 0;
    }
    case ShowTraitMenu: open_menu(TRAIT_MENU); return 0;
    case ShowRecipeMenu: {
        bool any = false; // a category has no entry of its own: it is what recipes belong to
        for (uint32_t i = 0; i < count(file, RECIPES); ++i) any |= form(0) && (t<Recipe>(RECIPES)[i].category == form(0) || t<Recipe>(RECIPES)[i].subcategory == form(0));
        if (!any) return 0;
        if (s.menu != RECIPE_MENU) s.making = form(0);
        open_menu(RECIPE_MENU);
        return 0;
    }
    case ShowBarterMenu:
        if (!person(on) || on == player) return 0;
        if (s.menu != BARTER_MENU) s.trader = on, s.discount = int16_t(within(0, -100, 100));
        open_menu(BARTER_MENU);
        return 0;
    case SetSPECIALPoints: s.attribute_points = uint16_t(within(0, 0, 0xffff)); open_menu(SKILL_MENU); return 0; // both on one page there
    case SexChange: if (whoever == player) me.female = n ? whole(0) == 1 : !me.female; return 0;
    case AddPerk:
    case RemovePerk:
        // A second one that is not 0: for the teammates, who have none here; and nobody but the player has any.
        if (whoever == player && !yes(1)) set_perk(form(0), function == AddPerk);
        return 0;
    case RemoveSpell: // the doctor's way out of a habit; other spells are not there
        if (whoever == player) set_habit(form(0), false);
        return person(whoever) && is(form(0), Kind::HABIT);
    case HasPerk: return whoever != player || yes(1) ? 0 : is(form(0), Kind::PERK) ? float(perks[index(form(0))]) : 0;
    case IsHardcore: return me.hardcore;
    case SetHardcore: me.hardcore = yes(0); return 0;
    case GetPCMiscStat: return whole(0) >= 0 && whole(0) < STATS_COUNT ? me.stats[whole(0)] : 0;
    case ModPCMiscStat: count_stat(whole(0), number(1)); return 0;
    case DisablePlayerControls: {
        static const bool usual[] = {true, true, true, false, false, false, false};
        for (int i = 0; i < 7; ++i)
            if (yes(i, usual[i])) me.held_controls |= uint16_t(1 << i);
        want(Do::CONTROLS, 0, 0, me.held_controls);
        return 0;
    }
    case EnablePlayerControls:
        for (int i = 0; i < 7; ++i)
            if (yes(i, true)) me.held_controls &= uint16_t(~(1 << i));
        want(Do::CONTROLS, 0, 0, me.held_controls);
        return 0;
    case GetPlayerControlsDisabled:
        for (int i = 0; i < 7; ++i)
            if (me.held_controls >> i & 1 && (!n || yes(i))) return 1;
        return 0;
    case Autosave: want(Do::KEEP); return 0;

    case AddItem:
    case AddItemHealthPercent:
    case RemoveItem: {
        if (!somebody() || whole(1, 1) < 1) return 0;
        const int by = function == RemoveItem ? -whole(1, 1) : whole(1, 1);
        const bool all = is(form(0), Kind::LIST); // everything in it
        const ListEntry l = all ? t<ListEntry>(LISTS)[index(form(0))] : ListEntry{0, 1};
        for (int i = 0; i < l.count; ++i) {
            const Form item = all ? t<Form>(LINKS)[l.first + i] : form(0);
            if (!is(item, Kind::ITEM)) continue; // no list in a list: it may hold itself
            if (give(on, item, by) > 0) came(on, item);
            hear();
        }
        return 0;
    }
    case RemoveMe: { // an item, out of the hands of whoever has it; the rest of its script is not run
        r.stopped = true;
        if (r.instance == NO_INSTANCE) return 0;
        const Form item = t<Instance>(INSTANCES)[r.instance].owner, from = r.other;
        const float left = condition(from, item);
        const int gone = is(item, Kind::ITEM) ? -give(from, item, -1) : 0;
        if (gone && is(form(0), Kind::PLACED)) {
            const Form to = give(form(0), item, gone) ? form(0) : from;
            if (to == from) give(from, item, gone);
            worn_goes(to, item, to != from && count_of(from, item) ? 1 : left);
        }
        return 0;
    }
    case RemoveAllItems:
        if (!somebody() || !own(on) || (is(form(0), Kind::PLACED) && !own(form(0)))) return 0;
        for (int i = s.held - 1; i >= 0; --i) {
            if (i >= s.held || s.item[i].who != on) continue;
            const Held h = s.item[i];
            const float left = condition(on, h.item);
            s.item[i] = s.item[--s.held];
            set_worn(on, h.item, 1);
            if (is(form(0), Kind::PLACED) && give(form(0), h.item, h.count) > 0) worn_goes(form(0), h.item, left), came(form(0), h.item);
        }
        want(Do::BELONGINGS, on);
        hear();
        return 0;
    case GetItemCount: {
        if (!is(form(0), Kind::LIST)) return float(count_of(on, form(0)));
        const ListEntry &l = t<ListEntry>(LISTS)[index(form(0))];
        int sum = 0;
        for (int i = 0; i < l.count; ++i) sum += count_of(on, t<Form>(LINKS)[l.first + i]);
        return float(sum);
    }
    case EquipItem:
    case UnequipItem:
        if (!one_of_us() || !is(form(0), Kind::ITEM) || !own(on)) return 0;
        if (function == EquipItem && t<Item>(ITEMS)[index(form(0))].type == ITEM_AID && on == player) use(form(0));
        else wear(*this, on, form(0), function == EquipItem);
        return 0;
    case GetEquipped: {
        const auto worn = [&](Form item) {
            if (!is(on, Kind::PLACED)) return false;
            if (!(placed_now(on).flags & HAS_OWN)) return person(on) && count_of(on, item) > 0;
            const Held *h = held_by(on, item);
            return h && h->worn;
        };
        if (!is(form(0), Kind::LIST)) return worn(form(0));
        const ListEntry &l = t<ListEntry>(LISTS)[index(form(0))];
        for (int i = 0; i < l.count; ++i)
            if (worn(t<Form>(LINKS)[l.first + i])) return 1;
        return 0;
    }
    case GetWeaponHealthPerc: return person(on) ? 100.0f : 0.0f;
    case AddNote:
        if (!is(form(0), Kind::NOTE)) return 0;
        if (!notes[form(0)]) want(Do::NOTE, 0, form(0));
        notes[form(0)] = 1;
        tell("note_added", form(0));
        return 0;
    case RemoveNote: if (form(0)) notes[form(0)] = 0; return 0;
    case GetHasNote: return form(0) ? float(notes[form(0)]) : 0;

    case Enable: if (somebody()) show(on, true); return 0;
    case Disable: if (somebody()) show(on, false); return 0;
    case GetDisabled: return is(on, Kind::PLACED) && !visible(on);
    case MarkForDelete: if (somebody()) set_flag(GONE, true); return 0;
    case MoveTo: {
        const Form to = form(0);
        if (!somebody() || !is(to, Kind::PLACED)) return 0;
        PlacedNow &p = placed_now(on);
        const PlacedNow &q = placed_now(to);
        for (int i = 0; i < 3; ++i) p.at[i] = bounded(q.at[i] + number(1 + i));
        p.yaw = q.yaw;
        const Form before = p.place;
        p.place = q.place;
        tell("moved", on, p.place);
        if (on == player && before != p.place) want(Do::TRAVEL, on, p.place);
        else want(Do::CHANGED, on);
        return 0;
    }
    case GetDistance: return is(on, Kind::PLACED) && is(form(0), Kind::PLACED) ? apart(on, form(0)) : 0;
    case GetPos: return is(on, Kind::PLACED) && whole(0) >= 0 && whole(0) < 3 ? placed_now(on).at[whole(0)] : 0;
    case SetPos:
        if (somebody() && whole(0) >= 0 && whole(0) < 3) {
            placed_now(on).at[whole(0)] = number(1);
            want(Do::CHANGED, on);
        }
        return 0;
    case GetAngle: return is(on, Kind::PLACED) && whole(0) == 2 ? placed_now(on).yaw * 57.2957795f : 0;
    case SetAngle:
        if (somebody() && whole(0) == 2) {
            placed_now(on).yaw = number(1) / 57.2957795f;
            want(Do::CHANGED, on);
        }
        return 0;
    case SetScale: return 0;
    case GetInCell: return is(on, Kind::PLACED) && placed_now(on).place == form(0);
    case GetInWorldspace: {
        const Form p = is(on, Kind::PLACED) ? placed_now(on).place : Form(0);
        return is(p, Kind::PLACE) && form(0) && t<Place>(PLACES)[index(p)].world == form(0);
    }
    case GetInSameCell: return is(on, Kind::PLACED) && is(form(0), Kind::PLACED) && placed_now(on).place == placed_now(form(0)).place;
    case IsInInterior: {
        const Form p = is(on, Kind::PLACED) ? placed_now(on).place : Form(0);
        return is(p, Kind::PLACE) && !t<Place>(PLACES)[index(p)].world;
    }

    case Activate: {
        if (!somebody() || (refuses(on) && t<Placed>(PLACED)[index(on)].type != PLACED_ITEM)) return 0; // a thing that a script holds fast is given free this way
        const Form by = of(Kind::PLACED, 0) ? form(0) : r.other;
        if (!yes(1) || events_of(on, ON_ACTIVATE, by, by) == 0) ordinary_use(on, by);
        return 0;
    }
    case Lock: case Unlock:
        if (!somebody()) return 0;
        lock(on, function == Lock);
        return 0;
    case GetLocked: return flag(LOCKED);
    case GetOpenState: return !is(on, Kind::PLACED) || person(on) ? 0.0f : flag(OPEN) != 0 ? 1.0f : 3.0f;
    case SetOpenState: if (somebody()) set_flag(OPEN, yes(0)); return 0;
    case SetDestroyed:
        if (!somebody()) return 0;
        set_flag(BROKEN, yes(0));
        if (yes(0)) wait_to_grow(on);
        return 0;
    case GetDestroyed: return flag(BROKEN);
    case SwapTexture: // another picture on a thing: the parts with them follow its own
        if (is(on, Kind::PLACED) && !person(on)) {
            PlacedNow &now = placed_now(on);
            now.flags = uint16_t((now.flags & ~PICTURE) | within(0, 0, 7) * GHOST);
        }
        return 0;
    case KillActor:
        if (!somebody()) return 0;
        if (on == player || flag(UNDYING) == 0 || flag(DEAD) != 0) kill(on, of(Kind::PLACED, 0));
        else if (person(on)) person(on)->damage = fmaxf(health_most(on), 0), set_flag(ASLEEP, true); // whom the story needs
        return 0;
    case GetDead: return flag(DEAD);
    case IsLimbGone: {
        const PersonNow *p = person(on);
        if (!p) return 0;
        const int first = whole(0), last = n > 1 ? whole(1) : first;
        if (first > last) return 0;
        const uint8_t z0 = p->zero[0];
        const int lo = first < 0 ? 0 : first, hi = last > 14 ? 14 : last;
        for (int loc = lo; loc <= hi; ++loc)
            if (z0 & limb_loc_bit(loc)) return 1;
        return 0;
    }
    case GetKillingBlowLimb: {
        const PersonNow *p = person(on);
        if (!p) return 0;
        const int v = int(p->zero[1] & LIMB_KILL_LOC_MASK);
        return v ? float(v - 1) : -1.0f;
    }
    case GetDeadCount: {
        int sum = 0;
        for (int i = 0; i < persons_count; ++i) sum += same(base_of(persons[i].placed), form(0)) && placed_now(persons[i].placed).flags & DEAD;
        return float(sum);
    }
    case ResurrectActor:
        if (one_of_us() && rise() && on != player && !yes(0)) // made anew: without what scripts set
            for (int i = s.values - 1; i >= 0; --i)
                if (s.value[i].who == on) s.value[i] = s.value[--s.values];
        return 0;
    case SetUnconscious:
        if (!one_of_us()) return 0;
        if (flag(DEAD) != 0) rise();
        set_flag(ASLEEP, yes(0));
        return 0;
    case GetUnconscious: return flag(ASLEEP);
    case SetRestrained: if (one_of_us()) set_flag(HELD, yes(0)); return 0;

    case SayTo: if (somebody()) say(on, of(Kind::PLACED, 0), form(1), ASKED); return 0;
    case Say: if (somebody()) say(on, 0, form(0), ASKED); return 0;
    case StartConversation: {
        const Form to = form(0), topic = form(1);
        if (!somebody() || !is(to, Kind::PLACED)) return 0;
        if (to == player) talk_to(on, topic);
        else if (on == player) talk_to(to, topic);
        else if (person(on)) say(on, to, topic ? topic : t<Form>(KNOWN)[GREETING], TALKING);
        return 0;
    }
    case IsTalking:
        if (s.talk.who == on && on) return 1;
        for (int i = 0; i < s.speeches; ++i)
            if (s.speech[i].who == on) return 1;
        return 0;
    case GetTalkedToPC: return flag(TALKED);
    case AddTopic: {
        const Form f = form(0);
        if (!is(f, Kind::TOPIC)) return 0;
        for (int i = 0; i < s.learned; ++i)
            if (s.learned_topics[i] == f) return 0;
        if (s.learned == LEARNED) --s.learned;
        memmove(s.learned_topics + 1, s.learned_topics, s.learned * sizeof s.learned_topics[0]);
        s.learned_topics[0] = f;
        ++s.learned;
        tell("topic_added", f);
        return 0;
    }
    case Look: if (one_of_us() && is(form(0), Kind::PLACED)) want(Do::LOOK, on, form(0)); return 0;
    case StopLook: if (one_of_us()) want(Do::LOOK, on, 0); return 0;

    case EvaluatePackage: if (somebody()) choose_package(on); return 0;
    case AddScriptPackage:
        if (somebody() && is(form(0), Kind::PACKAGE))
            if (PersonNow *p = person(on)) {
                p->ordered = form(0), p->done = 0;
                choose_package(on);
            }
        return 0;
    case RemoveScriptPackage:
        if (somebody())
            if (PersonNow *p = person(on)) {
                p->ordered = 0;
                choose_package(on);
            }
        return 0;
    case GetIsCurrentPackage: {
        PersonNow *p = person(on);
        if (!p) return 0;
        if (!p->package) choose_package(on);
        return form(0) && p->package == form(0);
    }
    case ResetAI: return 0;
    case SetGhost: if (one_of_us()) set_flag(GHOST, yes(0)); return 0;
    case SetEssential: { // of a kind of people, or of whoever stands there and all of that kind
        const Form kind = is(form(0), Kind::PLACED) ? base_of(form(0)) : form(0);
        for (int i = 0; i < persons_count; ++i)
            if (kind && same(base_of(persons[i].placed), kind)) {
                uint16_t &f = placed_now(persons[i].placed).flags;
                f = uint16_t(yes(1) ? f | UNDYING : f & ~UNDYING);
            }
        return 0;
    }
    case StartCombat:
        if (somebody()) fight(on, form(0));
        return 0;
    case StopCombat:
        if (somebody()) peace(on);
        return 0;
    case IsInCombat: {
        if (on != player) return person(on) && person(on)->enemy != 0;
        for (int i = 1; i < persons_count; ++i)
            if (persons[i].enemy == player && !(placed_now(persons[i].placed).flags & DEAD)) return 1;
        return 0;
    }
    case GetCombatTarget: return person(on) ? float(person(on)->enemy) : 0;
    case SetAlert: if (one_of_us()) set_flag(ALERT, yes(0)); return 0;
    case GetOwnerLastTarget: { // in the script of an item: of who holds it, who is the other one in all that an item hears
        const PersonNow *p = person(r.instance != NO_INSTANCE && is(t<Instance>(INSTANCES)[r.instance].owner, Kind::ITEM) ? r.other : on);
        if (!p) return 0;
        return p->struck ? p->struck : p->enemy;
    }
    case GetIsAlerted: return on && is(on, Kind::PLACED) && (placed_now(on).flags & ALERT || (person(on) && person(on)->enemy));
    case GetShouldAttack: return likes(on, form(0) ? form(0) : player, ENEMY);
    case GetDetected:
        if (flag(DEAD) != 0 || !person(on)) return 0;
        if (form(0) == player && person(on) && person(on)->knows) return person(on)->knows == KNOWS;
        [[fallthrough]]; // whom it does not matter to is not asked
    case GetLineOfSight: return person(on) && apart(on, form(0)) < 2000;
    case SetEnemy:
    case SetAlly: {
        if (!is(form(0), Kind::FACTION) || !is(form(1), Kind::FACTION)) return 0;
        const auto attitude = [&](bool milder) { return function == SetEnemy ? milder ? NEUTRAL : ENEMY : milder ? FRIEND : ALLY; };
        const Attitude both[] = {attitude(yes(2)), attitude(yes(3))};
        for (int i = 0; i < 2; ++i) {
            const Form x = form(i), y = form(1 - i);
            int k = 0;
            while (k < s.relations && !(s.relation[k].a == x && s.relation[k].b == y)) ++k;
            if (k == CHANGES) {
                full(0, FULL_CHANGES);
                continue;
            }
            s.relation[k] = {x, y, both[i], 0};
            if (k == s.relations) ++s.relations;
        }
        return 0;
    }
    case GetDisposition: return !person(on) || !is(form(0), Kind::PLACED) || likes(on, form(0), ENEMY) ? 0.0f : 50.0f;
    case GetSitting: return person(on) && person(on)->seat ? 3.0f : 0.0f;
    case IsCurrentFurnitureRef: return person(on) && person(on)->seat && (person(on)->seat == form(0) || (is(form(0), Kind::LIST) && in_list(file, form(0), person(on)->seat)));
    case GetFurnitureMarkerID: return 0;
    case IsSneaking: return whoever == player && me.sneaks;
    case IsWeaponOut: return on == player ? float(me.armed) : float(person(on) && person(on)->enemy && weapon(wields(on))->kind > WEAPON_HANDS);
    case GetWeaponAnimType: return person(on) ? float(weapon(wields(on))->kind) : 0;

    case PlayIdle: if (somebody() && is(form(0), Kind::IDLE)) want(Do::ACT, on, form(0)); return 0;
    case PlayGroup: if (somebody()) want(Do::ACT, on, 0, number(0)); return 0;
    case ShowMessage: {
        const float values[2] = {number(1), number(2)};
        show_message(form(0), r.instance, values, n - 1);
        return 0;
    }
    case GetButtonPressed: {
        if (s.pressed < 0 || s.pressed_owner != r.instance) return -1;
        const int button = s.pressed;
        s.pressed = -1;
        return float(button);
    }
    case MenuMode: return n && whole(0) ? s.menu == whole(0) || (whole(0) == TALK_MENU && s.talk.who) : halted();
    case ApplyImageSpaceModifier: {
        const Form f = form(0);
        if (!is(f, Kind::FADE)) return 0;
        int i = 0;
        while (i < s.fades && s.fade[i].fade != f) ++i;
        if (i == FADES_AT_ONCE) {
            ++faults;
            return 0;
        }
        if (i == s.fades) ++s.fades;
        s.fade[i] = {f, 0, 0};
        tell("image_modifier_applied", f);
        want(Do::FADE, 0, f);
        return 0;
    }
    case RemoveImageSpaceModifier:
        for (int i = 0; i < s.fades; ++i)
            if (s.fade[i].fade == form(0)) {
                s.fade[i--] = s.fade[--s.fades];
                tell("image_modifier_removed", form(0), 0);
                want(Do::FADE_OFF, 0, form(0));
            }
        return 0;
    case IsImageSpaceActive:
        for (int i = 0; i < s.fades; ++i)
            if (s.fade[i].fade == form(0)) return 1;
        return 0;
    case PlaySound: if (is(form(0), Kind::SOUND)) want(Do::SOUND, 0, form(0)); return 0;
    case PlaySound3D: if (is(on, Kind::PLACED) && is(form(0), Kind::SOUND)) want(Do::SOUND, on, form(0)); return 0;
    case GetCurrentTime: {
        const Form hour = t<Form>(KNOWN)[HOUR];
        return is(hour, Kind::GLOBAL) ? globals[index(hour)] : 12;
    }
    case SetGlobalTimeMultiplier: if (number(0) > 0) s.time_speed = fminf(number(0), 100); return 0; // more and a step has more ticks than the clock holds
    case ShowMap: on = form(0); if (is(on, Kind::PLACED)) set_flag(OPEN, true); return 0;
    case GetMapMarkerVisible: return flag(OPEN);
    case GetPlayerTeammate: return flag(MATE);
    case SetPlayerTeammate: if (one_of_us() && on != player) set_flag(MATE, yes(0)); return 0;
    case GetReputation: return !is(form(0), Kind::REPUTATION) ? 0 : whole(1) == 0 || whole(1) == 1 ? float(fame(form(0), whole(1))) / 10 : 0;
    case SetReputation:
    case AddReputation:
    case RemoveReputation: {
        if (!is(form(0), Kind::REPUTATION)) return 0;
        static const uint8_t deeds[6] = {0, 1, 2, 4, 7, 12};
        const int axis = whole(1), size = whole(2), most = index(form(0)) * 10;
        if (axis < 0 || axis > 1) { // as in the game: the script goes no further
            r.stopped = true;
            return 0;
        }
        if (function == SetReputation) set_rank(form(0), Form(1 + axis), to_whole(fmaxf(-3000.0f, fminf(number(2), 3000.0f)) * 10));
        else if (size < 1 || size > 5) return 0;
        else if (const int was = fame(form(0), axis); function == AddReputation) set_rank(form(0), Form(1 + axis), was + deeds[size] * 10 < most ? was + deeds[size] * 10 : most);
        else set_rank(form(0), Form(1 + axis), was > deeds[size] * 10 ? was - deeds[size] * 10 : 0);
        return 0;
    }
    case GetReputationThreshold: { // mixed, good, bad: by the levels of the good, then of the bad
        static const uint8_t grid[4][4][3] = {{{1, 1, 1}, {0, 0, 4}, {0, 0, 5}, {0, 0, 6}}, {{0, 4, 0}, {3, 0, 0}, {0, 0, 2}, {0, 0, 3}},
                                              {{0, 5, 0}, {0, 2, 0}, {4, 0, 0}, {2, 0, 0}}, {{0, 6, 0}, {0, 3, 0}, {2, 0, 0}, {5, 0, 0}}};
        if (!is(form(0), Kind::REPUTATION) || whole(1) < 0 || whole(1) > 2) return 0;
        const int most = index(form(0));
        const auto step = [&](int axis) { // from 15, 50 and 100 percent on
            const int x = fame(form(0), axis) * 10;
            return most ? (x >= 15 * most) + (x >= 50 * most) + (x >= 100 * most) : 0;
        };
        return grid[step(1)][step(0)][whole(1)];
    }
    case Abs: return fabsf(number(0));
    case SetQuestDelay: if (is(form(0), Kind::QUEST)) quest_now(form(0)).delay = number(1) > 0 ? number(1) : 5; return 0;
    case PlayerInRegion:
    case IsPlayerInRegion: return in_region(form(0));
    default: // known by name, without anything to do here, or not even that: then its name is the first argument
        tell("lacks", function, function == Unknown ? whole(0) : 0);
        return 0;
    }
}

} // namespace story
