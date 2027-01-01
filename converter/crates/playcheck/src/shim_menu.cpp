// The menus with a story behind them, for Rust: one frame as `play` does it, and what the tests ask about it.
#include "menu_inner.h"

#include <new>
#include <stdlib.h>
#include <string.h>

using namespace story;

namespace {
constexpr size_t GUARD = 4096;
struct Guarded { // whoever writes beside the menus is seen
    uint8_t before[GUARD];
    Menus menus;
    uint8_t after[GUARD];
};
} // namespace

struct Game {
    Story story;
    const Header *file;
    void *memory;
    Guarded g;
    int closed, chosen, moved; // told by the story since the last frame began
};

static void trace(void *to, const char *what, int, int, float) {
    Game &p = *static_cast<Game *>(to);
    p.closed += !strcmp(what, "menu_closed");
    p.chosen += !strcmp(what, "choice_made");
    p.moved += !strcmp(what, "item_added") || !strcmp(what, "item_removed");
}
static void tell_all(Game *p) {
    Wanted w;
    while (p->story.next(w)) menus_told(p->g.menus, p->story, w);
}
static Game *make(const Header *h) {
    Game *p = new Game;
    p->file = h;
    p->memory = calloc(Story::needs(h) / 16 + 1, 16);
    p->story.open(h, p->memory);
    p->story.trace = trace;
    p->story.trace_to = p;
    memset(p->g.before, 0xa5, GUARD), memset(p->g.after, 0xa5, GUARD);
    p->closed = p->chosen = p->moved = 0;
    return p;
}

