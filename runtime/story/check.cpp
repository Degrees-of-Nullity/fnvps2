// Whether a story file is sound. After this nothing in the engine looks at a number from the file twice.
#include "file.h"
#include <string.h>

namespace story {
namespace {

constexpr uint32_t SIZES[TABLES] = {
    4, 1, 4, 4, sizeof(FormEntry), 2, 4, sizeof(Script), sizeof(Block), sizeof(Instance), sizeof(Quest), sizeof(Stage), sizeof(Goal), sizeof(Target),
    sizeof(Topic), sizeof(Line), sizeof(Response), sizeof(Voiced), sizeof(Person), sizeof(Item), sizeof(Thing), sizeof(Place), sizeof(Placed),
    sizeof(Package), sizeof(Message), sizeof(Button), sizeof(Perk), sizeof(Effect), sizeof(Fade), sizeof(FadeKey), sizeof(ListEntry),
    sizeof(ValueEntry), sizeof(Relation), 4, 2, 2, sizeof(Sight), sizeof(SightPoint), sizeof(Weapon), sizeof(Ammo), sizeof(Recipe), 2,
    sizeof(Dose), sizeof(Odd), sizeof(Manner), sizeof(Throw), sizeof(Habit), sizeof(Wear)};
static_assert(SIZES[TABLES - 1] != 0);

constexpr uint8_t LEAST[] = {
#define F(name, least, most) least,
#include "functions.def"
#undef F
};
constexpr uint8_t MOST[] = {
#define F(name, least, most) most,
#include "functions.def"
#undef F
};

struct Checker {
    const Header *h;
    const char *wrong = nullptr;

    template <class T> const T *t(Table table) const { return story::table<T>(h, table); }
    void no(const char *what) { if (!wrong) wrong = what; }
    void must(bool holds, const char *what) { if (!holds) no(what); }
    bool range(uint32_t first, uint32_t n, Table in) const { return first <= count(h, in) && n <= count(h, in) - first; }
    void form(Form f) { must(f < count(h, FORMS), "a form that is not there"); }
    void form(Form f, Kind k) { must(f == 0 || (f < count(h, FORMS) && t<FormEntry>(FORMS)[f].kind == uint8_t(k)), "a form of the wrong kind"); }
    void own(Form f, Kind k, uint32_t i) {
        must(f && f < count(h, FORMS) && t<FormEntry>(FORMS)[f].kind == uint8_t(k) && t<FormEntry>(FORMS)[f].index == i, "a form and its entry do not agree");
    }
    void words(Text x) { must(x < count(h, TEXTS), "a text that is not there"); }
    void links(uint32_t first, uint32_t n) {
        if (!range(first, n, LINKS)) return no("links outside");
        for (uint32_t i = 0; i < n; ++i) form(t<Form>(LINKS)[first + i]);
    }
    void pairs(uint32_t first, uint32_t n) { // a form and a number
        if (!range(first, 2 * n, LINKS)) return no("links outside");
        for (uint32_t i = 0; i < n; ++i) form(t<Form>(LINKS)[first + 2 * i]);
    }
    void region(uint32_t at) {
        const uint16_t *p = t<uint16_t>(LINKS);
        if (!range(at, 2, LINKS)) return no("a region outside");
        form(p[at], Kind::WORLD);
        for (uint32_t rings = p[at + 1], i = at + 2; rings; --rings, i += 1 + 4 * uint32_t(p[i]))
            if (!range(i, 1, LINKS) || !range(i, 1 + 4 * uint32_t(p[i]), LINKS)) return no("a region outside");
    }
    void instance(uint16_t i) { must(i == NO_INSTANCE || i < count(h, INSTANCES), "an instance that is not there"); }

