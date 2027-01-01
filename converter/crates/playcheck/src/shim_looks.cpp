// What is under the cross, asked for any place and any look, and the boxes of things as the story file has them: for looks.rs.
#include "playing.h"

#include <math.h>
#include <string.h>

using story::Form;

struct LooksBox { // as in looks.rs
    int32_t form, type, room, seen;
    float middle[3], axis[3][3], half[3];
};

extern "C" {
// Something placed and the box of what is seen of it. 0: there are no more; 1: nobody can touch it; 2: it is one.
int looks_box(const Playing *p, int i, LooksBox *out) {
    const play::Game &g = p->game;
    const story::Story &s = g.story;
    if (uint32_t(i) >= story::count(s.file, story::PLACED)) return 0;
    const story::Placed &q = story::table<story::Placed>(s.file, story::PLACED)[i];
    const story::PlacedNow &now = s.placed[i];
    const bool seen = q.type != story::PLACED_ITEM || q.model != story::NO_BODY || q.flags & story::PLACED_LOOSE;
    if (q.type < story::PLACED_DOOR || !(q.size > 0) || !seen || !s.visible(q.form) || (s.refuses(q.form) && q.type != story::PLACED_DOOR) || play::room_of(g, now.place) == story::NO_ROOM) return 1;
    const float turn[3] = {q.turn[0], q.turn[1], now.yaw};
    const Frame f = play::standing(now.at, turn);
    *out = {q.form, q.type, play::room_of(g, now.place), 1, {}, {}, {}};
    memcpy(out->axis, f.axis, sizeof f.axis);
    for (int k = 0; k < 3; ++k) out->middle[k] = q.middle[k] - q.at[k] + now.at[k];
    if (!q.shape) return out->half[0] = out->half[1] = out->half[2] = q.size / sqrtf(3), 2;
    const float down = float((q.shape - 1) / 17) * 90 / 14 * 0.0174532925f, round = float((q.shape - 1) % 17) * 90 / 16 * 0.0174532925f;
    out->half[0] = q.size * sinf(down) * cosf(round), out->half[1] = q.size * sinf(down) * sinf(round), out->half[2] = q.size * cosf(down);
    for (float &h : out->half) h = fabsf(h); // the sine of a half turn is not quite 0
    return 2;
}
int looks_ready(const Playing *p, int room) { return !p->game.travels && p->game.room && p->game.number == room; }
void looks_stand(const Playing *p, float *feet, float *head, float *way) {
    memcpy(feet, p->game.me.feet, 3 * sizeof(float));
    play::head_of(p->game, head);
    way[0] = p->game.me.yaw, way[1] = p->game.me.pitch;
}
Form looks_at(Playing *p, float yaw, float pitch) {
    p->game.me.yaw = yaw, p->game.me.pitch = pitch;
    return play::look_for(p->game);
}
void looks_fights(Playing *p, Form who, int on) { p->game.story.person(who)->enemy = on ? play::player(p->game) : Form(0); }
int looks_free(const Playing *p, const float *from, const float *to, float spare) { return play::free_way(p->game, from, to, spare); }
const char *looks_word(Playing *p, Form f) {
    static thread_local char into[64];
    const char *w = play::verb(p->game, f, into, sizeof into);
    return w ? w : "";
}
int looks_useless(const Playing *p, Form f) { return play::useless(p->game, f); }
} // extern "C"
