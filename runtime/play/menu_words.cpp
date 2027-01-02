// Texts put together for the menus, and texts of the story made ready to be shown.
#include "menu_inner.h"

#include <math.h>
#include <string.h>

namespace menu {

void Words::add(char c) {
    if (n + 1 >= size) {
        cut = true;
        return;
    }
    to[n++] = c;
    to[n] = 0;
}
void Words::add(const char *text) {
    while (*text) add(*text++);
}
void Words::number(float v, int decimals) {
    if (!(v > -1e9f && v < 1e9f)) return add('?');
    if (v < 0) add('-'), v = -v;
    int32_t scale = 1;
    for (int i = 0; i < decimals && i < 3; ++i) scale *= 10;
    if (v >= 2e9f / float(scale)) scale = 1;
    const int32_t all = int32_t(v * float(scale) + 0.5f);
    char digits[12];
    int count = 0;
    for (int32_t rest = all / scale; rest || !count; rest /= 10) digits[count++] = char('0' + rest % 10);
    while (count) add(digits[--count]);
    if (scale == 1) return;
    add('.');
    for (int32_t part = all % scale, by = scale / 10; by; by /= 10) add(char('0' + part / by % 10));
}

// What does what while walking. The names stand in the story's texts as &sUActnName; or &-sUActnName;. Must agree with play.
// "Use" is to use what is in the hand. What is missing here is not in this game: carrying things. Walking slowly is R3's (37.3).
static const struct { const char *name, *button; } CONTROLS[] = {
    {"sUActnForward", "the left stick"}, {"sUActnBack", "the left stick"}, {"sUActnSldleft", "the left stick"}, {"sUActnSldright", "the left stick"},
    {"sUActnJump", "TRIANGLE"}, {"sUActnCrouch", "L3"}, {"sUActnUse", "R1"}, {"sUActnActivate", "CROSS"}, {"sUActnBlock", "L1"},
    {"sUActnTogglePOV", "R2"}, {"sUActnMenumode", "SELECT"}, {"sXBABtn", "CROSS"}, {"sXBXBtn", "SQUARE"}, {"sXBLStick", "the left stick"},
};

// The end of a control's name that begins at `t`; null: none does. `button`: what it is here, null: nothing.
static const char *control(const char *t, const char *&button) {
    if (*t != '&') return nullptr;
    const char *name = t + 1 + (t[1] == '-'), *end = name;
    while (*end && *end != ';' && *end != ' ' && end - name < 32) ++end;
    if (*end != ';' || name[0] != 's') return nullptr;
    button = nullptr;
    for (const auto &c : CONTROLS)
        if (strlen(c.name) == size_t(end - name) && !memcmp(c.name, name, size_t(end - name))) button = c.button;
    return end;
}

bool can_be_done(const char *t) {
    const char *button;
    if (!*t) return false;
    for (; *t; ++t)
        if (control(t, button) && !button) return false;
    return true;
}

void expand(Words &w, const char *t, const float *values, int count) {
    int used = 0;
    const char *last = nullptr; // several names in a row for one and the same stick
    for (; *t; ++t) {
        if (*t == '\r') continue;
        const char *button;
        if (const char *end = control(t, button)) {
            if (!button) button = "(no button)";
            if (button != last) w.add(button);
            last = button;
            t = end;
            continue;
        }
        last = nullptr;
        if ((*t == 'm' || *t == 'M') && !strncmp(t + 1, "ouse", 4)) { // written for a PC
            w.add(*t == 'M' ? "Right stick" : "right stick");
            t += 4;
            continue;
        }
        if (*t == '%') {
            const char *e = t + 1;
            int decimals = 0;
            while (*e >= '0' && *e <= '9') ++e;
            if (*e == '.')
                for (++e; *e >= '0' && *e <= '9'; ++e) decimals = *e - '0';
            if (*e == '%' && e == t + 1) {
                w.add('%');
                t = e;
                continue;
            }
            if ((*e == 'f' || *e == 'g' || *e == 'd' || *e == 'i') && used < count) {
                w.number(values[used++], decimals);
                t = e;
                continue;
            }
        }
        w.add(*t);
    }
}

const char *use_here(int value) {
    switch (value) {
    case story::STRENGTH: return "Harder blows, a steadier hand with heavy weapons, and more that you can carry and still run.";
    case story::PERCEPTION: return "Energy weapons, explosives, locks and some conversations.";
    case story::ENDURANCE: return "Health, fighting unarmed, survival and some conversations.";
    case story::CHARISMA: return "Prices, speech and some conversations.";
    case story::INTELLIGENCE: return "Skill points at each new level, medicine, repair and science.";
    case story::AGILITY: return "How quickly you reload and draw, and how well you handle guns and sneak. Action points are used for aimed fire.";
    case story::LUCK: return "Critical hits, and a little of every skill.";
    case story::BARTER: return "Better prices, and some conversations.";
    case story::EXPLOSIVES: return "Thrown weapons and mines, how accurately you use them, and some conversations.";
    case story::LOCKPICK: return "Which locks you can pick, and how easily.";
    case story::MEDICINE: return "How much medicine heals you, and some conversations.";
    case story::REPAIR: return "Things you can make, and some conversations. Items wear out and can be repaired.";
    case story::SCIENCE: return "Hacking terminals, and some conversations.";
    case story::SNEAK: return "How close you can get before anyone notices you.";
    case story::SPEECH: return "What you can talk people into.";
    case story::SURVIVAL: return "How much food heals you, and things you can make.";
    default: return value > story::BARTER && value <= story::SKILL_LAST ? "How hard you hit with these weapons, and how well you aim." : "";
    }
}
static const char *effect_part(const Story &s, uint16_t value) {
    switch (value) {
    case story::CARRY_WEIGHT: return "carry weight";
    case story::CRITICAL: return "critical chance";
    case story::RESISTANCE: return "damage resistance";
    default: return value_name(s, value);
    }
}
static const char *odd_part(uint8_t point) {
    switch (point) {
    case story::POINT_DAMAGE: return "damage";
    case story::POINT_CRITICAL: return "critical chance";
    case story::POINT_LIMB: return "harm to limbs";
    case story::POINT_EXPERIENCE: return "experience";
    case story::POINT_POINTS: return "skill points";
    case story::POINT_SPREAD: return "accuracy";
    case story::POINT_RELOAD: return "reload speed";
    case story::POINT_DRAW: return "draw speed";
    case story::POINT_RATE: return "fire rate";
    case story::POINT_SEE_HEALTH: return "enemy health and armor";
    case story::POINT_LIGHT_ITEM: return "weight of light items";
    case story::POINT_THRESHOLD: return "damage threshold";
    case story::POINT_THRESHOLD_ATK: return "armor ignored";
    case story::POINT_THROW: return "throwing";
    case story::POINT_ITEM_DMG: return "weapon wear";
    default: return nullptr;
    }
}
const char *use_here(const Story &s, story::Form perk) {
    const uint32_t id = s.is(perk, Kind::PERK) ? s.forms[perk].id : 0;
    if (id == 0x00165180 || id == 0x00031de3 || id == 0x00031daa) return "This has no effect in this version.";
    const auto has_odd = [&](uint8_t point) {
        for (uint32_t i = 0; i < count_of(s, story::ODDS); ++i) {
            const story::Odd &o = rows_of<story::Odd>(s, story::ODDS)[i];
            if (o.perk == perk && o.point == point) return true;
        }
        return false;
    };
    switch (s.use_of(perk)) {
    case Story::Use::NONE:
        if (has_odd(44)) return "Radiation is not in this version.";
        return "This has no effect in this version.";
    case Story::Use::PART: {
        static char buf[160];
        const char *parts[6];
        int n = 0;
        bool more = false;
        const auto add = [&](const char *name) {
            if (!name || !*name || *name == '(') return;
            for (int i = 0; i < n; ++i)
                if (!strcmp(parts[i], name)) return;
            if (n < 6) parts[n++] = name;
            else more = true;
        };
        const story::Perk &p = rows_of<story::Perk>(s, story::PERKS)[s.index(perk)];
        if (p.asked) add("conversations");
        if (p.quest) add("its quest effect");
        for (int i = 0; i < p.effects; ++i) {
            const story::Effect &e = rows_of<story::Effect>(s, story::EFFECTS)[p.first_effect + i];
            if (e.value != story::ACTION_POINTS) add(effect_part(s, e.value));
        }
        for (uint32_t i = 0; i < count_of(s, story::ODDS); ++i) {
            const story::Odd &o = rows_of<story::Odd>(s, story::ODDS)[i];
            if (o.perk == perk) add(odd_part(o.point));
        }
        if (!n) return "Only part of this works in this version.";
        Words w(buf, sizeof buf);
        w.add("Only this part works: ");
        for (int i = 0; i < n; ++i) {
            if (i) w.add(i + 1 == n && !more ? " and " : ", ");
            w.add(parts[i]);
        }
        if (more) w.add(" and more.");
        else if (has_odd(11)) w.add(" (no skill books).");
        else if (has_odd(57)) w.add(" (no spent casings).");
        else w.add(".");
        return buf;
    }
    default: return "";
    }
}
// The same in our words where the original promises what is not here: nullptr if it stays. By the number of its form.
const char *our_text(const Story &s, story::Form message) {
    if (s.forms[message].id != 0x0011e661) return nullptr; // a harder way to play
    return "A harder way to play: medicine heals you slowly instead of at once, and ammunition has weight.\n\nNothing else changes in this version. You cannot change your mind later. Do you want to play this way?";
}
void money_text(Words &w, const Story &s, int n) {
    // "18 caps": the last word of its name.
    const char *name = s.name_of(rows_of<Form>(s, story::KNOWN)[story::MONEY]), *last = name;
    for (const char *c = name; *c; ++c)
        if (*c == ' ' && c[1]) last = c + 1;
    w.number(float(n)), w.add(' ');
    char end = 0;
    for (const char *c = last; *c; ++c) end = *c, w.add(*c >= 'A' && *c <= 'Z' ? char(*c + 32) : *c);
    if (n != 1 && end && end != 's') w.add('s');
}
void weight_text(Words &w, float v) {
    if (v <= 0) return w.add("none");
    w.number(v, v < 0.095f ? 2 : 1);
}
// What a weapon is loaded with: what the player has for it, else the first that it takes.
Form ammo_of(const Story &s, story::Form weapon) {
    if (const Form has = s.rounds_of(player_of(s), weapon)) return has;
    const Form f = s.item(weapon)->ammo;
    if (!s.is(f, Kind::LIST)) return f;
    const story::ListEntry &l = rows_of<story::ListEntry>(s, story::LISTS)[s.index(f)];
    for (int i = 0; i < l.count; ++i)
        if (const Form one = rows_of<Form>(s, story::LINKS)[l.first + i]; s.is(one, Kind::ITEM)) return one;
    return 0;
}

// Four crouch detection states (24.10, Hud::sneak: 1..4).
const char *sneak_word(int sneak) {
    static const char *const WORDS[] = {"Hidden", "Detected", "Caution", "Danger"};
    return WORDS[sneak >= 1 && sneak <= 4 ? sneak - 1 : 0];
}

// 37.3: what the short line says of R3.
const char *walks_word(int walks) {
    static const char *const WORDS[] = {"", "Walking", "Running"};
    return WORDS[walks == 1 || walks == 2 ? walks : 0];
}

// 37.2, 37.3: who is told of the buttons is told of the cross under L1 and of R3. A page of the story that lists its buttons (eight names
// or more, so not a message that names a few in passing) ends with two lines of ours. The words are ours; the story keeps its own.
void buttons_more(Words &w, const char *text, const char *aim_name) {
    const char *button;
    int names = 0;
    for (; *text; ++text)
        if (const char *end = control(text, button)) ++names, text = end;
    if (names < 8) return;
    w.add("\r\n\r\nR3: run, or walk. Hold L1 with a gun out: the d-pad aims.");
    if (aim_name && *aim_name) {
        w.add(" L2: ");
        w.add(aim_name);
        w.add(", time stops, choose where to shoot.");
    }
}

const char *told_word(int told) {
    switch (told) {
    case TOLD_NOT_WITH_THIS: return "You cannot aim at a part with this weapon.";
    case TOLD_LOADING: return "Your weapon is not loaded yet.";
    case TOLD_EMPTY: return "Your weapon is empty.";
    case TOLD_NO_POINTS: return "Too few action points.";
    case TOLD_NOBODY: return "No enemy is in view.";
    case TOLD_SHUT: return "Your target is hidden now, so the shot was not fired.";
    case TOLD_FAR: return "Too far away now: you did not strike.";
    case TOLD_WORN: return "Your weapon is worn and does less damage. You can mend it with another of its kind.";
    case TOLD_USELESS: return "Your weapon is broken. You can mend it with another of its kind.";
    case TOLD_NO_REST: return "You cannot rest now.";
    case TOLD_NO_REST_AIR: return "You cannot rest in the air.";
    case TOLD_NO_REST_FLIES: return "You cannot rest now: something still moves.";
    case TOLD_NO_REST_ENEMY: return "You cannot rest: an enemy is near.";
    case TOLD_NO_REST_BED: return "You cannot sleep here: this bed belongs to somebody else.";
    case TOLD_MINE: return "A mine is put down in front and waits; it cannot be aimed.";
    case TOLD_NO_WAY_OUT: return "CIRCLE cannot leave: choose with CROSS.";
    case TOLD_NO_PLACES: return "Left and right bring the weapons that you choose in your bag, with R2.";
    case TOLD_NO_AID: return "Up takes what you choose in your bag, with R2.";
    case TOLD_NONE_LEFT: return "None of it is left.";
    case TOLD_LAST_ONE: return "A task may ask for the last one. You can still use it in your bag.";
    case TOLD_NONE_USABLE: return "None of the weapons that you chose can be used now.";
    case TOLD_TOO_MANY: return "Too much works in you already. Wait a little.";
    case TOLD_MUCH: return "Too many items are lying here; the least valuable has disappeared.";
    case TOLD_LOCKED_OUT: return "This terminal is locked out.";
    case TOLD_THIN: return "What you wear is worn out: it protects you less.";
    case TOLD_OTHER: return "You hold another weapon now.";
    case TOLD_BORDER: return "The way ends here.";
    case TOLD_OFF_DISC: return "That place is not on this disc.";
    case TOLD_FULL: return "You cannot carry any more.";
    case TOLD_BROKEN: return "Your head is hurt badly: you notice less and aim worse.";
    case TOLD_BROKEN + 1: return "Your ribs are broken: every hit throws you off.";
    case TOLD_BROKEN + 2: return "Your left arm is broken: you aim worse.";
    case TOLD_BROKEN + 3: return "Your right arm is broken: you aim and strike worse.";
    case TOLD_BROKEN + 4: return "Your left leg is broken: you are slower.";
    case TOLD_BROKEN + 5: return "Your right leg is broken: you are slower.";
    case TOLD_LAST: return "Something in you is broken.";
    default: return "You have no book yet. You will be given one.";
    }
}

const char *limb_name(int value) {
    static const char *const names[] = {"Head", "Body", "Left arm", "Right arm", "Left leg", "Right leg", "Inside"};
    return names[value - story::LIMB_FIRST];
}
const char *limb_does(int value, bool armed) {
    switch (value - story::LIMB_FIRST) {
    case 0: return "Breaks: aims worse";
    case 1: return "Breaks: hits stagger it";
    case 2:
    case 3: return armed ? "Breaks: drops the weapon" : "Breaks: weaker blows";
    case 4:
    case 5: return "Breaks: slower";
    default: return nullptr;
    }
}

static const story::ValueEntry *entry_of(const Story &s, int value) {
    const auto *v = rows_of<story::ValueEntry>(s, story::VALUES);
    for (uint32_t i = 0; i < count_of(s, story::VALUES); ++i)
        if (v[i].value == value) return v + i;
    return nullptr;
}
const char *value_name(const Story &s, int value, bool brief) {
    const story::ValueEntry *v = entry_of(s, value);
    return !v ? "(no name)" : story::text(s.file, brief ? v->short_name : v->name);
}
const char *value_text(const Story &s, int value) {
    const story::ValueEntry *v = entry_of(s, value);
    return v ? story::text(s.file, v->text) : "";
}

} // namespace menu

