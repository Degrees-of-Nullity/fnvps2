// The engine's story for Rust.
#include "story.h"
#include <new>
#include <stdlib.h>
#include <string.h>

using namespace story;
using Trace = void (*)(void *, const char *, int, int, float);

struct Play {
    Story story;
    void *memory;
};

extern "C" {
const char *play_check(const void *file, uint32_t size) { return check(static_cast<const Header *>(file), size); }
int play_off_with_head(uint32_t places) { return story::off_with_the_head(places); }
Play *play_new(const void *file, Trace trace, void *to) {
    const Header *h = static_cast<const Header *>(file);
    Play *p = new Play;
    p->memory = calloc(Story::needs(h) / 16 + 1, 16);
    p->story.open(h, p->memory);
    p->story.trace = trace;
    p->story.trace_to = to;
    return p;
}
void play_free(Play *p) {
    free(p->memory);
    delete p;
}
void play_begin(Play *p) { p->story.begin(); }
void play_tick(Play *p, float seconds) { p->story.tick(seconds); }
void play_voice(Play *p, float seconds) { p->story.voice(seconds); }
void play_look_every(Play *p, float seconds) { p->story.look_every = seconds; }
void play_rest_hour(Play *p, int sleeps) { p->story.rest_hour(sleeps); }
float play_hour_seconds(const Play *p) { return p->story.hour_seconds(); }
void play_enter(Play *p, Form place) { p->story.enter(place); }
void play_activate(Play *p, Form what, Form by) { p->story.activate(what, by); }
void play_touch(Play *p, Form what, Form who, int how) { p->story.touch(what, who, Story::Touch(how)); }
int play_talk_to(Play *p, Form who, Form topic) { return p->story.talk_to(who, topic); }
void play_choose(Play *p, int answer) { p->story.choose(answer); }
void play_skip(Play *p) { p->story.skip(); }
void play_end_talk(Play *p) { p->story.end_talk(); }
void play_close_menu(Play *p) { p->story.close_menu(); }
void play_press(Play *p, int button) { p->story.press(button); }
float play_hurt(Play *p, Form who, float amount, Form by, Form with) { return p->story.hurt(who, amount, by, with); }
void play_kill(Play *p, Form who, Form by) { p->story.kill(who, by); }
void play_package(Play *p, Form who, Form package, int event) { p->story.package_event(who, package, Event(event)); }
void play_use(Play *p, Form item) { p->story.use(item); }
void play_use_on(Play *p, Form item, int limb) { p->story.use(item, limb); }
float play_mends(Play *p, Form item, int one) { return p->story.mends(item, one != 0); }
int play_give(Play *p, Form who, Form item, int n) { return p->story.give(who, item, n); }
float play_condition_of(const Play *p, Form who, Form item) { return p->story.condition(who, item); }
int play_wear_out(Play *p, Form who, Form item, float points) { return int(p->story.wear_out(who, item, points)); }
int play_armour_struck(Play *p, Form who, float through, float threshold, int covers) { return int(p->story.armour_struck(who, through, threshold, covers)); }
void play_protection(const Play *p, Form who, float *to) { p->story.protection(who, to[0], to[1]); }
int play_mend(Play *p, Form item) { return p->story.mend(item); }
int play_worn_rows(const Play *p) { return p->story.state->worn; }
void play_stands(Play *p, int on) { p->story.stands = on; }
int play_lay(Play *p, Form item, int n) { return p->story.lay(item, n); }
int play_take_laid(Play *p, int i) { return p->story.take_laid(i); }
int play_laid(const Play *p, int i, int *n, float *at) { // item, count, place, left
    if (i >= p->story.state->laid) return 0;
    const story::LaidNow &l = p->story.state->laid_now[i];
    n[0] = l.item, n[1] = l.count, n[2] = l.place, n[3] = l.left;
    story::laid_at(l, at);
    return 1;
}
float play_shot_costs(const Play *p, Form weapon, Form rounds) { return p->story.shot_costs(weapon, rounds); }
void wear_sums(const story::Wear *weapon, const story::Wear *rounds, const float *set, float through, float threshold, float left, float *to) {
    to[0] = story::shot_costs(*weapon, rounds), to[1] = story::hit_costs(set, through, threshold), to[2] = story::armour_good(left);
}
int play_count(Play *p, Form who, Form item) { return p->story.count_of(who, item); }
float play_carried(Play *p, Form who) { return p->story.carried(who); }
float play_value(Play *p, Form who, int v) { return p->story.value(who, v); }
void play_award(Play *p, float x) { p->story.award(x); }
int play_points(Play *p) { return p->story.state->player.points; }
int play_level(Play *p) { return p->story.state->player.level; }
int play_choices(Play *p) { return p->story.state->player.choices; }
Form play_offers(Play *p, int perk) { return p->story.offers(perk); }
float play_heals(Play *p, Form item) { return p->story.heals(item); }
float play_still_heals(Play *p) { return p->story.still_heals(); }
float play_habit_chance(Play *p, Form item) { return p->story.habit_chance(item); }
int play_has_habit(Play *p, Form habit) { return p->story.has_habit(habit); }
void play_set_habit(Play *p, Form habit, int on) { p->story.set_habit(habit, on != 0); }
int play_has_room(Play *p, Form item) { return p->story.has_room(item); }
int play_gives(Play *p, Form item, Story::Gives *to, int most) { return p->story.gives(item, to, most); }
int play_working(Play *p, Working *to) {
    memcpy(to, p->story.state->working, sizeof(Working) * p->story.state->workings);
    return p->story.state->workings;
}
void play_set_perk(Play *p, Form perk, int on) { p->story.set_perk(perk, on != 0); }
int play_broken(Play *p, Form who) { return p->story.broken(who); }
int play_hurt_limb(Play *p, Form who, int limb, float points) { return p->story.hurt_limb(who, limb, points); }
int play_changed(Play *p) { return p->story.state->values; }
void play_aims(Play *p, int on) { p->story.aims = on != 0; }
void play_difficulty(Play *p, int level) { p->story.level = uint8_t(level); }
int play_use_of(Play *p, Form perk) { return int(p->story.use_of(perk)); }
int play_grown(Play *p, Form who, Form *out, int most) { return p->story.grown(who, out, most); }
void play_odds(Play *p, int point, Form weapon, Form whom, float *to) {
    const Change c = p->story.odds(point, weapon, whom);
    to[0] = c.times, to[1] = c.plus;
}
void play_set_value(Play *p, Form who, int v, float to) { p->story.set_value(who, v, to); }
int play_visible(Play *p, Form f) { return p->story.visible(f); }
int play_flags(Play *p, Form f) { return p->story.is(f, Kind::PLACED) ? p->story.placed_now(f).flags : 0; }
int play_place_of(Play *p, Form f) { return p->story.is(f, Kind::PLACED) ? p->story.placed_now(f).place : 0; }
int play_stage(Play *p, Form q) { return p->story.stage_of(q); }
int play_stage_done(Play *p, Form q, int n) { return p->story.stage_done(q, n); }
int play_set_stage(Play *p, Form q, int n) { return p->story.set_stage(q, n); }
void play_start_quest(Play *p, Form q) { p->story.start_quest(q); }
void play_stop_quest(Play *p, Form q) { p->story.stop_quest(q); }
int play_quest_flags(Play *p, Form q) { return p->story.is(q, Kind::QUEST) ? p->story.quest_now(q).flags : 0; }
void play_mark_stage(Play *p, Form q, int n, int current) { // as if it had been done before, without what follows from it
    const Quest &d = table<Quest>(p->story.file, QUESTS)[p->story.index(q)];
    for (int i = d.first_stage; i < d.first_stage + d.stages; ++i)
        if (table<Stage>(p->story.file, STAGES)[i].number == n) p->story.stages[i / 32] |= 1u << (i % 32);
    p->story.quest_now(q).stage = uint16_t(current);
}
int play_goal(Play *p, Form q, int n) { return p->story.goal(q, n); }
void play_set_goal(Play *p, Form q, int n, int flag, int on) { p->story.set_goal(q, n, flag, on); }
float play_variable(Play *p, uint32_t i) { return p->story.variables[i]; }
void play_set_variable(Play *p, uint32_t i, float x) { p->story.variables[i] = x; }
float play_global(Play *p, uint32_t i) { return p->story.globals[i]; }
void play_set_global(Play *p, uint32_t i, float x) { p->story.globals[i] = x; }
int play_make(Play *p, int recipe) { return p->story.make(recipe); }
int play_makeable(Play *p, int recipe) { return p->story.makeable(recipe); }
int play_offered(Play *p, int recipe) { return p->story.offered(recipe); }
int play_menu(Play *p) { return p->story.state->menu; }
int play_halted(Play *p) { return p->story.halted(); }
int play_talker(Play *p) { return p->story.state->talk.who; }
int play_speaking(Play *p) { return p->story.state->talk.speaking; }
int play_line(Play *p) { return table<Line>(p->story.file, LINES)[p->story.state->talk.line].form; }
int play_answers(Play *p) { return p->story.state->talk.answers; }
int play_answer_topic(Play *p, int i) { return p->story.state->talk.answer[i].topic; }
int play_answer_line(Play *p, int i) { return table<Line>(p->story.file, LINES)[p->story.state->talk.answer[i].line].form; }
const char *play_answer_text(Play *p, int i) { return p->story.answer_text(i); }
int play_tag(Play *p, int i) { return p->story.state->player.tags[i]; }
void play_set_tag(Play *p, int i, int skill) { p->story.state->player.tags[i] = uint8_t(skill); }
void play_set_sex(Play *p, int female) { p->story.state->player.female = uint8_t(female); }
void play_is_at(Play *p, Form who, float x, float y, float z) {
    const float at[3] = {x, y, z};
    p->story.is_at(who, at, 0);
}
int play_condition(Play *p, uint32_t code, Form self, Form other) { return p->story.holds(code, self, other); }
void play_run(Play *p, uint32_t code, Form self) {
    Story::Run r{self, 0, 0, NO_INSTANCE, false};
    p->story.run(code, r);
}
void play_show(Play *p, Form f, int on) { p->story.show(f, on != 0); }
void play_say_at_once(Play *p, Form who, Form line) { p->story.say_at_once(who, line); }
uint32_t play_faults(Play *p) { return p->story.faults; }
int play_held(Play *p) { return p->story.state->held; }
uint32_t play_state_bytes(Play *p) { return p->story.state->bytes; }
void play_save(Play *p, void *to) { memcpy(to, p->story.state, p->story.state->bytes); }
const char *play_load(Play *p, const void *from) {
    memcpy(static_cast<void *>(p->story.state), from, p->story.state->bytes);
    return p->story.resume();
}
int play_worn(Play *p, Form who, Form item) {
    const State &s = *p->story.state;
    for (int i = 0; i < s.held; ++i)
        if (s.item[i].who == who && s.item[i].item == item && s.item[i].worn) return 1;
    return 0;
}
int play_for_sale(Play *p, Form who, Form item) { return p->story.for_sale(who, item); }
float play_price(Play *p, Form item, int buys) { return p->story.price(item, buys != 0); }
int play_money_of(Play *p, Form who) { return p->story.money_of(who); }
int play_goods_of(Play *p, Form who) { return p->story.goods_of(who); }
void play_discount(Play *p, int percent) { p->story.state->discount = int16_t(percent); }
int play_shut(Play *p, Form f) { return int(p->story.shut(f)); }
void play_picked(Play *p, Form f) { p->story.picked(f); }
void play_pin_broke(Play *p) { p->story.pin_broke(); }
int play_menu_message(Play *p) { return p->story.state->boxes ? p->story.state->box[0].message : 0; }
// The rules of a lock without a story. `out`: middle, half, pin, turn, health.
void lock_begin(LockWork *k, int level, float skill, int pins, float where) { *k = lock_work(level, skill, pins, where); }
int lock_move_step(LockWork *k, float by, float seconds, int held, float *out, int *pins) {
    k->move(by);
    const int news = k->step(seconds, held != 0);
    out[0] = (k->span_from + k->span_to) / 2, out[1] = (k->span_to - k->span_from) / 2, out[2] = k->pin, out[3] = k->turn, out[4] = k->health;
    *pins = k->pins;
    return news | int(k->phase) << 8;
}
int lock_bytes() { return sizeof(LockWork); }
float lock_asks(int level) { return lock_class(level) == LOCK_CLASSES ? -1 : lock_needs(level); }
int play_balance(Play *p, const uint16_t *item, const uint16_t *count, int n, int mine) { return p->story.balance(item, count, n, mine); }
int play_trade(Play *p, const uint16_t *item, const uint16_t *count, int n, int mine) { return int(p->story.trade(item, count, n, mine)); }
// One function of scripts by its number, as OP_CALL does it. `stopped`: the rest of the script would be left out.
float play_call(Play *p, int function, Form on, const float *arguments, int n, Form self, Form other, int instance, int *stopped) {
    Story::Run r{self, other, 0, uint16_t(instance), false};
    const float got = p->story.call(function, on, arguments, n, r);
    *stopped = r.stopped;
    return got;
}
// Numbers of the state that no function tells, in the order of `Now` in lib.rs.
float play_now(Play *p, int which) {
    const State &s = *p->story.state;
    switch (which) {
    case 0: return s.active_quest;
    case 1: return s.attribute_points;
    case 2: return s.menu_points;
    case 3: return s.making;
    case 4: return s.trader;
    case 5: return s.discount;
    case 6: return s.time_speed;
    case 7: return s.player.level;
    case 8: return s.player.held_controls;
    case 9: return s.boxes ? s.box[0].values[0] : 0;
    }
    return -1;
}
// What the outside keeps in the state: who sits where, who knows of the player; how the player goes about.
void play_person(Play *p, Form who, Form seat, int knows) { p->story.person(who)->seat = seat, p->story.person(who)->knows = uint8_t(knows); }
void play_goes(Play *p, int sneaks, int armed) { p->story.state->player.sneaks = uint8_t(sneaks), p->story.state->player.armed = uint8_t(armed); }
float play_delay(Play *p, Form q) { return p->story.quest_now(q).delay; }
int play_likes(Play *p, Form who, Form other, int what) { return p->story.likes(who, other, Attitude(what)); }
int play_ordered(Play *p, Form who) { return p->story.person(who)->ordered; }
// How many floats of the state are no numbers, or none that anybody can count on with.
int play_unsound(Play *p) {
    const Story &g = p->story;
    const State &s = *g.state;
    int bad = 0;
    const auto look = [&](const float *x, size_t n) { for (size_t i = 0; i < n; ++i) bad += !(x[i] > -1e30f && x[i] < 1e30f); };
    look(g.globals, count(g.file, GLOBALS));
    for (uint32_t i = 0; i < count(g.file, QUESTS); ++i) look(&g.quests[i].delay, 1);
    for (uint32_t i = 0; i < count(g.file, PLACED); ++i) look(g.placed[i].at, 4);
    for (int i = 0; i < g.persons_count; ++i) look(&g.persons[i].damage, 2);
    for (int i = 0; i < s.values; ++i) look(&s.value[i].base, 2);
    look(s.player.base, 3 * VALUES_COUNT + STATS_COUNT + 2);
    look(&s.time_speed, 1);
    look(&s.clock_rest, 1);
    for (int i = 0; i < s.boxes; ++i) look(s.box[i].values, 2);
    for (int i = 0; i < s.workings; ++i) look(&s.working[i].amount, 1);
    return bad;
}
struct Order { int what_to_do, who, what, line; float number, seconds; uint32_t clip; };
int play_next(Play *p, Order *to) {
    Wanted w;
    if (!p->story.next(w)) return 0;
    *to = {int(w.what_to_do), w.who, w.what, w.line, w.number, w.seconds, w.clip};
    return 1;
}
}
