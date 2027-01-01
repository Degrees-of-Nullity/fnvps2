#include "story.h"
#include <string.h>

namespace story {
namespace {
constexpr float FILE_VALUE = -9999.0f;

uint32_t rounded(uint32_t bytes) { return (bytes + 15) & ~15u; }
} // namespace

// --- memory ---

static int persons_in(const Header *h) {
    int found = 0;
    const Placed *p = table<Placed>(h, PLACED);
    for (uint32_t i = 0; i < count(h, PLACED); ++i) found += p[i].type == PLACED_PERSON;
    return found;
}

// Calls `take(bytes)` for every array behind the State, always in the same order.
template <class Take> static void arrays(const Header *h, Take take) {
    take(0, h->variables * sizeof(float));
    take(1, count(h, GLOBALS) * sizeof(float));
    take(2, count(h, QUESTS) * sizeof(QuestNow));
    take(3, (count(h, STAGES) + 31) / 32 * sizeof(uint32_t));
    take(4, count(h, GOALS));
    take(5, count(h, LINES));
    take(6, count(h, PLACED) * sizeof(PlacedNow));
    take(7, persons_in(h) * sizeof(PersonNow));
    take(8, count(h, PERKS));
    take(9, count(h, FORMS)); // notes: by form, few bytes and no second number to keep
    take(10, count(h, INSTANCES) * sizeof(uint32_t));
    take(11, count(h, INSTANCES) * sizeof(float));
    take(12, count(h, PLACED) * sizeof(uint16_t));
}

uint32_t Story::needs(const Header *h) {
    uint32_t sum = rounded(sizeof(State));
    arrays(h, [&](int, size_t bytes) { sum += rounded(uint32_t(bytes)); });
    return sum;
}

void Story::open(const Header *h, void *memory) {
    file = h;
    state = static_cast<State *>(memory);
    forms = t<FormEntry>(FORMS);
    lay_out();
    wanted_first = wanted_end = 0;
    depth = 0;
    runs = 0;
    faults = 0;
}

void Story::lay_out() {
    uint8_t *at = reinterpret_cast<uint8_t *>(state) + rounded(sizeof(State));
    arrays(file, [&](int which, size_t bytes) {
        void *p = at;
        at += rounded(uint32_t(bytes));
        switch (which) {
        case 0: variables = static_cast<float *>(p); break;
        case 1: globals = static_cast<float *>(p); break;
        case 2: quests = static_cast<QuestNow *>(p); break;
        case 3: stages = static_cast<uint32_t *>(p); break;
        case 4: goals = static_cast<uint8_t *>(p); break;
        case 5: lines = static_cast<uint8_t *>(p); break;
        case 6: placed = static_cast<PlacedNow *>(p); break;
        case 7: persons = static_cast<PersonNow *>(p); break;
        case 8: perks = static_cast<uint8_t *>(p); break;
        case 9: notes = static_cast<uint8_t *>(p); break;
        case 10: last_run = static_cast<uint32_t *>(p); break;
        case 11: passed = static_cast<float *>(p); break;
        case 12: person_of = static_cast<uint16_t *>(p); break;
        }
    });
    persons_count = persons_in(file);
}

const char *Story::resume() {
    if (state->bytes != needs(file) || state->story != file->bytes) return "saved in another game";
    lay_out();
    wanted_first = wanted_end = 0;
    return nullptr;
}

// --- a new game ---

void Story::begin() {
    memset(static_cast<void *>(state), 0, needs(file));
    State &s = *state;
    s.bytes = needs(file);
    s.story = file->bytes;
    s.dice = 0x2545f491;
    s.pressed = -1;
    s.pressed_owner = NO_INSTANCE;
    s.time_speed = 1;
    memcpy(globals, t<float>(GLOBALS), count(file, GLOBALS) * sizeof(float));
    const Quest *q = t<Quest>(QUESTS);
    for (uint32_t i = 0; i < count(file, QUESTS); ++i) quests[i].delay = -1;
    const Placed *p = t<Placed>(PLACED);
    int person = 0;
    const Form me = t<Form>(KNOWN)[PLAYER];
    for (uint32_t i = 0; i < count(file, PLACED); ++i) {
        PlacedNow &n = placed[i];
        n.place = p[i].place;
        memcpy(n.at, p[i].at, sizeof n.at);
        n.yaw = p[i].turn[2];
        n.flags = uint16_t((p[i].flags & PLACED_OFF ? OFF : 0) | (p[i].flags & PLACED_DEAD ? DEAD : 0) | (p[i].flags & PLACED_LOCKED ? LOCKED : 0));
        person_of[i] = NO_BODY;
        if (p[i].type != PLACED_PERSON) continue;
        person_of[i] = uint16_t(person);
        persons[person++].placed = p[i].form;
        if (is(p[i].base, Kind::PERSON) && t<Person>(PERSONS)[index(p[i].base)].flags & PERSON_ESSENTIAL) n.flags |= UNDYING;
    }
    Player &pl = s.player;
    pl.level = 1;
    s.place = is(me, Kind::PLACED) ? placed_now(me).place : Form(0);
    const Form base = base_of(me);
    if (is(base, Kind::PERSON)) {
        const Person &b = t<Person>(PERSONS)[index(base)];
        for (int i = 0; i < SPECIALS; ++i) pl.base[STRENGTH + i] = b.special[i];
        pl.race = b.race;
        pl.female = b.flags & PERSON_FEMALE;
    }
    // Everything that runs from the start, before any script does.
    for (uint32_t i = 0; i < count(file, QUESTS); ++i)
        if (q[i].flags & QUEST_STARTS) start_quest(q[i].form);
}

// --- small things ---

void Story::want(Do what_to_do, Form who, Form what, float number, float seconds, uint32_t clip, uint16_t line) {
    if (wanted_end - wanted_first == WANTED) {
        ++faults;
        ++wanted_first;
    }
    wanted[wanted_end++ % WANTED] = {what_to_do, 0, who, what, line, number, seconds, clip};
}

bool Story::next(Wanted &w) {
    if (wanted_first == wanted_end) return false;
    w = wanted[wanted_first++ % WANTED];
    return true;
}

int Story::random(int below) {
    uint32_t &d = state->dice;
    d ^= d << 13;
    d ^= d >> 17;
    d ^= d << 5;
    return below > 0 ? int(d % uint32_t(below)) : 0;
}

PersonNow *Story::person(Form f) const {
    if (!is(f, Kind::PLACED) || person_of[index(f)] == NO_BODY) return nullptr;
    return &persons[person_of[index(f)]];
}

Form Story::base_of(Form f) const { return is(f, Kind::PLACED) ? t<Placed>(PLACED)[index(f)].base : Form(0); }

bool Story::visible(Form f) const {
    if (!is(f, Kind::PLACED)) return false;
    // A parent decides for all below it; the file holds no circles (check).
    bool turned = false;
    for (;;) {
        const Placed &p = t<Placed>(PLACED)[index(f)];
        if (placed_now(f).flags & GONE) return false;
        if (!is(p.parent, Kind::PLACED)) return !(placed_now(f).flags & OFF) != turned;
        turned ^= (p.flags & PLACED_PARENT_INVERTS) != 0;
        f = p.parent;
    }
}

const char *Story::name_of(Form f) const {
    if (is(f, Kind::PLACED)) f = base_of(f);
    if (!f || f >= count(file, FORMS)) return "";
    const int i = index(f);
    switch (Kind(forms[f].kind)) {
    case Kind::QUEST: return text(file, t<Quest>(QUESTS)[i].name);
    case Kind::TOPIC: return text(file, t<Topic>(TOPICS)[i].name);
    case Kind::ITEM: return text(file, t<Item>(ITEMS)[i].name);
    case Kind::PERSON: return f == t<Form>(KNOWN)[PLAYER_PERSON] ? state->player.name : text(file, t<Person>(PERSONS)[i].name);
    case Kind::THING: return text(file, t<Thing>(THINGS)[i].name);
    case Kind::PLACE: return text(file, t<Place>(PLACES)[i].name);
    case Kind::PERK: return text(file, t<Perk>(PERKS)[i].name);
    case Kind::HABIT: return text(file, t<Habit>(HABITS)[i].name);
    case Kind::MESSAGE: return text(file, t<Message>(MESSAGES)[i].title);
    case Kind::RACE:
    case Kind::NOTE: return text(file, Text(i));
    default: return "";
    }
}

bool Story::near(Form place, Form from) const {
    if (place == from) return place != 0;
    if (!is(place, Kind::PLACE) || !is(from, Kind::PLACE)) return false;
    const Place &a = t<Place>(PLACES)[index(place)], &b = t<Place>(PLACES)[index(from)];
    const int x = a.x - b.x, y = a.y - b.y;
    return a.world && a.world == b.world && x >= -2 && x <= 2 && y >= -2 && y <= 2;
}

// --- quests ---

void Story::start_quest(Form f) {
    if (!is(f, Kind::QUEST)) return;
    QuestNow &q = quest_now(f);
    if (q.flags & RUNNING) return;
    q.flags |= RUNNING;
    q.since = q.since_menu = 0;
    tell("quest_started", f);
    want(Do::QUEST, 0, f, q.flags);
}

void Story::stop_quest(Form f) {
    if (!is(f, Kind::QUEST) || !(quest_now(f).flags & RUNNING)) return;
    quest_now(f).flags &= uint8_t(~RUNNING);
    tell("quest_stopped", f);
}

static int find_stage(const Header *h, const Quest &q, int number) {
    const Stage *s = table<Stage>(h, STAGES);
    for (int i = q.first_stage; i < q.first_stage + q.stages; ++i)
        if (s[i].number == number && !(s[i].flags & STAGE_CONTINUES)) return i;
    return -1;
}

bool Story::stage_done(Form f, int number) const {
    if (!is(f, Kind::QUEST)) return false;
    const int i = find_stage(file, t<Quest>(QUESTS)[index(f)], number);
    return i >= 0 && stages[i / 32] >> (i % 32) & 1;
}

// One bit for each entry of a stage, from its first on. The bit runs out after 32 entries, and the loop with it.
uint32_t Story::entries_that_hold(const Stage *entry, const Stage *end) {
    const Form me = t<Form>(KNOWN)[PLAYER];
    uint32_t chosen = 0, bit = 1;
    do {
        if (holds(entry->condition, me, me)) chosen |= bit;
        bit <<= 1;
        ++entry;
    } while (bit && entry != end && entry->flags & STAGE_CONTINUES);
    return chosen;
}

void Story::stage_completes(Form quest) {
    QuestNow &now = quest_now(quest);
    if (now.flags & COMPLETED) return;
    now.flags |= COMPLETED;
    tell("quest_completed", quest);
    want(Do::QUEST, 0, quest, now.flags);
}

void Story::stage_fails(Form quest) {
    QuestNow &now = quest_now(quest);
    if (!(now.flags & FAILED)) tell("quest_failed", quest);
    now.flags |= FAILED | COMPLETED;
    want(Do::QUEST, 0, quest, now.flags);
}

bool Story::set_stage(Form quest, int number) {
    if (!is(quest, Kind::QUEST)) return false;
    const Quest &row = t<Quest>(QUESTS)[index(quest)];
    const int first = find_stage(file, row, number);
    if (first < 0 || (stage_done(quest, number) && !(row.flags & QUEST_REPEATS))) {
        tell("stage_ignored", quest, number);
        return false;
    }
    QuestNow &now = quest_now(quest);
    // Asked before anything happens: what this call itself completes may still fail by it.
    const bool safe = (now.flags & (COMPLETED | FAILED)) == COMPLETED;
    stages[first / 32] |= 1u << (first % 32);
    if (number > now.stage) now.stage = uint16_t(number);
    if (!(now.flags & COMPLETED)) start_quest(quest);

    const Stage *const all = t<Stage>(STAGES);
    uint32_t chosen = entries_that_hold(all + first, all + row.first_stage + row.stages);
    tell("stage_set", quest, number);
    for (const Stage *entry = all + first; chosen; ++entry, chosen >>= 1) {
        if (!(chosen & 1)) continue;
        Run r{0, 0, 0, row.instance, false}; // a new one each time: a result that stops itself does not stop the next
        run(entry->result, r);
        if (entry->flags & STAGE_COMPLETES) stage_completes(quest);
        if (entry->flags & STAGE_FAILS && !safe) stage_fails(quest);
    }
    return true;
}

static int find_goal(const Header *h, const Quest &q, int number) {
    const Goal *g = table<Goal>(h, GOALS);
    for (int i = q.first_goal; i < q.first_goal + q.goals; ++i)
        if (g[i].number == number) return i;
    return -1;
}

int Story::goal(Form f, int number) const {
    const int i = is(f, Kind::QUEST) ? find_goal(file, t<Quest>(QUESTS)[index(f)], number) : -1;
    return i < 0 ? 0 : goals[i];
}

void Story::set_goal(Form f, int number, int flag, bool on) {
    const int i = is(f, Kind::QUEST) ? find_goal(file, t<Quest>(QUESTS)[index(f)], number) : -1;
    if (i < 0) return;
    const uint8_t before = goals[i];
    if (flag == GOAL_SHOWN && on) {
        start_quest(f);
        if (!(goals[i] & GOAL_SHOWN)) goals[i] &= uint8_t(~GOAL_DONE);
    }
    goals[i] = uint8_t(on ? goals[i] | flag : goals[i] & ~flag);
    tell(flag == GOAL_SHOWN ? "objective_displayed" : "objective_completed", f, number, on);
    if (goals[i] != before) want(Do::GOAL, 0, f, float(number), goals[i]);
}

// --- running blocks ---

void Story::start_run(uint16_t i) {
    // Counted from one start to the next; 0 the first time. The clock is never 0 when something runs.
    passed[i] = last_run[i] ? float(state->clock - last_run[i]) / TICKS : 0;
    last_run[i] = state->clock;
}

int Story::events(uint16_t i, Event e, Form filter, Form other, Form topic) {
    if (i == NO_INSTANCE) return 0;
    const Instance &n = t<Instance>(INSTANCES)[i];
    const Script &s = t<Script>(SCRIPTS)[n.script];
    const Block *b = t<Block>(BLOCKS) + s.first_block;
    int ran = 0;
    Run r{is(n.owner, Kind::PLACED) ? n.owner : Form(0), other, topic, i, false};
    for (int k = 0; k < s.blocks && !r.stopped; ++k) {
        if (b[k].event != e || (b[k].filter && b[k].filter != filter && !(is(filter, Kind::PLACED) && same(b[k].filter, base_of(filter))))) continue;
        ++ran;
        run(b[k].code, r);
    }
    return ran;
}

int Story::events_of(Form f, Event e, Form filter, Form other, Form topic) {
    return is(f, Kind::PLACED) ? events(t<Placed>(PLACED)[index(f)].instance, e, filter, other, topic) : 0;
}

void Story::later(Form who, Event e, Form topic) {
    State &s = *state;
    if (s.pendings == PENDING) {
        ++faults;
        return;
    }
    s.pending[s.pendings++] = {who, topic, e, 0};
}

static bool quest_due(const Quest &row, const QuestNow &now, float since) {
    constexpr float USUAL = 5, ROUNDING = 1e-5f;
    const float delay = now.delay >= 0 ? now.delay : row.delay;
    return now.flags & RUNNING && row.instance != NO_INSTANCE && since + ROUNDING >= (delay > 0 ? delay : USUAL);
}

bool Story::script_has(uint16_t script, Event e) const {
    const Script &s = t<Script>(SCRIPTS)[script];
    const Block *b = t<Block>(BLOCKS) + s.first_block;
    for (int i = 0; i < s.blocks; ++i)
        if (b[i].event == e) return true;
    return false;
}

// False: the script has stopped the time, and nothing more may run in this picture.
bool Story::run_in_frame(uint16_t i, Event e, Form filter, Form other) {
    const bool playing = e == GAME_MODE;
    if (playing) start_run(i);
    events(i, e, filter, other);
    return !playing || !halted();
}

bool Story::frame_quests(Event e, Form filter, float seconds) {
    float QuestNow::*const since = e == GAME_MODE ? &QuestNow::since : &QuestNow::since_menu;
    const Quest *const rows = t<Quest>(QUESTS);
    const uint32_t all = count(file, QUESTS);
    // All measures grow before the first script runs. Nothing else changes here, so those before the first one that is due need no
    // second look, and in most pictures there is no second pass at all.
    uint32_t first = all;
    for (uint32_t i = 0; i < all; ++i) {
        QuestNow &now = quests[i];
        if (!(now.flags & RUNNING)) continue;
        now.*since += seconds;
        if (first == all && quest_due(rows[i], now, now.*since)) first = i;
    }
    // From here on each is asked at its turn: a script before it may have started it, stopped it or changed its delay.
    for (uint32_t i = first; i < all; ++i) {
        QuestNow &now = quests[i];
        if (!quest_due(rows[i], now, now.*since)) continue;
        now.*since = 0;
        if (!run_in_frame(rows[i].instance, e, filter, 0)) return false;
    }
    return true;
}

// What lies around, and what the player carries.
void Story::frame_others(Event e, Form filter) {
    const Form me = t<Form>(KNOWN)[PLAYER];
    const Instance *const rows = t<Instance>(INSTANCES);
    const uint32_t all = count(file, INSTANCES);
    for (uint32_t i = 0; i < all; ++i) {
        const Form owner = rows[i].owner;
        const bool item = is(owner, Kind::ITEM);
        if (is(owner, Kind::PLACED)) {
            // The place first: it rules out most of them.
            const PlacedNow &now = placed_now(owner);
            if (now.flags & GONE || !near(now.place) || !script_has(rows[i].script, e)) continue;
        } else if (!item || !script_has(rows[i].script, e) || count_of(me, owner) < 1) {
            continue; // the blocks before the count, which goes through all that the player carries
        }
        if (!run_in_frame(uint16_t(i), e, filter, item ? me : Form(0))) return;
    }
}

// The scripts that run in every picture.
void Story::frame_blocks(bool menu, float seconds) {
    const Event e = menu ? MENU_MODE : GAME_MODE;
    const Form filter = !menu ? Form(0) : state->menu ? Form(state->menu) : Form(TALK_MENU);
    if (frame_quests(e, filter, seconds)) frame_others(e, filter);
}

// --- one frame ---

void Story::tick(float seconds) {
    State &s = *state;
    runs = 0;
    seconds *= s.time_speed;
    if (!s.menu && s.boxes) s.menu = BOX_MENU;
    const bool menu = halted();
    uint32_t whole = 0;
    if (!menu) {
        s.clock_rest += seconds * TICKS;
        whole = uint32_t(s.clock_rest);
        s.clock += whole;
        s.clock_rest -= float(whole);
        if (!s.clock) s.clock = 1;
        const Form scale = t<Form>(KNOWN)[TIME_SCALE];
        if (is(scale, Kind::GLOBAL)) time_goes(seconds * globals[index(scale)] / 3600);
    }
    // What the last frame left to be told. Its scripts may leave something again: for the next one.
    Pending due[PENDING];
    const int dues = s.pendings;
    memcpy(due, s.pending, sizeof(Pending) * dues);
    s.pendings = 0;
    for (int i = 0; i < dues; ++i)
        if (due[i].event == ON_LOAD) {
            if (near(placed_now(due[i].who).place) && visible(due[i].who)) events_of(due[i].who, ON_LOAD, 0, 0);
        }
    frame_blocks(menu, seconds);
    if (!menu) {
        for (int i = 0; i < dues; ++i)
            if (due[i].event == SAY_TO_DONE) events_of(due[i].who, SAY_TO_DONE, due[i].topic, 0, due[i].topic);
        speech_goes_on(seconds);
    } else {
        for (int i = 0; i < dues; ++i)
            if (due[i].event == SAY_TO_DONE) later(due[i].who, SAY_TO_DONE, due[i].topic);
    }
    if (whole) aids_go_on(whole);
    if (!s.menu) talk_goes_on(seconds);
    if (!s.menu) {
        look_for_packages(seconds);
        fades_go_on(seconds);
    }
    voice_left = 0; // what the console said counted for this tick alone
}

void Story::voice(float seconds) { voice_left = seconds > 0.0f ? seconds : 0.0f; }

void Story::fades_go_on(float seconds) {
    State &s = *state;
    for (int i = 0; i < s.fades; ++i) {
        s.fade[i].age += seconds;
        const Fade &f = t<Fade>(FADES)[index(s.fade[i].fade)];
        if (f.lasts || s.fade[i].age < f.seconds) continue;
        tell("image_modifier_removed", s.fade[i].fade, 1);
        want(Do::FADE_OFF, 0, s.fade[i].fade);
        s.fade[i--] = s.fade[--s.fades];
    }
}

// --- the world outside ---

bool Story::waits_for(Form f, Event e) const {
    const uint16_t i = t<Placed>(PLACED)[index(f)].instance;
    if (i == NO_INSTANCE) return false;
    const Script &s = t<Script>(SCRIPTS)[t<Instance>(INSTANCES)[i].script];
    for (int k = 0; k < s.blocks; ++k)
        if (t<Block>(BLOCKS)[s.first_block + k].event == e) return true;
    return false;
}

void Story::wait_to_grow(Form f) {
    State &s = *state;
    if (!waits_for(f, ON_RESET)) return;
    for (int i = 0; i < s.picks; ++i)
        if (s.pick[i].placed == f) return;
    if (s.picks == PICKS) full(f, FULL_PICKS);
    else s.pick[s.picks++] = {f, 0, 0}; // its day comes when the player leaves
}

void Story::grow(Form from) {
    State &s = *state;
    const Form days = t<Form>(KNOWN)[DAYS];
    if (!is(days, Kind::GLOBAL)) return;
    const float now = globals[index(days)];
    for (int i = s.picks - 1; i >= 0; --i) {
        const Pick p = s.pick[i];
        const Form place = placed_now(p.placed).place;
        if (near(place, from)) s.pick[i].day = now;
        else if (near(place) && now - p.day >= GROWS_IN - 1e-4f) {
            s.pick[i] = s.pick[--s.picks];
            events_of(p.placed, ON_RESET, 0, 0);
        }
    }
}

void Story::enter(Form place) {
    State &s = *state;
    const Form from = s.place;
    s.place = place;
    grow(from), laid_wait(from);
    const Form me = t<Form>(KNOWN)[PLAYER];
    if (is(me, Kind::PLACED)) placed_now(me).place = place;
    // First forget who is no longer here, so that a script that sends the player on finds everything in order.
    const Instance *all = t<Instance>(INSTANCES);
    const uint32_t n = count(file, INSTANCES);
    for (uint32_t i = 0; i < n; ++i)
        if (is(all[i].owner, Kind::PLACED) && !near(placed_now(all[i].owner).place)) placed_now(all[i].owner).flags &= uint16_t(~TOLD_LOAD);
    for (uint32_t i = 0; i < n && s.place == place; ++i) {
        const Form f = all[i].owner;
        if (!is(f, Kind::PLACED) || !near(placed_now(f).place)) continue;
        PlacedNow &p = placed_now(f);
        if (p.flags & (TOLD_LOAD | GONE)) continue;
        if (person_of[index(f)] != NO_BODY && !visible(f)) continue; // told when it is shown
        p.flags |= TOLD_LOAD;
        events(uint16_t(i), ON_LOAD, 0, 0);
    }
}

void Story::is_at(Form f, const float at[3], float yaw) {
    if (!is(f, Kind::PLACED)) return;
    memcpy(placed_now(f).at, at, 3 * sizeof(float));
    placed_now(f).yaw = yaw;
}

void Story::show(Form f, bool on) {
    if (!is(f, Kind::PLACED) || t<Placed>(PLACED)[index(f)].parent || f == t<Form>(KNOWN)[PLAYER]) return;
    PlacedNow &p = placed_now(f);
    if (!(p.flags & OFF) == on) return;
    p.flags = uint16_t(on ? p.flags & ~OFF : p.flags | OFF);
    tell(on ? "ref_enabled" : "ref_disabled", f);
    want(Do::CHANGED, f);
    // Those that follow it: they may have a script that waits to be loaded.
    const Placed *all = t<Placed>(PLACED);
    for (uint32_t i = 0; i < count(file, PLACED); ++i) {
        Form up = all[i].parent;
        while (up && up != f) up = t<Placed>(PLACED)[index(up)].parent;
        if (up != f && all[i].form != f) continue;
        if (up == f) want(Do::CHANGED, all[i].form);
        if (all[i].instance != NO_INSTANCE && visible(all[i].form) && near(placed[i].place)) { placed_now(all[i].form).flags |= TOLD_LOAD; later(all[i].form, ON_LOAD, 0); }
    }
}

bool Story::refuses(Form f) const {
    if (!is(f, Kind::PLACED) || !(placed_now(f).flags & BROKEN)) return false;
    const uint8_t type = t<Placed>(PLACED)[index(f)].type;
    return type == PLACED_DOOR || type == PLACED_ACTIVATOR || type == PLACED_ITEM;
}

void Story::activate(Form f, Form by) {
    if (!visible(f) || refuses(f)) return;
    if (events_of(f, ON_ACTIVATE, by, by) == 0) ordinary_use(f, by);
}

void Story::ordinary_use(Form f, Form by) {
    if (!is(f, Kind::PLACED)) return;
    const Placed &p = t<Placed>(PLACED)[index(f)];
    PlacedNow &n = placed_now(f);
    const Form me = t<Form>(KNOWN)[PLAYER];
    if (n.flags & LOCKED && p.key && count_of(by, p.key) > 0) lock(f, false);
    if (is(p.base, Kind::ITEM)) {
        if (n.flags & GONE) return;
        if (!give(by, p.base, p.count ? p.count : 1)) return; // it stays where it is
        n.flags |= GONE;
        want(Do::CHANGED, f);
        events_of(f, ON_ADD, by, by);
    } else if (p.type == PLACED_PERSON && !(n.flags & DEAD)) {
        if (by == me) talk_to(f);
    } else if (p.type == PLACED_ACTIVATOR && p.other && by == me && ((n.flags & OPEN) || (p.key && count_of(by, p.key) > 0) || value(me, SCIENCE) >= lock_needs(p.lock))) {
        const float whose = f;
        show_message(p.other, NO_INSTANCE, &whose, 1);
    } else {
        if (p.type == PLACED_DOOR && !(n.flags & LOCKED)) n.flags ^= OPEN;
        want(Do::USED, by, f);
    }
}

void Story::lock(Form f, bool on) {
    const Placed &p = t<Placed>(PLACED)[index(f)];
    const Form sides[2] = {f, p.flags & PLACED_ONE_LOCK ? p.link : Form(0)};
    for (const Form side : sides) {
        if (!side) continue;
        PlacedNow &n = placed_now(side);
        n.flags = uint16_t(on ? n.flags | LOCKED : n.flags & ~LOCKED);
        want(Do::CHANGED, side);
    }
}

Shut Story::shut(Form f) const {
    const Form me = t<Form>(KNOWN)[PLAYER], pin = t<Form>(KNOWN)[PIN];
    const Placed &p = t<Placed>(PLACED)[index(f)];
    const bool terminal = p.type == PLACED_ACTIVATOR && p.other;
    if (terminal && ((placed_now(f).flags & OPEN) || (p.key && count_of(me, p.key) > 0))) return Shut::OPEN;
    if (!terminal && !(placed_now(f).flags & LOCKED)) return Shut::OPEN;
    if (!terminal && p.key && count_of(me, p.key) > 0) return Shut::OPEN;
    if (lock_class(p.lock) == LOCK_CLASSES) return Shut::KEY;
    if (value(me, terminal ? SCIENCE : LOCKPICK) < lock_needs(p.lock)) return Shut::SKILL;
    return terminal ? Shut::OPEN : count_of(me, pin) > 0 ? Shut::PICK : Shut::PIN;
}

void Story::pin_broke() { give(t<Form>(KNOWN)[PLAYER], t<Form>(KNOWN)[PIN], -1, true); }

void Story::picked(Form f) {
    if (shut(f) != Shut::PICK) return;
    lock(f, false);
    award(t<float>(SETTINGS)[PICKED + lock_class(t<Placed>(PLACED)[index(f)].lock)]);
    tell("picked", f);
}

void Story::touch(Form trigger, Form who, Touch how) {
    if (!visible(trigger)) return;
    const uint16_t i = t<Placed>(PLACED)[index(trigger)].instance;
    if (i == NO_INSTANCE) return;
    if (how == TOUCHES) start_run(i);
    events(i, how == TOUCH_BEGINS ? ON_TRIGGER_ENTER : how == TOUCHES ? ON_TRIGGER : ON_TRIGGER_LEAVE, who, who);
}

// --- menus ---

void Story::open_menu(int menu, int points) {
    State &s = *state;
    if (points) s.menu_points = uint16_t(points);
    if (s.menu == menu) return;
    if (s.menu) {
        for (uint16_t &w : s.waiting_menus) {
            if (w == menu) return;
            if (w) continue;
            w = uint16_t(menu);
            return;
        }
        ++faults;
        return;
    }
    s.menu = uint16_t(menu);
    tell("menu_opened", menu);
    want(Do::MENU, 0, 0, float(menu));
}

void Story::close_menu() {
    State &s = *state;
    if (!s.menu) return;
    tell("menu_closed", s.menu);
    if (s.menu == BOX_MENU && s.boxes) {
        // Its button may still be asked for: until the next box is up.
        memmove(s.box, s.box + 1, sizeof(Box) * --s.boxes);
        if (s.boxes) {
            want(Do::BOX, 0, s.box[0].message);
            return;
        }
    }
    s.menu = NO_MENU;
    const int next = s.waiting_menus[0];
    memmove(s.waiting_menus, s.waiting_menus + 1, sizeof s.waiting_menus - sizeof s.waiting_menus[0]);
    s.waiting_menus[3] = 0;
    if (next) open_menu(next);
}

void Story::press(int button) {
    State &s = *state;
    if (s.menu != BOX_MENU || !s.boxes) return;
    s.pressed = int16_t(button);
    s.pressed_owner = s.box[0].owner;
    const Box box = s.box[0];
    if (!is(box.message, Kind::MESSAGE)) return;
    const Message &m = t<Message>(MESSAGES)[index(box.message)];
    if (button < 0 || button >= m.buttons) return;
    const Button &b = t<Button>(BUTTONS)[m.first_button + button];
    if (b.does) {
        Run r{to_form(file, box.values[0]), t<Form>(KNOWN)[PLAYER], 0, NO_INSTANCE, false};
        run(b.does, r);
    }
    if (b.then) show_message(b.then, NO_INSTANCE, box.values, 1);
}

void Story::show_message(Form f, uint16_t owner, const float *values, int n) {
    if (!is(f, Kind::MESSAGE)) return;
    State &s = *state;
    const Message &m = t<Message>(MESSAGES)[index(f)];
    tell("message_shown", f);
    if (!m.box && !m.buttons) {
        want(Do::BOX, 0, f, n > 0 ? values[0] : 0);
        return;
    }
    if (s.boxes == BOXES) {
        ++faults;
        return;
    }
    Box &b = s.box[s.boxes++];
    b = {f, owner, {n > 0 ? values[0] : 0, n > 1 ? values[1] : 0}};
    if (s.boxes > 1) return;
    if (s.menu) return; // shown when the menu closes
    s.pressed = -1;
    s.menu = BOX_MENU;
    tell("menu_opened", BOX_MENU);
    want(Do::BOX, 0, f, b.values[0]);
}

} // namespace story