    // The depth of the stack after the instruction at `at`; `own`: how many variables the script has.
    int step(uint32_t at, int depth, uint32_t own) {
        const uint32_t w = t<uint32_t>(CODE)[at];
        const int32_t a = int32_t(w) >> 8;
        int takes = 0, gives = 0;
        switch (Op(w & 255)) {
        case OP_END: break;
        case OP_NUMBER: must(a >= 0 && uint32_t(a) < count(h, NUMBERS), "a number that is not there"); gives = 1; break;
        case OP_INT: case OP_SELF: case OP_TARGET: gives = 1; break;
        case OP_GET: must(a >= 0 && uint32_t(a) < h->variables, "a variable that is not there"); gives = 1; break;
        case OP_SET: must(a >= 0 && uint32_t(a) < h->variables, "a variable that is not there"); takes = 1; break;
        case OP_GET_OWN: must(a >= 0 && uint32_t(a) < own, "a variable of its own that is not there"); gives = 1; break;
        case OP_SET_OWN: must(a >= 0 && uint32_t(a) < own, "a variable of its own that is not there"); takes = 1; break;
        case OP_GET_GLOBAL: must(a >= 0 && uint32_t(a) < count(h, GLOBALS), "a global that is not there"); gives = 1; break;
        case OP_SET_GLOBAL: must(a >= 0 && uint32_t(a) < count(h, GLOBALS), "a global that is not there"); takes = 1; break;
        case OP_GET_OF: must(a >= 0, "a variable below 0"); takes = 1; gives = 1; break;
        case OP_SET_OF: must(a >= 0, "a variable below 0"); takes = 2; break;
        case OP_WHOLE: case OP_NEG: case OP_NOT: takes = 1; gives = 1; break;
        case OP_ADD: case OP_SUB: case OP_MUL: case OP_DIV: case OP_MOD: case OP_EQ: case OP_NE: case OP_LT: case OP_LE: case OP_GT: case OP_GE:
        case OP_AND: case OP_OR: takes = 2; gives = 1; break;
        case OP_JUMP: break;
        case OP_JUMP_IF_NOT: case OP_POP: takes = 1; break;
        case OP_CALL: {
            const int f = a & 0xffff, n = a >> 16 & 15;
            if (f >= int(sizeof LEAST)) no("a function that is not there");
            else must(n >= LEAST[f] && n <= MOST[f], "a call with too few or too many arguments");
            takes = n + (a >> 23 & 1);
            gives = 1;
            break;
        }
        default: no("an operation that is not there");
        }
        must(depth >= takes, "a stack taken from when empty");
        must(depth - takes + gives <= STACK, "a stack that is too deep");
        return depth - takes + gives;
    }

    // A piece of code from here to its OP_END. Jumps go only on, and only with an empty stack, to where it is empty as well: so every
    // way through takes at most as many steps as there are words. At the end a value may be waiting: who jumps there brings none, which is 0.
    void code(Code from, uint32_t own = 0) {
        if (!from || wrong) return;
        const uint32_t all = count(h, CODE);
        const uint32_t *c = t<uint32_t>(CODE);
        uint32_t end = from;
        while (end < all && (c[end] & 255) != OP_END) ++end;
        if (end >= all) return no("code without an end");
        int depth = 0;
        for (uint32_t at = from; at < end && !wrong; ++at) {
            depth = step(at, depth, own);
            const uint32_t op = c[at] & 255;
            if (op != OP_JUMP && op != OP_JUMP_IF_NOT) continue;
            const uint32_t to = uint32_t(int32_t(c[at]) >> 8);
            if (depth || to <= at || to > end) return no("a jump to a wrong place");
            int there = 0;
            for (uint32_t k = at + 1; k < to && !wrong; ++k) there = step(k, there, own);
            must(there == 0 || to == end, "a jump into the middle");
        }
        must(depth <= 1, "values left over");
    }