story::Form menus_splint(const story::Story &all, int limb) {
    const story::State &s = *all.state;
    const story::Form me = menu::player_of(all);
    float lost = 0;
    for (int v = story::LIMB_FIRST; v <= story::LIMB_LAST; ++v)
        if (!limb || v == limb) lost = fmaxf(lost, 100 - all.value(me, v));
    story::Form best = 0;
    float most = 0;
    for (int i = 0; lost > 0 && i < s.held; ++i) {
        const story::Item *it = s.item[i].who == me && s.item[i].count ? all.item(s.item[i].item) : nullptr;
        const float mends = it && it->type == story::ITEM_AID && all.has_room(s.item[i].item) ? all.mends(s.item[i].item, limb != 0) : 0;
        // What mends all of them well is not for one, as long as there is something else.
        const float good = limb && mends > 0 && all.mends(s.item[i].item, false) >= 50 ? 0.1f : fminf(mends, lost);
        if (good > most) most = good, best = s.item[i].item;
    }
    return best;
}
// The last of what a recipe takes that everybody can make: a task may ask for it, so it is eaten from the book only.
static bool to_make_something(const story::Story &all, story::Form item, int has) {
    const story::Recipe *r = story::table<story::Recipe>(all.file, story::RECIPES);
    const uint16_t *pair = story::table<uint16_t>(all.file, story::LINKS);
    for (uint32_t i = 0; i < story::count(all.file, story::RECIPES); ++i)
        for (int k = 0; !r[i].level && k < r[i].takes; ++k)
            if (pair[r[i].first + 2 * k] == item && has <= pair[r[i].first + 2 * k + 1]) return true;
    return false;
}
story::Form menus_cure(const story::Story &all) {
    const story::State &s = *all.state;
    const story::Form me = menu::player_of(all);
    const float lost = all.health_most(me) - all.value(me, story::HEALTH) - all.still_heals(); // nobody takes two where one heals all of it in a moment
    const float *set = story::table<float>(all.file, story::SETTINGS);
    const double med_pot = set[story::MEDICINE_BASE] + double(set[story::MEDICINE_TIMES]) * all.value(me, story::MEDICINE) / 100.0;
    const double food_pot = set[story::FOOD_BASE] + double(set[story::FOOD_TIMES]) * all.value(me, story::SURVIVAL) / 100.0;
    const story::Dose *doses = story::table<story::Dose>(all.file, story::DOSES);
    story::Form best = 0;
    float most = 0;
    for (int i = 0; i < s.held; ++i) {
        if (s.item[i].who != me || !s.item[i].count) continue;
        const story::Form f = s.item[i].item;
        const story::Item *it = all.item(f);
        if (!it || it->type != story::ITEM_AID || !it->doses) continue;
        const uint32_t first = it->first_dose, end = first + it->doses;
        bool has_health = false;
        for (uint32_t d_i = first; d_i < end; ++d_i) {
            if (doses[d_i].value == story::HEALTH && !(doses[d_i].how & (story::DOSE_LENT | story::DOSE_COUNTS))) {
                has_health = true;
                break;
            }
        }
        if (!has_health) continue;
        float heals = 0;
        if (it->doses > story::Story::GIVES_MOST) {
            heals = all.heals(f);
        } else {
            double pot = 1.0;
            if (it->aid & story::AID_MEDICINE) pot *= med_pot;
            if (it->aid & story::AID_FOOD) pot *= food_pot;
            for (uint32_t d_i = end; d_i > first;) {
                const story::Dose &d = doses[--d_i];
                if (d.value != story::HEALTH || (d.how & (story::DOSE_LENT | story::DOSE_COUNTS))) continue;
                const double n = d.how & story::DOSE_FIXED ? double(d.amount) : floor(d.amount * pot + 1e-9);
                const float amount = float(d.how & story::DOSE_TAKES ? -n : n);
                if (amount != 0 && all.holds_dose(d_i)) heals += d.seconds ? amount * float(d.seconds) : amount;
            }
        }
        if (heals <= 0) continue;
        const float good = heals <= lost + 10 ? heals : lost - heals * 0.5f;
        if (good > most && all.has_room(f) && !to_make_something(all, f, s.item[i].count)) most = good, best = f;
    }
    return best;
}
bool menus_wounded(const story::Story &s) {
    const story::Form me = menu::player_of(s);
    return s.value(me, story::HEALTH) * 4 < s.health_most(me) * 3;
}
static bool limb_below(const story::Story &s, float condition) {
    for (int v = story::LIMB_FIRST; v <= story::LIMB_LAST; ++v)
        if (s.value(menu::player_of(s), v) < condition) return true;
    return false;
}
Up menus_up(const story::Story &s, story::Form aid) {
    const story::Form me = menu::player_of(s);
    const int has = s.count_of(me, aid);
    if (has < 1) return Up::NONE_LEFT;
    // What heals is not wasted on somebody who is well, or will be; and what only mends limbs not on whole ones.
    if (s.heals(aid) > 0 ? s.health_most(me) - s.value(me, story::HEALTH) - s.still_heals() <= 0.01f : s.mends(aid, false) > 0 && !limb_below(s, 100)) return Up::WELL;
    if (to_make_something(s, aid, has)) return Up::LAST;
    return s.has_room(aid) ? Up::TAKES : Up::TOO_MANY;
}
bool menus_up_shown(const story::Story &s, story::Form aid, bool fights) {
    if (!aid) return false;
    if (s.heals(aid) > 0) return menus_wounded(s);
    if (s.mends(aid, false) > 0) return limb_below(s, 75);
    const auto *doses = menu::rows_of<story::Dose>(s, story::DOSES);
    for (int i = 0; i < s.state->workings; ++i)
        if (s.state->working[i].item == aid && !(doses[s.state->working[i].dose].how & story::DOSE_COUNTS)) return false;
    return fights;
}
