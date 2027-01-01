// The observer (watch.h) and the comparison of two games, for watch.rs.
#include "watch.h"
#include <string.h>

using story::Form;

extern "C" {
Watcher *watch_new() { return new Watcher(); }
void watch_free(Watcher *w) { delete w; }
// How many alarms there are after this picture.
int watch_step(Watcher *w, const Playing *p, float seconds, float now) {
    w->errand = p->bot.at;
    w->step(p, seconds, now);
    return int(w->alarms.size());
}
const char *watch_alarm(const Watcher *w, int i) { return w->alarms[size_t(i)].c_str(); }

// The place `i` in the state in which two games of one file differ, in words; its length, or 0: there are no more. `skip`: differences to leave out first.
int watch_differs(const Playing *a, const Playing *b, int skip, char *out, int size) {
    const story::Story &s = a->game.story, &t = b->game.story;
    const auto *x = reinterpret_cast<const uint8_t *>(s.state), *y = reinterpret_cast<const uint8_t *>(t.state);
    struct Part { const char *name; const void *at; size_t each, count; };
    const auto n = [&](story::Table k) { return size_t(story::count(s.file, k)); };
    const Part parts[] = {
        {"quest", s.quests, sizeof *s.quests, n(story::QUESTS)}, {"goal", s.goals, 1, n(story::GOALS)}, {"placed", s.placed, sizeof *s.placed, n(story::PLACED)},
        {"person", s.persons, sizeof *s.persons, size_t(s.persons_count)}, {"global", s.globals, 4, n(story::GLOBALS)}, {"variable", s.variables, 4, s.file->variables}, {"line", s.lines, 1, n(story::LINES)},
        {"last_run", s.last_run, 4, n(story::INSTANCES)}, {"passed", s.passed, 4, n(story::INSTANCES)}, {"stages", s.stages, 4, (n(story::STAGES) + 31) / 32}, {"perk", s.perks, 1, n(story::PERKS)}};
    const uint32_t all = story::Story::needs(s.file);
    for (uint32_t i = 0; i < all; ++i) {
        if (x[i] == y[i]) continue;
        const char *name = "state";
        size_t which = 0, field = i & ~3u, end = field + 4;
        for (const Part &p : parts) {
            const size_t from = size_t(static_cast<const uint8_t *>(p.at) - x);
            if (i < from || i >= from + p.each * p.count) continue;
            name = p.name, which = (i - from) / p.each, field = (i - from) % p.each, end = from + (which + 1) * p.each;
        }
        if (!skip--) {
            Form f = 0;
            if (!strcmp(name, "placed")) f = story::table<story::Placed>(s.file, story::PLACED)[which].form;
            if (!strcmp(name, "person")) f = s.persons[which].placed;
            if (!strcmp(name, "quest")) f = story::table<story::Quest>(s.file, story::QUESTS)[which].form;
            return snprintf(out, size_t(size), "%s %zu (%08x) byte %zu: %d, %d", name, which, f ? s.forms[f].id : 0, field, x[i], y[i]);
        }
        i = uint32_t(end) - 1;
    }
    return 0;
}
} // extern "C"