    void all();
};

void Checker::all() {
    if (count(h, TEXTS) == 0 || count(h, CODE) == 0 || count(h, FORMS) == 0 || count(h, LETTERS) == 0) return no("empty tables");
    if (count(h, FORMS) > 0xffff || count(h, INSTANCES) >= 0xffff || count(h, LINES) > 0xffff) return no("too many entries");
    if (count(h, SETTINGS) != SETTINGS_COUNT || count(h, KNOWN) != KNOWNS) return no("settings of another version");
    must(t<uint8_t>(LETTERS)[count(h, LETTERS) - 1] == 0, "a text without an end");
    for (uint32_t i = 0; i < count(h, TEXTS); ++i) must(t<uint32_t>(TEXTS)[i] < count(h, LETTERS), "a text outside");
    must((t<uint32_t>(CODE)[0] & 255) == OP_END, "the empty code is not empty");
    static const Table tables[] = {TABLES, QUESTS, TOPICS, LINES, GLOBALS, ITEMS, PERSONS, THINGS, PLACED, PACKAGES, MESSAGES, PERKS, TABLES, LISTS, PLACES,
                                   TABLES, TABLES, TABLES, TABLES, FADES, TABLES, TABLES, LINKS, TABLES, HABITS};
    static_assert(sizeof tables / sizeof tables[0] == size_t(Kind::KINDS));
    for (uint32_t i = 1; i < count(h, FORMS); ++i) {
        const FormEntry &f = t<FormEntry>(FORMS)[i];
        if (f.kind >= uint8_t(Kind::KINDS)) return no("a kind that is not there");
        const Table in = tables[f.kind];
        must(in == TABLES || f.index < count(h, in), "a form without its entry");
        if (Kind(f.kind) == Kind::RACE || Kind(f.kind) == Kind::NOTE) words(f.index);
        if (Kind(f.kind) == Kind::REGION) region(f.index);
    }
    if (wrong) return;
    uint32_t variables = 0;
    for (uint32_t i = 0; i < count(h, SCRIPTS); ++i) must(range(t<Script>(SCRIPTS)[i].first_block, t<Script>(SCRIPTS)[i].blocks, BLOCKS), "blocks outside");
    for (uint32_t i = 0; i < count(h, INSTANCES); ++i) {
        const Instance &n = t<Instance>(INSTANCES)[i];
        form(n.owner);
        if (n.script >= count(h, SCRIPTS)) return no("a script that is not there");
        must(n.first_variable == variables, "variables that overlap");
        variables += t<Script>(SCRIPTS)[n.script].variables;
    }
    // Behind them lie those of results that have some of their own.
    must(h->variables >= variables && h->variables - variables <= 4096, "a wrong number of variables");
    if (wrong) return;
    for (uint32_t i = 0; i < count(h, SCRIPTS); ++i) {
        const Script &s = t<Script>(SCRIPTS)[i];
        for (int k = 0; k < s.blocks; ++k) {
            const Block &b = t<Block>(BLOCKS)[s.first_block + k];
            must(b.event < EVENTS, "an event that is not there");
            if (b.event != MENU_MODE) form(b.filter);
            code(b.code, s.variables);
        }
    }
    const auto own_of = [&](uint16_t i) -> uint32_t { return i == NO_INSTANCE ? 0 : t<Script>(SCRIPTS)[t<Instance>(INSTANCES)[i].script].variables; };
    for (uint32_t i = 0; i < count(h, QUESTS) && !wrong; ++i) {
        const Quest &q = t<Quest>(QUESTS)[i];
        own(q.form, Kind::QUEST, i);
        words(q.name);
        instance(q.instance);
        if (wrong) return;
        if (!range(q.first_stage, q.stages, STAGES) || !range(q.first_goal, q.goals, GOALS)) return no("stages outside");
        code(q.condition);
        for (int k = 0; k < q.stages; ++k) {
            const Stage &s = t<Stage>(STAGES)[q.first_stage + k];
            must(s.quest == i, "a stage of another quest");
            must(k || !(s.flags & STAGE_CONTINUES), "a stage that continues nothing");
            code(s.condition);
            code(s.result, own_of(q.instance));
            words(s.log);
        }
        for (int k = 0; k < q.goals; ++k) {
            const Goal &g = t<Goal>(GOALS)[q.first_goal + k];
            words(g.text);
            if (!range(g.first_target, g.targets, TARGETS)) return no("targets outside");
            for (int j = 0; j < g.targets; ++j) form(t<Target>(TARGETS)[g.first_target + j].placed, Kind::PLACED), code(t<Target>(TARGETS)[g.first_target + j].condition);
        }
    }
    for (uint32_t i = 0; i < count(h, TOPICS) && !wrong; ++i) {
        const Topic &o = t<Topic>(TOPICS)[i];
        own(o.form, Kind::TOPIC, i);
        words(o.name);
        links(o.first_linked, o.linked);
        if (!range(o.first_line, o.lines, ORDER)) return no("lines outside");
        for (int k = 0; k < o.lines; ++k) must(t<uint16_t>(ORDER)[o.first_line + k] < count(h, LINES), "a line that is not there");
    }
    for (uint32_t i = 0; i < count(h, LINES) && !wrong; ++i) {
        const Line &l = t<Line>(LINES)[i];
        own(l.form, Kind::LINE, i);
        form(l.topic, Kind::TOPIC);
        must(l.topic != 0, "a line without a topic");
        form(l.quest, Kind::QUEST);
        form(l.speaker, Kind::PERSON);
        words(l.prompt);
        links(l.first_link, uint32_t(l.choices) + l.learned + l.follows + l.answers);
        if (!range(l.first_response, l.responses, RESPONSES)) return no("responses outside");
        code(l.condition), code(l.begin), code(l.end);
    }
    for (uint32_t i = 0; i < count(h, RESPONSES) && !wrong; ++i) {
        const Response &r = t<Response>(RESPONSES)[i];
        words(r.text);
        if (!range(r.first_voice, r.voices, VOICED)) return no("voices outside");
        for (int k = 0; k < r.voices; ++k) form(t<Voiced>(VOICED)[r.first_voice + k].voice);
    }
    for (uint32_t i = 0; i < count(h, PERSONS) && !wrong; ++i) {
        const Person &p = t<Person>(PERSONS)[i];
        own(p.form, Kind::PERSON, i);
        words(p.name), form(p.race), form(p.voice);
        links(p.first_package, p.packages), links(p.first_faction, p.factions), pairs(p.first_item, p.items);
    }
    for (uint32_t i = 0; i < count(h, ITEMS) && !wrong; ++i) {
        const Item &p = t<Item>(ITEMS)[i];
        own(p.form, Kind::ITEM, i);
        words(p.name), form(p.ammo), instance(p.instance);
        must(!(p.slots & ~EVERY_PLACE), "a place on the body that is not there");
    }
    // Every weapon has its entry, and they stand in the order of their items: so one is found by halving.
    const auto number = [&](float x) { must(x >= 0 && x < 1e6f, "a weapon that cannot be"); };
    uint32_t weapons = 0;
    for (uint32_t i = 0; i < count(h, ITEMS); ++i) weapons += t<Item>(ITEMS)[i].type == ITEM_WEAPON;
    must(weapons == count(h, WEAPONS), "a weapon without its entry");
    for (uint32_t i = 0; i < count(h, WEAPONS) && !wrong; ++i) {
        const Weapon &w = t<Weapon>(WEAPONS)[i];
        form(w.item, Kind::ITEM);
        if (wrong) return;
        must(w.item && (!i || t<Weapon>(WEAPONS)[i - 1].item < w.item), "weapons out of order");
        if (wrong) return;
        must(t<Item>(ITEMS)[t<FormEntry>(FORMS)[w.item].index].type == ITEM_WEAPON, "a weapon that is none");
        must(w.kind < WEAPON_KINDS && w.resist < 77 && w.pellets, "a weapon that cannot be");
        number(w.chance), number(w.spread), number(w.reload), number(t<Item>(ITEMS)[t<FormEntry>(FORMS)[w.item].index].seconds);
    }
    for (uint32_t i = 0; i < count(h, AMMO) && !wrong; ++i) {
        const Ammo &a = t<Ammo>(AMMO)[i];
        form(a.item, Kind::ITEM);
        must(a.item && (!i || t<Ammo>(AMMO)[i - 1].item < a.item), "rounds out of order");
        const Change all[] = {a.damage, a.threshold, a.resistance, a.spread};
        for (const Change &c : all) must(c.times > -1e6f && c.times < 1e6f && c.plus > -1e6f && c.plus < 1e6f, "rounds that cannot be");
    }
    must(count(h, MANNERS) == count(h, PERSONS), "somebody without a manner");
    for (uint32_t i = 0; i < count(h, MANNERS); ++i) {
        const Manner &m = t<Manner>(MANNERS)[i];
        must(m.guards <= 100 && m.guards_struck <= 100 && m.least <= m.most && m.throws < 2 && m.cover <= 100 && m.hides[0] <= m.hides[1] && m.fires[0] <= m.fires[1], "a manner that cannot be");
    }
    for (uint32_t i = 0; i < count(h, THROWS) && !wrong; ++i) {
        const Throw &w = t<Throw>(THROWS)[i];
        form(w.item, Kind::ITEM);
        must(w.item && (!i || t<Throw>(THROWS)[i - 1].item < w.item), "throws out of order");
        if (wrong) return;
        must(t<Item>(ITEMS)[t<FormEntry>(FORMS)[w.item].index].type == ITEM_WEAPON, "what is thrown is no weapon");
        must(w.way < THROW_WAYS && w.flags < 4 && w.speed && w.sound <= SOUND_SILENT && (w.way == THROW_HITS || w.radius), "a throw that cannot be");
        number(w.falls), number(w.fuse), number(w.jumps);
        must((w.way != THROW_ROLLS && w.way != THROW_JUMPS) || (w.fuse > 0 && w.fuse <= 60), "a throw without an end");
    }
    must(t<float>(SETTINGS)[ARMOUR_WEARS] >= 0 && t<float>(SETTINGS)[ARMOUR_WEARS] <= 1, "armour that wears out as it cannot");
    must(t<float>(SETTINGS)[SACK] >= 0 && t<float>(SETTINGS)[SACK] <= NO_BODY, "a bag that is no part");
    for (uint32_t i = 0; i < count(h, WEARS) && !wrong; ++i) {
        const Wear &w = t<Wear>(WEARS)[i];
        form(w.item, Kind::ITEM);
        must(w.item && (!i || t<Wear>(WEARS)[i - 1].item < w.item), "wear out of order");
        must(w.covers <= (COVERS_HEAD | COVERS_BODY) && w.costs.times >= 0 && w.costs.times < 1e3f && w.costs.plus > -1e3f && w.costs.plus < 1e3f, "wear that cannot be");
    }
    for (uint32_t i = 0; i < count(h, THINGS) && !wrong; ++i) {
        const Thing &p = t<Thing>(THINGS)[i];
        own(p.form, Kind::THING, i);
        words(p.name), pairs(p.first_item, p.items);
    }
    for (uint32_t i = 0; i < count(h, PLACES) && !wrong; ++i) {
        const Place &p = t<Place>(PLACES)[i];
        own(p.form, Kind::PLACE, i);
        words(p.name), form(p.world);
    }
    const auto there = [](float v) { return v > -1e7f && v < 1e7f; }; // what is no number fails this, too
    for (uint32_t i = 0; i < count(h, PLACED) && !wrong; ++i) {
        const Placed &p = t<Placed>(PLACED)[i];
        own(p.form, Kind::PLACED, i);
        const bool factions = p.key < count(h, FORMS) && t<FormEntry>(FORMS)[p.key].kind == uint8_t(Kind::FACTION); // a bed
        form(p.base), form(p.place, Kind::PLACE), form(p.key, p.type == PLACED_PERSON ? Kind::THING : p.type != PLACED_FURNITURE ? Kind::ITEM : factions ? Kind::FACTION : Kind::PERSON), form(p.other, p.type == PLACED_PERSON ? Kind::PLACED : p.type == PLACED_ACTIVATOR ? Kind::MESSAGE : Kind::PLACE), form(p.parent, Kind::PLACED), form(p.link, Kind::PLACED), instance(p.instance);
        if (wrong) return;
        for (int k = 0; k < 3; ++k) must(there(p.at[k]) && there(p.turn[k]) && there(p.half[k]) && there(p.middle[k]) && there(p.yaw) && there(p.size), "a place that is no number");
        // A parent stands before all that follow it: so there are no circles.
        must(!p.parent || t<FormEntry>(FORMS)[p.parent].index < i, "a parent after its child");
        if (p.flags & PLACED_ONE_LOCK) {
            if (!p.link) return no("a lock with one side");
            const Placed &q = t<Placed>(PLACED)[t<FormEntry>(FORMS)[p.link].index];
            constexpr int SAME = PLACED_ONE_LOCK | PLACED_LOCKED;
            must(p.type == PLACED_DOOR && q.type == PLACED_DOOR && q.link == p.form && (p.flags & SAME) == (q.flags & SAME), "a lock with one side");
        }
        if (p.type != PLACED_PERSON || !p.other) continue;
        must(p.other != p.form && t<Placed>(PLACED)[t<FormEntry>(FORMS)[p.other].index].type == PLACED_CONTAINER, "goods that are in no chest");
    }
    for (uint32_t i = 0; i < count(h, PACKAGES) && !wrong; ++i) {
        const Package &p = t<Package>(PACKAGES)[i];
        own(p.form, Kind::PACKAGE, i);
        form(p.topic, Kind::TOPIC), form(p.at), form(p.target);
        code(p.condition), code(p.begin), code(p.end), code(p.change);
    }
    for (uint32_t i = 0; i < count(h, SIGHTS) && !wrong; ++i) {
        const Sight &s = t<Sight>(SIGHTS)[i];
        form(s.package, Kind::PACKAGE);
        must(s.rate && s.points && s.again < 2, "a sight without points");
        must(range(s.first, s.points, SIGHT_POINTS), "points outside");
    }
    for (uint32_t i = 0; i < count(h, MESSAGES) && !wrong; ++i) {
        const Message &m = t<Message>(MESSAGES)[i];
        own(m.form, Kind::MESSAGE, i);
        words(m.title), words(m.text);
        if (!range(m.first_button, m.buttons, BUTTONS)) return no("buttons outside");
    }
    for (uint32_t i = 0; i < count(h, BUTTONS) && !wrong; ++i) words(t<Button>(BUTTONS)[i].text), code(t<Button>(BUTTONS)[i].condition), code(t<Button>(BUTTONS)[i].does), form(t<Button>(BUTTONS)[i].then, Kind::MESSAGE);
    for (uint32_t i = 0; i < count(h, PERKS) && !wrong; ++i) {
        const Perk &p = t<Perk>(PERKS)[i];
        own(p.form, Kind::PERK, i);
        words(p.name), words(p.text), code(p.condition);
        form(p.next, Kind::PERK), form(p.quest, Kind::QUEST);
        must(!p.next || (p.next < count(h, FORMS) && t<FormEntry>(FORMS)[p.next].index > i), "ranks of a perk in a circle");
        must(range(p.first_effect, p.effects, EFFECTS), "effects outside");
    }
    for (uint32_t i = 0; i < count(h, ITEMS) && !wrong; ++i) must(range(t<Item>(ITEMS)[i].first_dose, t<Item>(ITEMS)[i].doses, DOSES), "doses outside");
    for (uint32_t i = 0; i < count(h, DOSES) && !wrong; ++i) {
        const Dose &d = t<Dose>(DOSES)[i];
        code(d.condition);
        must(d.value < 77, "a value that is not there");
        must(d.how & DOSE_COUNTS ? d.how == (DOSE_COUNTS | DOSE_FIXED) && d.seconds : d.how < DOSE_COUNTS && !(d.how & DOSE_LENT && !d.seconds), "a dose that does something unknown");
    }
    for (uint32_t i = 0; i < count(h, ITEMS) && !wrong; ++i) must(t<Item>(ITEMS)[i].habit <= count(h, HABITS), "a habit that is not there");
    for (uint32_t i = 0; i < count(h, HABITS) && !wrong; ++i) {
        const Habit &b = t<Habit>(HABITS)[i];
        own(b.form, Kind::HABIT, i);
        words(b.name);
        if (!range(b.first_dose, b.doses, DOSES)) return no("doses outside");
        for (int k = 0; k < b.doses; ++k) must(t<Dose>(DOSES)[b.first_dose + k].how & DOSE_LENT, "a habit that lends nothing");
    }
    for (uint32_t i = 0; i < count(h, ODDS) && !wrong; ++i) {
        const Odd &o = t<Odd>(ODDS)[i];
        form(o.perk, Kind::PERK), form(o.list, Kind::LIST);
        code(o.mine), code(o.whom);
        must(o.doing >= SETS && o.doing <= TIMES, "a perk does something unknown");
        must(o.number > -1e6f && o.number < 1e6f, "a perk's number is none");
    }
    for (uint32_t i = 0; i < count(h, EFFECTS); ++i) must(t<Effect>(EFFECTS)[i].value < 77, "a value that is not there");
    for (uint32_t i = 0; i < count(h, FADES) && !wrong; ++i) {
        own(t<Fade>(FADES)[i].form, Kind::FADE, i);
        must(range(t<Fade>(FADES)[i].first_key, t<Fade>(FADES)[i].keys, FADE_KEYS), "keys outside");
    }
    for (uint32_t i = 0; i < count(h, LISTS) && !wrong; ++i) links(t<ListEntry>(LISTS)[i].first, t<ListEntry>(LISTS)[i].count);
    for (uint32_t i = 0; i < count(h, VALUES) && !wrong; ++i) {
        const ValueEntry &v = t<ValueEntry>(VALUES)[i];
        must(v.value < 77, "a value that is not there");
        words(v.name), words(v.short_name), words(v.text);
    }
    for (uint32_t i = 0; i < count(h, RELATIONS) && !wrong; ++i) form(t<Relation>(RELATIONS)[i].a), form(t<Relation>(RELATIONS)[i].b);
    for (uint32_t i = 0; i < count(h, RECIPES) && !wrong; ++i) {
        const Recipe &r = t<Recipe>(RECIPES)[i];
        form(r.form), words(r.name), form(r.category), form(r.subcategory), code(r.condition);
        must(r.skill < 77, "a value that is not there");
        pairs(r.first, uint32_t(r.takes) + r.gives);
        for (int k = 0; k < r.takes + r.gives && !wrong; ++k) {
            const uint16_t *p = t<uint16_t>(LINKS) + r.first + 2 * k;
            form(p[0], Kind::ITEM);
            must(p[0] && p[1], "a recipe with nothing");
        }
    }
    for (uint32_t i = 0, last = 0; i < count(h, LOOSE) && !wrong; ++i) {
        const uint16_t k = t<uint16_t>(LOOSE)[i];
        if (k >= count(h, PLACED)) return no("a loose thing that is not there");
        const Placed &p = t<Placed>(PLACED)[k];
        must(p.type == PLACED_ITEM && p.flags & PLACED_LOOSE && p.model == NO_BODY, "a loose thing of the wrong kind");
        const uint32_t id = t<FormEntry>(FORMS)[p.form].id;
        must(id > last, "loose things out of order");
        last = id;
    }
    const Form *known = t<Form>(KNOWN);
    static const Kind kinds[KNOWNS] = {Kind::PLACED, Kind::PERSON, Kind::TOPIC, Kind::TOPIC, Kind::GLOBAL, Kind::GLOBAL, Kind::GLOBAL, Kind::ITEM,
                                       Kind::TOPIC, Kind::TOPIC, Kind::TOPIC, Kind::QUEST, Kind::PLACE, Kind::ITEM, Kind::ITEM};
    for (int i = 0; i < KNOWNS; ++i) form(known[i], kinds[i]);
    if (!wrong && known[FISTS]) must(t<Item>(ITEMS)[t<FormEntry>(FORMS)[known[FISTS]].index].type == ITEM_WEAPON, "fists that are no weapon");
    if (wrong) return;
    must(known[PLAYER] && t<Placed>(PLACED)[t<FormEntry>(FORMS)[known[PLAYER]].index].type == PLACED_PERSON, "no player");
    // The player is the first of all persons.
    for (uint32_t i = 0; !wrong && t<Placed>(PLACED)[i].form != known[PLAYER]; ++i) must(t<Placed>(PLACED)[i].type != PLACED_PERSON, "somebody before the player");
}

} // namespace

const char *check(const Header *h, uint32_t size) {
    if (size < sizeof(Header) || memcmp(h->magic, "STRY", 4)) return "no story file";
    if (h->version != 18) return "a story file of another version";
    if (h->bytes != size) return "a story file cut short";
    if (h->variables > 0x10000) return "too many variables";
    for (int i = 0; i < TABLES; ++i) {
        const auto &p = h->table[i];
        if (p.offset % 4 || p.offset < sizeof(Header) || p.offset > size || p.count > (size - p.offset) / SIZES[i]) return "a table outside of the file";
    }
    Checker c{h};
    c.all();
    return c.wrong;
}

} // namespace story
