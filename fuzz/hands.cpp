// The player's hands: the input becomes sticks and buttons in Kilnlight, and after every picture the laws are asked. The first byte says from
// which calm moment of the player of code's own way through the game it goes on; then 7 bytes for each piece: how long, both sticks, the buttons.
// With SEEDS=<folder> it writes what the player of code itself does from each of these moments, to begin from.
#include "fuzz.h"
#include "../converter/crates/corecheck/src/shim_laws.cpp"
#include "save.h"

#include <filesystem>

extern "C" uint32_t playing_digest(const Playing *p);

namespace {

using play::Errand;

struct Hold {
    uint8_t pictures; // 1 more, up to 16
    int8_t walk[2], look[2];
    uint8_t held[2];
};
static_assert(sizeof(Hold) == 7);

Input input_of(const Hold &h, uint16_t &before) {
    const uint16_t held = uint16_t(h.held[0] | h.held[1] << 8);
    const auto axis = [](int8_t v) { return v < -127 ? -1.0f : float(v) / 127.0f; };
    const Input in{axis(h.walk[0]), axis(h.walk[1]), axis(h.look[0]), axis(h.look[1]), held, uint16_t(held & ~before)};
    before = held;
    return in;
}

constexpr int MOST = 400; // pictures of one input: 13 seconds

struct Moment { // empty save: a new game
    std::vector<uint8_t> save;
    int errand;
};
struct World {
    Set files = kilnlight();
    std::vector<uint8_t> errands = file_of("ERRANDS.DAT");
    std::vector<Moment> moments;
    const Errand *list() const { return reinterpret_cast<const Errand *>(errands.data()); }
    int count() const { return int(errands.size() / sizeof(Errand)); }
};

std::vector<uint8_t> save_of(const Playing *p) {
    const uint32_t state = story::Story::needs(p->game.story.file);
    const Block to(play::save_most(state)), work(state);
    static std::vector<uint32_t> table(LZ4_TABLE);
    const uint32_t n = play::save_make(p->game, p->saves.story, to.at(), work.at(), table.data());
    return {to.at(), to.at() + n};
}
Playing *from(const World &w, const Moment &m, int errands) {
    Playing *p = w.files.game(w.list() + m.errand, errands);
    if (m.save.empty()) return p;
    const Block save(m.save.data(), uint32_t(m.save.size()));
    playing_take(p, save.at());
    return p;
}

// What the player of code does, as hands can do it.
Hold hands_of(Playing *p) {
    if (p->game.travels) playing_load(p); // as playing_step does it, before the bot thinks
    const Input in = play::bot_step(p->bot, p->game, PICTURE);
    const uint16_t held = in.held | in.pressed;
    const auto axis = [](float v) { return int8_t(lrintf((v < -1 ? -1 : v > 1 ? 1 : v) * 127)); };
    return {0, {axis(in.move_x), axis(in.move_y)}, {axis(in.look_x), axis(in.look_y)}, {uint8_t(held), uint8_t(held >> 8)}};
}

World &world() {
    static World w;
    if (!w.moments.empty()) return w;
    w.moments.push_back({{}, 0});
    Playing *p = from(w, w.moments[0], w.count());
    uint16_t before = 0;
    for (int i = 0, last = 0, then = 0; i < 30 * 400 && p->bot.at < w.count(); ++i) {
        const Input in = input_of(hands_of(p), before);
        const char *wrong = playing_step(p, &in, nullptr, PICTURE);
        if (wrong || p->bot.failed) fprintf(stderr, "the player of code is stuck at errand %d, picture %d: %s\n", p->bot.at, i, wrong ? wrong : "it does not get there"), exit(3);
        if ((p->bot.at != last || i - then >= 150) && p->bot.at < w.count() && !p->game.travels && play::save_can(p->game)) w.moments.push_back({save_of(p), last = p->bot.at}), then = i;
    }
    playing_free(p);
    fprintf(stderr, "%zu moments to go on from\n", w.moments.size());
    return w;
}

struct Watch { // what must be asked over several pictures
    std::vector<uint8_t> dead_fights;
};

void laws(const Playing *p, Watch &w) {
    const play::Game &g = p->game;
    const story::Story &s = g.story;
    const Player &me = g.me;
    LAW(me.feet[0] - me.feet[0] == 0 && me.feet[1] - me.feet[1] == 0 && me.feet[2] - me.feet[2] == 0 && me.yaw - me.yaw == 0 && me.pitch - me.pitch == 0, "the player is nowhere");
    if (g.room) { // tests/playing.rs, lawful()
        const float far[2][2] = {{420, 300}, {480, 380}}, past = me.feet[2] > 100 ? 45.0f : 0.0f;
        const float *f = far[g.number != 0];
        LAW(fabsf(me.feet[0]) < f[0] + past && fabsf(me.feet[1]) < f[1] + past && me.feet[2] > -1 && me.feet[2] < 300, "3: out of room %d: %g %g %g", g.number, double(me.feet[0]), double(me.feet[1]), double(me.feet[2]));
    }
    LAW(!g.lost && !s.faults && !g.people.missing, "lost %u, faults %u, missing %u", g.lost, s.faults, g.people.missing);
    // The fight.
    const story::Form player = play::player(g);
    const play::Arms &a = g.battle.arms;
    LAW(a.loaded >= 0, "11.4: %d rounds in the weapon", a.loaded);
    // Who throws them away in the book has none; the weapon hears of it when the book is closed, before it can be used.
    LAW(!a.rounds || menus_hold(g.menus) || a.loaded <= s.count_of(player, a.rounds), "11.4: %d rounds in the weapon, and there are %d", a.loaded, s.count_of(player, a.rounds));
    const float health = s.value(player, story::HEALTH);
    LAW(health - health == 0, "11.2: no health at all");
    w.dead_fights.resize(size_t(s.persons_count));
    for (int i = 0; i < s.persons_count; ++i) {
        const story::PersonNow &n = s.persons[i];
        LAW(n.damage >= 0 || i == 0, "11.2: somebody has more than all health: %g", double(n.damage));
        const bool dead = n.placed && s.placed_now(n.placed).flags & story::DEAD;
        w.dead_fights[size_t(i)] = dead && n.enemy ? uint8_t(w.dead_fights[size_t(i)] + 1) : 0;
        LAW(w.dead_fights[size_t(i)] <= 17, "11.5: the dead %u fights", n.placed);
    }
    // What the menus wrote.
    LAW(p->scene.quads.count <= MAX_QUADS, "9.4: %u quads", p->scene.quads.count);
    LAW(g.menus.page < Page::PAGES, "page %d", int(g.menus.page));
    LAW(s.state->held <= story::HELD_MAX, "%u belongings", s.state->held);
}

// 12.3: what is loaded is what was saved.
void comes_back(const World &w, const Playing *p) {
    if (p->game.travels || !play::save_can(p->game)) return;
    const std::vector<uint8_t> save = save_of(p);
    const uint32_t digest = playing_digest(p);
    Playing *q = from(w, {save, 0}, 0);
    LAW(playing_digest(q) == digest, "12.3: it has come to something else");
    const Options &a = p->game.menus.options, &b = q->game.menus.options;
    LAW(a.turning == b.turning && a.swapped == b.swapped && a.subtitles == b.subtitles && a.effects == b.effects && a.music == b.music, "12.3: other options");
    const Input none{};
    Player still = p->game.me; // who lets go on a steep heap slides off it, loaded or not
    player_move(still, p->game.room, {}, 0.001f);
    for (int i = 0; i < 3; ++i) {
        player_move(still, p->game.room, {}, PICTURE);
        const char *wrong = playing_step(q, &none, nullptr, PICTURE);
        LAW(!wrong, "12.3: %s", wrong);
    }
    // A door on its way is shut in a save, and pushes out who stands in it.
    bool doors = true;
    for (int i = 0; i < p->game.solid_count && i < q->game.solid_count; ++i) doors = doors && p->game.solids[i].open == q->game.solids[i].open;
    for (int k = 0; k < 2 && doors; ++k) LAW(fabsf(q->game.me.feet[k] - still.feet[k]) < 8, "12.3: %g from where it was saved", double(fabsf(q->game.me.feet[k] - still.feet[k])));
    playing_free(q);
}

void picture(const Playing *p) {
    if (p->game.travels || !p->game.room) return;
    static Block *const models = block_of("MODELS.DAT");
    static std::vector<Drawn> out(200000);
    static Flat flat[MAX_QUADS];
    LawFiles files{p->game.room, models->as<ModelHeader>(), p->game.models, {}, MAX_ACTORS, {}, nullptr, 0};
    const auto *look = static_cast<const ActorHeader *>(p->looks[0]);
    for (uint32_t i = 0; i < MAX_ACTORS; ++i) files.cast[i] = i < play::PEOPLE && p->game.people.list[i].who && p->game.people.list[i].file ? p->game.people.list[i].file : look;
    uint32_t count = 0, changes = 0;
    Use use;
    const char *problem = nullptr;
    law_draw(&files, &p->scene, false, true, 1u << 20, out.data(), int(out.size()), flat, &count, &changes, &use, &problem);
    LAW(!problem, "the picture: %s", problem);
    LAW(use.words <= use.bound, "2.1: %u words in a chain for %u", use.words, use.bound);
}

constexpr int BAG = 1; // how far the bag's page of the book is from the first
void write_piece(const char *folder, const std::string &name, size_t moment, const std::vector<Hold> &pieces) {
    std::vector<uint8_t> out{uint8_t(moment)};
    for (const Hold &h : pieces) out.insert(out.end(), reinterpret_cast<const uint8_t *>(&h), reinterpret_cast<const uint8_t *>(&h) + sizeof h);
    FILE *f = fopen((std::string(folder) + "/" + name).c_str(), "wb");
    fwrite(out.data(), 1, out.size(), f);
    fclose(f);
}

void write_seeds(const char *folder) {
    const World &w = world();
    std::filesystem::create_directories(folder);
    for (size_t k = 0; k < w.moments.size(); ++k) {
        Playing *p = from(w, w.moments[k], w.count() - w.moments[k].errand);
        std::vector<Hold> pieces;
        uint16_t before = 0;
        for (int i = 0; i < 200 && p->bot.at < p->bot.count; ++i) {
            const Hold h = hands_of(p);
            const Input in = input_of(h, before);
            if (playing_step(p, &in, nullptr, PICTURE)) break;
            if (!pieces.empty() && pieces.back().pictures < 15 && !memcmp(pieces.back().walk, h.walk, 6)) ++pieces.back().pictures;
            else pieces.push_back(h);
        }
        playing_free(p);
        write_piece(folder, "way" + std::to_string(k), k, pieces);
        // And who throws away what is in the bag, from the row `down` on: too many presses in a row to come upon by chance.
        for (int down = 0; down < 4; ++down) {
            pieces.clear();
            const auto press = [&](uint16_t button) { pieces.push_back({1, {}, {}, {uint8_t(button), uint8_t(button >> 8)}}), pieces.push_back({1, {}, {}, {}}); };
            press(BUTTON_SELECT);
            for (int i = 0; i < BAG; ++i) press(BUTTON_R1);
            for (int i = 0; i < down; ++i) press(BUTTON_DOWN);
            for (int i = 0; i < 2; ++i) press(BUTTON_SQUARE), press(BUTTON_TRIANGLE);
            press(BUTTON_SELECT);
            write_piece(folder, "bag" + std::to_string(k) + "_" + std::to_string(down), k, pieces);
        }
    }
}

} // namespace

extern "C" int LLVMFuzzerInitialize(int *, char ***) {
    if (const char *folder = getenv("SEEDS")) write_seeds(folder), exit(0);
    return 0;
}

extern "C" int LLVMFuzzerTestOneInput(const uint8_t *data, size_t bytes) {
    const World &w = world();
    if (!bytes) return 0;
    Bytes in{data, bytes};
    const uint8_t first = in.take<uint8_t>();
    Playing *p = from(w, w.moments[first % w.moments.size()], 0);
    Watch watch;
    uint16_t before = 0;
    int n = 0;
    while (in.left >= sizeof(Hold) && n < MOST) {
        const Hold h = in.take<Hold>();
        for (int i = 0; i <= (h.pictures & 15) && n < MOST; ++i, ++n) {
            const Input now = input_of(h, before);
            const char *wrong = playing_step(p, &now, n % 8 == 0 ? w.files.font : nullptr, PICTURE);
            LAW(!wrong, "%s", wrong);
            laws(p, watch);
            if (n == MOST / 2) picture(p);
        }
    }
    comes_back(w, p);
    playing_free(p);
    return 0;
}
