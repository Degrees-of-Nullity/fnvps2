// Which line somebody says, lines said in passing, and conversations with the player.
#include "story.h"
#include <string.h>

namespace story {

enum LineState : uint8_t { SAID = 1, SPENT = 2 }; // said before; said, and it is one of those said only once

bool Story::dim() const {
    return value(t<Form>(KNOWN)[PLAYER], INTELLIGENCE) <= t<float>(SETTINGS)[DIM_INTELLIGENCE];
}

static float hours(const Story &g) {
    const Form days = table<Form>(g.file, KNOWN)[DAYS];
    return g.is(days, Kind::GLOBAL) ? g.globals[g.index(days)] * 24 : 0;
}

bool Story::can_say(Form who, Form to, uint16_t line) {
    const Line &l = t<Line>(LINES)[line];
    const State &s = *state;
    if (l.flags & LINE_ONCE && lines[line] & SPENT) return false;
    if (l.flags & (LINE_DIM | LINE_BRIGHT) && dim() != ((l.flags & LINE_DIM) != 0)) return false;
    if (l.flags & LINE_ONCE_A_DAY)
        for (int i = 0; i < s.today; ++i)
            if (s.said_today[i].who == who && s.said_today[i].line == line && hours(*this) - s.said_today[i].hour < t<float>(SETTINGS)[SAY_ONCE_HOURS]) return false;
    const Form base = base_of(who);
    if (l.speaker && !same(l.speaker, base)) return false;
    if (!is(l.quest, Kind::QUEST) || !(quest_now(l.quest).flags & RUNNING)) return false;
    if (!l.speaker && !(l.flags & LINE_NAMED) && is(base, Kind::PERSON)) {
        const Form voice = t<Person>(PERSONS)[index(base)].voice;
        if (voice && forms[voice].flags & VOICE_NAMED_ONLY) return false;
    }
    return holds(t<Quest>(QUESTS)[index(l.quest)].condition, who, to) && holds(l.condition, who, to);
}

// True while the sentence of `who` waits for its recording: the console said before this tick that something of it is still to be heard (39.1), and it has
// not waited for longer than `VOICE_LATE` (39.2). Its own time stands still meanwhile; the wait counts its seconds. Who is dead is not waited for.
bool Story::waits_for_voice(Form who, bool with_player, float seconds) {
    if (!(voice_left > 0.0f) || voice_who != who || voice_with_player != with_player || placed_now(who).flags & DEAD) return false;
    voice_waited += seconds;
    return voice_waited < VOICE_LATE;
}

// The first line of the topic that `who` can say; one of them by chance where several lines of chance stand together.
int Story::choose_line(Form who, Form to, Form topic, Form answers_to, bool talking) {
    if (!is(topic, Kind::TOPIC)) return -1;
    const Topic &o = t<Topic>(TOPICS)[index(topic)];
    const uint16_t *order = t<uint16_t>(ORDER) + o.first_line;
    const Line *all = t<Line>(LINES);
    for (int i = 0; i < o.lines;) {
        int end = i + 1;
        if (all[order[i]].flags & LINE_RANDOM)
            while (end < o.lines && !(all[order[end - 1]].flags & LINE_RANDOM_END) && all[order[end]].flags & LINE_RANDOM) ++end;
        int found = -1, chances = 0;
        for (; i < end; ++i) {
            const Line &l = all[order[i]];
            if (talking && l.type != CONVERSATION) continue;
            if (answers_to) {
                bool answers = false;
                const Form *a = t<Form>(LINKS) + l.first_link + l.choices + l.learned + l.follows;
                for (int k = 0; k < l.answers; ++k) answers |= a[k] == answers_to;
                if (!answers || (!talking && l.type != TOPIC)) continue;
            }
            // Each of n is kept with 1 in n: so all have the same chance, without a list of them.
            if (can_say(who, to, order[i]) && (++chances == 1 || random(chances) == 0)) found = order[i];
        }
        if (found >= 0) return found;
    }
    return -1;
}

void Story::mark_said(Form who, uint16_t line, bool always) {
    const Line &l = t<Line>(LINES)[line];
    if (l.flags & LINE_ONCE) lines[line] |= SAID | SPENT;
    if (always) lines[line] |= SAID;
    if (!(l.flags & LINE_ONCE_A_DAY)) return;
    State &s = *state;
    int i = 0;
    while (i < s.today && !(s.said_today[i].who == who && s.said_today[i].line == line)) ++i;
    if (i == s.today && s.today < LOOKED) ++s.today;
    if (i == LOOKED) { // the oldest one goes
        i = 0;
        for (int k = 1; k < LOOKED; ++k)
            if (s.said_today[k].hour < s.said_today[i].hour) i = k;
    }
    s.said_today[i] = {who, line, hours(*this)};
}

float Story::response_seconds(Form who, uint16_t line, int response, uint32_t *clip) const {
    const Line &l = t<Line>(LINES)[line];
    if (clip) *clip = NO_CLIP;
    if (response >= l.responses) return 1.1f;
    const Response &r = t<Response>(RESPONSES)[l.first_response + response];
    const Form base = base_of(who), voice = is(base, Kind::PERSON) ? t<Person>(PERSONS)[index(base)].voice : Form(0);
    const Voiced *v = t<Voiced>(VOICED) + r.first_voice;
    const Voiced *found = nullptr;
    for (int i = 0; i < r.voices; ++i)
        if (v[i].voice == voice || (!v[i].voice && !found)) found = &v[i];
    if (found && found->seconds > 0) {
        if (clip) *clip = found->clip;
        return found->seconds;
    }
    int letters = 0; // without a voice: as long as it takes to read
    for (const char *c = text(file, r.text); *c; ++c) ++letters;
    return 1.1f + float(letters) / 16;
}

void Story::learn(const Line &l) {
    const Form *more = t<Form>(LINKS) + l.first_link + l.choices;
    for (int i = l.learned - 1; i >= 0; --i) {
        const Form f = more[i];
        State &s = *state;
        bool known = false;
        for (int k = 0; k < s.learned; ++k) known |= s.learned_topics[k] == f;
        if (known || !is(f, Kind::TOPIC)) continue;
        if (s.learned == LEARNED) --s.learned;
        memmove(s.learned_topics + 1, s.learned_topics, s.learned * sizeof s.learned_topics[0]);
        s.learned_topics[0] = f;
        ++s.learned;
        tell("topic_added", f);
    }
}

// --- lines said in passing ---

void Story::say(Form who, Form to, Form topic, How how) {
    const bool asked = how == ASKED;
    State &s = *state;
    const Form last = t<Form>(KNOWN)[DEATH_LINE];
    if (!visible(who) || (placed_now(who).flags & DEAD && topic != last)) {
        if (asked) later(who, SAY_TO_DONE, topic);
        return;
    }
    for (int i = 0; i < s.speeches; ++i) // is saying it
        if (s.speech[i].who == who && s.speech[i].topic == topic && s.speech[i].how == ASKED) return;
    const int line = choose_line(who, to, topic);
    if (line < 0) {
        tell("no_line", who, topic);
        if (asked) later(who, SAY_TO_DONE, topic);
        return;
    }
    begin_speech(who, to, topic, uint16_t(line), how);
}

void Story::begin_speech(Form who, Form to, Form topic, uint16_t line, How how, const Speech *last) {
    State &s = *state;
    for (int i = 0; i < s.speeches; ++i)
        if (s.speech[i].who == who) cut(i--);
    if (s.speeches == SPEECHES) {
        ++faults;
        cut(0);
    }
    mark_said(who, line, false);
    uint32_t clip;
    const float seconds = response_seconds(who, line, 0, &clip);
    Speech &now = s.speech[s.speeches++];
    now = {who, to, topic, line, 0, how, 0, seconds, {}};
    if (last) {
        memcpy(now.earlier, last->earlier, sizeof now.earlier);
        now.earlier[last->before] = last->topic;
        now.before = uint16_t(last->before + 1);
    }
    const Line &l = t<Line>(LINES)[line];
    tell("line_started", who, l.form);
    want(Do::SPEAK, who, l.form, 0, seconds, clip, line);
    asked_voice(who, false, clip);
    Run r{who, to, 0, NO_INSTANCE, false};
    run(l.begin, r);
    if (l.flags & LINE_RUNS_AT_ONCE) {
        Run again{who, to, 0, NO_INSTANCE, false};
        run(l.end, again);
    }
}

void Story::say_at_once(Form who, Form line) {
    if (!is(line, Kind::LINE)) return;
    const Line &l = t<Line>(LINES)[index(line)];
    mark_said(who, index(line), false);
    Run begin{who, t<Form>(KNOWN)[PLAYER], 0, NO_INSTANCE, false}, end = begin;
    run(l.begin, begin);
    run(l.end, end);
}

void Story::cut(int i) {
    State &s = *state;
    const Speech gone = s.speech[i];
    s.speech[i] = s.speech[--s.speeches];
    tell("line_cut", gone.who, t<Line>(LINES)[gone.line].form);
    want(Do::HUSH, gone.who);
}

void Story::end_speech(int i) {
    State &s = *state;
    const Speech over = s.speech[i];
    s.speech[i] = s.speech[--s.speeches];
    const Line &l = t<Line>(LINES)[over.line];
    tell("line_ended", over.who, l.form);
    want(Do::HUSH, over.who);
    if (!(l.flags & LINE_RUNS_AT_ONCE)) {
        Run r{over.who, over.to, 0, NO_INSTANCE, false};
        run(l.end, r);
    }
    if (over.how == ASKED) {
        events_of(over.who, SAY_TO_DONE, over.topic, 0, over.topic);
    } else if (over.how == TALKING) {
        answer(over);
    } else if (over.topic == t<Form>(KNOWN)[GREETING]) {
        learn(l);
        if (is(over.who, Kind::PLACED)) placed_now(over.who).flags |= TALKED;
    }
}

// Two people talk with each other: what the line leads on to is said by the one who listened. NVForever's order: a line that follows, else one of
// the topics that it leads to, by chance, but none that they had before.
void Story::answer(const Speech &last) {
    State &s = *state;
    const Form who = last.to, to = last.who;
    const Line &l = t<Line>(LINES)[last.line];
    if (l.type != CONVERSATION || (l.flags & LINE_GOODBYE && !l.choices && !l.follows) || last.before + 1 >= LINES_MOST) return;
    const Form both[2] = {who, to};
    for (const Form one : both) {
        if (!person(one) || one == t<Form>(KNOWN)[PLAYER] || !visible(one) || placed_now(one).flags & (DEAD | ASLEEP) || s.talk.who == one) return;
        for (int i = 0; i < s.speeches; ++i) // the end of the line had them say something else
            if (s.speech[i].who == one) return;
    }
    if (near(placed_now(who).place) != near(placed_now(to).place)) return;
    const Form *links = t<Form>(LINKS) + l.first_link, *next = links + l.choices + l.learned;
    for (int i = 0; i < l.follows; ++i) {
        const uint16_t n = is(next[i], Kind::LINE) ? index(next[i]) : uint16_t(0);
        if (is(next[i], Kind::LINE) && t<Line>(LINES)[n].type == CONVERSATION && can_say(who, to, n)) return begin_speech(who, to, t<Line>(LINES)[n].topic, n, TALKING, &last);
    }
    const Topic &said = t<Topic>(TOPICS)[index(last.topic)];
    int found = -1, chances = 0;
    Form about = 0;
    for (int i = 0; i < l.choices + said.linked; ++i) {
        const Form topic = i < l.choices ? links[i] : t<Form>(LINKS)[said.first_linked + i - l.choices];
        bool had = topic == last.topic;
        for (int k = 0; k < last.before; ++k) had |= last.earlier[k] == topic;
        const int line = had ? -1 : choose_line(who, to, topic, i < l.choices ? Form(0) : last.topic, true);
        if (line >= 0 && (++chances == 1 || random(chances) == 0)) found = line, about = topic;
    }
    if (found >= 0) begin_speech(who, to, about, uint16_t(found), TALKING, &last);
}

void Story::speech_goes_on(float seconds) {
    State &s = *state;
    // By who speaks, not by place in the list: what a line does when it ends may start and cut others.
    Form speakers[SPEECHES];
    const int n = s.speeches;
    for (int i = 0; i < n; ++i) speakers[i] = s.speech[i].who;
    for (int k = 0; k < n; ++k) {
        int i = 0;
        while (i < s.speeches && s.speech[i].who != speakers[k]) ++i;
        if (i == s.speeches) continue;
        Speech &p = s.speech[i];
        if (!visible(p.who) || (placed_now(p.who).flags & DEAD && p.topic != t<Form>(KNOWN)[DEATH_LINE])) {
            cut(i);
            continue;
        }
        const float own = p.left;
        p.left -= seconds;
        // Its recording is still to be heard in this picture: the picture's time is given back, so its own time stands still (39.1)
        if (p.left <= 1e-5f && waits_for_voice(p.who, false, seconds)) {
            p.left = own > 0.0f ? own : 0.0f;
            continue;
        }
        const Line &l = t<Line>(LINES)[p.line];
        while (p.left <= 1e-5f && ++p.response < l.responses) {
            uint32_t clip;
            const float more = response_seconds(p.who, p.line, p.response, &clip);
            p.left += more;
            want(Do::SPEAK, p.who, l.form, p.response, more, clip, p.line);
            asked_voice(p.who, false, clip);
        }
        if (p.left <= 1e-5f) end_speech(i);
    }
}

// --- conversations with the player ---

bool Story::talk_to(Form who, Form topic) {
    State &s = *state;
    const Form me = t<Form>(KNOWN)[PLAYER], greeting = t<Form>(KNOWN)[GREETING];
    if (s.talk.who || !visible(who) || !person(who) || placed_now(who).flags & (DEAD | ASLEEP)) return false;
    const Form first = topic ? topic : greeting;
    for (int i = 0; i < s.speeches; ++i) // still greeting
        if (s.speech[i].who == who && s.speech[i].topic == greeting && s.speech[i].how == IN_PASSING) return true;
    const int line = choose_line(who, me, first);
    if (line < 0) {
        tell("no_line", who, first);
        return false;
    }
    for (int i = 0; i < s.speeches; ++i) // and whoever talks with them has nobody to talk with any more
        if (s.speech[i].who == who || (s.speech[i].how == TALKING && s.speech[i].to == who)) cut(i--);
    if (first == greeting && t<Line>(LINES)[line].flags & LINE_GOODBYE) { // said in passing; there is nothing to talk about
        say(who, me, greeting, IN_PASSING);
        return true;
    }
    memset(static_cast<void *>(&s.talk), 0, sizeof s.talk);
    s.talk.who = who;
    placed_now(who).flags |= TALKED;
    tell("dialogue_started", who, first);
    want(Do::TALK, who);
    speak(who, first, uint16_t(line));
    return true;
}

void Story::speak(Form who, Form topic, uint16_t line) {
    Talk &k = state->talk;
    mark_said(who, line, true);
    k.topic = topic;
    k.line = line;
    k.response = 0;
    k.answers = 0;
    k.speaking = 1;
    ++k.said;
    const Line &l = t<Line>(LINES)[line];
    tell("line_started", who, l.form);
    say_response();
    const Form me = t<Form>(KNOWN)[PLAYER];
    Run r{who, me, 0, NO_INSTANCE, false};
    run(l.begin, r);
    if (l.flags & LINE_RUNS_AT_ONCE) {
        Run again{who, me, 0, NO_INSTANCE, false};
        run(l.end, again);
    }
    look_ahead();
}

void Story::say_response() {
    Talk &k = state->talk;
    uint32_t clip;
    const float seconds = response_seconds(k.who, k.line, k.response, &clip);
    k.left += seconds;
    want(Do::SPEAK, k.who, t<Line>(LINES)[k.line].form, k.response, seconds, clip, k.line);
    asked_voice(k.who, true, clip);
}

void Story::skip() {
    Talk &k = state->talk;
    if (!k.who || k.speaking != 1) return;
    k.left = 0;
    if (voice_with_player && voice_who == k.who) voice_who = 0; // nobody waits for what the player does not want to hear (39.2)
}

void Story::talk_goes_on(float seconds) {
    Talk &k = state->talk;
    if (!k.who) return;
    if (!visible(k.who) || (placed_now(k.who).flags & DEAD && k.speaking != 1)) return end_talk();
    if (k.speaking == 2) return after_line(); // a menu had been in the way
    if (k.speaking != 1) return;
    const float own = k.left;
    k.left -= seconds; // as ever: where nothing is waited for, a skipped sentence leaves the next one this much shorter
    // Its recording is still to be heard in this picture: the picture's time is given back, so its own time stands still (39.1)
    if (k.left <= 1e-5f && waits_for_voice(k.who, true, seconds)) return void(k.left = own > 0.0f ? own : 0.0f);
    const Line &l = t<Line>(LINES)[k.line];
    while (k.left <= 1e-5f && k.response + 1 < l.responses) {
        ++k.response;
        say_response();
    }
    if (k.left <= 1e-5f) line_over();
}

bool Story::ends(Form who, Form topic, uint16_t line) {
    const Line &l = t<Line>(LINES)[line];
    if (l.flags & LINE_GOODBYE || topic != t<Form>(KNOWN)[FAREWELL]) return l.flags & LINE_GOODBYE;
    if (follow_up(who, line) >= 0) return false;
    for (int i = 0; i < l.choices; ++i)
        if (choose_line(who, t<Form>(KNOWN)[PLAYER], t<Form>(LINKS)[l.first_link + i]) >= 0) return false;
    return true;
}

int Story::follow_up(Form who, uint16_t line) {
    const Line &l = t<Line>(LINES)[line];
    const Form *next = t<Form>(LINKS) + l.first_link + l.choices + l.learned;
    for (int i = 0; i < l.follows; ++i) {
        if (!is(next[i], Kind::LINE)) continue;
        const uint16_t n = index(next[i]);
        if (l.choices && t<Line>(LINES)[n].flags & LINE_GOODBYE) continue;
        if (can_say(who, t<Form>(KNOWN)[PLAYER], n)) return n;
    }
    return -1;
}

void Story::line_over() {
    Talk &k = state->talk;
    const Form who = k.who;
    const uint16_t line = k.line;
    const uint8_t said = k.said;
    const Line &l = t<Line>(LINES)[line];
    k.speaking = 3; // its results run; nothing may go on meanwhile
    k.left = 0;
    tell("line_ended", who, l.form);
    want(Do::HUSH, who);
    if (!(l.flags & LINE_RUNS_AT_ONCE)) {
        Run r{who, t<Form>(KNOWN)[PLAYER], 0, NO_INSTANCE, false};
        run(l.end, r);
    }
    learn(l);
    if (k.who != who || k.said != said) return; // a script led on
    if (ends(who, k.topic, line) || !visible(who) || placed_now(who).flags & DEAD) return end_talk();
    k.speaking = 2;
    if (!state->menu && !state->boxes) after_line();
}

void Story::after_line() {
    Talk &k = state->talk;
    const int next = follow_up(k.who, k.line);
    if (next >= 0) return speak(k.who, t<Line>(LINES)[next].topic, uint16_t(next));
    answers_to_come(k);
    for (int i = 0; i < k.answers; ++i) tell("choice", t<Line>(LINES)[k.answer[i].line].form, k.answer[i].dark);
    if (!k.answers) return end_talk();
    tell("choices_offered", k.who, k.answers);
    want(Do::ANSWERS, k.who);
}

// The answers to the line that was said, in their order. The talk gets them; a copy of it gets them to look ahead (`look_ahead`). Nothing is told.
void Story::answers_to_come(Talk &k) {
    const Line &l = t<Line>(LINES)[k.line];
    k.speaking = 0;
    k.answers = 0;
    // What can be said now, in this order: the more important topic first, then the one learned last, then as in the file.
    struct Candidate { Form topic; uint8_t answers; uint8_t learned; };
    Candidate c[256];
    int n = 0;
    const auto add = [&](Form topic, bool answers, int learned) {
        for (int i = 0; i < n; ++i)
            if (c[i].topic == topic) return;
        if (n < 256 && is(topic, Kind::TOPIC)) c[n++] = {topic, answers, uint8_t(learned)};
    };
    const Topic *topics = t<Topic>(TOPICS);
    const Form *links = t<Form>(LINKS);
    const Topic &said = topics[index(k.topic)];
    const bool own = l.choices > 0;
    if (own) {
        for (int i = 0; i < l.choices; ++i) add(links[l.first_link + i], false, 255);
    } else {
        for (uint32_t i = 0; i < count(file, TOPICS); ++i)
            if (topics[i].type & TOPIC_TOP) add(topics[i].form, false, 255);
        for (int i = 0; i < state->learned; ++i) add(state->learned_topics[i], false, i);
    }
    for (int i = 0; i < said.linked; ++i) add(links[said.first_linked + i], true, 255);
    const auto before = [&](const Candidate &a, const Candidate &b) {
        const Topic &x = topics[index(a.topic)], &y = topics[index(b.topic)];
        if (x.priority != y.priority) return x.priority > y.priority;
        if (own) return false; // as they stand
        if (a.learned != b.learned) return a.learned < b.learned;
        return index(a.topic) < index(b.topic);
    };
    for (int i = 1; i < n; ++i) // few, and nearly in order
        for (int j = i; j > 0 && before(c[j], c[j - 1]); --j) {
            const Candidate w = c[j];
            c[j] = c[j - 1];
            c[j - 1] = w;
        }
    for (int i = 0; i < n; ++i) offer(k, c[i].topic, c[i].answers);
    if (own || way_out_of(k) >= 0) return;
    // The story's own farewell, where no answer ends the talk. When there are as many answers as there can be, the last makes room for it (law 39.6).
    const bool full = k.answers == ANSWERS;
    if (full) --k.answers;
    offer(k, t<Form>(KNOWN)[FAREWELL], false);
    if (full) k.answers = ANSWERS; // the farewell, or who has none: what was there
}

// What `topic` has to say now, as one of the answers; `answers`: it answers the topic of the talk.
void Story::offer(Talk &k, Form topic, bool answers) {
    if (k.answers == ANSWERS) return;
    const Form me = t<Form>(KNOWN)[PLAYER];
    for (int i = 0; i < k.answers; ++i)
        if (k.answer[i].topic == topic) return;
    const int line = choose_line(k.who, me, topic, answers ? k.topic : Form(0));
    if (line < 0) return;
    const Line &l = t<Line>(LINES)[line];
    const bool dark = l.flags & LINE_DARK || (lines[line] & SAID && !(l.flags & LINE_REFUSAL));
    k.answer[k.answers++] = {topic, uint16_t(line), dark, ends(k.who, topic, uint16_t(line)), 0};
}

const char *Story::answer_text(int i) const {
    const Talk &k = state->talk;
    if (i < 0 || i >= k.answers) return "";
    const Line &l = t<Line>(LINES)[k.answer[i].line];
    return text(file, l.prompt ? l.prompt : t<Topic>(TOPICS)[index(k.answer[i].topic)].name);
}

bool Story::answered(int i) const {
    const Talk &k = state->talk;
    return i >= 0 && i < k.answers && lines[k.answer[i].line] & SAID;
}

// CIRCLE's way out of the talk (39.4): while the answers are shown, the first one that ends the talk and does nothing else, which CIRCLE takes as CROSS
// would; -1: there is none.
int Story::way_out() const {
    const Talk &k = state->talk;
    return !k.who || k.speaking ? -1 : way_out_of(k);
}

int Story::way_out_of(const Talk &k) const {
    for (int i = 0; i < k.answers; ++i)
        if (k.answer[i].ends && !(t<Line>(LINES)[k.answer[i].line].flags & LINE_ACTS)) return i;
    return -1;
}

// Once a line begins: whether CIRCLE can leave the talk when the line is over, as things stand now (what the line does at its end may change that).
// The answers are made once more, for a copy of the talk, as they would be made then: nothing is told, no number drawn and no run counted, so
// nothing of the game changes by it. The dice, the count of runs and that of faults are put back: a frame that has run out of runs counts
// the look as none.
void Story::look_ahead() {
    const Talk &k = state->talk;
    const uint32_t dice = state->dice, counted = runs, faulted = faults;
    way_ahead = false;
    Talk trial = k;
    for (int gone = 0; gone < LINES_MOST; ++gone) {
        if (ends(trial.who, trial.topic, trial.line)) break; // the talk is over after this line: there is nothing to leave
        const int next = follow_up(trial.who, trial.line);
        if (next < 0) {
            answers_to_come(trial);
            way_ahead = way_out_of(trial) >= 0;
            break;
        }
        trial.topic = t<Line>(LINES)[next].topic, trial.line = uint16_t(next);
    }
    state->dice = dice, runs = counted, faults = faulted;
}

void Story::choose(int i) {
    Talk &k = state->talk;
    if (!k.who || k.speaking || i < 0 || i >= k.answers) return;
    const Answer a = k.answer[i];
    const Line &l = t<Line>(LINES)[a.line];
    tell("choice_made", k.who, l.form);
    if (l.challenge) count_stat(value(t<Form>(KNOWN)[PLAYER], l.challenge - 1) >= l.needed ? 12 : 31, 1);
    k.left = 0;
    speak(k.who, a.topic, a.line);
}

void Story::end_talk() {
    const Form who = state->talk.who;
    memset(static_cast<void *>(&state->talk), 0, sizeof state->talk);
    tell("dialogue_ended", who);
    want(Do::TALK_OVER, who);
}

} // namespace story