extern "C" {
const char *menu_check(const void *file, uint32_t size) { return check(static_cast<const Header *>(file), size); }
Game *menu_new(const void *file) {
    Game *p = make(static_cast<const Header *>(file));
    menus_start(p->g.menus);
    p->story.begin();
    p->story.stands = true;
    tell_all(p);
    return p;
}
Game *menu_copy(const Game *p) {
    Game *q = make(p->file);
    memcpy(q->memory, p->memory, Story::needs(p->file));
    memcpy(static_cast<void *>(&q->g), &p->g, sizeof p->g);
    return q;
}
void menu_free(Game *p) {
    free(p->memory);
    delete p;
}
// Bit 0: the player does not walk; bit 1: the world stands still.
int menu_frame(Game *p, int held, int pressed, const float *sticks, float seconds) {
    p->closed = p->chosen = p->moved = 0;
    const Input in{sticks[0], sticks[1], 0, 0, uint16_t(held), uint16_t(pressed)};
    const bool busy = menus_step(p->g.menus, p->story, in, seconds), hold = menus_hold(p->g.menus);
    if (!hold) p->story.tick(seconds);
    tell_all(p);
    return int(busy) | int(hold) << 1;
}
void menu_open(Game *p, int page, Form of) { menus_open(p->g.menus, Page(page), of); }
void menu_rests(Game *p, int sleeps) { p->g.menus.hours = {}, p->g.menus.hours.sleeps = sleeps, menus_open(p->g.menus, Page::REST); }
int menu_choice(Game *p) { return int(menus_choice(p->g.menus)); }
void menu_titled(Game *p) { p->g.menus.titled = true; p->g.menus.title_logo = true; }
void menu_set_title_logo(Game *p, int on) { p->g.menus.title_logo = on != 0; }
void menu_set_title_bg(Game *p, int on, uint16_t u, uint16_t v, uint8_t alpha) {
    p->g.menus.titled = on != 0;
    p->g.menus.title_u = u;
    p->g.menus.title_v = v;
    p->g.menus.title_alpha = alpha;
}
void menu_offers(Game *p, int go_on, int saves) { p->g.menus.can_go_on = go_on, p->g.menus.can_save = saves; }
void menu_title_saves(Game *p, int has_good, int best_pick) { menus_title_saves(p->g.menus, has_good != 0, uint8_t(best_pick)); }
void menu_title_listing(Game *p, int on) { p->g.menus.title_listing = on != 0; }
void menu_card(Game *p, int news) { menus_card(p->g.menus, play::CardNews(news)); }
// As the keeper would tell it: `founds` places for a save, seven numbers each: what, card, slot, number, seconds, level, place.
void menu_cards(Game *p, int news, int card, int slot, int need, const int32_t *found, int founds, const char *name) {
    play::CardView v{uint8_t(card), uint8_t(slot), uint8_t(founds), uint32_t(need), {}};
    for (int i = 0; i < founds; ++i, found += 7) {
        v.found[i] = {play::Found::What(found[0]), uint8_t(found[1]), uint8_t(found[2]), uint32_t(found[3]), 0, {{}, uint32_t(found[4]), Form(found[6]), uint16_t(found[5]), {}}};
        for (uint32_t k = 0; k < sizeof v.found[i].title.name && name[k]; ++k) v.found[i].title.name[k] = name[k]; // no zero at its end, if it is long
    }
    menus_card(p->g.menus, play::CardNews(news), v);
}
void menu_died(Game *p, int place, bool by_hand) { menus_died(p->g.menus, p->story, Form(place), by_hand); }
void menu_draw(const Game *p, const StyleHeader *style, const Hud *hud, Quads *q) {
    menus_draw(p->g.menus, p->story, *hud, *style, *q);
}
int menu_intact(const Game *p) {
    for (size_t i = 0; i < GUARD; ++i)
        if (p->g.before[i] != 0xa5 || p->g.after[i] != 0xa5) return 0;
    return 1;
}
// The same for the player: without what is only held or kept for drawing.
int menu_same(const Game *a, const Game *b) {
    if (memcmp(a->memory, b->memory, Story::needs(a->file))) return 0;
    const auto plain = [](const Game *p) {
        auto *m = static_cast<Menus *>(malloc(sizeof(Menus)));
        memcpy(static_cast<void *>(m), &p->g.menus, sizeof(Menus));
        m->before = 0, m->repeat = 0, m->still = 0, m->up = false;
        memset(static_cast<void *>(&m->text), 0, sizeof m->text);
        return m;
    };
    Menus *x = plain(a), *y = plain(b);
    const int same = !memcmp(x, y, offsetof(Menus, text));
    free(x), free(y);
    return same;
}
int menu_number(const Game *p, int which) {
    const Menus &m = p->g.menus;
    const State &s = *p->story.state;
    switch (which) {
    case 0: return int(m.page);
    case 1: return int(m.own);
    case 2: return m.at[0];
    case 3: return p->closed;
    case 4: return p->chosen;
    case 5: return p->moved;
    case 6: return int(m.breaks);
    case 7: return s.menu;
    case 8: return s.talk.who;
    case 9: return s.talk.speaking;
    case 10: return s.talk.answers;
    case 11: return m.notes;
    case 12: return m.list_count;
    case 13: return s.player.female;
    case 14: return s.player.race;
    case 15: return s.player.points;
    case 16: return s.player.level;
    case 17: return int(p->story.faults);
    case 18: return s.boxes;
    case 19: return m.part;
    case 20: return m.options.turning;
    case 21: return m.tab;
    case 22: return m.text.lines;
    case 23: return m.at[1];
    case 24: return m.scroll;
    case 25: return m.choosing;
    case 26: return s.pressed;
    case 27: return m.list_mine;
    case 28: return int(m.lock.phase);
    case 29: return m.lock.pins;
    case 30: return int(m.lock.pin * 100);
    case 31: return int((m.lock.span_from + m.lock.span_to) * 50);
    case 32: return int((m.lock.span_to - m.lock.span_from) * 50);
    case 33: return int(m.lock.turn * 100);
    case 34: return int(m.lock.health * 1000);
    case 35: return s.player.choices;
    case 36: return m.refused > 0;
    case 37: return m.ask;
    case 38: return m.visit;
    case 39: return menus_hears(m);
    case 40: return m.pick;
    case 41: return m.notes ? m.note[0].kind : -1;
    case 42: return m.notes ? m.note[0].what : 0;
    case 43: return m.notes ? int(m.note[0].number) : 0;
    case 44: return m.hack.phase;
    case 45: return m.hack.attempts;
    case 46: return m.hack.count;
    case 47: return m.hack.secret;
    case 48: return m.hack.last_like;
    case 49: return int(m.hack.removed);
    case 50: return m.hack.brackets;
    case 51: return m.hack.used;
    case 52: return m.hack.status;
    case 53: return m.hack.hist_count;
    case 54: return m.title_has_save;
    case 55: return m.title_listing;
    case 56: return m.title_save_pick;
    case 57: return m.card_from;
    case 58: return int(m.card);
    case 59: return s.player.behind;
    default: return -1;
    }
}
const char *menu_why(const Game *p) {
    static thread_local char text[128];
    menu::Words w(text, sizeof text);
    if (p->g.menus.refused > 0) menu::why(p->g.menus, w);
    return text;
}
const char *menu_name(const Game *p) { return p->story.state->player.name; }
void menu_rename(Game *p, const char *name) {
    char *to = p->story.state->player.name;
    memset(to, 0, 32);
    memcpy(to, name, strlen(name) < 31 ? strlen(name) : 31);
}
int menu_tag(const Game *p, int i) { return p->story.state->player.tags[i]; }
float menu_value(const Game *p, Form who, int v) { return p->story.value(who, v); }
const char *menu_use_here(const Game *p, int value, Form perk) { return perk ? menu::use_here(p->story, perk) : menu::use_here(value); }
// Words of the pages: an amount of money, the weight of a thing, the name of what a weapon takes, whether the text of a message is ours.
const char *menu_says(const Game *p, int what, Form f, int n) {
    static thread_local char text[512];
    menu::Words w(text, sizeof text);
    if (what == 3)
        if (const char *ours = p->g.menus.said ? menu::our_text(p->story, Form(p->g.menus.said)) : nullptr) w.add(ours);
    if (what == 0) menu::money_text(w, p->story, n);
    if (what == 1) menu::weight_text(w, p->story.weight_of(f));
    if (what == 2) w.add(p->story.name_of(menu::ammo_of(p->story, f)));
    return text;
}
int menu_perk(const Game *p, Form f) { return p->story.perks[p->story.index(f)]; }
int menu_count(const Game *p, Form who, Form item) { return p->story.count_of(who, item); }
int menu_give(Game *p, Form who, Form item, int n) { return p->story.give(who, item, n); }
void menu_enter(Game *p, Form place) { p->story.enter(place); }
void menu_activate(Game *p, Form what, Form by) { p->story.activate(what, by); }
int menu_activate_play(Game *p, Form what, Form by) { return menus_activate(p->g.menus, p->story, what, by); }
const char *menu_hack_word(const Game *p, int i) {
    static thread_local char buf[20];
    uint8_t len = 0;
    const char *w = menu::hack_word(p->g.menus.hack, i, len);
    if (!*w || len >= sizeof buf) return "";
    memcpy(buf, w, len);
    buf[len] = 0;
    return buf;
}
int menu_flags(const Game *p, Form f) { return p->story.is(f, Kind::PLACED) ? p->story.placed_now(f).flags : 0; }
float menu_exp(const Game *p) { return p->story.state->player.experience; }
void menu_set_value(Game *p, int v, float to) { p->story.set_value(menu::player_of(p->story), v, to); }
int menu_talk(Game *p, Form who, Form topic) { return p->story.talk_to(who, topic); }
void menu_touch(Game *p, Form what, Form who, int how) { p->story.touch(what, who, Story::Touch(how)); }
void menu_award(Game *p, float x) { p->story.award(x); }
void menu_wear_out(Game *p, Form who, Form item, float points) { p->story.wear_out(who, item, points); }
void menu_stands(Game *p, bool on) { p->story.stands = on; }
int menu_laid(const Game *p) { return p->story.state->laid; }
float menu_condition(const Game *p, Form who, Form item) { return p->story.condition(who, item); }
void menu_limb(Game *p, Form who, int limb, float points) { p->story.aims = true, p->story.hurt_limb(who, limb, points); }
float menu_hurt(Game *p, Form who, float x, Form by) { return p->story.hurt(who, x, by); }
// Only what a script of the file has: nothing else was looked at by `check`.
// False: no script of the file has it.
bool menu_run(Game *p, uint32_t code) {
    uint32_t i = 0;
    while (i < count(p->file, BLOCKS) && table<Block>(p->file, BLOCKS)[i].code != code) ++i;
    if (i == count(p->file, BLOCKS)) return false;
    Story::Run r{0, 0, 0, NO_INSTANCE, false};
    p->story.run(code, r);
    return true;
}
// Of a story of which only the file is known.
int menu_kind(const Game *p, Form f) { return f && f < count(p->file, FORMS) ? p->story.forms[f].kind : -1; }
Form menu_known(const Game *p, int which) { return table<Form>(p->file, KNOWN)[which]; }
void menu_ask(Game *p, int menu, int points) {
    if (menu == SPECIAL_MENU) p->story.state->attribute_points = uint16_t(points);
    p->story.open_menu(menu, menu == SPECIAL_MENU ? 0 : points);
}
void menu_message(Game *p, Form message) {
    const float values[2] = {12, 3};
    p->story.show_message(message, NO_INSTANCE, values, 2);
}
void menu_goals(Game *p, Form quest) { // all of them shown
    const Quest &q = table<Quest>(p->file, QUESTS)[p->story.index(quest)];
    for (int i = 0; i < q.goals; ++i) p->story.set_goal(quest, table<Goal>(p->file, GOALS)[q.first_goal + i].number, GOAL_SHOWN, true);
}
void menu_hold(Game *p, int controls) { p->story.state->player.held_controls = uint16_t(controls); }
void menu_say(Game *p, Form who, uint16_t line, uint8_t response) {
    p->story.state->speech[0] = {who, 0, 0, line, response, 0, 0, 0.0f, {}};
    p->story.state->speeches = 1;
}
void menu_set_goal(Game *p, Form quest, int n, int flag, int on) { p->story.set_goal(quest, n, flag, on != 0); }
int menu_set_stage(Game *p, Form quest, int n) { return p->story.set_stage(quest, n); }
void menu_set_quiet(Game *p, int on) { p->g.menus.quiet = on != 0; }
void menu_set_hints(Game *p, int on) { p->g.menus.options.hints = on != 0; }
void menu_set_page(Game *p, int page) { p->g.menus.page = Page(page); }
// The rule of the quick key with what the story itself says of an aid (Story::heals), against the shortened way of menus_cure: `times` bags of up to
// twelve aids of the file, health and both skills by chance. How many differ; `picked` counts those for which there was something to take.
int menu_cure_differs(Game *p, uint32_t seed, int times, int *picked) {
    Story &all = p->story;
    State &s = *all.state;
    const Form me = menu::player_of(all);
    const auto next = [&seed](uint32_t below) { return (seed = seed * 1664525u + 1013904223u) / 65536u % below; };
    const auto wanted = [&all](Form item, int has) {
        const Recipe *r = table<Recipe>(all.file, RECIPES);
        const uint16_t *pair = table<uint16_t>(all.file, LINKS);
        for (uint32_t i = 0; i < count(all.file, RECIPES); ++i)
            for (int k = 0; !r[i].level && k < r[i].takes; ++k)
                if (pair[r[i].first + 2 * k] == item && has <= pair[r[i].first + 2 * k + 1]) return true;
        return false;
    };
    static Form aids[4096];
    uint32_t known = 0;
    for (Form f = 1; f < count(all.file, FORMS) && known < 4096; ++f)
        if (const Item *it = all.is(f, Kind::ITEM) ? all.item(f) : nullptr; it && it->type == ITEM_AID) aids[known++] = f;
    int differ = 0;
    for (int n = 0; n < times && known; ++n) {
        s.held = 0;
        for (uint32_t i = 1 + next(12); i; --i) s.item[s.held++] = {me, aids[next(known)], uint16_t(1 + next(4)), 0, 0};
        all.set_value(me, MEDICINE, float(next(101)));
        all.set_value(me, SURVIVAL, float(next(101)));
        all.change_damage(me, HEALTH, -1e9f); // well again, and then hurt by some
        all.change_damage(me, HEALTH, float(next(uint32_t(all.health_most(me)))));
        const float lost = all.health_most(me) - all.value(me, HEALTH) - all.still_heals();
        Form best = 0;
        float most = 0;
        for (int i = 0; i < s.held; ++i) {
            const Form f = s.item[i].item;
            const float heals = all.has_room(f) ? all.heals(f) : 0;
            const float good = heals <= 0 ? 0 : heals <= lost + 10 ? heals : lost - heals * 0.5f;
            if (good > most && !wanted(f, s.item[i].count)) most = good, best = f;
        }
        *picked += best != 0;
        differ += best != menus_cure(all);
    }
    return differ;
}
int menu_mend(Game *p, Form item) { return p->story.mendable(item) ? p->story.mend(item), 1 : 0; }
Form menu_selected(const Game *p) { return p->g.menus.at[0] < p->g.menus.list_count ? p->g.menus.list[p->g.menus.at[0]] : Form(0); }
play::Quick *menu_quick(Game *p) { return &p->g.menus.quick; }
int menu_quick_goes(const Game *p, Form hand, int way) { return play::quick_goes(p->g.menus.quick, p->story, hand, way); }
void menu_quick_book(Game *p, Form weapon) { play::quick_book(p->g.menus.quick, weapon); }
int menu_quick_choose(Game *p, Form thing) { return play::quick_choose(p->g.menus.quick, p->story, thing) ? 1 : 0; }
void menu_quick_right(Game *p) { play::quick_right(p->g.menus.quick, p->story); }
int menu_use(Game *p, Form item) {
    const Form me = menu::player_of(p->story);
    const int before = p->story.count_of(me, item);
    p->story.use(item);
    return p->story.count_of(me, item) < before ? 1 : 0;
}
} // extern "C"
